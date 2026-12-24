# Fetches the Raspberry Pi's boot firmware and the Bluetooth chips' patches at their pinned releases into build\pi-firmware, checks each file's SHA-256 and keeps files that already match; tamxlc sdcard and pi-boot-test read it from there (M91a, ADR 0139; M125, ADR 0160).
param(
    [string]$Out = ""
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ($Out -eq "") { $Out = Join-Path $root "build\pi-firmware" }

# The release of github.com/raspberrypi/firmware and the files of its boot folder, then the release of github.com/RPi-Distro/bluez-firmware and the patches of the Pi 4 Model B's and the Pi 400's chips with their licence, each with its SHA-256.
$release = "1.20260915"
$bluez = "pios/1.2-13+rpt3"
$boot = "https://raw.githubusercontent.com/raspberrypi/firmware/$release/boot"
$patches = "https://raw.githubusercontent.com/RPi-Distro/bluez-firmware/$([uri]::EscapeDataString($bluez))/debian/firmware/broadcom"
$files = [ordered]@{
    "start4.elf"          = @("$boot/start4.elf", "560ead37044d849325755d3684ac1f74654b3ce6450604a42df6dd832cda9ede")
    "fixup4.dat"          = @("$boot/fixup4.dat", "d181d5055daebac22513d6904fa9ce21d1e99b852cc391af095ade6f0b45c400")
    "bcm2711-rpi-400.dtb" = @("$boot/bcm2711-rpi-400.dtb", "d750046f964db97ded3bffccafcc30f96336da7cf9f2e8b6575aef45c73ee3d2")
    "bcm2711-rpi-4-b.dtb" = @("$boot/bcm2711-rpi-4-b.dtb", "75761b73c284e26623e4d1624bff13e67bce2ae620880efd81d6571a3739fcfb")
    "LICENCE.broadcom"    = @("$boot/LICENCE.broadcom", "c7283ff51f863d93a275c66e3b4cb08021a5dd4d8c1e7acc47d872fbe52d3d6b")
    "BCM4345C0.hcd"       = @("$patches/BCM4345C0.hcd", "51c45e77ddad91a19e96dc8fb75295b2087c279940df2634b23baf71b6dea42c")
    "BCM4345C5.hcd"       = @("$patches/BCM4345C5.hcd", "fb9f4ec2df5301bd35f416384e103c012c5983024c49aa72fbbaf90177512caa")
    "LICENSE.cypress"     = @("$patches/LICENSE.cypress", "a92f031f19089fa63bd24ac4c5298ca1356670321b39c67024a961ee3285fff7")
}

$failed = 0
foreach ($name in $files.Keys) {
    $path = Join-Path $Out ($name -replace "/", "\")
    $url = $files[$name][0]
    $want = $files[$name][1]
    if ((Test-Path $path) -and (Get-FileHash $path -Algorithm SHA256).Hash.ToLower() -eq $want) {
        Write-Output "OK: $name already pinned"
        continue
    }
    New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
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
    Write-Output "OK: $name fetched from $url"
}
if ($failed -ne 0) { exit 1 }
Write-Output "OK: the firmware of $release and the patches of bluez-firmware $bluez are in $Out"
exit 0
