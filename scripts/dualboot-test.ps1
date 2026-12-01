# Builds a disk like a Debian PC's that boots through the BIOS (MBR, GRUB, an ext4 root up to the swap) as the test disk sd0, boots the stick image, runs parts and ext4 info, stops a shrink in the middle and undoes it, shrinks the ext4 to 2 GiB and installs TamXOs into the gap, then boots TamXOs from its new partition through GRUB under SeaBIOS and Debian's kernel through GRUB's other entry; e2fsck and the checksums of every file and of what lies outside the partitions show that Debian stays intact. With -Uefi the disk is a UEFI PC's instead (GPT, a FAT32 ESP with GRUB for UEFI, an ext4 root and swap), booted under OVMF: the shrink, install-part with the loader on the shared ESP and a firmware boot entry, the start through BootNext without the stick, the loader's boot menu starting GRUB, and GRUB's entries.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos-next",
    [string]$Volume = "tamxos-next_tamxos-data",
    [int]$Port = 2223,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 240,
    [string]$Instance = "next",
    [switch]$Uefi
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# Only tamxos-next has the test disks this test needs.
if ($Instance -ne "next") { throw "dualboot-test runs on the instance next only" }
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$identity = Get-SiteKey
$sshOptions = @("-p", "$Port", "-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$target = "$User@$ServerHost"
$helper = "tamxos-dualboot:local"
$failures = 0

# The hash string pbkdf2-sha256$<iterations>$<salt>$<hash> of a text, as kernel/users.tmxl checks it.
function Get-PasswordHash([string]$text) {
    $salt = [System.Security.Cryptography.RandomNumberGenerator]::GetBytes(16)
    $hash = [System.Security.Cryptography.Rfc2898DeriveBytes]::Pbkdf2([System.Text.Encoding]::UTF8.GetBytes($text), $salt, 40000, [System.Security.Cryptography.HashAlgorithmName]::SHA256, 32)
    return 'pbkdf2-sha256$40000$' + [Convert]::ToHexString($salt).ToLower() + '$' + [Convert]::ToHexString($hash).ToLower()
}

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

function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return ((& ssh $RemoteAlias $command 2>&1) -join "`n")
}

