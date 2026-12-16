# Checks handing devices to a guest (M62) over SSH on the nested machine: one start with QEMU's Intel IOMMU and a second network card, an e1000e on a user network of its own; the e1000e goes to a Linux guest, whose own driver gets a lease and fetches a file through it while the IOMMU translates its DMA, and comes back free when the guest ends; then the NVMe disk leaves TamXOs for a guest that formats it and writes a marker, comes back to disks, and a second guest finds the marker; since 0.50.0 QEMU's VGA goes to two guests one after the other with TamXOs' screen released into RAM once, and a start through SeaBIOS hands the e1000e over with its expansion ROM, which the guest reads from its shadow; the plain start afterwards has no IOMMU and still runs a guest.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 150,
    [int]$GuestSeconds = 60,
    [int]$AnswerSeconds = 15,
    [int]$DiskSeconds = 60,
    [int]$NetSeconds = 60,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
. (Join-Path $PSScriptRoot "sendtree.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
    if (-not $PSBoundParameters.ContainsKey("Container")) { $Container = "tamxos-next" }
} else {
    throw "pass-test runs on tamxos-next only; use -Instance next or leave it out"
}
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$root = Split-Path -Parent $PSScriptRoot
$identity = Get-SiteKey
$commonOptions = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $commonOptions
# scp takes the port as -P, since its -p keeps the times.
$scpOptions = @("-O", "-q", "-P", "$Port") + $commonOptions
$target = "$User@$ServerHost"
$failures = 0
$console = ""
$diskMade = $false

function Check([bool]$ok, [string]$what, [string]$detail) {
    if ($ok) {
        Write-Host "OK: $what"
    } else {
        Write-Host "FAIL: $what"
        if ($detail -ne "") { Write-Host $detail }
        $script:failures++
    }
}

# Retries on an empty answer, since a connection right after another or during the boot may be dropped.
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

# Runs a command that prints nothing on success, such as vm send, once.
function Remote-Quiet([string]$command) {
    $ErrorActionPreference = "Continue"
    return (& ssh @sshOptions $target $command 2>&1 | Out-String)
}

# Runs a command on the home server itself.
function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return ((& ssh $RemoteAlias $command 2>&1) -join "`n")
}

# The last n lines of a text.
function Tail-Lines([string]$text, [int]$n) {
    $lines = $text -split "`r?`n"
    if ($lines.Count -le $n) { return ($lines -join "`n") }
    return ($lines[($lines.Count - $n)..($lines.Count - 1)] -join "`n")
}

# The lines of a text that match a pattern.
function Lines-Of([string]$text, [string]$pattern) {
    return (($text -split "`r?`n" | Select-String $pattern) -join "`n")
}

# Restarts the container, with the one-shot IOMMU and second network card when asked, and returns the log of that boot once it booted.
function Restart-Boot([bool]$pass, [string]$firmware = "") {
    if ($pass) { Server "docker exec $Container sh -c 'touch /data/iommu /data/passnic'" | Out-Null }
    if ($firmware -ne "") { Server "docker exec $Container sh -c 'echo $firmware > /data/firmware'" | Out-Null }
    $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
    Server "docker restart $Container" | Out-Null
    $deadline = (Get-Date).AddSeconds($BootSeconds)
    $log = ""
    do {
        Start-Sleep -Seconds 3
        $log = Server "docker logs --since $since $Container 2>&1"
    } while ($log -notmatch "TamXOs \S+ booted" -and (Get-Date) -lt $deadline)
    Start-Sleep -Seconds 3
    return $log
}

# The busybox prompt; ash asks for the cursor with ESC [6n right after it.
$prompt = '~ # (\x1b\[6n)?'

# True when the guest's console ends with the busybox prompt.
function At-Prompt([string]$text) {
    return ($text -match "$prompt\s*`$")
}

# Where the guest's console echoed the line typed at its prompt last, -1 when nowhere, and how often it did.
function Echo-At([string]$text, [string]$line) {
    $ms = [regex]::Matches($text, $prompt + [regex]::Escape($line))
    if ($ms.Count -eq 0) { return @{ At = -1; Count = 0 } }
    return @{ At = $ms[$ms.Count - 1].Index; Count = $ms.Count }
}

