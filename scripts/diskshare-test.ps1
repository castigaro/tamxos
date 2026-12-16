# Checks M56c on tamxos-next: a throwaway user fills the disk with copies of one upload and then over scp until it is refused with the admins' share still free, more is refused to the user, tam still writes into the share, and everything goes again at the end.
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

$adminIdentity = Get-SiteKey
$common = @("-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "LogLevel=ERROR", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes")
$admin = "$User@$ServerHost"
$name = "ds" + [guid]::NewGuid().ToString("N").Substring(0, 6)
$userHome = "/home/$name"
$target = "$name@$ServerHost"
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("tamxos-diskshare-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $work | Out-Null
$tempKey = Join-Path $work "id_ed25519_diskshare"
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

function Admin([string]$command) {
    return (& ssh -p $Port -i $adminIdentity @common $admin $command 2>&1 | Out-String)
}

function As-User([string]$command) {
    return (& ssh -p $Port -i $tempKey @common $target $command 2>&1 | Out-String)
}

# Copies a local file up with a key; returns scp's exit code.
function Upload([string]$key, [string]$file, [string]$to) {
    & scp -O -P $Port -i $key @common $file $to 2>&1 | Out-Null
    return $LASTEXITCODE
}

# The free, total and kept blocks from df.
function Df-Now([string]$text) {
    $d = @{ Free = -1; Total = -1; Kept = -1; Text = $text }
    if ($text -match "(\d+) of (\d+) blocks free, \d+ used, (\d+) kept for admins") {
        $d.Free = [long]$Matches[1]
        $d.Total = [long]$Matches[2]
        $d.Kept = [long]$Matches[3]
    }
    return $d
}

# A local file of so many blocks of 4 KiB.
function New-Blocks([string]$path, [long]$blocks) {
    $f = [System.IO.File]::Create($path)
    try { $f.SetLength($blocks * 4096) } finally { $f.Close() }
}

try {
    & ssh-keygen -q -t ed25519 -N "" -C "tamxos-diskshare-test" -f $tempKey | Out-Null
    Check ($LASTEXITCODE -eq 0) "generated a temporary Ed25519 key" ""
    $added = Admin "useradd $name"
    Check ($added -match "added user $name") "tam added $name" $added
    $code = Upload $adminIdentity "$tempKey.pub" "${admin}:$userHome/.ssh/authorized_keys"
    Check ($code -eq 0) "tam uploaded the key of $name" "scp exit code $code"

    $before = Df-Now (Admin "df")
    $share = [Math]::Min([long][Math]::Floor($before.Total / 20), 262144)
    Check ($before.Kept -eq $share -and $before.Free -gt $share + 256) "df keeps $($before.Kept) of $($before.Total) blocks for admins, $($before.Free) free" $before.Text

    # The user fills all but a few megabytes with copies of one upload, since cp inside TamXOs is far faster than an upload; cp reads its input, so each copy has a session of its own.
    $seed = Join-Path $work "seed.bin"
    New-Blocks $seed 1024
    $code = Upload $tempKey $seed "${target}:seed.bin"
    Check ($code -eq 0) "$name uploaded 4 MiB" "scp exit code $code"
    $copies = [Math]::Max(0, [long][Math]::Floor(($before.Free - $share - 768) / 1028) - 1)
    for ($i = 1; $i -le $copies; $i++) { As-User "cp seed.bin c$i.bin" | Out-Null }
    $mid = Df-Now (As-User "df")
    Check ($mid.Free -gt $share + 256) "$name filled the disk with $copies copies to $($mid.Free) blocks free" $mid.Text

    # More than the user may take: everything free above the share and a megabyte beyond it.
    $big = Join-Path $work "fill.bin"
    New-Blocks $big ($mid.Free - $share + 256)
    $code = Upload $tempKey $big "${target}:fill.bin"
    $full = Df-Now (As-User "df")
    Check ($code -ne 0) "the upload of $name beyond the free blocks is refused" "scp exit code $code"
    Check ($full.Free -ge $share -and $full.Free -le $share + 64) "the disk is full for $name with $($full.Free) blocks free, the share of $share kept" $full.Text

    $small = Join-Path $work "more.bin"
    New-Blocks $small 16
    $code = Upload $tempKey $small "${target}:more.bin"
    Check ($code -ne 0) "a further upload of 64 KiB is refused to $name" "scp exit code $code"

    $code = Upload $adminIdentity $small "${admin}:/diskshare.bin"
    $after = Df-Now (Admin "df")
    Check ($code -eq 0 -and $after.Free -le $full.Free - 16) "tam still writes 64 KiB into the share, $($after.Free) blocks free" "scp exit code $code`n$($after.Text)"
} finally {
    try {
        Admin "rm /diskshare.bin" | Out-Null
        Admin "rm -r $userHome" | Out-Null
        Admin "userdel $name" | Out-Null
    } catch { }
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

$end = Df-Now (Admin "df")
Check ($end.Free -ge $before.Free - 8) "the blocks are back after the clean-up: $($end.Free) free, $($before.Free) before" $end.Text
$users = Admin "users"
Check ($users -notmatch "(?m)^$name\s") "$name is gone" $users

if ($failures -eq 0) {
    Write-Output "OK: diskshare test passed"
    exit 0
}
Write-Output "FAIL: $failures check(s) failed"
exit 1
