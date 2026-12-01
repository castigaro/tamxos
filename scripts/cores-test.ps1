# Boots TamXOs once with each core count (through /data/machine, one of them with x2APIC off) and checks the smp boot line with its mode and start time, the selftest, cores, top and the reserve's share per core; then boots in the instance's own size again.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 200,
    [string[]]$Machines = @("4G 1", "4G 16", "8G 64", "4G 16 x2apic=off"),
    [int]$StartLimitMs = 1000,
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

# Restarts the container, optionally in a one-shot machine, and returns the log of that boot once it booted.
function Restart-Boot([string]$machine) {
    if ($machine -ne "") { Server "docker exec $Container sh -c 'echo $machine > /data/machine'" | Out-Null }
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

foreach ($m in $Machines) {
    $parts = $m.Split(" ")
    $cores = [int]$parts[1]
    $flag = ""
    if ($parts.Count -gt 2) { $flag = $parts[2] }
    $x2 = $flag -ne "x2apic=off"
    $what = "with $cores cores"
    if ($flag -ne "") { $what += " and $flag" }
    $log = Restart-Boot $m
    Check ($log -match "run-qemu: one-shot machine of $($parts[0]) with $cores cpus") "run-qemu starts once $what" $log
    Check ($log -match "TamXOs \S+ booted") "TamXOs booted $what" $log
    Check ($log -match "SELFTEST OK") "every selftest passed $what" $log
    if ($cores -eq 1) {
        Check ($log -match "smp: 1 cpu \(one in the madt\)") "one core runs alone $what" $log
    } else {
        $line = ""
        if ($log -match "(?m)^smp: \d+ cpus.*$") { $line = $Matches[0].Trim() }
        Check ($line -match "^smp: $cores cpus") "all $cores cores answered: $line" $log
        Check (($line -match ", x2apic") -eq $x2) "the cores run in the first core's APIC mode: $line" $log
        $ms = -1
        if ($line -match "started in (\d+) ms") { $ms = [int]$Matches[1] }
        Check ($ms -ge 0 -and $ms -lt $StartLimitMs) "the cores started in $ms ms $what" $log
        $list = Remote "cores"
        $idle = ([regex]::Matches($list, "(?m)^cpu\d+ apic \d+ idle ")).Count
        Check ($idle -eq $cores - 1 -and $list -match "(?m)^cpu0 apic ") "cores lists the first core and $idle idle cores $what" $list
        $top = Remote "top"
        Check ($top -match "cpu$($cores - 1) ") "top shows cpu$($cores - 1) $what" $top
    }
    $mem = Remote "mem"
    $usable = -1
    $floor = -1
    if ($mem -match "memory: (\d+) MiB usable") { $usable = [long]$Matches[1] }
    if ($mem -match "floor (\d+) MiB") { $floor = [long]$Matches[1] }
    $cache = [Math]::Min([Math]::Max($usable / 100, 4), 1024)
    # One process slot per 32 MiB, 16 to 4096, at 64 KiB each.
    $slots = [Math]::Min([Math]::Max([Math]::Floor($usable / 32), 16), 4096)
    $want = 16 + $cores * 0.5 + $usable / 512 + $slots / 16 + $cache
    Check ([Math]::Abs($floor - $want) -le 1.5) "the reserve's floor of $floor MiB counts the $cores cores" $mem
}

$log = Restart-Boot ""
Check ($log -notmatch "one-shot machine") "the next start has the instance's own size" $log
Check ($log -match "SELFTEST OK") "every selftest passed in the instance's own size" $log

if ($failures -eq 0) { Write-Output "OK: TamXOs starts every core the machine has"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
