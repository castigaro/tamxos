# Builds an NTFS disk with ntfs-3g as nvme0 of tamxos-next, its hiberfil.sys saying Windows hibernated; the running TamXOs mounts it under /mnt, notices the hibernation, reads names, a directory of 500 entries, a 12 MB file whose copy on TamFS has ntfscat's checksum, and a compressed file and two CompactOS files with the checksums of their originals, refuses changes while Windows is hibernated, and leaves the volume unchanged.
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
if ($Instance -ne "next") { throw "ntfs-test runs on the instance next only" }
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

# The helper with FUSE, which ntfs-3g needs to write the volume.
function Helper([string]$command) {
    return Server "docker run --rm --device /dev/fuse --cap-add SYS_ADMIN --security-opt apparmor=unconfined -v ${Volume}:/data $helper sh -c '$command'"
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

$local = Join-Path ([System.IO.Path]::GetTempPath()) "tamxos-ntfs-kernel.bin"
try {
    # 1: the helper image and the NTFS disk as nvme0, with the container stopped while the file changes.
    Server "rm -rf /tmp/tamxos-dualboot && mkdir -p /tmp/tamxos-dualboot" | Out-Null
    & scp -q (Join-Path $root "docker\dualboot\Dockerfile") (Join-Path $root "docker\dualboot\make-disk.sh") (Join-Path $root "docker\dualboot\make-fixture.sh") (Join-Path $root "docker\dualboot\make-ntfs-fixture.sh") (Join-Path $root "docker\dualboot\make-exfat-fixture.sh") "${RemoteAlias}:/tmp/tamxos-dualboot/"
    $built = Server "sed -i 's/\r$//' /tmp/tamxos-dualboot/*.sh && docker build -q -t $helper /tmp/tamxos-dualboot && echo BUILT"
    Check ($built -match "BUILT") "the helper image is built" $built
    Server "docker stop $Container" | Out-Null
    $disk = Helper "/make-disk.sh ntfs-build hibr"
    Check ($disk -match "make-disk: ntfs built") "the helper built an NTFS disk as nvme0" $disk
    $kernelSum = ((Helper "/make-disk.sh ntfs-sum /Users/testuser/kernel.bin") -split " ")[0]
    $before = Helper "/make-disk.sh ntfs-sum /Users/testuser/Documents/notes.txt"
    Check ($kernelSum -match '^[0-9a-f]{64}$') "ntfscat read kernel.bin" $kernelSum

    # 2: the boot with the disk attached; mount lists the NTFS partition with its label.
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "SELFTEST OK") "TamXOs booted with the NTFS disk attached" ""
    $list = Body (Remote "mount")
    Check ($list -match "(?m)^\s+\d+\s+nvme0p1\s+ntfs\s+.*`"WINDOWS`"") "mount lists the NTFS partition with its label" $list

    # 3: the mount, read-only, with the hibernation noticed.
    $m = Body (Remote "mount nvme0p1 win")
    Check ($m -match "(?m)^mount: nvme0p1 at /mnt/win, read-only, Windows is hibernated or uses fast startup; shut it down fully first$" -and $m -match "Windows is hibernated or stopped with fast startup") "mount shows the volume read-only and notices the hibernation" $m
    $notes = Body (Remote "cat /mnt/win/users/testuser/documents/NOTES.TXT")
    Check ($notes -eq "notes from windows") "cat reads a file by its name without case" $notes
    $many = Body (Remote "ls /mnt/win/Users/testuser/many")
    Check ($many -match "(?m)^a-file-from-windows-499.txt 10$" -and $many -match "(?m)^500 entries, read-only$") "ls lists the 500 entries of a directory with index blocks" (($many -split "`n" | Select-Object -Last 2) -join "`n")
    $userDir = Body (Remote "ls /mnt/win/Users/testuser")
    Check ($userDir -match "(?m)^kernel.bin \d+$" -and $userDir -match "(?m)^Gr.+e\.txt 8$" -and $userDir -match "(?m)^Documents/$") "ls shows sizes, directories and a name with umlauts" $userDir

    # 4: a copy onto TamFS with the checksum of ntfscat, and changes refused.
    Remote "mkdir /ntfstest" | Out-Null
    $c = Body (Remote "cp /mnt/win/Users/testuser/kernel.bin /ntfstest/kernel.bin")
    Check ($c -match "copied \d+ bytes to /ntfstest/kernel.bin") "cp copies kernel.bin onto TamFS" $c
    Remove-Item -Force $local -ErrorAction SilentlyContinue
    & scp -O -q -P $Port @sshOptions "${target}:/ntfstest/kernel.bin" $local 2>&1 | Out-Null
    $got = ""
    if (Test-Path $local) { $got = (Get-FileHash -Algorithm SHA256 $local).Hash.ToLower() }
    Check ($got -eq $kernelSum) "the copy has the checksum of the file on NTFS" "$got`n$kernelSum"
    # 5: a compressed file and files that CompactOS packed with LZX and XPRESS come back with their checksums.
    foreach ($f in @(@("tools", "packed/tools.bin"), @("ls", "compact/ls.bin"), @("words", "compact/words.txt"))) {
        $want = ""
        if ($disk -match "make-disk: sum $($f[0]) ([0-9a-f]{64})") { $want = $Matches[1] }
        $c = Body (Remote "cp /mnt/win/Users/testuser/$($f[1]) /ntfstest/$($f[0])")
        Remove-Item -Force $local -ErrorAction SilentlyContinue
        & scp -O -q -P $Port @sshOptions "${target}:/ntfstest/$($f[0])" $local 2>&1 | Out-Null
        $got = ""
        if (Test-Path $local) { $got = (Get-FileHash -Algorithm SHA256 $local).Hash.ToLower() }
        Check ($want -ne "" -and $got -eq $want) "$($f[1]) reads with the checksum of its original" "$c`n$got`n$want"
    }
    $w = Body (Remote "write /mnt/win/new.txt no")
    $r = Body (Remote "rm /mnt/win/Users/testuser/Documents/notes.txt")
    Check ($w -match "read-only, Windows is hibernated" -and $r -match "read-only, Windows is hibernated") "write and rm are refused" "$w`n$r"
    Remote "rm -r /ntfstest" | Out-Null
    $u = Body (Remote "umount win")
    Check ($u -eq "umount: /mnt/win taken away") "umount takes the volume away" $u

    # 5: the volume is as the helper left it.
    Server "docker stop $Container" | Out-Null
    $after = Helper "/make-disk.sh ntfs-sum /Users/testuser/Documents/notes.txt"
    $fix = Helper "/make-disk.sh ntfs-check"
    Check ($after -eq $before -and $fix -notmatch "(?i)error|corrupt") "the NTFS volume is unchanged and ntfsfix finds no fault" "$after`n$fix"
} catch {
    Check $false "ntfs test stopped: $($_.Exception.Message)" ""
} finally {
    Remove-Item -Force $local -ErrorAction SilentlyContinue
    # The test disk is removed, so the next start makes a blank one.
    Server "docker stop $Container" | Out-Null
    Server "docker run --rm -v ${Volume}:/data $helper sh -c 'rm -f /data/nvme.img'" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "SELFTEST OK") "the instance boots normally again" ""
}

if ($failures -gt 0) {
    Write-Output "ntfs test: $failures failure(s)"
    exit 1
}
Write-Output "OK: TamXOs reads NTFS under /mnt, notices a hibernated Windows and refuses changes"
