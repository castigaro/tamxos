# Uploads small programs and checks the processes of M34 over SSH: start, ps, top, log and kill, an endless loop that leaves the shell answering, a program that faults, and the arguments of start.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next or leave it out"
}
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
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

$programs = [ordered]@{
    "spin.tmxl" = @'
-- Counts forever without a single service call; the timer takes it off the machine every slice.
proc kmain(u: u64) -> u64 in boot
    var n: u64 = 0
    loop
        n <- n + 1
    end
    return n
end
'@
    "crash.tmxl" = @'
-- Writes a line, then reads through a null pointer; the sandbox's range check ends only this process, with the address in its log.
use "/lib/sys.tmxl"
proc kmain(u: u64) -> u64 in boot
    sys_print("before\n")
    var p: @u64 = 0
    return p^
end
'@
    "oob.tmxl" = @'
-- Writes through a pointer far beyond a static array; the range check ends the process with the refused address.
static a : [u64; 4]

proc kmain(u: u64) -> u64 in boot
    var i: u64 = 1
    i <- i << 40
    p = &a[0]
    p[i] <- 1
    return 5
end
'@
    "index.tmxl" = @'
-- Reads the array of four at the index 9, which the index check stops.
static a : [u64; 4]

proc kmain(u: u64) -> u64 in boot
    var i: u64 = 9
    return a[i]
end
'@
    "sleeper.tmxl" = @'
-- Sleeps half a second three times, writing a line each time, then ends with 3.
use "/lib/sys.tmxl"
proc kmain(u: u64) -> u64 in boot
    for i in 0 .. 3 do
        sys_sleep(500)
        sys_print("tick ")
        sys_print_dec(i)
        sys_print("\n")
    end
    return 3
end
'@
}

$stage = Join-Path $tmp "tamxos-proc-test"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Path (Join-Path $stage "procs") -Force | Out-Null
foreach ($name in $programs.Keys) {
    [System.IO.File]::WriteAllText((Join-Path (Join-Path $stage "procs") $name), $programs[$name].Replace("`r`n", "`n"), (New-Object System.Text.UTF8Encoding $false))
}
Copy-Item (Join-Path $root "programs\hello.tmxl") (Join-Path (Join-Path $stage "procs") "hello.tmxl")
# scp runs in the staging folder with relative names, so no client sends a Windows path as a name.
Push-Location $stage
& scp @scpOptions -r "procs" "${target}:" 2>&1 | Out-Null
Pop-Location
Check ($LASTEXITCODE -eq 0) "programs uploaded" ""
Remove-Item -Recurse -Force $stage

# A clean table: whatever an earlier run left ends first.
$ps = Remote "ps"
foreach ($line in ($ps -split "`n")) {
    if ($line -match '^\s*(\d+)\s+\S+\s+(running|ready|sleep|wait)\s') { Remote "kill $($Matches[1])" | Out-Null }
}

# hello: start reports the checker's line and the id, the log holds the output and the arguments.
$out = Remote "start procs/hello.tmxl one two"
Check ($out -match "checked: \d+ procedures" -and $out -match "started (\d+) hello") "start hello reports the id" $out
$helloId = if ($out -match "started (\d+) hello") { $Matches[1] } else { "0" }
Start-Sleep -Seconds 1
$log = Remote "log $helloId"
Check ($log -match "hello from a process" -and $log -match "args: one two" -and $log -match "uptime \d+ s") "log $helloId has the output and the arguments" $log
$ps = Remote "ps"
Check ($ps -match "^\s*$helloId\s+tam\s+done 7\s" -or $ps -match "\s$helloId tam\s+done 7\s") "ps shows hello done with 7" $ps

