# Checks the memory services of M50 over SSH: programs that grow on every core until the kernel refuses them, the shell, a new SSH login and mem answering meanwhile, and the memory back after kill; in the instance's own size and once in a one-shot machine of 2 GiB.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [string]$Container = "tamxos",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 150,
    [string[]]$Machines = @("", "2G 2"),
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

# Restarts the container, optionally in a one-shot size, and returns the log of that boot once it booted.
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

function Started([string]$out) {
    if ($out -match "started (\d+) ") { return $Matches[1] }
    return "0"
}

# The free MiB, the level, and what plain users and admins may still take, from mem.
function Mem-State() {
    $mem = Remote "mem"
    $s = @{ Free = -1; Level = ""; Users = -1; Admins = -1; Caches = 0; Text = $mem }
    if ($mem -match "memory: \d+ MiB usable, (\d+) MiB free, level (\w+)") {
        $s.Free = [long]$Matches[1]
        $s.Level = $Matches[2]
    }
    if ($mem -match "caches: file (\d+) MiB, screen (\d+) MiB") {
        $s.Caches = [long]$Matches[1] + [long]$Matches[2]
    }
    if ($mem -match "programs: \d+ MiB, may take (\d+) MiB, (\d+) MiB for admins") {
        $s.Users = [long]$Matches[1]
        $s.Admins = [long]$Matches[2]
    }
    return $s
}

function Kill-Leftovers() {
    $ps = Remote "ps"
    foreach ($line in ($ps -split "`n")) {
        if ($line -match '^\s*(\d+)\s+\S+\s+(running|ready|sleep|wait)\s') { Remote "kill $($Matches[1])" | Out-Null }
    }
}

# Starts one grower per core, waits for every refusal and checks the system around it; after kill the frames and the page tables are back to 2 MiB.
function Check-Growers([string]$what, [int]$cores) {
    Kill-Leftovers
    Start-Sleep -Seconds 2
    $before = Mem-State
    Check ($before.Level -eq "green" -and $before.Admins -gt 0) "mem is green with $($before.Admins) MiB for admins before $what" $before.Text
    $ids = @()
    for ($k = 0; $k -lt $cores; $k++) { $ids += Started (Remote "start reserve/grow.tmxl 16") }
    Check (-not ($ids -contains "0")) "$cores growers started $what" ($ids -join " ")
    $granted = 0
    $refused = 0
    $logs = ""
    $deadline = (Get-Date).AddSeconds(90)
    do {
        Start-Sleep -Seconds 2
        $refused = 0
        $granted = 0
        $logs = ""
        foreach ($id in $ids) {
            $log = Remote "log $id"
            $logs += "[$id] $log"
            if ($log -match "grow: refused at (\d+) MiB, free (\d+) MiB") {
                $refused++
                $granted += [long]$Matches[1]
            }
        }
        Write-Output "status: $refused of $cores growers refused"
    } while ($refused -lt $cores -and (Get-Date) -lt $deadline)
    Check ($refused -eq $cores) "every grower was refused $what" $logs
    # What the admins could take is granted, short of a step per grower and the growers' own images and stacks, and beyond it what the caches give back.
    $low = $before.Admins - 16 * $cores - 8 * $cores
    Check ($granted -ge $low -and $granted -le $before.Admins + $before.Caches) "the growers got $granted MiB of the $($before.Admins) MiB admins could take $what" $logs
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    $version = Remote "version"
    $watch.Stop()
    Check ($version -match "TamXOs" -and $watch.ElapsedMilliseconds -lt 5000) "a new SSH login and the shell answer in $($watch.ElapsedMilliseconds) ms $what" $version
    $full = Mem-State
    Check ($full.Users -eq 0 -and ($full.Level -eq "red" -or $full.Level -eq "yellow")) "mem shows level $($full.Level) with nothing left for plain users $what" $full.Text
    $ps = Remote "ps"
    if ($cores -gt 1) {
        $onCores = ([regex]::Matches($ps, "(?m)^\s*\d+\s+$User\s+running\s+\d+%\s+\d+[KM] grow  cpu\d")).Count
        Check ($onCores -ge 1) "ps shows growers on the other cores $what" $ps
    }
    foreach ($id in $ids) {
        $k = Remote "kill $id"
        Check ($k -match "killed $id") "kill $id $what" $k
    }
    Start-Sleep -Seconds 2
    $after = Mem-State
    Check ($after.Level -eq "green" -and [Math]::Abs($after.Free - $before.Free) -le 2) "the memory is back after kill: $($after.Free) MiB free, $($before.Free) before $what" $after.Text
}

try {
    $grow = Join-Path (Split-Path $PSScriptRoot -Parent) "programs\grow.tmxl"
    Remote "mkdir reserve" | Out-Null
    & scp @scpOptions $grow "${target}:reserve/grow.tmxl" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "grow.tmxl uploaded" ""
    foreach ($m in $Machines) {
        $what = "in the instance's own size"
        $log = ""
        if ($m -ne "") {
            $what = "with $m"
            $log = Restart-Boot $m
            Check ($log -match "SELFTEST OK") "TamXOs booted $what" $log
        } else {
            $log = Server "docker logs $Container 2>&1"
        }
        $cores = 1
        if ($log -match "smp: (\d+) cpus") { $cores = [int]$Matches[1] }
        Check-Growers $what $cores
    }
    if ($Machines | Where-Object { $_ -ne "" }) {
        $log = Restart-Boot ""
        Check ($log -match "SELFTEST OK") "TamXOs booted in its own size again" $log
    }
} catch {
    Write-Output "FAIL: $($_.Exception.Message)"
    $failures++
} finally {
    Kill-Leftovers
    Remote "rm reserve/grow.tmxl" | Out-Null
    Remote "rmdir reserve" | Out-Null
}

if ($failures -eq 0) { Write-Output "OK: reserve test passed"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
