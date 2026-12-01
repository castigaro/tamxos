# Builds an exFAT stick with Linux's driver as nvme0 of tamxos-next; the running TamXOs mounts it under /mnt, reads names without case and with umlauts, copies a 12 MB file onto TamFS with the checksum Linux reads, writes, moves and removes on the stick, copies a tree of 300 files, and fsck.exfat and Linux find the stick clean with what TamXOs wrote.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos-next",
    [string]$Volume = "tamxos-next_tamxos-data",
    [int]$Port = 2223,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 240,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# Only tamxos-next has the NVMe test disk this test needs.
if ($Instance -ne "next") { throw "exfat-test runs on the instance next only" }
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$identity = Get-SiteKey
$sshOptions = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$target = "$User@$ServerHost"
$helper = "tamxos-dualboot:local"
$failures = 0
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

function Check([bool]$ok, [string]$what, [string]$detail) {
    if ($ok) {
        Write-Output "OK: $what"
    } else {
        Write-Output "FAIL: $what"
        if ($detail -ne "") { Write-Output $detail }
        $script:failures++
    }
}

# Retries on an empty answer, since a connection right after the boot may be dropped.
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

# The helper with a loop device, which Linux's exfat driver needs.
function Helper([string]$command) {
    return Server "docker run --rm --privileged -v ${Volume}:/data $helper sh -c '$command'"
}

# Starts the stopped container and returns its log once the pattern shows up or the time is over.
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

# The lines of a shell answer between the echoed command and the next prompt, with CR removed.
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

function Sha([string]$text) {
    $sha = [System.Security.Cryptography.SHA256]::Create()
    return ($sha.ComputeHash([System.Text.Encoding]::ASCII.GetBytes($text)) | ForEach-Object { $_.ToString("x2") }) -join ""
}

