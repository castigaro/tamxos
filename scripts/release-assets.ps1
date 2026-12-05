# Builds the assets of a release into build\release: the Pi's SD card and the PC's live stick without any keys, the viewer, tamfs and tamxlc for Windows and Linux, the VS Code extension as a .vsix, and SHA256SUMS; every name stays from release to release (M97, ADR 0147).
param(
    [string]$Tamxlc = ""
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ($Tamxlc -eq "") { $Tamxlc = Join-Path $root "seed\target\release\tamxlc.exe" }
$version = [regex]::Match((Get-Content -Raw (Join-Path $root "kernel\main.tmxl")), 'const VERSION: str = "([^"]+)"').Groups[1].Value
$bsdtar = Join-Path $env:SystemRoot "System32\tar.exe"
if (-not (Test-Path $bsdtar)) { throw "no tar.exe in System32; Windows 10 1803 and later bring it" }
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

$out = Join-Path $root "build\release"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory $out | Out-Null
$work = Join-Path ([IO.Path]::GetTempPath()) "tamxos-release-$PID"
New-Item -ItemType Directory -Force $work | Out-Null
$linux = "x86_64-unknown-linux-musl"

function Invoke-Cargo([string]$Dir, [string[]]$More) {
    Push-Location (Join-Path $root $Dir)
    try {
        & cargo build -q --release @More
        if ($LASTEXITCODE -ne 0) { throw "cargo build in $Dir failed" }
    } finally { Pop-Location }
}

# A ZIP from a list of entries (name in the ZIP, file on disk); Linux programs keep their execute bits.
function New-Zip([string]$Path, $Entries) {
    $zip = [IO.Compression.ZipFile]::Open($Path, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($e in $Entries) {
            $entry = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $e.File, $e.Name, [IO.Compression.CompressionLevel]::Optimal)
            if ($e.Exec) { $entry.ExternalAttributes = [int](0x81ED -shl 16) }
        }
    } finally { $zip.Dispose() }
}

# Every file under a folder as entries below prefix, without the ones skip names.
function Get-Entries([string]$Dir, [string]$Prefix, [string[]]$Skip = @()) {
    $base = (Resolve-Path $Dir).Path
    return @(Get-ChildItem -Recurse -File $base | Where-Object {
        $rel = $_.FullName.Substring($base.Length + 1)
        -not ($Skip | Where-Object { $rel -like $_ })
    } | ForEach-Object { @{ Name = ($Prefix + $_.FullName.Substring($base.Length + 1)) -replace '\\', '/'; File = $_.FullName } })
}

Push-Location $root
try {
    # The tools for Windows and, through the musl target and rust-lld, for Linux; std only, no crates.
    $musl = @("--target", $linux, "--config", "target.$linux.linker=`"rust-lld`"", "--config", "profile.release.strip=true")
    Invoke-Cargo "seed" @()
    Invoke-Cargo "seed" $musl
    Invoke-Cargo "tools\tamfs" @()
    Invoke-Cargo "tools\tamfs" $musl
    Invoke-Cargo "clients\native" @()

    & (Join-Path $PSScriptRoot "pi-firmware.ps1") | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "the Pi's firmware could not be fetched" }
    # No --keys: the card has no setup block, tam no password and every way in stays closed until someone opens one.
    $sd = & $Tamxlc sdcard tamxos-pi.toml --firmware (Join-Path $root "build\pi-firmware") --out $work 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0 -or $sd -match "setup block") { throw "tamxlc sdcard failed or wrote a setup block:`n$sd" }
    $stick = & $Tamxlc stick tamxos.toml --out $work 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0) { throw "tamxlc stick failed:`n$stick" }
} finally {
    Pop-Location
}

# The images, zipped by Windows' tar inside the work folder, since that tar takes a drive letter for a remote host.
$sums = @()
Push-Location $work
try {
    foreach ($i in @(@{ From = "tamxos-sd.img"; Name = "tamxos-$version-pi4-sd.img"; Zip = "tamxos-pi4-sd.zip" },
                     @{ From = "tamxos-stick.img"; Name = "tamxos-$version-pc-stick.img"; Zip = "tamxos-pc-stick.zip" })) {
        Move-Item $i.From $i.Name -Force
        & $bsdtar --options zip:compression=deflate -a -cf $i.Zip $i.Name
        if ($LASTEXITCODE -ne 0) { throw "tar could not zip $($i.Name)" }
        Move-Item $i.Zip (Join-Path $out $i.Zip) -Force
        $sums += "$((Get-FileHash $i.Name -Algorithm SHA256).Hash.ToLower())  $($i.Name)"
    }
} finally {
    Pop-Location
}

