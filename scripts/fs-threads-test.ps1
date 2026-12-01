# Checks M53b on tamxos-next: sixteen threads of one program write, read back, check and remove files at once with no wrong byte, the file services run on the cores (cores counts them there), and the TCP echo and another shell answer meanwhile.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [int]$EchoPort = 7007,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$Threads = 16,
    [int]$KiB = 256,
    [int]$Rounds = 4,
    [int]$RunSeconds = 300,
    [int]$SlackMs = 25,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
    if (-not $PSBoundParameters.ContainsKey("EchoPort")) { $EchoPort = 7008 }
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

# The file services counted per processor in cores: cpu0 first, then each core.
function Files-Of([string]$cores) {
    $counts = @{}
    foreach ($m in [regex]::Matches($cores, "(?m)^cpu(\d+) apic .*? files (\d+)")) { $counts[[int]$m.Groups[1].Value] = [long]$m.Groups[2].Value }
    return $counts
}

# The median of 20 round trips of one byte through the TCP echo, in milliseconds, -1 when it failed.
function Echo-Median {
    $times = @()
    $client = New-Object System.Net.Sockets.TcpClient
    try {
        $client.Connect($ServerHost, $EchoPort)
        $client.NoDelay = $true
        $stream = $client.GetStream()
        $stream.ReadTimeout = 5000
        $buf = New-Object byte[] 1
        for ($i = 0; $i -lt 20; $i++) {
            $watch = [Diagnostics.Stopwatch]::StartNew()
            $stream.Write([byte[]]@(65 + ($i % 26)), 0, 1)
            if ($stream.Read($buf, 0, 1) -ne 1) { return -1 }
            $times += $watch.Elapsed.TotalMilliseconds
            Start-Sleep -Milliseconds 20
        }
    } catch {
        return -1
    } finally {
        $client.Close()
    }
    $sorted = $times | Sort-Object
    return $sorted[[int]($sorted.Count / 2)]
}

$list = Remote "cores"
$cores = 1 + ([regex]::Matches($list, "(?m)^cpu[1-9]\d* apic ")).Count
if ($cores -lt 2) { Write-Output "FAIL: fs-threads-test needs more than one core, found $cores"; exit 1 }
if ($list -notmatch "(?m)^cpu0 apic .* files \d+") { Write-Output "FAIL: cores shows no file counts; is a kernel from M53b running?"; Write-Output $list; exit 1 }

$echoWas = & (Join-Path $PSScriptRoot "access.ps1") -Way echo -State on -Instance $Instance -ServerHost $ServerHost
$id = "0"
try {
    $prog = Join-Path (Split-Path $PSScriptRoot -Parent) "programs\fsload.tmxl"
    Remote "mkdir fsload" | Out-Null
    & scp @scpOptions $prog "${target}:fsload/fsload.tmxl" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "fsload.tmxl uploaded" ""
    $echoIdle = Echo-Median
    Check ($echoIdle -ge 0) "the TCP echo answers idle in $([Math]::Round($echoIdle, 2)) ms" ""
    $before = Files-Of (Remote "cores")

    $id = Started (Remote "start fsload/fsload.tmxl $Threads $KiB $Rounds")
    Check ($id -ne "0") "fsload started with $Threads threads" ""

    # While the threads run: the echo, another shell and the counts on the cores.
    $echoLoad = -1
    $answered = $false
    $sawRunning = $false
    $ps = ""
    $deadline = (Get-Date).AddSeconds($RunSeconds)
    while ($id -ne "0" -and (Get-Date) -lt $deadline) {
        $ps = Remote "ps"
        if ($ps -match "(?m)^\s*$id\s+\S+\s+(done|fault|bounds|index|killed)") { break }
        if (-not $sawRunning -and $ps -match "(?m)^\s*$id\s+.*fsload \+\d+") {
            $sawRunning = $true
            $echoLoad = Echo-Median
            $watch = [Diagnostics.Stopwatch]::StartNew()
            $version = Remote "version"
            $answered = $version -match "TamXOs \d+\.\d+\.\d+" -and $watch.ElapsedMilliseconds -lt 5000
        }
        Write-Output "status: waiting for $id"
        Start-Sleep -Seconds 2
    }
    $log = Remote "log $id"
    $after = Files-Of (Remote "cores")
    $expect = $Threads * $KiB * $Rounds
    Check ($ps -match "(?m)^\s*$id\s+$User\s+done 0\s" -and $log -match "fsload: $Threads threads checked $expect KiB in \d+ ms on \d+ cores, 0 errors, ok") "$Threads threads wrote, read back and checked $expect KiB with no wrong byte" "$ps$log"
    Check $sawRunning "ps showed the program with its threads" $ps
    Check ($echoLoad -ge 0 -and $echoLoad -le $echoIdle + $SlackMs) "the TCP echo answers meanwhile in $([Math]::Round($echoLoad, 2)) ms against $([Math]::Round($echoIdle, 2)) ms idle" ""
    Check $answered "another shell answers meanwhile" ""
    $onCores = 0
    $served = 0
    for ($k = 1; $k -lt $cores; $k++) {
        $d = 0
        if ($after.ContainsKey($k) -and $before.ContainsKey($k)) { $d = $after[$k] - $before[$k] }
        $served += $d
        if ($d -gt 0) { $onCores++ }
    }
    Check ($onCores -ge [Math]::Min(2, $cores - 1) -and $served -gt 0) "the file services ran on $onCores cores, $served calls there" ($after | Out-String)
    $left = Remote "ls"
    Check ($left -notmatch "fsload-\d+\.bin") "every thread removed its file" $left
} catch {
    Write-Output "FAIL: $($_.Exception.Message)"
    $failures++
} finally {
    if ($id -ne "0") {
        $ps = Remote "ps"
        if ($ps -match "(?m)^\s*$id\s+\S+\s+(running|ready|sleep|wait)\s") { Remote "kill $id" | Out-Null }
    }
    Remote "rm fsload/fsload.tmxl" | Out-Null
    Remote "rmdir fsload" | Out-Null
    if ($echoWas -eq "off") { & (Join-Path $PSScriptRoot "access.ps1") -Way echo -State off -Instance $Instance -ServerHost $ServerHost | Out-Null }
}

if ($failures -eq 0) { Write-Output "OK: sixteen threads work on files at once on the cores"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
