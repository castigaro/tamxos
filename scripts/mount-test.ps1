# Builds the Debian test disk of docker/dualboot as sd0 and a FAT32 stick as nvme0 of tamxos-next; the running TamXOs mounts both under /mnt, reads Debian's ext4 as debugfs does, writes it through its journal with a crash that e2fsck and TamXOs replay, copies files with cp between ext4, FAT32 and TamFS, keeps a mount over a restart, mounts through the dialog, and leaves both file systems clean.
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
# Only tamxos-next has the SATA and NVMe test disks this test needs.
if ($Instance -ne "next") { throw "mount-test runs on the instance next only" }
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$identity = Get-SiteKey
$sshOptions = @("-p", "$Port", "-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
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
        $out = (& ssh @sshOptions $target $command 2>&1 | Out-String)
        if ($out.Trim() -ne "") { return $out }
        Start-Sleep -Seconds 3
    }
    return $out
}

# Types the lines into an interactive session, as a user at a terminal does, and returns everything the shell printed.
function Typed([string[]]$lines) {
    $ErrorActionPreference = "Continue"
    $text = ($lines -join "`r") + "`r"
    return (($text | & ssh @sshOptions -tt $target 2>&1) | Out-String).Replace("`r", "")
}

function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return ((& ssh $RemoteAlias $command 2>&1) -join "`n")
}