# Polls vm output of guest id until it matches the pattern and ends at the prompt, or the seconds pass; returns the console.
function Wait-Console([string]$id, [string]$pattern, [int]$seconds) {
    $out = ""
    $deadline = (Get-Date).AddSeconds($seconds)
    do {
        $out = Remote "vm output $id 65536"
        if ($out -match $pattern -and (At-Prompt $out)) { return $out }
        Start-Sleep -Seconds 1
    } while ((Get-Date) -lt $deadline)
    return $out
}

# Types a line into guest id with vm send and returns the console once the line's answer and a new prompt came, or the seconds (AnswerSeconds by default) passed; a line of 72 columns or more is refused, since ash wraps the line after its prompt of 4 columns at 76 while it echoes it.
function Send-Line([string]$id, [string]$line, [string]$answer, [int]$seconds = 0) {
    if ($line.Length -ge 72) {
        Check $false "the line ""$line"" stays below 76 columns with the prompt" ""
        return ""
    }
    if ($seconds -le 0) { $seconds = $AnswerSeconds }
    $before = Remote "vm output $id 65536"
    $count = (Echo-At $before $line).Count
    $said = Remote-Quiet "vm send $id $line"
    $noise = ($said -split "`n" | Where-Object { $_.Trim() -ne "" -and $_ -notmatch "^TamXOs shell" -and $_ -notmatch "^tamxos:" }) -join "`n"
    if ($noise -ne "") { Write-Host "note: vm send $id answered: $noise" }
    $out = ""
    $deadline = (Get-Date).AddSeconds($seconds)
    do {
        Start-Sleep -Seconds 1
        $out = Remote "vm output $id 65536"
        $echo = Echo-At $out $line
        if ($echo.Count -gt $count) {
            $tail = $out.Substring($echo.At)
            if ($tail -match $answer -and (At-Prompt $tail)) { return $tail }
        }
    } while ((Get-Date) -lt $deadline)
    $echo = Echo-At $out $line
    if ($echo.At -ge 0) { return $out.Substring($echo.At) }
    return (Tail-Lines $out 20)
}

# Starts vm start linux 256 with the device and waits for the prompt; returns the guest's id, "" when it did not start.
function Start-Guest([string]$bdf, [string]$what) {
    $out = Remote "vm start linux 256 pci $bdf"
    Check ($out -match "started (\d+) vm linux") "vm start linux 256 pci $bdf starts a guest with $what" $out
    if ($out -notmatch "started (\d+) vm linux") { return "" }
    $id = $Matches[1]
    $script:console = Wait-Console $id "TamXOs guest ready" $GuestSeconds
    Check ($script:console -match "TamXOs guest ready" -and (At-Prompt $script:console)) "the guest $id with $what reaches the busybox prompt" (Tail-Lines $script:console 20)
    Check ($script:console -notmatch "Oops" -and $script:console -notmatch "(?i)panic(?![=_])") "the console of guest $id names no Oops and no panic" ""
    return $id
}

# Stops guest id and waits until pci names the device with the owner wanted; returns the last pci listing.
function Stop-Guest([string]$id, [string]$device, [string]$owner) {
    $script:console = Remote "vm output $id 65536"
    $stop = Remote "vm stop $id"
    Check ($stop -match "stopped $id") "vm stop $id ends the guest" $stop
    $pci = ""
    $deadline = (Get-Date).AddSeconds(15)
    do {
        $pci = Remote "pci"
        if ($pci -match "(?m)^[0-9a-f]{2}:[0-9a-f]{2}\.[0-7] $device .*\b$owner\s*$") { break }
        Start-Sleep -Seconds 1
    } while ((Get-Date) -lt $deadline)
    return $pci
}

# The bus:dev.fn of the PCI device with these ids whose line ends with the owner, "" when none.
function Bdf-Of([string]$pci, [string]$device, [string]$owner) {
    if ($pci -match "(?m)^([0-9a-f]{2}:[0-9a-f]{2}\.[0-7]) $device .*\b$owner\s*$") { return $Matches[1] }
    return ""
}

# The number of devices the IOMMU keeps in pass-through, -1 when iommu does not say.
function Host-Devices([string]$iommu) {
    if ($iommu -match "host pass-through (\d+) devices") { return [int]$Matches[1] }
    return -1
}

# The size in sectors of nvme0 that disks lists, "" when it lists none.
function Nvme-Sectors([string]$disks) {
    if ($disks -match "(?m)^nvme0 nvme (\d+) sectors") { return $Matches[1] }
    return ""
}