# Runs a shell line in the helper container with the instance's volume at /data and the server's /tmp at /in.
function Helper([string]$command) {
    return Server "docker run --rm -v ${Volume}:/data -v /tmp:/in $helper sh -c '$command'"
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

# The shell lines run in the container: wait for the loader's boot menu on the serial log, then press one key through QMP.
$menuKeyScript = @'
for i in $(seq 1 1200); do grep -aq "TamXOs boot menu" /tmp/serial.log 2>/dev/null && break; sleep 0.1; done
grep -aq "TamXOs boot menu" /tmp/serial.log || { echo MENU-NONE; exit 1; }
exec 3<>/dev/tcp/127.0.0.1/4444
read -r -t 5 greeting <&3
printf '%s\n' '{"execute":"qmp_capabilities"}' >&3
read -r -t 5 answer <&3
printf '%s\n' '{"execute":"send-key","arguments":{"keys":[{"type":"qcode","data":"QCODE"}]}}' >&3
read -r -t 5 answer <&3
echo "MENU-KEY $answer"
'@

# Starts the stopped container, presses key in the loader's boot menu once it shows, and returns the log once the pattern shows up or the time is over.
function Start-Wait-Key([string]$pattern, [string]$key) {
    $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
    Server "docker start $Container" | Out-Null
    $script = ($menuKeyScript -replace "QCODE", $key) -replace "`r", ""
    $pressed = ($script | & ssh $RemoteAlias "docker exec -i $Container timeout 150 bash -s" 2>&1 | Out-String)
    $deadline = (Get-Date).AddSeconds($BootSeconds)
    $log = ""
    do {
        Start-Sleep -Seconds 3
        $log = Server "docker logs --since $since $Container 2>&1"
    } while ($log -notmatch $pattern -and (Get-Date) -lt $deadline)
    Start-Sleep -Seconds 3
    return [pscustomobject]@{ Pressed = $pressed; Log = (Server "docker logs --since $since $Container 2>&1") }
}

function Lines([string]$text, [string]$pattern) {
    return (($text -split "`n" | Select-String $pattern) -join "`n")
}

$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

# The BIOS PC: an MBR disk with GRUB in its first MiB, shrunk with a crash and an undo, filled from the stick and started through GRUB under SeaBIOS.
function Test-Mbr {
    # 3: the Debian disk as sd0 and the stick, with the container stopped while the files change.
    Server "docker stop $Container" | Out-Null
    $disk = Helper "/make-disk.sh build TamXOs && cp /in/tamxos-stick.img /data/stick.img && touch /data/stick && rm -f /in/tamxos-stick.img"
    Check ($disk -match "make-disk: built") "the helper built a Debian disk with GRUB, an ext4 up to the swap, and swap" $disk
    $sumsBefore = Helper "/make-disk.sh sums"
    Check (($sumsBefore -split "`n" | Select-String "^[0-9a-f]{64} ").Count -eq 3) "the checksums of sector 0, GRUB and the swap are taken" $sumsBefore
    $fsck = Helper "/make-disk.sh fsck"
    Check ($LASTEXITCODE -eq 0 -and $fsck -match "debian: \d+/\d+ files") "e2fsck finds the new ext4 clean" $fsck
    $files = Helper "/make-disk.sh files save"
    Check ($files -match "make-disk: \d+ files saved") "the checksum of every file in p1 is kept" $files

    # 4: the boot from the stick, parts without a gap, ext4 info and a shrink that only plans.
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "kernel: root disk ub0 \(.*boot disk\)") "TamXOs booted from the stick" (Lines $log "root disk|booted|SELFTEST")
    $parts = Remote "parts"
    Check ($parts -match "(?m)^sd0 ahci 4096 MiB mbr signature 1a2b3c4d") "parts lists sd0 as an MBR disk" $parts
    Check ($parts -match "(?m)^  sd0p1 2048-7864319 3839 MiB linux active ext4 label `"debian`"") "parts shows Debian's ext4 root up to the swap" $parts
    Check ($parts -match "(?m)^  sd0p5 7866368-8388607 255 MiB swap swap") "parts shows the swap in the extended partition" $parts
    Check ($parts -notmatch "(?m)^  free \d+-\d+ .*\r?\n  free primary slots") "parts shows no gap on sd0" $parts
    $info = Remote "ext4 info sd0p1"
    Check ($info -match "(?m)^  check: every checksum matches and every block has one owner" -and $info -match "(?m)^  shrink: possible") "ext4 info checks sd0p1 and finds it shrinkable" $info
    Check ($info -match "(?m)^  features: .*metadata_csum" -and $info -match "(?m)^  smallest size: \d+ MiB, in steps of 2048 MiB") "ext4 info lists the features and the smallest size" $info
    $dry = Remote "shrink sd0p1 2048M"
    Check ($dry -match "shrink: sd0p1 from 3839 MiB to 2048 MiB" -and $dry -match "nothing written") "shrink without the name only plans" $dry
    $wrong = Remote "shrink sd0p1 2048M sd0p2"
    Check ($wrong -match "nothing written; the last word must be sd0p1") "shrink refuses a wrong name" $wrong

    # 5: a shrink stopped in the middle of its rewrite, the warning at the next boot, and the undo.
    $stop = Remote "write /var/shrink/stop-after 3"
    Check ($stop -match "wrote 1 bytes") "the stop file for the test is on the stick" $stop
    $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
    $ErrorActionPreference = "Continue"
    $hang = (& ssh @sshOptions -o ServerAliveInterval=5 -o ServerAliveCountMax=3 $target "shrink sd0p1 2048M sd0p1" 2>&1 | Out-String)
    $ErrorActionPreference = "Stop"
    $stopped = Server "docker logs --since $since $Container 2>&1"
    Check ($stopped -match "shrink: stopped for the test") "the shrink stopped after three batches" ((Lines $stopped "shrink") + "`n" + $hang)
    Server "docker kill $Container" | Out-Null
    Helper "touch /data/stick" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "shrink: unfinished on sd0p1, run shrink undo sd0p1") "the next boot names the unfinished shrink" (Lines $log "shrink|root disk")
    $refused = Remote "shrink sd0p1 2048M sd0p1"
    Check ($refused -match "shrink: unfinished on sd0p1, run shrink undo sd0p1") "shrink refuses the disk until the undo" $refused
    $refused = Remote "install-part sd0 rest"
    Check ($refused -match "install-part: unfinished shrink on sd0p1") "install-part refuses the disk until the undo" $refused
    $undo = Remote "shrink undo sd0p1"
    Check ($undo -match "shrink: sd0p1 is back as it was before the shrink") "shrink undo puts sd0p1 back" $undo
    $again = Remote "shrink undo sd0p1"
    Check ($again -match "already undone") "a second undo finds nothing to do" $again
    Server "docker stop $Container" | Out-Null
    $fsck = Helper "/make-disk.sh fsck"
    Check ($LASTEXITCODE -eq 0 -and $fsck -match "debian: \d+/\d+ files") "e2fsck finds the undone ext4 clean" $fsck
    $files = Helper "/make-disk.sh files check"
    Check ($files -match "files unchanged") "every file of the undone ext4 is unchanged" $files
    $sumsUndone = Helper "/make-disk.sh sums"
    Check ($sumsUndone.Trim() -eq $sumsBefore.Trim()) "sector 0, GRUB and the swap are unchanged after the undo" "before:`n$sumsBefore`nafter:`n$sumsUndone"

    # 6: the shrink to 2 GiB, the new gap, and Linux's view of the result.
    Helper "touch /data/stick" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -notmatch "shrink: unfinished") "no unfinished shrink is left" (Lines $log "shrink")
    $shrunk = Remote "shrink sd0p1 2048M sd0p1"
    Check ($shrunk -match "shrink: sd0p1 is now 2048 MiB and checks out") "shrink makes sd0p1 2048 MiB" $shrunk
    Check ($shrunk -match "shrink: copying 100 %" -and $shrunk -match "rewriting the metadata") "shrink copied and rewrote" $shrunk
    $parts = Remote "parts"
    Check ($parts -match "(?m)^  sd0p1 2048-4196351 2048 MiB linux active ext4 label `"debian`"") "parts shows the smaller sd0p1" $parts
    Check ($parts -match "(?m)^  free 4196352-7864319 1791 MiB") "parts shows the new gap" $parts
    $info = Remote "ext4 info sd0p1"
    Check ($info -match "(?m)^  check: every checksum matches") "ext4 info checks the shrunk sd0p1" $info
    Server "docker stop $Container" | Out-Null
    $fsck = Helper "/make-disk.sh fsck"
    Check ($LASTEXITCODE -eq 0 -and $fsck -match "debian: \d+/\d+ files .*, \d+/524288 blocks") "e2fsck finds the shrunk ext4 clean with 524288 blocks" $fsck
    $files = Helper "/make-disk.sh files check"
    Check ($files -match "files unchanged") "every file of the shrunk ext4 is unchanged" $files
    $sumsShrunk = Helper "/make-disk.sh sums"
    $keep = { param($t) (($t -split "`n") | Where-Object { $_ -notmatch " entry1$" }) -join "`n" }
    Check ((& $keep $sumsShrunk).Trim() -eq (& $keep $sumsBefore).Trim()) "sector 0 apart from entry 1, GRUB and the swap are unchanged" "before:`n$sumsBefore`nafter:`n$sumsShrunk"
    $entry1 = (($sumsShrunk -split "`n") | Where-Object { $_ -match " entry1$" } | Out-String).Trim()
    Check ($entry1 -match "^8020210083\w{6}00080000(\w{8}) entry1$" -and $Matches[1] -eq "00004000") "entry 1 keeps its start and counts 4194304 sectors" $entry1
    $sumsBefore = $sumsShrunk

    # 7: install-part into the new gap.
    Helper "touch /data/stick" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    $dry = Remote "install-part sd0 rest"
    Check ($dry -match "new partition sd0p3 \(slot 3, type 0x7f\) at sectors 4196352-7864319" -and $dry -match "nothing written") "install-part without the name only plans" $dry
    # Since M52b an install from a stick needs its owner; tam keeps the tests' key login.
    $owner = Remote "install-user tam $(Get-PasswordHash (New-Guid).ToString()) ssh"
    Check ($owner -match "install-user: tam owns the next install") "install-user names tam as the owner" $owner
    $done = Remote "install-part sd0 rest sd0p3"
    Check ($done -match "sd0p3 holds TamXOs" -and $done -match "set root=\(hd0,msdos3\)" -and $done -match "chainloader \+1") "install-part wrote the partition and printed the GRUB entry" $done
    $again = Remote "install-part sd0 rest sd0p3"
    Check ($again -match "no free gap|no free primary") "a second install-part finds no room" $again

    # 8: nothing outside the new partition and its entry changed.
    Server "docker stop $Container" | Out-Null
    $sumsAfter = Helper "/make-disk.sh sums"
    Check ($sumsAfter.Trim() -eq $sumsBefore.Trim()) "sector 0 apart from entry 3, GRUB, entry 1 and the swap are unchanged" "before:`n$sumsBefore`nafter:`n$sumsAfter"
    $files = Helper "/make-disk.sh files check"
    Check ($files -match "files unchanged") "install-part left every file of sd0p1 unchanged" $files

    # 9: SeaBIOS boots the disk, GRUB starts TamXOs from sd0p3.
    Helper "rm -f /data/stick.img && echo bios > /data/firmware && echo sata > /data/boot-from" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "run-qemu: one-shot firmware bios") "the start uses SeaBIOS" (Lines $log "run-qemu")
    Check ($log -match "grub: starting TamXOs") "GRUB started its TamXOs entry from the shrunk ext4" (Lines $log "grub|stage2")
    Check ($log -match "stage2: boot partition") "stage 2 knows it came from a partition" (Lines $log "stage2")
    Check ($log -match "kernel: root disk sd0 partition 3 \(ahci, sectors 4196352\+3667968, boot partition\)") "the root is sd0p3" (Lines $log "root disk")
    Check ($log -match "kernel: file system formatted") "the first boot formatted the TamFS part" (Lines $log "file system")
    Check ($log -match "SELFTEST OK") "every selftest passed" (Lines $log "SELFTEST|FAIL")
    Check ($log -match "gpt: none, legacy layout" -and (Lines $log "gpt:").Trim() -eq "gpt: none, legacy layout") "the partition keeps the legacy layout without a GPT" (Lines $log "gpt:")
    $parts = Remote "parts"
    Check ($parts -match "(?m)^  sd0p3 4196352-7864319 1791 MiB tamxos root tamxos") "parts shows sd0p3 as the root" $parts
    Start-Sleep -Seconds 12
    $bootlog = Remote "cat /var/log/BOOTLOG.TXT"
    Check ($bootlog -match "root disk sd0 partition 3") "the boot log is in /var/log/BOOTLOG.TXT" (($bootlog -split "`n" | Select-Object -First 5) -join "`n")

    # 10: still nothing changed outside the partition, and GRUB's other entry starts Debian's kernel from the shrunk ext4.
    Server "docker stop $Container" | Out-Null
    $sumsBooted = Helper "/make-disk.sh sums"
    Check ($sumsBooted.Trim() -eq $sumsBefore.Trim()) "running TamXOs from sd0p3 changed nothing outside it" "before:`n$sumsBefore`nafter:`n$sumsBooted"
    $fsck = Helper "/make-disk.sh fsck"
    Check ($LASTEXITCODE -eq 0 -and $fsck -match "debian: \d+/\d+ files") "e2fsck still finds Debian's ext4 clean" $fsck
    $changed = Helper "/make-disk.sh default Debian && echo bios > /data/firmware && echo sata > /data/boot-from"
    Check ($changed -match "make-disk: default Debian") "GRUB's default is Debian" $changed
    $log = Start-Wait "Linux version"
    Check ($log -match "grub: starting Debian" -and $log -match "Linux version") "GRUB still starts Debian's kernel" (Lines $log "grub|Linux version")
}

