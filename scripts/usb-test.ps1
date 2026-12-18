# Boots once with QEMU's xHCI controller, a USB keyboard, a tablet and a hub with a mouse behind it, checks the boot lines and usb, logs a throwaway user in on the local console with the USB keyboard, drags the window with the tablet and the mouse, plugs a second keyboard in and out, logs out and boots normally again.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 150,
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

$name = "ut" + (New-Secret 6)
$password = New-Secret 16
$userHome = "/home/$name"
$layout = ""
$created = $false
$loggedIn = $false
$usbBoot = $false

try {
    # 1: the one-shot boot with the USB set.
    $log = Restart-Boot $true
    $usbBoot = $true
    Check ($log -match "run-qemu: one-shot usb devices") "run-qemu attaches the USB set for one start" $log
    Check ($log -match "TamXOs \S+ booted") "TamXOs booted with the USB set" $log
    Check ($log -match "usb: xhci \S+ ports \d+ slots \d+ (msi|polled)") "the xHCI controller is up" (($log -split "`n" | Select-String "usb:|xhci") -join "`n")
    Check ($log -match "ps2: no controller") "the PS/2 controller is off, so all input comes through USB" (($log -split "`n" | Select-String "ps2:") -join "`n")
    # QEMU numbers its USB 2 ports after the four USB 3 ports, so its ports 1 to 4 are xHCI ports 5 to 8.
    Check ($log -match "usb: keyboard \S+ on xhci0 port 5\b") "the keyboard on port 5" (($log -split "`n" | Select-String "usb:") -join "`n")
    Check ($log -match "usb: tablet \S+ on xhci0 port 6\b") "the tablet on port 6" ""
    Check ($log -match "usb: hub \S+ on xhci0 port 7\b") "the hub on port 7" ""
    Check ($log -match "usb: mouse \S+ on xhci0 port 7\.1\b") "the mouse behind the hub on port 7.1" ""
    Check ($log -match "SELFTEST OK") "every selftest passed" (($log -split "`n" | Select-String "SELFTEST") -join "`n")
    if ($log -match "kernel: framebuffer (\d+)x(\d+)") {
        $script:screenW = [int]$Matches[1]
        $script:screenH = [int]$Matches[2]
    }
    $script:since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()

    # 2: the shell lists the devices.
    $list = Remote "usb"
    Check ($list -match "xhci0 1b36:000d ports \d+") "usb lists the controller" $list
    Check ($list -match "xhci0 port 5 keyboard") "usb lists the keyboard" $list
    Check ($list -match "xhci0 port 6 tablet") "usb lists the tablet" $list
    Check ($list -match "xhci0 port 7 hub") "usb lists the hub" $list
    Check ($list -match "xhci0 port 7\.1 mouse") "usb lists the mouse behind the hub" $list

    $probe = Invoke-Qmp @()
    if (-not $probe.Ok) {
        Check $false "QMP answers inside $Container" $probe.Output
        throw "no QMP"
    }

    # 3: a throwaway user logs in on the console with the USB keyboard.
    $shown = Remote "keymap"
    if ($shown -match "keymap (us|de)") { $layout = $Matches[1] }
    Remote "keymap us" | Out-Null
    $added = Remote "useradd $name $(Get-PasswordHash $password)"
    $created = $added -match "added user $name "
    Check $created "tam added $name" $added
    if (-not $created) { throw "the test user could not be created" }
    $loginPattern = "console: local login " + [regex]::Escape($name)
    $before = Count-Now $loginPattern
    $qmp = Console-Login $name $password
    Check $qmp.Ok "QMP typed the name and the password on the USB keyboard" $qmp.Output
    $seen = Wait-Line $loginPattern $before $LoginSeconds
    $loggedIn = $seen.Ok
    Check $seen.Ok "the USB keyboard logged '$name' in" $seen.Log
    if (-not $loggedIn) { throw "the console did not log in" }
    Start-Sleep -Seconds 1

    # 4: Enter opens a shell window, since a session starts with the empty desktop; a command typed on the USB keyboard runs in the user's home.
    Invoke-Qmp (Type-Steps "ukbd" "" $true) | Out-Null
    Start-Sleep -Seconds 1
    $qmp = Invoke-Qmp (Type-Steps "ukbd" "mkdir usbtest" $true)
    Check $qmp.Ok "QMP typed 'mkdir usbtest'" $qmp.Output
    Start-Sleep -Seconds 2
    $listing = Remote "ls -l $userHome"
    Check ($listing -match "(?m)^d\S{6} $name\s+\d+ usbtest\r?$") "$userHome/usbtest exists and belongs to $name" $listing

    # 5: the tablet drags the title bar from where the window opened, in the middle (M101), to 40,30 beyond the default corner.
    $openX = $homeX
    $openY = $homeY
    $opened = [regex]::Match((Log-Since $script:since), "desktop: window opened at (\d+),(\d+) size")
    if ($opened.Success) { $openX = [int]$opened.Groups[1].Value; $openY = [int]$opened.Groups[2].Value }
    $steps = @((Abs-Line ($openX + 100) ($openY + 6)), "sleep 0.2", (Button-Line "utab" $true), "sleep 0.2", (Abs-Line ($homeX + 140) ($homeY + 36)), "sleep 0.2", (Button-Line "utab" $false), "sleep 0.2")
    Window-Steps $steps "56,62 size 80x24" "the tablet dragging the title bar to +40,+30 beyond the corner"

    # 6: the mouse behind the hub drags it back from where the tablet left the pointer.
    $steps = @((Button-Line "umouse" $true), "sleep 0.2") + (Move-Steps (-40) (-30)) + @("sleep 0.2", (Button-Line "umouse" $false), "sleep 0.2")
    Window-Steps $steps "$homeX,$homeY size 80x24" "the mouse behind the hub dragging the window back"

    # 7: a second keyboard plugged in at run time is found, and its removal is noticed.
    $plugPattern = "usb: keyboard \S+ on xhci0 port 8\b"
    $before = Count-Now $plugPattern
    $qmp = Invoke-Qmp @(Qmp-Line ([ordered]@{ execute = "device_add"; arguments = [ordered]@{ driver = "usb-kbd"; id = "ukbd2"; bus = "xhci.0"; port = "4" } }))
    Check $qmp.Ok "QMP plugged a second keyboard into QEMU's port 4" $qmp.Output
    $seen = Wait-Line $plugPattern $before 15
    Check $seen.Ok "the second keyboard on port 8 is set up at run time" $seen.Log
    $list = Remote "usb"
    Check ($list -match "xhci0 port 8 keyboard") "usb lists the second keyboard" $list
    $removePattern = "usb: removed keyboard \S+ from xhci0 port 8\b"
    $before = Count-Now $removePattern
    $qmp = Invoke-Qmp @(Qmp-Line ([ordered]@{ execute = "device_del"; arguments = [ordered]@{ id = "ukbd2" } }))
    Check $qmp.Ok "QMP pulled the second keyboard" $qmp.Output
    $seen = Wait-Line $removePattern $before 15
    Check $seen.Ok "the removal of the second keyboard is logged" $seen.Log
    $list = Remote "usb"
    Check ($list -notmatch "xhci0 port 8 ") "usb no longer lists port 8" $list

    # 8: logout on the USB keyboard locks the console.
    $logoutPattern = "console: local logout"
    $before = Count-Now $logoutPattern
    $qmp = Invoke-Qmp (Type-Steps "ukbd" "logout" $true)
    Check $qmp.Ok "QMP typed 'logout'" $qmp.Output
    $seen = Wait-Line $logoutPattern $before 10
    Check $seen.Ok "logout gives '$logoutPattern'" $seen.Log
    if ($seen.Ok) { $loggedIn = $false }
} catch {
    Check $false "usb test stopped: $($_.Exception.Message)" ""
} finally {
    if ($loggedIn) {
        try { Invoke-Qmp (Type-Steps "ukbd" "logout" $true) | Out-Null; Start-Sleep -Seconds 2 } catch { }
    }
    if ($created) {
        Remote "rmdir $userHome/usbtest" | Out-Null
        Remote "rmdir $userHome/.ssh" | Out-Null
        # The shell of the console session kept its lines in the home (M65).
        Remote "rm $userHome/.history" | Out-Null
        $rmdir = Remote "rmdir $userHome"
        Check ($rmdir -match "removed directory $([regex]::Escape($userHome))") "tam removed $userHome" $rmdir
        $del = Remote "userdel $name"
        # userdel keeps the home, so the throwaway user's goes with it.
        Remote "rm -r /home/$name" | Out-Null
        Check ($del -match "removed user $name") "tam removed $name" $del
    }
    if ($layout -ne "") { Remote "keymap $layout" | Out-Null }
    # 9: the normal boot, without the USB set.
    if ($usbBoot) {
        $log = Restart-Boot $false
        Check ($log -match "TamXOs \S+ booted" -and $log -notmatch "one-shot usb") "the next start boots normally without the USB set" (($log -split "`n" | Select-Object -Last 20) -join "`n")
        Check ($log -match "usb: no xhci controller") "without the USB set no controller is found" (($log -split "`n" | Select-String "usb:") -join "`n")
    }
}

if ($failures -eq 0) { Write-Output "OK: USB keyboard, tablet and the mouse behind a hub work on the local console"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
