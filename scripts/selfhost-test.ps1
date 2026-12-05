# Builds the image and the UEFI loader on TamXOs from the sources on its disk, the aarch64 image of tamxos-arm.toml and that of the Raspberry Pi of tamxos-pi.toml, and compares each byte for byte with the seed's build of the same tree.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [switch]$SkipUpload,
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

$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$identity = Get-SiteKey
$common = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $common
$scpOptions = @("-O", "-P", "$Port") + $common
$target = "$User@$ServerHost"
$tmp = [System.IO.Path]::GetTempPath()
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

# The server takes one SSH session at a time, so a connection right after another may be dropped: retry on an empty answer.
function Remote([string]$command) {
    $out = ""
    for ($try = 1; $try -le 3; $try++) {
        $out = (& ssh @sshOptions $target $command 2>&1 | Out-String)
        if ($out.Trim() -ne "") { return $out }
        Start-Sleep -Seconds 3
    }
    return $out
}

# The seed builds the same tree locally; neither image carries keys.
Push-Location (Join-Path $root "seed")
try {
    & cargo run -q --release -- build ../tamxos.toml --out ../build 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "seed built build/tamxos.img and build/tamxos.efi" "cargo exit code $LASTEXITCODE"
    & cargo run -q --release -- build ../tamxos-arm.toml --out ../build 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "seed built build/tamxos-arm.img" "cargo exit code $LASTEXITCODE"
    & cargo run -q --release -- build ../tamxos-pi.toml --out ../build 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "seed built build/tamxos-pi.img" "cargo exit code $LASTEXITCODE"
} finally {
    Pop-Location
}
$localImage = Join-Path $root "build\tamxos.img"
$localEfi = Join-Path $root "build\tamxos.efi"
$localArm = Join-Path $root "build\tamxos-arm.img"
$localPi = Join-Path $root "build\tamxos-pi.img"

if (-not $SkipUpload) {
    # Only sources go up: the manifest, the boot files, the .tmxl tree and the embedded web page, staged without generated files.
    $stageRoot = Join-Path $tmp "tamxos-selfhost-upload"
    if (Test-Path $stageRoot) { Remove-Item -Recurse -Force $stageRoot }
    New-Item -ItemType Directory -Path (Join-Path $stageRoot "boot") -Force | Out-Null
    Copy-Item (Join-Path $root "tamxos.toml") (Join-Path $stageRoot "tamxos.toml")
    Copy-Item (Join-Path $root "tamxos-arm.toml") (Join-Path $stageRoot "tamxos-arm.toml")
    Copy-Item (Join-Path $root "tamxos-pi.toml") (Join-Path $stageRoot "tamxos-pi.toml")
    Get-ChildItem (Join-Path $root "boot") -File -Filter *.asm | ForEach-Object { Copy-Item $_.FullName (Join-Path $stageRoot "boot\$($_.Name)") }
    New-Item -ItemType Directory -Path (Join-Path $stageRoot "clients\web") -Force | Out-Null
    Copy-Item (Join-Path $root "clients\web\index.html") (Join-Path $stageRoot "clients\web\index.html")
    New-Item -ItemType Directory -Path (Join-Path $stageRoot "docs\guide") -Force | Out-Null
    Copy-Item (Join-Path $root "docs\guide\shell.md") (Join-Path $stageRoot "docs\guide\shell.md")
    # The kernel embeds lib\sys.tmxl, so a build needs it like the page and the guide.
    Copy-Item -Recurse (Join-Path $root "lib") (Join-Path $stageRoot "lib")
    # The kernel embeds the programs of the desktop, one directory each under programs\.
    Get-ChildItem (Join-Path $root "programs") -Directory | ForEach-Object {
        New-Item -ItemType Directory -Path (Join-Path $stageRoot "programs\$($_.Name)") -Force | Out-Null
        Copy-Item (Join-Path $_.FullName "*.tmxl") (Join-Path $stageRoot "programs\$($_.Name)")
    }
    $kernelDir = (Resolve-Path (Join-Path $root "kernel")).Path
    Get-ChildItem $kernelDir -Recurse -File -Filter *.tmxl | ForEach-Object {
        $rel = $_.FullName.Substring($kernelDir.Length + 1)
        $dest = Join-Path (Join-Path $stageRoot "kernel") $rel
        New-Item -ItemType Directory -Force (Split-Path $dest) | Out-Null
        Copy-Item $_.FullName $dest
    }
    foreach ($m in @("tamxos.toml", "tamxos-arm.toml", "tamxos-pi.toml")) {
        & scp @scpOptions (Join-Path $stageRoot $m) "${target}:$m" 2>&1 | Out-Null
        Check ($LASTEXITCODE -eq 0) "uploaded $m" "scp exit code $LASTEXITCODE"
    }
    # scp runs in the staging folder with relative names, so no client sends a Windows path as a name.
    Push-Location $stageRoot
    & scp @scpOptions -r "boot" "kernel" "clients" "docs" "lib" "programs" "${target}:" 2>&1 | Out-Null
    Pop-Location
    Check ($LASTEXITCODE -eq 0) "uploaded boot/ and kernel/" "scp exit code $LASTEXITCODE"
    Remove-Item -Recurse -Force $stageRoot
}

