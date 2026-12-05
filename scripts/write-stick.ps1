# Writes the live stick image onto a USB stick, or the Raspberry Pi's SD card image of tamxlc sdcard (-Image build\tamxos-sd.img, an MBR whose TamFS partition grows to the card's end) onto an SD card in a USB or built-in reader: lists the USB and SD disks, refuses system, boot and large disks, writes only after the disk number is typed again, and moves a GPT's backup to the end of the stick; -List only lists, -TargetFile writes into a file of -TargetMiB for tests; -GuestsFrom <folder> puts an exFAT partition TAMXGUEST into the stick's free room and copies the folder (vm\<name>\... and anything beside it) onto it (M76b).
param(
    [string]$Image = "",
    [int]$Disk = -1,
    [switch]$List,
    [int]$MaxGiB = 256,
    [string]$TargetFile = "",
    [int]$TargetMiB = 0,
    [string]$GuestsFrom = ""
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ($Image -eq "") { $Image = Join-Path $root "build\tamxos-stick.img" }
$sector = 512

# CRC-32 as the GPT uses it (reflected, polynomial 0xEDB88320).
$crcTable = New-Object 'uint32[]' 256
for ($n = 0; $n -lt 256; $n++) {
    [uint32]$c = $n
    for ($k = 0; $k -lt 8; $k++) {
        if ($c -band 1) { $c = [uint32]([uint32]3988292384 -bxor ($c -shr 1)) } else { $c = [uint32]($c -shr 1) }
    }
    $crcTable[$n] = $c
}

function Get-Crc32([byte[]]$bytes, [int]$offset, [int]$count) {
    [uint32]$crc = [uint32]::MaxValue
    for ($i = $offset; $i -lt $offset + $count; $i++) {
        $crc = [uint32]($crcTable[($crc -bxor $bytes[$i]) -band 0xFF] -bxor ($crc -shr 8))
    }
    return [uint32]($crc -bxor [uint32]::MaxValue)
}

function Set-U32([byte[]]$b, [int]$at, [uint64]$v) {
    [BitConverter]::GetBytes([uint32]$v).CopyTo($b, $at)
}

function Set-U64([byte[]]$b, [int]$at, [uint64]$v) {
    [BitConverter]::GetBytes([uint64]$v).CopyTo($b, $at)
}

# Seals a GPT header: its CRC over the first 92 bytes with the CRC field zero.
function Close-Header([byte[]]$h) {
    Set-U32 $h 16 0
    Set-U32 $h 16 (Get-Crc32 $h 0 92)
}

function Write-At($stream, [uint64]$lba, [byte[]]$bytes) {
    $stream.Position = [int64]($lba * $sector)
    $stream.Write($bytes, 0, $bytes.Length)
}

function Read-At($stream, [uint64]$lba, [int]$count) {
    $b = New-Object byte[] ($count * $sector)
    $stream.Position = [int64]($lba * $sector)
    $got = 0
    while ($got -lt $b.Length) {
        $n = $stream.Read($b, $got, $b.Length - $got)
        if ($n -le 0) { throw "short read at sector $lba" }
        $got += $n
    }
    return ,$b
}

# Copies the image onto the stream; the first chunk with the partition tables comes last, so the target never shows a table whose partitions are not written yet.
function Copy-Image($in, $out, [int64]$imageSize) {
    $chunk = 4MB
    $buffer = New-Object byte[] $chunk
    $in.Position = $chunk
    $out.Position = $chunk
    $done = [int64]$chunk
    while ($done -lt $imageSize) {
        $n = $in.Read($buffer, 0, $chunk)
        if ($n -le 0) { break }
        $out.Write($buffer, 0, $n)
        $done += $n
        Write-Progress -Activity "Writing $Image" -PercentComplete ([int](100 * $done / $imageSize))
    }
    $in.Position = 0
    $out.Position = 0
    $n = $in.Read($buffer, 0, [int][math]::Min($chunk, $imageSize))
    $out.Write($buffer, 0, $n)
    Write-Progress -Activity "Writing $Image" -Completed
}

# Moves the backup GPT from the end of the image to the last sectors of the target and makes the primary header and the protective MBR describe the whole target, as UEFI firmware expects.
function Move-BackupGpt($stream, [uint64]$imageSectors, [uint64]$targetSectors) {
    if ($targetSectors -eq $imageSectors) { return }
    $mbr = Read-At $stream 0 1
    $primary = Read-At $stream 1 1
    $entries = Read-At $stream 2 32
    if ([System.Text.Encoding]::ASCII.GetString($primary, 0, 8) -ne "EFI PART") { throw "the image has no GPT header in sector 1" }
    $last = $targetSectors - 1
    Set-U64 $primary 32 $last
    Set-U64 $primary 48 ($last - 33)
    Close-Header $primary
    $backup = [byte[]]$primary.Clone()
    Set-U64 $backup 24 $last
    Set-U64 $backup 32 1
    Set-U64 $backup 72 ($last - 32)
    Close-Header $backup
    $mbrSize = [math]::Min([uint64]$last, [uint64][uint32]::MaxValue)
    Set-U32 $mbr (0x1BE + 12) $mbrSize
    Write-At $stream ($last - 32) $entries
    Write-At $stream $last $backup
    Write-At $stream ($imageSectors - 33) (New-Object byte[] (33 * $sector))
    Write-At $stream 1 $primary
    Write-At $stream 0 $mbr
}

# Grows the TamFS partition (type 0x7F) of an SD card's MBR to the target's end and zeroes the partition's last 4 KiB, so TamXOs formats the whole card at its first start; the image's own blank first block of TamFS stays (M93).
function Grow-CardPartition($stream, [uint64]$imageSectors, [uint64]$targetSectors) {
    if ($targetSectors -le $imageSectors) { return $false }
    $mbr = Read-At $stream 0 1
    for ($slot = 0; $slot -lt 4; $slot++) {
        $e = 0x1BE + $slot * 16
        if ($mbr[$e + 4] -ne 0x7F) { continue }
        $first = [uint64][BitConverter]::ToUInt32($mbr, $e + 8)
        $sectors = [math]::Min([uint64]($targetSectors - $first), [uint64][uint32]::MaxValue)
        if ($first -eq 0 -or $first -ge $targetSectors) { return $false }
        Write-At $stream ($first + $sectors - 8) (New-Object byte[] (8 * $sector))
        Set-U32 $mbr ($e + 12) $sectors
        Write-At $stream 0 $mbr
        return $true
    }
    return $false
}

if (-not (Test-Path $Image)) {
    Write-Output "No image at $Image; build it with: seed\target\release\tamxlc.exe stick tamxos.toml"
    exit 1
}
$imageSize = (Get-Item $Image).Length
if ($imageSize % 1MB -ne 0) {
    Write-Output "The image size $imageSize is not a multiple of 1 MiB."
    exit 1
}
$imageSectors = [uint64]($imageSize / $sector)
# An image without a GPT header in sector 1, as the SD card's, keeps its MBR and is written as it is.
$probe = [System.IO.File]::OpenRead($Image)
try {
    $head = New-Object byte[] 1024
    [void]$probe.Read($head, 0, 1024)
} finally {
    $probe.Dispose()
}
$hasGpt = [System.Text.Encoding]::ASCII.GetString($head, 512, 8) -eq "EFI PART"
if ($GuestsFrom -ne "") {
    if (-not (Test-Path (Join-Path $GuestsFrom "vm") -PathType Container)) { Write-Output "$GuestsFrom has no folder vm with the guest sets."; exit 1 }
    if ($TargetFile -ne "") { Write-Output "-GuestsFrom needs a real stick; Windows makes the exFAT partition."; exit 1 }
    if (-not $hasGpt) { Write-Output "-GuestsFrom needs the stick image; the SD card has no room for guests."; exit 1 }
}

# Test mode: the target is a file of TargetMiB.
if ($TargetFile -ne "") {
    $targetSize = [int64]$TargetMiB * 1MB
    if ($targetSize -lt $imageSize) { Write-Output "-TargetMiB must be at least the image size."; exit 1 }
    $in = [System.IO.File]::OpenRead($Image)
    $out = [System.IO.File]::Open($TargetFile, [System.IO.FileMode]::Create, [System.IO.FileAccess]::ReadWrite)
    try {
        $out.SetLength($targetSize)
        Copy-Image $in $out $imageSize
        $grown = $false
        if ($hasGpt) { Move-BackupGpt $out $imageSectors ([uint64]($targetSize / $sector)) } else { $grown = Grow-CardPartition $out $imageSectors ([uint64]($targetSize / $sector)) }
        $out.Flush()
    } finally {
        $in.Dispose()
        $out.Dispose()
    }
    if ($hasGpt) { Write-Output "Wrote $Image into $TargetFile ($TargetMiB MiB) with the backup GPT at its end." } elseif ($grown) { Write-Output "Wrote $Image into $TargetFile ($TargetMiB MiB) with its TamFS partition grown to the end." } else { Write-Output "Wrote $Image into $TargetFile ($TargetMiB MiB) with its MBR." }
    exit 0
}

# The USB disks and SD cards Windows sees, with the drive letters of their volumes.
function Get-UsbDisks {
    return @(Get-Disk | Where-Object { $_.BusType -eq "USB" -or $_.BusType -eq "SD" } | Sort-Object Number | ForEach-Object {
        $letters = @(Get-Partition -DiskNumber $_.Number -ErrorAction SilentlyContinue | Where-Object { $_.DriveLetter } | ForEach-Object { "$($_.DriveLetter):" })
        [pscustomobject]@{
            Number      = $_.Number
            Model       = $_.FriendlyName
            GiB         = [math]::Round($_.Size / 1GB, 1)
            Size        = $_.Size
            SectorBytes = $_.LogicalSectorSize
            Letters     = ($letters -join " ")
            IsSystem    = $_.IsSystem
            IsBoot      = $_.IsBoot
        }
    })
}

$disks = Get-UsbDisks
if ($disks.Count -eq 0) {
    Write-Output "No USB disk or SD card found."
    exit 1
}
$disks | Format-Table Number, Model, GiB, Letters -AutoSize | Out-String | Write-Output
if ($List) { exit 0 }

$principal = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Output "Run this script in an administrator PowerShell; writing a whole disk needs it."
    exit 1
}

