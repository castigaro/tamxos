# Copies a file into TamXOs with scp, reads it back through the shell and scp, and checks that it survives a container restart.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [switch]$SkipRestart,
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
$name = "storage-test.txt"
$tmp = [System.IO.Path]::GetTempPath()
$upload = Join-Path $tmp "tamxos-storage-up.txt"
$download = Join-Path $tmp "tamxos-storage-down.txt"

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

# A text file of about 20 KiB so that the file needs several blocks.
$lines = 1..400 | ForEach-Object { "line {0:d4} TamXOs storage test {1}" -f $_, ("x" * 20) }
[System.IO.File]::WriteAllText($upload, ($lines -join "`n") + "`n")
$uploadBytes = [System.IO.File]::ReadAllBytes($upload)
$uploadHash = (Get-FileHash -Algorithm SHA256 $upload).Hash

& scp @scpOptions $upload "${target}:$name" 2>&1 | Out-Null
Check ($LASTEXITCODE -eq 0) "scp uploaded $name" "scp exit code $LASTEXITCODE"

$ls = Remote "ls"
Check ($ls -match [regex]::Escape($name) -and $ls -match "$($uploadBytes.Length)") "ls shows $name with $($uploadBytes.Length) bytes" $ls

$cat = Remote "cat $name"
Check ($cat -match "line 0001 TamXOs storage test" -and $cat -match "line 0400 TamXOs storage test") "cat shows the first and the last line" $cat.Substring(0, [Math]::Min(300, $cat.Length))

if (Test-Path $download) { Remove-Item $download }
& scp @scpOptions "${target}:$name" $download 2>&1 | Out-Null
$downloadOk = ($LASTEXITCODE -eq 0) -and (Test-Path $download)
if ($downloadOk) {
    $downloadHash = (Get-FileHash -Algorithm SHA256 $download).Hash
    Check ($downloadHash -eq $uploadHash) "scp downloaded $name with the same content" "hash $downloadHash, expected $uploadHash"
} else {
    Check $false "scp downloaded $name" "scp exit code $LASTEXITCODE"
}

# The whole kernel tree goes up recursively and a nested file comes back identical.
$kernelDir = (Resolve-Path (Join-Path $PSScriptRoot "..\kernel")).Path
# Only the sources go up: a staged copy without kernel/keys and other generated files.
$stageRoot = Join-Path $tmp "tamxos-kernel-upload"
$stage = Join-Path $stageRoot "kernel"
if (Test-Path $stageRoot) { Remove-Item -Recurse -Force $stageRoot }
New-Item -ItemType Directory -Path $stage | Out-Null
Get-ChildItem $kernelDir -Recurse -File -Filter *.tmxl | ForEach-Object {
    $rel = $_.FullName.Substring($kernelDir.Length + 1)
    $dest = Join-Path $stage $rel
    New-Item -ItemType Directory -Force (Split-Path $dest) | Out-Null
    Copy-Item $_.FullName $dest
}
& scp @scpOptions -r $stage "${target}:" 2>&1 | Out-Null
Remove-Item -Recurse -Force $stageRoot
Check ($LASTEXITCODE -eq 0) "scp -r uploaded the kernel tree" "scp exit code $LASTEXITCODE"

$ls = Remote "ls"
Check ($ls -match "kernel/main\.tmxl" -and $ls -match "kernel/net/tcp\.tmxl") "ls shows kernel/main.tmxl and kernel/net/tcp.tmxl" $ls

$cat = Remote "cat kernel/main.tmxl"
Check ($cat -match "proc kmain") "cat kernel/main.tmxl shows proc kmain" $cat.Substring(0, [Math]::Min(300, $cat.Length))

$nestedDownload = Join-Path $tmp "tamxos-storage-main.tmxl"
if (Test-Path $nestedDownload) { Remove-Item $nestedDownload }
& scp @scpOptions "${target}:kernel/main.tmxl" $nestedDownload 2>&1 | Out-Null
if (($LASTEXITCODE -eq 0) -and (Test-Path $nestedDownload)) {
    $localHash = (Get-FileHash -Algorithm SHA256 (Join-Path $kernelDir "main.tmxl")).Hash
    $remoteHash = (Get-FileHash -Algorithm SHA256 $nestedDownload).Hash
    Check ($remoteHash -eq $localHash) "scp downloaded kernel/main.tmxl with the same content" "hash $remoteHash, expected $localHash"
} else {
    Check $false "scp downloaded kernel/main.tmxl" "scp exit code $LASTEXITCODE"
}
Remove-Item $nestedDownload -ErrorAction SilentlyContinue

function Remote-Logs {
    return ((& ssh $RemoteAlias "docker logs $Container 2>&1") -join "`n")
}

if (-not $SkipRestart) {
    $before = ((Remote-Logs) -split "`n" | Where-Object { $_ -match "booted" }).Count
    & ssh $RemoteAlias "docker restart $Container" 2>&1 | Out-Null
    $deadline = (Get-Date).AddSeconds(90)
    $booted = $false
    do {
        Start-Sleep -Seconds 3
        $after = ((Remote-Logs) -split "`n" | Where-Object { $_ -match "booted" }).Count
        if ($after -gt $before) { $booted = $true }
    } while (-not $booted -and (Get-Date) -lt $deadline)
    Check $booted "container restarted and booted again" ""
    $ls = Remote "ls"
    Check ($ls -match [regex]::Escape($name)) "$name survived the restart" $ls
}

$rm = Remote "rm $name"
$ls = Remote "ls"
Check (-not ($ls -match [regex]::Escape($name))) "rm removed $name" $ls

Remove-Item $upload -ErrorAction SilentlyContinue
Remove-Item $download -ErrorAction SilentlyContinue
if ($failures -eq 0) { Write-Output "OK: storage round trip works"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
