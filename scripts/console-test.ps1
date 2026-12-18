# Drives the emulated PS/2 keyboard and mouse through QMP inside the container: logs a throwaway user in on the local console, types a command, moves and resizes the window, logs out, then removes the user and restores the layout.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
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
# Window geometry of kernel/desktop.tmxl (docs/kernel/m16b-design.md): outer size cols * 8 + 4 by rows * 10 + 22, title bar y + 1 .. y + 12, bottom bar y + h - 7 .. y + h - 2.
$homeX = 16
$homeY = 32
$homeCols = 80
$homeRows = 24
$screenW = 1024
$screenH = 768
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

# Remote with the output read as UTF-8, for names beyond ASCII.
function Remote-Utf8([string]$command) {
    $saved = [Console]::OutputEncoding
    try {
        [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
        return Remote $command
    } finally {
        [Console]::OutputEncoding = $saved
    }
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

# Steps that press and release one key by its QEMU qcode and give the guest time to take the bytes.
function Key-Steps([string]$qcode) {
    $command = [ordered]@{ execute = "send-key"; arguments = [ordered]@{ keys = @([ordered]@{ type = "qcode"; data = $qcode }) } }
    return @((Qmp-Line $command), "sleep 0.04")
}

# Steps that type text of a-z, 0-9 and spaces, with the us layout.
function Type-Steps([string]$text, [bool]$enter) {
    $steps = @()
    foreach ($c in $text.ToCharArray()) {
        if ($c -eq ' ') { $steps += Key-Steps "spc" }
        elseif (($c -ge 'a' -and $c -le 'z') -or ($c -ge '0' -and $c -le '9')) { $steps += Key-Steps ([string]$c) }
        else { throw "cannot type '$c'" }
    }
    if ($enter) { $steps += Key-Steps "ret" }
    return $steps
}

# Steps that move the pointer by dx, dy in pieces of at most 100 per axis, so every PS/2 packet carries the whole piece.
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
        $steps += Qmp-Line ([ordered]@{ execute = "input-send-event"; arguments = [ordered]@{ events = $events } })
        $steps += "sleep 0.04"
        $doneX = $toX
        $doneY = $toY
    }
    return $steps
}

function Button-Steps([bool]$down) {
    $events = @([ordered]@{ type = "btn"; data = [ordered]@{ down = $down; button = "left" } })
    return @((Qmp-Line ([ordered]@{ execute = "input-send-event"; arguments = [ordered]@{ events = $events } })), "sleep 0.1")
}

# Steps that put the pointer at x, y: large moves up and left end at 0,0, wherever it was; the pause keeps the console from adding the next moves to them before the clamp.
function Point-Steps([int]$x, [int]$y) {
    return (Move-Steps (-$screenW - 100) (-$screenH - 100)) + @("sleep 0.3") + (Move-Steps $x $y)
}

# Presses the left button at x, y, drags by dx, dy and releases it.
function Drag([int]$x, [int]$y, [int]$dx, [int]$dy) {
    $steps = (Point-Steps $x $y) + @("sleep 0.1") + (Button-Steps $true) + (Move-Steps $dx $dy) + @("sleep 0.1") + (Button-Steps $false)
    return Invoke-Qmp $steps
}

function Win-H([int]$rows) { return $rows * 10 + 22 }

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

# The geometry of the test's own window as the log last reported it, or the default before the first move: only lines since the test began count, since another session before it (a user who maximized a window, 0.56.1) would be taken for the test's fresh window otherwise.
function Get-Geometry {
    $log = Server "docker logs --since $script:since $Container 2>&1"
    $at = $log.LastIndexOf("kernel: entered kmain")
    if ($at -ge 0) { $log = $log.Substring($at) }
    $found = [regex]::Matches($log, "desktop: window at (\d+),(\d+) size (\d+)x(\d+)")
    if ($found.Count -eq 0) {
        # Before the first move, where the first shell window opened (M101 opens it in the middle).
        $opened = [regex]::Matches($log, "desktop: window opened at (\d+),(\d+) size (\d+)x(\d+)")
        if ($opened.Count -eq 0) { return [pscustomobject]@{ X = $homeX; Y = $homeY; Cols = $homeCols; Rows = $homeRows } }
        $first = $opened[0]
        return [pscustomobject]@{ X = [int]$first.Groups[1].Value; Y = [int]$first.Groups[2].Value; Cols = [int]$first.Groups[3].Value; Rows = [int]$first.Groups[4].Value }
    }
    $last = $found[$found.Count - 1]
    return [pscustomobject]@{ X = [int]$last.Groups[1].Value; Y = [int]$last.Groups[2].Value; Cols = [int]$last.Groups[3].Value; Rows = [int]$last.Groups[4].Value }
}