if ($Disk -lt 0) {
    $answer = Read-Host "Number of the disk to overwrite"
    if (-not [int]::TryParse($answer, [ref]$Disk)) { Write-Output "Cancelled."; exit 1 }
}
$target = $disks | Where-Object { $_.Number -eq $Disk }
if ($null -eq $target) { Write-Output "Disk $Disk is neither a USB disk nor an SD card; nothing written."; exit 1 }
if ($target.IsSystem -or $target.IsBoot) { Write-Output "Disk $Disk holds the running system; nothing written."; exit 1 }
if ($target.GiB -gt $MaxGiB) { Write-Output "Disk $Disk has $($target.GiB) GiB, more than a stick should ($MaxGiB GiB, -MaxGiB raises it); nothing written."; exit 1 }
if ($target.Size -lt $imageSize) { Write-Output "Disk $Disk is smaller than the image; nothing written."; exit 1 }
if ($target.SectorBytes -ne $sector) { Write-Output "Disk $Disk has $($target.SectorBytes)-byte sectors; TamXOs needs 512; nothing written."; exit 1 }

Write-Output "Everything on disk $Disk ($($target.Model), $($target.GiB) GiB, $($target.Letters)) will be lost."
$confirm = Read-Host "Type the disk number again to write the image"
if ($confirm -ne "$Disk") { Write-Output "Cancelled; nothing written."; exit 1 }

