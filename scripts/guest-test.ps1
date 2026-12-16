# Checks the guest connector (M61) over SSH on the nested machine (since M74 also a port of TamXOs forwarded into the guest): the helper of docker/guest builds Debian's kernel and a busybox initramfs with the daemon tamxd on the server, vm start linux boots it, vm ask reaches the daemon over vsock, vm lists the vsock and the shared memory, programs/ask.tmxl asks a hundred times while par spin keeps the cores busy and checks the shared memory against the daemon's sum and fill, since M64a vm stream and programs/stream.tmxl read a stream of frames from the daemon, and vm stop leaves no guest, no share and the memory as before.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$GuestSeconds = 90,
    [int]$AskSeconds = 180,
    [int]$Threads = 16,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
. (Join-Path $PSScriptRoot "sendtree.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
if ($PSVersionTable.PSVersion.Major -lt 7) { throw "PowerShell 7 is needed; run the script with pwsh" }
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
} else {
    throw "guest-test runs on tamxos-next only; use -Instance next or leave it out"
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
$guestId = "0"
$spinId = "0"
$askId = "0"
$streamId = "0"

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

# Runs a command on the home server itself.
function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return (& ssh $RemoteAlias $command 2>&1 | Out-String)
}

function Started([string]$out) {
    if ($out -match "started (\d+) ") { return $Matches[1] }
    return "0"
}

function Mem-Free([string]$mem) {
    if ($mem -match "memory: \d+ MiB usable, (\d+) MiB free") { return [int]$Matches[1] }
    return -1
}

# The shares line of mem, "" when there is none.
function Shares-Line([string]$mem) {
    if ($mem -match "(?m)^shares: .*$") { return $Matches[0].Trim() }
    return ""
}

# The last n lines of a text.
function Tail-Lines([string]$text, [int]$n) {
    $lines = $text -split "`r?`n"
    if ($lines.Count -le $n) { return ($lines -join "`n") }
    return ($lines[($lines.Count - $n)..($lines.Count - 1)] -join "`n")
}

# The busybox prompt; ash asks for the cursor with ESC [6n right after it.
$prompt = '~ # (\x1b\[6n)?'

