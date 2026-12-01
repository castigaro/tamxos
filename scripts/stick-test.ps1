# Builds the live stick image with the seed and boots the container from it on an emulated USB stick with a USB keyboard and no PS/2 controller: the session in RAM without a password at the console, a file gone after a restart, stick persist keeping files and a password, stick live erase wiping the stick, and install-user with install-disk onto nvme0, which then boots with its own user (M52b); then boots normally again.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 180,
    [string]$Image = "",
    [int]$LoginSeconds = 20,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
    if (-not $PSBoundParameters.ContainsKey("Container")) { $Container = "tamxos-next" }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next or leave it out"
}
if ($PSVersionTable.PSVersion.Major -lt 7) { throw "PowerShell 7 is needed for Rfc2898DeriveBytes.Pbkdf2; run the script with pwsh" }
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

# Must equal USERS_ITERATIONS in kernel/users.tmxl.
$iterations = 40000
$identity = Get-SiteKey
$sshOptions = @("-p", "$Port", "-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$target = "$User@$ServerHost"
$alphabet = "abcdefghijklmnopqrstuvwxyz0123456789"
# Window geometry of kernel/desktop.tmxl: outer size cols * 8 + 4 by rows * 10 + 22, title bar y + 1 .. y + 12.
$homeX = 16
$homeY = 32
# The screen size the tablet is scaled to; the boot log's framebuffer line replaces it, since UEFI picks a larger mode.
$screenW = 1024
$screenH = 768
# QEMU's tablet reports 0 .. 32767 on each axis, which TamXOs scales to the screen.
$tabletMax = 32768
$failures = 0

function Check([bool]$ok, [string]$what, [string]$detail) {
    if ($ok) {
        Write-Output "OK: $what"
    } else {
        Write-Output "FAIL: $what"
        if ($detail -ne "") { Write-Output $detail }
        $script:failures++
    }
}

# Retries on an empty answer, since a connection right after another or during the boot may be dropped.
function Remote([string]$command) {
    $ErrorActionPreference = "Continue"
    $out = ""
    for ($try = 1; $try -le 3; $try++) {
        $out = (& ssh @sshOptions $target $command 2>&1 | Out-String)
        if ($out.Trim() -ne "") { return $out }
        Start-Sleep -Seconds 3
    }
    return $out
}

function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return ((& ssh $RemoteAlias $command 2>&1) -join "`n")
}

function New-Secret([int]$length) {
    $bytes = [System.Security.Cryptography.RandomNumberGenerator]::GetBytes($length)
    return -join ($bytes | ForEach-Object { $alphabet[$_ % $alphabet.Length] })
}

# The hash string TamXOs stores, computed here with a fresh salt, so the password never crosses the network.
function Get-PasswordHash([string]$text) {
    $salt = [System.Security.Cryptography.RandomNumberGenerator]::GetBytes(16)
    $hash = [System.Security.Cryptography.Rfc2898DeriveBytes]::Pbkdf2([System.Text.Encoding]::UTF8.GetBytes($text), $salt, $iterations, [System.Security.Cryptography.HashAlgorithmName]::SHA256, 32)
    return 'pbkdf2-sha256$' + $iterations + '$' + [Convert]::ToHexString($salt).ToLower() + '$' + [Convert]::ToHexString($hash).ToLower()
}

# Restarts the container, optionally with the one-shot USB set, and returns the log of that boot once it booted.
function Restart-Boot([bool]$usb) {
    if ($usb) { Server "docker exec $Container sh -c 'touch /data/usb'" | Out-Null }
    $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
    Server "docker restart $Container" | Out-Null
    $deadline = (Get-Date).AddSeconds($BootSeconds)
    $log = ""
    do {
        Start-Sleep -Seconds 3
        $log = Server "docker logs --since $since $Container 2>&1"
    } while ($log -notmatch "TamXOs \S+ booted" -and (Get-Date) -lt $deadline)
    Start-Sleep -Seconds 3
    return $log
}