# Ends the run with the last lines of the guest's console when a check failed; removes the disk image the run made.
function Finish {
    if ($script:diskMade) { $null = Remote-Quiet "rm /vm/linux/disk" }
    if ($script:failures -gt 0) {
        if ($script:console -ne "") {
            Write-Output "--- the last 40 lines of the guest's console ---"
            Write-Output (Tail-Lines $script:console 40)
        }
        Write-Output "FAIL: $($script:failures) check(s) failed"
        exit 1
    }
    Write-Output "OK: a network card and the NVMe disk went to a guest and came back on $Container"
    exit 0
}

# 1: the guest's files: the helper is built on the server from this tree's docker/guest, writes kernel, initrd and cmdline into /tmp/tamxos-guest, and they reach /vm/linux/ on TamXOs through this machine with a fresh disk image of 64 MiB.
$helper = "tamxos-guest:local"
$null = Server "mkdir -p /tmp/tamxos-guest-build"
& scp -q (Join-Path $root "docker\guest\Dockerfile") (Join-Path $root "docker\guest\make-guest.sh") (Join-Path $root "docker\guest\tamxd.c") "${RemoteAlias}:/tmp/tamxos-guest-build/"
$built = Server "sed -i 's/\r$//' /tmp/tamxos-guest-build/make-guest.sh && docker build -q -t $helper /tmp/tamxos-guest-build && echo BUILT"
Check ($built -match "BUILT") "the helper $helper is built on the server" $built
$made = Server "docker run --rm -v /tmp/tamxos-guest:/out $helper /make-guest.sh"
Check ($made -match "make-guest: vmlinuz-\S+ \d+ bytes, initrd \d+ bytes") "make-guest writes the kernel, the initrd and the command line ($(Tail-Lines $made.Trim() 1))" $made
Check ($made -match "modules .*\be1000e\b" -and $made -match "modules .*\bnvme_core\b.*\bnvme\b" -and $made -match "modules .*\bsnd_hda_intel\b") "the initramfs holds e1000e, nvme_core, nvme and snd_hda_intel" $made
$local = Join-Path $env:TEMP "tamxos-guest"
New-Item -ItemType Directory -Force $local | Out-Null
foreach ($name in "kernel", "initrd", "cmdline") {
    Remove-Item -Force (Join-Path $local $name) -ErrorAction SilentlyContinue
    & scp -q "${RemoteAlias}:/tmp/tamxos-guest/$name" (Join-Path $local $name)
}
$kernelFile = Join-Path $local "kernel"
$initrdFile = Join-Path $local "initrd"
Check ((Test-Path $kernelFile) -and (Get-Item $kernelFile).Length -gt 1MB -and (Test-Path $initrdFile)) "the three files reached this machine" ""
if ($failures -gt 0) { Finish }
$null = Remote "mkdir vm"
$null = Remote "mkdir vm/linux"
$ErrorActionPreference = "Continue"
$sentGuest = Send-Changed @($kernelFile, $initrdFile, (Join-Path $local "cmdline")) "vm/linux" $scpOptions $target
$upload = "sent $sentGuest of the three files, the others were there already"
$ErrorActionPreference = "Stop"
$listing = Remote "ls /vm/linux"
Check ($sentGuest -ge 0 -and $listing -match "kernel" -and $listing -match "initrd" -and $listing -match "cmdline") "kernel, initrd and cmdline lie in /vm/linux" "$upload`n$listing"
$null = Remote-Quiet "rm /vm/linux/disk"
$out = Remote "vm disk linux 64"
$diskMade = ($out -match "disk /vm/linux/disk: 64 MiB")
Check $diskMade "vm disk linux 64 makes /vm/linux/disk" $out
if ($failures -gt 0) { Finish }

