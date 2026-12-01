# Checks the threads of M51 over SSH: a sum split over every core against one thread with its speed-up, 64 threads counting under one lock to an exact total, and a program spinning on every core seen in top and ps while the shell answers, then killed with its threads and its memory back.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [string]$Container = "tamxos",
    [int]$TimeoutSeconds = 20,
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
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$identity = Get-SiteKey
$common = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $common
$scpOptions = @("-O", "-P", "$Port") + $common
$target = "$User@$ServerHost"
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

# Retries on an empty answer, since a connection right after another may be dropped.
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

function Started([string]$out) {
    if ($out -match "started (\d+) ") { return $Matches[1] }
    return "0"
}

# Waits up to the seconds for the program to end and returns the last ps.
function Wait-Done([string]$id, [int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    do {
        Start-Sleep -Seconds 2
        $ps = Remote "ps"
        if ($ps -match "(?m)^\s*$id\s+\S+\s+(done|fault|bounds|index|killed)") { return $ps }
        Write-Output "status: waiting for $id"
    } while ((Get-Date) -lt $deadline)
    return $ps
}

function Free-MiB() {
    $mem = Remote "mem"
    if ($mem -match "memory: \d+ MiB usable, (\d+) MiB free") { return [long]$Matches[1] }
    return -1
}

try {
    $par = Join-Path (Split-Path $PSScriptRoot -Parent) "programs\par.tmxl"
    $floats = Join-Path (Split-Path $PSScriptRoot -Parent) "programs\floats.tmxl"
    Remote "mkdir threads" | Out-Null
    & scp @scpOptions $par "${target}:threads/par.tmxl" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "par.tmxl uploaded" ""
    & scp @scpOptions $floats "${target}:threads/floats.tmxl" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "floats.tmxl uploaded" ""
    $cores = 1
    $boot = (& ssh $RemoteAlias "docker logs $Container 2>&1" | Out-String)
    if ($boot -match "smp: (\d+) cpus") { $cores = [int]$Matches[1] }
    $before = Free-MiB

    # 1: a sum over every core, checked against one thread, faster than it.
    $s = Started (Remote "start threads/par.tmxl sum 60000000")
    Check ($s -ne "0") "par sum started" ""
    $ps = Wait-Done $s 120
    $sl = Remote "log $s"
    $one = -1
    $many = -1
    if ($sl -match "par: sum \d+ ok, one thread (\d+) ms, (\d+) cores (\d+) ms") {
        $one = [long]$Matches[1]
        $many = [long]$Matches[3]
    }
    Check ($ps -match "(?m)^\s*$s\s+$User\s+done 0\s" -and $one -gt 0) "the sum over $cores cores matches one thread's" "$ps$sl"
    if ($cores -gt 1) {
        Check ($many -gt 0 -and $many * 10 -lt $one * 7) "the threads took $many ms against $one ms on one thread" $sl
    }

    # 2: 64 threads count under one lock to the exact total.
    $c = Started (Remote "start threads/par.tmxl count 64 2000")
    Check ($c -ne "0") "par count started" ""
    $ps = Wait-Done $c 180
    $cl = Remote "log $c"
    Check ($ps -match "(?m)^\s*$c\s+$User\s+done 0\s" -and $cl -match "par: count 128000 of 128000 on 64 threads ok") "64 threads counted to 128000 under one lock" "$ps$cl"

    # 3: a program spinning on every core: top shows the cores busy, ps one row with its threads, the shell answers; kill ends all of it.
    $p = Started (Remote "start threads/par.tmxl spin")
    Check ($p -ne "0") "par spin started" ""
    Start-Sleep -Seconds 4
    $pl = Remote "log $p"
    Check ($pl -match "par: spinning on $cores threads") "the program spins on $cores threads" $pl
    $top = Remote "top"
    $busy = 0
    for ($k = 1; $k -lt $cores; $k++) {
        if ($top -match "cpu$k (\d+)%" -and [int]$Matches[1] -ge 80) { $busy++ }
    }
    Check ($busy -eq $cores - 1) "top shows $($cores - 1) busy cores beside cpu0" $top
    $ps = Remote "ps"
    Check ($ps -match "(?m)^\s*$p\s+$User\s+\S+\s+\d+%\s+\d+[KM] par \+$cores") "ps shows the program once with its $cores threads" $ps
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    $version = Remote "version"
    $watch.Stop()
    Check ($version -match "TamXOs" -and $watch.ElapsedMilliseconds -lt 5000) "the shell answers in $($watch.ElapsedMilliseconds) ms" $version
    $k = Remote "kill $p"
    Check ($k -match "killed $p") "kill $p" $k
    Start-Sleep -Seconds 2
    $ps = Remote "ps"
    Check ($ps -match "(?m)^\s*$p\s+$User\s+killed\s" -and $ps -notmatch "par \+") "the program ended with every thread" $ps
    $top = Remote "top"
    $idle = 0
    for ($k = 1; $k -lt $cores; $k++) {
        if ($top -match "cpu$k (\d+)%" -and [int]$Matches[1] -lt 20) { $idle++ }
    }
    Check ($idle -eq $cores - 1) "the cores are idle again" $top

    # 4: floating point under preemption (0.74.0): threads under four rounding modes on every core keep their own SSE state and match the sums of one thread.
    foreach ($n in @(16, 48)) {
        $f = Started (Remote "start threads/floats.tmxl $n")
        Check ($f -ne "0") "floats with $n threads started" ""
        $ps = Wait-Done $f 180
        $fl = Remote "log $f"
        Check ($ps -match "(?m)^\s*$f\s+$User\s+done 0\s" -and $fl -match "floats: $n threads, 0 wrong") "$n threads computed in f64 and f32 under four rounding modes without a wrong sum" "$ps$fl"
    }
    $after = Free-MiB
    Check ($before -gt 0 -and [Math]::Abs($after - $before) -le 2) "the memory is back: $after MiB free, $before before" ""
} catch {
    Write-Output "FAIL: $($_.Exception.Message)"
    $failures++
} finally {
    $ps = Remote "ps"
    foreach ($line in ($ps -split "`n")) {
        if ($line -match '^\s*(\d+)\s+\S+\s+(running|ready|sleep|wait)\s.*\s(par|floats)') { Remote "kill $($Matches[1])" | Out-Null }
    }
    Remote "rm threads/par.tmxl" | Out-Null
    Remote "rm threads/floats.tmxl" | Out-Null
    Remote "rmdir threads" | Out-Null
}

if ($failures -eq 0) { Write-Output "OK: threads test passed"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
