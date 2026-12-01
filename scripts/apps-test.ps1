# Drives the viewer, the calculator and the clock on the local screen of tamxos-next through QMP: a throwaway user logs in with Tab between name and password, works each program with the keys and reads its log over SSH, view starts the viewer from the shell, the file manager starts it with F3 and is maximized with the mouse, and the viewer is refused the memory for a file while another program holds it; keys.tmxl logs raw keys with press and release, fm.tmxl plays notes on the FM synthesizer, and mouse.tmxl takes the mouse.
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
if ($Instance -ne "next") { throw "the apps test runs on tamxos-next only" }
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

# The comma keeps the one step an array, or a list that starts with a pause would be joined into one string.
function Pause([double]$seconds) { return ,@("sleep $seconds") }

# Steps that hold one key down for the given seconds, so a program with raw keys sees a press and, later, the release.
function Hold-Steps([string]$qcode, [double]$seconds) {
    $steps = @()
    foreach ($down in @($true, $false)) {
        $events = @([ordered]@{ type = "key"; data = [ordered]@{ down = $down; key = [ordered]@{ type = "qcode"; data = $qcode } } })
        $steps += Qmp-Line ([ordered]@{ execute = "input-send-event"; arguments = [ordered]@{ events = $events } })
        if ($down) { $steps += "sleep $seconds" }
    }
    return $steps + @("sleep 0.3")
}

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

