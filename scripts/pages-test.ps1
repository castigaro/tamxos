# Checks M54 over SSH on tamxos-next: a charge of 256 MiB answers at once and maps nothing, pages far apart and page by page fill on first use, file reads land in fresh pages, four programs do it at once on the cores while spinning programs are started and killed, a write past the heap ends with a page fault, and the memory is back afterwards.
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

function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return ((& ssh $RemoteAlias $command 2>&1) -join "`n")
}

function Started([string]$out) {
    if ($out -match "started (\d+) ") { return $Matches[1] }
    return "0"
}

# The free MiB from mem.
function Free-Now() {
    $mem = Remote "mem"
    if ($mem -match "memory: \d+ MiB usable, (\d+) MiB free") { return [long]$Matches[1] }
    return -1
}

# The pages filled per processor in cores: cpu0 first, then each core.
function Pages-Of([string]$cores) {
    $counts = @{}
    foreach ($m in [regex]::Matches($cores, "(?m)^cpu(\d+) apic .*? pages (\d+)")) { $counts[[int]$m.Groups[1].Value] = [long]$m.Groups[2].Value }
    return $counts
}

# Waits until every log of the ids holds the pattern, at most seconds long; returns the logs.
function Wait-Logs([string[]]$ids, [string]$pattern, [int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    $logs = @{}
    do {
        Start-Sleep -Seconds 2
        $done = 0
        foreach ($id in $ids) {
            $logs[$id] = Remote "log $id"
            if ($logs[$id] -match $pattern) { $done++ }
        }
    } while ($done -lt $ids.Count -and (Get-Date) -lt $deadline)
    return $logs
}

function Kill-Leftovers() {
    $ps = Remote "ps"
    foreach ($line in ($ps -split "`n")) {
        if ($line -match '^\s*(\d+)\s+\S+\s+(running|ready|sleep|wait)\s') { Remote "kill $($Matches[1])" | Out-Null }
    }
}

try {
    $boot = Server "docker logs $Container 2>&1"
    Check ($boot -match "kernel: heaps filled on first use") "the boot log says heaps are filled on first use" ""
    $root = Split-Path $PSScriptRoot -Parent
    Remote "mkdir /programs" | Out-Null
    Remote "mkdir pages" | Out-Null
    & scp @scpOptions (Join-Path $root "programs\touch.tmxl") "${target}:/programs/touch.tmxl" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "touch.tmxl uploaded" ""
    & scp @scpOptions (Join-Path $root "programs\par.tmxl") "${target}:pages/par.tmxl" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "par.tmxl uploaded" ""
    Kill-Leftovers
    Start-Sleep -Seconds 2
    $free0 = Free-Now
    $pages0 = Pages-Of (Remote "cores")

    # One program alone.
    $id = Started (Remote "start /programs/touch.tmxl 256 100")
    Check ($id -ne "0") "touch started" ""
    $logs = Wait-Logs @($id) "touch: done|fault:|wrong|refused" 60
    $log = $logs[$id]
    $ms = 9999
    $dropped = -1
    if ($log -match "touch: reserved 256 MiB in (\d+) ms, free dropped (\d+) MiB") {
        $ms = [long]$Matches[1]
        $dropped = [long]$Matches[2]
    }
    Check ($ms -le 50) "a charge of 256 MiB answers in $ms ms" $log
    Check ($dropped -ge 255 -and $dropped -le 258) "the charge held back $dropped MiB at once" $log
    Check ($log -match "touch: 8 pages far apart ok") "eight pages far apart start as zeros and keep what was written" $log
    Check ($log -match "touch: 64 MiB page by page in \d+ ms, sum 0") "64 MiB filled page by page, all zeros" $log
    Check ($log -match "touch: 100 of 100 reads into fresh pages ok") "100 file reads went into fresh pages" $log
    $back = -1
    if ($log -match "touch: shrink gave back (\d+) MiB") { $back = [long]$Matches[1] }
    Check ($back -ge 254) "shrink gave $back MiB back" $log
    Check ($log -match "touch: done") "touch ended well" $log

    # Four at once on the cores while spinning programs start and end.
    $ids = @()
    for ($k = 0; $k -lt 4; $k++) { $ids += Started (Remote "start /programs/touch.tmxl 128 400") }
    Check (-not ($ids -contains "0")) "four touch programs started" ($ids -join " ")
    for ($round = 0; $round -lt 5; $round++) {
        $spin = Started (Remote "start pages/par.tmxl spin 4")
        Start-Sleep -Milliseconds 800
        if ($spin -ne "0") { Remote "kill $spin" | Out-Null }
    }
    $logs = Wait-Logs $ids "touch: done|fault:|wrong|refused" 120
    $all = ""
    $good = 0
    foreach ($i in $ids) {
        $all += "[$i] $($logs[$i])"
        if ($logs[$i] -match "touch: 400 of 400 reads into fresh pages ok" -and $logs[$i] -match "touch: done") { $good++ }
    }
    Check ($good -eq 4) "the four programs filled their pages and read 400 times each while others were killed" $all
    $cores = Remote "cores"
    Check ($cores -notmatch "(?m)^cpu\d+ apic \d+ off") "no core stopped" $cores
    $pages1 = Pages-Of $cores
    $onCores = 0
    foreach ($k in $pages1.Keys) { if ($k -gt 0) { $onCores += $pages1[$k] - $(if ($pages0.ContainsKey($k)) { $pages0[$k] } else { 0 }) } }
    Check ($onCores -gt 0) "the cores filled $onCores pages themselves" $cores

    # A write past the heap.
    $bid = Started (Remote "start /programs/touch.tmxl beyond")
    $logs = Wait-Logs @($bid) "fault:|did not fault" 30
    $blog = $logs[$bid]
    Check ($blog -match "touch: beyond" -and $blog -match "fault: #PF at" -and $blog -notmatch "did not fault") "a write past the heap ends with a page fault" $blog
    $ps = Remote "ps"
    Check ($ps -match "(?m)^\s*$bid\s+\S+\s+fault") "ps shows the fault" $ps

    Start-Sleep -Seconds 2
    $free1 = Free-Now
    Check ([Math]::Abs($free1 - $free0) -le 2) "the memory is back: $free1 MiB free, $free0 before" ""
    $version = Remote "version"
    Check ($version -match "TamXOs") "the shell answers" $version
} catch {
    Write-Output "FAIL: $($_.Exception.Message)"
    $failures++
} finally {
    Kill-Leftovers
    Remote "rm /programs/touch.tmxl" | Out-Null
    Remote "rm pages/par.tmxl" | Out-Null
    Remote "rmdir pages" | Out-Null
}

if ($failures -eq 0) { Write-Output "OK: pages test passed"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