# The old partitions go first, so Windows holds no volume on the sectors that are written.
Clear-Disk -Number $Disk -RemoveData -RemoveOEM -Confirm:$false
Set-Disk -Number $Disk -IsOffline $true -ErrorAction SilentlyContinue

$in = [System.IO.File]::OpenRead($Image)
$out = New-Object System.IO.FileStream("\\.\PhysicalDrive$Disk", [System.IO.FileMode]::Open, [System.IO.FileAccess]::ReadWrite, [System.IO.FileShare]::ReadWrite)
try {
    Copy-Image $in $out $imageSize
    $grown = $false
    if ($hasGpt) { Move-BackupGpt $out $imageSectors ([uint64]($target.Size / $sector)) } else { $grown = Grow-CardPartition $out $imageSectors ([uint64]($target.Size / $sector)) }
    $out.Flush()
} finally {
    $in.Dispose()
    $out.Dispose()
}
Set-Disk -Number $Disk -IsOffline $false -ErrorAction SilentlyContinue
Update-Disk -Number $Disk -ErrorAction SilentlyContinue
# The guest sets go into the free room behind TamXOs' partitions, which an install from the stick leaves out.
if ($GuestsFrom -ne "") {
    $part = New-Partition -DiskNumber $Disk -UseMaximumSize -AssignDriveLetter
    Format-Volume -Partition $part -FileSystem exFAT -NewFileSystemLabel "TAMXGUEST" -Confirm:$false | Out-Null
    $letter = (Get-Partition -DiskNumber $Disk -PartitionNumber $part.PartitionNumber).DriveLetter
    if (-not $letter) { Write-Output "The guest partition got no drive letter; nothing copied."; exit 1 }
    Write-Output "Copying $GuestsFrom to ${letter}: (TAMXGUEST) ..."
    Copy-Item -Path (Join-Path $GuestsFrom "*") -Destination "${letter}:\" -Recurse -Force
    $guests = @(Get-ChildItem (Join-Path "${letter}:\" "vm") -Directory | ForEach-Object { $_.Name }) -join ", "
    Write-Output "The partition TAMXGUEST holds the guest sets $guests."
}
if ($hasGpt) {
    Write-Output "Wrote $imageSize bytes to disk $Disk and moved the backup GPT to its end. Remove the stick safely, then boot the PC from it (UEFI, Secure Boot off)."
} else {
    $how = "with its MBR"
    if ($grown) { $how = "with its TamFS partition grown to the card's end, which TamXOs formats at the first start" }
    Write-Output "Wrote $imageSize bytes to disk $Disk $how. Remove the card safely, then put it into the Raspberry Pi and switch it on."
}
