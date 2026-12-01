# Adds a login key through .ssh/authorized_keys with scp, logs in with it, checks that the file counts only while tam or an admin owns it, removes it and checks that the key is refused again.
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
$common = @("-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$target = "$User@$ServerHost"
$remoteFile = ".ssh/authorized_keys"
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("tamxos-auth-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $work | Out-Null
$tempKey = Join-Path $work "id_ed25519_auth_test"
$owner = "akeys" + (Get-Random -Minimum 1000 -Maximum 9999)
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
    return (& ssh -p $Port -i $adminIdentity @common $target $command 2>&1 | Out-String)
}

# Runs a command with the temporary key only; returns the exit code and the output.
function Temp-Login([string]$command) {
    $output = & ssh -p $Port -i $tempKey @common $target $command 2>&1 | Out-String
    return [pscustomobject]@{ Code = $LASTEXITCODE; Output = $output }
}

try {
    & ssh-keygen -q -t ed25519 -N "" -C "tamxos-auth-test" -f $tempKey | Out-Null
    Check ($LASTEXITCODE -eq 0 -and (Test-Path "$tempKey.pub")) "generated a temporary Ed25519 key" ""

    $present = Admin "ls"
    if ($present -match [regex]::Escape($remoteFile)) {
        Write-Output "FAIL: $remoteFile exists on the disk already; the test would overwrite it, remove it first"
        exit 1
    }

    $before = Temp-Login "echo auth works"
    Check ($before.Code -ne 0 -and $before.Output -notmatch "auth works") "the temporary key is refused before its public key is uploaded" $before.Output

    & scp -O -P $Port -i $adminIdentity @common "$tempKey.pub" "${target}:$remoteFile" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "scp uploaded the public key to $remoteFile" "scp exit code $LASTEXITCODE"

    $during = Temp-Login "echo auth works"
    Check ($during.Code -eq 0 -and $during.Output -match "auth works") "the temporary key logs in after the upload" $during.Output

    # A file that a user without admin rights owns grants nothing, even in tam's home.
    $added = Admin "useradd $owner"
    Check ($added -match "added user $owner") "tam added the user $owner" $added
    $chown = Admin "chown $owner $remoteFile"
    Check ($chown -match "owner $owner") "$remoteFile now belongs to $owner" $chown
    $foreign = Temp-Login "echo auth works"
    Check ($foreign.Code -ne 0 -and $foreign.Output -notmatch "auth works") "the temporary key is refused while $owner owns the file" $foreign.Output
    $back = Admin "chown tam $remoteFile"
    $again = Temp-Login "echo auth works"
    Check ($back -match "owner tam" -and $again.Code -eq 0 -and $again.Output -match "auth works") "the temporary key logs in again once tam owns the file" "$back`n$($again.Output)"

    $admin = Admin "echo admin works"
    Check ($admin -match "admin works") "the key from the .env still logs in" $admin

    Admin "rm $remoteFile" | Out-Null
    $gone = Admin "ls"
    Check ($gone -notmatch [regex]::Escape($remoteFile)) "$remoteFile is removed" $gone

    $after = Temp-Login "echo auth works"
    Check ($after.Code -ne 0 -and $after.Output -notmatch "auth works") "the temporary key is refused again after the removal" $after.Output
} finally {
    try { Admin "rm $remoteFile" | Out-Null } catch { }
    try { Admin "rmdir /home/$owner" | Out-Null; Admin "userdel $owner" | Out-Null } catch { }
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

if ($failures -eq 0) { Write-Output "OK: login keys from .ssh/authorized_keys work"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