# Drags the window with the console's mouse and checks the reported geometry.
function Drag-Window([int]$x, [int]$y, [int]$dx, [int]$dy, [string]$expect, [string]$what) {
    $pattern = [regex]::Escape("desktop: window at $expect")
    $before = Count-Now $pattern
    $qmp = Drag $x $y $dx $dy
    Check $qmp.Ok "QMP took the drag for $what" $qmp.Output
    $seen = Wait-Line $pattern $before 10
    Check $seen.Ok "$what reported 'desktop: window at $expect'" $seen.Log
}

# Moves the window back to its default corner first, so the default size always fits, then resizes it.
function Restore-Geometry {
    $g = Get-Geometry
    if ($g.X -ne $homeX -or $g.Y -ne $homeY) {
        Drag-Window ($g.X + 100) ($g.Y + 6) ($homeX - $g.X) ($homeY - $g.Y) "$homeX,$homeY size $($g.Cols)x$($g.Rows)" "moving the window back"
    }
    if ($g.Cols -ne $homeCols -or $g.Rows -ne $homeRows) {
        Drag-Window ($homeX + 100) ($homeY + (Win-H $g.Rows) - 4) (($homeCols - $g.Cols) * 8) (($homeRows - $g.Rows) * 10) "$homeX,$homeY size ${homeCols}x$homeRows" "resizing the window back"
    }
}

# Logs in on the status bar line: Esc clears a half-typed line, Enter opens the login prompt, then the name and the password, each confirmed with Enter.
function Console-Login([string]$name, [string]$password) {
    $steps = (Key-Steps "esc") + @("sleep 0.3") + (Key-Steps "ret") + @("sleep 0.3") + (Type-Steps $name $true) + @("sleep 0.3") + (Type-Steps $password $true)
    return Invoke-Qmp $steps
}

$name = "ct" + (New-Secret 6)
$password = New-Secret 16
$userHome = "/home/$name"
$since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
$layout = ""
$created = $false
$loggedIn = $false

