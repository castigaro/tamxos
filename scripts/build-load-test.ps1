# Checks M53 on tamxos-next: build runs on a core of its own, so the TCP echo, an scp round trip and other shells go on meanwhile; the first core refuses other compiles while it runs, and the build still writes its image. Needs the sources selfhost-test uploads.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [int]$EchoPort = 7007,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BuildSeconds = 600,
    [int]$SlackMs = 10,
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
$work = Join-Path ([IO.Path]::GetTempPath()) "tamxos-build-load-test"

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

# The median round trip of 20 single bytes through the TCP echo, in milliseconds.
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

# One shell session kept open over SSH, so a command costs no handshake.
function Open-Session {
    $psi = [System.Diagnostics.ProcessStartInfo]::new("ssh")
    foreach ($a in ($sshOptions + @($target))) { $psi.ArgumentList.Add($a) }
    $psi.UseShellExecute = $false
    $psi.RedirectStandardInput = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $script:session = [System.Diagnostics.Process]::Start($psi)
    $script:sessionRead = $script:session.StandardOutput.ReadLineAsync()
    Ask "version" | Out-Null
}

# Sends a command and version after it, and returns the lines up to version's answer.
function Ask([string]$command) {
    $p = $script:session
    if ($command -eq "version") { $p.StandardInput.Write("version`n") } else { $p.StandardInput.Write("$command`nversion`n") }
    $p.StandardInput.Flush()
    $out = [System.Text.StringBuilder]::new()
    $deadline = (Get-Date).AddSeconds(20)
    while ((Get-Date) -lt $deadline) {
        if ($script:sessionRead.Wait(500)) {
            $line = $script:sessionRead.Result
            if ($null -eq $line) { break }
            $script:sessionRead = $p.StandardOutput.ReadLineAsync()
            [void]$out.AppendLine($line)
            if ($line -match '^TamXOs \d+\.\d+\.\d+\s*$' -and $out.ToString() -match '(?m)^tamxos:\S*[$#] version\s*$') { break }
        }
    }
    return $out.ToString()
}

function Close-Session {
    if ($script:session -ne $null) { try { $script:session.Kill() } catch { } }
}

function Has-Job([string]$cores) {
    return $cores -match "(?m)^cpu\d+ apic \d+ job "
}

# The median of 20 round trips through an open echo connection, in milliseconds.
function Echo-On($client) {
    $times = @()
    try {
        $client.NoDelay = $true
        $stream = $client.GetStream()
        $stream.ReadTimeout = 5000
        $buf = New-Object byte[] 1
        for ($i = 0; $i -lt 20; $i++) {
            $watch = [Diagnostics.Stopwatch]::StartNew()
            $stream.Write([byte[]]@(65 + ($i % 26)), 0, 1)
            if ($stream.Read($buf, 0, 1) -ne 1) { return -1 }
            $times += $watch.Elapsed.TotalMilliseconds
            Start-Sleep -Milliseconds 10
        }
    } catch {
        return -1
    }
    $sorted = $times | Sort-Object
    return $sorted[[int]($sorted.Count / 2)]
}

# Starts build tamxos.toml in a session of its own, its output in log.
function Start-Build([string]$log) {
    return Start-Process -FilePath "ssh" -ArgumentList ($sshOptions + @($target, "build tamxos.toml")) -RedirectStandardOutput $log -RedirectStandardError "$log.err" -NoNewWindow -PassThru
}

# Sends the file up and back and compares it; the seconds the round trip took, -1 when it failed.
function Round-Trip([string]$name) {
    $ErrorActionPreference = "Continue"
    $watch = [Diagnostics.Stopwatch]::StartNew()
    & scp @scpOptions (Join-Path $work "data.bin") "${target}:bload/$name" 2>&1 | Out-Null
    $back = Join-Path $work "$name.back"
    & scp @scpOptions "${target}:bload/$name" $back 2>&1 | Out-Null
    $seconds = $watch.Elapsed.TotalSeconds
    if (-not (Test-Path $back)) { return -1 }
    if ((Get-FileHash (Join-Path $work "data.bin")).Hash -ne (Get-FileHash $back).Hash) { return -1 }
    return $seconds
}

if (Test-Path $work) { Remove-Item -Recurse -Force $work }
New-Item -ItemType Directory -Path $work | Out-Null
$bytes = New-Object byte[] (4MB)
(New-Object Random 53).NextBytes($bytes)
[IO.File]::WriteAllBytes((Join-Path $work "data.bin"), $bytes)

$sources = Remote "ls tamxos.toml"
if ($sources -notmatch "tamxos\.toml") { Write-Output "FAIL: no tamxos.toml on the disk; run selfhost-test first"; exit 1 }
$list = Remote "cores"
$cores = 1 + ([regex]::Matches($list, "(?m)^cpu[1-9]\d* apic ")).Count
if ($cores -lt 2) { Write-Output "FAIL: build-load-test needs more than one core, found $cores"; exit 1 }