# Waits until the log of id matches pattern or seconds pass; the log.
function Wait-Log([string]$id, [string]$pattern, [int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    $log = ""
    do {
        $log = Remote "log $id"
        if ($log -match $pattern) { return $log }
        Start-Sleep -Seconds 2
    } while ((Get-Date) -lt $deadline)
    return $log
}

# Ends the run: the load and a guest left over are stopped, and on a failure the last lines of the guest's console are shown.
function Finish {
    if ($script:spinId -ne "0") { $null = Remote "kill $($script:spinId)" }
    if ($script:askId -ne "0") { $null = Remote "kill $($script:askId)" }
    if ($script:streamId -ne "0") { $null = Remote "kill $($script:streamId)" }
    if ($script:guestId -ne "0") { $null = Remote "vm stop $($script:guestId)" }
    if ($script:failures -gt 0) {
        if ($script:console -ne "") {
            Write-Output "--- the last 40 lines of the guest's console ---"
            Write-Output (Tail-Lines $script:console 40)
        }
        Write-Output "FAIL: $($script:failures) check(s) failed"
        exit 1
    }
    Write-Output "OK: TamXOs talked to its Linux guest on $target"
    exit 0
}

# 1: the guest's files: the helper is built on the server from this tree's docker/guest with the daemon, writes kernel, initrd and cmdline into /tmp/tamxos-guest, and they reach /vm/linux/ on TamXOs through this machine.
$helper = "tamxos-guest:local"
$null = Server "mkdir -p /tmp/tamxos-guest-build"
& scp -q (Join-Path $root "docker\guest\Dockerfile") (Join-Path $root "docker\guest\make-guest.sh") (Join-Path $root "docker\guest\tamxd.c") "${RemoteAlias}:/tmp/tamxos-guest-build/"
$built = Server "sed -i 's/\r$//' /tmp/tamxos-guest-build/make-guest.sh && docker build -q -t $helper /tmp/tamxos-guest-build && echo BUILT"
Check ($built -match "BUILT") "the helper $helper is built on the server with tamxd" $built
$made = Server "docker run --rm -v /tmp/tamxos-guest:/out $helper /make-guest.sh"
Check ($made -match "make-guest: vmlinuz-\S+ \d+ bytes, initrd \d+ bytes, modules .*vmw_vsock_virtio_transport.*, tamxd \d+ bytes") "make-guest writes the guest with the vsock modules and tamxd ($($made.Trim()))" $made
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

# 2: the programs and their libraries: ask.tmxl, stream.tmxl, par.tmxl and floats.tmxl go to /programs, sys.tmxl and guest.tmxl to /lib, so a copy on the disk older than this tree cannot stand in.
$null = Remote "mkdir programs"
$null = Remote "mkdir lib"
$ErrorActionPreference = "Continue"
& scp @scpOptions (Join-Path $root "programs\ask.tmxl") (Join-Path $root "programs\stream.tmxl") (Join-Path $root "programs\par.tmxl") (Join-Path $root "programs\floats.tmxl") "${target}:programs/" 2>&1 | Out-Null
$programsOk = ($LASTEXITCODE -eq 0)
& scp @scpOptions (Join-Path $root "lib\sys.tmxl") (Join-Path $root "lib\guest.tmxl") "${target}:lib/" 2>&1 | Out-Null
$libOk = ($LASTEXITCODE -eq 0)
$ErrorActionPreference = "Stop"
Check ($programsOk -and $libOk) "ask.tmxl, stream.tmxl, par.tmxl, floats.tmxl, sys.tmxl and guest.tmxl uploaded" ""

# 3: the machine before the guest: no guest, the shares and the free memory noted for the comparison afterwards.
$vm = Remote "vm"
Check ($vm -match "(?m)^vmx: ready") "vm names VT-x ready on the nested machine" $vm
Check ($vm -match "(?m)^no guests") "vm lists no guest before the start" $vm
$memBefore = Remote "mem"
$freeBefore = Mem-Free $memBefore
$sharesBefore = Shares-Line $memBefore
Check ($freeBefore -ge 0) "mem names the free memory before the guest ($freeBefore MiB)" $memBefore
$ask = Remote "vm ask 99999 uname"
Check ($ask -match "vm: no guest") "vm ask names a missing guest" $ask
$stream = Remote "vm stream 99999 stream 5 100"
Check ($stream -match "vm: no guest") "vm stream names a missing guest" $stream

# 4: vm start linux boots the guest to its prompt with the daemon listening; the share's size comes from the set's defaults in /vm/linux/start (M65), written by vm default and removed again at the end.
$defaults = Remote "vm default linux"
Check ($defaults -match "vm: no defaults for linux") "vm default linux names no defaults yet" $defaults
$defaults = Remote "vm default linux 512 forward 6000"
Check ($defaults -match "/vm/linux/start: 512 forward 6000") "vm default linux 512 forward 6000 writes /vm/linux/start" $defaults
$out = Remote "vm start linux"
$guestId = Started $out
Check ($guestId -ne "0") "vm start linux starts the guest" $out
$vmList = Remote "vm"
Check ($vmList -match " 5\d{5}K ") "the guest got its 512 MiB from /vm/linux/start" $vmList
$deadline = (Get-Date).AddSeconds($GuestSeconds)
do {
    Start-Sleep -Seconds 3
    $console = Remote "vm output $guestId 65536"
    if ($console -match "TamXOs guest ready" -and $console -match "tamxd: listening on vsock port 5000" -and $console -match "$prompt\s*$") { break }
} while ((Get-Date) -lt $deadline)
Check ($console -match "TamXOs guest ready") "the guest's init ran" ""
Check ($console -match "tamxd: listening on vsock port 5000") "tamxd listens on vsock port 5000" ""
Check ($console -notmatch "insmod (vsock|vmw_vsock\S*) failed") "the vsock modules loaded" ""
if ($failures -gt 0) { Finish }

# 5: vm ask by hand: uname, run echo hi and an unknown command reach the daemon; vm lists the vsock and the shared memory.
$ask = Remote "vm ask $guestId uname"
Check ($ask -match "Linux \S+ \S+ .*x86_64 GNU/Linux") "vm ask $guestId uname prints the guest's uname -a" $ask
$ask = Remote "vm ask $guestId run echo hi"
Check ($ask -match "(?m)^hi\s*$") "vm ask $guestId run echo hi prints hi" $ask
$ask = Remote "vm ask $guestId date"
Check ($ask -match "\d\d:\d\d:\d\d") "vm ask $guestId date prints the guest's time" $ask
$ask = Remote "vm ask $guestId frobnicate"
Check ($ask -match "error: unknown command") "the daemon refuses an unknown command" $ask
$vm = Remote "vm"
Check ($vm -match "vsock \d+ rx [1-9]\d* tx [1-9]\d* shm 4M id (\d+)") "vm lists the vsock with its packets and the shared memory of 4 MiB" $vm
$shmId = if ($vm -match "shm 4M id (\d+)") { $Matches[1] } else { "0" }
$mem = Remote "mem"
Check ((Shares-Line $mem) -ne $sharesBefore) "mem counts the guest's share ($(Shares-Line $mem))" $mem

# 5b: streams (M64a): vm stream prints the five frames of the daemon's stream command as lines and the end; a plain answer ends when the daemon closes the idle connection.
$stream = Remote "vm stream $guestId stream 5 100"
$lines = [regex]::Matches($stream, "(?m)^line \d+\s*$").Count
Check ($lines -eq 5 -and $stream -match "vm: stream ended, 5 frames") "vm stream $guestId stream 5 100 prints five line frames and the end ($lines lines)" $stream
$stream = Remote "vm stream $guestId uname"
Check ($stream -match "Linux \S+ \S+ .*x86_64 GNU/Linux" -and $stream -match "vm: stream ended, 1 frames") "vm stream $guestId uname prints one frame and ends when the daemon closes" $stream

# 5c: a port into the guest (M74): the set forwards port 6000 of TamXOs to 127.0.0.1:6000 in the guest, where the daemon's TCP test mode is started to listen; QEMU maps the container's port 6000 to TamXOs' for the test through QMP, a framed uname and a date on two connections at once from inside the container come back answered, the mapping goes again, and vm counts the forward.
$vm = Remote "vm"
Check ($vm -match "fwd 6000 conns 0") "vm lists the forwarded port 6000 without a connection" $vm
$null = Remote "vm ask $guestId run sh -c '/sbin/tamxd -t 6000 >/dev/null 2>&1 &'"
Start-Sleep -Seconds 1
$fwdScript = @'
exec 3<>/dev/tcp/127.0.0.1/4444 || { echo QMP-NOCONNECT; exit 1; }
qmp_wait() { local line; while IFS= read -r -t 5 line <&3; do case "$line" in '{"return"'*) return 0 ;; '{"error"'*) echo "QMP-ERROR $line"; return 1 ;; esac; done; echo QMP-TIMEOUT; return 1; }
qmp() { printf '%s\n' "$1" >&3; qmp_wait || exit 1; }
IFS= read -r -t 5 greeting <&3 || { echo QMP-NOGREETING; exit 1; }
qmp '{"execute":"qmp_capabilities"}'
qmp '{"execute":"human-monitor-command","arguments":{"command-line":"hostfwd_add net0 tcp:127.0.0.1:6000-:6000"}}'
ask() { exec 4<>/dev/tcp/127.0.0.1/6000 || { echo "connect failed"; return; }; printf "$1" >&4; timeout 5 cat <&4 | tail -c +5; echo; exec 4>&-; }
ask '\x05\x00\x00\x00uname' > /tmp/tamxos-fwd-a &
ask '\x04\x00\x00\x00date' > /tmp/tamxos-fwd-b &
wait
echo "A: $(cat /tmp/tamxos-fwd-a)"
echo "B: $(cat /tmp/tamxos-fwd-b)"
rm -f /tmp/tamxos-fwd-a /tmp/tamxos-fwd-b
qmp '{"execute":"human-monitor-command","arguments":{"command-line":"hostfwd_remove net0 tcp:127.0.0.1:6000"}}'
echo FWD-DONE
'@
$b64 = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes(($fwdScript -replace "`r", "")))
$fwd = Server "echo $b64 | base64 -d | docker exec -i tamxos-$Instance timeout 120 bash -s 2>&1"
Check ($fwd -match "A: Linux \S+ \S+ .*x86_64 GNU/Linux") "a framed uname through the container's port 6000 reached the daemon in the guest and came back" $fwd
Check ($fwd -match "B: .*\d\d:\d\d:\d\d") "a second connection at the same time got the date" $fwd
Check ($fwd -match "FWD-DONE") "QEMU's mapping of port 6000 came and went through QMP" $fwd
Start-Sleep -Seconds 2
$vm = Remote "vm"
Check ($vm -match "fwd 6000 conns 0") "the bridges went when the connections closed" $vm

