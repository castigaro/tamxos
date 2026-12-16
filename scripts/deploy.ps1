# Copies the tree and a bootstrap image to the home server, starts the container and lets TamXOs build and install the kernel it runs; -Instance arm starts tamxos-arm with the seed's ARM kernel for tests, and -Down stops it again.
param(
    [string]$RemoteAlias = "",
    [string]$RemoteDir = "",
    [string]$Bootstrap = "",
    [string]$ServerHost = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 120,
    [switch]$Head,
    [switch]$NoStart,
    [switch]$NoSelfBuild,
    [switch]$Reinstall,
    [switch]$Down,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
. (Join-Path $PSScriptRoot "sendtree.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The second instance tamxos-next has its own tree, compose project, volume, container and ports.
$composeArgs = "-f docker/compose.yml"
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Container")) { $Container = "tamxos-next" }
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
    $composeArgs = "-p tamxos-next --env-file docker/instance-next.env -f docker/compose.yml"
} elseif ($Instance -eq "arm") {
    # The third instance tamxos-arm runs the ARM kernel under emulation only while tests run (M96c).
    if (-not $PSBoundParameters.ContainsKey("Container")) { $Container = "tamxos-arm" }
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2224 }
    if (-not $PSBoundParameters.ContainsKey("BootSeconds")) { $BootSeconds = 300 }
    $composeArgs = "-p tamxos-arm --env-file docker/instance-arm.env -f docker/compose.yml"
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next, arm or leave it out"
}
if ($RemoteDir -eq "") { $RemoteDir = Get-SiteTree $Instance }
if ($Down) {
    if ($Instance -ne "arm") { throw "-Down stops only the instance arm" }
    ssh $RemoteAlias "cd '$RemoteDir' && docker compose $composeArgs down"
    if ($LASTEXITCODE -ne 0) { throw "docker compose down failed" }
    Write-Output "Stopped $Container; its disk stays in the volume"
    return
}
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
# A folder of this process, so that two deploys to different hosts can run side by side (scripts/suite.ps1).
$tmpDir = Join-Path ([System.IO.Path]::GetTempPath()) "tamxos-deploy-$PID"
New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null
$archive = Join-Path $tmpDir "tamxos-deploy.tar.gz"

# The bootstrap image comes from -Bootstrap or from the newest GitHub release whose tag starts with bootstrap-.
function Get-Bootstrap {
    if ($Bootstrap -ne "") {
        if (-not (Test-Path $Bootstrap)) { throw "bootstrap image $Bootstrap not found" }
        Write-Host "Bootstrap: $Bootstrap"
        return (Resolve-Path $Bootstrap).Path
    }
    $tags = @(& gh release list --limit 100 --json tagName --jq '.[] | select(.tagName | startswith("bootstrap-")) | .tagName' 2>$null)
    if ($LASTEXITCODE -ne 0 -or $tags.Count -eq 0 -or $tags[0] -eq "") {
        throw "no bootstrap image: pass -Bootstrap <file> or publish one with scripts/bootstrap.ps1 -Publish"
    }
    $tag = $tags[0]
    $dir = Join-Path $tmpDir "tamxos-bootstrap"
    if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
    New-Item -ItemType Directory -Path $dir | Out-Null
    & gh release download $tag --pattern tamxos.img --dir $dir
    if ($LASTEXITCODE -ne 0) { throw "gh release download $tag failed" }
    # Releases before M19 carry no UEFI loader; such an instance can only boot through the BIOS.
    & gh release download $tag --pattern tamxos.efi --dir $dir 2>$null
    Write-Host "Bootstrap: release $tag"
    return (Join-Path $dir "tamxos.img")
}

# The ARM instance boots the seed's image of tamxos-arm.toml, built here.
function Get-ArmImage {
    $seed = Join-Path $root "seed\target\release\tamxlc.exe"
    if (-not (Test-Path $seed)) { throw "no seed at $seed; run cargo build --release in seed" }
    $out = Join-Path $tmpDir "tamxos-arm-deploy"
    if (Test-Path $out) { Remove-Item -Recurse -Force $out }
    New-Item -ItemType Directory -Path $out | Out-Null
    Push-Location $root
    $build = & $seed build tamxos-arm.toml --out $out 2>&1 | Out-String
    Pop-Location
    $image = Join-Path $out "tamxos-arm.img"
    if (-not (Test-Path $image)) { throw "the seed did not build tamxos-arm.img: $build" }
    Write-Host "ARM kernel: the seed's tamxos-arm.img"
    return $image
}

