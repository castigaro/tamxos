# Checks M53c on tamxos-next: while a program keeps every core busy, the TCP echo answers within a few milliseconds of idle, a transfer through it keeps most of its idle throughput, HTTPS pages and an scp round trip come through, and the cores pump the domain net (cores counts it there).
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [int]$EchoPort = 7007,
    [int]$HttpsPort = 8444,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$Threads = 16,
    [int]$BulkKiB = 2048,
    [int]$SlackMs = 5,
    [double]$KeepShare = 0.7,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
    if (-not $PSBoundParameters.ContainsKey("EchoPort")) { $EchoPort = 7008 }
    if (-not $PSBoundParameters.ContainsKey("HttpsPort")) { $HttpsPort = 8445 }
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
$repo = Split-Path $PSScriptRoot -Parent
$work = Join-Path ([IO.Path]::GetTempPath()) "tamxos-net-cores-test"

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

# The pumps of the domain net counted per processor in cores: cpu0 first, then each core.
function Net-Of([string]$cores) {
    $counts = @{}
    foreach ($m in [regex]::Matches($cores, "(?m)^cpu(\d+) apic .*? net (\d+)")) { $counts[[int]$m.Groups[1].Value] = [long]$m.Groups[2].Value }
    return $counts
}

# The median of 40 round trips of one byte through the TCP echo, in milliseconds, -1 when it failed.
function Echo-Median {
    $times = @()
    $client = New-Object System.Net.Sockets.TcpClient
    try {
        $client.Connect($ServerHost, $EchoPort)
        $client.NoDelay = $true
        $stream = $client.GetStream()
        $stream.ReadTimeout = 5000
        $buf = New-Object byte[] 1
        for ($i = 0; $i -lt 40; $i++) {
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

# Sends the bytes through the echo while reading them back and returns MiB per second, -1 when a byte came back wrong or missing.
function Echo-Bulk([int]$kib) {
    $n = $kib * 1024
    $data = New-Object byte[] $n
    (New-Object Random 71).NextBytes($data)
    $client = New-Object System.Net.Sockets.TcpClient
    try {
        $client.Connect($ServerHost, $EchoPort)
        $client.NoDelay = $true
        $stream = $client.GetStream()
        $stream.ReadTimeout = 20000
        $back = New-Object byte[] $n
        $watch = [Diagnostics.Stopwatch]::StartNew()
        $task = $stream.WriteAsync($data, 0, $n)
        $got = 0
        while ($got -lt $n) {
            $r = $stream.Read($back, $got, [Math]::Min(65536, $n - $got))
            if ($r -le 0) { break }
            $got += $r
        }
        $seconds = $watch.Elapsed.TotalSeconds
        $task.Wait()
        if ($got -ne $n) { return -1 }
        if ([Convert]::ToBase64String($back) -ne [Convert]::ToBase64String($data)) { return -1 }
        return $n / 1MB / $seconds
    } catch {
        return -1
    } finally {
        $client.Close()
    }
}

# Fetches the viewer page over HTTPS ten times with the server's curl, since Windows' Schannel has no ChaCha20, and returns the mean time in milliseconds, -1 when one fetch failed.
function Https-Mean {
    $ErrorActionPreference = "Continue"
    $out = (& ssh $RemoteAlias "for i in 1 2 3 4 5 6 7 8 9 10; do curl -sk -o /dev/null -w '%{http_code} %{size_download} %{time_total}\n' https://127.0.0.1:$HttpsPort/; done" 2>&1 | Out-String)
    $total = 0.0
    $count = 0
    foreach ($m in [regex]::Matches($out, "(?m)^(\d+) (\d+) ([\d.]+)\s*$")) {
        if ($m.Groups[1].Value -ne "200" -or [long]$m.Groups[2].Value -lt 1000) { return -1 }
        $total += [double]::Parse($m.Groups[3].Value, [Globalization.CultureInfo]::InvariantCulture) * 1000
        $count++
    }
    if ($count -ne 10) { return -1 }
    return $total / 10
}

# Sends the file up and back and compares it; the seconds it took, -1 when it failed.
function Round-Trip {
    $ErrorActionPreference = "Continue"
    $watch = [Diagnostics.Stopwatch]::StartNew()
    & scp @scpOptions (Join-Path $work "data.bin") "${target}:netcores/data.bin" 2>&1 | Out-Null
    $back = Join-Path $work "back.bin"
    if (Test-Path $back) { Remove-Item $back }
    & scp @scpOptions "${target}:netcores/data.bin" $back 2>&1 | Out-Null
    $seconds = $watch.Elapsed.TotalSeconds
    if (-not (Test-Path $back)) { return -1 }
    if ((Get-FileHash (Join-Path $work "data.bin")).Hash -ne (Get-FileHash $back).Hash) { return -1 }
    return $seconds
}

$list = Remote "cores"
$cores = 1 + ([regex]::Matches($list, "(?m)^cpu[1-9]\d* apic ")).Count
if ($cores -lt 2) { Write-Output "FAIL: net-cores-test needs more than one core, found $cores"; exit 1 }
if ($list -notmatch "(?m)^cpu0 apic .* net \d+") { Write-Output "FAIL: cores shows no net counts; is a kernel from M53c running?"; Write-Output $list; exit 1 }

if (Test-Path $work) { Remove-Item -Recurse -Force $work }
New-Item -ItemType Directory -Path $work | Out-Null
$bytes = New-Object byte[] (4MB)
(New-Object Random 53).NextBytes($bytes)
[IO.File]::WriteAllBytes((Join-Path $work "data.bin"), $bytes)

$echoWas = & (Join-Path $PSScriptRoot "access.ps1") -Way echo -State on -Instance $Instance -ServerHost $ServerHost
$webWas = & (Join-Path $PSScriptRoot "access.ps1") -Way web -State on -Instance $Instance -ServerHost $ServerHost
$id = "0"
try {
    Remote "mkdir netcores" | Out-Null
    & scp @scpOptions (Join-Path $repo "programs\par.tmxl") "${target}:netcores/par.tmxl" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "par.tmxl uploaded" ""

    $echoIdle = Echo-Median
    $bulkIdle = Echo-Bulk $BulkKiB
    $httpsIdle = Https-Mean
    $tripIdle = Round-Trip
    Check ($echoIdle -ge 0) "the TCP echo answers idle in $([Math]::Round($echoIdle, 2)) ms" ""
    Check ($bulkIdle -gt 0) "$BulkKiB KiB come back through the echo idle at $([Math]::Round($bulkIdle, 2)) MiB/s" ""
    Check ($httpsIdle -ge 0) "the viewer page comes over HTTPS idle in $([Math]::Round($httpsIdle, 1)) ms" ""
    Check ($tripIdle -ge 0) "a 4 MiB scp round trip is intact idle in $([Math]::Round($tripIdle, 1)) s" ""

    $id = Started (Remote "start netcores/par.tmxl spin $Threads")
    Check ($id -ne "0") "par spin $Threads started" ""
    Start-Sleep -Seconds 3
    $busy = Remote "cores"
    $loaded = ([regex]::Matches($busy, "(?m)^cpu[1-9]\d* apic \d+ busy (9\d|10\d)%")).Count
    Check ($loaded -eq $cores - 1) "every core runs the program ($loaded of $($cores - 1) busy)" $busy
    $before = Net-Of $busy

    $echoLoad = Echo-Median
    $bulkLoad = Echo-Bulk $BulkKiB
    $httpsLoad = Https-Mean
    $tripLoad = Round-Trip
    $after = Net-Of (Remote "cores")
    Check ($echoLoad -ge 0 -and $echoLoad -le $echoIdle + $SlackMs) "the TCP echo answers under load in $([Math]::Round($echoLoad, 2)) ms against $([Math]::Round($echoIdle, 2)) ms idle" ""
    Check ($bulkLoad -gt 0 -and $bulkLoad -ge $bulkIdle * $KeepShare) "$BulkKiB KiB come back through the echo under load at $([Math]::Round($bulkLoad, 2)) MiB/s against $([Math]::Round($bulkIdle, 2)) MiB/s idle" ""
    Check ($httpsLoad -ge 0 -and $httpsLoad -le $httpsIdle * 2 + 100) "the viewer page comes over HTTPS under load in $([Math]::Round($httpsLoad, 1)) ms against $([Math]::Round($httpsIdle, 1)) ms idle" ""
    Check ($tripLoad -ge 0) "a 4 MiB scp round trip is intact under load in $([Math]::Round($tripLoad, 1)) s against $([Math]::Round($tripIdle, 1)) s idle" ""
    $pumped = 0
    $pumps = 0
    for ($k = 1; $k -lt $cores; $k++) {
        $d = 0
        if ($after.ContainsKey($k) -and $before.ContainsKey($k)) { $d = $after[$k] - $before[$k] }
        $pumps += $d
        if ($d -gt 0) { $pumped++ }
    }
    Check ($pumped -ge [Math]::Min(2, $cores - 1) -and $pumps -gt 0) "the domain net was pumped on $pumped cores under load, $pumps times" ($after | Out-String)
} catch {
    Write-Output "FAIL: $($_.Exception.Message)"
    $failures++
} finally {
    if ($id -ne "0") { Remote "kill $id" | Out-Null }
    Remote "rm netcores/data.bin" | Out-Null
    Remote "rm netcores/par.tmxl" | Out-Null
    Remote "rmdir netcores" | Out-Null
    if ($echoWas -eq "off") { & (Join-Path $PSScriptRoot "access.ps1") -Way echo -State off -Instance $Instance -ServerHost $ServerHost | Out-Null }
    if ($webWas -eq "off") { & (Join-Path $PSScriptRoot "access.ps1") -Way web -State off -Instance $Instance -ServerHost $ServerHost | Out-Null }
    if (Test-Path $work) { Remove-Item -Recurse -Force $work }
}

if ($failures -eq 0) { Write-Output "OK: the network keeps its pace while every core runs programs"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
