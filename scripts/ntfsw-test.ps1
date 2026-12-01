# Builds an NTFS disk with ntfs-3g as nvme0 of tamxos-next from a Windows shut down fully; the running TamXOs mounts it read-write, makes a directory, writes, copies a 12 MB file and a tree of 500 files, moves, renames and removes, and ntfs-3g then reads every file with its checksum and ntfsfix finds the volume clean.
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
if ($Instance -ne "next") { throw "ntfsw-test runs on the instance next only" }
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

function Sha([string]$text) {
    $sha = [System.Security.Cryptography.SHA256]::Create()
    return ($sha.ComputeHash([System.Text.Encoding]::ASCII.GetBytes($text)) | ForEach-Object { $_.ToString("x2") }) -join ""
}

# The lines of ntfs-tree with the paths below their directory, as one sorted text, so that two trees compare.
function Tree([string]$text) {
    return ((@($text -split "`n" | Where-Object { $_ -match '^[0-9a-f]{64} \./' }) | Sort-Object) -join "`n")
}

try {
    # 1: the helper image and an NTFS disk as nvme0 from a Windows shut down fully, with the container stopped while the file changes.
    Server "rm -rf /tmp/tamxos-dualboot && mkdir -p /tmp/tamxos-dualboot" | Out-Null
    & scp -q (Join-Path $root "docker\dualboot\Dockerfile") (Join-Path $root "docker\dualboot\make-disk.sh") (Join-Path $root "docker\dualboot\make-fixture.sh") (Join-Path $root "docker\dualboot\make-ntfs-fixture.sh") (Join-Path $root "docker\dualboot\make-exfat-fixture.sh") "${RemoteAlias}:/tmp/tamxos-dualboot/"
    $built = Server "sed -i 's/\r$//' /tmp/tamxos-dualboot/*.sh && docker build -q -t $helper /tmp/tamxos-dualboot && echo BUILT"
    Check ($built -match "BUILT") "the helper image is built" $built
    Server "docker stop $Container" | Out-Null
    $disk = Helper "/make-disk.sh ntfs-build"
    Check ($disk -match "make-disk: ntfs built") "the helper built an NTFS disk as nvme0" $disk
    $kernelSum = ((Helper "/make-disk.sh ntfs-sum /Users/testuser/kernel.bin") -split " ")[0]
    $many = Tree (Helper "/make-disk.sh ntfs-tree /Users/testuser/many")
    Check ($kernelSum -match '^[0-9a-f]{64}$' -and ($many -split "`n").Count -eq 500) "ntfs-3g reads kernel.bin and the 500 files" ""

    # 2: the boot, and the mount read-write.
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "SELFTEST OK") "TamXOs booted with the NTFS disk attached" ""
    $m = Body (Remote "mount nvme0p1 win")
    Check ($m -eq "mount: nvme0p1 at /mnt/win, read-write") "mount shows the volume read-write" $m

    # 3: writing, copying, moving and removing.
    $md = Body (Remote "mkdir /mnt/win/Users/testuser/Rescued")
    $w = Body (Remote "write /mnt/win/Users/testuser/Rescued/note.txt written by tamxos")
    $cp = Body (Remote "cp /mnt/win/Users/testuser/kernel.bin `"/mnt/win/Users/testuser/Rescued/kernel copy.bin`"")
    Check ($md -match "created directory" -and $w -match "wrote 17 bytes" -and $cp -match "copied \d+ bytes") "mkdir, write and cp work on NTFS" "$md`n$w`n$cp"
    $t1 = Body (Remote "cp -r /mnt/win/Users/testuser/many /ntfsw")
    $t2 = Body (Remote "cp -r /ntfsw /mnt/win/Users/testuser/Rescued/Kopie")
    Check ($t1 -match "^copied 500 files" -and $t2 -match "^copied 500 files in 1 directories, \d+ bytes, to /mnt/win/Users/testuser/Rescued/Kopie$") "cp -r copies 500 files onto TamFS and back onto NTFS" "$t1`n$t2"
    $mv = Body (Remote "mv /mnt/win/Users/testuser/Rescued/note.txt /mnt/win/Users/testuser/Documents")
    $mv2 = Body (Remote "mv /mnt/win/Users/testuser/Documents/notes.txt /mnt/win/Users/testuser/Documents/Notizen.txt")
    $r1 = Body (Remote "rm /mnt/win/Users/testuser/many/a-file-from-windows-7.txt")
    $r2 = Body (Remote "rmdir /mnt/win/Users/testuser/Rescued")
    Check ($mv -match "to /mnt/win/Users/testuser/Documents/note.txt$" -and $mv2 -match "Notizen.txt$" -and $r1 -match "^removed" -and $r2 -match "directory not empty") "mv, rm and rmdir work, a full directory stays" "$mv`n$mv2`n$r1`n$r2"
    $bad = Body (Remote "write /mnt/win/Users/testuser/a:b.txt no")
    Check ($bad -match "invalid name") "a name Windows refuses is refused" $bad
    $ls = Body (Remote "ls /mnt/win/Users/testuser/Rescued/Kopie")
    Check ($ls -match "(?m)^500 entries$") "ls lists the 500 copied entries" (($ls -split "`n" | Select-Object -Last 2) -join "`n")
    Remote "rm -r /ntfsw" | Out-Null
    $u = Body (Remote "umount win")
    Check ($u -eq "umount: /mnt/win taken away") "umount takes the volume away" $u

    # 4: ntfs-3g reads what TamXOs wrote, and ntfsfix finds the volume clean.
    Server "docker stop $Container" | Out-Null
    $copy = Tree (Helper "/make-disk.sh ntfs-tree /Users/testuser/Rescued/Kopie")
    $rescued = Helper "/make-disk.sh ntfs-tree /Users/testuser/Rescued"
    $docs = Helper "/make-disk.sh ntfs-tree /Users/testuser/Documents"
    $left = Tree (Helper "/make-disk.sh ntfs-tree /Users/testuser/many")
    $note = Sha "written by tamxos"
    Check ($copy -eq $many) "the 500 copied files have the checksums of their originals" ""
    Check ($rescued -match "(?m)^$kernelSum \./kernel copy\.bin$" -and $docs -match "(?m)^$note \./note\.txt$" -and $docs -match "(?m)^[0-9a-f]{64} \./Notizen\.txt$" -and $docs -notmatch "notes\.txt") "ntfs-3g reads the copy, the moved note and the renamed file" ((@($rescued -split "`n" | Where-Object { $_ -notmatch "/Kopie/" }) -join "`n") + "`n$docs")
    Check (($left -split "`n").Count -eq 499 -and $left -notmatch "a-file-from-windows-7\.txt") "the removed file is gone from the large directory" ""
    $fix = Helper "/make-disk.sh ntfs-check"
    Check ($fix -notmatch "(?i)error|corrupt|dirty|chkdsk") "ntfsfix finds the volume clean" $fix

    # 5: the next boot mounts it read-write again.
    $log = Start-Wait "TamXOs \S+ booted"
    $m2 = Body (Remote "mount nvme0p1 win")
    $cat = Body (Remote "cat /mnt/win/Users/testuser/Documents/note.txt")
    Check ($m2 -eq "mount: nvme0p1 at /mnt/win, read-write" -and $cat -eq "written by tamxos") "after a restart the volume mounts read-write with the note" "$m2`n$cat"
    Remote "umount win" | Out-Null
} catch {
    Check $false "ntfsw test stopped: $($_.Exception.Message)" ""
} finally {
    # The test disk is removed, so the next start makes a blank one.
    Server "docker stop $Container" | Out-Null
    Server "docker run --rm -v ${Volume}:/data $helper sh -c 'rm -f /data/nvme.img'" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "SELFTEST OK") "the instance boots normally again" ""
}

if ($failures -gt 0) {
    Write-Output "ntfsw test: $failures failure(s)"
    exit 1
}
Write-Output "OK: TamXOs writes NTFS under /mnt, and ntfs-3g reads what it wrote"
