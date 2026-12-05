# Checks M53d on tamxos-next: the desktop's tests pass while builds run on a core and 4 MiB scp round trips run through the network, the programs' test while the transfers go on, and the cores draw program windows and read the input too. Needs the sources selfhost-test uploads.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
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
$common = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $common
$scpOptions = @("-O", "-P", "$Port") + $common
$target = "$User@$ServerHost"
$failures = 0
$work = Join-Path ([IO.Path]::GetTempPath()) "tamxos-desk-load-test"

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

# The sum of the desk counts of the cores beside the first in the output of cores.
function Desk-On-Cores([string]$list) {
    $n = 0
    foreach ($m in [regex]::Matches($list, "(?m)^cpu[1-9]\d* apic .* desk (\d+)")) { $n += [int64]$m.Groups[1].Value }
    return $n
}

# Runs one of the desktop's test scripts and shows the end of its output when it fails.
function Run-Test([string]$name, [hashtable]$more = @{}) {
    $log = Join-Path $work "$name.log"
    & (Join-Path $PSScriptRoot "$name.ps1") -Instance $Instance -ServerHost $ServerHost @more *> $log
    $ok = $LASTEXITCODE -eq 0
    $tail = (Select-String -Path $log -Pattern "^FAIL" -Context 0,1 | ForEach-Object { $_.ToString() }) -join "`n"
    Check $ok "$name passes while builds and transfers run" $tail
}

if (Test-Path $work) { Remove-Item -Recurse -Force $work }
New-Item -ItemType Directory -Path $work | Out-Null
$bytes = New-Object byte[] (4MB)
(New-Object Random 534).NextBytes($bytes)
$data = Join-Path $work "data.bin"
[IO.File]::WriteAllBytes($data, $bytes)

$sources = Remote "ls tamxos.toml"
if ($sources -notmatch "tamxos\.toml") { Write-Output "FAIL: no tamxos.toml on the disk; run selfhost-test first"; exit 1 }
$list = Remote "cores"
$cores = 1 + ([regex]::Matches($list, "(?m)^cpu[1-9]\d* apic ")).Count
if ($cores -lt 2) { Write-Output "FAIL: desk-load-test needs more than one core, found $cores"; exit 1 }
$deskBefore = Desk-On-Cores $list

$stop = Join-Path $work "stop"
$builds = $null
$trips = $null
try {
    & ssh @sshOptions $target "mkdir dload" 2>&1 | Out-Null
    # Builds follow each other in sessions of their own, each on a core.
    $builds = Start-Job -ScriptBlock {
        param($opts, $tgt, $stopFile)
        $n = 0
        $wrote = 0
        while (-not (Test-Path $stopFile)) {
            $out = (& ssh @opts $tgt "build tamxos.toml" 2>&1 | Out-String)
            $n++
            if ($out -match "wrote tamxos\.img \(\d+ bytes") { $wrote++ }
        }
        return "$n $wrote"
    } -ArgumentList (,$sshOptions), $target, (Join-Path $work "stop-builds")
    # 4 MiB go up and come back, again and again, and must come back unchanged.
    $trips = Start-Job -ScriptBlock {
        param($opts, $tgt, $stopFile, $file, $dir)
        $n = 0
        $bad = 0
        while (-not (Test-Path $stopFile)) {
            $back = Join-Path $dir "back.bin"
            if (Test-Path $back) { Remove-Item $back }
            & scp @opts $file "${tgt}:dload/data.bin" 2>&1 | Out-Null
            & scp @opts "${tgt}:dload/data.bin" $back 2>&1 | Out-Null
            $n++
            if (-not (Test-Path $back) -or (Get-FileHash $file).Hash -ne (Get-FileHash $back).Hash) { $bad++ }
        }
        return "$n $bad"
    } -ArgumentList (,$scpOptions), $target, $stop, $data, $work
    Start-Sleep -Seconds 5

    # desktop-test starts no program here, since a build refuses every start of the first core (M53); its program step runs on its own.
    Run-Test "desktop-test" @{ NoStart = $true }
    Run-Test "console-test"

    # A build refuses every other compile of the first core (M53), so the programs of apps-test start only once the builds stopped; the transfers go on.
    $buildStop = Join-Path $work "stop-builds"
    New-Item -ItemType File -Path $buildStop | Out-Null
    $b = (Receive-Job -Job $builds -Wait) -split " "
    Run-Test "apps-test"

    New-Item -ItemType File -Path $stop | Out-Null
    $t = (Receive-Job -Job $trips -Wait) -split " "
    Check ([int]$b[0] -ge 1 -and [int]$b[1] -eq [int]$b[0]) "$($b[0]) builds ran meanwhile and each wrote its image" ""
    Check ([int]$t[0] -ge 1 -and [int]$t[1] -eq 0) "$($t[0]) scp round trips of 4 MiB ran meanwhile and came back unchanged" ""
    $list = Remote "cores"
    $deskAfter = Desk-On-Cores $list
    Check ($deskAfter -gt $deskBefore) "the cores drew program windows and read the input themselves ($($deskAfter - $deskBefore) times)" $list
} finally {
    foreach ($f in @($stop, (Join-Path $work "stop-builds"))) { if (-not (Test-Path $f)) { New-Item -ItemType File -Path $f | Out-Null } }
    foreach ($j in @($builds, $trips)) { if ($j -ne $null) { Stop-Job -Job $j -ErrorAction SilentlyContinue; Remove-Job -Job $j -Force -ErrorAction SilentlyContinue } }
    Remote "rm -r dload" | Out-Null
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

if ($failures -eq 0) { Write-Output "OK: the desktop keeps working while builds and transfers run"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
