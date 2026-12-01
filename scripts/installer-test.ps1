# Builds the live stick image with the seed, boots the container from it and drives the installer of M76 through QMP with the keyboard: the language page, the check of this PC, nvme0 as the target, the whole disk, the owner testuser with SSH, the summary; then nvme0 boots with testuser as its admin; then the stick is plugged into the installed system, Guests takes its linux set over and the guest boots (M76b), Guests closed with Esc unmounts the stick again, and the container boots normally again.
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

# The log of the stick's installer process, empty while there is none.
function Installer-Log {
    $ps = Remote "ps"
    $id = ""
    foreach ($line in ($ps -split "`n")) {
        if ($line -match '^\s*(\d+)\s.*\binstall\b') { $id = $Matches[1] }
    }
    if ($id -eq "") { return "" }
    return (Remote "log $id")
}

# Waits until the installer's log holds the pattern.
function Wait-Installer([string]$pattern, [int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    do {
        $text = Installer-Log
        if ($text -match $pattern) { return @{ Ok = $true; Log = $text } }
        Start-Sleep -Seconds 2
    } while ((Get-Date) -lt $deadline)
    return @{ Ok = $false; Log = $text }
}

# The log of the Guests program, empty while there is none.
function Guests-Log {
    $ps = Remote-As "testuser" "ps"
    $id = ""
    foreach ($line in ($ps -split "`n")) {
        if ($line -match '^\s*(\d+)\s.*\bguests\b') { $id = $Matches[1] }
    }
    if ($id -eq "") { return "" }
    return (Remote-As "testuser" "log $id")
}

function Wait-Guests([string]$pattern, [int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    do {
        $text = Guests-Log
        if ($text -match $pattern) { return @{ Ok = $true; Log = $text } }
        Start-Sleep -Seconds 2
    } while ((Get-Date) -lt $deadline)
    return @{ Ok = $false; Log = $text }
}

# Presses keys of the USB keyboard by their qcodes, a pause after each.
function Press([string[]]$qcodes) {
    $steps = @()
    foreach ($q in $qcodes) { $steps += (Key-Steps "ukbd" $q) + @("sleep 0.3") }
    return Invoke-Qmp $steps
}

$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ($Image -eq "") { $Image = Join-Path $root "build\tamxos-stick.img" }
# The installer sets the German layout, under which QMP's US key codes swap y and z, so the password has neither.
$alphabet = "abcdefghijklmnopqrstuvwx0123456789"
$password = New-Secret 16
$stickBoot = $false

try {
    # 1: the stick image from the seed, 200 MiB so that it fits the 256 MiB NVMe test disk, written into a file of a 4 GB stick's size and copied into the container.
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
    $unpacked = Server "rm -rf /tmp/tamxos-stick-work && mkdir -p /tmp/tamxos-stick-work && cd /tmp/tamxos-stick-work && tar -xzf /tmp/tamxos-stick.tgz && rm -f /tmp/tamxos-stick.tgz && echo UNPACKED"
    Remove-Item $pack, $stickFile -ErrorAction SilentlyContinue
    Check ($unpacked -match "UNPACKED") "the stick image is on the server" $unpacked

    # 1b: the image waits in a directory of its own, since the server protects files of other users in /tmp from root; the linux guest set from docker/guest with its about file, put by the dualboot helper onto an exFAT partition TAMXGUEST in the stick's free room, as write-stick.ps1 -GuestsFrom does on Windows (M76b).
    $null = Server "rm -rf /tmp/tamxos-guest-build /tmp/tamxos-guest && mkdir -p /tmp/tamxos-guest-build /tmp/tamxos-guest"
    & scp -q (Join-Path $root "docker\guest\Dockerfile") (Join-Path $root "docker\guest\make-guest.sh") (Join-Path $root "docker\guest\tamxd.c") "${RemoteAlias}:/tmp/tamxos-guest-build/"
    $built = Server "sed -i 's/\r$//' /tmp/tamxos-guest-build/make-guest.sh && docker build -q -t tamxos-guest:local /tmp/tamxos-guest-build && echo BUILT"
    Check ($built -match "BUILT") "the guest helper is built" $built
    $made = Server "docker run --rm -v /tmp/tamxos-guest:/out tamxos-guest:local /make-guest.sh && cat /tmp/tamxos-guest/about"
    Check ($made -match "make-guest: vmlinuz" -and $made -match "title en A Linux guest to try out") "make-guest wrote the linux set with its about file" $made
    $null = Server "rm -rf /tmp/tamxos-dualboot && mkdir -p /tmp/tamxos-dualboot"
    & scp -q (Join-Path $root "docker\dualboot\Dockerfile") (Join-Path $root "docker\dualboot\make-disk.sh") (Join-Path $root "docker\dualboot\make-fixture.sh") (Join-Path $root "docker\dualboot\make-ntfs-fixture.sh") (Join-Path $root "docker\dualboot\make-exfat-fixture.sh") "${RemoteAlias}:/tmp/tamxos-dualboot/"
    $built = Server "sed -i 's/\r$//' /tmp/tamxos-dualboot/*.sh && docker build -q -t tamxos-dualboot:local /tmp/tamxos-dualboot && echo BUILT"
    Check ($built -match "BUILT") "the dualboot helper is built" $built
    $guests = Server "docker run --rm --privileged -v /tmp/tamxos-stick-work:/t -v /tmp/tamxos-guest:/g tamxos-dualboot:local /make-disk.sh stick-guests /t/tamxos-stick.img /g"
    Check ($guests -match "make-disk: stick guests in sectors \d+-\d+") "the stick image holds the partition TAMXGUEST with vm/linux" $guests
    $copied = Server "docker cp /tmp/tamxos-stick-work/tamxos-stick.img ${Container}:/data/stick.img && rm -rf /tmp/tamxos-stick-work && echo COPIED"
    Check ($copied -match "COPIED") "the image is in the container as /data/stick.img" $copied

    # 2: the boot from the stick, whose session starts by itself.
    Server "docker exec $Container sh -c 'touch /data/stick'" | Out-Null
    $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
    Server "docker restart $Container" | Out-Null
    $stickBoot = $true
    $deadline = (Get-Date).AddSeconds($BootSeconds)
    do {
        Start-Sleep -Seconds 3
        $log = Server "docker logs --since $since $Container 2>&1"
    } while ($log -notmatch "TamXOs \S+ booted" -and (Get-Date) -lt $deadline)
    Check ($log -match "kernel: live stick, the session lives in RAM") "TamXOs booted live from the stick" (($log -split "`n" | Select-Object -Last 20) -join "`n")
    $script:since = $since
    $seen = Wait-Line "console: session without a password on the stick" 0 60
    Check $seen.Ok "the stick's session started by itself" $seen.Log
    $machine = Remote "machine"
    Check ($machine -match "firmware: uefi" -and $machine -match "vmx: \S+" -and $machine -match "iommu: ") "machine names the firmware, VMX and the IOMMU" $machine
    $disks = Remote "disks"
    $rows = @()
    foreach ($line in ($disks -split "`n")) {
        if ($line -match '^(\S+) \S+ \d+ sectors \d+ MiB .* (\S+)\s*$' -and $Matches[2] -ne "root") { $rows += $Matches[1] }
    }
    $nvmeRow = [array]::IndexOf($rows, "nvme0")
    Check ($nvmeRow -ge 0) "nvme0 is among the disks the installer offers" $disks

    # 3: Tab past the power button and the six icons onto the seventh, the installer's, and Enter starts it.
    Start-Sleep -Seconds 2
    $tabs = @("tab", "tab", "tab", "tab", "tab", "tab", "tab", "tab")
    Press ($tabs + @("ret")) | Out-Null
    $seen = Wait-Installer "install: ready" 60
    Check $seen.Ok "the desktop's seventh icon started the installer" $seen.Log
    $seen = Wait-Installer "install: pci" 60
    Check $seen.Ok "the installer asked machine, disks, parts and pci" $seen.Log
    Start-Sleep -Seconds 2

    # 4: language, the check, the disk, the whole disk, the owner with SSH ticked, the summary with its box, install.
    Press @("ret") | Out-Null
    $seen = Wait-Installer "install: keymap de" 20
    Check $seen.Ok "the language page set the German layout" $seen.Log
    Start-Sleep -Seconds 1
    Press @("ret") | Out-Null
    Start-Sleep -Seconds 1
    $downs = @()
    for ($i = 0; $i -le $nvmeRow; $i++) { $downs += "down" }
    Press ($downs + @("ret")) | Out-Null
    Start-Sleep -Seconds 1
    Press @("ret") | Out-Null
    Start-Sleep -Seconds 1
    Invoke-Qmp ((Type-Steps "ukbd" "testuser" $true) + @("sleep 0.3") + (Type-Steps "ukbd" $password $true) + @("sleep 0.3") + (Type-Steps "ukbd" $password $false)) | Out-Null
    # Tab to the encryption box, Tab to SSH, Space ticks it, Enter goes to the summary; Space ticks the confirmation and Enter installs.
    Press @("tab", "tab", "spc", "ret", "spc", "ret") | Out-Null
    $seen = Wait-Installer "install: install-user testuser" 30
    Check $seen.Ok "the installer named testuser as the owner" $seen.Log
    $seen = Wait-Installer "install: install-disk nvme0 erase" 60
    Check $seen.Ok "the installer started install-disk onto nvme0" $seen.Log
    $seen = Wait-Installer "install: (done|failed)" 600
    Check ($seen.Ok -and $seen.Log -match "install: done") "the installer finished the copy" $seen.Log

    # 5: nvme0 boots with testuser as its admin, who logs in over SSH with the .env's key; QEMU's USB set comes along, so that the stick can be plugged in later.
    Server "docker exec $Container sh -c 'echo nvme > /data/boot-from && touch /data/usb && cp /data/stick.img /data/guests.img'" | Out-Null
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
    Check ($log -match "users: created /etc/users with testuser from the install") "the first admin is testuser" $kernelLines
    $who = Remote-As "testuser" "whoami"
    Check ($who -match "(?m)^testuser\s*$") "testuser logs in over SSH on the installed system" $who
    $icon = Remote-As "testuser" "cat /etc/guests-icon"
    Check ($icon -match "(?m)^on\s*$") "the install from the stick left /etc/guests-icon" $icon

    # 6: the stick plugged into the installed system, testuser logs in at the console, the seventh icon starts Guests, which finds the linux set, copies it to /vm/linux and writes its start words; the guest then boots (M76b).
    $plug = Invoke-Qmp @(
        (Qmp-Line ([ordered]@{ execute = "blockdev-add"; arguments = [ordered]@{ driver = "raw"; "node-name" = "gstick"; file = [ordered]@{ driver = "file"; filename = "/data/guests.img" } } })),
        (Qmp-Line ([ordered]@{ execute = "device_add"; arguments = [ordered]@{ driver = "usb-storage"; drive = "gstick"; id = "gstick0"; bus = "xhci.0"; port = "4" } })))
    Check $plug.Ok "QMP plugged the stick into the installed system" $plug.Output
    $deadline = (Get-Date).AddSeconds(30)
    do {
        Start-Sleep -Seconds 2
        $parts = Remote-As "testuser" "parts"
    } while ($parts -notmatch "ub0p4 .* exfat" -and (Get-Date) -lt $deadline)
    Check ($parts -match "ub0p4 .* exfat") "parts names the stick's guest partition exfat" $parts
    $script:since = $since
    $before = Count-Now "console: local login testuser"
    $qmp = Console-Login "testuser" $password
    $seen = Wait-Line "console: local login testuser" $before $LoginSeconds
    Check $seen.Ok "testuser logs in at the installed system's console" $seen.Log
    Start-Sleep -Seconds 2
    Press ($tabs + @("ret")) | Out-Null
    $seen = Wait-Guests "guests: ready" 60
    Check $seen.Ok "the seventh icon started Guests" $seen.Log
    $seen = Wait-Guests "guests: cat /mnt/guests/vm/linux/about" 60
    Check $seen.Ok "Guests mounted the stick's partition and read the set's about file" $seen.Log
    Start-Sleep -Seconds 3
    Press @("ret") | Out-Null
    $seen = Wait-Guests "guests: (done|failed)" 300
    Check ($seen.Ok -and $seen.Log -match "guests: done" -and $seen.Log -match "guests: cp -r /mnt/guests/vm/linux /vm/linux" -and $seen.Log -match "guests: vm default linux 512") "Guests copied the set and wrote its start words" $seen.Log
    $def = Remote-As "testuser" "vm default linux"
    Check ($def -match "512") "vm default names the set's words" $def
    $start = Remote-As "testuser" "vm start linux"
    $vmId = ""
    if ($start -match "started (\d+) vm linux") { $vmId = $Matches[1] }
    Check ($vmId -ne "") "the taken-over set starts" $start
    if ($vmId -ne "") {
        $deadline = (Get-Date).AddSeconds(90)
        do {
            Start-Sleep -Seconds 3
            $out = Remote-As "testuser" "vm output $vmId 4000"
        } while ($out -notmatch "Run /init as init process" -and (Get-Date) -lt $deadline)
        Check ($out -match "Run /init as init process") "the guest's kernel booted to its init" (($out -split "`n" | Select-Object -Last 8) -join "`n")
        Remote-As "testuser" "vm stop $vmId" | Out-Null
    }
    # 6b: Guests started again mounts the stick and, closed with Esc at its list, unmounts it on the way out.
    Remote-As "testuser" "start /programs/guests/main.tmxl" | Out-Null
    $seen = Wait-Guests "guests: cat /mnt/guests/vm/linux/about" 60
    Check $seen.Ok "Guests started again mounted the stick and read the set's about file" $seen.Log
    Start-Sleep -Seconds 3
    Press @("esc") | Out-Null
    $deadline = (Get-Date).AddSeconds(30)
    do {
        Start-Sleep -Seconds 2
        $mounts = Remote-As "testuser" "mount"
    } while ($mounts -match "at /mnt/guests" -and (Get-Date) -lt $deadline)
    $log = Guests-Log
    Check ($mounts -notmatch "at /mnt/guests" -and $log -match "guests: umount guests") "Guests closed with Esc unmounted the stick" ($mounts + "`n" + $log)
} catch {
    Check $false "installer test stopped: $($_.Exception.Message)" ""
} finally {
    # 7: the normal boot from the container's disk; the stick images are removed.
    if ($stickBoot) {
        Server "docker exec $Container rm -f /data/stick.img /data/guests.img /data/usb" | Out-Null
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

if ($failures -eq 0) { Write-Output "OK: the stick's installer put TamXOs onto nvme0 with its own admin, and Guests took the stick's linux set over"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