# The UEFI PC: a GPT disk with a FAT32 ESP and GRUB for UEFI, shrunk and filled from the stick under OVMF; the firmware's boot entry and GRUB then start TamXOs from the shared ESP.
function Test-Uefi {
    # 3: the PC's disk as sd0 and the stick, with the container stopped while the files change; the firmware's variables are kept for the end.
    Server "docker stop $Container" | Out-Null
    $disk = Helper "cp /data/ovmf-vars.fd /data/ovmf-vars.saved && /make-disk.sh build-gpt TamXOs && cp /in/tamxos-stick.img /data/stick.img && touch /data/stick && rm -f /in/tamxos-stick.img"
    Check ($disk -match "make-disk: built gpt") "the helper built a GPT disk with an ESP holding GRUB for UEFI, an ext4 root and swap" $disk
    $sumsBefore = Helper "/make-disk.sh sums"
    Check (($sumsBefore -split "`n" | Select-String "^[0-9a-f]{64} ").Count -eq 3) "the checksums of sector 0, the ESP's files and the swap are taken" $sumsBefore
    $fsck = Helper "/make-disk.sh fsck"
    Check ($LASTEXITCODE -eq 0 -and $fsck -match "debian: \d+/\d+ files") "e2fsck finds the new ext4 clean" $fsck
    $files = Helper "/make-disk.sh files save"
    Check ($files -match "make-disk: \d+ files saved") "the checksum of every file in p2 is kept" $files
    $loader = Helper "/make-disk.sh stick-loader"
    Check ($loader -match "(?m)^([0-9a-f]{64}) loader") "the checksum of the stick's loader is taken" $loader
    $loaderSum = $Matches[1]

    # 4: the boot from the stick under OVMF, parts without a gap and ext4 info.
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "kernel: root disk ub0 \(.*boot disk\)") "TamXOs booted from the stick" (Lines $log "root disk|booted|SELFTEST")
    Check ($log -match "kernel: uefi runtime services at ") "TamXOs found the UEFI runtime services" (Lines $log "uefi|firmware")
    $parts = Remote "parts"
    Check ($parts -match "(?m)^sd0 ahci 4096 MiB gpt disk 5c0a1b2d-3e4f-4a5b-8c6d-7e8f9a0b1c2d") "parts lists sd0 as a GPT disk" $parts
    Check ($parts -match "(?m)^  sd0p1 2048-526335 256 MiB esp vfat serial 1a2b-3c4d") "parts shows the ESP with its serial" $parts
    Check ($parts -match "(?m)^  sd0p2 526336-7864319 3583 MiB linux ext4 label `"debian`" uuid 0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0") "parts shows Debian's ext4 root" $parts
    Check ($parts -match "(?m)^  sd0p3 7864320-8386559 255 MiB swap swap") "parts shows the swap" $parts
    $info = Remote "ext4 info sd0p2"
    Check ($info -match "(?m)^  check: every checksum matches and every block has one owner" -and $info -match "(?m)^  shrink: possible") "ext4 info checks sd0p2 and finds it shrinkable" $info
    $none = Remote "install-part sd0 rest"
    Check ($none -match "install-part: no free gap of that size") "install-part finds no gap before the shrink" $none

    # 5: the shrink of the GPT partition to 2 GiB, and Linux's view of the result.
    $shrunk = Remote "shrink sd0p2 2048M sd0p2"
    Check ($shrunk -match "shrink: sd0p2 is now 2048 MiB and checks out") "shrink makes sd0p2 2048 MiB" $shrunk
    $parts = Remote "parts"
    Check ($parts -match "(?m)^  sd0p2 526336-4720639 2048 MiB linux ext4") "parts shows the smaller sd0p2" $parts
    Check ($parts -match "(?m)^  free 4720640-7864319 1535 MiB") "parts shows the new gap" $parts
    Server "docker stop $Container" | Out-Null
    $fsck = Helper "/make-disk.sh fsck"
    Check ($LASTEXITCODE -eq 0 -and $fsck -match "debian: \d+/\d+ files .*, \d+/524288 blocks") "e2fsck finds the shrunk ext4 clean with 524288 blocks" $fsck
    $files = Helper "/make-disk.sh files check"
    Check ($files -match "files unchanged") "every file of the shrunk ext4 is unchanged" $files
    $sums = Helper "/make-disk.sh sums"
    Check ($sums.Trim() -eq $sumsBefore.Trim()) "sector 0, the ESP's files and the swap are unchanged" "before:`n$sumsBefore`nafter:`n$sums"
    $gpt = Helper "/make-disk.sh gpt"
    Check ($gpt -match "No problems found" -and $gpt -match "(?m)^\s+2\s+526336\s+4720639\s") "both GPT copies are sound and end sd0p2 at 4720639" $gpt

    # 6: install-part on the GPT disk: the loader on the ESP, the partition in the gap, the firmware's boot entry.
    Helper "touch /data/stick" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    $dry = Remote "install-part sd0 rest"
    Check ($dry -match "new partition sd0p4 \(GPT entry 4, TamFS\) at sectors 4720640-7864319, 1535 MiB" -and $dry -match "TAMXOS.EFI on sd0p1" -and $dry -match "nothing written") "install-part without the name only plans" $dry
    $owner = Remote "install-user tam $(Get-PasswordHash (New-Guid).ToString()) ssh"
    Check ($owner -match "install-user: tam owns the next install") "install-user names tam as the owner" $owner
    $done = Remote "install-part sd0 rest sd0p4"
    Check ($done -match "install-part: sd0p4 holds TamXOs and sd0p1 its loader") "install-part wrote the partition and the loader" $done
    $entry = ""
    if ($done -match "firmware boot entry Boot([0-9A-F]{4}) `"TamXOs`" is in BootOrder") { $entry = $Matches[1] }
    Check ($entry -ne "") "install-part added a firmware boot entry" $done
    Check ($done -match "search --no-floppy --fs-uuid --set=root 1A2B-3C4D" -and $done -match "chainloader /EFI/TamXOs/TAMXOS.EFI") "install-part printed the entry for a UEFI GRUB" $done
    $list = Remote "bootnext"
    Check ($list -match "(?m)^Boot$entry \* TamXOs" -and $list -match "(?m)^BootOrder:.* $entry") "bootnext lists the entry and BootOrder holds it" $list
    $next = Remote "bootnext $entry"
    Check ($next -match "bootnext: the next start boots Boot$entry once") "bootnext sets BootNext" $next
    $again = Remote "install-part sd0 rest sd0p4"
    Check ($again -match "already holds a TamFS partition") "a second install-part finds TamFS there" $again

    # 7: on the disk only the new entry, the partition and EFI/TamXOs changed; the variables hold the entry and BootNext.
    Server "docker stop $Container" | Out-Null
    $sums = Helper "/make-disk.sh sums"
    Check ($sums.Trim() -eq $sumsBefore.Trim()) "sector 0, the ESP's other files and the swap are unchanged" "before:`n$sumsBefore`nafter:`n$sums"
    $gpt = Helper "/make-disk.sh gpt"
    Check ($gpt -match "No problems found" -and $gpt -match "(?m)^\s+4\s+4720640\s+7864319\s.*TamXOs") "both GPT copies are sound and hold sd0p4" $gpt
    $esp = Helper "/make-disk.sh esp"
    Check ($esp -match "make-disk: esp clean" -and $esp -match "(?m)^$loaderSum loader") "the ESP is clean and holds the stick's loader in EFI/TamXOs" $esp
    $vars = Helper "/make-disk.sh vars"
    Check ($vars -match "Boot$entry\s+: boot entry: title=`"TamXOs`" devpath=Partition\(nr=1\)/FilePath\(\\EFI\\TamXOs\\TAMXOS\.EFI\)" -and $vars -match "(?m)^BootNext\s+: boot order: $entry") "the firmware's variables hold the entry and BootNext" $vars
    $files = Helper "/make-disk.sh files check"
    Check ($files -match "files unchanged") "install-part left every file of sd0p2 unchanged" $files

    # 8: without the stick, BootNext starts TamXOs from the shared ESP.
    Helper "rm -f /data/stick.img" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "kernel: root disk sd0 \(ahci, 8388608 sectors, boot disk\)") "the firmware's entry started TamXOs with sd0 as the root" (Lines $log "root disk|run-qemu")
    Check ($log -match "TamXOs boot menu" -and $log -match "2  Debian" -and $log -match "TamXOs starts in 5 s") "the loader found Debian's GRUB on the ESP and counted down to TamXOs" (Lines $log "boot menu|Debian|starts in")
    Check ($log -match "gpt: tamfs 4720640-7864319, esp 2048-526335, shared") "TamXOs uses its partition and the shared ESP" (Lines $log "gpt:")
    Check ($log -match "kernel: file system formatted") "the first boot formatted sd0p4" (Lines $log "file system")
    Check ($log -match "esp: shared, TamXOs writes only below /boot/EFI/TamXOs") "the ESP is mounted as shared" (Lines $log "esp:")
    Check ($log -match "SELFTEST OK") "every selftest passed" (Lines $log "SELFTEST|FAIL")
    $denied = Remote "write /boot/EFI/debian/test.txt hello"
    Check ($denied -match "permission denied") "the shared ESP refuses a write outside EFI/TamXOs" $denied
    Start-Sleep -Seconds 12
    $bootlog = Remote "cat /boot/EFI/TamXOs/BOOTLOG.TXT"
    Check ($bootlog -match "root disk sd0") "the boot log is in /boot/EFI/TamXOs/BOOTLOG.TXT" (($bootlog -split "`n" | Select-Object -First 5) -join "`n")

    # 9: still nothing changed outside TamXOs's places, and GRUB starts TamXOs and Debian.
    Server "docker stop $Container" | Out-Null
    $sums = Helper "/make-disk.sh sums"
    Check ($sums.Trim() -eq $sumsBefore.Trim()) "running TamXOs from sd0 changed nothing outside its places" "before:`n$sumsBefore`nafter:`n$sums"
    $fsck = Helper "/make-disk.sh fsck"
    Check ($LASTEXITCODE -eq 0 -and $fsck -match "debian: \d+/\d+ files") "e2fsck still finds Debian's ext4 clean" $fsck
    $esp = Helper "/make-disk.sh esp"
    Check ($esp -match "make-disk: esp clean" -and $esp -match "BOOTLOG.TXT") "the ESP is clean with the boot log beside the loader" $esp
    Helper "echo sata > /data/boot-from" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "grub: starting TamXOs") "GRUB for UEFI started its TamXOs entry" (Lines $log "grub|run-qemu")
    Server "docker stop $Container" | Out-Null
    Helper "echo sata > /data/boot-from" | Out-Null
    $menu = Start-Wait-Key "TamXOs \S+ booted" "2"
    $log = $menu.Log
    $grubs = ([regex]::Matches($log, "grub: starting TamXOs")).Count
    Check ($menu.Pressed -match "MENU-KEY" -and $grubs -ge 2 -and ([regex]::Matches($log, "TamXOs boot menu")).Count -ge 2) "the boot menu started Debian's GRUB on key 2, whose TamXOs entry came back to the menu" ($menu.Pressed + "`n" + (Lines $log "grub|boot menu|Debian"))
    Check ($log -match "kernel: root disk sd0 \(ahci, 8388608 sectors, boot disk\)") "TamXOs booted after the menu's detour through GRUB" (Lines $log "root disk")
    Check ($log -match "kernel: root disk sd0 \(ahci, 8388608 sectors, boot disk\)" -and $log -match "kernel: file system mounted") "the chainloaded loader found its root on sd0" (Lines $log "root disk|file system")
    Server "docker stop $Container" | Out-Null
    $changed = Helper "/make-disk.sh default Debian && echo sata > /data/boot-from"
    Check ($changed -match "make-disk: default Debian") "GRUB's default is Debian" $changed
    $log = Start-Wait "Linux version"
    Check ($log -match "grub: starting Debian" -and $log -match "Linux version") "GRUB for UEFI still starts Debian's kernel" (Lines $log "grub|Linux version")
}

try {
    # 1: the helper image, built on the server from docker/dualboot.
    Server "rm -rf /tmp/tamxos-dualboot && mkdir -p /tmp/tamxos-dualboot" | Out-Null
    & scp -q (Join-Path $root "docker\dualboot\Dockerfile") (Join-Path $root "docker\dualboot\make-disk.sh") (Join-Path $root "docker\dualboot\make-fixture.sh") (Join-Path $root "docker\dualboot\make-ntfs-fixture.sh") (Join-Path $root "docker\dualboot\make-exfat-fixture.sh") "${RemoteAlias}:/tmp/tamxos-dualboot/"
    $built = Server "sed -i 's/\r$//' /tmp/tamxos-dualboot/make-disk.sh /tmp/tamxos-dualboot/make-fixture.sh && docker build -q -t $helper /tmp/tamxos-dualboot && echo BUILT"
    Check ($built -match "BUILT") "the helper image is built" $built

    # 2: the stick image from the seed, written into a file of a 4 GB stick's size.
    $seed = Join-Path $root "seed\target\release\tamxlc.exe"
    Push-Location $root
    $made = (& $seed stick tamxos.toml 2>&1 | Out-String)
    Pop-Location
    $image = Join-Path $root "build\tamxos-stick.img"
    Check ((Test-Path $image) -and $LASTEXITCODE -eq 0) "the seed wrote the stick image" $made
    $tmp = [System.IO.Path]::GetTempPath()
    $stickFile = Join-Path $tmp "tamxos-stick.img"
    $written = (& pwsh -NoProfile -File (Join-Path $PSScriptRoot "write-stick.ps1") -Image $image -TargetFile $stickFile -TargetMiB 3800 2>&1 | Out-String)
    Check ($LASTEXITCODE -eq 0) "write-stick.ps1 wrote the image into a 3800 MiB file" $written
    $pack = Join-Path $tmp "tamxos-stick.tgz"
    # Windows' own tar, since a GNU tar earlier in PATH takes "C:" for a remote host.
    & (Join-Path $env:SystemRoot "System32\tar.exe") -czf $pack -C $tmp "tamxos-stick.img"
    & scp -q $pack "${RemoteAlias}:/tmp/tamxos-stick.tgz"
    Remove-Item $pack, $stickFile -ErrorAction SilentlyContinue
    $unpacked = Server "cd /tmp && rm -f tamxos-stick.img && tar -xzf tamxos-stick.tgz && rm -f tamxos-stick.tgz && echo UNPACKED"
    Check ($unpacked -match "UNPACKED") "the stick image is on the server" $unpacked

    if ($Uefi) { Test-Uefi } else { Test-Mbr }
} catch {
    Check $false "dualboot test stopped: $($_.Exception.Message)" ""
} finally {
    # The end: the test disk is removed, so the next start makes a blank one, the firmware's variables are as before, and the instance boots normally again.
    Server "docker stop $Container" | Out-Null
    Helper "rm -f /data/sata.img /data/stick.img /data/stick /data/firmware /data/boot-from /data/files.sha /data/disk-layout; if [ -f /data/ovmf-vars.saved ]; then mv /data/ovmf-vars.saved /data/ovmf-vars.fd; fi" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "kernel: root disk vd0 \(.*boot disk\)" -and $log -match "SELFTEST OK") "the next start boots normally from vd0" (Lines $log "root disk|SELFTEST")
}

if ($failures -gt 0) {
    Write-Output "dualboot test: $failures failure(s)"
    exit 1
}
if ($Uefi) {
    Write-Output "OK: TamXOs shrinks Debian's ext4 on a GPT disk, installs next to it with its loader on the shared ESP, starts through the firmware's entry and through GRUB, and leaves Debian intact"
} else {
    Write-Output "OK: TamXOs shrinks Debian's ext4, undoes an interrupted shrink, installs into the gap, boots from it through GRUB and leaves Debian intact"
}