# Boots the container from the stick image once more and returns the log of that boot; since is moved to it.
function Stick-Boot {
    Server "docker exec $Container sh -c 'touch /data/stick'" | Out-Null
    $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
    Server "docker restart $Container" | Out-Null
    $deadline = (Get-Date).AddSeconds($BootSeconds)
    $log = ""
    do {
        Start-Sleep -Seconds 3
        $log = Server "docker logs --since $since $Container 2>&1"
    } while ($log -notmatch "TamXOs \S+ booted" -and (Get-Date) -lt $deadline)
    Start-Sleep -Seconds 3
    $script:since = $since
    return $log
}

# Remote as another user of the container's SSH, for the installed system's own user.
function Remote-As([string]$user, [string]$command) {
    $ErrorActionPreference = "Continue"
    $out = ""
    for ($try = 1; $try -le 3; $try++) {
        $out = (& ssh @sshOptions "$user@$ServerHost" $command 2>&1 | Out-String)
        if ($out.Trim() -ne "") { return $out }
        Start-Sleep -Seconds 3
    }
    return $out
}

# Bash prelude run inside the container: connects to QMP, checks the greeting, negotiates, and gives qmp() which sends one command and waits for its answer; events in between are skipped.
$qmpPrelude = @'
exec 3<>/dev/tcp/127.0.0.1/4444 || { echo QMP-NOCONNECT; exit 1; }
qmp_wait() {
    local line
    while IFS= read -r -t 5 line <&3; do
        case "$line" in
            '{"return"'*) return 0 ;;
            '{"error"'*) echo "QMP-ERROR $line"; return 1 ;;
        esac
    done
    echo "QMP-TIMEOUT"
    return 1
}
qmp() {
    printf '%s\n' "$1" >&3
    qmp_wait || exit 1
}
IFS= read -r -t 5 greeting <&3 || { echo QMP-NOGREETING; exit 1; }
case "$greeting" in
    *'"QMP"'*) ;;
    *) echo "QMP-BADGREETING $greeting"; exit 1 ;;
esac
qmp '{"execute":"qmp_capabilities"}'
'@

function Qmp-Line($command) {
    return "qmp '" + ($command | ConvertTo-Json -Compress -Depth 10) + "'"
}

# Runs the steps in one QMP connection; Ok is false when the connection, a command or a timeout failed.
function Invoke-Qmp([string[]]$steps) {
    $ErrorActionPreference = "Continue"
    $text = ($qmpPrelude + "`n" + ($steps -join "`n") + "`necho QMP-DONE`nexit 0`n") -replace "`r", ""
    $out = ($text | & ssh $RemoteAlias "docker exec -i $Container timeout 300 bash -s" 2>&1 | Out-String)
    return [pscustomobject]@{ Ok = ($out -match "QMP-DONE"); Output = $out }
}

# Input events meant for one device; QEMU routes them by their kind, since naming the device aborts QEMU 10 with this display setup.
function Event-Line([string]$device, $events) {
    return Qmp-Line ([ordered]@{ execute = "input-send-event"; arguments = [ordered]@{ events = $events } })
}

# Presses and releases one key of the USB keyboard by its qcode; the pause covers the keyboard's polling interval.
function Key-Steps([string]$device, [string]$qcode) {
    $down = @([ordered]@{ type = "key"; data = [ordered]@{ down = $true; key = [ordered]@{ type = "qcode"; data = $qcode } } })
    $up = @([ordered]@{ type = "key"; data = [ordered]@{ down = $false; key = [ordered]@{ type = "qcode"; data = $qcode } } })
    return @((Event-Line $device $down), "sleep 0.05", (Event-Line $device $up), "sleep 0.05")
}

