# Writes the files that switch a Raspberry Pi 4 or 400 to starting over the network (M91b, ADR 0141): the bootloader image of the pinned release with bootconf.txt replaced, its signature file and recovery.bin, into build\pi-eeprom; copied onto the card's boot partition, the Pi's bootloader flashes the image at the next start. The configuration tries the SD card first, then the network with the development PC as the TFTP server (ADR 0150), and logs the bootloader's steps on the serial port.
param(
    [string]$TftpIp = "",
    [string]$Out = ""
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ($Out -eq "") { $Out = Join-Path $root "build\pi-eeprom" }

# The bootloader of github.com/raspberrypi/rpi-eeprom at a pinned commit, with the SHA-256 of each file.
$commit = "439fc2e934737cb6b718b837ec0870ac85bf7409"
$files = [ordered]@{
    "pieeprom-2026-11-17.bin" = "6b579ecce533f07526561d88da4838f77ac6e13afca3f9e75443d66403893af5"
    "recovery.bin"            = "2cfcd92fed26548248acb60647571ca309981a02d571534afac4192679da30c2"
}
$src = Join-Path $root "build\pi-eeprom-src"
New-Item -ItemType Directory -Force $src, $Out | Out-Null
foreach ($name in $files.Keys) {
    $path = Join-Path $src $name
    if (-not ((Test-Path $path) -and (Get-FileHash $path -Algorithm SHA256).Hash.ToLower() -eq $files[$name])) {
        Invoke-WebRequest -Uri "https://raw.githubusercontent.com/raspberrypi/rpi-eeprom/$commit/firmware-2711/latest/$name" -OutFile "$path.part" -UseBasicParsing
        if ((Get-FileHash "$path.part" -Algorithm SHA256).Hash.ToLower() -ne $files[$name]) { Remove-Item "$path.part"; throw "$name does not have its SHA-256" }
        Move-Item -Force "$path.part" $path
    }
}

# The PC's address on the network the Pi shares: the IPv4 address of the interface with a default gateway.
if ($TftpIp -eq "") {
    $cfg = Get-NetIPConfiguration | Where-Object { $_.IPv4DefaultGateway -and $_.NetAdapter.Status -eq "Up" } | Select-Object -First 1
    if (-not $cfg) { throw "no network interface with a gateway; give -TftpIp" }
    $TftpIp = @($cfg.IPv4Address)[0].IPAddress
}
if ($TftpIp -notmatch '^\d{1,3}(\.\d{1,3}){3}$') { throw "-TftpIp $TftpIp is no IPv4 address" }

# The image's sections, as rpi-eeprom-config reads them: a big-endian magic and length, the next section on an 8-byte boundary; a modifiable file has a 12-byte name and 4 more bytes before its content.
# Hex literals with the top bit set read as negative Int32 in PowerShell, so the words are parsed from text; their names differ from $magic, since PowerShell ignores the case of names.
$KIND_MASK = [Convert]::ToUInt32("fffff00f", 16); $KIND_SECTION = [Convert]::ToUInt32("55aaf00f", 16); $KIND_FILE = [Convert]::ToUInt32("55aaf11f", 16); $KIND_PAD = [Convert]::ToUInt32("55aafeef", 16)
$ERASE = 4096
function Get-BE([byte[]]$b, [int]$at) { return [uint32](([uint32]$b[$at] -shl 24) -bor ([uint32]$b[$at + 1] -shl 16) -bor ([uint32]$b[$at + 2] -shl 8) -bor [uint32]$b[$at + 3]) }
function Set-BE([byte[]]$b, [int]$at, [uint32]$v) { $b[$at] = [byte]($v -shr 24); $b[$at + 1] = [byte](($v -shr 16) -band 0xFF); $b[$at + 2] = [byte](($v -shr 8) -band 0xFF); $b[$at + 3] = [byte]($v -band 0xFF) }
function Get-Sections([byte[]]$b) {
    $list = @()
    $off = 0
    while ($off -lt $b.Length) {
        $magic = Get-BE $b $off
        $len = Get-BE $b ($off + 4)
        if ($magic -eq 0 -or $magic -eq [uint32]::MaxValue) { break }
        if (($magic -band $KIND_MASK) -ne $KIND_SECTION) { throw "the image is corrupt at offset $off" }
        $name = ""
        if ($magic -eq $KIND_FILE) { $name = ([Text.Encoding]::ASCII.GetString($b, $off + 8, 12)).Replace([string][char]0, "") }
        $list += [pscustomobject]@{ Offset = $off; Length = [int]$len; Magic = $magic; Name = $name }
        $off = ($off + 8 + [int]$len + 7) -band -8
    }
    return $list
}

$image = [IO.File]::ReadAllBytes((Join-Path $src "pieeprom-2026-11-17.bin"))
$sections = @(Get-Sections $image)
$at = -1
for ($i = 0; $i -lt $sections.Count; $i++) { if ($sections[$i].Magic -eq $KIND_FILE -and $sections[$i].Name -eq "bootconf.txt") { $at = $i } }
if ($at -lt 0) { throw "the image has no bootconf.txt" }
$conf = $sections[$at]
$old = [Text.Encoding]::ASCII.GetString($image, $conf.Offset + 24, $conf.Length - 16)

# The new configuration: the image's own lines with these keys set or added.
$set = [ordered]@{
    BOOT_UART = "1"; BOOT_ORDER = "0xf21"; TFTP_IP = $TftpIp; DHCP_TIMEOUT = "60000"; DHCP_REQ_TIMEOUT = "4000"; TFTP_FILE_TIMEOUT = "60000"; NET_BOOT_MAX_RETRIES = "1"; NET_INSTALL_AT_POWER_ON = "0"
}
$lines = @($old -split "`n" | Where-Object { $_ -ne "" })
foreach ($k in $set.Keys) {
    $found = $false
    for ($i = 0; $i -lt $lines.Count; $i++) { if ($lines[$i] -match "^$k=") { $lines[$i] = "$k=$($set[$k])"; $found = $true } }
    if (-not $found) { $lines += "$k=$($set[$k])" }
}
$text = ($lines -join "`n") + "`n"
$content = [Text.Encoding]::ASCII.GetBytes($text)

# The update as rpi-eeprom-config makes it: the new length and content, 0xFF up to 8 bytes, then a padding section up to the next section unless the file is the last, else 0xFF up to the scratch page.
$isLast = $at -eq $sections.Count - 1
$next = $image.Length - $ERASE
for ($i = $at + 1; $i -lt $sections.Count; $i++) { if ($sections[$i].Magic -ne $KIND_PAD) { $next = $sections[$i].Offset; break } }
$hdr = $conf.Offset
if ($hdr + $content.Length + 20 -gt $image.Length - $ERASE -or $hdr + $content.Length + 20 -gt $next) { throw "the configuration of $($content.Length) bytes does not fit" }
Set-BE $image ($hdr + 4) ([uint32]($content.Length + 16))
[Array]::Copy($content, 0, $image, $hdr + 24, $content.Length)
$pad = $hdr + 24 + $content.Length
while ($pad % 8 -ne 0) { $image[$pad] = 0xFF; $pad++ }
$padBytes = $next - $pad
if ($padBytes -ge 8 -and -not $isLast) {
    $padBytes -= 8
    Set-BE $image $pad $KIND_PAD
    Set-BE $image ($pad + 4) ([uint32]$padBytes)
    $pad += 8
}
for ($k = 0; $k -lt $padBytes; $k++) { $image[$pad + $k] = 0xFF }

# The result must read back with the same sections and the new configuration.
$check = @(Get-Sections $image)
$back = $check | Where-Object { $_.Name -eq "bootconf.txt" }
if ($check.Count -ne $sections.Count -or [Text.Encoding]::ASCII.GetString($image, $back.Offset + 24, $back.Length - 16) -ne $text) { throw "the updated image does not read back" }

$upd = Join-Path $Out "pieeprom.upd"
[IO.File]::WriteAllBytes($upd, $image)
$hash = (Get-FileHash $upd -Algorithm SHA256).Hash.ToLower()
$ts = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
[IO.File]::WriteAllText((Join-Path $Out "pieeprom.sig"), "$hash`nts: $ts`n")
Copy-Item -Force (Join-Path $src "recovery.bin") (Join-Path $Out "recovery.bin")
Write-Output "wrote $Out (recovery.bin, pieeprom.upd, pieeprom.sig) with this bootloader configuration:"
Write-Output $text.TrimEnd()
