# Boots TamXOs once in each machine size (memory and cores through /data/machine, one of them through SeaBIOS) and checks the frame table's boot line, the selftest and mem with its reserve against the formula of M47; then boots in the instance's own size again.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 150,
    [string[]]$Machines = @("2G 1", "12G 4", "2G 2 bios"),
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

# Restarts the container, optionally in a one-shot size and firmware, and returns the log of that boot once it booted.
function Restart-Boot([string]$machine, [string]$firmware) {
    if ($machine -ne "") { Server "docker exec $Container sh -c 'echo $machine > /data/machine'" | Out-Null }
    if ($firmware -ne "") { Server "docker exec $Container sh -c 'echo $firmware > /data/firmware'" | Out-Null }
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

# The reserve's floor and admin share in MiB for usable MiB and cores, as kernel/memory.tmxl works them out.
function Floor-MiB([double]$usable, [int]$cores) {
    $cache = [Math]::Min([Math]::Max($usable / 100, 4), 1024)
    # One process slot per 32 MiB, 16 to 4096, at 64 KiB each.
    $slots = [Math]::Min([Math]::Max([Math]::Floor($usable / 32), 16), 4096)
    return 16 + $cores * 0.5 + $usable / 512 + $slots / 16 + $cache
}

function Check-Size([string]$what, [string]$log, [long]$ramMiB, [int]$cores) {
    Check ($log -match "TamXOs \S+ booted") "TamXOs booted $what" $log
    Check ($log -match "SELFTEST OK") "every selftest passed $what" $log
    $tableKiB = -1
    $coverMiB = -1
    if ($log -match "kernel: frame table of (\d+) KiB for (\d+) MiB, map of (\d+) entries") {
        $tableKiB = [long]$Matches[1]
        $coverMiB = [long]$Matches[2]
    }
    # 33 bytes per MiB of cover: a bit per frame and two bytes per group of 512, rounded up to a frame of 4 KiB.
    $want = [Math]::Ceiling(33 * $coverMiB / 1024 / 4) * 4
    Check ($coverMiB -ge $ramMiB -and [Math]::Abs($tableKiB - $want) -le 4) "the frame table covers $coverMiB MiB with $tableKiB KiB $what" $log
    if ($ramMiB -gt 3072) {
        Check ($log -match "kernel: memory above 4 GiB: (\d+) MiB") "the RAM above 4 GiB is in use $what" $log
    }
    if ($cores -gt 1) {
        Check ($log -match "smp: $cores cpus") "all $cores cores started $what" $log
    }
    $mem = Remote "mem"
    $usable = -1
    $level = ""
    if ($mem -match "memory: (\d+) MiB usable, (\d+) MiB free, level (\w+)") {
        $usable = [long]$Matches[1]
        $level = $Matches[3]
    }
    Check ($usable -gt $ramMiB * 0.9 -and $usable -le $ramMiB -and $level -eq "green") "mem shows $usable MiB usable, level $level $what" $mem
    $floor = -1
    $admins = -1
    if ($mem -match "reserve: \d+ MiB \(floor (\d+) MiB, kernel peak \d+ KiB, admins (\d+) MiB\)") {
        $floor = [long]$Matches[1]
        $admins = [long]$Matches[2]
    }
    $wantFloor = Floor-MiB $usable $cores
    $wantAdmins = [Math]::Max(32, $usable / 256)
    Check ([Math]::Abs($floor - $wantFloor) -le 1.5 -and [Math]::Abs($admins - $wantAdmins) -le 1) "the reserve's floor $floor MiB and admin share $admins MiB follow the formula $what" $mem
    $top = Remote "top"
    Check ($top -match "memory \d+/$usable MiB free, green") "top shows the memory $what" $top
}

foreach ($m in $Machines) {
    $parts = $m.Split(" ")
    $size = $parts[0]
    $cores = [int]$parts[1]
    $firmware = ""
    if ($parts.Count -gt 2) { $firmware = $parts[2] }
    $ramMiB = [long]$size.TrimEnd("G", "M")
    if ($size.EndsWith("G")) { $ramMiB *= 1024 }
    $what = "with $size and $cores cores"
    if ($firmware -ne "") { $what += " through $firmware" }
    $log = Restart-Boot "$size $cores" $firmware
    Check ($log -match "run-qemu: one-shot machine of $size with $cores cpus") "run-qemu starts once $what" $log
    if ($firmware -eq "bios") { Check ($log -match "kernel: firmware bios") "the kernel came through the BIOS $what" $log }
    Check-Size $what $log $ramMiB $cores
}

$log = Restart-Boot "" ""
Check ($log -notmatch "one-shot machine") "the next start has the instance's own size" $log
Check ($log -match "SELFTEST OK") "every selftest passed in the instance's own size" $log

if ($failures -eq 0) { Write-Output "OK: TamXOs sizes its memory from the machine and keeps its reserve"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
