# Checks the Linux guest (M59a, M59b, M60a, M60b) over SSH on the nested machine: the helper of docker/guest builds Debian's kernel and a busybox initramfs on the server, they go into /vm/linux/ on TamXOs with a disk image from vm disk, vm start linux boots the kernel to the busybox prompt, the idle guest waits as halt, vm send and vm console reach its shell, the guest formats and writes its virtio disk and writes to its virtio console, gets an address by DHCP on its virtio network card and fetches, unpacks and runs Debian's hello package onto its disk, a second guest boots and is stopped beside it, a new start finds the disk's file and runs hello from it, TamXOs' card is promiscuous only while a guest runs, the memory comes back, no core stops and vm hello still works.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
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
if ($PSVersionTable.PSVersion.Major -lt 7) { throw "PowerShell 7 is needed for ProcessStartInfo.ArgumentList; run the script with pwsh" }
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
} else {
    throw "vm-linux-test runs on tamxos-next only; use -Instance next or leave it out"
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
        Write-Output "OK: $what"
    } else {
        Write-Output "FAIL: $what"
        if ($detail -ne "") { Write-Output $detail }
        $script:failures++
    }
}

# Retries on an empty answer, since a connection right after another may be dropped.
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
    return (& ssh $RemoteAlias $command 2>&1 | Out-String)
}

# The cores beyond the first that cores lists as running, and their restarts added up.
function Cores-Running([string]$list) {
    return ([regex]::Matches($list, "(?m)^cpu[1-9]\d* apic \d+ (idle|busy|job) ")).Count
}

function Cores-Restarts([string]$list) {
    $n = 0
    foreach ($m in [regex]::Matches($list, "restarts (\d+)")) { $n += [int]$m.Groups[1].Value }
    return $n
}

function Mem-Free([string]$mem) {
    if ($mem -match "memory: \d+ MiB usable, (\d+) MiB free") { return [int]$Matches[1] }
    return -1
}