# Steps that press or release the left button where the pointer is.
function Button-Steps([bool]$down) {
    $events = @([ordered]@{ type = "btn"; data = [ordered]@{ down = $down; button = "left" } })
    return @((Qmp-Line ([ordered]@{ execute = "input-send-event"; arguments = [ordered]@{ events = $events } })), "sleep 0.1")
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

$name = "at" + (New-Secret 6)
$password = New-Secret 16
$userHome = "/home/$name"
$created = $false
$loggedIn = $false
$noteText = "note " + (New-Secret 20)
$scpOptions = @("-O", "-P", "$Port") + $common
$bmpLocal = Join-Path ([System.IO.Path]::GetTempPath()) ("apps-test-" + (New-Secret 8) + ".bmp")

# A 24-bit BMP of 64 x 48 from the bottom: red grows to the right, green to the top.
function Write-TestBmp([string]$path) {
    $w = 64; $h = 48; $stride = $w * 3; $size = 54 + $stride * $h
    $b = New-Object byte[] $size
    $b[0] = 0x42; $b[1] = 0x4D
    [BitConverter]::GetBytes([uint32]$size).CopyTo($b, 2)
    [BitConverter]::GetBytes([uint32]54).CopyTo($b, 10)
    [BitConverter]::GetBytes([uint32]40).CopyTo($b, 14)
    [BitConverter]::GetBytes([int32]$w).CopyTo($b, 18)
    [BitConverter]::GetBytes([int32]$h).CopyTo($b, 22)
    [BitConverter]::GetBytes([uint16]1).CopyTo($b, 26)
    [BitConverter]::GetBytes([uint16]24).CopyTo($b, 28)
    for ($y = 0; $y -lt $h; $y++) {
        for ($x = 0; $x -lt $w; $x++) {
            $at = 54 + $y * $stride + $x * 3
            $b[$at] = 0x40; $b[$at + 1] = [byte]($y * 5); $b[$at + 2] = [byte]($x * 4)
        }
    }
    [System.IO.File]::WriteAllBytes($path, $b)
}

# The id of the newest live process of the user running the program.
function Find-Process([string]$program) {
    $ps = Remote "ps"
    $id = ""
    foreach ($line in ($ps -split "`n")) {
        if ($line -match "^\s*(\d+)\s+$name\s+(wait|ready|running|sleep)\s.*\s$program(\s|$)") { $id = $Matches[1] }
    }
    return $id
}

function Ends-Done([string]$id) {
    $ps = Remote "ps"
    return [pscustomobject]@{ Ok = ($ps -match "(?m)^\s*$id\s+$name\s+done 0\s"); Output = $ps }
}

try {
    $probe = Invoke-Qmp @()
    if (-not $probe.Ok) {
        Check $false "QMP answers inside $Container" $probe.Output
        throw "no QMP"
    }
    Write-Output "OK: QMP answers inside $Container"
    $set = Remote "keymap us"
    Check ($set -match "keymap us") "tam set the layout us" $set

    # 1: a throwaway user logs in at the console and opens a shell window; tam puts a text, a PPM and a BMP into its home.
    $added = Remote "useradd $name $(Get-PasswordHash $password)"
    $created = $added -match "added user $name "
    Check $created "tam added $name" $added
    if (-not $created) { throw "no test user" }
    $w = Remote "write $userHome/note.txt $noteText"
    Check ($w -match "wrote \d+ bytes to") "tam wrote note.txt" $w
    $w = Remote "write $userHome/pic.ppm P3 2 2 255 255 0 0 0 255 0 0 0 255 255 255 255"
    Check ($w -match "wrote \d+ bytes to") "tam wrote pic.ppm" $w
    Write-TestBmp $bmpLocal
    & scp @scpOptions $bmpLocal "${target}:$userHome/pic.bmp" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "scp uploaded pic.bmp" "scp exit code $LASTEXITCODE"
    $login = Invoke-Qmp ((Key-Steps @("esc")) + (Pause 0.3) + (Key-Steps @("ret")) + (Pause 0.3) + (Type-Steps $name $false) + (Key-Steps @("tab")) + (Pause 0.3) + (Type-Steps $password $true) + (Pause 2) + (Key-Steps @("ret")) + (Pause 1))
    Check $login.Ok "QMP typed the login with Tab between name and password and opened a shell window" $login.Output
    $loggedIn = $login.Ok

    # 2: the calculator: sums, quotients, a product with the point, a division by zero; each = goes to its log.
    $start = Invoke-Qmp ((Type-Steps "start /programs/calc/main.tmxl" $true) + (Pause 5))
    Check $start.Ok "QMP typed start of the calculator" $start.Output
    $calc = Find-Process "calc"
    Check ($calc -ne "") "ps shows calc running as $name" (Remote "ps")
    $plus = Key-Steps @("shift", "equal")
    $times = Key-Steps @("shift", "8")
    $equals = Key-Steps @("equal")
    $k = Invoke-Qmp ((Type-Steps "12" $false) + $plus + (Type-Steps "30" $false) + $equals + (Pause 0.3) + (Type-Steps "7/2" $false) + $equals + (Pause 0.3) + (Type-Steps "1/3" $false) + (Key-Steps @("ret")) + (Pause 0.3) + (Type-Steps "2.5" $false) + $times + (Type-Steps "4" $false) + $equals + (Pause 0.3) + (Type-Steps "1/0" $false) + $equals + (Pause 0.3) + (Key-Steps @("esc")) + (Pause 0.5) + (Type-Steps "100-0.75" $false) + $equals + (Pause 1))
    Check $k.Ok "QMP typed six calculations" $k.Output
    $log = Remote "log $calc"
    $want = @("calc: = 42", "calc: = 3.5", "calc: = 0.333333", "calc: = 10", "calc: error", "calc: = 99.25")
    $at = 0
    $inOrder = $true
    foreach ($line in $want) {
        $i = $log.IndexOf($line, $at)
        if ($i -lt 0) { $inOrder = $false; break }
        $at = $i + $line.Length
    }
    Check $inOrder "the calculator's log holds 42, 3.5, 0.333333, 10, the error and 99.25 in order" $log
    $k = Invoke-Qmp ((Key-Steps @("f10")) + (Pause 2))
    Check $k.Ok "F10 quit the calculator" $k.Output
    $done = Ends-Done $calc
    Check $done.Ok "ps shows calc done with 0" $done.Output

    # 3: the clock: the date and time of its log against the shell's date, the zone of /etc/timezone, then the stopwatch.
    $start = Invoke-Qmp ((Type-Steps "start /programs/clock/main.tmxl" $true) + (Pause 4))
    Check $start.Ok "QMP typed start of the clock" $start.Output
    $clock = Find-Process "clock"
    Check ($clock -ne "") "ps shows clock running as $name" (Remote "ps")
    $date = Remote "date"
    # The zone is the line of the answer that is neither the banner nor a prompt.
    $zone = ((Remote "cat /etc/timezone") -split "`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne "" -and $_ -notmatch "^TamXOs " -and $_ -notmatch "^tamxos:" } | Select-Object -Last 1)
    $log = Remote "log $clock"
    $okTime = $false
    if ($date -match "(\d{4}-\d\d-\d\d) (\d\d:\d\d:\d\d)") {
        $shellTime = [datetime]::ParseExact($Matches[1] + " " + $Matches[2], "yyyy-MM-dd HH:mm:ss", $null)
        if ($log -match "clock: (\d{4}-\d\d-\d\d \d\d:\d\d:\d\d) (\S*) UTC[+-]\d\d:\d\d") {
            $clockTime = [datetime]::ParseExact($Matches[1], "yyyy-MM-dd HH:mm:ss", $null)
            $okTime = ([math]::Abs(($shellTime - $clockTime).TotalSeconds) -lt 60) -and ($zone.Contains($Matches[2]))
        }
    }
    Check $okTime "the clock shows the shell's date and time and the zone $zone" ($log + $date)
    $k = Invoke-Qmp ((Key-Steps @("spc")) + (Pause 2.2) + (Key-Steps @("l")) + (Pause 1.2) + (Key-Steps @("spc")) + (Pause 0.5))
    Check $k.Ok "QMP started the stopwatch, took a lap and stopped it" $k.Output
    $log = Remote "log $clock"
    $okWatch = $false
    if ($log -match "clock: lap (\d\d):(\d\d):(\d\d)\.(\d)") {
        $lap = [int]$Matches[3] + [int]$Matches[4] / 10
        if ($log -match "clock: stopped (\d\d):(\d\d):(\d\d)\.(\d)") {
            $stop = [int]$Matches[3] + [int]$Matches[4] / 10
            $okWatch = ($log -match "clock: started") -and ($lap -ge 1.5) -and ($lap -le 4) -and ($stop -gt $lap) -and ($stop -le 6)
        }
    }
    Check $okWatch "the stopwatch started, took a lap after about 2 s and stopped after about 3.4 s" $log
    $k = Invoke-Qmp ((Key-Steps @("r")) + (Pause 0.5) + (Key-Steps @("f10")) + (Pause 2))
    Check $k.Ok "R reset and F10 quit the clock" $k.Output
    $log = Remote "log $clock"
    Check ($log -match "clock: reset") "the clock's log holds the reset" $log
    $done = Ends-Done $clock
    Check $done.Ok "ps shows clock done with 0" $done.Output

    # 4: the viewer from the shell on the BMP, zoomed, then the PPM and the text through its open field.
    $start = Invoke-Qmp ((Type-Steps "view pic.bmp" $true) + (Pause 5))
    Check $start.Ok "QMP typed view pic.bmp" $start.Output
    $view = Find-Process "view"
    Check ($view -ne "") "ps shows view running as $name" (Remote "ps")
    $k = Invoke-Qmp ($plus + (Pause 0.5) + (Key-Steps @("o")) + (Pause 0.5) + (Type-Steps "pic.ppm" $true) + (Pause 1) + (Key-Steps @("o")) + (Pause 0.5) + (Type-Steps "note.txt" $true) + (Pause 1))
    Check $k.Ok "QMP zoomed in and opened the PPM and the text" $k.Output
    $log = Remote "log $view"
    Check ($log -match "view: image pic\.bmp 64x48 BMP fit 100%") "the viewer showed pic.bmp as a 64 x 48 BMP" $log
    Check ($log -match "view: zoom 200%") "+ zoomed to 200 %" $log
    Check ($log -match "view: image pic\.ppm 2x2 PPM fit 100%") "the viewer showed pic.ppm as a 2 x 2 PPM" $log
    Check ($log -match "view: text note\.txt 1 lines") "the viewer showed note.txt as text" $log
    $k = Invoke-Qmp ((Key-Steps @("f10")) + (Pause 2))
    Check $k.Ok "F10 quit the viewer" $k.Output
    $done = Ends-Done $view
    Check $done.Ok "ps shows view done with 0" $done.Output

    # 5: the file manager starts the viewer with F3 on the entry the typed filter leaves.
    $start = Invoke-Qmp ((Type-Steps "start /programs/files/main.tmxl" $true) + (Pause 5))
    Check $start.Ok "QMP typed start of the file manager" $start.Output
    $files = Find-Process "files"
    Check ($files -ne "") "ps shows files running as $name" (Remote "ps")
    $k = Invoke-Qmp ((Type-Steps "pic.b" $false) + (Pause 0.5) + (Key-Steps @("f3")) + (Pause 5))
    Check $k.Ok "QMP filtered to pic.bmp and pressed F3" $k.Output
    $view = Find-Process "view"
    Check ($view -ne "") "F3 started the viewer" (Remote "ps")
    $log = Remote "log $view"
    Check ($log -match "view: image pic\.bmp 64x48 BMP") "the viewer from the file manager showed pic.bmp" $log
    # The file manager is the second window, at 40,56 and 762 wide: its maximize button sits at x 780 to 789 of its title bar.
    $k = Invoke-Qmp ((Key-Steps @("f10")) + (Pause 2) + (Click-Steps 784 61) + (Pause 2))
    Check $k.Ok "F10 quit the viewer and the mouse clicked maximize of the file manager" $k.Output
    $log = Remote "log $files"
    Check (($log -match "files: size (\d+)x(\d+)") -and ([int]$Matches[1] -gt 760) -and ([int]$Matches[2] -gt 500)) "the file manager took a larger size" $log
    $k = Invoke-Qmp ((Key-Steps @("f10")) + (Pause 2))
    Check $k.Ok "F10 quit the file manager" $k.Output
    $done = Ends-Done $files
    Check $done.Ok "ps shows files done with 0" $done.Output

    # 6: memory for the viewer (M50): while a program of tam holds all a plain user may take, opening a file is refused before it is read and the dialog says so; after kill the file opens.
    $growLocal = Join-Path (Split-Path $PSScriptRoot -Parent) "programs\grow.tmxl"
    & scp @scpOptions $growLocal "${target}:grow.tmxl" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "scp uploaded grow.tmxl" "scp exit code $LASTEXITCODE"
    $start = Invoke-Qmp ((Type-Steps "view pic.bmp" $true) + (Pause 5))
    Check $start.Ok "QMP typed view pic.bmp" $start.Output
    $view = Find-Process "view"
    Check ($view -ne "") "ps shows view running as $name" (Remote "ps")
    $g = "0"
    if ((Remote "start grow.tmxl 16") -match "started (\d+) ") { $g = $Matches[1] }
    Check ($g -ne "0") "tam started grow.tmxl" ""
    $glog = ""
    $deadline = (Get-Date).AddSeconds(60)
    do {
        Start-Sleep -Seconds 2
        $glog = Remote "log $g"
    } while ($glog -notmatch "grow: refused" -and (Get-Date) -lt $deadline)
    Check ($glog -match "grow: refused at \d+ MiB") "grow took the memory until it was refused" $glog
    $k = Invoke-Qmp ((Key-Steps @("o")) + (Pause 0.5) + (Type-Steps "pic.ppm" $true) + (Pause 1.5))
    Check $k.Ok "QMP asked the viewer to open pic.ppm" $k.Output
    $log = Remote "log $view"
    Check ($log -match "view: refused pic\.ppm needs \d+ free 0") "the viewer was refused the memory for pic.ppm before reading it" $log
    $k = Remote "kill $g"
    Check ($k -match "killed $g") "kill of grow" $k
    Start-Sleep -Seconds 2
    # Enter closes the dialog, the next Enter opens the field's path again.
    $k = Invoke-Qmp ((Key-Steps @("ret")) + (Pause 0.5) + (Key-Steps @("ret")) + (Pause 1.5))
    Check $k.Ok "QMP closed the dialog and opened pic.ppm again" $k.Output
    $log = Remote "log $view"
    Check ($log -match "view: image pic\.ppm 2x2 PPM") "after the kill the viewer showed pic.ppm" $log
    $k = Invoke-Qmp ((Key-Steps @("f10")) + (Pause 2))
    Check $k.Ok "F10 quit the viewer" $k.Output
    $done = Ends-Done $view
    Check $done.Ok "ps shows view done with 0" $done.Output
    Remote "rm grow.tmxl" | Out-Null

    # 7: raw keys (0.71.0): a program that asks gets each key's scan code with its press and release, Ctrl alone and an E0 key too, and no key bytes.
    $keysLocal = Join-Path (Split-Path $PSScriptRoot -Parent) "programs\keys.tmxl"
    & scp @scpOptions $keysLocal "${target}:$userHome/keys.tmxl" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "scp uploaded keys.tmxl" "scp exit code $LASTEXITCODE"
    $start = Invoke-Qmp ((Type-Steps "start keys.tmxl" $true) + (Pause 4))
    Check $start.Ok "QMP typed start keys.tmxl" $start.Output
    $keys = Find-Process "keys"
    Check ($keys -ne "") "ps shows keys running as $name" (Remote "ps")
    $k = Invoke-Qmp ((Hold-Steps "a" 0.6) + (Hold-Steps "ctrl" 0.4) + (Hold-Steps "up" 0.4) + (Key-Steps @("esc")) + (Pause 1.5))
    Check $k.Ok "QMP held a, Ctrl and the up arrow and pressed Esc" $k.Output
    $log = Remote "log $keys"
    $want = @("keys: raw keys on", "keys: 30 down", "keys: 30 up", "keys: 29 down", "keys: 29 up", "keys: 328 down", "keys: 328 up", "keys: 1 down", "keys: 1 up")
    $at = 0
    $inOrder = $true
    foreach ($line in $want) {
        $i = $log.IndexOf($line, $at)
        if ($i -lt 0) { $inOrder = $false; break }
        $at = $i + $line.Length
    }
    Check $inOrder "keys logged A, Ctrl, the up arrow and Esc with press and release in order" $log
    Check ($log -notmatch "a key byte came") "keys got no key bytes" $log
    $done = Ends-Done $keys
    Check $done.Ok "ps shows keys done with 0" $done.Output

    # 8: the FM keyboard (0.72.0): held keys play notes on the synthesizer of lib/audio, which the embedded library serves, and release them.
    $fmLocal = Join-Path (Split-Path $PSScriptRoot -Parent) "programs\fm.tmxl"
    & scp @scpOptions $fmLocal "${target}:$userHome/fm.tmxl" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "scp uploaded fm.tmxl" "scp exit code $LASTEXITCODE"
    $start = Invoke-Qmp ((Type-Steps "start fm.tmxl" $true) + (Pause 4))
    Check $start.Ok "QMP typed start fm.tmxl" $start.Output
    $fm = Find-Process "fm"
    Check ($fm -ne "") "ps shows fm running as $name" (Remote "ps")
    $k = Invoke-Qmp ((Hold-Steps "a" 0.5) + (Hold-Steps "j" 0.4) + (Key-Steps @("esc")) + (Pause 1.5))
    Check $k.Ok "QMP held A and J and pressed Esc" $k.Output
    $log = Remote "log $fm"
    $want = @("fm: sound", "fm: note 60", "fm: release 60", "fm: note 71", "fm: release 71")
    $at = 0
    $inOrder = $true
    foreach ($line in $want) {
        $i = $log.IndexOf($line, $at)
        if ($i -lt 0) { $inOrder = $false; break }
        $at = $i + $line.Length
    }
    Check $inOrder "fm opened its sound and played and released notes 60 and 71 in order" $log
    $done = Ends-Done $fm
    Check $done.Ok "ps shows fm done with 0" $done.Output

    # 9: the raw mouse (0.73.0): a program that takes the mouse gets the mouse's travel and buttons instead of the desktop's pointer.
    $mouseLocal = Join-Path (Split-Path $PSScriptRoot -Parent) "programs\mouse.tmxl"
    & scp @scpOptions $mouseLocal "${target}:$userHome/mouse.tmxl" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "scp uploaded mouse.tmxl" "scp exit code $LASTEXITCODE"
    $start = Invoke-Qmp ((Type-Steps "start mouse.tmxl" $true) + (Pause 4))
    Check $start.Ok "QMP typed start mouse.tmxl" $start.Output
    $mouseId = Find-Process "mouse"
    Check ($mouseId -ne "") "ps shows mouse running as $name" (Remote "ps")
    $k = Invoke-Qmp ((Move-Steps 60 20) + (Pause 0.3) + (Button-Steps $true) + (Pause 0.2) + (Button-Steps $false) + (Pause 0.3) + (Move-Steps -10 5) + (Pause 0.3) + (Key-Steps @("esc")) + (Pause 1.5))
    Check $k.Ok "QMP moved the mouse, clicked, moved again and pressed Esc" $k.Output
    $log = Remote "log $mouseId"
    $want = @("mouse: taken", "mouse: 60 20 buttons 1", "mouse: 60 20 buttons 0", "mouse: total 50 25 buttons 0")
    $at = 0
    $inOrder = $true
    foreach ($line in $want) {
        $i = $log.IndexOf($line, $at)
        if ($i -lt 0) { $inOrder = $false; break }
        $at = $i + $line.Length
    }
    Check $inOrder "mouse summed the travel 60 20, the click and the travel to 50 25 in order" $log
    $done = Ends-Done $mouseId
    Check $done.Ok "ps shows mouse done with 0" $done.Output
} catch {
    Write-Output "FAIL: $($_.Exception.Message)"
    $failures++
} finally {
    # A grower left by a failed step would hold the memory for every test after this one.
    if ($g -and $g -ne "0") { Remote "kill $g" | Out-Null }
    # A shell takes Esc as the start of a sequence and would eat the next byte, so Enter comes between.
    if ($loggedIn) { Invoke-Qmp ((Key-Steps @("esc")) + (Pause 0.3) + (Key-Steps @("ret")) + (Pause 0.3) + (Type-Steps "logout" $true) + (Pause 1)) | Out-Null }
    Remove-Item -Force $bmpLocal -ErrorAction SilentlyContinue
    if ($created) {
        Remote "rm $userHome/note.txt" | Out-Null
        Remote "rm $userHome/pic.ppm" | Out-Null
        Remote "rm $userHome/pic.bmp" | Out-Null
        Remote "rm $userHome/keys.tmxl" | Out-Null
        Remote "rm $userHome/fm.tmxl" | Out-Null
        Remote "rm $userHome/mouse.tmxl" | Out-Null
        $gone = Remote "userdel $name"
        # userdel keeps the home, so the throwaway user's goes with it.
        Remote "rm -r /home/$name" | Out-Null
        Check ($gone -match "removed user $name") "userdel removed $name" $gone
    }
}

if ($failures -eq 0) { Write-Output "OK: apps test passed"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