$restarted = $false
try {
    # 2: a start with QEMU's Intel IOMMU and the second network card: both one-shot files taken, the unit read and its tables built.
    $log = Restart-Boot $true
    $restarted = $true
    Check ($log -match "TamXOs \S+ booted") "TamXOs booted with the IOMMU and the second card" (Tail-Lines $log 20)
    Check ($log -match "run-qemu: one-shot intel iommu") "QEMU started with the Intel IOMMU" (Lines-Of $log "run-qemu:")
    Check ($log -match "run-qemu: one-shot second network card e1000e") "QEMU started with the second network card e1000e" (Lines-Of $log "run-qemu:")
    Check ($log -match "SELFTEST OK") "every selftest passed" (Lines-Of $log "SELFTEST|FAIL")
    Check ($log -match "virt: iommu 1 units") "the boot log names one IOMMU unit" (Lines-Of $log "virt:")
    Check ($log -match "iommu: 1 units ready") "the boot log names the unit's tables ready" (Lines-Of $log "iommu:")

    # 3: before any guest: pci lists the e1000e free and the NVMe controller as TamXOs', iommu shows translation off.
    $pci = Remote "pci"
    $nic = Bdf-Of $pci "8086:10d3" "free"
    Check ($nic -ne "") "pci lists the e1000e 8086:10d3 as free ($nic)" $pci
    $nvme = Bdf-Of $pci "1b36:0010" "tamxos"
    Check ($nvme -ne "") "pci lists the NVMe controller 1b36:0010 as tamxos ($nvme)" $pci
    $iommu = Remote "iommu"
    Check ($iommu -match "unit 0 at 0xfed90000 translation off") "iommu shows unit 0 with translation off" $iommu
    $hostBefore = Host-Devices $iommu
    Check ($hostBefore -gt 0) "iommu keeps $hostBefore devices in pass-through" $iommu
    Check ($iommu -match "faults: none") "iommu shows no fault before the guest" $iommu
    if ($nic -eq "") { throw "no free e1000e to hand over" }

    # 4: the e1000e in a guest: its own driver finds it as eth1, gets a lease on the second user network and fetches the Release file of trixie through it, while the IOMMU translates and records no fault; vm stop gives it back.
    $guestId = Start-Guest $nic "the e1000e"
    if ($guestId -ne "") {
        $iommu = Remote "iommu"
        Check ($iommu -match "unit 0 at 0xfed90000 translation on") "iommu shows translation on with the guest" $iommu
        Check ($iommu -match "guest \d+ [^\r\n]*\b$([regex]::Escape($nic))\b") "iommu shows $nic in the guest's domain" $iommu
        $pci = Remote "pci"
        Check ($pci -match "(?m)^$([regex]::Escape($nic)) 8086:10d3 .*\bguest \d+\s*$") "pci names the guest as the owner of $nic" $pci
        $vm = Remote "vm"
        Check ($vm -match "pid $guestId .*\bpci [0-9a-f:.,]*\b$([regex]::Escape($nic))\b") "vm lists guest $guestId with pci $nic" $vm
        $answer = Send-Line $guestId "grep -l 0x10d3 /sys/bus/pci/devices/*/device" "devices/0000:"
        Check ($answer -match "/sys/bus/pci/devices/0000:00:[0-9a-f]{2}\.0/device") "the guest's bus has the device 0x10d3" $answer
        # 4a (0.50.0): OVMF leaves the e1000e's expansion ROM unassigned (its register holds the size probe), so the guest gets no shadow and reads 0 at 0x30.
        Check ($vm -notmatch "pid $guestId .*\brom \d+K") "vm lists no expansion rom for $nic under OVMF" $vm
        $romDev = if ($answer -match "(/sys/bus/pci/devices/0000:00:[0-9a-f]{2}\.0)/device") { $Matches[1] } else { "/sys/bus/pci/devices/0000:00:05.0" }
        $answer = Send-Line $guestId "busybox od -An -tx4 -j48 -N4 $romDev/config" "(?m)^\s*[0-9a-f]{8}\s*$"
        Check ($answer -match "(?m)^\s*00000000\s*$") "the guest reads 0 at the rom register of $nic" $answer
        $answer = Send-Line $guestId "ifconfig -a" "(?m)^eth1\s"
        Check ($answer -match "(?m)^eth1\s") "ifconfig -a shows eth1" $answer
        $answer = Send-Line $guestId "busybox readlink /sys/class/net/eth1/device/driver" "e1000e"
        Check ($answer -match "drivers/e1000e") "eth1 is driven by the guest's e1000e" $answer
        $answer = Send-Line $guestId "udhcpc -i eth1 -n -q" "lease of \d+\.\d+\.\d+\.\d+ obtained" 20
        Check ($answer -match "lease of \d+\.\d+\.\d+\.\d+ obtained") "udhcpc -i eth1 gets a lease within 20 s" $answer
        $null = Send-Line $guestId "D=http://deb.debian.org/debian" "."
        $answer = Send-Line $guestId 'wget -q -O /tmp/r $D/dists/trixie/Release && echo REL-OK' "(?m)^REL-OK\r?$" $NetSeconds
        Check ($answer -match "(?m)^REL-OK\r?$") "wget fetches the Release file of trixie through eth1" $answer
        $answer = Send-Line $guestId "grep -m1 ^Codename: /tmp/r" "(?m)^Codename:"
        Check ($answer -match "(?m)^Codename: trixie\r?$") "the Release file names Codename: trixie" $answer
        $answer = Send-Line $guestId "cat /sys/class/net/eth1/statistics/rx_bytes" "(?m)^\d+\r?$"
        $rx = if ($answer -match "(?m)^(\d+)\r?$") { [int64]$Matches[1] } else { 0 }
        Check ($rx -gt 10000) "eth1 received $rx bytes" $answer
        $answer = Send-Line $guestId "grep -c eth1 /proc/interrupts" "(?m)^\d+\r?$"
        Check ($answer -match "(?m)^[1-9]\d*\r?$") "/proc/interrupts names the interrupts of eth1" $answer
        $iommu = Remote "iommu"
        Check ($iommu -match "faults: none") "iommu shows no fault after the transfer" $iommu
        $pci = Stop-Guest $guestId "8086:10d3" "free"
        Check ($pci -match "(?m)^$([regex]::Escape($nic)) 8086:10d3 .*\bfree\s*$") "pci says $nic is free again" $pci
        $iommu = Remote "iommu"
        Check ($iommu -notmatch "guest \d+ [^\r\n]*\b$([regex]::Escape($nic))\b" -and (Host-Devices $iommu) -eq $hostBefore) "iommu shows $nic back in pass-through ($hostBefore devices)" $iommu
        Check ($iommu -match "faults: none") "iommu shows no fault after the hand-back" $iommu
    }

    # 5: the NVMe disk: it leaves disks while a guest holds it, the guest formats it and writes a marker, it comes back with its size, and a second guest finds the marker.
    $disks = Remote "disks"
    $sectors = Nvme-Sectors $disks
    Check ($sectors -ne "") "disks lists nvme0 ($sectors sectors)" $disks
    if ($nvme -eq "") { throw "no NVMe controller of TamXOs to hand over" }
    $guestId = Start-Guest $nvme "the NVMe controller"
    if ($guestId -ne "") {
        $disks = Remote "disks"
        Check ((Nvme-Sectors $disks) -eq "") "disks no longer lists nvme0 while the guest holds it" $disks
        $pci = Remote "pci"
        Check ($pci -match "(?m)^$([regex]::Escape($nvme)) 1b36:0010 .*\bguest \d+\s*$") "pci names the guest as the owner of $nvme" $pci
        $answer = ""
        for ($try = 1; $try -le 3; $try++) {
            $answer = Send-Line $guestId "ls /dev/nvme0n1" "(?m)^/dev/nvme0n1\r?$" 5
            if ($answer -match "(?m)^/dev/nvme0n1\r?$") { break }
        }
        Check ($answer -match "(?m)^/dev/nvme0n1\r?$") "the guest's nvme driver finds /dev/nvme0n1" $answer
        $answer = Send-Line $guestId "mke2fs -q /dev/nvme0n1 && echo NVME-MKFS" "(?m)^NVME-MKFS\r?$" $DiskSeconds
        Check ($answer -match "(?m)^NVME-MKFS\r?$") "mke2fs formats /dev/nvme0n1" $answer
        $answer = Send-Line $guestId "mount /dev/nvme0n1 /mnt && echo PASS-NVME > /mnt/marker && echo MARK-OK" "(?m)^MARK-OK\r?$" $DiskSeconds
        Check ($answer -match "(?m)^MARK-OK\r?$") "the guest mounts /dev/nvme0n1 and writes /mnt/marker" $answer
        $answer = Send-Line $guestId "umount /mnt && sync && echo NVME-UMOUNT" "(?m)^NVME-UMOUNT\r?$" $DiskSeconds
        Check ($answer -match "(?m)^NVME-UMOUNT\r?$") "the guest unmounts /dev/nvme0n1" $answer
        $iommu = Remote "iommu"
        Check ($iommu -match "faults: none") "iommu shows no fault after the guest's disk writes" $iommu
        $pci = Stop-Guest $guestId "1b36:0010" "tamxos"
        Check ($pci -match "(?m)^$([regex]::Escape($nvme)) 1b36:0010 .*\btamxos\s*$") "pci names tamxos as the owner of $nvme again" $pci
        $disks = ""
        $deadline = (Get-Date).AddSeconds(15)
        do {
            $disks = Remote "disks"
            if ((Nvme-Sectors $disks) -ne "") { break }
            Start-Sleep -Seconds 1
        } while ((Get-Date) -lt $deadline)
        Check ((Nvme-Sectors $disks) -eq $sectors) "disks lists nvme0 again with $sectors sectors" $disks
        $guestId = Start-Guest $nvme "the NVMe controller again"
        if ($guestId -ne "") {
            $answer = Send-Line $guestId "mount /dev/nvme0n1 /mnt && cat /mnt/marker" "(?m)^PASS-NVME\r?$" $DiskSeconds
            Check ($answer -match "(?m)^PASS-NVME\r?$") "the second guest finds /mnt/marker with PASS-NVME" $answer
            $answer = Send-Line $guestId "umount /mnt && echo UMOUNT-OK" "(?m)^UMOUNT-OK\r?$" $DiskSeconds
            Check ($answer -match "(?m)^UMOUNT-OK\r?$") "the second guest unmounts /dev/nvme0n1" $answer
            $pci = Stop-Guest $guestId "1b36:0010" "tamxos"
            Check ($pci -match "(?m)^$([regex]::Escape($nvme)) 1b36:0010 .*\btamxos\s*$") "pci names tamxos as the owner of $nvme after the second guest" $pci
        }
        $iommu = Remote "iommu"
        Check ($iommu -match "faults: none" -and (Host-Devices $iommu) -eq $hostBefore) "iommu shows no fault and $hostBefore devices in pass-through at the end" $iommu
    }

    # 5b (0.50.0): the display: QEMU's VGA, claimed by its framebuffer, goes to a guest; TamXOs releases its screen once (one log line, the desktop continues in RAM), pci names the guest and then free, screen says released, and a second guest takes it without a second release.
    $pci = Remote "pci"
    $vga = Bdf-Of $pci "1234:1111" "tamxos"
    Check ($vga -ne "") "pci lists the VGA 1234:1111 as tamxos ($vga)" $pci
    if ($vga -ne "") {
        $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
        $guestId = Start-Guest $vga "the display"
        if ($guestId -ne "") {
            $log = Server "docker logs --since $since $Container 2>&1"
            $released = ([regex]::Matches($log, "desk: screen released to a guest, the desktop continues in memory")).Count
            Check ($released -eq 1) "the log names the screen's release once" (Lines-Of $log "desk:")
            $pci = Remote "pci"
            Check ($pci -match "(?m)^$([regex]::Escape($vga)) 1234:1111 .*\bguest \d+\s*$") "pci names the guest as the owner of $vga" $pci
            $screen = Remote "screen"
            Check ($screen -match "(?m)^screen \d+x\d+.*released to a guest") "screen says released to a guest" $screen
            # M69: the kernel asks the guest's daemon to show the desktop; screen names the guest and the frames once the viewer runs on the guest's framebuffer.
            $deadline69 = (Get-Date).AddSeconds(60)
            do { Start-Sleep -Seconds 3; $screen = Remote "screen" } while ($screen -notmatch "shown by guest" -and (Get-Date) -lt $deadline69)
            Check ($screen -match "(?m)^screen \d+x\d+.*released to a guest, shown by guest $guestId \((\d+) frames\)") "screen says guest $guestId shows the desktop ($(if ($screen -match 'shown by guest \d+ \((\d+) frames\)') { $Matches[1] } else { '?' }) frames)" $screen
            $version = Remote "version"
            Check ($version -match "TamXOs \d+\.\d+\.\d+") "the shell answers with the screen in memory" $version
            $pci = Stop-Guest $guestId "1234:1111" "free"
            Check ($pci -match "(?m)^$([regex]::Escape($vga)) 1234:1111 .*\bfree\s*$") "pci says $vga is free after the guest" $pci
            $guestId = Start-Guest $vga "the display again"
            if ($guestId -ne "") {
                $log = Server "docker logs --since $since $Container 2>&1"
                $released = ([regex]::Matches($log, "desk: screen released to a guest")).Count
                Check ($released -eq 1) "the second guest takes $vga without a second release" (Lines-Of $log "desk:")
                $pci = Stop-Guest $guestId "1234:1111" "free"
                Check ($pci -match "(?m)^$([regex]::Escape($vga)) 1234:1111 .*\bfree\s*$") "pci says $vga is free after the second guest" $pci
            }
            $iommu = Remote "iommu"
            Check ($iommu -match "faults: none") "iommu shows no fault after the display's guests" $iommu
        }
    }

    # 5a (0.50.0): under SeaBIOS, which assigns the e1000e's expansion ROM, the guest gets its shadow: vm names it, the guest enables it through sysfs and reads 55 aa at its start.
    $log = Restart-Boot $true "bios"
    Check ($log -match "TamXOs \S+ booted" -and $log -match "run-qemu: firmware bios") "TamXOs booted through SeaBIOS with the IOMMU and the second card" (Lines-Of $log "booted|firmware")
    $pci = Remote "pci"
    $nic = Bdf-Of $pci "8086:10d3" "free"
    Check ($nic -ne "") "pci lists the e1000e as free under SeaBIOS ($nic)" $pci
    if ($nic -ne "") {
        $guestId = Start-Guest $nic "the e1000e under SeaBIOS"
        if ($guestId -ne "") {
            $vm = Remote "vm"
            Check ($vm -match "pid $guestId .*\bpci [0-9a-f:.,]*\b$([regex]::Escape($nic))\b rom \d+K") "vm lists the expansion rom's shadow of $nic" $vm
            $answer = Send-Line $guestId "grep -l 0x10d3 /sys/bus/pci/devices/*/device" "devices/0000:"
            $romDev = if ($answer -match "(/sys/bus/pci/devices/0000:00:[0-9a-f]{2}\.0)/device") { $Matches[1] } else { "/sys/bus/pci/devices/0000:00:05.0" }
            $null = Send-Line $guestId "P=$romDev" "."
            $answer = Send-Line $guestId 'echo 1 > $P/rom; busybox hexdump -C -n 4 $P/rom' "(?m)^00000000"
            Check ($answer -match "(?m)^00000000\s+55 aa") "the guest reads 55 aa at the start of the expansion rom" $answer
            $null = Send-Line $guestId 'echo 0 > $P/rom' "."
            $pci = Stop-Guest $guestId "8086:10d3" "free"
            Check ($pci -match "(?m)^$([regex]::Escape($nic)) 8086:10d3 .*\bfree\s*$") "pci says $nic is free again after the SeaBIOS guest" $pci
            $iommu = Remote "iommu"
            Check ($iommu -match "faults: none") "iommu shows no fault after the SeaBIOS guest" $iommu
        }
    }
} catch {
    Write-Output "FAIL: $($_.Exception.Message)"
    $failures++
} finally {
    if ($restarted) {
        # 6: the next start is the plain machine again: no IOMMU, no second card, and a guest without devices still boots.
        $log = Restart-Boot $false
        Check ($log -match "TamXOs \S+ booted" -and $log -notmatch "one-shot intel iommu" -and $log -notmatch "one-shot second network card") "the next start boots without the IOMMU and the second card" (Lines-Of $log "booted|one-shot")
        Check ($log -match "kernel: display claimed by its framebuffer" -and $log -match "kernel: framebuffer \d+x\d+") "the next start has its screen again, claimed by its framebuffer" (Lines-Of $log "display|framebuffer")
        Check ($log -match "virt: iommu none") "the boot log names no IOMMU" (Lines-Of $log "virt:|iommu:")
        $pci = Remote "pci"
        Check ($pci -notmatch "8086:10d3") "pci lists no e1000e" $pci
        $out = Remote "vm start linux"
        Check ($out -match "started (\d+) vm linux") "vm start linux without devices starts a guest" $out
        if ($out -match "started (\d+) vm linux") {
            $plainId = $Matches[1]
            $console = Wait-Console $plainId "TamXOs guest ready" $GuestSeconds
            Check ($console -match "TamXOs guest ready" -and (At-Prompt $console)) "the guest $plainId reaches the busybox prompt without the IOMMU" (Tail-Lines $console 20)
            $stop = Remote "vm stop $plainId"
            Check ($stop -match "stopped $plainId") "vm stop $plainId ends the guest" $stop
        }
        $version = Remote "version"
        Check ($version -match "TamXOs \d+\.\d+\.\d+") "version answers at the end" $version
    }
}

Finish