# Types text of a-z, 0-9 and spaces with the us layout.
function Type-Steps([string]$device, [string]$text, [bool]$enter) {
    $steps = @()
    foreach ($c in $text.ToCharArray()) {
        if ($c -eq ' ') { $steps += Key-Steps $device "spc" }
        elseif (($c -ge 'a' -and $c -le 'z') -or ($c -ge '0' -and $c -le '9')) { $steps += Key-Steps $device ([string]$c) }
        else { throw "cannot type '$c'" }
    }
    if ($enter) { $steps += Key-Steps $device "ret" }
    return $steps
}

function Button-Line([string]$device, [bool]$down) {
    return Event-Line $device @([ordered]@{ type = "btn"; data = [ordered]@{ down = $down; button = "left" } })
}

# Puts the tablet at the screen position x, y.
function Abs-Line([int]$x, [int]$y) {
    $events = @(
        [ordered]@{ type = "abs"; data = [ordered]@{ axis = "x"; value = [int]($x * $tabletMax / $screenW) } },
        [ordered]@{ type = "abs"; data = [ordered]@{ axis = "y"; value = [int]($y * $tabletMax / $screenH) } }
    )
    return Event-Line "utab" $events
}

# Moves the relative mouse by dx, dy in pieces of at most 100 per axis.
function Move-Steps([int]$dx, [int]$dy) {
    $count = [int][math]::Ceiling([math]::Max([math]::Abs($dx), [math]::Abs($dy)) / 100.0)
    $steps = @()
    $doneX = 0
    $doneY = 0
    for ($i = 1; $i -le $count; $i++) {
        $toX = [int][math]::Truncate($dx * $i / $count)
        $toY = [int][math]::Truncate($dy * $i / $count)
        $events = @(
            [ordered]@{ type = "rel"; data = [ordered]@{ axis = "x"; value = $toX - $doneX } },
            [ordered]@{ type = "rel"; data = [ordered]@{ axis = "y"; value = $toY - $doneY } }
        )
        $steps += Event-Line "umouse" $events
        $steps += "sleep 0.05"
        $doneX = $toX
        $doneY = $toY
    }
    return $steps
}

function Log-Since([string]$since) {
    return (Server "docker logs --since $since $Container 2>&1")
}

function Count-Matches([string]$text, [string]$pattern) {
    return ([regex]::Matches($text, $pattern)).Count
}