# 6: the program asks a hundred times each while every core is busy, and checks the shared memory against the daemon.
$spinId = Started (Remote "start /programs/par.tmxl spin $Threads")
Check ($spinId -ne "0") "par spin $Threads started" ""
Start-Sleep -Seconds 3
$askId = Started (Remote "start /programs/ask.tmxl $guestId")
Check ($askId -ne "0") "ask.tmxl started for guest $guestId" ""
$log = Wait-Log $askId "ask: done|refused|not mapped|no shared memory" $AskSeconds
# A refusal ends the program early, so the log is read once more after its end.
Start-Sleep -Seconds 2
$log = Remote "log $askId"
$null = Remote "kill $spinId"
$spinId = "0"
Check ($log -match "ask: uname Linux \S+ \S+ .*x86_64 GNU/Linux") "the program got the guest's uname -a" $log
Check ($log -match "ask: date 100/100 run 100/100 in (\d+) ms") "the program got 100 answers to date and 100 to run echo hi under load ($(if ($log -match 'in (\d+) ms') { $Matches[1] } else { '?' }) ms)" $log
Check ($log -match "ask: share $shmId mapped 4096 KiB") "the program mapped the guest's share $shmId" $log
Check ($log -match "ask: sum (\d+) own (\d+) equal" -and $Matches[1] -eq $Matches[2]) "the daemon's sum equals the program's" $log
Check ($log -match "ask: fill seen") "the program sees the bytes the daemon filled" $log
Check ($log -notmatch "refused") "no request was refused" $log
Check ($log -match "ask: long request 16009 bytes, echo 16000 bytes whole") "a request of 16009 bytes went out in pieces and the daemon echoed it whole (M72)" $log
$ps = Remote "ps"
Check ($ps -match "(?m)^\s*$askId \S+\s+done 0\s") "ask.tmxl ended as done 0" $ps
$askId = "0"