try {
    # 1: the PS/2 controller found both devices in the current boot.
    $boot = Server "docker logs --tail 5000 $Container 2>&1"
    $at = $boot.LastIndexOf("kernel: entered kmain")
    if ($at -ge 0) { $boot = $boot.Substring($at) }
    Check ($boot -match "ps2: keyboard ok, mouse ok, wheel") "the boot log reports 'ps2: keyboard ok, mouse ok, wheel'" (($boot -split "`n" | Select-String "ps2:") -join "`n")

    $probe = Invoke-Qmp @()
    if (-not $probe.Ok) {
        Check $false "QMP answers inside $Container (bash, /dev/tcp and port 4444)" $probe.Output
        throw "no QMP"
    }
    Write-Output "OK: QMP answers inside $Container"

    # 2: the layout is remembered and set to us, so the qcodes type what they name.
    $shown = Remote "keymap"
    if ($shown -match "keymap (us|de)") { $layout = $Matches[1] }
    Check ($layout -ne "") "keymap shows the layout ($layout)" $shown
    $set = Remote "keymap us"
    Check ($set -match "keymap us") "tam set the layout us" $set

    # 3: a throwaway user with a locally computed hash.
    $added = Remote "useradd $name $(Get-PasswordHash $password)"
    $created = $added -match "added user $name "
    Check ($created -and $added -notmatch "useradd: ") "tam added $name with a locally computed hash" $added
    if (-not $created) { throw "the test user could not be created" }

    # 4: a wrong password fails, and the line resets two seconds later.
    $failPattern = "console: local login failed"
    $before = Count-Now $failPattern
    $qmp = Console-Login $name ($password + "x")
    Check $qmp.Ok "QMP typed the name and a wrong password" $qmp.Output
    $seen = Wait-Line $failPattern $before $LoginSeconds
    Check $seen.Ok "a wrong password gives '$failPattern'" $seen.Log
    Start-Sleep -Seconds 3

    # 5: the right password logs the user in.
    $loginPattern = "console: local login " + [regex]::Escape($name)
    $before = Count-Now $loginPattern
    $qmp = Console-Login $name $password
    Check $qmp.Ok "QMP typed the name and the password" $qmp.Output
    $seen = Wait-Line $loginPattern $before $LoginSeconds
    $loggedIn = $seen.Ok
    Check $seen.Ok "the right password gives 'console: local login $name' (fails with 'desktop in use' while another user's viewer is open)" $seen.Log
    if (-not $loggedIn) { throw "the console did not log in" }
    Start-Sleep -Seconds 1

    # The session begins with the empty desktop; Enter opens the shell window.
    $qmp = Invoke-Qmp (Key-Steps "ret")
    Check $qmp.Ok "QMP opened the shell window with Enter" $qmp.Output
    Start-Sleep -Seconds 1

    # 6: a command typed on the local keyboard runs in the user's home.
    $qmp = Invoke-Qmp (Type-Steps "mkdir consoletest" $true)
    Check $qmp.Ok "QMP typed 'mkdir consoletest'" $qmp.Output
    Start-Sleep -Seconds 2
    $listing = Remote "ls -l $userHome"
    Check ($listing -match "(?m)^d\S{6} $name\s+\d+ consoletest\r?$") "$userHome/consoletest exists and belongs to $name" $listing

    # 6b: with the German layout the umlauts and sharp s go in as UTF-8 and Backspace takes a whole character; the name is typed again to remove it.
    $de = Remote "keymap de"
    Check ($de -match "keymap de") "tam set the layout de" $de
    $umlauts = "$([char]0xE4)$([char]0xF6)$([char]0xFC)$([char]0xDF)"
    $umlautKeys = (Key-Steps "apostrophe") + (Key-Steps "semicolon") + (Key-Steps "bracket_left") + (Key-Steps "minus")
    $qmp = Invoke-Qmp ((Type-Steps "mkdir " $false) + $umlautKeys + (Key-Steps "apostrophe") + (Key-Steps "backspace") + (Key-Steps "ret"))
    Check $qmp.Ok "QMP typed 'mkdir' with four umlaut keys and a Backspace" $qmp.Output
    Start-Sleep -Seconds 2
    $listing = Remote-Utf8 "ls -l $userHome"
    Check ($listing -match "(?m) $umlauts\r?$") "$userHome/$umlauts exists" $listing
    $qmp = Invoke-Qmp ((Type-Steps "rmdir " $false) + $umlautKeys + (Key-Steps "ret"))
    Check $qmp.Ok "QMP typed 'rmdir' with the umlauts" $qmp.Output
    Start-Sleep -Seconds 2
    $listing = Remote-Utf8 "ls -l $userHome"
    Check ($listing -notmatch $umlauts -and $listing -match "consoletest") "rmdir typed with the umlauts removed it" $listing
    $set = Remote "keymap us"
    Check ($set -match "keymap us") "tam set the layout us again" $set

    # 7-9: move and resize with the mouse, from the default geometry, and restore it.
    $start = Get-Geometry
    if ($start.X -ne $homeX -or $start.Y -ne $homeY -or $start.Cols -ne $homeCols -or $start.Rows -ne $homeRows) {
        Write-Output "NOTE: the window was at $($start.X),$($start.Y) size $($start.Cols)x$($start.Rows); restoring the default first"
        Restore-Geometry
    }
    Drag-Window ($homeX + 100) ($homeY + 6) 40 30 "56,62 size 80x24" "dragging the title bar by +40,+30"
    Drag-Window (56 + 100) (62 + (Win-H 24) - 4) (-80) (-50) "56,62 size 70x19" "dragging the bottom bar by -80,-50"
    Restore-Geometry
    $end = Get-Geometry
    Check ($end.X -eq $homeX -and $end.Y -eq $homeY -and $end.Cols -eq $homeCols -and $end.Rows -eq $homeRows) "the window is back at $homeX,$homeY size ${homeCols}x$homeRows" "geometry $($end.X),$($end.Y) size $($end.Cols)x$($end.Rows)"

    # 10: logout ends the session and locks the console.
    $logoutPattern = "console: local logout"
    $before = Count-Now $logoutPattern
    $qmp = Invoke-Qmp (Type-Steps "logout" $true)
    Check $qmp.Ok "QMP typed 'logout'" $qmp.Output
    $seen = Wait-Line $logoutPattern $before 10
    Check $seen.Ok "logout gives '$logoutPattern'" $seen.Log
    if ($seen.Ok) { $loggedIn = $false }
} catch {
    Check $false "console test stopped: $($_.Exception.Message)" ""
} finally {
    # 11: leave no session, no user and no changed layout behind.
    if ($loggedIn) {
        try {
            Restore-Geometry
            $erase = @()
            for ($i = 0; $i -lt 30; $i++) { $erase += Key-Steps "backspace" }
            Invoke-Qmp ($erase + (Type-Steps "logout" $true)) | Out-Null
            Start-Sleep -Seconds 2
        } catch { }
    }
    if ($created) {
        Remote "rmdir $userHome/consoletest" | Out-Null
        Remote "rmdir $userHome/$([char]0xE4)$([char]0xF6)$([char]0xFC)$([char]0xDF)" | Out-Null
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
    if ($layout -ne "") {
        $back = Remote "keymap $layout"
        Check ($back -match "keymap $layout") "the layout is $layout again" $back
    }
}

if ($failures -eq 0) { Write-Output "OK: the local console logs in, types, drags the window and logs out"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
