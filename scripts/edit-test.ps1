# Drives the editor on the local screen of tamxos-next through QMP: a throwaway user opens a program, maximizes it to the whole room of the screen, breaks it, saves, checks with an error and without, changes it through find, runs it and reads how the run ended, uses the terminal pane, and quits; the files and logs are checked over SSH. With -Screen <W>x<H> (3840x2160 for 4K) it all runs once on a start with that screen, and the instance starts normally afterwards.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2223,
    [string]$User = "tam",
    [string]$Container = "tamxos-next",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 180,
    [string]$Screen = "",
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
if ($Instance -ne "next") { throw "the edit test runs on tamxos-next only" }
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$identity = Get-SiteKey
$common = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $common
$scpOptions = @("-O", "-P", "$Port") + $common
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

# Remote with the output read as UTF-8, for text beyond ASCII.
function Remote-Utf8([string]$command) {
    $saved = [Console]::OutputEncoding
    try {
        [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
        return Remote $command
    } finally {
        [Console]::OutputEncoding = $saved
    }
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

# Steps that press the left button at x, y, move the pointer by dy with it held and let it go.
function Drag-Steps([int]$x, [int]$y, [int]$dy) {
    $steps = (Move-Steps -2100 -1300) + @("sleep 0.3") + (Move-Steps $x $y) + @("sleep 0.2")
    $press = @([ordered]@{ type = "btn"; data = [ordered]@{ down = $true; button = "left" } })
    $steps += Qmp-Line ([ordered]@{ execute = "input-send-event"; arguments = [ordered]@{ events = $press } })
    $steps += "sleep 0.2"
    $steps += (Move-Steps 0 $dy) + @("sleep 0.3")
    $release = @([ordered]@{ type = "btn"; data = [ordered]@{ down = $false; button = "left" } })
    $steps += Qmp-Line ([ordered]@{ execute = "input-send-event"; arguments = [ordered]@{ events = $release } })
    $steps += "sleep 0.2"
    return $steps
}

function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return ((& ssh $RemoteAlias $command 2>&1) -join "`n")
}

# Restarts the container, with a one-shot screen when one is named, and returns the log of that boot once it booted.
function Restart-Boot([string]$screen) {
    if ($screen -ne "") { Server "docker exec $Container sh -c 'echo $screen > /data/screen'" | Out-Null }
    $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
    Server "docker restart $Container" | Out-Null
    $deadline = (Get-Date).AddSeconds($BootSeconds)
    $log = ""
    do {
        Start-Sleep -Seconds 3
        $log = Server "docker logs --since $since $Container 2>&1"
    } while ($log -notmatch "TamXOs \S+ booted" -and (Get-Date) -lt $deadline)
    Start-Sleep -Seconds 5
    return $log
}

$name = "et" + (New-Secret 6)
$password = New-Secret 16
$userHome = "/home/$name"
$file = "$userHome/edtest/main.tmxl"
$created = $false
$loggedIn = $false
$tmp = [System.IO.Path]::GetTempPath()
$stage = Join-Path $tmp "tamxos-edit-test"
$bigLines = 30000
$program = "use `"/lib/sys.tmxl`"`n`nproc kmain(u: u64) -> u64 in boot`n    sys_print(`"hello from edit-test\n`")`n    return 3`nend`n"

$restarted = $false
try {
    if ($Screen -ne "") {
        $log = Restart-Boot $Screen
        $restarted = $true
        Check ($log -match "framebuffer \d+x\d+ at 0x[0-9a-f]+, scale \d of $Screen" -and $log -match "SELFTEST OK") "TamXOs booted on a screen of $Screen" $log
    }
    $boot = Server "docker logs $Container 2>&1"
    $fbW = 0
    $fbH = 0
    foreach ($m in [regex]::Matches($boot, "kernel: framebuffer (\d+)x(\d+)")) {
        $fbW = [int]$m.Groups[1].Value
        $fbH = [int]$m.Groups[2].Value
    }
    $probe = Invoke-Qmp @()
    if (-not $probe.Ok) {
        Check $false "QMP answers inside $Container" $probe.Output
        throw "no QMP"
    }
    Write-Output "OK: QMP answers inside $Container"
    $set = Remote "keymap us"
    Check ($set -match "keymap us") "tam set the layout us" $set

    # 1: a throwaway user with a program in its home logs in at the console and opens a shell window with Enter.
    $added = Remote "useradd $name $(Get-PasswordHash $password)"
    $created = $added -match "added user $name "
    Check $created "tam added $name" $added
    if (-not $created) { throw "no test user" }
    if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
    New-Item -ItemType Directory -Path (Join-Path $stage "edtest") -Force | Out-Null
    [System.IO.File]::WriteAllText((Join-Path (Join-Path $stage "edtest") "main.tmxl"), $program, (New-Object System.Text.UTF8Encoding $false))
    $bigText = -join (1..$bigLines | ForEach-Object { "line {0:D5}`n" -f $_ })
    [System.IO.File]::WriteAllText((Join-Path (Join-Path $stage "edtest") "big.txt"), $bigText, (New-Object System.Text.UTF8Encoding $false))
    [System.IO.File]::WriteAllText((Join-Path (Join-Path $stage "edtest") "crlf.txt"), "a`r`nb`r`n", (New-Object System.Text.UTF8Encoding $false))
    # scp runs in the staging folder with relative names, so no client sends a Windows path as a name.
    Push-Location $stage
    & scp @scpOptions -r "edtest" "${target}:$userHome/" 2>&1 | Out-Null
    Pop-Location
    Check ($LASTEXITCODE -eq 0) "the program went to $userHome/edtest" ""
    Remove-Item -Recurse -Force $stage
    Remote "chown $name $userHome/edtest" | Out-Null
    Remote "chown $name $userHome/edtest/big.txt" | Out-Null
    Remote "chown $name $userHome/edtest/crlf.txt" | Out-Null
    $own = Remote "chown $name $file"
    $ls = Remote "ls -l $userHome/edtest"
    Check ($ls -match "$name\s+\d+ main\.tmxl") "main.tmxl belongs to $name" "$own$ls"
    $login = Invoke-Qmp ((Key-Steps @("esc")) + (Pause 0.3) + (Key-Steps @("ret")) + (Pause 0.3) + (Type-Steps $name $true) + (Pause 0.3) + (Type-Steps $password $true) + (Pause 2) + (Key-Steps @("ret")) + (Pause 1))
    Check $login.Ok "QMP typed the login and opened a shell window" $login.Output
    $loggedIn = $login.Ok

    # 2: the editor starts from the shell window with the file as its argument and runs as the user.
    $start = Invoke-Qmp ((Type-Steps "start /programs/edit/main.tmxl edtest/main.tmxl" $true) + (Pause 8))
    Check $start.Ok "QMP typed start" $start.Output
    $ps = Remote "ps"
    $editId = if ($ps -match "(?m)^\s*(\d+)\s+$name\s+(wait|ready|running)\s+\d+%\s+\d+[KM] edit") { $Matches[1] } else { "0" }
    Check ($editId -ne "0") "ps shows edit running as $name" $ps

    # 2b: the editor is the second window, at 40,56 and 866 wide: its maximize button sits at x 884 to 893 of its title bar; maximized, it takes the whole room of the screen (M56b).
    $k = Invoke-Qmp ((Click-Steps 888 61) + (Pause 3))
    Check $k.Ok "the mouse clicked maximize of the editor" $k.Output
    $log = Remote "log $editId"
    $roomW = $fbW - 2
    $roomH = $fbH - 30
    Check (($log -match "edit: size (\d+)x(\d+)") -and ([int]$Matches[1] -eq $roomW) -and ([int]$Matches[2] -eq $roomH)) "the editor took the whole room of ${roomW}x${roomH} on the ${fbW}x${fbH} desktop" $log

    # 3: a line that does not parse at the end, line 7, saved with Ctrl+S.
    $k = Invoke-Qmp ((Key-Steps @("ctrl", "end")) + (Pause 0.3) + (Type-Steps "x y" $false) + (Pause 0.5) + (Key-Steps @("ctrl", "s")) + (Pause 2))
    Check $k.Ok "the broken line was typed and saved" $k.Output
    $cat = Remote "cat $file"
    Check ($cat -match "(?m)^x y\s*$" -and $cat -match "return 3") "the file holds the new line" $cat

    # 4: F6 checks and finds the error on line 7, which the editor's log names.
    $k = Invoke-Qmp ((Key-Steps @("f6")) + (Pause 4))
    Check $k.Ok "F6 pressed" $k.Output
    $log = Remote "log $editId"
    Check ($log -match "check: \S*edtest/main\.tmxl:7: ") "the check reports line 7" $log

    # 5: Backspace takes the line back, Ctrl+S and F6 again pass.
    $k = Invoke-Qmp ((Key-Steps @("backspace")) + (Key-Steps @("backspace")) + (Key-Steps @("backspace")) + (Pause 0.5) + (Key-Steps @("ctrl", "s")) + (Pause 2) + (Key-Steps @("f6")) + (Pause 4))
    Check $k.Ok "the line went, saved and checked" $k.Output
    $log = Remote "log $editId"
    Check ($log -match "check: ok") "the check passes" $log
    $cat = Remote "cat $file"
    Check ($cat -notmatch "x y") "the file lost the broken line" $cat

    # 6: Ctrl+F finds edit-test, typing replaces the selection, Ctrl+S saves.
    $k = Invoke-Qmp ((Key-Steps @("ctrl", "home")) + (Key-Steps @("ctrl", "f")) + (Pause 0.8) + (Type-Steps "edit-test" $true) + (Pause 1) + (Type-Steps "edited" $false) + (Pause 0.5) + (Key-Steps @("ctrl", "s")) + (Pause 2))
    Check $k.Ok "find and replace typed" $k.Output
    $cat = Remote "cat $file"
    Check ($cat -match "hello from edited") "the file says hello from edited" $cat

    # 6b: with the German layout a comment of umlauts and sharp s goes in as UTF-8; Left and Backspace take whole characters, Ctrl+S saves it.
    $de = Remote "keymap de"
    Check ($de -match "keymap de") "tam set the layout de" $de
    $keys = (Key-Steps @("ctrl", "end")) + (Key-Steps @("ret")) + (Key-Steps @("slash")) + (Key-Steps @("slash")) + (Key-Steps @("spc"))
    $keys += (Key-Steps @("apostrophe")) + (Key-Steps @("semicolon")) + (Key-Steps @("bracket_left")) + (Key-Steps @("minus"))
    $keys += (Key-Steps @("left")) + (Key-Steps @("backspace")) + (Pause 0.5) + (Key-Steps @("ctrl", "s")) + (Pause 2)
    $k = Invoke-Qmp $keys
    Check $k.Ok "the umlaut comment typed and saved" $k.Output
    $cat = Remote-Utf8 "cat $file"
    $comment = "-- $([char]0xE4)$([char]0xF6)$([char]0xDF)"
    Check ($cat -match [regex]::Escape($comment)) "the file ends with the comment '$comment' in UTF-8" $cat
    $us = Remote "keymap us"
    Check ($us -match "keymap us") "tam set the layout us again" $us

    # 7: F5 runs the program; its log has the output and the editor's log how it ended, as the debug console shows it.
    $k = Invoke-Qmp ((Key-Steps @("f5")) + (Pause 6))
    Check $k.Ok "F5 pressed" $k.Output
    $log = Remote "log $editId"
    $runId = if ($log -match "run: process (\d+)") { $Matches[1] } else { "0" }
    Check ($runId -ne "0") "the editor started the program" $log
    Check ($log -match "run: ended with code 3") "the debug console saw the end with code 3" $log
    $child = Remote "log $runId"
    Check ($child -match "hello from edited") "the program wrote hello from edited" $child
    $ps = Remote "ps"
    Check ($ps -match "(?m)^\s*$runId\s+$name\s+done 3\s") "ps shows the run done with 3" $ps

    # 8: F9 turns the pane from the debug console to the terminal, whose shell writes a file in the home.
    $k = Invoke-Qmp ((Key-Steps @("f9")) + (Pause 2) + (Type-Steps "write term.txt from the pane" $true) + (Pause 2))
    Check $k.Ok "the terminal took a command" $k.Output
    $cat = Remote "cat $userHome/term.txt"
    Check ($cat -match "from the pane") "the terminal's shell wrote term.txt" $cat

    # 9: Esc leaves the terminal, F10 ends the editor; ps shows it done.
    $k = Invoke-Qmp ((Key-Steps @("esc")) + (Pause 0.5) + (Key-Steps @("f10")) + (Pause 2))
    Check $k.Ok "F10 quit" $k.Output
    $ps = Remote "ps"
    Check ($ps -match "(?m)^\s*$editId\s+$name\s+done 0\s") "ps shows edit done with 0" $ps

    # 10: a file beyond the old 256 KiB opens; Ctrl+A, Ctrl+C, Ctrl+End and Ctrl+V double it through the clipboard of 1 MiB, the scroll bar's thumb dragged to the bottom shows the end, a click there and a q, Ctrl+S saves.
    $start = Invoke-Qmp ((Type-Steps "start /programs/edit/main.tmxl edtest/big.txt" $true) + (Pause 8))
    Check $start.Ok "QMP typed start of the editor on big.txt" $start.Output
    $ps = Remote "ps"
    $bigId = if ($ps -match "(?m)^\s*(\d+)\s+$name\s+(wait|ready|running)\s+\d+%\s+\d+[KM] edit") { $Matches[1] } else { "0" }
    Check ($bigId -ne "0") "ps shows the second editor as $name" $ps
    $k = Invoke-Qmp ((Click-Steps 888 61) + (Pause 3))
    $log = Remote "log $bigId"
    Check ($k.Ok -and $log -match "edit: size ${roomW}x${roomH}") "the second editor took the whole room" $log
    $k = Invoke-Qmp ((Key-Steps @("ctrl", "a")) + (Key-Steps @("ctrl", "c")) + (Pause 1) + (Key-Steps @("ctrl", "end")) + (Key-Steps @("ctrl", "v")) + (Pause 3))
    Check $k.Ok "Ctrl+A, Ctrl+C, Ctrl+End and Ctrl+V pressed" $k.Output
    # Maximized, the pixels start at 1,29; the bar is the text's last 10 columns and the thumb starts at the text's top, row 30.
    $barX = $roomW - 4
    $k = Invoke-Qmp ((Drag-Steps $barX 61 ($roomH + 40)) + (Pause 1) + (Click-Steps 280 64) + (Pause 0.5) + (Type-Steps "q" $false) + (Key-Steps @("ctrl", "s")) + (Pause 4))
    Check $k.Ok "the thumb dragged down, a click in the text, q typed and saved" $k.Output
    $log = Remote "log $bigId"
    Check ($log -match "saved \S*edtest/big\.txt") "the editor saved big.txt" $log
    $ls = Remote "ls -l $userHome/edtest"
    $want = 2 * $bigText.Length + 1
    Check ($ls -match "(?m)\s$want big\.txt") "big.txt holds both copies and the q, $want bytes" $ls
    # cat stops after 64 KiB, so the file comes back through scp.
    $bigCopy = Join-Path $tmp "tamxos-edit-test-big.txt"
    & scp @scpOptions "${target}:$userHome/edtest/big.txt" $bigCopy 2>&1 | Out-Null
    $lines = if (Test-Path $bigCopy) { [System.IO.File]::ReadAllLines($bigCopy) } else { @() }
    Remove-Item -Force $bigCopy -ErrorAction SilentlyContinue
    $qAt = -1
    for ($i = 0; $i -lt $lines.Count; $i++) { if ($lines[$i] -match "q") { $qAt = $i + 1; break } }
    Check ($qAt -gt 2 * $bigLines - 200) "the q sits on line $qAt of $(2 * $bigLines), near the end the thumb showed" ""
    $k = Invoke-Qmp ((Key-Steps @("f10")) + (Pause 2))
    $ps = Remote "ps"
    Check ($k.Ok -and $ps -match "(?m)^\s*$bigId\s+$name\s+done 0\s") "the second editor ended with 0" $ps

    # 11: a file with CR LF endings counts as unchanged when only opened, so F10 ends without a question; typed and saved, it keeps CR LF.
    $k = Invoke-Qmp ((Type-Steps "start /programs/edit/main.tmxl edtest/crlf.txt" $true) + (Pause 8) + (Key-Steps @("f10")) + (Pause 2))
    $ps = Remote "ps"
    $ids = [regex]::Matches($ps, "(?m)^\s*(\d+)\s+$name\s+.*\bedit\b") | ForEach-Object { [int]$_.Groups[1].Value }
    $crlfId = ($ids | Measure-Object -Maximum).Maximum
    Check ($k.Ok -and $ps -match "(?m)^\s*$crlfId\s+$name\s+done 0\s") "the editor opened crlf.txt and F10 ended it without a question" $ps
    $k = Invoke-Qmp ((Type-Steps "start /programs/edit/main.tmxl edtest/crlf.txt" $true) + (Pause 8) + (Type-Steps "x" $false) + (Key-Steps @("ctrl", "s")) + (Pause 3) + (Key-Steps @("f10")) + (Pause 2))
    Check $k.Ok "x typed into crlf.txt and saved" $k.Output
    $crlfCopy = Join-Path $tmp "tamxos-edit-test-crlf.txt"
    & scp @scpOptions "${target}:$userHome/edtest/crlf.txt" $crlfCopy 2>&1 | Out-Null
    $bytes = if (Test-Path $crlfCopy) { [System.IO.File]::ReadAllBytes($crlfCopy) } else { @() }
    Remove-Item -Force $crlfCopy -ErrorAction SilentlyContinue
    Check (($bytes -join ",") -eq "120,97,13,10,98,13,10") "crlf.txt holds xa CR LF b CR LF" ($bytes -join ",")
} catch {
    Write-Output "FAIL: $($_.Exception.Message)"
    $failures++
} finally {
    # A shell takes Esc as the start of a sequence and would eat the next byte, so Enter comes between.
    if ($loggedIn) { Invoke-Qmp ((Key-Steps @("esc")) + (Pause 0.3) + (Key-Steps @("ret")) + (Pause 0.3) + (Type-Steps "logout" $true) + (Pause 1)) | Out-Null }
    if ($created) {
        Remote "rm $file" | Out-Null
        Remote "rm $userHome/edtest/big.txt" | Out-Null
        Remote "rm $userHome/edtest/crlf.txt" | Out-Null
        Remote "rmdir $userHome/edtest" | Out-Null
        Remote "rm $userHome/term.txt" | Out-Null
        $gone = Remote "userdel $name"
        # userdel keeps the home, so the throwaway user's goes with it.
        Remote "rm -r /home/$name" | Out-Null
        Check ($gone -match "removed user $name") "userdel removed $name" $gone
    }
    if ($restarted) {
        $log = Restart-Boot ""
        Check ($log -match "SELFTEST OK") "TamXOs booted on its own screen again" $log
    }
}

if ($failures -eq 0) { Write-Output "OK: edit test passed"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
