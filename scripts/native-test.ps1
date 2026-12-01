# Builds the native viewer, creates a temporary user over SSH, logs in on the raw remote desktop port to probe it and save a snapshot, checks that a wrong password is refused, then removes the user.
param(
    [string]$ServerHost = "",
    [int]$Port = 5900,
    [int]$SshPort = 2222,
    [int]$TimeoutSeconds = 20,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 5901 }
    if (-not $PSBoundParameters.ContainsKey("SshPort")) { $SshPort = 2223 }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next or leave it out"
}
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost }

$root = Split-Path -Parent $PSScriptRoot
$clientDir = Join-Path $root "clients\native"
$exe = Join-Path $clientDir "target\release\tamxos-view.exe"
$buildDir = Join-Path $root "build"
$png = Join-Path $buildDir "desktop.png"
$target = "${ServerHost}:$Port"
$identity = Get-SiteKey
$sshOptions = @("-p", "$SshPort", "-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$iterations = 40000
$failures = 0

function Pass([string]$text) { Write-Output "OK: $text" }
function Fail([string]$text) { Write-Output "FAIL: $text"; $script:failures++ }

# Runs a native program in a directory with stderr folded into the text, so that its progress output never stops the script.
function Invoke-Native([string]$file, [string[]]$arguments, [string]$directory) {
    $ErrorActionPreference = "Continue"
    Push-Location $directory
    try {
        $lines = & $file @arguments 2>&1 | ForEach-Object { "$_" }
        $code = $LASTEXITCODE
    } finally {
        Pop-Location
    }
    [pscustomobject]@{ Code = $code; Text = ($lines -join "`n") }
}

function Invoke-Tam([string]$command) {
    $ErrorActionPreference = "Continue"
    return (& ssh @sshOptions "tam@$ServerHost" $command 2>&1 | Out-String)
}

function New-Secret([string]$alphabet, [int]$length) {
    $bytes = [System.Security.Cryptography.RandomNumberGenerator]::GetBytes($length)
    return -join ($bytes | ForEach-Object { $alphabet[$_ % $alphabet.Length] })
}

function Test-UserListed([string]$name) {
    $listing = Invoke-Tam "users"
    return $listing -match ("(^|[^a-z0-9_-])" + [regex]::Escape($name) + "([^a-z0-9_-]|$)")
}

$build = Invoke-Native "cargo" @("build", "--release") $clientDir
if ($build.Code -ne 0 -or -not (Test-Path $exe)) {
    Write-Output "FAIL: cargo build --release failed:"
    Write-Output $build.Text
    exit 1
}
Pass "cargo build --release produced tamxos-view.exe"

# The hash string is computed here from a random password, so the password never crosses the network.
$user = "nv" + (New-Secret "abcdefghijklmnopqrstuvwxyz0123456789" 6)
$password = New-Secret "abcdefghijkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789" 20
$salt = [System.Security.Cryptography.RandomNumberGenerator]::GetBytes(16)
$hash = [System.Security.Cryptography.Rfc2898DeriveBytes]::Pbkdf2([System.Text.Encoding]::UTF8.GetBytes($password), $salt, $iterations, [System.Security.Cryptography.HashAlgorithmName]::SHA256, 32)
$hashText = 'pbkdf2-sha256$' + $iterations + '$' + [Convert]::ToHexString($salt).ToLower() + '$' + [Convert]::ToHexString($hash).ToLower()
$created = $false
$savedPassword = $env:TAMXOS_VIEW_PASSWORD# Since M40 the instance listens on SSH alone; the ways this test needs are opened here and closed again at its end.
$accessScript = Join-Path $PSScriptRoot "access.ps1"
$viewerWas = & $accessScript -Way viewer -State on -Instance $Instance -ServerHost $ServerHost

try {
    $output = Invoke-Tam "useradd $user $hashText"
    $created = Test-UserListed $user
    if (-not $created) {
        Write-Output "FAIL: useradd $user failed. Output:"
        Write-Output $output
        $failures++
        throw "the temporary user could not be created"
    }
    Pass "useradd created $user"

    $env:TAMXOS_VIEW_PASSWORD = $password
    $probe = Invoke-Native $exe @("--user", $user, "--probe", $target) $root
    $info = [regex]::Match($probe.Text, 'info (\d+)x(\d+)')
    $tiles = [regex]::Match($probe.Text, 'tiles (\d+)')
    if ($probe.Code -eq 0 -and $info.Success -and $tiles.Success) {
        Pass "probe of $target logged in as $user and saw a $($info.Groups[1].Value)x$($info.Groups[2].Value) screen and $($tiles.Groups[1].Value) tiles in 3 s"
    } else {
        Fail "probe of $target exited $($probe.Code). Output:"
        Write-Output $probe.Text
    }

    if (-not (Test-Path $buildDir)) { New-Item -ItemType Directory -Path $buildDir | Out-Null }
    if (Test-Path $png) { Remove-Item -LiteralPath $png }
    Start-Sleep -Seconds 1
    $snapshot = Invoke-Native $exe @("--user", $user, "--snapshot", $png, $target) $root
    $coverage = [regex]::Match($snapshot.Text, 'coverage (\d+)/(\d+)')
    if ($snapshot.Code -eq 0 -and (Test-Path $png) -and (Get-Item $png).Length -gt 1024) {
        $detail = if ($coverage.Success) { ", coverage $($coverage.Groups[1].Value)/$($coverage.Groups[2].Value) tiles" } else { "" }
        Pass "snapshot wrote $png ($((Get-Item $png).Length) bytes$detail)"
    } else {
        Fail "snapshot of $target exited $($snapshot.Code). Output:"
        Write-Output $snapshot.Text
    }

    Start-Sleep -Seconds 1
    $env:TAMXOS_VIEW_PASSWORD = "x" + $password
    $wrong = Invoke-Native $exe @("--user", $user, "--probe", $target) $root
    if ($wrong.Code -ne 0 -and $wrong.Text -match "login failed: wrong user or password" -and $wrong.Text -notmatch "tiles [1-9]") {
        Pass "a wrong password was refused"
    } else {
        Fail "a wrong password was not refused (exit $($wrong.Code)). Output:"
        Write-Output $wrong.Text
    }
} catch {
    if ($_.Exception.Message -ne "the temporary user could not be created") { Fail "$($_.Exception.Message)" }
} finally {
    $env:TAMXOS_VIEW_PASSWORD = $savedPassword
    if ($created) {
        Start-Sleep -Seconds 1
        $output = Invoke-Tam "userdel $user"
        # userdel keeps the home, so the throwaway user's goes with it.
        Invoke-Tam "rm -r /home/$user" | Out-Null
        if (-not (Test-UserListed $user)) { Pass "userdel removed $user" }
        else { Fail "userdel $user left the user in place. Output:"; Write-Output $output }
    }
}

if ($viewerWas -eq "off") { & $accessScript -Way viewer -State off -Instance $Instance -ServerHost $ServerHost | Out-Null }
if ($failures -eq 0) { Write-Output "OK: native viewer logged in, probed the desktop and saved a snapshot"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
