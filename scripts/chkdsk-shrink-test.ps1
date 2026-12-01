# Checks the NTFS shrink against Windows itself, from an administrator PowerShell on the developer machine: Windows makes a GPT VHD with an EFI system partition like a PC's disk, formats its volume and fills it so that files lie past 256 MiB, with a compressed folder and 200 small files; TamXOs on tamxos-next, booted from the stick image, checks the volume with ntfs info and shrinks it to 256 MiB; Windows attaches the disk again, sees the smaller partition and the gap, chkdsk finds no problems, every file reads with its checksum, and Windows grows the volume back into the gap.
#Requires -RunAsAdministrator
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos-next",
    [string]$Volume = "tamxos-next_tamxos-data",
    [int]$Port = 2223,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 240,
    [string]$Work = (Join-Path ([System.IO.Path]::GetTempPath()) "tamxos-chkdsk-shrink"),
    [string]$Log = ""
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
if ($Log -eq "") { $Log = Join-Path $Work "chkdsk-shrink-test.log" }
New-Item -ItemType Directory -Force $Work | Out-Null
Start-Transcript -Path $Log -Force | Out-Null
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$identity = Get-SiteKey
$sshOptions = @("-p", "$Port", "-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$target = "$User@$ServerHost"
$helper = "tamxos-dualboot:local"
$failures = 0
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$vhd = Join-Path $Work "windows.vhd"
$raw = Join-Path $Work "disk.img"
$letter = ""

function Check([bool]$ok, [string]$what, [string]$detail) {
    if ($ok) {
        Write-Output "OK: $what"
    } else {
        Write-Output "FAIL: $what"
        if ($detail -ne "") { Write-Output $detail }
        $script:failures++
    }
}

function Remote([string]$command) {
    $ErrorActionPreference = "Continue"
    $out = ""
    for ($try = 1; $try -le 3; $try++) {
        $out = (& ssh @sshOptions $target $command 2>&1 | Out-String)
        if ($out.Trim() -ne "") { return $out }
        Start-Sleep -Seconds 3
    }
    return $out
}

function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return ((& ssh $RemoteAlias $command 2>&1) -join "`n")
}

# Runs a shell line in the helper container with the instance's volume at /data and the server's /tmp at /in.
function Helper([string]$command) {
    return Server "docker run --rm -v ${Volume}:/data -v /tmp:/in $helper sh -c '$command'"
}

function Start-Wait([string]$pattern) {
    $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
    Server "docker start $Container" | Out-Null
    $deadline = (Get-Date).AddSeconds($BootSeconds)
    $log = ""
    do {
        Start-Sleep -Seconds 3
        $log = Server "docker logs --since $since $Container 2>&1"
    } while ($log -notmatch $pattern -and (Get-Date) -lt $deadline)
    Start-Sleep -Seconds 3
    return Server "docker logs --since $since $Container 2>&1"
}

function Lines([string]$text, [string]$pattern) {
    return (($text -split "`n" | Select-String $pattern) -join "`n")
}

function Body([string]$text) {
    $lines = @($text -split "`n" | ForEach-Object { $_.TrimEnd("`r") })
    $out = @()
    $in = $false
    foreach ($l in $lines) {
        if ($l -match '^tamxos:\S*[$#] ') { if ($in) { break } else { $in = $true; continue } }
        if ($in) { $out += $l }
    }
    return ($out -join "`n").Trim()
}

function DiskPart([string[]]$lines) {
    $file = Join-Path $Work "diskpart.txt"
    [IO.File]::WriteAllLines($file, $lines)
    return ((& diskpart.exe /s $file 2>&1) -join "`n")
}