$started = Get-Date
$build = Remote "build tamxos.toml"
$seconds = [Math]::Round(((Get-Date) - $started).TotalSeconds, 1)
Check ($build -match "wrote tamxos\.img") "build tamxos.toml on TamXOs wrote the image in $seconds s" $build
Write-Output ($build -split "`n" | Where-Object { $_ -match "^kernel:|^checker:|^wrote" })

# Downloads one output of the build on TamXOs and compares it byte for byte with the seed's file.
function Compare-Output([string]$name, [string]$local, [string]$what) {
    $download = Join-Path $tmp "tamxos-selfhost-$name"
    if (Test-Path $download) { Remove-Item $download }
    & scp @scpOptions "${target}:$name" $download 2>&1 | Out-Null
    Check (($LASTEXITCODE -eq 0) -and (Test-Path $download)) "downloaded $name" "scp exit code $LASTEXITCODE"
    if ((Test-Path $download) -and (Test-Path $local)) {
        $a = [System.IO.File]::ReadAllBytes($local)
        $b = [System.IO.File]::ReadAllBytes($download)
        $same = $a.Length -eq $b.Length
        $first = -1
        $n = [Math]::Min($a.Length, $b.Length)
        for ($i = 0; $i -lt $n; $i++) {
            if ($a[$i] -ne $b[$i]) { $first = $i; $same = $false; break }
        }
        $detail = "seed $($a.Length) bytes, TamXOs $($b.Length) bytes"
        if ($first -ge 0) { $detail += ", first difference at offset $first (0x{0:X})" -f $first }
        Check $same "the $what built on TamXOs matches the seed's byte for byte ($($a.Length) bytes)" $detail
    } elseif (-not (Test-Path $local)) {
        Check $false "the seed wrote $local" ""
    }
    Remove-Item $download -ErrorAction SilentlyContinue
}

Compare-Output "tamxos.img" $localImage "image"
Compare-Output "tamxos.efi" $localEfi "UEFI loader"

$started = Get-Date
$arm = Remote "build tamxos-arm.toml"
$seconds = [Math]::Round(((Get-Date) - $started).TotalSeconds, 1)
Check ($arm -match "wrote tamxos-arm\.img \(\d+ bytes: loader \d+ bytes, kernel \d+ bytes\)") "build tamxos-arm.toml on TamXOs wrote the aarch64 image in $seconds s" $arm
Write-Output ($arm -split "`n" | Where-Object { $_ -match "^kernel:|^wrote" })
Compare-Output "tamxos-arm.img" $localArm "aarch64 image"

$started = Get-Date
$pi = Remote "build tamxos-pi.toml"
$seconds = [Math]::Round(((Get-Date) - $started).TotalSeconds, 1)
Check ($pi -match "wrote tamxos-pi\.img \(\d+ bytes: loader \d+ bytes, kernel \d+ bytes\)") "build tamxos-pi.toml on TamXOs wrote the Pi's image in $seconds s" $pi
Compare-Output "tamxos-pi.img" $localPi "image of the Raspberry Pi"

if ($failures -eq 0) { Write-Output "OK: TamXOs builds itself"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
