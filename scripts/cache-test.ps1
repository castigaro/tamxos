# Checks the caches of M56a over SSH: the file cache grows to its goal once the memory has been green for a while and the screen's RAM copy is there, growers drive the memory to yellow and both caches give their frames back while a file still reads intact, and after kill both come back.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [string]$Container = "tamxos",
    [int]$TimeoutSeconds = 20,
    [int]$GrowSeconds = 120,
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
$work = Join-Path ([System.IO.Path]::GetTempPath()) "tamxos-cache-test"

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

function Kill-Leftovers() {
    $ps = Remote "ps"
    foreach ($line in ($ps -split "`n")) {
        if ($line -match '^\s*(\d+)\s+\S+\s+(running|ready|sleep|wait|page)\s') { Remote "kill $($Matches[1])" | Out-Null }
    }
}

# The level, the usable MiB and both caches from mem, and the file cache's size from df.
function Cache-State() {
    $mem = Remote "mem"
    $df = Remote "df"
    $s = @{ Level = ""; Usable = -1; File = -1; Screen = -1; Df = -1; Text = "$mem$df" }
    if ($mem -match "memory: (\d+) MiB usable, \d+ MiB free, level (\w+)") {
        $s.Usable = [long]$Matches[1]
        $s.Level = $Matches[2]
    }
    if ($mem -match "caches: file (\d+) MiB, screen (\d+) MiB") {
        $s.File = [long]$Matches[1]
        $s.Screen = [long]$Matches[2]
    }
    if ($df -match "cache: (\d+) MiB, \d+ hits") { $s.Df = [long]$Matches[1] }
    return $s
}

# The file cache's goal in MiB: a hundredth of the RAM, 4 MiB to 1 GiB, less the screen's copy, rounded down to a power of two from 1 MiB.
function Goal([long]$usable, [long]$screen) {
    $cache = [Math]::Floor($usable / 100)
    if ($cache -lt 4) { $cache = 4 }
    if ($cache -gt 1024) { $cache = 1024 }
    $cache -= $screen
    $g = 1
    while ($g * 2 -le $cache) { $g *= 2 }
    return $g
}

# Waits until the file cache is at its goal and the screen's copy is there; frames of the owner cache beyond both, such as a lost copy, keep it waiting.
function Wait-Grown([string]$what) {
    $deadline = (Get-Date).AddSeconds($GrowSeconds)
    $s = Cache-State
    do {
        $s = Cache-State
        $goal = Goal $s.Usable $s.Screen
        if ($s.Level -eq "green" -and $s.Screen -gt 0 -and $s.Df -eq $goal -and $s.File -ge $goal - 1 -and $s.File -le $goal + 1) { return $s }
        Start-Sleep -Seconds 3
    } while ((Get-Date) -lt $deadline)
    Check $false "the caches grew $what" $s.Text
    return $s
}

function Hash-Of([string]$path) { return (Get-FileHash -Algorithm SHA256 $path).Hash }

try {
    New-Item -ItemType Directory -Force $work | Out-Null
    Kill-Leftovers
    $grow = Join-Path (Split-Path $PSScriptRoot -Parent) "programs\grow.tmxl"
    Remote "mkdir cache" | Out-Null
    & scp @scpOptions $grow "${target}:cache/grow.tmxl" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "grow.tmxl uploaded" ""
    $data = Join-Path $work "data.bin"
    $bytes = New-Object byte[] (4 * 1048576)
    (New-Object System.Random 56).NextBytes($bytes)
    [System.IO.File]::WriteAllBytes($data, $bytes)
    & scp @scpOptions $data "${target}:cache/data.bin" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "a file of 4 MiB uploaded" ""
    $want = Hash-Of $data

    # 1: once the memory has been green for 30 s the file cache is at its goal and the screen has its copy.
    $s = Wait-Grown "after the boot"
    $goal = Goal $s.Usable $s.Screen
    Check ($s.Df -eq $goal -and $s.Screen -gt 0) "the file cache holds $($s.Df) MiB, its goal of $goal MiB, beside a screen copy of $($s.Screen) MiB" $s.Text

    # 2: growers drive the memory to yellow or below, and both caches give their frames back.
    $log = (& ssh $RemoteAlias "docker logs $Container 2>&1" 2>&1) -join "`n"
    $cores = 1
    if ($log -match "smp: (\d+) cpus") { $cores = [int]$Matches[1] }
    $ids = @()
    for ($k = 0; $k -lt $cores; $k++) { $ids += Started (Remote "start cache/grow.tmxl 16") }
    Check (-not ($ids -contains "0")) "$cores growers started" ($ids -join " ")
    $refused = 0
    $deadline = (Get-Date).AddSeconds(90)
    do {
        Start-Sleep -Seconds 2
        $refused = 0
        foreach ($id in $ids) {
            if ((Remote "log $id") -match "grow: refused at") { $refused++ }
        }
    } while ($refused -lt $cores -and (Get-Date) -lt $deadline)
    Check ($refused -eq $cores) "every grower was refused" ""
    # The caches shrink in steps after the refusals, so the state is read again until it holds or 15 s pass.
    $deadline = (Get-Date).AddSeconds(15)
    do {
        Start-Sleep -Seconds 1
        $low = Cache-State
    } while (-not ($low.Level -ne "green" -and $low.File -eq 0 -and $low.Screen -eq 0 -and $low.Df -eq 1) -and (Get-Date) -lt $deadline)
    Check ($low.Level -ne "green" -and $low.File -eq 0 -and $low.Screen -eq 0 -and $low.Df -eq 1) "at level $($low.Level) the file cache is down to its static MiB and the screen's copy is gone" $low.Text

    # 3: the file reads back intact without the cache, and the shell answers.
    $back = Join-Path $work "back1.bin"
    & scp @scpOptions "${target}:cache/data.bin" $back 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0 -and (Hash-Of $back) -eq $want) "the file reads back intact while the caches are small" ""
    Check ((Remote "version") -match "TamXOs") "the shell answers at level $($low.Level)" ""

    # 4: after kill the level is green again, and 30 s later both caches are back.
    foreach ($id in $ids) { Remote "kill $id" | Out-Null }
    $ids = @()
    $again = Wait-Grown "after kill"
    Check ($again.Df -eq $goal -and $again.Screen -eq $s.Screen) "after kill the file cache holds $($again.Df) MiB and the screen's copy $($again.Screen) MiB again" $again.Text
    $back = Join-Path $work "back2.bin"
    & scp @scpOptions "${target}:cache/data.bin" $back 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0 -and (Hash-Of $back) -eq $want) "the file reads back intact through the grown cache" ""
} catch {
    Write-Output "FAIL: $($_.Exception.Message)"
    $failures++
} finally {
    Kill-Leftovers
    Remote "rm cache/grow.tmxl" | Out-Null
    Remote "rm cache/data.bin" | Out-Null
    Remote "rmdir cache" | Out-Null
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

if ($failures -eq 0) { Write-Output "OK: cache test passed"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