function Hash([string]$path) {
    return (Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash.ToLower()
}

# Copies the first count bytes of one file into another, from offset 0, without growing or cutting the target.
function Copy-Bytes([string]$from, [string]$to, [long]$count) {
    $src = [IO.File]::OpenRead($from)
    $dst = [IO.File]::Open($to, [IO.FileMode]::OpenOrCreate, [IO.FileAccess]::Write)
    try {
        $buffer = New-Object byte[] (4MB)
        $left = $count
        while ($left -gt 0) {
            $n = $src.Read($buffer, 0, [int][Math]::Min([long]$buffer.Length, $left))
            if ($n -le 0) { throw "short read from $from" }
            $dst.Write($buffer, 0, $n)
            $left -= $n
        }
    } finally {
        $src.Close()
        $dst.Close()
    }
}

# A file of n bytes with content that depends on its name, so that a moved file is told from another.
function Write-Random([string]$path, [int]$n, [int]$seed) {
    $rnd = New-Object System.Random($seed)
    $bytes = New-Object byte[] $n
    $rnd.NextBytes($bytes)
    [IO.File]::WriteAllBytes($path, $bytes)
}

# A drive letter no volume uses.
function Free-Letter() {
    $used = @(Get-PSDrive -PSProvider FileSystem | ForEach-Object { $_.Name })
    foreach ($c in "WVUTSRQPONMLKJ".ToCharArray()) {
        if ($used -notcontains [string]$c) { return [string]$c }
    }
    throw "no free drive letter"
}

# The volume of the VHD, attached and with a letter, as Get-Volume shows it.
function Attach-Volume() {
    DiskPart @("select vdisk file=`"$vhd`"", "attach vdisk") | Out-Null
    Start-Sleep -Seconds 3
    $v = Get-Volume -FileSystemLabel TAMXSHR -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($null -eq $v -or -not $v.DriveLetter) {
        $l = Free-Letter
        DiskPart @("select vdisk file=`"$vhd`"", "select partition 3", "assign letter=$l") | Out-Null
        Start-Sleep -Seconds 2
        $v = Get-Volume -FileSystemLabel TAMXSHR
    }
    return $v
}

$files = [ordered]@{}
try {
    # 1: the helper image and the stick image on the server, as the dualboot test makes them.
    Server "rm -rf /tmp/tamxos-dualboot && mkdir -p /tmp/tamxos-dualboot" | Out-Null
    & scp -q (Join-Path $root "docker\dualboot\Dockerfile") (Join-Path $root "docker\dualboot\make-disk.sh") (Join-Path $root "docker\dualboot\make-fixture.sh") (Join-Path $root "docker\dualboot\make-ntfs-fixture.sh") (Join-Path $root "docker\dualboot\make-exfat-fixture.sh") "${RemoteAlias}:/tmp/tamxos-dualboot/"
    $built = Server "sed -i 's/\r$//' /tmp/tamxos-dualboot/*.sh && docker build -q -t $helper /tmp/tamxos-dualboot && echo BUILT"
    Check ($built -match "BUILT") "the helper image is built" $built
    $seed = Join-Path $root "seed\target\release\tamxlc.exe"
    Push-Location $root
    $made = (& $seed stick tamxos.toml 2>&1 | Out-String)
    Pop-Location
    $image = Join-Path $root "build\tamxos-stick.img"
    Check ((Test-Path $image) -and $LASTEXITCODE -eq 0) "the seed wrote the stick image" $made
    $stickFile = Join-Path $Work "tamxos-stick.img"
    $written = (& pwsh -NoProfile -File (Join-Path $PSScriptRoot "write-stick.ps1") -Image $image -TargetFile $stickFile -TargetMiB 3800 2>&1 | Out-String)
    Check ($LASTEXITCODE -eq 0) "write-stick.ps1 wrote the image into a 3800 MiB file" $written
    $pack = Join-Path $Work "tamxos-stick.tgz"
    & (Join-Path $env:SystemRoot "System32\tar.exe") -czf $pack -C $Work "tamxos-stick.img"
    & scp -q $pack "${RemoteAlias}:/tmp/tamxos-stick.tgz"
    Remove-Item $pack, $stickFile -ErrorAction SilentlyContinue
    $unpacked = Server "cd /tmp && rm -f tamxos-stick.img && tar -xzf tamxos-stick.tgz && rm -f tamxos-stick.tgz && echo UNPACKED"
    Check ($unpacked -match "UNPACKED") "the stick image is on the server" $unpacked

    # 2: Windows makes a GPT disk with the reserved partition, an EFI system partition and the volume, which it fills so that files lie past 256 MiB with holes below them.
    Remove-Item -Force $vhd -ErrorAction SilentlyContinue
    $letter = Free-Letter
    $dp = DiskPart @("create vdisk file=`"$vhd`" maximum=640 type=fixed", "select vdisk file=`"$vhd`"", "attach vdisk", "convert gpt", "create partition efi size=100", "format fs=fat32 quick label=SYSTEM", "create partition primary", "format fs=ntfs quick label=TAMXSHR", "assign letter=$letter")
    $w = "${letter}:"
    Check (Test-Path "$w\") "Windows formatted the GPT VHD as $w" $dp
    New-Item -ItemType Directory -Force "$w\Pictures", "$w\Docs", "$w\Packed", "$w\Many" | Out-Null
    for ($i = 0; $i -lt 100; $i++) {
        $n = 3MB
        if ($i % 2 -eq 1) { $n = 2MB }
        Write-Random "$w\Pictures\img-$i.bin" $n $i
    }
    for ($i = 1; $i -lt 100; $i += 2) { Remove-Item -Force "$w\Pictures\img-$i.bin" }
    [IO.File]::WriteAllText("$w\Docs\notes.txt", "notes from windows`r`n")
    [IO.File]::WriteAllText("$w\Docs\Grüße.txt", "umlauts`r`n")
    $text = (1..30000 | ForEach-Object { "line $_ of a text that Windows packs" }) -join "`r`n"
    [IO.File]::WriteAllText("$w\Packed\text.txt", $text)
    Copy-Item "$env:WINDIR\explorer.exe" "$w\Packed\explorer.exe"
    & compact /c /s:"$w\Packed" /i /q | Out-Null
    for ($i = 0; $i -lt 200; $i++) { [IO.File]::WriteAllText("$w\Many\file-$i.txt", "file $i from windows`r`n") }
    foreach ($f in Get-ChildItem -Recurse -File "$w\Pictures", "$w\Docs", "$w\Packed", "$w\Many") { $files[$f.FullName.Substring(3)] = Hash $f.FullName }
    $usedBytes = (Get-ChildItem -Recurse -File "$w\" | Measure-Object -Property Length -Sum).Sum
    Check ($files.Count -eq 254 -and $usedBytes -gt 150MB) "Windows wrote 254 files, $([int]($usedBytes / 1MB)) MiB of them" ""
    DiskPart @("select vdisk file=`"$vhd`"", "detach vdisk") | Out-Null

    # 3: the disk goes to tamxos-next as nvme0 with the stick, and TamXOs boots from the stick.
    $size = (Get-Item $vhd).Length - 512
    Remove-Item -Force $raw -ErrorAction SilentlyContinue
    Copy-Bytes $vhd $raw $size
    Server "docker stop $Container; rm -rf /tmp/tamxos-chkdsk-shrink && mkdir -p /tmp/tamxos-chkdsk-shrink" | Out-Null
    & scp -q $raw "${RemoteAlias}:/tmp/tamxos-chkdsk-shrink/disk.img"
    $put = Helper "cp /in/tamxos-chkdsk-shrink/disk.img /data/nvme.img && cp /in/tamxos-stick.img /data/stick.img && touch /data/stick && rm -f /in/tamxos-stick.img && echo PUT"
    Check ($put -match "PUT") "the disk and the stick are on the server" $put
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "kernel: root disk ub0 \(.*boot disk\)") "TamXOs booted from the stick with the Windows disk attached" (Lines $log "root disk|SELFTEST")
    $parts = Remote "parts"
    $part = ""
    if ($parts -match "(?m)^  (nvme0p\d+) (\d+)-(\d+) (\d+) MiB \S+ ntfs") { $part = $Matches[1]; $first = [long]$Matches[2]; $oldMiB = [int]$Matches[4] }
    Check ($part -ne "" -and $parts -match "(?m)^nvme0 nvme 640 MiB gpt disk" -and $parts -match "(?m)^  nvme0p2 \d+-\d+ 100 MiB esp vfat serial ") "parts shows the Windows volume $part behind the EFI system partition on a GPT disk" $parts

    # 4: ntfs info, then the shrink to 256 MiB.
    $info = Remote "ntfs info $part"
    Check ($info -match "(?m)^  check: every cluster has one owner and \`$Bitmap agrees" -and $info -match "(?m)^  shrink: possible" -and $info -match 'label "TAMXSHR"') "ntfs info checks the volume Windows made and finds it shrinkable" $info
    $dry = Remote "shrink $part 256M"
    Check ($dry -match "shrink: $part \(ntfs\) from $oldMiB MiB to 256 MiB" -and $dry -match "nothing written") "shrink without the name only plans" $dry
    $shrunk = Remote "shrink $part 256M $part"
    Check ($shrunk -match "shrink: $part is now 256 MiB and checks out") "shrink makes the volume 256 MiB" $shrunk
    Check ($shrunk -match "shrink: copying 100 % of \d+ MiB" -and $shrunk -match "rewriting the run lists") "shrink copied files past the new end and rewrote" $shrunk
    $info = Remote "ntfs info $part"
    Check ($info -match "(?m)^  check: every cluster has one owner and \`$Bitmap agrees") "ntfs info finds the shrunk volume sound" $info
    $parts = Remote "parts"
    $last = $first + 256 * 2048 - 1
    Check ($parts -match "(?m)^  $part $first-$last 256 MiB") "parts shows the smaller partition" $parts
    $plan = Remote "install-part nvme0 rest"
    Check ($plan -match "install-part: new partition nvme0p\d+ \(GPT entry \d+, TamFS\) at sectors $($last + 1)-" -and $plan -match "nothing written") "install-part plans TamXOs into the gap" $plan

    # 5: the disk comes back, and Windows checks it.
    Server "docker stop $Container" | Out-Null
    $get = Helper "cp /data/nvme.img /in/tamxos-chkdsk-shrink/disk.img && rm -f /data/nvme.img /data/stick.img /data/stick && echo GOT"
    Check ($get -match "GOT") "the disk is back from the server" $get
    Remove-Item -Force $raw
    & scp -q "${RemoteAlias}:/tmp/tamxos-chkdsk-shrink/disk.img" $raw
    Copy-Bytes $raw $vhd $size
    $v = Attach-Volume
    $w = "$($v.DriveLetter):"
    $p = Get-Partition -DriveLetter $v.DriveLetter
    Check ($p.Size -eq 256MB) "Windows sees the partition at 256 MiB" "size $($p.Size)"
    $disk = Get-Disk -Number $p.DiskNumber
    Check ($disk.LargestFreeExtent -ge 200MB) "Windows sees the gap behind it" "largest free extent $($disk.LargestFreeExtent)"
    $chk = (& chkdsk $w 2>&1) -join "`n"
    $code = $LASTEXITCODE
    Check ($code -eq 0) "chkdsk finds no problems on the shrunk volume" $chk
    $dirty = (& fsutil dirty query $w 2>&1) -join " "
    Check ($dirty -match "(?i)NOT Dirty|NICHT") "the volume is not dirty" $dirty
    $bad = @()
    foreach ($name in $files.Keys) {
        $path = "$w\$name"
        if (-not (Test-Path -LiteralPath $path) -or (Hash $path) -ne $files[$name]) { $bad += $path }
    }
    Check ($bad.Count -eq 0) "Windows reads every file with its checksum after the shrink" ($bad -join "`n")
    $q = (& compact /q "$w\Packed\text.txt" 2>&1) -join "`n"
    Check ($q -match "(?i)compress|komprim") "the compressed file is still compressed" $q

    # 6: Windows grows the volume back into the gap and checks it again.
    $ErrorActionPreference = "Continue"
    $grow = (Resize-Partition -DiskNumber $p.DiskNumber -PartitionNumber $p.PartitionNumber -Size 400MB 2>&1 | Out-String)
    $ErrorActionPreference = "Stop"
    $p = Get-Partition -DriveLetter $v.DriveLetter
    Check ($p.Size -eq 400MB) "Windows grows the volume to 400 MiB" $grow
    $chk = (& chkdsk $w 2>&1) -join "`n"
    Check ($LASTEXITCODE -eq 0) "chkdsk finds no problems after the growth" $chk
} catch {
    Check $false "chkdsk shrink test stopped: $($_.Exception.Message)" ""
} finally {
    if (Test-Path $vhd) { DiskPart @("select vdisk file=`"$vhd`"", "detach vdisk") | Out-Null }
    Server "docker stop $Container; docker run --rm -v ${Volume}:/data $helper sh -c 'rm -f /data/nvme.img /data/stick.img /data/stick'; rm -rf /tmp/tamxos-chkdsk-shrink /tmp/tamxos-stick.img" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "kernel: root disk vd0 \(.*boot disk\)" -and $log -match "SELFTEST OK") "the instance boots normally again" (Lines $log "root disk|SELFTEST")
    if ($failures -eq 0) { Remove-Item -Force $vhd, $raw -ErrorAction SilentlyContinue }
}

if ($failures -gt 0) {
    Write-Output "chkdsk shrink test: $failures failure(s); the VHD stays at $vhd, and the disk as TamXOs left it, before Windows saw it again, at $raw"
    Stop-Transcript | Out-Null
    exit 1
}
Write-Output "OK: Windows takes the volume TamXOs shrank: the smaller partition, chkdsk without problems, every file intact, and the volume grows again"
Stop-Transcript | Out-Null
