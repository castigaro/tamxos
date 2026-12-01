# Checks the cores of M37 and M38 over SSH: the boot lines, four busy programs on four cores while the shell and the desktop answer, top's load per core, kill of each, a fault, a range check and services from a core, fuzz tests started with -t on a core, one of them from the run buffer, and a core started again after a fault in its own code.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [int]$HttpPort = 8080,
    [string]$User = "tam",
    [string]$Container = "tamxos",
    [int]$Cpus = 4,
    [int]$TimeoutSeconds = 20,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
    if (-not $PSBoundParameters.ContainsKey("HttpPort")) { $HttpPort = 8081 }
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
$tmp = [System.IO.Path]::GetTempPath()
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

function Started([string]$out) {
    if ($out -match "started (\d+) ") { return $Matches[1] }
    return "0"
}

# Waits up to the seconds for the process to end and returns the last ps.
function Wait-Done([string]$id, [int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    do {
        $ps = Remote "ps"
        if ($ps -match "(?m)^\s*$id\s+\S+\s+(done|fault|bounds|index|killed)") { return $ps }
        Start-Sleep -Seconds 1
    } while ((Get-Date) -lt $deadline)
    return $ps
}

$programs = [ordered]@{
    "spin.tmxl" = @'
-- Counts forever without a single service call; the core's timer takes it back every slice.
proc kmain(u: u64) -> u64 in boot
    var n: u64 = 0
    loop
        n <- n + 1
    end
    return n
end
'@
    "divide.tmxl" = @'
-- Counts long enough to be on a core, then divides by zero.
proc kmain(u: u64) -> u64 in boot
    var n: u64 = 0
    for i in 0 .. 300000000 do n <- n + i end
    var z: u64 = 0
    if n == 0 then z <- 1 end
    return n / z
end
'@
    "reach.tmxl" = @'
-- Counts long enough to be on a core, then writes through a pointer far beyond a static array.
static a : [u64; 4]

proc kmain(u: u64) -> u64 in boot
    var n: u64 = 0
    for i in 0 .. 300000000 do n <- n + i end
    var i: u64 = 1
    i <- i << 40
    p = &a[0]
    p[i] <- n
    return 5
end
'@
    "index.tmxl" = @'
-- Counts long enough to be on a core, then writes the array of four at the index 6.
static a : [u64; 4]

proc kmain(u: u64) -> u64 in boot
    var n: u64 = 0
    for i in 0 .. 300000000 do n <- n + i end
    var i: u64 = 6
    a[i] <- n
    return 5
end
'@
    "talk.tmxl" = @'
-- Computes between services: each line goes through the first core, the counting between them runs on any core.
use "/lib/sys.tmxl"
proc kmain(u: u64) -> u64 in boot
    var n: u64 = 0
    for k in 0 .. 5 do
        for i in 0 .. 100000000 do n <- n + i end
        sys_print("line ")
        sys_print_dec(k)
        sys_print("\n")
    end
    return 9
end
'@
}
# Since M40 the instance listens on SSH alone; the ways this test needs are opened here and closed again at its end.
$accessScript = Join-Path $PSScriptRoot "access.ps1"
$webWas = & $accessScript -Way web -State on -Instance $Instance -ServerHost $ServerHost

try {
    # 1: the boot lines of the cores and their selftest.
    $log = (& ssh $RemoteAlias "docker logs $Container 2>&1" | Out-String)
    Check ($log -match "smp: $Cpus cpus") "the boot log says smp: $Cpus cpus" ""
    Check ($log -match "selftest: smp ok") "selftest: smp ok" ""

    $stage = Join-Path $tmp "tamxos-smp-test"
    if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
    New-Item -ItemType Directory -Path (Join-Path $stage "smp") -Force | Out-Null
    foreach ($name in $programs.Keys) {
        [System.IO.File]::WriteAllText((Join-Path (Join-Path $stage "smp") $name), $programs[$name].Replace("`r`n", "`n"), (New-Object System.Text.UTF8Encoding $false))
    }
    # scp runs in the staging folder with relative names, so no client sends a Windows path as a name.
    Push-Location $stage
    & scp @scpOptions -r "smp" "${target}:" 2>&1 | Out-Null
    Pop-Location
    Check ($LASTEXITCODE -eq 0) "programs uploaded" ""
    Remove-Item -Recurse -Force $stage

    # A clean table: whatever an earlier run left ends first.
    $ps = Remote "ps"
    foreach ($line in ($ps -split "`n")) {
        if ($line -match '^\s*(\d+)\s+\S+\s+(running|ready|sleep|wait)\s') { Remote "kill $($Matches[1])" | Out-Null }
    }

    # 2: four spinning programs; the other cores run three of them, and the shell and the desktop answer.
    $spins = @()
    for ($k = 0; $k -lt $Cpus; $k++) { $spins += Started (Remote "start smp/spin.tmxl") }
    Check (-not ($spins -contains "0")) "$Cpus spinning programs started" ($spins -join " ")
    Start-Sleep -Seconds 3
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    $version = Remote "version"
    $watch.Stop()
    Check ($version -match "TamXOs" -and $watch.ElapsedMilliseconds -lt 5000) "the shell answers in $($watch.ElapsedMilliseconds) ms" $version
    $page = (& ssh $RemoteAlias "curl -s -o /dev/null -w '%{http_code}' --max-time 5 http://127.0.0.1:$HttpPort/" 2>&1 | Out-String).Trim()
    Check ($page -eq "200") "the desktop page answers" $page
    $ps = Remote "ps"
    $onCores = ([regex]::Matches($ps, "(?m)^\s*\d+\s+$User\s+running\s+\d+%\s+\d+K spin  cpu\d")).Count
    Check ($onCores -eq $Cpus - 1) "ps shows $($Cpus - 1) spins on the other cores" $ps
    $top = Remote "top"
    $busy = 0
    for ($k = 1; $k -lt $Cpus; $k++) {
        if ($top -match "cpu$k (\d+)%" -and [int]$Matches[1] -ge 80) { $busy++ }
    }
    Check ($busy -eq $Cpus - 1 -and $top -match "cpu0 \d+%") "top shows $($Cpus - 1) busy cores beside cpu0" $top
    foreach ($id in $spins) {
        $k = Remote "kill $id"
        Check ($k -match "killed $id") "kill $id" $k
    }
    Start-Sleep -Seconds 1
    $ps = Remote "ps"
    $killed = ([regex]::Matches($ps, "(?m)^\s*\d+\s+$User\s+killed\s")).Count
    Check ($killed -ge $Cpus) "every spin ended killed" $ps

    # 3: a division by zero and a range check on a core end only their process.
    $d = Started (Remote "start smp/divide.tmxl")
    $r = Started (Remote "start smp/reach.tmxl")
    $ps = Wait-Done $d 30
    $ps = Wait-Done $r 30
    $dl = Remote "log $d"
    Check ($ps -match "(?m)^\s*$d\s+$User\s+fault\s" -and $dl -match "fault: #DE at ") "the division by zero ends its process with #DE" "$ps$dl"
    $rl = Remote "log $r"
    Check ($ps -match "(?m)^\s*$r\s+$User\s+bounds\s" -and $rl -match "fault: bounds at 0x") "the range check ends its process" "$ps$rl"
    # An index check on a core hands back what it pushed through the mailbox (M42).
    $x = Started (Remote "start smp/index.tmxl")
    $ps = Wait-Done $x 30
    $xl = Remote "log $x"
    Check ($ps -match "(?m)^\s*$x\s+$User\s+index\s.*cpu[1-9]" -and $xl -match "fault: index 6 out of range 4 at index\.tmxl:8") "an index check on a core ends its process with its place" "$ps$xl"

    # 4: services from a core: every line arrives and the program ends with its code.
    $t = Started (Remote "start smp/talk.tmxl")
    $ps = Wait-Done $t 60
    $tl = Remote "log $t"
    Check ($ps -match "(?m)^\s*$t\s+$User\s+done 9\s" -and $tl -match "line 0\s+line 1\s+line 2\s+line 3\s+line 4") "a program with services between its work ends with 9 and all its lines" "$ps$tl"

    # 5: a fuzz test of M29 with -t runs on a core beside the kernel and passes.
    $f = Started (Remote "start -t kernel/net/tests/fuzz_net_test.tmxl")
    Check ($f -ne "0") "start -t of fuzz_net_test" ""
    $ps = Wait-Done $f 60
    Check ($ps -match "(?m)^\s*$f\s+$User\s+done 0\s") "fuzz_net_test ends with 0" $ps
    Check ($ps -match "(?m)^\s*$f\s+$User\s+done 0\s.*fuzz_net_test  cpu\d") "fuzz_net_test ran on a core" $ps

    # 6: the web server's fuzz test is larger than a region; start -t puts it into the run buffer and a core runs it; meanwhile test refuses the buffer.
    $w = Started (Remote "start -t kernel/net/tests/fuzz_web_test.tmxl")
    Check ($w -ne "0") "start -t of fuzz_web_test" ""
    if ($w -ne "0") {
        $busy = Remote "test kernel/net/tests/fuzz_net_test.tmxl"
        $ps = Wait-Done $w 120
        Check ($ps -match "(?m)^\s*$w\s+$User\s+done 0\s.*fuzz_web_test  cpu\d") "fuzz_web_test ran on a core from the run buffer and ends with 0" $ps
        $done = $ps -match "(?m)^\s*$w\s+$User\s+done"
        Check ($busy -match "the run buffer holds a process" -or $done) "test leaves the lent run buffer alone" $busy
    }

    # 7: a fault in a core's own code: the core is started again and takes programs afterwards.
    $before = (& ssh $RemoteAlias "docker logs $Container 2>&1" | Out-String)
    $restartsBefore = ([regex]::Matches($before, "smp: cpu 2 started again")).Count
    $fault = Remote "cores fault 2"
    Check ($fault -match "cpu2 faults now") "cores fault 2" $fault
    Start-Sleep -Seconds 3
    $log = (& ssh $RemoteAlias "docker logs $Container 2>&1" | Out-String)
    Check (([regex]::Matches($log, "smp: cpu 2 started again")).Count -gt $restartsBefore -and $log -match "smp: cpu 2 stopped after vector 14") "the boot log names the fault and the restart of cpu 2" ""
    $cores = Remote "cores"
    Check ($cores -match "(?m)^cpu2 apic \d+ (idle|busy) \d+% restarts [1-9]") "cores shows cpu2 back with its restart" $cores
    $again = @()
    for ($k = 1; $k -lt $Cpus; $k++) { $again += Started (Remote "start smp/spin.tmxl") }
    Start-Sleep -Seconds 2
    $ps = Remote "ps"
    Check ($ps -match "(?m)^\s*\d+\s+$User\s+running\s+\d+%\s+\d+K spin  cpu2") "cpu2 runs a program again" $ps
    foreach ($id in $again) { Remote "kill $id" | Out-Null }
} catch {
    Write-Output "FAIL: $($_.Exception.Message)"
    $failures++
} finally {
    Remote "rm smp/spin.tmxl" | Out-Null
    Remote "rm smp/divide.tmxl" | Out-Null
    Remote "rm smp/reach.tmxl" | Out-Null
    Remote "rm smp/talk.tmxl" | Out-Null
    Remote "rmdir smp" | Out-Null
}

if ($webWas -eq "off") { & $accessScript -Way web -State off -Instance $Instance -ServerHost $ServerHost | Out-Null }
if ($failures -eq 0) { Write-Output "OK: smp test passed"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
