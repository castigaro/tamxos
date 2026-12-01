# Creates a throwaway user as tam with a locally computed PBKDF2 hash and a temporary key, checks its rights and its password login, then removes it again.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [string]$Instance = "next",
    [switch]$NoPasswordCheck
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
if ($PSVersionTable.PSVersion.Major -lt 7) { throw "PowerShell 7 is needed for Rfc2898DeriveBytes.Pbkdf2; run the script with pwsh" }
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

# Must equal USERS_ITERATIONS in kernel/users.tmxl.
$iterations = 40000
$adminIdentity = Get-SiteKey
$common = @("-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "LogLevel=ERROR")
$keyOnly = @("-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes")
$admin = "$User@$ServerHost"
$name = "utest" + (Get-Random -Minimum 1000 -Maximum 9999)
$userHome = "/home/$name"
$target = "$name@$ServerHost"
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("tamxos-users-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $work | Out-Null
$tempKey = Join-Path $work "id_ed25519_users_test"
$password = "pw-" + [guid]::NewGuid().ToString("N").Substring(0, 12)
$newPassword = "np-" + [guid]::NewGuid().ToString("N").Substring(0, 12)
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

function ConvertTo-Hex([byte[]]$bytes) {
    return ($bytes | ForEach-Object { $_.ToString("x2") }) -join ""
}

# The hash string TamXOs stores, computed here with a fresh salt.
function Get-PasswordHash([string]$text) {
    $salt = New-Object byte[] 16
    [System.Security.Cryptography.RandomNumberGenerator]::Fill($salt)
    $hash = [System.Security.Cryptography.Rfc2898DeriveBytes]::Pbkdf2([System.Text.Encoding]::UTF8.GetBytes($text), $salt, $iterations, [System.Security.Cryptography.HashAlgorithmName]::SHA256, 32)
    return "pbkdf2-sha256`$$iterations`$$(ConvertTo-Hex $salt)`$$(ConvertTo-Hex $hash)"
}

function Admin([string]$command) {
    return (& ssh -p $Port -i $adminIdentity @common @keyOnly $admin $command 2>&1 | Out-String)
}

# Runs a command as the test user with the temporary key, or with the key as another login name; returns the exit code and the output.
function As-User([string]$command, [string]$login = $target) {
    $output = & ssh -p $Port -i $tempKey @common @keyOnly $login $command 2>&1 | Out-String
    return [pscustomobject]@{ Code = $LASTEXITCODE; Output = $output }
}

# Logs in with a password only, handed to ssh through SSH_ASKPASS; returns the exit code and the output.
function With-Password([string]$login, [string]$secret, [string]$command) {
    $askpass = Join-Path $work "askpass.cmd"
    Set-Content -Path $askpass -Value "@echo $secret" -Encoding ascii
    $saved = @{ ASKPASS = $env:SSH_ASKPASS; REQUIRE = $env:SSH_ASKPASS_REQUIRE; DISPLAY = $env:DISPLAY }
    $env:SSH_ASKPASS = $askpass
    $env:SSH_ASKPASS_REQUIRE = "force"
    if (-not $env:DISPLAY) { $env:DISPLAY = "localhost:0" }
    try {
        $output = & ssh -p $Port @common "-o" "PreferredAuthentications=password" "-o" "PubkeyAuthentication=no" "-o" "NumberOfPasswordPrompts=1" $login $command 2>&1 | Out-String
        return [pscustomobject]@{ Code = $LASTEXITCODE; Output = $output }
    } finally {
        $env:SSH_ASKPASS = $saved.ASKPASS
        $env:SSH_ASKPASS_REQUIRE = $saved.REQUIRE
        $env:DISPLAY = $saved.DISPLAY
        Remove-Item $askpass -ErrorAction SilentlyContinue
    }
}

try {
    & ssh-keygen -q -t ed25519 -N "" -C "tamxos-users-test" -f $tempKey | Out-Null
    Check ($LASTEXITCODE -eq 0 -and (Test-Path "$tempKey.pub")) "generated a temporary Ed25519 key" ""

    $users = Admin "users"
    Check ($users -match "(?m)^tam\s+1\s+admin\s+/") "users lists tam as admin with the home /" $users

    $added = Admin "useradd $name $(Get-PasswordHash $password)"
    Check ($added -match "added user $name \(uid \d+, home $([regex]::Escape($userHome))\)" -and $added -notmatch "useradd: ") "tam added $name with a locally computed hash" $added

    $before = As-User "whoami"
    Check ($before.Code -ne 0 -and $before.Output -match "Permission denied") "the temporary key is refused before its authorized_keys exists" $before.Output

    & scp -O -P $Port -i $adminIdentity @common @keyOnly "$tempKey.pub" "${admin}:$userHome/.ssh/authorized_keys" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "tam uploaded $userHome/.ssh/authorized_keys" "scp exit code $LASTEXITCODE"

    $who = As-User "whoami"
    Check ($who.Code -eq 0 -and $who.Output -match "(?m)^$name\r?$") "whoami as $name answers $name" $who.Output
    $pwdOut = As-User "pwd"
    Check ($pwdOut.Output -match "(?m)^$([regex]::Escape($userHome))\r?$") "pwd as $name answers $userHome" $pwdOut.Output

    $write = As-User "write note.txt hello from $name"
    Check ($write.Output -match "wrote \d+ bytes to note\.txt") "$name wrote a file in the home" $write.Output
    $cat = As-User "cat note.txt"
    Check ($cat.Output -match "hello from $name") "$name reads the file back" $cat.Output

    $secret = As-User "cat /etc/users"
    Check ($secret.Output -match "cat: /etc/users: permission denied" -and $secret.Output -notmatch "pbkdf2-sha256") "/etc/users is denied to $name" $secret.Output
    $outside = As-User "write /$name-outside.txt x"
    Check ($outside.Output -match "write: /$name-outside\.txt: permission denied") "writing outside the home is denied to $name" $outside.Output
    $adminOnly = As-User "useradd intruder"
    Check ($adminOnly.Output -match "useradd: permission denied") "useradd is denied to $name" $adminOnly.Output

    $long = As-User "ls -l"
    Check ($long.Output -match "(?m)^-rw-r-- $name\s+\d+ note\.txt") "ls -l shows note.txt with bits and owner $name" $long.Output

    # An unknown name and a wrong key for a known name fail with the same answer, so names cannot be probed.
    $unknown = As-User "whoami" "nosuchuser9@$ServerHost"
    $wrongKey = & ssh -p $Port -i $tempKey @common @keyOnly $admin "whoami" 2>&1 | Out-String
    $deniedLine = "Permission denied \(publickey,password\)"
    Check ($unknown.Code -ne 0 -and $unknown.Output -match $deniedLine -and $wrongKey -match $deniedLine) "an unknown user and a wrong key are refused alike" "$($unknown.Output)`n$wrongKey"

    if (-not $NoPasswordCheck) {
        $pwOk = With-Password $target $password "whoami"
        Check ($pwOk.Code -eq 0 -and $pwOk.Output -match "(?m)^$name\r?$") "$name logs in with the password (run with -NoPasswordCheck if this ssh cannot use SSH_ASKPASS)" $pwOk.Output
        $pwBad = With-Password $target ($password + "x") "whoami"
        Check ($pwBad.Code -ne 0 -and $pwBad.Output -notmatch "(?m)^$name\r?$") "a wrong password is refused" $pwBad.Output
    }

    # passwd reads the new password twice without echo; the exec request ends after it.
    $passwdOut = ("$newPassword`n$newPassword`n" | & ssh -p $Port -i $adminIdentity @common @keyOnly $admin "passwd $name" 2>&1) | Out-String
    Check ($passwdOut -match "password changed for $name" -and $passwdOut -notmatch [regex]::Escape($newPassword)) "tam set a new password for $name without echo" $passwdOut
    if (-not $NoPasswordCheck) {
        $pwNew = With-Password $target $newPassword "whoami"
        Check ($pwNew.Code -eq 0 -and $pwNew.Output -match "(?m)^$name\r?$") "$name logs in with the new password" $pwNew.Output
        $pwOld = With-Password $target $password "whoami"
        Check ($pwOld.Code -ne 0) "the old password is refused" $pwOld.Output
    }

    Admin "rm $userHome/note.txt" | Out-Null
    Admin "rm $userHome/.ssh/authorized_keys" | Out-Null
    Admin "rmdir $userHome/.ssh" | Out-Null
    $rmdir = Admin "rmdir $userHome"
    Check ($rmdir -match "removed directory $([regex]::Escape($userHome))") "tam removed $userHome" $rmdir
    $del = Admin "userdel $name"
    Check ($del -match "removed user $name") "tam removed $name" $del
    $gone = Admin "users"
    Check ($gone -notmatch "(?m)^$name\s") "users no longer lists $name" $gone
    $after = As-User "whoami"
    Check ($after.Code -ne 0 -and $after.Output -notmatch "(?m)^$name\r?$") "the temporary key is refused after userdel" $after.Output
} finally {
    try {
        Admin "rm $userHome/note.txt" | Out-Null
        Admin "rm $userHome/.ssh/authorized_keys" | Out-Null
        Admin "rmdir $userHome/.ssh" | Out-Null
        Admin "rmdir $userHome" | Out-Null
        Admin "userdel $name" | Out-Null
    } catch { }
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

if ($failures -eq 0) { Write-Output "OK: users, their rights and their logins work"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
