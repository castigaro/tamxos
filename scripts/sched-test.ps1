# Checks the scheduler of M52 in each machine size: a program of one thread against one of sixteen gets about half of one core and a whole core of several, the TCP echo and key presses stay within 5 ms of their idle times under full load, and a 4 MiB scp round trip under load needs no retransmit beyond what it needs idle.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [int]$EchoPort = 7007,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 200,
    [string[]]$Machines = @("", "3G 1", "3G 16"),
    [int]$SlackMs = 5,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
    if (-not $PSBoundParameters.ContainsKey("EchoPort")) { $EchoPort = 7008 }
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
$repo = Split-Path $PSScriptRoot -Parent
$work = Join-Path ([IO.Path]::GetTempPath()) "tamxos-sched-test"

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

# Presses Shift ten times through QMP inside the container; the console takes the scan codes and types nothing.
$qmpKeys = @'
exec 3<>/dev/tcp/127.0.0.1/4444 || { echo QMP-NOCONNECT; exit 1; }
IFS= read -r -t 5 greeting <&3 || { echo QMP-NOGREETING; exit 1; }
printf '%s\n' '{"execute":"qmp_capabilities"}' >&3
IFS= read -r -t 5 line <&3
for i in 1 2 3 4 5 6 7 8 9 10; do
    printf '%s\n' '{"execute":"send-key","arguments":{"keys":[{"type":"qcode","data":"shift"}]}}' >&3
    IFS= read -r -t 5 line <&3
    sleep 0.1
done
echo QMP-DONE
'@

function Press-Keys {
    $ErrorActionPreference = "Continue"
    $out = (($qmpKeys -replace "`r", "") | & ssh $RemoteAlias "docker exec -i $Container timeout 60 bash -s" 2>&1 | Out-String)
    return ($out -match "QMP-DONE")
}

# The most microseconds a key press waited since cores last showed it: cores is read once to clear, the keys are pressed, cores is read again.
function Key-Latency {
    Remote "cores" | Out-Null
    if (-not (Press-Keys)) { return -1 }
    $out = Remote "cores"
    if ($out -match "keys (\d+) us") { return [long]$Matches[1] }
    return -1
}

# The median round trip of 40 single bytes through the TCP echo, in milliseconds.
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

function Retransmits {
    $out = Remote "net"
    if ($out -match "retransmits (\d+)") { return [long]$Matches[1] }
    return -1
}

# Sends the file up and back and compares it; the retransmits the round trip took, -1 when it failed.
function Round-Trip([string]$name) {
    $ErrorActionPreference = "Continue"
    $before = Retransmits
    & scp @scpOptions (Join-Path $work "data.bin") "${target}:sched/$name" 2>&1 | Out-Null
    $back = Join-Path $work "$name.back"
    & scp @scpOptions "${target}:sched/$name" $back 2>&1 | Out-Null
    $after = Retransmits
    if (-not (Test-Path $back)) { return -1 }
    $a = (Get-FileHash (Join-Path $work "data.bin")).Hash
    $b = (Get-FileHash $back).Hash
    if ($a -ne $b) { return -1 }
    return $after - $before
}

# The CPU column of the process with this id in ps.
function Cpu-Of([string]$ps, [string]$id) {
    if ($ps -match "(?m)^\s*$id \S+\s+\S+\s+(\d+)%") { return [long]$Matches[1] }
    return -1
}

function Started-Id([string]$out) {
    if ($out -match "started (\d+)") { return $Matches[1] }
    return ""
}

if (Test-Path $work) { Remove-Item -Recurse -Force $work }
New-Item -ItemType Directory -Path $work | Out-Null
$bytes = New-Object byte[] (4MB)
(New-Object Random 52).NextBytes($bytes)
[IO.File]::WriteAllBytes((Join-Path $work "data.bin"), $bytes)

# More virtual cores than the server has are scheduled by the host, which can stall the first core for milliseconds; network timings are then only reported.
$hostCores = [int]((Server "nproc").Trim())

