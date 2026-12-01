# Creates or completes the untracked .env: a fresh host-key seed, the authorized Ed25519 public key, the PBKDF2 hash string of tam's password and, on request, the disk passphrase.
param(
    [switch]$Force,
    [string]$PublicKey = "",
    [string]$Password = "",
    [switch]$KeyOnly,
    [string]$DiskPassphrase = ""
)

. (Join-Path $PSScriptRoot "site.ps1")

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$envPath = Join-Path $root ".env"
# Must equal USERS_ITERATIONS in kernel/users.tmxl, the count TamXOs uses for new hashes.
$iterations = 40000

if ($Password -ne "" -and $KeyOnly) { throw "-Password and -KeyOnly exclude each other" }
if ($PSVersionTable.PSVersion.Major -lt 7) { throw "PowerShell 7 is needed for Rfc2898DeriveBytes.Pbkdf2; run the script with pwsh" }
# The kernel and the boot prompt take 8 to 128 printable ASCII characters.
if ($DiskPassphrase -ne "" -and ($DiskPassphrase.Length -lt 8 -or $DiskPassphrase.Length -gt 128 -or $DiskPassphrase -notmatch '^[\x20-\x7E]+$')) {
    throw "-DiskPassphrase needs 8 to 128 printable ASCII characters"
}

function ConvertTo-Hex([byte[]]$bytes) {
    return ($bytes | ForEach-Object { $_.ToString("x2") }) -join ""
}

function New-SeedHex {
    $bytes = New-Object byte[] 32
    [System.Security.Cryptography.RandomNumberGenerator]::Fill($bytes)
    return ConvertTo-Hex $bytes
}

# The hash string pbkdf2-sha256$<iterations>$<salt>$<hash> of the UTF-8 bytes of the text with a fresh 16-byte salt, as kernel/users.tmxl checks it.
function Get-PasswordHash([string]$text) {
    $salt = New-Object byte[] 16
    [System.Security.Cryptography.RandomNumberGenerator]::Fill($salt)
    $hash = [System.Security.Cryptography.Rfc2898DeriveBytes]::Pbkdf2([System.Text.Encoding]::UTF8.GetBytes($text), $salt, $iterations, [System.Security.Cryptography.HashAlgorithmName]::SHA256, 32)
    return "pbkdf2-sha256`$$iterations`$$(ConvertTo-Hex $salt)`$$(ConvertTo-Hex $hash)"
}

# Extracts the 32 raw key bytes from an OpenSSH "ssh-ed25519 <base64> comment" line.
function Get-AuthorizedKeyHex([string]$path) {
    if ($path -eq "") {
        $full = "$(Get-SiteKey).pub"
        if (Test-Path $full) { $path = $full }
    }
    if ($path -eq "" -or -not (Test-Path $path)) { return "" }
    $fields = (Get-Content $path -First 1).Trim() -split "\s+"
    if ($fields.Length -lt 2 -or $fields[0] -ne "ssh-ed25519") { return "" }
    $blob = [Convert]::FromBase64String($fields[1])
    $typeLen = ($blob[0] -shl 24) -bor ($blob[1] -shl 16) -bor ($blob[2] -shl 8) -bor $blob[3]
    $keyLenOffset = 4 + $typeLen
    $keyLen = ($blob[$keyLenOffset] -shl 24) -bor ($blob[$keyLenOffset + 1] -shl 16) -bor ($blob[$keyLenOffset + 2] -shl 8) -bor $blob[$keyLenOffset + 3]
    if ($keyLen -ne 32) { return "" }
    $key = $blob[($keyLenOffset + 4)..($keyLenOffset + 35)]
    return ($key | ForEach-Object { ([int]$_).ToString("x2") }) -join ""
}

$lines = @()
$existing = (Test-Path $envPath) -and -not $Force
if ($existing) {
    $lines = @(Get-Content $envPath)
} else {
    $lines = @("# Never commit this file. 32-byte seed of the SSH host key as hex.", "TAMXOS_HOST_SEED=$(New-SeedHex)")
    Write-Output "new host-key seed"
}