# Waits until the log since the test began holds more matches of the pattern than before.
function Wait-Line([string]$pattern, [int]$before, [int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    $log = ""
    do {
        Start-Sleep -Seconds 1
        $log = Log-Since $script:since
        if ((Count-Matches $log $pattern) -gt $before) { return [pscustomobject]@{ Ok = $true; Log = $log } }
    } while ((Get-Date) -lt $deadline)
    return [pscustomobject]@{ Ok = $false; Log = (($log -split "`n" | Select-Object -Last 30) -join "`n") }
}

function Count-Now([string]$pattern) {
    return Count-Matches (Log-Since $script:since) $pattern
}

# Runs the steps and waits for the window line they should cause.
function Window-Steps([string[]]$steps, [string]$expect, [string]$what) {
    $pattern = [regex]::Escape("desktop: window at $expect")
    $before = Count-Now $pattern
    $qmp = Invoke-Qmp $steps
    Check $qmp.Ok "QMP took the steps for $what" $qmp.Output
    $seen = Wait-Line $pattern $before 10
    Check $seen.Ok "$what reported 'desktop: window at $expect'" $seen.Log
}

function Console-Login([string]$name, [string]$password) {
    $steps = (Key-Steps "ukbd" "esc") + @("sleep 0.3") + (Key-Steps "ukbd" "ret") + @("sleep 0.3") + (Type-Steps "ukbd" $name $true) + @("sleep 0.3") + (Type-Steps "ukbd" $password $true)
    return Invoke-Qmp $steps
}

$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ($Image -eq "") { $Image = Join-Path $root "build\tamxos-stick.img" }
$password = New-Secret 16
$stickBoot = $false
$passwordSet = $false
$loggedIn = $false

try {
    # 1: the stick image from the seed, 200 MiB so that install-disk fits the 256 MiB NVMe test disk, written by write-stick.ps1 into a file of a 4 GB stick's size (backup GPT moved to its end), packed and copied into the container's volume.
    $seed = Join-Path $root "seed\target\release\tamxlc.exe"
    Push-Location $root
    $built = (& $seed stick tamxos.toml --size 200 2>&1 | Out-String)
    Pop-Location
    Check ((Test-Path $Image) -and $LASTEXITCODE -eq 0) "the seed wrote the stick image" $built
    if (-not (Test-Path $Image)) { throw "no stick image" }
    $tmp = [System.IO.Path]::GetTempPath()
    $stickFile = Join-Path $tmp "tamxos-stick.img"
    $written = (& pwsh -NoProfile -File (Join-Path $PSScriptRoot "write-stick.ps1") -Image $Image -TargetFile $stickFile -TargetMiB 3800 2>&1 | Out-String)
    Check ($LASTEXITCODE -eq 0) "write-stick.ps1 wrote the image into a 3800 MiB file" $written
    $pack = Join-Path $tmp "tamxos-stick.tgz"
    & tar.exe -czf $pack -C $tmp "tamxos-stick.img"
    & scp -q $pack "${RemoteAlias}:/tmp/tamxos-stick.tgz"
    $copied = Server "cd /tmp && rm -f tamxos-stick.img && tar -xzf tamxos-stick.tgz && docker cp tamxos-stick.img ${Container}:/data/stick.img && rm -f tamxos-stick.img tamxos-stick.tgz && echo COPIED"
    Remove-Item $pack, $stickFile -ErrorAction SilentlyContinue
    Check ($copied -match "COPIED") "the image is in the container as /data/stick.img" $copied

    # 2: the boot from the stick.
    Server "docker exec $Container sh -c 'touch /data/stick'" | Out-Null
    $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
    Server "docker restart $Container" | Out-Null
    $stickBoot = $true
    $deadline = (Get-Date).AddSeconds($BootSeconds)
    do {
        Start-Sleep -Seconds 3
        $log = Server "docker logs --since $since $Container 2>&1"
    } while ($log -notmatch "TamXOs \S+ booted" -and (Get-Date) -lt $deadline)
    Start-Sleep -Seconds 3
    $usbLines = ($log -split "`n" | Select-String "usb:|msc:|root disk|file system|users:|ps2:") -join "`n"
    Check ($log -match "run-qemu: boot from the usb stick") "run-qemu boots from the stick" $log
    Check ($log -match "TamXOs \S+ booted") "TamXOs booted from the stick" (($log -split "`n" | Select-Object -Last 30) -join "`n")
    Check ($log -match "ps2: no controller") "no PS/2 controller, as on the PC" $usbLines
    Check ($log -match "usb: storage \S+ on xhci0 port \d+") "the stick is a USB storage device" $usbLines
    Check ($log -match "msc: ub0 ") "the stick is the disk ub0" $usbLines
    Check ($log -match "kernel: root disk ub0 \(.*boot disk\)") "the stick is the root as the boot disk" $usbLines
    Check ($log -match "kernel: live stick, the session lives in RAM") "the stick is live and keeps its session in RAM" (($log -split "`n" | Select-String "kernel:") -join "`n")
    Check ($log -match "kernel: file system formatted") "the session's TamFS in RAM was formatted" $usbLines
    Check ($log -match "users: created /etc/users with tam, no password") "tam starts without a password" $usbLines
    Check ($log -notmatch "disk: (left plain|encrypted volume)") "the stick asks nothing about encryption" ""
    Check ($log -match "SELFTEST OK") "every selftest passed" (($log -split "`n" | Select-String "SELFTEST|FAIL") -join "`n")
    if ($log -match "kernel: framebuffer (\d+)x(\d+)") { $script:screenW = [int]$Matches[1]; $script:screenH = [int]$Matches[2] }
    $script:since = $since

    # 3: the stick seen from the shell.
    $disks = Remote "disks"
    Check ($disks -match "(?m)^ub0 usb .*root") "disks lists ub0 as the root" $disks
    Check ($disks -match "(?m)^vd0 virtio .*tamxos") "the container's disk stays a TamXOs disk beside it" $disks
    $usb = Remote "usb"
    Check ($usb -match "storage") "usb lists the stick as storage" $usb
    Start-Sleep -Seconds 12
    $bootlog = Remote "cat /boot/BOOTLOG.TXT"
    Check ($bootlog -match "TamXOs \S+ booted" -and $bootlog -match "root disk ub0") "/boot/BOOTLOG.TXT on the stick holds the boot log" (($bootlog -split "`n" | Select-Object -First 10) -join "`n")

    # 4: without a password the session starts by itself, with the German layout and no dialog; after a logout it starts again.
    $startPattern = "console: session without a password on the stick"
    $seen = Wait-Line $startPattern 0 30
    Check $seen.Ok "the session started by itself without a password" $seen.Log
    Check ((Count-Now "keymap: de") -gt 0) "the layout is de without asking" ""
    # The test types with the US layout through QMP.
    $km = Remote "keymap us"
    Check ($km -match "keymap us") "keymap us switches the layout for the test" $km
    $logoutPattern = "console: local logout"
    $before = Count-Now $logoutPattern
    $startsBefore = Count-Now $startPattern
    Invoke-Qmp ((Key-Steps "ukbd" "ret") + @("sleep 0.5") + (Type-Steps "ukbd" "logout" $true)) | Out-Null
    $seen = Wait-Line $logoutPattern $before 10
    Check $seen.Ok "logout ends the session" $seen.Log
    $seen = Wait-Line $startPattern $startsBefore 10
    Check $seen.Ok "the session starts again by itself after the logout" $seen.Log

    # 5: a live session leaves nothing: a file written now is gone after the restart, and the stick's partition stays blank.
    $stick = Remote "stick"
    Check ($stick -match "stick: live, the session lives in RAM: \d+ MiB") "stick names the live session and its RAM" $stick
    Remote "write livefile.txt only in RAM" | Out-Null
    $read = Remote "cat livefile.txt"
    Check ($read -match "only in RAM") "the session writes a file" $read
    $log = Stick-Boot
    Check ($log -match "kernel: live stick" -and $log -match "kernel: file system formatted") "the next start is live again with a fresh file system" (($log -split "`n" | Select-String "kernel:") -join "`n")
    $read = Remote "ls"
    Check ($read -notmatch "livefile") "the file is gone after the restart" $read

    # 6: stick persist keeps the session on the stick with tam's password; after the restart the file is there and the console wants the password.
    $hash = Get-PasswordHash $password
    # The login at the console types with the US layout, which stick persist keeps.
    Remote "keymap us" | Out-Null
    $persist = Remote "stick persist tam $hash"
    Check ($persist -match "stick: persistent") "stick persist made the stick persistent" $persist
    Remote "write keptfile.txt kept on the stick" | Out-Null
    $log = Stick-Boot
    Check ($log -match "kernel: persistent stick" -and $log -match "kernel: file system mounted") "the next start mounts the stick's own file system" (($log -split "`n" | Select-String "kernel:") -join "`n")
    $read = Remote "cat keptfile.txt"
    Check ($read -match "kept on the stick") "the file written after stick persist is still there" $read
    $loginPattern = "console: local login tam"
    $before = Count-Now $loginPattern
    $qmp = Console-Login "tam" $password
    Check $qmp.Ok "QMP typed tam and the password" $qmp.Output
    $seen = Wait-Line $loginPattern $before $LoginSeconds
    $loggedIn = $seen.Ok
    Check $seen.Ok "tam logs in at the console with the password of stick persist" $seen.Log
    if ($loggedIn) {
        Invoke-Qmp ((Key-Steps "ukbd" "ret") + @("sleep 0.5") + (Type-Steps "ukbd" "logout" $true)) | Out-Null
        $loggedIn = $false
    }

    # 7: stick live erase: the next start wipes the stick's partition and is live, without the file.
    $erase = Remote "stick live erase"
    Check ($erase -match "stick: live from the next start") "stick live erase marks the stick" $erase
    $log = Stick-Boot
    Check ($log -match "kernel: wiping the stick's TamFS partition") "the next start wipes the stick's partition" (($log -split "`n" | Select-String "kernel:") -join "`n")
    $wiped = Wait-Line "kernel: the stick's TamFS partition is wiped, the stick is live" 0 300
    Check $wiped.Ok "the wipe ends and the stick is live" ""
    $read = Remote "ls"
    Check ($read -notmatch "keptfile") "the persistent file is gone" $read

    # 8: install-user and install-disk onto nvme0 from the live stick; nvme0 then boots with testuser, who logs in with the key, and nothing of the stick.
    $owner = Remote "install-user testuser $hash ssh"
    Check ($owner -match "install-user: testuser owns the next install, plain, access ssh") "install-user names testuser as the owner" $owner
    $install = Remote "install-disk nvme0 erase"
    Check ($install -match "install-disk: nvme0 holds TamXOs") "install-disk copied the stick onto nvme0" $install
    Server "docker exec $Container sh -c 'echo nvme > /data/boot-from'" | Out-Null
    $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
    Server "docker restart $Container" | Out-Null
    $deadline = (Get-Date).AddSeconds($BootSeconds)
    do {
        Start-Sleep -Seconds 3
        $log = Server "docker logs --since $since $Container 2>&1"
    } while ($log -notmatch "TamXOs \S+ booted" -and (Get-Date) -lt $deadline)
    Start-Sleep -Seconds 3
    $kernelLines = ($log -split "`n" | Select-String "kernel:|users:|access:|disk:") -join "`n"
    Check ($log -match "kernel: root disk nvme0") "the installed nvme0 is the root" $kernelLines
    Check ($log -match "kernel: setup block of the install found") "its first start found the setup block" $kernelLines
    Check ($log -match "users: created /etc/users with testuser from the install") "the first admin is testuser" $kernelLines
    Check ($log -notmatch "kernel: (live|persistent) stick") "the installed system has no stick mode" $kernelLines
    Check ($log -notmatch "disk: (left plain|encrypted volume)") "the installed system asked nothing about encryption" $kernelLines
    $who = Remote-As "testuser" "whoami"
    Check ($who -match "(?m)^testuser\s*$") "testuser logs in over SSH on the installed system" $who
    $users = Remote-As "testuser" "users"
    Check ($users -match "(?m)^testuser\s+1\s+admin") "testuser is the admin with number 1" $users
} catch {
    Check $false "stick test stopped: $($_.Exception.Message)" ""
} finally {
    if ($loggedIn) { try { Invoke-Qmp ((Key-Steps "ukbd" "ret") + @("sleep 0.5") + (Type-Steps "ukbd" "logout" $true)) | Out-Null } catch { } }
    # 5: the normal boot from the container's disk; the stick image is removed.
    if ($stickBoot) {
        Server "docker exec $Container rm -f /data/stick.img" | Out-Null
        $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
        Server "docker restart $Container" | Out-Null
        $deadline = (Get-Date).AddSeconds($BootSeconds)
        do {
            Start-Sleep -Seconds 3
            $log = Server "docker logs --since $since $Container 2>&1"
        } while ($log -notmatch "TamXOs \S+ booted" -and (Get-Date) -lt $deadline)
        Check ($log -match "kernel: root disk vd0 \(.*boot disk\)" -and $log -match "SELFTEST OK") "the next start boots normally from vd0" (($log -split "`n" | Select-Object -Last 20) -join "`n")
    }
}

if ($failures -eq 0) { Write-Output "OK: the live stick keeps its session in RAM, stick persist and stick live work, and an install from it has its own user"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