$bootstrapImage = if ($Instance -eq "arm") { Get-ArmImage } else { Get-Bootstrap }

Push-Location $root
try {
    if ($Head) {
        git archive --format=tar.gz -o $archive HEAD
        if ($LASTEXITCODE -ne 0) { throw "git archive failed" }
    } else {
        $list = Join-Path $tmpDir "tamxos-deploy-files.txt"
        git ls-files --cached --others --exclude-standard | Set-Content -Path $list -Encoding utf8
        tar -czf $archive -T $list
        if ($LASTEXITCODE -ne 0) { throw "tar failed" }
    }

    ssh $RemoteAlias "mkdir -p '$RemoteDir/bootstrap'"
    if ($LASTEXITCODE -ne 0) { throw "ssh mkdir failed" }
    scp $archive "${RemoteAlias}:/tmp/tamxos-deploy.tar.gz"
    if ($LASTEXITCODE -ne 0) { throw "scp failed" }
    ssh $RemoteAlias "tar -xzf /tmp/tamxos-deploy.tar.gz -C '$RemoteDir' && rm -f /tmp/tamxos-deploy.tar.gz"
    if ($LASTEXITCODE -ne 0) { throw "remote extract failed" }
    if ($Instance -eq "arm") {
        scp $bootstrapImage "${RemoteAlias}:$RemoteDir/bootstrap/tamxos-arm.img"
        if ($LASTEXITCODE -ne 0) { throw "scp of the ARM kernel failed" }
    } else {
        scp $bootstrapImage "${RemoteAlias}:$RemoteDir/bootstrap/tamxos.img"
        if ($LASTEXITCODE -ne 0) { throw "scp of the bootstrap image failed" }
    }
    # The UEFI loader lies next to the image; an empty file stands in when there is none, and run-qemu.sh then cannot boot through UEFI.
    $bootstrapEfi = [System.IO.Path]::ChangeExtension($bootstrapImage, ".efi")
    if ($Instance -eq "arm") {
        Write-Host "Bootstrap loader: none on aarch64"
    } elseif (Test-Path $bootstrapEfi) {
        Write-Host "Bootstrap loader: $bootstrapEfi"
        scp $bootstrapEfi "${RemoteAlias}:$RemoteDir/bootstrap/tamxos.efi"
        if ($LASTEXITCODE -ne 0) { throw "scp of the bootstrap loader failed" }
    } else {
        Write-Host "Bootstrap loader: none, BIOS only"
        ssh $RemoteAlias ": > '$RemoteDir/bootstrap/tamxos.efi'"
        if ($LASTEXITCODE -ne 0) { throw "ssh failed" }
    }

    $envFile = Join-Path $root ".env"
    if (-not (Test-Path $envFile)) { throw "no .env with the keys; run scripts/init-env.ps1 first" }
    scp $envFile "${RemoteAlias}:$RemoteDir/.env"
    if ($LASTEXITCODE -ne 0) { throw "scp of .env failed" }

    if ($NoStart) {
        Write-Output "Copied to ${RemoteAlias}:${RemoteDir}"
        return
    }
    $prefix = ""
    if ($Reinstall) { $prefix = "TAMXOS_REINSTALL=1 " }
    ssh $RemoteAlias "cd '$RemoteDir' && ${prefix}docker compose $composeArgs up -d --build"
    if ($LASTEXITCODE -ne 0) { throw "docker compose up failed" }
    if ($NoSelfBuild) {
        Write-Output "Deployed to ${RemoteAlias}:${RemoteDir}; the boot area holds what run-qemu chose"
        return
    }
} finally {
    Pop-Location
}

# TamXOs builds its own kernel from the uploaded sources, installs it and boots it.
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }
$identity = Get-SiteKey
$common = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $common
$scpOptions = @("-O", "-P", "$Port") + $common
$target = "$User@$ServerHost"

function Remote([string]$command) {
    $out = ""
    for ($try = 1; $try -le 3; $try++) {
        $out = (& ssh @sshOptions $target $command 2>&1 | Out-String)
        if ($out.Trim() -ne "") { return $out }
        Start-Sleep -Seconds 3
    }
    return $out
}

function Log-Since([string]$since) {
    return ((& ssh $RemoteAlias "docker logs --since $since $Container 2>&1") -join "`n")
}

function Wait-Shell {
    $deadline = (Get-Date).AddSeconds($BootSeconds)
    do {
        $v = Remote "version"
        if ($v -match "TamXOs") { return }
        Start-Sleep -Seconds 3
    } while ((Get-Date) -lt $deadline)
    throw "TamXOs did not answer on SSH within $BootSeconds s"
}

