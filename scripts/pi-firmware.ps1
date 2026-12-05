# Fetches the Raspberry Pi's boot firmware at the pinned release into build\pi-firmware, checks each file's SHA-256 and keeps files that already match; tamxlc sdcard and pi-boot-test read it from there (M91a, ADR 0139).
param(
    [string]$Out = ""
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ($Out -eq "") { $Out = Join-Path $root "build\pi-firmware" }

# The release of github.com/raspberrypi/firmware and the files of its boot folder with their SHA-256.
$release = "1.20260915"
$files = [ordered]@{
    "start4.elf"               = "560ead37044d849325755d3684ac1f74654b3ce6450604a42df6dd832cda9ede"
    "fixup4.dat"               = "d181d5055daebac22513d6904fa9ce21d1e99b852cc391af095ade6f0b45c400"
    "bcm2711-rpi-400.dtb"      = "d750046f964db97ded3bffccafcc30f96336da7cf9f2e8b6575aef45c73ee3d2"
    "bcm2711-rpi-4-b.dtb"      = "75761b73c284e26623e4d1624bff13e67bce2ae620880efd81d6571a3739fcfb"
    "LICENCE.broadcom"         = "c7283ff51f863d93a275c66e3b4cb08021a5dd4d8c1e7acc47d872fbe52d3d6b"
    "overlays/disable-bt.dtbo" = "ea69d22dedc607fee75eec57d8a4cc0f0eab93cd75393e61a64c49fbac912d02"
}

$failed = 0
foreach ($name in $files.Keys) {
    $path = Join-Path $Out ($name -replace "/", "\")
    $want = $files[$name]
    if ((Test-Path $path) -and (Get-FileHash $path -Algorithm SHA256).Hash.ToLower() -eq $want) {
        Write-Output "OK: $name already at $release"
        continue
    }
    New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
    $url = "https://raw.githubusercontent.com/raspberrypi/firmware/$release/boot/$name"
    $tmp = "$path.part"
    Invoke-WebRequest -Uri $url -OutFile $tmp -UseBasicParsing
    $got = (Get-FileHash $tmp -Algorithm SHA256).Hash.ToLower()
    if ($got -ne $want) {
        Remove-Item $tmp -Force
        Write-Output "FAIL: $name from $url has SHA-256 $got, not $want"
        $failed++
        continue
    }
    Move-Item -Force $tmp $path
    Write-Output "OK: $name fetched at $release"
}
if ($failed -ne 0) { exit 1 }
Write-Output "OK: the firmware of $release is in $Out"
exit 0
