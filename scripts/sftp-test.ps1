# Exercises the SFTP server with the stock OpenSSH clients: scp up and down without -O, scp -r of a small tree both ways, and an sftp batch.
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
} elseif ($Instance -eq "arm") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2224 }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next, arm or leave it out"
}
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$identity = Get-SiteKey
$common = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $common
# Without -O the stock scp speaks SFTP.
$scpOptions = @("-P", "$Port") + $common
$sftpOptions = @("-P", "$Port") + $common
$target = "$User@$ServerHost"
$failures = 0
$name = "sftp-test.bin"
$size = 204800
$work = Join-Path ([System.IO.Path]::GetTempPath()) "tamxos-sftp-test"
$upload = Join-Path $work "up.bin"
$download = Join-Path $work "down.bin"
$back = Join-Path $work "back.bin"
$tree = Join-Path $work "sftptree"
$downRoot = Join-Path $work "tree-down"
$batch = Join-Path $work "batch.txt"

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

# Leftovers of an earlier run would change the answers of mkdir and ls.
Remote "rm $name" | Out-Null
Remote "rm -r sftptree" | Out-Null
Remote "rm -r sftpdir" | Out-Null

if (Test-Path $work) { Remove-Item -Recurse -Force $work }
New-Item -ItemType Directory -Path $work | Out-Null
# 200 KiB of fixed pseudo-random bytes, so the transfers take several 32 KiB requests.
$bytes = New-Object byte[] $size
(New-Object System.Random 12).NextBytes($bytes)
[System.IO.File]::WriteAllBytes($upload, $bytes)
$uploadHash = Hash $upload

& scp @scpOptions $upload "${target}:$name" 2>&1 | Out-Null
Check ($LASTEXITCODE -eq 0) "scp uploaded $name over SFTP" "scp exit code $LASTEXITCODE"

$ls = Remote "ls $name"
Check ($ls -match "$([regex]::Escape($name))  $size") "ls shows $name with $size bytes" $ls

& scp @scpOptions "${target}:$name" $download 2>&1 | Out-Null
Check (($LASTEXITCODE -eq 0) -and ((Hash $download) -eq $uploadHash)) "scp downloaded $name over SFTP with the same content" "scp exit code $LASTEXITCODE, hash $(Hash $download), expected $uploadHash"

# A small tree with two directory levels goes up and comes back with scp -r.
$files = @("a.txt", "sub\b.txt", "sub\deeper\c.txt")
foreach ($rel in $files) {
    $path = Join-Path $tree $rel
    New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
    [System.IO.File]::WriteAllText($path, "TamXOs SFTP tree test: $rel`n")
}
& scp @scpOptions -r $tree "${target}:" 2>&1 | Out-Null
Check ($LASTEXITCODE -eq 0) "scp -r uploaded sftptree over SFTP" "scp exit code $LASTEXITCODE"

$ls = Remote "ls sftptree/"
Check ($ls -match "sftptree/a\.txt" -and $ls -match "sftptree/sub/b\.txt" -and $ls -match "sftptree/sub/deeper/c\.txt") "ls shows the three files of sftptree" $ls

New-Item -ItemType Directory -Path $downRoot | Out-Null
& scp @scpOptions -r "${target}:sftptree" $downRoot 2>&1 | Out-Null
$treeOk = ($LASTEXITCODE -eq 0)
$detail = "scp exit code $LASTEXITCODE"
foreach ($rel in $files) {
    $local = Hash (Join-Path $tree $rel)
    $remote = Hash (Join-Path (Join-Path $downRoot "sftptree") $rel)
    if ($local -ne $remote) { $treeOk = $false; $detail += "; $rel hash $remote, expected $local" }
}
Check $treeOk "scp -r downloaded sftptree over SFTP with the same content" $detail

# The sftp batch runs in the work directory, so local names stay relative.
$commands = @(
    "mkdir sftpdir",
    "put up.bin sftpdir/one.bin",
    "ls sftpdir",
    "rename sftpdir/one.bin sftpdir/two.bin",
    "ls -l sftpdir",
    "get sftpdir/two.bin back.bin",
    "rm sftpdir/two.bin",
    "rmdir sftpdir"
)
[System.IO.File]::WriteAllText($batch, ($commands -join "`n") + "`n")
Push-Location $work
try {
    $out = (& sftp @sftpOptions -b $batch $target 2>&1 | Out-String)
    $code = $LASTEXITCODE
} finally {
    Pop-Location
}
Check ($code -eq 0) "sftp ran the batch (mkdir, put, ls, rename, ls -l, get, rm, rmdir)" "sftp exit code $code`n$out"
# sftp echoes every batch command with an "sftp> " prefix and reports transfers in sentences; a listing line holds the name alone.
$answers = @($out -split "`r?`n" | Where-Object { $_ -notmatch '^sftp>' })
Check (@($answers | Where-Object { $_ -match '^\s*\S*one\.bin\s*$' }).Count -gt 0) "sftp ls listed sftpdir/one.bin" $out
Check (@($answers | Where-Object { $_ -match '^-rw-r--r--' -and $_ -match "\s$size\s" -and $_ -match 'two\.bin' }).Count -gt 0) "sftp ls -l showed the long name of two.bin with $size bytes" $out
Check ((Hash $back) -eq $uploadHash) "sftp get returned the renamed file with the same content" "hash $(Hash $back), expected $uploadHash"

$ls = Remote "ls sftpdir/"
# The shell echoes the command, so the summary line tells whether files remain.
Check ($ls -match '(^|\s)0 files, ') "sftp rm and rmdir left nothing under sftpdir" $ls

Remote "rm $name" | Out-Null
$rm = Remote "rm -r sftptree"
Check ($rm -match "removed 3 files") "rm -r removed sftptree" $rm

Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
if ($failures -eq 0) { Write-Output "OK: SFTP works with the stock scp and sftp"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