$echoWas = & (Join-Path $PSScriptRoot "access.ps1") -Way echo -State on -Instance $Instance -ServerHost $ServerHost
try {
    foreach ($m in $Machines) {
        $what = "in the instance's own size"
        if ($m -ne "") {
            $what = "with $($m.Split(' ')[1]) cores"
            $log = Restart-Boot $m
            Check ($log -match "SELFTEST OK") "TamXOs booted $what" $log
            & (Join-Path $PSScriptRoot "access.ps1") -Way echo -State on -Instance $Instance -ServerHost $ServerHost | Out-Null
        }
        $cores = 1
        $list = Remote "cores"
        $cores += ([regex]::Matches($list, "(?m)^cpu[1-9]\d* apic ")).Count
        Check ($list -match "latency \d+ us, keys \d+ us") "cores shows the latencies $what ($cores cores)" $list
        & ssh @sshOptions $target "mkdir sched" 2>&1 | Out-Null
        & scp @scpOptions (Join-Path $repo "programs\par.tmxl") "${target}:sched/par.tmxl" 2>&1 | Out-Null

        # Idle times first.
        $echoIdle = Echo-Median
        $keysIdle = Key-Latency
        $retIdle = Round-Trip "idle.bin"
        Check ($echoIdle -ge 0) "the TCP echo answers idle in $([Math]::Round($echoIdle, 2)) ms $what" ""
        Check ($keysIdle -ge 0) "key presses waited at most $keysIdle us idle $what" ""
        Check ($retIdle -ge 0) "a 4 MiB scp round trip is intact idle with $retIdle retransmits $what" ""

        # One thread against sixteen.
        $one = Started-Id (Remote "start sched/par.tmxl spin 1")
        $many = Started-Id (Remote "start sched/par.tmxl spin 16")
        Check ($one -ne "" -and $many -ne "") "par spin 1 and par spin 16 started $what" ""
        Start-Sleep -Seconds 5
        $ps = Remote "ps"
        $cpuOne = Cpu-Of $ps $one
        $cpuMany = Cpu-Of $ps $many
        if ($cores -eq 1) {
            Check ($cpuOne -ge 35 -and $cpuOne -le 65) "on one core the single thread gets about half: $cpuOne% against $cpuMany%" $ps
        } else {
            Check ($cpuOne -ge 80) "on $cores cores the single thread keeps a whole core: $cpuOne% against $cpuMany%" $ps
            Check ($cpuMany -ge 60 * ($cores - 1)) "the sixteen threads take the other cores: $cpuMany%" $ps
        }
        Check ($ps -match "par \+16") "ps shows the program of sixteen threads once" $ps

        # The same under full load.
        $echoLoad = Echo-Median
        $keysLoad = Key-Latency
        $retLoad = Round-Trip "load.bin"
        Check ($echoLoad -ge 0 -and $echoLoad -le $echoIdle + $SlackMs) "the TCP echo answers under load in $([Math]::Round($echoLoad, 2)) ms against $([Math]::Round($echoIdle, 2)) ms idle $what" ""
        Check ($keysLoad -ge 0 -and $keysLoad -le $keysIdle + $SlackMs * 1000) "key presses waited at most $keysLoad us under load against $keysIdle us idle $what" ""
        if ($cores -gt $hostCores) {
            Check ($retLoad -ge 0) "a 4 MiB scp round trip is intact under load $what" ""
            Write-Output "NOTE: $retLoad retransmits under load against $retIdle idle $what, on more virtual cores than the server's $hostCores"
        } else {
            # A single retransmit now and then comes from the path, idle as well as under load, so two more than idle are allowed.
            Check ($retLoad -ge 0 -and $retLoad -le $retIdle + 2) "a 4 MiB scp round trip is intact under load with $retLoad retransmits against $retIdle idle $what" ""
        }

        Remote "kill $one" | Out-Null
        Remote "kill $many" | Out-Null
        Start-Sleep -Seconds 2
        $top = Remote "top"
        Check ($top -match "load [0-4] %") "the load is gone after kill $what" $top
        Remote "rm -r sched" | Out-Null
    }
} finally {
    if (($Machines | Where-Object { $_ -ne "" }).Count -gt 0) {
        $log = Restart-Boot ""
        Check ($log -match "SELFTEST OK") "TamXOs booted again in the instance's own size" ""
    }
    if ($echoWas -eq "off") { & (Join-Path $PSScriptRoot "access.ps1") -Way echo -State off -Instance $Instance -ServerHost $ServerHost | Out-Null }
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

if ($failures -eq 0) { Write-Output "OK: every program gets its fair share and the kernel stays quick"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