function Helper([string]$command) {
    return Server "docker run --rm -v ${Volume}:/data $helper sh -c '$command'"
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

try {
    # 1: the helper image, the Debian disk as sd0 and the FAT32 stick as nvme0, with the container stopped while the files change.
    Server "rm -rf /tmp/tamxos-dualboot && mkdir -p /tmp/tamxos-dualboot" | Out-Null
    & scp -q (Join-Path $root "docker\dualboot\Dockerfile") (Join-Path $root "docker\dualboot\make-disk.sh") (Join-Path $root "docker\dualboot\make-fixture.sh") (Join-Path $root "docker\dualboot\make-ntfs-fixture.sh") (Join-Path $root "docker\dualboot\make-exfat-fixture.sh") "${RemoteAlias}:/tmp/tamxos-dualboot/"
    $built = Server "sed -i 's/\r$//' /tmp/tamxos-dualboot/make-disk.sh /tmp/tamxos-dualboot/make-fixture.sh && docker build -q -t $helper /tmp/tamxos-dualboot && echo BUILT"
    Check ($built -match "BUILT") "the helper image is built" $built
    Server "docker stop $Container" | Out-Null
    $disk = Helper "/make-disk.sh build Debian"
    Check ($disk -match "make-disk: built") "the helper built a Debian disk as sd0" $disk
    $fat = Helper "/make-disk.sh fat-build"
    Check ($fat -match "make-disk: fat built") "the helper built a FAT32 stick as nvme0" $fat
    $osRelease = (Helper "/make-disk.sh cat /usr/lib/os-release").Trim()
    $kernelSize = (Helper "/make-disk.sh size /home/user/data/kernel-copy").Trim()
    $kernelSum = ((Helper "/make-disk.sh cat /home/user/data/kernel-copy | sha256sum") -split " ")[0]
    Check ($osRelease -match "Debian" -and $kernelSize -match '^\d+$' -and $kernelSum -match '^[0-9a-f]{64}$') "debugfs read /usr/lib/os-release, the size and the checksum of kernel-copy" "$osRelease`n$kernelSize`n$kernelSum"

    # 2: the normal boot from vd0 with both disks attached; mount lists the partitions.
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "kernel: root disk vd0" -and $log -match "SELFTEST OK") "TamXOs booted from vd0 with the test disks attached" (($log -split "`n" | Select-String "root disk|SELFTEST") -join "`n")
    $list = Body (Remote "mount")
    Check ($list -match "(?m)^mount: nothing mounted under /mnt$" -and $list -match "(?m)^\s+\d+\s+sd0p1\s+ext4\s+" -and $list -match "(?m)^\s+\d+\s+nvme0p1\s+fat32\s+.*`"STICK`"" -and $list -match "mount <part> \[<name>\] \[keep\] mounts one of them") "mount lists the ext4 and the FAT32 partition" $list

    # 3: Debian's ext4 at /mnt/debian.
    $m = Body (Remote "mount sd0p1 debian")
    Check ($m -eq "mount: sd0p1 at /mnt/debian, read-write") "mount sd0p1 debian shows it at /mnt/debian" $m
    $notes = Body (Remote "cat /mnt/debian/home/user/notes.txt")
    Check ($notes -eq "the user's data") "cat reads a file of Debian's root" $notes
    $os = Body (Remote "cat /mnt/debian/usr/lib/os-release")
    Check ($os.Replace("`r", "") -eq $osRelease.Replace("`r", "")) "cat /mnt/debian/usr/lib/os-release equals debugfs" "tamxos:`n$os`ndebugfs:`n$osRelease"
    $many = Body (Remote "ls /mnt/debian/home/user/many")
    Check ($many -match "(?m)^a-file-with-a-long-name-399 \d+$" -and $many -match "(?m)^400 entries$") "ls lists all 400 entries of the indexed directory" (($many -split "`n" | Select-Object -Last 3) -join "`n")
    $data = Body (Remote "ls /mnt/debian/home/user/data")
    Check ($data -match "(?m)^kernel-copy $kernelSize$" -and $data -match "(?m)^link-to-kernel -> kernel-copy$") "ls shows the file sizes and the symbolic link" (($data -split "`n" | Select-String "kernel") -join "`n")
    $hex = Body (Remote "hexdump /mnt/debian/boot/vmlinuz")
    Check ($hex -match "^0000: 4d 5a") "hexdump shows the kernel's MZ header" (($hex -split "`n" | Select-Object -First 2) -join "`n")
    $cd = Body (Remote "cd /mnt/debian")
    Check ($cd -eq "") "cd into a mount works" $cd

    # 3b: TamXOs writes Debian's ext4: a directory, files, a copy within it, a replaced file, 300 entries more in the indexed directory, and removals.
    $md = Body (Remote "mkdir /mnt/debian/home/user/fromtam")
    $w = Body (Remote "write /mnt/debian/home/user/fromtam/note.txt written by tamxos")
    Check ($md -match "created directory" -and $w -match "wrote 17 bytes") "mkdir and write work on the ext4 mount" "$md`n$w"
    $note = Body (Remote "cat /mnt/debian/home/user/fromtam/note.txt")
    Check ($note -eq "written by tamxos") "cat reads the new file back" $note
    $ck = Body (Remote "cp /mnt/debian/home/user/data/kernel-copy /mnt/debian/home/user/fromtam/kernel2")
    Check ($ck -match "(?m)^copied $kernelSize bytes to /mnt/debian/home/user/fromtam/kernel2$") "cp copies Debian's kernel-copy within the ext4 mount" $ck
    $ck2 = Body (Remote "cp /mnt/debian/home/user/data/kernel-copy /mnt/debian/home/user/fromtam/kernel2")
    Check ($ck2 -match "(?m)^copied $kernelSize bytes") "cp replaces the copy" $ck2
    $over = Body (Remote "write /mnt/debian/home/user/notes.txt replaced by tamxos")
    $notes2 = Body (Remote "cat /mnt/debian/home/user/notes.txt")
    Check ($over -match "wrote 18 bytes" -and $notes2 -eq "replaced by tamxos") "write replaces a file of Debian" "$over`n$notes2"
    $lines = @()
    for ($i = 0; $i -lt 300; $i++) { $lines += "write /mnt/debian/home/user/many/from-tamxos-with-a-longer-name-$i entry $i" }
    $lines += "ls /mnt/debian/home/user/many"
    $lines += "exit"
    $talk = Typed $lines
    $wrote = ([regex]::Matches($talk, "wrote \d+ bytes")).Count
    $tail = (($talk -split "`n") | Select-Object -Last 4) -join "`n"
    Check ($wrote -eq 300 -and $talk -match "(?m)^from-tamxos-with-a-longer-name-299 \d+\s*$" -and $talk -match "(?m)^700 entries\s*$") "300 new entries go into the indexed directory" "$wrote writes`n$tail"
    $e1 = Body (Remote "mkdir /mnt/debian/home/user/fromtam/empty")
    $e2 = Body (Remote "rmdir /mnt/debian/home/user/fromtam/empty")
    $e3 = Body (Remote "rm /mnt/debian/home/user/hardlink")
    $e4 = Body (Remote "rm /mnt/debian/home/user/many/a-file-with-a-long-name-7")
    $e5 = Body (Remote "rmdir /mnt/debian/home/user/fromtam")
    Check ($e1 -match "created directory" -and $e2 -match "removed directory" -and $e3 -match "^removed" -and $e4 -match "^removed" -and $e5 -match "directory not empty") "rmdir, rm of a second name and of an entry of the indexed directory work, a full directory stays" "$e1`n$e2`n$e3`n$e4`n$e5"
    $ls = Body (Remote "ls /mnt/debian/home/user/data")
    Check ($ls -match "(?m)^kernel-copy $kernelSize$") "kernel-copy keeps its data after its second name is gone" (($ls -split "`n" | Select-String "kernel") -join "`n")
    $v1 = Body (Remote "mv /mnt/debian/home/user/fromtam/note.txt /mnt/debian/home/user/fromtam/renamed.txt")
    Remote "mkdir /mnt/debian/home/user/fromtam/sub" | Out-Null
    Remote "write /mnt/debian/home/user/fromtam/sub/deep.txt deep" | Out-Null
    $v2 = Body (Remote "mv /mnt/debian/home/user/fromtam/sub /mnt/debian/home/user")
    $v3 = Body (Remote "cat /mnt/debian/home/user/sub/deep.txt")
    $v4 = Body (Remote "mv /mnt/debian/home/user/sub /cptest-no")
    Check ($v1 -match "^moved .* to /mnt/debian/home/user/fromtam/renamed.txt$" -and $v2 -match "to /mnt/debian/home/user/sub$" -and $v3 -eq "deep" -and $v4 -match "cannot move across file systems") "mv renames and moves on ext4 and refuses another file system" "$v1`n$v2`n$v3`n$v4"
    $t1 = Body (Remote "cp -r /mnt/debian/home/user/many /cpmany")
    $t2 = Body (Remote "cat /cpmany/from-tamxos-with-a-longer-name-42")
    Check ($t1 -match "^copied 699 files in 1 directories, \d+ bytes, to /cpmany$" -and $t2 -eq "entry 42") "cp -r copies the indexed directory onto TamFS" "$t1`n$t2"
    Remote "rm -r /cpmany" | Out-Null

    # 3c: a change stopped after its commit, as at a power loss; e2fsck replays it on a copy as Linux would, and TamXOs at its next mount.
    Remote "mkdir /var" | Out-Null
    Remote "mkdir /var/ext4" | Out-Null
    Remote "write /var/ext4/crash-next 1" | Out-Null
    $cw = Body (Remote "write /mnt/debian/home/user/fromtam/crash.txt crash test text")
    $cr = Body (Remote "write /mnt/debian/home/user/fromtam/after.txt no")
    Check ($cw -match "wrote 15 bytes" -and $cr -match "the crash test stopped the last change") "the crash test stops a change after its commit and holds further changes" "$cw`n$cr"
    Server "docker stop $Container" | Out-Null
    $sha = [System.Security.Cryptography.SHA256]::Create()
    $crashSum = ($sha.ComputeHash([System.Text.Encoding]::ASCII.GetBytes("crash test text")) | ForEach-Object { $_.ToString("x2") }) -join ""
    $rp = Helper "/make-disk.sh replay /home/user/fromtam/crash.txt"
    Check ($rp -match "make-disk: replayed clean" -and $rp -match $crashSum) "e2fsck replays the journal TamXOs wrote as Linux does, and the copy is clean with the file" $rp
    $log = Start-Wait "TamXOs \S+ booted"
    $m2 = Body (Remote "mount sd0p1 debian")
    $c2 = Body (Remote "cat /mnt/debian/home/user/fromtam/crash.txt")
    Check ($m2 -eq "mount: sd0p1 at /mnt/debian, read-write" -and $c2 -eq "crash test text") "TamXOs replays its journal at the next mount" "$m2`n$c2"

    # 4: the FAT32 stick at /mnt/stick, kept for every boot, read and written.
    $s = Body (Remote "mount nvme0p1 stick keep")
    Check ($s -match "(?m)^mount: nvme0p1 at /mnt/stick, read-write$" -and $s -match "kept in /etc/mounts") "mount nvme0p1 stick keep mounts the stick and keeps it" $s
    $hello = Body (Remote "cat /mnt/stick/HELLO.TXT")
    Check ($hello -eq "hello from the stick") "cat reads a file the helper put on the stick" $hello
    $top = Body (Remote "ls /mnt")
    Check ($top -match "(?m)^debian/$" -and $top -match "(?m)^stick/$" -and $top -match "(?m)^2 mounts$") "ls /mnt lists both mounts" $top
    $rootList = Body (Remote "ls /")
    Check ($rootList -match "(?m)^/mnt/$") "ls / shows /mnt/" $rootList
    $nw = Body (Remote "write /mnt/stick/NOTE.TXT written by tamxos")
    $ln = Body (Remote "write /mnt/stick/a-long-file-name-from-tamxos.txt long")
    $md = Body (Remote "mkdir /mnt/stick/DIR")
    Check ($nw -match "wrote 17 bytes" -and $md -match "created directory") "write and mkdir work on the stick" "$nw`n$md"

    # 5: cp from ext4 to FAT32 and to TamFS, from FAT32 to TamFS, into a directory, and the refusals.
    $c1 = Body (Remote "cp /mnt/debian/home/user/data/kernel-copy /mnt/stick/KERNEL.BIN")
    Check ($c1 -match "(?m)^copied $kernelSize bytes to /mnt/stick/KERNEL.BIN$") "cp copies Debian's kernel-copy onto the stick" $c1
    Remote "mkdir /cptest" | Out-Null
    $c2 = Body (Remote "cp /mnt/debian/usr/lib/os-release /cptest")
    $back = Body (Remote "cat /cptest/os-release")
    Check ($c2 -match "copied \d+ bytes to /cptest/os-release" -and $back.Replace("`r", "") -eq $osRelease.Replace("`r", "")) "cp into a TamFS directory keeps the name and the contents" "$c2`n$back"
    $c3 = Body (Remote "cp /mnt/stick/KERNEL.BIN /cptest/kernel.bin")
    $sz = Body (Remote "ls /cptest/kernel.bin")
    Check ($c3 -match "copied $kernelSize bytes" -and $sz -match "kernel.bin\s+$kernelSize") "cp copies the file back from the stick to TamFS" "$c3`n$sz"
    $r2 = Body (Remote "cp /mnt/debian/home/user /home/tam/x")
    $r3 = Body (Remote "cp /mnt/stick/HELLO.TXT /mnt/stick/HELLO.TXT")
    Check ($r2 -match "is a directory" -and $r3 -match "the same file") "cp refuses a directory and the same file" "$r2`n$r3"
    Remote "mkdir /cptest/tree" | Out-Null
    Remote "mkdir /cptest/tree/sub" | Out-Null
    Remote "write /cptest/tree/one.txt one" | Out-Null
    Remote "write /cptest/tree/sub/two.txt two" | Out-Null
    $f1 = Body (Remote "cp -r /cptest/tree /mnt/stick/TREE")
    $f2 = Body (Remote "cp -r /mnt/stick/TREE /mnt/debian/home/user/fromtam")
    $f3 = Body (Remote "cat /mnt/debian/home/user/fromtam/TREE/sub/two.txt")
    Check ($f1 -match "^copied 2 files in 2 directories, 6 bytes, to /mnt/stick/TREE$" -and $f2 -match "^copied 2 files in 2 directories, 6 bytes, to /mnt/debian/home/user/fromtam/TREE$" -and $f3 -eq "two") "cp -r copies a tree onto FAT32 and from there onto ext4" "$f1`n$f2`n$f3"
    Remote "rm -r /cptest" | Out-Null

    # 6: after a restart the stick comes back by its serial, Debian does not.
    Server "docker stop $Container" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "mounts: /mnt/stick from nvme0p1") "the boot mounts the kept stick again" (($log -split "`n" | Select-String "mounts:") -join "`n")
    $after = Body (Remote "mount")
    Check ($after -match "(?m)^\s*/mnt/stick\s+nvme0p1\s+fat32, read-write, at every boot$" -and $after -notmatch "/mnt/debian") "mount shows only the kept stick after the restart" $after
    $kept = Body (Remote "ls /mnt/stick")
    Check ($kept -match "(?m)^KERNEL.BIN $kernelSize$" -and $kept -match "(?m)^NOTE.TXT 17$" -and $kept -match "(?m)^DIR/$") "the stick still holds what was written" $kept
    $u = Body (Remote "umount stick")
    Check ($u -eq "umount: /mnt/stick taken away, no longer mounted at boot") "umount takes the stick away and drops it from /etc/mounts" $u
    $etc = Body (Remote "cat /etc/mounts")
    Check ($etc -match "not found|no such") "/etc/mounts is gone with its last entry" $etc

    # 7: the dialog of mount in an interactive session, with the number of nvme0p1 from the list.
    $list = Body (Remote "mount")
    $number = ""
    if ($list -match "(?m)^\s+(\d+)\s+nvme0p1\s") { $number = $Matches[1] }
    $talk = Typed @("mount", $number, "", "n", "ls /mnt", "exit")
    Check ($talk -match "number to mount \(Enter to stop\): " -and $talk -match "name under /mnt \[stick\]: " -and $talk -match "mount it again at every boot\? \[y/N\]: " -and $talk -match "mount: nvme0p1 at /mnt/stick, read-write" -and $talk -match "(?m)^stick/$") "the dialog mounts the stick under its suggested name" $talk
    $u2 = Body (Remote "umount /mnt/stick")
    Check ($u2 -eq "umount: /mnt/stick taken away") "umount by path takes the stick away" $u2

    # 8: both file systems are clean and hold what TamXOs wrote.
    Server "docker stop $Container" | Out-Null
    $fsck = Helper "/make-disk.sh fsck"
    Check ($fsck -match "debian: \d+/\d+ files" -and $fsck -match "make-disk: e2fsck exit 0") "e2fsck -fn finds Debian's ext4 clean after the writes" $fsck
    $k2 = ((Helper "/make-disk.sh cat /home/user/fromtam/kernel2 | sha256sum") -split " ")[0]
    $n2 = (Helper "/make-disk.sh cat /home/user/fromtam/note.txt").Trim()
    $m7 = (Helper "/make-disk.sh cat /home/user/many/from-tamxos-with-a-longer-name-123").Trim()
    $n2 = (Helper "/make-disk.sh cat /home/user/fromtam/renamed.txt").Trim()
    Check ($k2 -eq $kernelSum -and $n2 -eq "written by tamxos" -and $m7 -eq "entry 123") "debugfs reads what TamXOs wrote" "$k2`n$n2`n$m7"
    $st = Helper "/make-disk.sh stat /home/user/fromtam/renamed.txt"
    $sd = Helper "/make-disk.sh stat /home/user/fromtam"
    Check ($st -match "Type: regular\s+Mode:\s+0644" -and $st -match "User:\s+1000\s+Group:\s+1000" -and $sd -match "Type: directory\s+Mode:\s+0755" -and $sd -match "User:\s+1000\s+Group:\s+1000") "new files and directories belong to the owner of /home/user" "$st`n$sd"
    $fatCheck = Helper "/make-disk.sh fat-fsck"
    Check ($fatCheck -match "make-disk: fat clean" -and $fatCheck -match "KERNEL.BIN" -and $fatCheck -match "NOTE.TXT" -and $fatCheck -match "a-long-file-name-from-tamxos.txt") "fsck.fat finds the stick clean with the new files and a long name" $fatCheck
    $sum = ((Helper "/make-disk.sh fat-sum KERNEL.BIN") -split " ")[0]
    Check ($sum -eq $kernelSum) "KERNEL.BIN on the stick has the checksum of Debian's kernel-copy" "$sum`n$kernelSum"
} catch {
    Check $false "mount test stopped: $($_.Exception.Message)" ""
} finally {
    # The test disks are removed, so the next start makes blank ones.
    Server "docker stop $Container" | Out-Null
    Helper "rm -f /data/sata.img /data/nvme.img /data/disk-layout" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "SELFTEST OK") "the instance boots normally again" ""
}

if ($failures -gt 0) {
    Write-Output "mount test: $failures failure(s)"
    exit 1
}
Write-Output "OK: TamXOs mounts ext4 and FAT32 read-write under /mnt, writes ext4 through its journal, copies between them and TamFS, and keeps a mount over a restart"