# 6b: a program reads a stream through guest_open and guest_read until its end frame (twenty frames 20 ms apart), and its closed handle reads no more.
$streamId = Started (Remote "start /programs/stream.tmxl $guestId")
Check ($streamId -ne "0") "stream.tmxl started for guest $guestId" ""
$log = Wait-Log $streamId "stream: \d+ frames|refused|still reads" 60
Check ($log -match "stream: first line \d+") "the program got the first frame" $log
Check ($log -match "stream: 20 frames, \d+ bytes in (\d+) ms" -and [int]$Matches[1] -ge 300) "the program read 20 frames until the end ($(if ($log -match 'bytes in (\d+) ms') { $Matches[1] } else { '?' }) ms)" $log
Start-Sleep -Seconds 1
$ps = Remote "ps"
Check ($ps -match "(?m)^\s*$streamId \S+\s+done 0\s") "stream.tmxl ended as done 0" $ps
$streamId = "0"

# 6c: floating point beside the guest (0.74.0): sixteen threads under four rounding modes share the cores with the guest's slices, whose fxrstor loads the guest's own state, and still match the sums of one thread.
$floatsId = Started (Remote "start /programs/floats.tmxl 16")
Check ($floatsId -ne "0") "floats.tmxl started beside the guest" ""
$floatsLog = Wait-Log $floatsId "floats: \d+ threads" 120
Start-Sleep -Seconds 1
$ps = Remote "ps"
Check ($floatsLog -match "floats: 16 threads, 0 wrong" -and $ps -match "(?m)^\s*$floatsId \S+\s+done 0\s") "sixteen threads beside the guest kept their floating-point state" "$floatsLog$ps"

# 7: vm stop ends it all: no guest, no share, the memory back within 2 MiB, the card no longer promiscuous.
$stop = Remote "vm stop $guestId"
Check ($stop -match "stopped $guestId") "vm stop $guestId ends the guest" $stop
$deadline = (Get-Date).AddSeconds(15)
do {
    $vm = Remote "vm"
    if ($vm -match "(?m)^no guests") { break }
    Start-Sleep -Seconds 1
} while ((Get-Date) -lt $deadline)
Check ($vm -match "(?m)^no guests") "vm lists no guest after the stop" $vm
$defaults = Remote "vm default linux none"
Check ($defaults -match "removed /vm/linux/start") "vm default linux none removes the defaults again" $defaults
$stoppedId = $guestId
if ($vm -match "(?m)^no guests") { $guestId = "0" }
$ask = Remote "vm ask $stoppedId uname"
Check ($ask -match "vm: no guest") "vm ask names the ended guest as missing" $ask
$memAfter = Remote "mem"
$freeAfter = Mem-Free $memAfter
Check ((Shares-Line $memAfter) -eq $sharesBefore) "the shares are as before ('$sharesBefore')" $memAfter
Check ($freeAfter -ge 0 -and [Math]::Abs($freeAfter - $freeBefore) -le 2) "the memory came back ($freeBefore MiB free before, $freeAfter after)" "$memBefore`n$memAfter"
Check ($memAfter -notmatch "(?m)^guests:") "mem holds no frames of guests afterwards" $memAfter
$net = Remote "net"
Check ($net -match "promisc off") "net shows the card no longer promiscuous" $net
$version = Remote "version"
Check ($version -match "TamXOs \d+\.\d+\.\d+") "version answers at the end" $version

Finish