$local = Join-Path ([System.IO.Path]::GetTempPath()) "tamxos-exfat-kernel.bin"
try {
    # 1: the helper image and the exFAT stick as nvme0, with the container stopped while the file changes.
    Server "rm -rf /tmp/tamxos-dualboot && mkdir -p /tmp/tamxos-dualboot" | Out-Null
    & scp -q (Join-Path $root "docker\dualboot\Dockerfile") (Join-Path $root "docker\dualboot\make-disk.sh") (Join-Path $root "docker\dualboot\make-fixture.sh") (Join-Path $root "docker\dualboot\make-ntfs-fixture.sh") (Join-Path $root "docker\dualboot\make-exfat-fixture.sh") "${RemoteAlias}:/tmp/tamxos-dualboot/"
    $built = Server "sed -i 's/\r$//' /tmp/tamxos-dualboot/*.sh && docker build -q -t $helper /tmp/tamxos-dualboot && echo BUILT"
    Check ($built -match "BUILT") "the helper image is built" $built
    Server "docker stop $Container" | Out-Null
    $disk = Helper "/make-disk.sh exfat-build"
    Check ($disk -match "make-disk: exfat built") "the helper built an exFAT stick as nvme0" $disk
    $first = Helper "/make-disk.sh exfat-check kernel.bin"
    $kernelSum = ""
    if ($first -match "(?m)^([0-9a-f]{64}) kernel.bin$") { $kernelSum = $Matches[1] }
    Check ($first -match "clean" -and $kernelSum -ne "") "fsck.exfat finds the new stick clean and Linux reads kernel.bin" $first

    # 2: the boot with the stick attached; mount lists it with its label and mounts it read-write.
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "SELFTEST OK") "TamXOs booted with the exFAT stick attached" ""
    $list = Body (Remote "mount")
    Check ($list -match "(?m)^\s+\d+\s+nvme0p1\s+exfat\s+.*`"USBSTICK`"") "mount lists the exFAT partition with its label" $list
    $m = Body (Remote "mount nvme0p1 stick")
    Check ($m -eq "mount: nvme0p1 at /mnt/stick, read-write") "mount shows the stick read-write" $m

    # 3: reading.
    $notes = Body (Remote "cat /mnt/stick/NOTES.TXT")
    Check ($notes -eq "notes on the stick") "cat reads a file by its name without case" $notes
    $fotos = Body (Remote "ls /mnt/stick/Fotos")
    Check ($fotos -match "(?m)^Gr.+e\.txt 8$" -and $fotos -match "(?m)^Urlaub-2026/$" -and $fotos -match "(?m)^2 entries$") "ls shows a name with umlauts and a directory" $fotos
    $pics = Body (Remote "ls /mnt/stick/Fotos/Urlaub-2026")
    Check ($pics -match "(?m)^IMG_299.jpg 12$" -and $pics -match "(?m)^300 entries$") "ls lists 300 entries" (($pics -split "`n" | Select-Object -Last 2) -join "`n")
    Remote "mkdir /extest" | Out-Null
    $c = Body (Remote "cp /mnt/stick/kernel.bin /extest/kernel.bin")
    Remove-Item -Force $local -ErrorAction SilentlyContinue
    & scp -O -q -P $Port @sshOptions "${target}:/extest/kernel.bin" $local 2>&1 | Out-Null
    $got = ""
    if (Test-Path $local) { $got = (Get-FileHash -Algorithm SHA256 $local).Hash.ToLower() }
    Check ($c -match "copied \d+ bytes to /extest/kernel.bin" -and $got -eq $kernelSum) "a copy onto TamFS has the checksum Linux reads" "$c`n$got`n$kernelSum"

    # 4: writing, moving and removing on the stick, and trees both ways.
    $w = Body (Remote "write /mnt/stick/from-tamxos-with-a-long-name.txt written by tamxos")
    $md = Body (Remote "mkdir /mnt/stick/NewDir")
    $mv = Body (Remote "mv /mnt/stick/from-tamxos-with-a-long-name.txt /mnt/stick/NewDir")
    $cp = Body (Remote "cp /extest/kernel.bin /mnt/stick/NewDir/kernel2.bin")
    Check ($w -match "wrote 17 bytes" -and $md -match "created directory" -and $mv -match "to /mnt/stick/NewDir/from-tamxos-with-a-long-name.txt$" -and $cp -match "copied \d+ bytes") "write, mkdir, mv and cp work on the stick" "$w`n$md`n$mv`n$cp"
    $t1 = Body (Remote "cp -r /mnt/stick/Fotos /extest/fotos")
    $t2 = Body (Remote "cat /extest/fotos/Urlaub-2026/IMG_42.jpg")
    $t3 = Body (Remote "cp -r /extest/fotos /mnt/stick/Kopie")
    Check ($t1 -match "^copied 301 files in 2 directories" -and $t2 -eq "picture 42" -and $t3 -match "^copied 301 files in 2 directories, \d+ bytes, to /mnt/stick/Kopie$") "cp -r copies the tree onto TamFS and back onto the stick" "$t1`n$t2`n$t3"
    $r1 = Body (Remote "rm /mnt/stick/notes.txt")
    Remote "mkdir /mnt/stick/Empty" | Out-Null
    $r2 = Body (Remote "rmdir /mnt/stick/Empty")
    $r3 = Body (Remote "rmdir /mnt/stick/NewDir")
    Check ($r1 -match "^removed" -and $r2 -match "removed directory" -and $r3 -match "directory not empty") "rm and rmdir work, a full directory stays" "$r1`n$r2`n$r3"
    Remote "rm -r /extest" | Out-Null
    $u = Body (Remote "umount stick")
    Check ($u -eq "umount: /mnt/stick taken away") "umount takes the stick away" $u

    # 5: fsck.exfat and Linux find what TamXOs wrote.
    Server "docker stop $Container" | Out-Null
    $after = Helper "/make-disk.sh exfat-check NewDir/kernel2.bin NewDir/from-tamxos-with-a-long-name.txt Kopie/Urlaub-2026/IMG_42.jpg notes.txt"
    $wantNote = Sha "written by tamxos"
    $wantPic = Sha "picture 42`n"
    Check ($after -match "clean" -and $after -match "(?m)^$kernelSum NewDir/kernel2.bin$" -and $after -match "(?m)^$wantNote NewDir/from-tamxos" -and $after -match "(?m)^$wantPic Kopie/Urlaub-2026/IMG_42.jpg$" -and $after -match "missing notes.txt") "fsck.exfat finds the stick clean and Linux reads what TamXOs wrote" $after
} catch {
    Check $false "exfat test stopped: $($_.Exception.Message)" ""
} finally {
    Remove-Item -Force $local -ErrorAction SilentlyContinue
    # The test disk is removed, so the next start makes a blank one.
    Server "docker stop $Container" | Out-Null
    Server "docker run --rm -v ${Volume}:/data $helper sh -c 'rm -f /data/nvme.img'" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "SELFTEST OK") "the instance boots normally again" ""
}

if ($failures -gt 0) {
    Write-Output "exfat test: $failures failure(s)"
    exit 1
}
Write-Output "OK: TamXOs reads and writes exFAT under /mnt, and fsck.exfat and Linux agree"
