# Builds a kernel with a marked version on TamXOs, installs it into the boot area, restarts the container and checks that it boots; then restores the original.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [switch]$NoRestore,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The version the kernel reports, read from its source.
$kernelVersion = ([regex]::Match((Get-Content -Raw (Join-Path $PSScriptRoot "..\kernel\main.tmxl")), 'const VERSION: str = "([^"]+)"')).Groups[1].Value
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
    if (-not $PSBoundParameters.ContainsKey("Container")) { $Container = "tamxos-next" }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next or leave it out"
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

function Remote-Logs {
    return ((& ssh $RemoteAlias "docker logs $Container 2>&1") -join "`n")
}

# Stages the manifest, the boot files and the .tmxl tree, optionally with the version suffix, and uploads them.
function Upload-Sources([string]$suffix) {
    $stageRoot = Join-Path $tmp "tamxos-install-upload"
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
        if ($suffix -ne "" -and ($rel -eq "main.tmxl" -or $rel -eq "shell.tmxl")) {
            $text = [System.IO.File]::ReadAllText($_.FullName)
            $text = $text.Replace('const VERSION: str = "' + $kernelVersion + '"', ('const VERSION: str = "' + $kernelVersion + $suffix + '"'))
            $text = $text.Replace('const SHELL_VERSION: str = "TamXOs ' + $kernelVersion + '"', ('const SHELL_VERSION: str = "TamXOs ' + $kernelVersion + $suffix + '"'))
            [System.IO.File]::WriteAllText($dest, $text)
        } else {
            Copy-Item $_.FullName $dest
        }
    }
    & scp @scpOptions (Join-Path $stageRoot "tamxos.toml") "${target}:tamxos.toml" 2>&1 | Out-Null
    $ok = ($LASTEXITCODE -eq 0)
    # scp runs in the staging folder with relative names, so no client sends a Windows path as a name.
    Push-Location $stageRoot
    & scp @scpOptions -r "boot" "kernel" "clients" "docs" "lib" "programs" "${target}:" 2>&1 | Out-Null
    Pop-Location
    $ok = $ok -and ($LASTEXITCODE -eq 0)
    Remove-Item -Recurse -Force $stageRoot
    return $ok
}

# Builds, installs and restarts; waits for the banner with the given version.
function Build-Install-Restart([string]$version) {
    $build = Remote "build tamxos.toml"
    Check ($build -match "wrote tamxos\.img") "build tamxos.toml wrote the image" $build
    $install = Remote "install tamxos.img"
    Check ($install -match "installed tamxos\.img: \d+ sectors") "install tamxos.img wrote the boot area" $install
    $before = ((Remote-Logs) -split "`n" | Where-Object { $_ -match "booted" }).Count
    & ssh $RemoteAlias "docker restart $Container" 2>&1 | Out-Null
    $deadline = (Get-Date).AddSeconds(120)
    $booted = $false
    $log = ""
    do {
        Start-Sleep -Seconds 3
        $log = Remote-Logs
        $after = ($log -split "`n" | Where-Object { $_ -match "booted" }).Count
        if ($after -gt $before) { $booted = $true }
    } while (-not $booted -and (Get-Date) -lt $deadline)
    # The tail starts at the start script's first line of the last boot, however long the boot log grows.
    $lines = $log -split "`n"
    $start = 0
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match "^run-qemu: (bootstrap image installed|boot area kept)") { $start = $i }
    }
    $tail = ($lines[$start..($lines.Count - 1)]) -join "`n"
    Check $booted "container restarted and booted again" $tail
    Check ($tail -match "boot area kept, installed by TamXOs") "run-qemu kept the boot area installed by TamXOs" $tail
    Check ($tail -match "boot area installed by TamXOs") "the kernel saw its own marker" $tail
    Check ($tail -match ("TamXOs " + [regex]::Escape($version) + " booted")) "the banner shows TamXOs $version" $tail
    Start-Sleep -Seconds 2
    $v = Remote "version"
    Check ($v -match ("TamXOs " + [regex]::Escape($version))) "the shell reports TamXOs $version" $v
}

Check (Upload-Sources "-self") "uploaded the sources with the version suffix -self" ""
Build-Install-Restart ($kernelVersion + "-self")

if (-not $NoRestore) {
    Check (Upload-Sources "") "uploaded the original sources" ""
    Build-Install-Restart $kernelVersion
}

if ($failures -eq 0) { Write-Output "OK: TamXOs boots its own build"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