Wait-Shell
if ($Instance -eq "arm") {
    Write-Output "Deployed to ${RemoteAlias}:${RemoteDir}; tamxos-arm runs the seed's ARM kernel until deploy.ps1 -Instance arm -Down"
    return
}
$stageRoot = Join-Path $tmpDir "tamxos-deploy-upload"
if (Test-Path $stageRoot) { Remove-Item -Recurse -Force $stageRoot }
New-Item -ItemType Directory -Path (Join-Path $stageRoot "boot") -Force | Out-Null
Copy-Item (Join-Path $root "tamxos.toml") (Join-Path $stageRoot "tamxos.toml")
Copy-Item (Join-Path $root "boot\stage1.asm") (Join-Path $stageRoot "boot\stage1.asm")
Copy-Item (Join-Path $root "boot\stage2.asm") (Join-Path $stageRoot "boot\stage2.asm")
Copy-Item (Join-Path $root "boot\uefi.asm") (Join-Path $stageRoot "boot\uefi.asm")
New-Item -ItemType Directory -Path (Join-Path $stageRoot "clients\web") -Force | Out-Null
Copy-Item (Join-Path $root "clients\web\index.html") (Join-Path $stageRoot "clients\web\index.html")
New-Item -ItemType Directory -Path (Join-Path $stageRoot "docs\guide") -Force | Out-Null
Copy-Item (Join-Path $root "docs\guide\shell.md") (Join-Path $stageRoot "docs\guide\shell.md")
# The kernel embeds lib\sys.tmxl, so a build needs it like the page and the guide.
Copy-Item -Recurse (Join-Path $root "lib") (Join-Path $stageRoot "lib")
# The kernel embeds the programs of the desktop, one directory each under programs\; a program's pictures for shortcuts go with it.
Get-ChildItem (Join-Path $root "programs") -Directory | ForEach-Object {
    New-Item -ItemType Directory -Path (Join-Path $stageRoot "programs\$($_.Name)") -Force | Out-Null
    Copy-Item (Join-Path $_.FullName "*.tmxl") (Join-Path $stageRoot "programs\$($_.Name)")
    Copy-Item (Join-Path $_.FullName "*.ppm") (Join-Path $stageRoot "programs\$($_.Name)")
}
$kernelDir = (Resolve-Path (Join-Path $root "kernel")).Path
Get-ChildItem $kernelDir -Recurse -File -Filter *.tmxl | ForEach-Object {
    $dest = Join-Path (Join-Path $stageRoot "kernel") $_.FullName.Substring($kernelDir.Length + 1)
    New-Item -ItemType Directory -Force (Split-Path $dest) | Out-Null
    Copy-Item $_.FullName $dest
}
$sent = Send-Tree $stageRoot $scpOptions $sshOptions $target
if ($sent -lt 0) { throw "upload of the sources failed" }
Write-Host "Sources: $sent file(s) sent"
Remove-Item -Recurse -Force $stageRoot

$build = Remote "build tamxos.toml"
if ($build -notmatch "wrote tamxos\.img") {
    Write-Output $build
    throw "TamXOs could not build these sources; when they use a language feature its compiler lacks, deploy a newer bootstrap"
}
$install = Remote "install tamxos.img"
if ($install -notmatch "installed tamxos\.img: \d+ sectors") {
    Write-Output $install
    throw "install tamxos.img failed"
}
$since = (& ssh $RemoteAlias "date +%Y-%m-%dT%H:%M:%S" | Out-String).Trim()
if ($Reinstall) {
    # The container was created with TAMXOS_REINSTALL=1; recreating it without the switch keeps the installed kernel.
    & ssh $RemoteAlias "cd '$RemoteDir' && docker compose $composeArgs up -d --force-recreate" 2>&1 | Out-Null
} else {
    & ssh $RemoteAlias "docker restart $Container" 2>&1 | Out-Null
}
$deadline = (Get-Date).AddSeconds($BootSeconds)
while ((Log-Since $since) -notmatch "booted") {
    if ((Get-Date) -gt $deadline) { throw "the self-built kernel did not boot within $BootSeconds s" }
    Start-Sleep -Seconds 3
}
if ((Log-Since $since) -notmatch "boot area installed by TamXOs") { throw "the boot area does not hold the kernel TamXOs built" }
Wait-Shell
Remove-Item -Recurse -Force $tmpDir -ErrorAction SilentlyContinue
Write-Output "Deployed to ${RemoteAlias}:${RemoteDir}; TamXOs runs the kernel it built"
