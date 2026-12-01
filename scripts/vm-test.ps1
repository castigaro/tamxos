# Checks the hypervisor core (M58) over SSH on the nested machine: vm names VT-x ready, vm hello starts the first guest on a core beyond the first, its line lands in the log and its entry ends as done 0 with the memory given back, twice in a row, while version keeps answering and no core stops.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$GuestSeconds = 10,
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

$identity = Get-SiteKey
$sshOptions = @("-p", "$Port", "-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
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

# The cores beyond the first that cores lists as running, and their restarts added up.
function Cores-Running([string]$list) {
    return ([regex]::Matches($list, "(?m)^cpu[1-9]\d* apic \d+ (idle|busy|job) ")).Count
}

function Cores-Restarts([string]$list) {
    $n = 0
    foreach ($m in [regex]::Matches($list, "restarts (\d+)")) { $n += [int]$m.Groups[1].Value }
    return $n
}

function Mem-Free([string]$mem) {
    if ($mem -match "memory: \d+ MiB usable, (\d+) MiB free") { return [int]$Matches[1] }
    return -1
}

# 1: the machine before any guest: SSH answers, vm names VT-x ready and no guest, the cores, the boot log and the memory are noted for the comparison afterwards.
$version = Remote "version"
Check ($version -match "TamXOs \d+\.\d+\.\d+") "version answers before the guests" $version
$vm = Remote "vm"
Check ($vm -match "(?m)^vmx: ready") "vm names VT-x with EPT and unrestricted guests ready on the nested machine" $vm
Check ($vm -match "(?m)^no guests") "vm lists no guest before the start" $vm
$coresBefore = Remote "cores"
$running = Cores-Running $coresBefore
Check ($running -ge 1 -and $coresBefore -notmatch "(?m)^cpu\d+ apic \d+ off") "cores lists $running running core(s) beyond the first and none off" $coresBefore
$bootBefore = Remote "bootlog"
$stoppedBefore = ([regex]::Matches($bootBefore, "smp: cpu \d+ stopped")).Count
$memBefore = Remote "mem"
$freeBefore = Mem-Free $memBefore
Check ($freeBefore -ge 0) "mem names the free memory before the guests ($freeBefore MiB)" $memBefore

# 2: two guests one after the other: each is started, ends as done 0 on a core beyond the first within a few seconds, and leaves its line in the log, while version keeps answering.
foreach ($round in 1, 2) {
    $out = Remote "vm hello"
    Check ($out -match "started (\d+) vm hello") "vm hello starts guest $round" $out
    $guestId = if ($out -match "started (\d+) vm hello") { $Matches[1] } else { "0" }
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $version = Remote "version"
    Check ($version -match "TamXOs \d+\.\d+\.\d+" -and $sw.Elapsed.TotalSeconds -lt 10) "version answers right after guest $round started ($([Math]::Round($sw.Elapsed.TotalSeconds, 1)) s)" $version
    $deadline = (Get-Date).AddSeconds($GuestSeconds)
    $ps = ""
    do {
        $ps = Remote "ps"
        if ($ps -match "\s$guestId tam\s+done 0\s") { break }
        Start-Sleep -Seconds 1
    } while ((Get-Date) -lt $deadline)
    Check ($ps -match "\s$guestId tam\s+done 0\s") "ps shows guest $guestId done 0 within $GuestSeconds s" $ps
    Check ($ps -match "\s$guestId tam\s+done 0\s+\d+%\s+\d+K vm hello\s+cpu[1-9]") "ps shows guest $guestId as vm hello on a core beyond the first" $ps
    $log = Remote "log $guestId"
    Check ($log -match "hello from the guest") "log $guestId holds the guest's line" $log
    Check ($log -notmatch "fault:" -and $log -notmatch "vm: vmxon") "log $guestId names no fault" $log
}

# 3: afterwards: no guest is left, every core still runs with its restarts unchanged, the boot log names no stopped core, and the memory is back within a MiB.
$vm = Remote "vm"
Check ($vm -match "(?m)^vmx: ready" -and $vm -match "(?m)^no guests") "vm lists no guest after both ended" $vm
$coresAfter = Remote "cores"
Check ((Cores-Running $coresAfter) -eq $running -and $coresAfter -notmatch "(?m)^cpu\d+ apic \d+ off") "cores still lists $running running core(s) beyond the first and none off" $coresAfter
Check ((Cores-Restarts $coresAfter) -eq (Cores-Restarts $coresBefore)) "no core was started again" "$coresBefore`n$coresAfter"
$bootAfter = Remote "bootlog"
$stoppedAfter = ([regex]::Matches($bootAfter, "smp: cpu \d+ stopped")).Count
Check ($stoppedAfter -eq $stoppedBefore) "the boot log names no core stopped by the guests" (($bootAfter -split "`n" | Select-String "smp:") -join "`n")
$memAfter = Remote "mem"
$freeAfter = Mem-Free $memAfter
Check ($freeAfter -ge 0 -and [Math]::Abs($freeAfter - $freeBefore) -le 1) "the guests' memory came back ($freeBefore MiB free before, $freeAfter after)" "$memBefore`n$memAfter"
Check ($memAfter -notmatch "(?m)^guests:") "mem holds no frames of guests afterwards" $memAfter
$version = Remote "version"
Check ($version -match "TamXOs \d+\.\d+\.\d+") "version answers at the end" $version

if ($failures -gt 0) {
    Write-Output "FAIL: $failures check(s) failed"
    exit 1
}
Write-Output "OK: the first guest ran twice on $target"
