# Checks NTFS against Windows itself, from an administrator PowerShell on the developer machine: Windows formats a VHD and writes a compressed folder, files that CompactOS packs with LZX and XPRESS and 1000 small files; TamXOs on tamxos-next reads them with their checksums and then writes, copies, moves and removes on the volume; Windows checks it with chkdsk and reads everything TamXOs wrote.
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
    [string]$Work = (Join-Path ([System.IO.Path]::GetTempPath()) "tamxos-chkdsk"),
    [string]$Log = ""
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
if ($Log -eq "") { $Log = Join-Path $Work "chkdsk-test.log" }
New-Item -ItemType Directory -Force $Work | Out-Null
Start-Transcript -Path $Log -Force | Out-Null
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$identity = Get-SiteKey
$sshOptions = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$target = "$User@$ServerHost"
$helper = "tamxos-dualboot:local"
$failures = 0
$vhd = Join-Path $Work "windows.vhd"
$raw = Join-Path $Work "disk.img"
$local = Join-Path $Work "copy.bin"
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
        $out = (& ssh -p $Port @sshOptions $target $command 2>&1 | Out-String)
        if ($out.Trim() -ne "") { return $out }
        Start-Sleep -Seconds 3
    }
    return $out
}

function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return ((& ssh $RemoteAlias $command 2>&1) -join "`n")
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

# A drive letter no volume uses.
function Free-Letter() {
    $used = @(Get-PSDrive -PSProvider FileSystem | ForEach-Object { $_.Name })
    foreach ($c in "WVUTSRQPONMLKJ".ToCharArray()) {
        if ($used -notcontains [string]$c) { return [string]$c }
    }
    throw "no free drive letter"
}