$gpl = @{ Name = "LICENSE"; File = (Join-Path $root "LICENSE") }
$mit = @{ Name = "LICENSE-MIT"; File = (Join-Path $root "LICENSE-MIT") }
$seedOut = Join-Path $root "seed\target"
$tamfsOut = Join-Path $root "tools\tamfs\target"
New-Zip (Join-Path $out "tamxos-view-windows.zip") @(@{ Name = "tamxos-view.exe"; File = (Join-Path $root "clients\native\target\release\tamxos-view.exe") }, $gpl)
New-Zip (Join-Path $out "tamfs-windows.zip") @(@{ Name = "tamfs.exe"; File = (Join-Path $tamfsOut "release\tamfs.exe") }, $gpl)
New-Zip (Join-Path $out "tamfs-linux.zip") @(@{ Name = "tamfs"; File = (Join-Path $tamfsOut "$linux\release\tamfs"); Exec = $true }, $gpl)

# tamxlc with the program library and the course's examples, both MIT, so `use "/lib/..."` finds the library beside it.
$readme = Join-Path $work "README.txt"
[IO.File]::WriteAllText($readme, "tamxlc $version, the compiler of TamXOs, for TamXL programs on a PC.`n`nRun it from this folder: a use path with a leading slash starts at the working directory, so `"/lib/...`" finds the library here.`n`n  tamxlc run examples/01-first-program.tmxl`n  tamxlc check examples/01-first-program.tmxl`n`ntamxlc is GPL-3.0-or-later (LICENSE); lib/ and examples/ are MIT (LICENSE-MIT).`n")
$extra = @(Get-Entries (Join-Path $root "lib") "lib/") + @(Get-Entries (Join-Path $root "docs\course\examples") "examples/") + @(@{ Name = "README.txt"; File = $readme }, $gpl, $mit)
New-Zip (Join-Path $out "tamxlc-windows.zip") (@(@{ Name = "tamxlc.exe"; File = (Join-Path $seedOut "release\tamxlc.exe") }) + $extra)
New-Zip (Join-Path $out "tamxlc-linux.zip") (@(@{ Name = "tamxlc"; File = (Join-Path $seedOut "$linux\release\tamxlc"); Exec = $true }) + $extra)

# The VS Code extension as a .vsix: the package below extension/, its manifest and the content types, as vsce would write them, without npm.
$ext = Join-Path $root "editors\vscode"
$pkg = Get-Content -Raw (Join-Path $ext "package.json") | ConvertFrom-Json
$files = Get-Entries $ext "extension/" @("test\*", "install.ps1")
$types = @($files | ForEach-Object { [IO.Path]::GetExtension($_.Name) } | Sort-Object -Unique | Where-Object { $_ -ne "" })
$mime = @{ ".json" = "application/json"; ".js" = "application/javascript"; ".md" = "text/markdown"; ".txt" = "text/plain"; ".png" = "image/png" }
$ct = Join-Path $work "[Content_Types].xml"
$lines = @('<?xml version="1.0" encoding="utf-8"?>', '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">', '<Default Extension=".vsixmanifest" ContentType="text/xml"/>')
foreach ($t in $types) { $m = if ($mime.ContainsKey($t)) { $mime[$t] } else { "application/octet-stream" }; $lines += "<Default Extension=`"$t`" ContentType=`"$m`"/>" }
$lines += '</Types>'
[IO.File]::WriteAllText($ct, ($lines -join "`n") + "`n")
$manifest = Join-Path $work "extension.vsixmanifest"
$desc = [Security.SecurityElement]::Escape($pkg.description)
[IO.File]::WriteAllText($manifest, @"
<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011" xmlns:d="http://schemas.microsoft.com/developer/vsx-schema-design/2011">
  <Metadata>
    <Identity Language="en-US" Id="$($pkg.name)" Version="$($pkg.version)" Publisher="$($pkg.publisher)" />
    <DisplayName>$($pkg.displayName)</DisplayName>
    <Description xml:space="preserve">$desc</Description>
    <Tags>$($pkg.keywords -join ',')</Tags>
    <Categories>$($pkg.categories -join ',')</Categories>
    <GalleryFlags>Public</GalleryFlags>
    <Properties>
      <Property Id="Microsoft.VisualStudio.Code.Engine" Value="$($pkg.engines.vscode)" />
    </Properties>
  </Metadata>
  <Installation>
    <InstallationTarget Id="Microsoft.VisualStudio.Code" />
  </Installation>
  <Dependencies />
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true" />
  </Assets>
</PackageManifest>
"@)
New-Zip (Join-Path $out "tamxl-vscode.vsix") (@(@{ Name = "extension.vsixmanifest"; File = $manifest }, @{ Name = "[Content_Types].xml"; File = $ct }, @{ Name = "extension/LICENSE"; File = (Join-Path $root "LICENSE") }) + $files)

Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
foreach ($f in (Get-ChildItem $out -File | Sort-Object Name)) { $sums += "$((Get-FileHash $f.FullName -Algorithm SHA256).Hash.ToLower())  $($f.Name)" }
[IO.File]::WriteAllText((Join-Path $out "SHA256SUMS"), (($sums -join "`n") + "`n"))
Get-ChildItem $out -File | Sort-Object Name | ForEach-Object { Write-Output ("{0}  {1:N0} KiB" -f $_.Name, ($_.Length / 1KB)) }
Write-Output "OK: the assets of TamXOs $version lie in build\release"