# The last n lines of a text.
function Tail-Lines([string]$text, [int]$n) {
    $lines = $text -split "`r?`n"
    if ($lines.Count -le $n) { return ($lines -join "`n") }
    return ($lines[($lines.Count - $n)..($lines.Count - 1)] -join "`n")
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

# Types a line into guest id with vm send and returns the console once the line's answer and a new prompt came, or the seconds (AnswerSeconds by default) passed.
function Send-Line([string]$id, [string]$line, [string]$answer, [int]$seconds = 0) {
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

# Runs vm console of guest id in a one-shot SSH session: waits for the first picture, pipes a line, waits two seconds, sends Ctrl+] (0x1D) and closes the input; returns whether the session ended and what it printed.
function Console-Session([string]$id, [string]$line) {
    $psi = [System.Diagnostics.ProcessStartInfo]::new("ssh")
    foreach ($a in ($sshOptions + @($target, "vm console $id"))) { $psi.ArgumentList.Add($a) }
    $psi.UseShellExecute = $false
    $psi.RedirectStandardInput = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $p = [System.Diagnostics.Process]::Start($psi)
    $outTask = $p.StandardOutput.ReadToEndAsync()
    $errTask = $p.StandardError.ReadToEndAsync()
    Start-Sleep -Seconds 3
    $stdin = $p.StandardInput.BaseStream
    $bytes = [System.Text.Encoding]::ASCII.GetBytes("$line`n")
    $stdin.Write($bytes, 0, $bytes.Length)
    $stdin.Flush()
    Start-Sleep -Seconds 2
    $stdin.WriteByte(0x1D)
    $stdin.Flush()
    $p.StandardInput.Close()
    $ended = $p.WaitForExit(20000)
    if (-not $ended) { try { $p.Kill() } catch { } }
    $out = ""
    if ($outTask.Wait(5000)) { $out += $outTask.Result }
    if ($errTask.Wait(5000)) { $out += $errTask.Result }
    return @{ Ended = $ended; Out = $out }
}

# Ends the run with the last lines of the Linux guest's console when a check failed; removes the disk image the run made.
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
    Write-Output "OK: a Linux guest booted to its shell on $target"
    exit 0
}

# 1: the guest's files: the helper is built on the server from this tree's docker/guest, writes kernel, initrd and cmdline into /tmp/tamxos-guest, and they reach /vm/linux/ on TamXOs through this machine.
$helper = "tamxos-guest:local"
$null = Server "mkdir -p /tmp/tamxos-guest-build"
& scp -q (Join-Path $root "docker\guest\Dockerfile") (Join-Path $root "docker\guest\make-guest.sh") (Join-Path $root "docker\guest\tamxd.c") "${RemoteAlias}:/tmp/tamxos-guest-build/"
$built = Server "sed -i 's/\r$//' /tmp/tamxos-guest-build/make-guest.sh && docker build -q -t $helper /tmp/tamxos-guest-build && echo BUILT"
Check ($built -match "BUILT") "the helper $helper is built on the server" $built
$made = Server "docker run --rm -v /tmp/tamxos-guest:/out $helper /make-guest.sh"
Check ($made -match "make-guest: vmlinuz-\S+ \d+ bytes, initrd \d+ bytes") "make-guest writes the kernel, the initrd and the command line ($($made.Trim()))" $made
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
# The disk image of M60a: an image left by an earlier run goes first, vm disk makes a fresh one of 64 MiB.
$null = Remote-Quiet "rm /vm/linux/disk"
$made = Remote "vm disk linux 64"
$diskMade = ($made -match "disk /vm/linux/disk: 64 MiB")
Check $diskMade "vm disk linux 64 makes /vm/linux/disk" $made
$again = Remote "vm disk linux 64"
Check ($again -match "vm: disk exists") "vm disk refuses the existing image" $again

# 2: the machine before any guest: vm names VT-x ready and no guest, the cores, the boot log and the memory are noted for the comparison afterwards.
$vm = Remote "vm"
Check ($vm -match "(?m)^vmx: ready") "vm names VT-x ready on the nested machine" $vm
Check ($vm -match "(?m)^no guests") "vm lists no guest before the start" $vm
$coresBefore = Remote "cores"
$running = Cores-Running $coresBefore
Check ($running -ge 1 -and $coresBefore -notmatch "(?m)^cpu\d+ apic \d+ off") "cores lists $running running core(s) beyond the first and none off" $coresBefore
$bootBefore = Remote "bootlog"
$stoppedBefore = ([regex]::Matches($bootBefore, "smp: cpu \d+ stopped")).Count
$memBefore = Remote "mem"
$freeBefore = Mem-Free $memBefore
Check ($freeBefore -ge 0) "mem names the free memory before the guests ($freeBefore MiB)" $memBefore

# 3: vm start linux boots the kernel to the busybox prompt: the start answers, version keeps answering, the console fills with the boot messages, the init's line and the prompt.
$out = Remote "vm start linux"
Check ($out -match "started (\d+) vm linux") "vm start linux starts the guest" $out
$guestId = if ($out -match "started (\d+) vm linux") { $Matches[1] } else { "0" }
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$version = Remote "version"
Check ($version -match "TamXOs \d+\.\d+\.\d+" -and $sw.Elapsed.TotalSeconds -lt 10) "version answers right after the start ($([Math]::Round($sw.Elapsed.TotalSeconds, 1)) s)" $version
$wanted = @("Linux version", "found SMP MP-table", "console \[ttyS0\] enabled", "Run /init as init process", "TamXOs guest ready", "built-in shell \(ash\)")
$deadline = (Get-Date).AddSeconds($GuestSeconds)
do {
    Start-Sleep -Seconds 3
    $console = Remote "vm output $guestId 65536"
    $all = $true
    foreach ($w in $wanted) { if ($console -notmatch $w) { $all = $false } }
    if ($all -and (At-Prompt $console)) { break }
} while ((Get-Date) -lt $deadline)
$seconds = [Math]::Round($sw.Elapsed.TotalSeconds, 1)
foreach ($w in $wanted) {
    Check ($console -match $w) "the console holds ""$($w -replace '\\', '')"" (after $seconds s)" ""
}
Check (At-Prompt $console) "the console ends with the busybox prompt ""~ # "" (after $seconds s)" (Tail-Lines $console 10)
Check ($console -notmatch "Oops" -and $console -notmatch "(?i)panic(?![=_])") "the console names no Oops and no panic" ""
$version = Remote "version"
Check ($version -match "TamXOs \d+\.\d+\.\d+") "version answers while the guest runs" $version

# 4: the idle guest waits in hlt: ps shows it as halt with 0% on a core beyond the first, and vm counts the interrupts injected into it.
$ps = ""
$deadline = (Get-Date).AddSeconds(15)
do {
    $ps = Remote "ps"
    if ($ps -match "\s$guestId tam\s+halt\s+0%\s") { break }
    Start-Sleep -Seconds 1
} while ((Get-Date) -lt $deadline)
Check ($ps -match "\s$guestId tam\s+halt\s+0%\s+\S+ vm linux\s+cpu[1-9]") "ps shows guest $guestId as vm linux halt with 0% on a core beyond the first" $ps
$vm = Remote "vm"
$irq = if ($vm -match "pid $guestId .*linux exits \d+ irq (\d+) ") { [int64]$Matches[1] } else { 0 }
Check ($irq -gt 0) "vm lists guest $guestId with $irq injected interrupt(s)" $vm

# 5: vm send types into the guest's shell: uname -a, date with this year, arithmetic of the shell and the interrupt counts.
$answer = Send-Line $guestId "uname -a" "Linux \(none\) 6\.12"
Check ($answer -match "Linux \(none\) 6\.12") "vm send $guestId uname -a answers with Linux (none) 6.12" $answer
$year = (Get-Date).ToUniversalTime().Year
$answer = Send-Line $guestId "date" "\b$year\b"
Check ($answer -match "\b$year\b") "vm send $guestId date answers with the year $year" $answer
$answer = Send-Line $guestId 'echo $((6*7))' "(?m)^42\r?$"
Check ($answer -match "(?m)^42\r?$") "vm send $guestId echo `$((6*7)) answers 42" $answer
$answer = Send-Line $guestId "cat /proc/interrupts" "ttyS0"
Check ($answer -match "(?m)^\s*(0:\s+[1-9]\d*.*timer|LOC:\s+[1-9]\d*)") "/proc/interrupts counts timer interrupts" $answer
Check ($answer -match "(?m)^\s*4:\s+[1-9]\d*.*ttyS0") "/proc/interrupts counts interrupts of ttyS0" $answer

# 5b: the virtio devices (M60a): the guest formats its disk, writes a file on it and unmounts it, finds a virtio device on its PCI bus with its interrupts, writes to its virtio console, and vm lists the disk; the lines stay below 76 columns, since ash wraps longer ones while it echoes them.
$answer = Send-Line $guestId "mke2fs -q /dev/vda && echo MKFS-OK" "(?m)^MKFS-OK\r?$" $DiskSeconds
Check ($answer -match "(?m)^MKFS-OK\r?$") "vm send $guestId mke2fs formats /dev/vda" $answer
$answer = Send-Line $guestId "mount /dev/vda /mnt && echo tamxos-m60 > /mnt/marker && echo MARK-OK" "(?m)^MARK-OK\r?$" $DiskSeconds
Check ($answer -match "(?m)^MARK-OK\r?$") "the guest mounts /dev/vda and writes /mnt/marker" $answer
$answer = Send-Line $guestId "umount /mnt && echo DISK-OK" "(?m)^DISK-OK\r?$" $DiskSeconds
Check ($answer -match "(?m)^DISK-OK\r?$") "the guest unmounts /dev/vda (DISK-OK)" $answer
$answer = Send-Line $guestId "cat /sys/bus/pci/devices/0000:00:01.0/vendor" "(?m)^0x1af4\r?$"
Check ($answer -match "(?m)^0x1af4\r?$") "the guest's PCI device 00:01.0 is a virtio device (vendor 0x1af4)" $answer
$answer = Send-Line $guestId "grep -c virtio /proc/interrupts" "(?m)^\d+\r?$"
Check ($answer -match "(?m)^[1-9]\d*\r?$") "/proc/interrupts names the virtio devices' interrupts" $answer
$answer = Send-Line $guestId "echo hvc-ok > /dev/hvc0" "(?m)^hvc-ok\r?$"
Check ($answer -match "(?m)^hvc-ok\r?$") "echo hvc-ok > /dev/hvc0 shows in vm output" $answer
$vm = Remote "vm"
Check ($vm -match "pid $guestId .*linux exits \d+ irq \d+ disk 64M blk [1-9]\d*/[1-9]\d* ") "vm lists guest $guestId with its disk of 64M and its reads and writes" $vm
$console = Remote "vm output $guestId 65536"

# 5c: the virtio network card (M60b): its MAC, a lease by DHCP from QEMU's user network, the Release file of trixie and Debian's hello package fetched onto the disk, unpacked and run, the counts in vm and the promiscuous card in net; the lines stay below 76 columns.
$answer = Send-Line $guestId "ifconfig eth0" "HWaddr"
Check ($answer -match "HWaddr 02:54:58:") "the guest's eth0 has a MAC of 02:54:58" $answer
$answer = Send-Line $guestId "udhcpc -i eth0 -n -q" "lease of \d+\.\d+\.\d+\.\d+ obtained" 20
Check ($answer -match "lease of \d+\.\d+\.\d+\.\d+ obtained") "udhcpc -i eth0 gets a lease within 20 s" $answer
$answer = Send-Line $guestId "ifconfig eth0" "HWaddr"
Check ($answer -match "inet addr:10\.0\.2\.") "ifconfig eth0 shows an address of 10.0.2.x" $answer
$answer = Send-Line $guestId "mount /dev/vda /mnt && mkdir -p /mnt/pkg && echo NET-MNT" "(?m)^NET-MNT\r?$" $DiskSeconds
Check ($answer -match "(?m)^NET-MNT\r?$") "the guest mounts /dev/vda for the downloads" $answer
$null = Send-Line $guestId "D=http://deb.debian.org/debian" "."
$answer = Send-Line $guestId 'wget -q -P /mnt $D/dists/trixie/Release && echo REL-OK' "(?m)^REL-OK\r?$" $NetSeconds
Check ($answer -match "(?m)^REL-OK\r?$") "wget fetches the Release file of trixie onto the disk" $answer
$answer = Send-Line $guestId "grep -m1 ^Codename: /mnt/Release" "(?m)^Codename:"
Check ($answer -match "(?m)^Codename: trixie\r?$") "the Release file names Codename: trixie" $answer
$answer = Send-Line $guestId 'wget -q -O /tmp/l $D/pool/main/h/hello/ && echo LIST-OK' "(?m)^LIST-OK\r?$" $NetSeconds
Check ($answer -match "(?m)^LIST-OK\r?$") "wget fetches the listing of the hello package" $answer
$answer = Send-Line $guestId "P=`$(grep -o 'hello_[^_]*_amd64.deb' /tmp/l | head -1); echo deb=`$P" "(?m)^deb="
Check ($answer -match "(?m)^deb=hello_\S+_amd64\.deb\r?$") "the listing names a hello_*_amd64.deb" $answer
$answer = Send-Line $guestId 'wget -q -P /mnt $D/pool/main/h/hello/$P && echo DEB-OK' "(?m)^DEB-OK\r?$" $NetSeconds
Check ($answer -match "(?m)^DEB-OK\r?$") "wget fetches the hello package onto the disk" $answer
$answer = Send-Line $guestId '(cd /mnt && ar x $P) && echo AR-OK' "(?m)^AR-OK\r?$" $DiskSeconds
Check ($answer -match "(?m)^AR-OK\r?$") "ar x unpacks the package in /mnt" $answer
$answer = Send-Line $guestId "tar xJf /mnt/data.tar.xz -C /mnt/pkg && echo TAR-OK" "(?m)^TAR-OK\r?$" $DiskSeconds
Check ($answer -match "(?m)^TAR-OK\r?$") "tar unpacks data.tar.xz into /mnt/pkg" $answer
$answer = Send-Line $guestId "/mnt/pkg/usr/bin/hello" "(?m)^Hello, world!\r?$"
Check ($answer -match "(?m)^Hello, world!\r?$") "/mnt/pkg/usr/bin/hello prints Hello, world!" $answer
$answer = Send-Line $guestId "umount /mnt && echo NET-UMOUNT" "(?m)^NET-UMOUNT\r?$" $DiskSeconds
Check ($answer -match "(?m)^NET-UMOUNT\r?$") "the guest unmounts /dev/vda after the downloads" $answer
$vm = Remote "vm"
$netCounts = if ($vm -match "pid $guestId .* net 02:54:58:\S+ rx (\d+) tx (\d+) ") { "rx $($Matches[1]) tx $($Matches[2])" } else { "" }
Check ($vm -match "pid $guestId .* net 02:54:58:\S+ rx [1-9]\d* tx [1-9]\d* ") "vm lists guest $guestId with its network card and frames both ways ($netCounts)" $vm
$net = Remote "net"
Check ($net -match "promisc on") "net shows the card promiscuous while the guest runs" $net
$console = Remote "vm output $guestId 65536"

# 6: a second guest of 128 MiB boots to the prompt beside the first and is stopped with vm stop while the first still answers.
$out = Remote "vm start linux 128"
Check ($out -match "started (\d+) vm linux") "vm start linux 128 starts a second guest" $out
$secondId = if ($out -match "started (\d+) vm linux") { $Matches[1] } else { "0" }
$second = Wait-Console $secondId "TamXOs guest ready" $GuestSeconds
Check ($second -match "TamXOs guest ready" -and (At-Prompt $second)) "the second guest $secondId reaches the prompt too" (Tail-Lines $second 20)
$stop = Remote "vm stop $secondId"
Check ($stop -match "stopped $secondId") "vm stop $secondId ends the second guest" $stop
$answer = Send-Line $guestId 'echo first-$((40+2))' "(?m)^first-42\r?$"
Check ($answer -match "(?m)^first-42\r?$") "the first guest still answers after the second was stopped" $answer
$ps = Remote "ps"
Check ($ps -match "\s$secondId tam\s+killed\s") "ps shows the second guest killed" $ps

# 7: vm console in a one-shot SSH session: the first picture, uname -a typed through the piped input and its answer, Ctrl+] ends the console and the session.
$before = Remote "vm output $guestId"
$seen = ([regex]::Matches($before, "Linux \(none\) 6\.12")).Count
$session = Console-Session $guestId "uname -a"
Check $session.Ended "vm console $guestId in a one-shot session ends after Ctrl+]" $session.Out
Check ($session.Out -match "vm: console closed") "vm console $guestId says console closed" $session.Out
$shown = ([regex]::Matches($session.Out, "Linux \(none\) 6\.12")).Count
Check ($shown -gt $seen) "vm console $guestId shows the guest's answer to uname -a ($shown answer(s), $seen before)" $session.Out
$after = Remote "vm output $guestId 65536"
Check (At-Prompt $after) "the guest is back at its prompt after the console" (Tail-Lines $after 10)

# 8: vm stop of the first guest; its console stays readable, its log names no fault.
$log = Remote "log $guestId"
Check ($log -notmatch "fault:" -and $log -notmatch "vm: vmxon") "log $guestId names no fault" $log
if ($log -match "vm: unknown msr") { Write-Output "note: log $guestId names $(([regex]::Matches($log, 'vm: unknown msr')).Count) unknown MSR access(es)" }
$console = Remote "vm output $guestId 65536"
$stop = Remote "vm stop $guestId"
Check ($stop -match "stopped $guestId") "vm stop $guestId ends the first guest" $stop
$deadline = (Get-Date).AddSeconds(15)
do {
    $vm = Remote "vm"
    if ($vm -match "(?m)^no guests") { break }
    Start-Sleep -Seconds 1
} while ((Get-Date) -lt $deadline)
$ps = Remote "ps"
Check ($ps -match "\s$guestId tam\s+killed\s") "ps shows the first guest killed" $ps
$again = Remote "vm output $guestId"
Check ($again -match $prompt) "vm output still shows the console of the ended guest" $again
$sent = Remote-Quiet "vm send $guestId uname -a"
Check ($sent -match "vm: no such guest") "vm send to the ended guest says no such guest" $sent

# 8b: a new start of linux attaches the same image: the guest boots to the prompt, mounts /dev/vda, finds the marker of the first guest and runs the hello it unpacked, then is stopped.
$out = Remote "vm start linux"
Check ($out -match "started (\d+) vm linux") "vm start linux starts the guest again" $out
$thirdId = if ($out -match "started (\d+) vm linux") { $Matches[1] } else { "0" }
$third = Wait-Console $thirdId "TamXOs guest ready" $GuestSeconds
Check ($third -match "TamXOs guest ready" -and (At-Prompt $third)) "the guest $thirdId reaches the prompt" (Tail-Lines $third 20)
$answer = Send-Line $thirdId "mount /dev/vda /mnt && cat /mnt/marker" "(?m)^tamxos-m60\r?$" $DiskSeconds
Check ($answer -match "(?m)^tamxos-m60\r?$") "the guest $thirdId finds /mnt/marker with tamxos-m60 on its disk" $answer
$answer = Send-Line $thirdId "/mnt/pkg/usr/bin/hello" "(?m)^Hello, world!\r?$"
Check ($answer -match "(?m)^Hello, world!\r?$") "the guest $thirdId runs /mnt/pkg/usr/bin/hello from its disk again" $answer
$answer = Send-Line $thirdId "umount /mnt && echo UMOUNT-OK" "(?m)^UMOUNT-OK\r?$" $DiskSeconds
Check ($answer -match "(?m)^UMOUNT-OK\r?$") "the guest $thirdId unmounts /dev/vda" $answer
$console = Remote "vm output $thirdId 65536"
$stop = Remote "vm stop $thirdId"
Check ($stop -match "stopped $thirdId") "vm stop $thirdId ends the guest" $stop
$deadline = (Get-Date).AddSeconds(15)
do {
    $vm = Remote "vm"
    if ($vm -match "(?m)^no guests") { break }
    Start-Sleep -Seconds 1
} while ((Get-Date) -lt $deadline)

# 9: afterwards: no guest is left, the card is no longer promiscuous, every core still runs with its restarts unchanged, the boot log names no stopped core, and the memory is back within 2 MiB.
Check ($vm -match "(?m)^vmx: ready" -and $vm -match "(?m)^no guests") "vm lists no guest after both ended" $vm
$net = Remote "net"
Check ($net -match "promisc off") "net shows the card no longer promiscuous after the last guest" $net
$coresAfter = Remote "cores"
Check ((Cores-Running $coresAfter) -eq $running -and $coresAfter -notmatch "(?m)^cpu\d+ apic \d+ off") "cores still lists $running running core(s) beyond the first and none off" $coresAfter
Check ((Cores-Restarts $coresAfter) -eq (Cores-Restarts $coresBefore)) "no core was started again" "$coresBefore`n$coresAfter"
$bootAfter = Remote "bootlog"
$stoppedAfter = ([regex]::Matches($bootAfter, "smp: cpu \d+ stopped")).Count
Check ($stoppedAfter -eq $stoppedBefore) "the boot log names no core stopped by the guests" (($bootAfter -split "`n" | Select-String "smp:") -join "`n")
$memAfter = Remote "mem"
$freeAfter = Mem-Free $memAfter
Check ($freeAfter -ge 0 -and [Math]::Abs($freeAfter - $freeBefore) -le 2) "the guests' memory came back ($freeBefore MiB free before, $freeAfter after)" "$memBefore`n$memAfter"
Check ($memAfter -notmatch "(?m)^guests:") "mem holds no frames of guests afterwards" $memAfter

# 10: the first guest of M58 still runs to its end, since its hlt comes with interrupts disabled.
$out = Remote "vm hello"
Check ($out -match "started (\d+) vm hello") "vm hello still starts" $out
$helloId = if ($out -match "started (\d+) vm hello") { $Matches[1] } else { "0" }
$deadline = (Get-Date).AddSeconds(10)
do {
    $ps = Remote "ps"
    if ($ps -match "\s$helloId tam\s+done 0\s") { break }
    Start-Sleep -Seconds 1
} while ((Get-Date) -lt $deadline)
Check ($ps -match "\s$helloId tam\s+done 0\s") "vm hello ends as done 0" $ps
$log = Remote "log $helloId"
Check ($log -match "hello from the guest") "log $helloId holds the hello guest's line" $log
$version = Remote "version"
Check ($version -match "TamXOs \d+\.\d+\.\d+") "version answers at the end" $version

Finish