# An existing key line (possibly several keys) stays unless a public key file is named explicitly.
$hasKey = @($lines | Where-Object { $_ -match '^TAMXOS_AUTHORIZED_KEY=\S' }).Count -gt 0
if ($existing -and $hasKey -and $PublicKey -eq "") {
    Write-Output "authorized key kept"
} else {
    $keyHex = Get-AuthorizedKeyHex $PublicKey
    if ($keyHex -eq "") {
        $keyHex = "0" * 64
        Write-Output "no Ed25519 public key found; public-key login stays disabled (all-zero key)"
    } else {
        Write-Output "authorized key taken from the public key file"
    }
    $lines = @($lines | Where-Object { $_ -notmatch '^TAMXOS_AUTHORIZED_KEY=' })
    $lines += "# Raw 32 bytes of the Ed25519 public key allowed to log in as tam, as hex; several keys may follow, separated by spaces."
    $lines += "TAMXOS_AUTHORIZED_KEY=$keyHex"
}

# The SHA-256 of the earlier rounds is unsalted and cannot become a PBKDF2 hash without the password itself.
$hadOld = @($lines | Where-Object { $_ -match '^TAMXOS_PASSWORD_SHA256=' }).Count -gt 0
$lines = @($lines | Where-Object { $_ -notmatch '^TAMXOS_PASSWORD_SHA256=' -and $_ -notmatch '^# SHA-256 of the login password' })
if ($hadOld) { Write-Output "removed the old TAMXOS_PASSWORD_SHA256 line" }

# The hash string is added when missing and replaced only by -Password or -KeyOnly.
$hasHash = @($lines | Where-Object { $_ -match '^TAMXOS_PASSWORD=\S' }).Count -gt 0
if ($Password -ne "" -or $KeyOnly -or -not $hasHash) {
    if ($KeyOnly) {
        $hashText = "*"
        Write-Output "password login of tam disabled (*)"
    } elseif ($Password -ne "") {
        $hashText = Get-PasswordHash $Password
        Write-Output "password hash set from -Password (PBKDF2-HMAC-SHA256, $iterations iterations)"
    } else {
        $hashText = "*"
        if ($hadOld) {
            Write-Output "the old SHA-256 cannot be converted; tam has no password until you run scripts/init-env.ps1 -Password <text>"
        } else {
            Write-Output "no password given; tam has no password until you run scripts/init-env.ps1 -Password <text>"
        }
    }
    $lines = @($lines | Where-Object { $_ -notmatch '^TAMXOS_PASSWORD=' -and $_ -notmatch '^# PBKDF2 hash string of the password of tam' })
    $lines += "# PBKDF2 hash string of the password of tam (* = no password); it seeds /etc/users when TamXOs creates that file."
    $lines += "TAMXOS_PASSWORD=$hashText"
} else {
    Write-Output "password hash kept"
}

# The disk passphrase is optional and never generated; quotes keep outer spaces and quotes, which the kernel strips once.
if ($DiskPassphrase -ne "") {
    $passText = $DiskPassphrase
    if ($passText -ne $passText.Trim() -or ($passText.Length -ge 2 -and ($passText[0] -eq '"' -or $passText[0] -eq "'") -and $passText[-1] -eq $passText[0])) {
        $passText = '"' + $passText + '"'
    }
    $lines = @($lines | Where-Object { $_ -notmatch '^\s*TAMXOS_DISK_PASSPHRASE\s*=' -and $_ -notmatch '^# Passphrase of the encrypted disk' })
    $lines += "# Passphrase of the encrypted disk (8 to 128 printable ASCII characters); it unlocks the disk at boot and encrypts a blank one."
    $lines += "TAMXOS_DISK_PASSPHRASE=$passText"
    Write-Output "disk passphrase set from -DiskPassphrase"
} elseif (@($lines | Where-Object { $_ -match '^\s*TAMXOS_DISK_PASSPHRASE\s*=\s*\S' }).Count -gt 0) {
    Write-Output "disk passphrase kept"
} else {
    Write-Output "no disk passphrase; a blank disk stays plain unless scripts/init-env.ps1 -DiskPassphrase <text> sets one"
}
$text = ($lines -join "`n") + "`n"
[System.IO.File]::WriteAllText($envPath, $text, (New-Object System.Text.UTF8Encoding $false))
Write-Output "wrote $envPath"