$echoWas = & (Join-Path $PSScriptRoot "access.ps1") -Way echo -State on -Instance $Instance -ServerHost $ServerHost
$build = $null
try {
    & ssh @sshOptions $target "mkdir bload" 2>&1 | Out-Null
    $echoIdle = Echo-Median
    $tripIdle = Round-Trip "idle.bin"
    Check ($echoIdle -ge 0) "the TCP echo answers idle in $([Math]::Round($echoIdle, 2)) ms" ""
    Check ($tripIdle -ge 0) "a 4 MiB scp round trip takes $([Math]::Round($tripIdle, 1)) s idle" ""

    # A build takes seconds, so one session stays open and answers within milliseconds; each check counts only while the job runs.
    Open-Session
    $sawJob = $false
    $refused = $false
    $answered = $false
    $echoLoad = -1
    $wrote = $false
    $out = ""
    $list = ""
    for ($attempt = 1; $attempt -le 4 -and -not ($sawJob -and $refused -and $answered -and $echoLoad -ge 0); $attempt++) {
        $log = Join-Path $work "build$attempt.log"
        $client = New-Object System.Net.Sockets.TcpClient
        $client.Connect($ServerHost, $EchoPort)
        $build = Start-Build $log
        $deadline = (Get-Date).AddSeconds(30)
        do {
            $list = Ask "cores"
        } while (-not (Has-Job $list) -and -not $build.HasExited -and (Get-Date) -lt $deadline)
        if (Has-Job $list) {
            $sawJob = $true
            $e = Echo-On $client
            $busy = Ask "check tamxos.toml"
            $version = Ask "version"
            $still = Has-Job (Ask "cores")
            if ($still) {
                $echoLoad = $e
                $refused = $busy -match "the compiler is busy with a build on another core"
                $answered = $version -match "TamXOs \d+\.\d+\.\d+"
            }
        }
        $client.Close()
        if (-not $build.WaitForExit($BuildSeconds * 1000)) { $build.Kill() }
        $out = Get-Content $log -Raw
        if ($out -match "wrote tamxos\.img \(\d+ bytes" -and $out -match "and tamxos\.efi") { $wrote = $true }
    }
    Close-Session
    Check $sawJob "cores shows the build in a job on a core of its own" $list
    Check ($echoLoad -ge 0 -and $echoLoad -le $echoIdle + $SlackMs) "the TCP echo answers during a build in $([Math]::Round($echoLoad, 2)) ms against $([Math]::Round($echoIdle, 2)) ms idle" ""
    Check $refused "the first core refuses another compile meanwhile" ""
    Check $answered "another shell answers during a build" ""
    Check $wrote "the build on the core wrote the image and the loader" $out

    # The scp round trip outlasts a build, so builds follow each other in a session of their own until it ends.
    $stop = Join-Path $work "stop"
    $loop = Start-Job -ScriptBlock {
        param($opts, $tgt, $stopFile)
        $n = 0
        while (-not (Test-Path $stopFile)) {
            & ssh @opts $tgt "build tamxos.toml" 2>&1 | Out-Null
            $n++
        }
        return $n
    } -ArgumentList (,$sshOptions), $target, $stop
    Start-Sleep -Seconds 2
    $tripLoad = Round-Trip "load.bin"
    New-Item -ItemType File -Path $stop | Out-Null
    $builds = Receive-Job -Job $loop -Wait
    Remove-Job -Job $loop
    # Twice the idle time and a second, but never less than 30 s: since 1.20.1 the idle trip takes 3 to 6 s, while the builds still hold the file system for their own writes.
    $bound = [Math]::Max($tripIdle * 2 + 1, 30)
    Check ($tripLoad -ge 0 -and $tripLoad -le $bound -and $builds -ge 2) "a 4 MiB scp round trip takes $([Math]::Round($tripLoad, 1)) s during $builds builds against $([Math]::Round($tripIdle, 1)) s idle (at most $([Math]::Round($bound, 1)) s)" ""
    $after = Remote "check programs/hello.tmxl"
    Check ($after -notmatch "busy") "the first core compiles again after the build" $after
} finally {
    if ($build -ne $null -and -not $build.HasExited) { $build.Kill() }
    Close-Session
    Remote "rm -r bload" | Out-Null
    if ($echoWas -eq "off") { & (Join-Path $PSScriptRoot "access.ps1") -Way echo -State off -Instance $Instance -ServerHost $ServerHost | Out-Null }
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

if ($failures -eq 0) { Write-Output "OK: the build runs on its own core and the kernel keeps serving"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