$files = [ordered]@{}
try {
    # 1: Windows formats the VHD and writes its files.
    Remove-Item -Force $vhd -ErrorAction SilentlyContinue
    $letter = Free-Letter
    $dp = DiskPart @("create vdisk file=`"$vhd`" maximum=256 type=fixed", "select vdisk file=`"$vhd`"", "attach vdisk", "create partition primary", "format fs=ntfs quick label=TAMXCHK", "assign letter=$letter")
    $w = "${letter}:"
    Check (Test-Path "$w\") "Windows formatted the VHD as $w" $dp
    New-Item -ItemType Directory -Force "$w\Docs", "$w\Packed", "$w\Compact", "$w\Many" | Out-Null
    [IO.File]::WriteAllText("$w\Docs\notes.txt", "notes from windows`r`n")
    [IO.File]::WriteAllText("$w\Docs\Grüße.txt", "umlauts`r`n")
    $text = (1..30000 | ForEach-Object { "line $_ of a text that Windows packs" }) -join "`r`n"
    [IO.File]::WriteAllText("$w\Packed\text.txt", $text)
    Copy-Item "$env:WINDIR\explorer.exe" "$w\Packed\explorer.exe"
    & compact /c /s:"$w\Packed" /i /q | Out-Null
    Copy-Item "$env:WINDIR\explorer.exe" "$w\Compact\lzx.exe"
    [IO.File]::WriteAllText("$w\Compact\xpress4k.txt", $text)
    [IO.File]::WriteAllText("$w\Compact\xpress16k.txt", ($text -replace "packs", "packs in 16K"))
    & compact /c /exe:lzx "$w\Compact\lzx.exe" | Out-Null
    & compact /c /exe:xpress4k "$w\Compact\xpress4k.txt" | Out-Null
    & compact /c /exe:xpress16k "$w\Compact\xpress16k.txt" | Out-Null
    for ($i = 0; $i -lt 1000; $i++) { [IO.File]::WriteAllText("$w\Many\file-$i.txt", "file $i from windows`r`n") }
    foreach ($f in Get-ChildItem -Recurse -File "$w\Docs", "$w\Packed", "$w\Compact", "$w\Many") { $files[$f.FullName.Substring(3).Replace("\", "/")] = Hash $f.FullName }
    $q = (& compact /q "$w\Compact\lzx.exe" "$w\Packed\text.txt" 2>&1) -join "`n"
    Check ($files.Count -eq 1007) "Windows wrote 1007 files, packed as compact shows" $q
    DiskPart @("select vdisk file=`"$vhd`"", "detach vdisk") | Out-Null

    # 2: the disk goes to tamxos-next as nvme0, with the container stopped while the file changes.
    $size = (Get-Item $vhd).Length - 512
    Remove-Item -Force $raw -ErrorAction SilentlyContinue
    Copy-Bytes $vhd $raw $size
    Server "docker stop $Container; rm -rf /tmp/tamxos-chkdsk && mkdir -p /tmp/tamxos-chkdsk" | Out-Null
    & scp -q $raw "${RemoteAlias}:/tmp/tamxos-chkdsk/disk.img"
    $put = Server "docker run --rm -v ${Volume}:/data -v /tmp/tamxos-chkdsk:/in $helper sh -c 'cp /in/disk.img /data/nvme.img && echo PUT'"
    Check ($put -match "PUT") "the disk is on the server as nvme0" $put
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "SELFTEST OK") "TamXOs booted with the Windows disk attached" ""
    $m = Body (Remote "mount nvme0p1 win")
    Check ($m -eq "mount: nvme0p1 at /mnt/win, read-write") "TamXOs mounts the volume Windows left read-write" $m

    # 3: TamXOs reads what Windows packed.
    Remote "mkdir /chk" | Out-Null
    foreach ($name in @("Docs/notes.txt", "Packed/text.txt", "Packed/explorer.exe", "Compact/lzx.exe", "Compact/xpress4k.txt", "Compact/xpress16k.txt", "Many/file-999.txt")) {
        $flat = $name.Replace("/", "-")
        $c = Body (Remote "cp /mnt/win/$name /chk/$flat")
        Remove-Item -Force $local -ErrorAction SilentlyContinue
        & scp -O -q -P $Port @sshOptions "${target}:/chk/$flat" $local 2>&1 | Out-Null
        $got = ""
        if (Test-Path $local) { $got = Hash $local }
        Check ($got -eq $files[$name]) "TamXOs reads $name as Windows wrote it" $c
    }

    # 4: TamXOs writes, copies, moves and removes.
    $r = @()
    $r += Body (Remote "mkdir /mnt/win/Rescued")
    $r += Body (Remote "cp -r /chk /mnt/win/Rescued/chk")
    $r += Body (Remote "cp -r /mnt/win/Many /mnt/win/Rescued/Many2")
    $r += Body (Remote "write /mnt/win/Rescued/note.txt written by tamxos")
    $r += Body (Remote "mv /mnt/win/Docs/notes.txt /mnt/win/Docs/Notizen.txt")
    $r += Body (Remote "rm /mnt/win/Many/file-7.txt")
    $r += Body (Remote "rm /mnt/win/Packed/text.txt")
    $r += Body (Remote "rm /mnt/win/Compact/xpress16k.txt")
    $r += Body (Remote "mv /mnt/win/Compact /mnt/win/Rescued/Compact")
    $all = $r -join "`n"
    Check ($all -notmatch "(?i)error|cannot|refused|read-only|no such|invalid|not supported|failed") "TamXOs made its changes" $all
    Remote "rm -r /chk" | Out-Null
    $u = Body (Remote "umount win")
    Check ($u -eq "umount: /mnt/win taken away") "umount takes the volume away" $u

    # 5: the disk comes back, and Windows checks and reads it.
    Server "docker stop $Container" | Out-Null
    $get = Server "docker run --rm -v ${Volume}:/data -v /tmp/tamxos-chkdsk:/out $helper sh -c 'cp /data/nvme.img /out/disk.img && rm -f /data/nvme.img && echo GOT'"
    Check ($get -match "GOT") "the disk is back from the server" $get
    Remove-Item -Force $raw
    & scp -q "${RemoteAlias}:/tmp/tamxos-chkdsk/disk.img" $raw
    Copy-Bytes $raw $vhd $size
    $letter = Free-Letter
    DiskPart @("select vdisk file=`"$vhd`"", "attach vdisk") | Out-Null
    Start-Sleep -Seconds 3
    $v = Get-Volume -FileSystemLabel TAMXCHK -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($null -eq $v -or -not $v.DriveLetter) {
        DiskPart @("select vdisk file=`"$vhd`"", "select partition 1", "assign letter=$letter") | Out-Null
        Start-Sleep -Seconds 2
        $v = Get-Volume -FileSystemLabel TAMXCHK
    }
    $w = "$($v.DriveLetter):"
    $chk = (& chkdsk $w 2>&1) -join "`n"
    $code = $LASTEXITCODE
    Check ($code -eq 0) "chkdsk finds no problems on the volume TamXOs wrote" $chk
    $dirty = (& fsutil dirty query $w 2>&1) -join " "
    Check ($dirty -match "(?i)NOT Dirty|NICHT") "the volume is not dirty" $dirty
    $bad = @()
    foreach ($name in @("Docs/Grüße.txt", "Packed/explorer.exe", "Compact/lzx.exe", "Compact/xpress4k.txt", "Many/file-0.txt")) {
        $path = "$w\" + $name.Replace("/", "\")
        $path = $path.Replace("$w\Compact\", "$w\Rescued\Compact\")
        if (-not (Test-Path -LiteralPath $path) -or (Hash $path) -ne $files[$name]) { $bad += $path }
    }
    foreach ($name in @("Docs/notes.txt", "Packed/text.txt", "Packed/explorer.exe", "Compact/lzx.exe", "Compact/xpress4k.txt", "Compact/xpress16k.txt", "Many/file-999.txt")) {
        $path = "$w\Rescued\chk\" + $name.Replace("/", "-")
        if (-not (Test-Path -LiteralPath $path) -or (Hash $path) -ne $files[$name]) { $bad += $path }
    }
    for ($i = 0; $i -lt 1000; $i++) {
        $path = "$w\Rescued\Many2\file-$i.txt"
        if (-not (Test-Path -LiteralPath $path) -or (Hash $path) -ne $files["Many/file-$i.txt"]) { $bad += $path }
    }
    Check ($bad.Count -eq 0) "Windows reads every file TamXOs copied and moved with its checksum" ($bad -join "`n")
    $note = [IO.File]::ReadAllText("$w\Rescued\note.txt")
    $gone = (-not (Test-Path "$w\Docs\notes.txt")) -and (Test-Path "$w\Docs\Notizen.txt") -and (-not (Test-Path "$w\Many\file-7.txt")) -and (-not (Test-Path "$w\Packed\text.txt")) -and (-not (Test-Path "$w\Rescued\Compact\xpress16k.txt")) -and (-not (Test-Path "$w\Compact"))
    $count = @(Get-ChildItem -File "$w\Many").Count
    Check ($note -eq "written by tamxos" -and $gone -and $count -eq 999) "Windows sees the note, the renamed file and the removed ones" "$note`n$gone`n$count"
} catch {
    Check $false "chkdsk test stopped: $($_.Exception.Message)" ""
} finally {
    if (Test-Path $vhd) { DiskPart @("select vdisk file=`"$vhd`"", "detach vdisk") | Out-Null }
    Server "docker stop $Container; docker run --rm -v ${Volume}:/data $helper sh -c 'rm -f /data/nvme.img'; rm -rf /tmp/tamxos-chkdsk" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "SELFTEST OK") "the instance boots normally again" ""
    Remove-Item -Force $local -ErrorAction SilentlyContinue
    if ($failures -eq 0) { Remove-Item -Force $vhd, $raw -ErrorAction SilentlyContinue }
}

if ($failures -gt 0) {
    Write-Output "chkdsk test: $failures failure(s); the VHD stays at $vhd, and the volume as TamXOs left it, before Windows saw it again, at $raw"
    Stop-Transcript | Out-Null
    exit 1
}
Write-Output "OK: Windows checks the volume TamXOs wrote with chkdsk and finds no problems"
Stop-Transcript | Out-Null