# spin: an endless loop without services; the shell answers, ps shows the load, top shows it once, kill ends it.
$out = Remote "start procs/spin.tmxl"
Check ($out -match "started (\d+) spin") "start spin" $out
$spinId = if ($out -match "started (\d+) spin") { $Matches[1] } else { "0" }
Start-Sleep -Seconds 2
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$v = Remote "version"
$sw.Stop()
Check ($v -match "TamXOs \d+\.\d+\.\d+" -and $sw.Elapsed.TotalSeconds -lt 10) "version answers while spin runs ($([Math]::Round($sw.Elapsed.TotalSeconds, 1)) s)" $v
$ps = Remote "ps"
Check ($ps -match "\s$spinId tam\s+(ready|running)\s+(\d+)%" ) "ps shows spin live" $ps
$share = if ($ps -match "\s$spinId tam\s+(ready|running)\s+(\d+)%") { [int]$Matches[2] } else { -1 }
Check ($share -ge 50) "spin takes at least half of the CPU ($share %)" $ps
$top = Remote "top"
Check ($top -match "load \d+ %, \d+ processes, memory \d+/\d+ MiB free" -and $top -match "\s$spinId tam\s") "top shows the load and spin" $top
$k = Remote "kill $spinId"
Check ($k -match "killed $spinId") "kill spin" $k
$ps = Remote "ps"
Check ($ps -match "\s$spinId tam\s+killed\s") "ps shows spin killed" $ps
$k = Remote "kill $spinId"
Check ($k -match "kill: no such process") "a second kill finds no process" $k

# crash and oob: the faults end only their process and land in the log.
$out = Remote "start procs/crash.tmxl"
$crashId = if ($out -match "started (\d+) crash") { $Matches[1] } else { "0" }
$out2 = Remote "start procs/oob.tmxl"
$oobId = if ($out2 -match "started (\d+) oob") { $Matches[1] } else { "0" }
Start-Sleep -Seconds 1
$log = Remote "log $crashId"
Check ($log -match "before" -and $log -match "fault: bounds at 0x0") "log $crashId has the refused null address" $log
$log = Remote "log $oobId"
Check ($log -match "fault: bounds at 0x[0-9a-f]{4,}") "log $oobId has the refused address" $log
$ps = Remote "ps"
Check ($ps -match "\s$crashId tam\s+bounds\s" -and $ps -match "\s$oobId tam\s+bounds\s") "ps shows both as bounds" $ps

# index: an index past an array ends its process with the place in the log, and ps shows index (M42).
$out3 = Remote "start procs/index.tmxl"
$indexId = if ($out3 -match "started (\d+) index") { $Matches[1] } else { "0" }
Start-Sleep -Seconds 2
$log = Remote "log $indexId"
Check ($log -match "fault: index 9 out of range 4 at index\.tmxl:6") "log $indexId names the index, the length and the place" $log
$ps = Remote "ps"
Check ($ps -match "\s$indexId tam\s+index\s") "ps shows it as index" $ps

# sleeper: sleeps between lines; ps shows it sleeping, the log grows, the exit code arrives.
$out = Remote "start procs/sleeper.tmxl"
$sleepId = if ($out -match "started (\d+) sleeper") { $Matches[1] } else { "0" }
$ps = Remote "ps"
Check ($ps -match "\s$sleepId tam\s+(sleep|ready|running)\s") "ps shows sleeper live" $ps
Start-Sleep -Seconds 3
$log = Remote "log $sleepId"
Check ($log -match "tick 0" -and $log -match "tick 2") "sleeper wrote its three lines" $log
$ps = Remote "ps"
Check ($ps -match "\s$sleepId tam\s+done 3\s") "ps shows sleeper done with 3" $ps

# Errors of the commands.
$out = Remote "start procs/none.tmxl"
Check ($out -match "cannot read") "start of a missing file is reported" $out
$out = Remote "kill 99999"
Check ($out -match "kill: no such process") "kill of an unknown id is reported" $out
$out = Remote "log 99999"
Check ($out -match "log: no such process") "log of an unknown id is reported" $out
$out = Remote "start"
Check ($out -match "usage: start \[-t\] <path> \[<args>\]") "start without a path prints the usage" $out

$v = Remote "version"
Check ($v -match "TamXOs \d+\.\d+\.\d+") "version answers at the end" $v

if ($failures -eq 0) { Write-Output "OK: proc test passed"; exit 0 }
Write-Output "FAIL: $failures checks failed"
exit 1
