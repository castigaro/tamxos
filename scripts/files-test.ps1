# Drives the file manager on the local screen of tamxos-next through QMP: a throwaway user logs in, starts it, makes a directory, copies, moves, renames and deletes with the keys, and the files are checked over SSH after each step.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2223,
    [string]$User = "tam",
    [string]$Container = "tamxos-next",
    [int]$TimeoutSeconds = 20,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
if ($Instance -ne "next") { throw "the files test runs on tamxos-next only" }
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$identity = Get-SiteKey
$common = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $common
$target = "$User@$ServerHost"
$alphabet = "abcdefghijklmnopqrstuvwxyz0123456789"
$iterations = 10000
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

# The server takes one SSH session per client slot; a connection right after another may be dropped, so an empty answer is retried.
function Remote([string]$command) {
    $out = ""
    for ($try = 1; $try -le 3; $try++) {
        $out = (& ssh @sshOptions $target $command 2>&1 | Out-String)
        if ($out.Trim() -ne "") { return $out }
        Start-Sleep -Seconds 3
    }
    return $out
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

# Steps that press and release one key, or a chord of keys, by QEMU qcodes and give the guest time to take the bytes.
function Key-Steps([string[]]$qcodes) {
    $keys = @()
    foreach ($q in $qcodes) { $keys += [ordered]@{ type = "qcode"; data = $q } }
    $command = [ordered]@{ execute = "send-key"; arguments = [ordered]@{ keys = $keys } }
    return @((Qmp-Line $command), "sleep 0.06")
}

$special = @{ ' ' = 'spc'; '/' = 'slash'; '.' = 'dot'; '-' = 'minus' }
# Steps that type text of a-z, 0-9, space, slash, dot and minus with the us layout.
function Type-Steps([string]$text, [bool]$enter) {
    $steps = @()
    foreach ($c in $text.ToCharArray()) {
        if ($special.ContainsKey([string]$c)) { $steps += Key-Steps @($special[[string]$c]) }
        elseif (($c -ge 'a' -and $c -le 'z') -or ($c -ge '0' -and $c -le '9')) { $steps += Key-Steps @([string]$c) }
        else { throw "cannot type '$c'" }
    }
    if ($enter) { $steps += Key-Steps @("ret") }
    return $steps
}

function Pause([double]$seconds) { return @("sleep $seconds") }

# Steps that move the PS/2 pointer by dx, dy in pieces of at most 100 per axis.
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

# Steps that click the left button at x, y: large moves up and left first end at 0,0 wherever the pointer was.
function Click-Steps([int]$x, [int]$y) {
    $steps = (Move-Steps -2100 -1300) + @("sleep 0.3") + (Move-Steps $x $y) + @("sleep 0.2")
    foreach ($down in @($true, $false)) {
        $events = @([ordered]@{ type = "btn"; data = [ordered]@{ down = $down; button = "left" } })
        $steps += Qmp-Line ([ordered]@{ execute = "input-send-event"; arguments = [ordered]@{ events = $events } })
        $steps += "sleep 0.1"
    }
    return $steps
}

$name = "ft" + (New-Secret 6)
$password = New-Secret 16
$userHome = "/home/$name"
$created = $false
$loggedIn = $false
$textA = "alpha " + (New-Secret 24)
$textB = "beta " + (New-Secret 40)

try {
    $probe = Invoke-Qmp @()
    if (-not $probe.Ok) {
        Check $false "QMP answers inside $Container" $probe.Output
        throw "no QMP"
    }
    Write-Output "OK: QMP answers inside $Container"
    $set = Remote "keymap us"
    Check ($set -match "keymap us") "tam set the layout us" $set

    # 1: a throwaway user with a locally computed hash logs in at the console and opens a shell window with Enter.
    $added = Remote "useradd $name $(Get-PasswordHash $password)"
    $created = $added -match "added user $name "
    Check $created "tam added $name" $added
    if (-not $created) { throw "no test user" }
    $login = Invoke-Qmp ((Key-Steps @("esc")) + (Pause 0.3) + (Key-Steps @("ret")) + (Pause 0.3) + (Type-Steps $name $true) + (Pause 0.3) + (Type-Steps $password $true) + (Pause 2) + (Key-Steps @("ret")) + (Pause 1))
    Check $login.Ok "QMP typed the login and opened a shell window" $login.Output
    $loggedIn = $login.Ok

    # 2: the file manager starts from the shell window and runs as the user.
    $start = Invoke-Qmp ((Type-Steps "start /programs/files/main.tmxl" $true) + (Pause 5))
    Check $start.Ok "QMP typed start" $start.Output
    $ps = Remote "ps"
    Check ($ps -match "\s$name\s+(wait|ready|running)\s+\d+%\s+\d+[KM] files") "ps shows files running as $name" $ps

    # 3: F7 makes a directory in the home.
    $k = Invoke-Qmp ((Key-Steps @("f7")) + (Pause 0.8) + (Type-Steps "fmdir" $true) + (Pause 1.5))
    Check $k.Ok "F7 typed fmdir" $k.Output
    $ls = Remote "ls -l $userHome"
    Check ($ls -match "drwxr-x $name\s+0 fmdir") "fmdir exists in $userHome" $ls

    # 4: two files written over SSH, read again with Ctrl+R; the right pane goes to the home through the bookmarks and into fmdir.
    $w = Remote "write $userHome/a.txt $textA"
    Check ($w -match "wrote \d+ bytes to") "tam wrote a.txt" $w
    $w = Remote "write $userHome/b.txt $textB"
    Check ($w -match "wrote \d+ bytes to") "tam wrote b.txt" $w
    # The shell window's history file (M65) would come first in the home's listing and take the keys meant for a.txt.
    Remote "rm $userHome/.history" | Out-Null
    $k = Invoke-Qmp ((Key-Steps @("ctrl", "r")) + (Pause 1) + (Key-Steps @("tab")) + (Pause 0.3) + (Key-Steps @("ctrl", "b")) + (Pause 0.8) + (Key-Steps @("down")) + (Key-Steps @("down")) + (Key-Steps @("ret")) + (Pause 1) + (Key-Steps @("ret")) + (Pause 1))
    Check $k.Ok "the right pane entered fmdir through the bookmarks" $k.Output

    # 5: F5 copies a.txt from the home into fmdir.
    $k = Invoke-Qmp ((Key-Steps @("tab")) + (Pause 0.3) + (Key-Steps @("down")) + (Pause 0.3) + (Key-Steps @("f5")) + (Pause 0.8) + (Key-Steps @("ret")) + (Pause 2))
    Check $k.Ok "F5 copied a.txt" $k.Output
    $cat = Remote "cat $userHome/fmdir/a.txt"
    Check ($cat -match [regex]::Escape($textA)) "fmdir/a.txt holds the text of a.txt" $cat
    $cat = Remote "cat $userHome/a.txt"
    Check ($cat -match [regex]::Escape($textA)) "a.txt is still there" $cat

    # 6: F6 moves b.txt into fmdir.
    $k = Invoke-Qmp ((Key-Steps @("down")) + (Pause 0.3) + (Key-Steps @("f6")) + (Pause 0.8) + (Key-Steps @("ret")) + (Pause 2))
    Check $k.Ok "F6 moved b.txt" $k.Output
    $cat = Remote "cat $userHome/fmdir/b.txt"
    Check ($cat -match [regex]::Escape($textB)) "fmdir/b.txt holds the text of b.txt" $cat
    $ls = Remote "ls -l $userHome"
    Check (($ls -notmatch " b\.txt") -and ($ls -match " a\.txt")) "b.txt left the home, a.txt stayed" $ls

    # 7: with both panes in fmdir, F6 renames a.txt to c.txt.
    $k = Invoke-Qmp ((Key-Steps @("home")) + (Pause 0.3) + (Key-Steps @("ret")) + (Pause 1) + (Key-Steps @("f6")) + (Pause 0.8) + (Key-Steps @("backspace")) + (Key-Steps @("backspace")) + (Key-Steps @("backspace")) + (Key-Steps @("backspace")) + (Key-Steps @("backspace")) + (Type-Steps "c.txt" $true) + (Pause 2))
    Check $k.Ok "F6 renamed a.txt to c.txt" $k.Output
    $ls = Remote "ls -l $userHome/fmdir"
    Check (($ls -match " c\.txt") -and ($ls -notmatch " a\.txt")) "fmdir holds c.txt and no a.txt" $ls
    $cat = Remote "cat $userHome/fmdir/c.txt"
    Check ($cat -match [regex]::Escape($textA)) "c.txt holds the text of a.txt" $cat

    # 8: F8 deletes b.txt after the question.
    $k = Invoke-Qmp ((Key-Steps @("home")) + (Pause 0.3) + (Key-Steps @("f8")) + (Pause 0.8) + (Key-Steps @("ret")) + (Pause 2))
    Check $k.Ok "F8 deleted the entry under the cursor" $k.Output
    $ls = Remote "ls -l $userHome/fmdir"
    Check (($ls -match "1 entries") -and ($ls -match " c\.txt")) "fmdir keeps c.txt alone" $ls

    # 8b: the left pane, in fmdir since step 7, goes up through the .. button at the right of its path row; F7 then makes updir in the home. Files is the second window, at 40,56, its pixels from 41,69; the left pane's button spans 347 to 374 and 18 to 29 of them.
    $k = Invoke-Qmp ((Click-Steps 401 93) + (Pause 1) + (Key-Steps @("f7")) + (Pause 0.8) + (Type-Steps "updir" $true) + (Pause 1.5))
    Check $k.Ok "the .. button clicked and F7 typed updir" $k.Output
    $ls = Remote "ls -l $userHome"
    Check ($ls -match "drwxr-x $name\s+0 updir") "updir was made in $userHome, so the pane went up" $ls

    # 9: F10 ends the program; ps shows it done.
    $k = Invoke-Qmp ((Key-Steps @("f10")) + (Pause 2))
    Check $k.Ok "F10 quit" $k.Output
    $ps = Remote "ps"
    Check ($ps -match "\s$name\s+done 0\s") "ps shows files done with 0" $ps
} catch {
    Write-Output "FAIL: $($_.Exception.Message)"
    $failures++
} finally {
    # A shell takes Esc as the start of a sequence and would eat the next byte, so Enter comes between.
    if ($loggedIn) { Invoke-Qmp ((Key-Steps @("esc")) + (Pause 0.3) + (Key-Steps @("ret")) + (Pause 0.3) + (Type-Steps "logout" $true) + (Pause 1)) | Out-Null }
    if ($created) {
        Remote "rm $userHome/fmdir/c.txt" | Out-Null
        Remote "rm $userHome/fmdir/b.txt" | Out-Null
        Remote "rm $userHome/fmdir/a.txt" | Out-Null
        Remote "rmdir $userHome/fmdir" | Out-Null
        Remote "rmdir $userHome/updir" | Out-Null
        Remote "rm $userHome/a.txt" | Out-Null
        Remote "rm $userHome/b.txt" | Out-Null
        Remote "rm $userHome/c.txt" | Out-Null
        $gone = Remote "userdel $name"
        # userdel keeps the home, so the throwaway user's goes with it.
        Remote "rm -r /home/$name" | Out-Null
        Check ($gone -match "removed user $name") "userdel removed $name" $gone
    }
}

if ($failures -eq 0) { Write-Output "OK: files test passed"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
