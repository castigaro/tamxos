# Measures scp and scp -O throughput with 2 MiB transfers, repeats them under 2 % injected packet loss (netloss 20, in thousandths) and checks that the system stays healthy.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$LossPermille = 20,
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
$scpOptions = @("-P", "$Port") + $common
$target = "$User@$ServerHost"
$failures = 0
$name = "net-load.bin"
$size = 2097152
$work = Join-Path ([System.IO.Path]::GetTempPath()) "tamxos-net-load-test"
$upload = Join-Path $work "up.bin"
$download = Join-Path $work "down.bin"

function Check([bool]$ok, [string]$what, [string]$detail) {
    if ($ok) {
        Write-Output "OK: $what"
    } else {
        Write-Output "FAIL: $what"
        if ($detail -ne "") { Write-Output $detail }
        $script:failures++
    }
}

function Remote([string]$command) {
    return (& ssh @sshOptions $target $command 2>&1 | Out-String)
}

function Hash([string]$path) {
    if (-not (Test-Path $path)) { return "missing" }
    return (Get-FileHash -Algorithm SHA256 $path).Hash
}

function Delete([string]$path) {
    if (Test-Path $path) { [System.IO.File]::Delete($path) }
}

# Runs one transfer, prints the rate and returns whether scp succeeded.
function Transfer([string]$label, [string[]]$arguments) {
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    & scp @arguments 2>&1 | Out-Null
    $code = $LASTEXITCODE
    $watch.Stop()
    $seconds = [Math]::Max($watch.Elapsed.TotalSeconds, 0.001)
    $rate = [Math]::Round($size / 1024 / $seconds)
    Write-Output ("{0}: {1} KB/s ({2:N1} s)" -f $label, $rate, $seconds)
    return ($code -eq 0)
}

# Uploads and downloads the file with SFTP and with scp -O and checks the content each time.
function Run-Transfers([string]$phase) {
    foreach ($mode in @("sftp", "scp -O")) {
        $extra = @()
        if ($mode -eq "scp -O") { $extra = @("-O") }
        Delete $download
        $ok = Transfer "$phase upload via $mode" ($scpOptions + $extra + @($upload, "${target}:$name"))
        $ls = Remote "ls $name"
        Check ($ok -and ($ls -match "$([regex]::Escape($name))  $size")) "$phase upload via $mode stored $size bytes" $ls
        $ok = Transfer "$phase download via $mode" ($scpOptions + $extra + @("${target}:$name", $download))
        Check ($ok -and ((Hash $download) -eq $script:uploadHash)) "$phase download via $mode has the same content" "hash $(Hash $download), expected $($script:uploadHash)"
    }
}

New-Item -ItemType Directory -Force $work | Out-Null
Delete $upload
Delete $download
Remote "rm $name" | Out-Null

$bytes = New-Object byte[] $size
(New-Object System.Random 13).NextBytes($bytes)
[System.IO.File]::WriteAllBytes($upload, $bytes)
$uploadHash = Hash $upload

Run-Transfers "clean"

$out = Remote "netloss $LossPermille"
Write-Output $out
Check ($out -match "$LossPermille") "netloss $LossPermille was accepted" $out
$before = Remote "net"

Run-Transfers "lossy"

$after = Remote "net"
$stats = Remote "netloss"
Write-Output "net before the lossy transfers:"
Write-Output $before
Write-Output "net after the lossy transfers:"
Write-Output $after
Write-Output "netloss counters:"
Write-Output $stats

$out = Remote "netloss 0"
Check ($out -match "0") "netloss 0 switched the loss off" $out
$version = Remote "version"
Check ($version -match "TamXOs") "the system answers version after the lossy transfers" $version
$net = Remote "net"
Check ($net.Length -gt 0) "net still answers" $net

Remote "rm $name" | Out-Null
Delete $upload
Delete $download
try { [System.IO.Directory]::Delete($work) } catch { }
if ($failures -eq 0) { Write-Output "OK: SSH transfers survive $LossPermille/1000 packet loss and the system stays healthy"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
