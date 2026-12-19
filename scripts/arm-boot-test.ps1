# Builds tamxos-arm.toml with the seed and boots the image in QEMU's virt machine on the developer machine, entered at EL2 and at EL1 and in three memory sizes, and checks the boot lines up to the kernel's shell on the serial console, the cores PSCI starts, the PCIe devices with a virtio disk, virtio-net or e1000, the keys from fw_cfg, a login over SSH, the ramfb screen and the reports of the USB keyboard and tablet, its commands, programs written over the console onto the disk and started and run on the cores, a core's restart after a fault, a fresh session after exit, files kept over a reboot, and poweroff (M88a to M90a, ADR 0132 to ADR 0138).
param(
    [string]$Tamxlc = "",
    [int]$TimeoutSeconds = 40
)

$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..")
if ($Tamxlc -eq "") { $Tamxlc = Join-Path $root "seed\target\release\tamxlc.exe" }
if (-not (Test-Path $Tamxlc)) { throw "no seed at $Tamxlc; run cargo build --release in seed" }

# The QEMU for AArch64 as tamxlc run --target aarch64 finds it: TAMXLC_QEMU, the path, then the installer's folder.
$qemu = $env:TAMXLC_QEMU
if (-not $qemu) {
    $found = Get-Command qemu-system-aarch64 -ErrorAction SilentlyContinue
    $qemu = if ($found) { $found.Source } else { "C:\Program Files\qemu\qemu-system-aarch64.exe" }
}
if (-not (Test-Path $qemu)) { throw "no qemu-system-aarch64 at $qemu; set TAMXLC_QEMU" }
$version = [regex]::Match((Get-Content (Join-Path $root "kernel\main.tmxl") -Raw), 'const VERSION: str = "([^"]+)"').Groups[1].Value

$work = Join-Path ([IO.Path]::GetTempPath()) "tamxos-arm-boot-$PID"
New-Item -ItemType Directory -Force $work | Out-Null

# The keys QEMU hands over through fw_cfg: the host key's seed and tam's key from the .env, without the password, so the console opens without a login; SSH logs in with the key site.env names.
$keys = Join-Path $work "keys.env"
$envFile = Join-Path $root ".env"
$keyLines = if (Test-Path $envFile) { @(Get-Content $envFile | Where-Object { $_ -match '^TAMXOS_(HOST_SEED|AUTHORIZED_KEY)=' }) } else { @() }
if ($keyLines.Count -ne 2) { throw "the .env needs TAMXOS_HOST_SEED and TAMXOS_AUTHORIZED_KEY; run scripts/init-env.ps1" }
[IO.File]::WriteAllText($keys, (($keyLines -join "`n") + "`n"))
$siteEnv = Join-Path $root "scripts\site.env"
$sshKey = if (Test-Path $siteEnv) { (@(Get-Content $siteEnv | Where-Object { $_ -match '^TAMXOS_SSH_KEY=' }) -replace '^TAMXOS_SSH_KEY=', '') | Select-Object -First 1 } else { $null }
if (-not $sshKey -or -not (Test-Path $sshKey)) { throw "scripts/site.env needs TAMXOS_SSH_KEY, the key for tam" }
$failed = 0
function Check([bool]$ok, [string]$what, [string]$log) {
    if ($ok) { return }
    $script:failed++
    Write-Output "FAIL: $what"
    if ($log -ne "") { Write-Output ("  " + (($log.Trim() -split "`n" | Select-Object -Last 12) -join "`n  ")) }
}

# A free TCP port of the loopback.
function Get-FreePort {
    $probe = New-Object Net.Sockets.TcpListener([Net.IPAddress]::Loopback, 0)
    $probe.Start()
    $port = $probe.LocalEndpoint.Port
    $probe.Stop()
    return $port
}

# QEMU's serial port is a TCP server on a free port of the loopback; QEMU waits for the connection before it starts.
function Start-Arm([string]$machine, [int]$mib, [int]$cpus, [string]$image, [string[]]$devices) {
    $port = Get-FreePort
    $qemuArgs = @("-M", $machine, "-cpu", "cortex-a72", "-smp", "$cpus", "-m", "$mib", "-nodefaults", "-display", "none",
        "-serial", "tcp:127.0.0.1:$($port),server=on,wait=on", "-kernel", "`"$image`"") + $devices
    $p = Start-Process -FilePath $qemu -ArgumentList $qemuArgs -PassThru -NoNewWindow -RedirectStandardError (Join-Path $work "qemu-err.txt")
    $client = $null
    $deadline = (Get-Date).AddSeconds(10)
    while (-not $client -and (Get-Date) -lt $deadline -and -not $p.HasExited) {
        try { $client = New-Object Net.Sockets.TcpClient("127.0.0.1", $port) } catch { Start-Sleep -Milliseconds 100 }
    }
    if (-not $client) { if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }; return $null }
    $stream = $client.GetStream()
    return @{ Process = $p; Client = $client; Stream = $stream; Text = (New-Object Text.StringBuilder); Mark = 0 }
}

# Reads what came until the text after the mark, with the shell's erasures applied, matches pattern or the time runs out; true on a match.
function Read-Until($s, [string]$pattern, [int]$seconds) {
    $buf = New-Object byte[] 65536
    $deadline = (Get-Date).AddSeconds($seconds)
    while ($true) {
        $text = Get-Since $s
        if ($text -match $pattern) { return $true }
        if ((Get-Date) -ge $deadline) { return $false }
        if ($s.Stream.DataAvailable) {
            $n = $s.Stream.Read($buf, 0, $buf.Length)
            if ($n -le 0) { return $false }
            [void]$s.Text.Append([Text.Encoding]::ASCII.GetString($buf, 0, $n))
        } elseif ($s.Process.HasExited) {
            return (Get-Since $s) -match $pattern
        } else {
            Start-Sleep -Milliseconds 20
        }
    }
}

# The text after the mark without CR, where each backspace takes the byte before it.
function Get-Since($s) {
    $text = $s.Text.ToString().Substring($s.Mark) -replace "`r", ""
    while ($text -match "[^\x08\n]\x08") { $text = $text -replace "[^\x08\n]\x08", "" }
    return $text
}

# Types the bytes and returns the answer up to the next prompt, without the echoed line and the prompt.
$prompt = "tamxos:/# $"
function Invoke-Arm($s, [string]$typed) {
    $s.Mark = $s.Text.Length
    $bytes = [Text.Encoding]::ASCII.GetBytes($typed + "`r")
    $s.Stream.Write($bytes, 0, $bytes.Length)
    if (-not (Read-Until $s "\n$prompt" 30)) { return "(no prompt)" }
    $lines = (Get-Since $s) -split "`n"
    if ($lines.Count -lt 3) { return "" }
    return ($lines[1..($lines.Count - 2)] -join "`n")
}

# Sends QMP commands to the port and gives each answer, skipping QEMU's events.
function Invoke-Qmp([int]$port, [string[]]$commands) {
    $c = New-Object Net.Sockets.TcpClient("127.0.0.1", $port)
    $r = New-Object IO.StreamReader($c.GetStream())
    $w = New-Object IO.StreamWriter($c.GetStream())
    $w.AutoFlush = $true
    [void]$r.ReadLine()
    $answers = @()
    foreach ($cmd in @('{"execute":"qmp_capabilities"}') + $commands) {
        if ($cmd.StartsWith("sleep ")) { Start-Sleep -Milliseconds ([int]$cmd.Substring(6)); continue }
        $w.WriteLine($cmd)
        do { $line = $r.ReadLine() } while ($line -and $line -match '^\{"event"')
        $answers += $line
    }
    $c.Close()
    return $answers
}

# The QMP events of a left click of the tablet at x, y of the 1280x800 screen.
function Get-ClickEvents([int]$x, [int]$y) {
    $ax = [int]($x * 32767 / 1280)
    $ay = [int]($y * 32767 / 800)
    # The comma binds before +, so the joined line stands in parentheses.
    return @(
        ('{"execute":"input-send-event","arguments":{"events":[{"type":"abs","data":{"axis":"x","value":' + $ax + '}},{"type":"abs","data":{"axis":"y","value":' + $ay + '}}]}}'),
        "sleep 200",
        '{"execute":"input-send-event","arguments":{"events":[{"type":"btn","data":{"down":true,"button":"left"}}]}}',
        "sleep 100",
        '{"execute":"input-send-event","arguments":{"events":[{"type":"btn","data":{"down":false,"button":"left"}}]}}')
}

function Stop-Arm($s) {
    if (-not $s) { return }
    $s.Client.Close()
    if (-not $s.Process.HasExited) { Stop-Process -Id $s.Process.Id -Force }
    $s.Process.WaitForExit()
}

# The lines up to the first prompt: the boot, the selftests and the session's start.
function Test-Boot([string]$log, $run, [string]$what) {
    $size = "0x{0:X16}" -f ([uint64]$run.MiB * 1MB)
    Check ($log -match "(?m)^kernel: entered kmain\nkernel: firmware device tree$") "kmain runs on the BootInfo made from the device tree $what" $log
    Check ($log -match "(?m)^kernel: device tree of \d+ bytes at 0x[0-9A-F]{16}$") "the boot opens the device tree $what" $log
    Check ($log -match "(?m)^kernel: uart pl011 at 0x0000000009000000 size 0x0000000000001000$") "stdout-path names the PL011 $what" $log
    Check ($log -match "(?m)^kernel: vectors at 0x[0-9A-F]{13}[08]00 size 0x0000000000000800$") "VBAR_EL1 holds a table on a 2 KiB boundary $what" $log
    Check ($log -match "(?m)^kernel: memory at 0x0000000040000000 size $size$") "the memory node gives $($run.MiB) MiB $what" $log
    Check ($log -match "(?m)^kernel: reserved at 0x[0-9A-F]{16} size 0x[0-9A-F]{16}$") "the device tree's own bytes are reserved $what" $log
    $frames = 0
    if ($log -match "(?m)^kernel: pmm has (\d+) of (\d+) frames free$") {
        $free = [long]$Matches[1]
        $frames = [long]$Matches[2]
        Check ($frames -le $run.MiB * 256 -and $frames -ge $run.MiB * 256 - 1024 -and $free -lt $frames -and $free -gt $frames - 65536) "pmm counts $free of $frames frames for $($run.MiB) MiB $what" $log
    } else {
        Check $false "pmm reports its frames $what" $log
    }
    Check ($log -match "(?m)^kernel: machine linux,dummy-virt, cpu arm,cortex-a72, midr 0x[0-9a-f]{16}$") "the boot names the board and the processor $what" $log
    Check ($log -match "(?m)^kernel: psci through $($run.Psci)$") "PSCI goes through $($run.Psci) $what" $log
    Check ($log -match "(?m)^kernel: clock pl031 at 0x0000000009010000 size 0x0000000000001000$") "the PL031 is the clock $what" $log
    Check ($log -match "(?m)^kernel: fw_cfg at 0x0000000009020000 size 0x0000000000000018$") "fw_cfg's registers come from the device tree $what" $log
    Check ($log -match "(?m)^pci: msi through the gicv2m frame at 0x0000000008020000, 64 spis from 80$") "MSIs go through the GICv2m frame $what" $log
    Check ($log -match "(?m)^pci: i/o window at 0x000000003eff0000 size 0x0000000000010000\npci: memory window at 0x0000000010000000 size 0x000000002eff0000$") "the host bridge's I/O and memory windows come from its ranges $what" $log
    if ($log -match "(?m)^pci: host bridge ecam at 0x0000004010000000 for buses 0 to 15, (\d+) functions, (\d+) bars assigned$") {
        Check ([int]$Matches[1] -eq $run.Functions -and ([int]$Matches[2] -gt 0) -eq ($run.Functions -gt 1)) "the scan finds $($run.Functions) functions and assigns their BARs $what" $log
    } else {
        Check $false "the ECAM host bridge of the device tree answers $what" $log
    }
    if ($run.Disk) {
        Check ($log -match "(?m)^kernel: virtio-blk with 524288 sectors$" -and $log -match "(?m)^kernel: root disk vd0 \(virtio, 524288 sectors\)$") "the virtio disk on its legacy I/O BAR is the root disk $what" $log
    }
    if ($run.Nic -eq "virtio-net") {
        Check ($log -match "(?m)^net: nic virtio-net mac 52:54:00:12:34:56$") "virtio-net comes up $what" $log
    } elseif ($run.Nic -eq "e1000") {
        Check ($log -match "(?m)^net: nic e1000 82540EM mac 52:54:00:12:34:56 polled$") "the e1000 on its memory BAR comes up $what" $log
    }
    if ($run.Nic -ne "") {
        Check ($log -match "(?m)^net: dhcp 10\.0\.2\.15/24 gateway 10\.0\.2\.2 dns 10\.0\.2\.3 lease \d+ s from 10\.0\.2\.2$") "DHCP gives QEMU's address $what" $log
        Check ($log -match "(?m)^keys: fw_cfg, host key from fw_cfg, 1 authorized key, password off$") "the keys come through fw_cfg $what" $log
    }
    if ($run.Screen) {
        Check ($log -match "(?m)^kernel: ramfb screen 1280x800 at 0x[0-9a-f]{16}$" -and $log -match "(?m)^kernel: desktop drawn$") "ramfb shows the desktop $what" $log
        Check ($log -match "(?m)^usb: xhci 1b36:000d ports 8 slots 16 msi$" -and $log -match "(?m)^usb: keyboard 0627:0001 on xhci0 port \d+$" -and $log -match "(?m)^usb: tablet 0627:0001 on xhci0 port \d+$") "the xHCI with MSI finds the keyboard and the tablet $what" $log
    }
    Check ($log -match "(?m)^kernel: data not executable, code read-only$" -and $log -match "(?m)^kernel: paging uses kernel-owned tables$") "the kernel loads and hardens its own page tables $what" $log
    if ($run.MiB -gt 3072) {
        $high = $run.MiB - 3072
        Check ($log -match "(?m)^kernel: memory above 4 GiB: $high MiB$") "the RAM above 4 GiB is mapped $what" $log
    }
    Check ($log -match "(?m)^kernel: gic v2 distributor at 0x0000000008000000 size 0x0000000000010000\nkernel: gic has \d+ interrupts$") "the GIC of the device tree starts $what" $log
    Check ($log -match "(?m)^kernel: timer at \d+ kHz, ticks at 100 Hz in 10 steps on irq 27$") "the virtual timer ticks on PPI 11 $what" $log
    Check ($log -match "(?m)^kernel: uart receives on irq 33\nkernel: the serial port is the console\nkernel: interrupts enabled$") "the UART receives on SPI 1 as the console $what" $log
    Check ($log -match "(?m)^kernel: \d+ process slots, windows of \d+ GiB from 0xffff800000000000$") "the process table and its windows are set up $what" $log
    if (-not $run.Disk) {
        Check ($log -match "(?m)^kernel: no disk, the console opens a session without a password and nothing is kept$") "without a disk the console needs no password $what" $log
        if ($log -match "(?m)^kernel: pmm has \d+ of (\d+) frames free$") {
            $ram = [math]::Min([math]::Floor([double]$Matches[1] * 4096 / 8 / 1MB), 256)
            Check ($log -match "(?m)^kernel: files on a RAM disk of $ram MiB, gone at power off$") "the files go to a RAM disk of $ram MiB $what" $log
        }
    }
    foreach ($t in @("vectors", "nx", "gic", "timer", "pmm", "pmm-high", "paging", "xhci", "usb", "tcp", "random", "ssh", "remote")) {
        Check ($log -match "(?m)^selftest: $t ok$") "the $t selftest passes $what" $log
    }
    if ($run.Cpus -gt 1) {
        Check ($log -match "(?m)^smp: $($run.Cpus) cpus, started in \d+ ms$") "PSCI starts $($run.Cpus) cores $what" $log
        Check ($log -match "(?m)^selftest: smp ok$") "every core answers the probe through its mailbox $what" $log
    } else {
        Check ($log -match "(?m)^smp: 1 cpu \(one in the device tree\)$" -and $log -match "(?m)^selftest: smp skipped, one in the device tree$") "one core keeps the single-core scheduler $what" $log
    }
    if ($run.Functions -gt 1) {
        foreach ($t in @("pci", "nic", "disk", "fs", "link", "icmp")) {
            Check ($log -match "(?m)^selftest: $t ok$") "the $t selftest passes $what" $log
        }
        $summary = "21 checks"
    } else {
        foreach ($t in @("pci", "nic", "disk", "fs")) {
            Check ($log -match "(?m)^selftest: $t skipped, no pci$") "the $t selftest is skipped without a PCI device $what" $log
        }
        $summary = if ($run.Cpus -gt 1) { "15 checks, 6 skipped" } else { "14 checks, 7 skipped" }
    }
    Check ($log -match "(?m)^selftest: serror ok$") "no bus error is pending at boot $what" $log
    Check ($log -match "(?m)^SELFTEST OK \($summary\)$") "every selftest passes or is skipped $what" $log
    Check ($log -match "(?m)^TamXOs $([regex]::Escape($version)) booted$") "TamXOs $version booted $what" $log
    if ($run.Disk) {
        Check ($log -match "(?m)^TamXOs shell\. Type help\.\n$prompt") "the serial console opens the kernel's shell $what" $log
    } else {
        Check ($log -match "(?m)^TamXOs shell\. Type help\.\nNo disk was found, so nothing is kept: disks, usb, pci and bootlog show why\.\n$prompt") "the serial console opens the kernel's shell $what" $log
    }
    return $frames
}

# Writes a program onto the RAM disk line by line with append, without its comments and blank lines; true when every line was appended.
function Send-File($s, [string]$name, [string[]]$lines) {
    foreach ($l in $lines) {
        $t = $l.Trim()
        if ($t -eq "" -or $t.StartsWith("--")) { continue }
        $at = $t.IndexOf(" -- ")
        if ($at -gt 0 -and -not $t.Substring(0, $at).Contains('"')) { $t = $t.Substring(0, $at).TrimEnd() }
        $answer = Invoke-Arm $s "append $name $t"
        if ($answer -notmatch "^appended \d+ bytes to $([regex]::Escape($name))$") { return $false }
    }
    return $true
}

# Starts a program and gives its id, 0 when it did not start.
function Start-Program($s, [string]$line) {
    $answer = Invoke-Arm $s "start $line"
    if ($answer -match "(?m)^started (\d+) ") { return [int]$Matches[1] }
    return 0
}

# Asks ps until the process id shows a state matching pattern, at most seconds long; the last answer.
function Wait-State($s, [int]$id, [string]$pattern, [int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    while ($true) {
        $answer = Invoke-Arm $s "ps"
        if ($answer -match "(?m)^ +$id tam +$pattern") { return $answer }
        if ((Get-Date) -ge $deadline) { return $answer }
        Start-Sleep -Milliseconds 500
    }
}

Push-Location $root
try {
    $build = & $Tamxlc build tamxos-arm.toml --out $work 2>&1 | Out-String
    $image = Join-Path $work "tamxos-arm.img"
    if ($build -notmatch "wrote .*tamxos-arm\.img \((\d+) bytes: loader (\d+) bytes, kernel (\d+) bytes\)" -or -not (Test-Path $image)) {
        Write-Output "FAIL: the seed builds tamxos-arm.toml"
        Write-Output $build.Trim()
        exit 1
    }
    Write-Output "OK: the seed builds tamxos-arm.img with $($Matches[1]) bytes, loader $($Matches[2]) and kernel $($Matches[3])"

    $runs = @(
        @{ Name = "at EL2 with 2 GiB and 4 cores"; Machine = "virt,virtualization=on"; MiB = 2048; Cpus = 4; Psci = "smc"; Full = $true; Disk = $true; Nic = "virtio-net"; Screen = $true; Functions = 4 },
        @{ Name = "at EL1 with 1 GiB and 2 cores"; Machine = "virt"; MiB = 1024; Cpus = 2; Psci = "hvc"; Full = $false; Disk = $true; Nic = "e1000"; Screen = $false; Functions = 3 },
        @{ Name = "at EL2 with 4 GiB and 1 core"; Machine = "virt,virtualization=on"; MiB = 4096; Cpus = 1; Psci = "smc"; Full = $false; Disk = $false; Nic = ""; Screen = $false; Functions = 1 }
    )
    foreach ($run in $runs) {
        $what = $run.Name
        $before = $script:failed
        # Each run's disk starts blank, which TamXOs formats; SSH and QMP listen on free ports of the loopback.
        $devices = @()
        if ($run.Disk) {
            $disk = Join-Path $work "disk.img"
            $f = [IO.File]::Create($disk)
            $f.SetLength(256MB)
            $f.Close()
            $devices += @("-drive", "if=none,id=d0,format=raw,file=$disk", "-device", "virtio-blk-pci,drive=d0")
        }
        $sshPort = Get-FreePort
        if ($run.Nic -ne "") {
            $card = if ($run.Nic -eq "virtio-net") { "virtio-net-pci" } else { $run.Nic }
            $devices += @("-netdev", "user,id=n0,hostfwd=tcp:127.0.0.1:$($sshPort)-:22", "-device", "$card,netdev=n0", "-fw_cfg", "name=opt/tamxos/keys,file=$keys")
        }
        $qmpPort = Get-FreePort
        if ($run.Screen) {
            $devices += @("-device", "ramfb", "-device", "qemu-xhci", "-device", "usb-kbd", "-device", "usb-tablet", "-qmp", "tcp:127.0.0.1:$($qmpPort),server=on,wait=off")
        }
        $s = Start-Arm $run.Machine $run.MiB $run.Cpus $image $devices
        if (-not $s) { Check $false "QEMU starts with its serial port $what" ""; continue }
        $frames = 0
        try {
            $booted = Read-Until $s "\n$prompt|halting|halted|SELFTEST FAIL" ($TimeoutSeconds * 2)
            $log = Get-Since $s
            Check ($booted -and $log -match "\n$prompt") "the boot reaches the shell's prompt $what" $log
            $frames = Test-Boot $log $run $what

            $answer = Invoke-Arm $s "version"
            Check ($answer -eq "TamXOs $version") "version answers TamXOs $version $what" $answer
            $answer = Invoke-Arm $s "machine"
            Check ($answer -match "(?m)^firmware: device tree$" -and $answer -match "(?m)^cores: $($run.Cpus)$" -and $answer -match "(?m)^vmx: no$") "machine names the device tree and $($run.Cpus) cores $what" $answer
            $answer = Invoke-Arm $s "mem"
            if ($answer -match "(?m)^memory: (\d+) MiB usable, (\d+) MiB free, level green$") {
                Check ([long]$Matches[1] -ge $run.MiB - 4 -and [long]$Matches[2] -lt [long]$Matches[1]) "mem counts $($run.MiB) MiB $what" $answer
            } else {
                Check $false "mem answers $what" $answer
            }
            $answer = Invoke-Arm $s "whoami"
            Check ($answer -eq "tam") "the session is tam's $what" $answer

            if ($run.Full) {
                $ssh = (& ssh -i $sshKey -p $sshPort -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=NUL -o ConnectTimeout=20 tam@127.0.0.1 "version" 2>&1 | Out-String) -replace "`r", ""
                Check ($ssh -match "(?m)^TamXOs $([regex]::Escape($version))$") "tam logs in over SSH with the key from fw_cfg $what" $ssh
                # The screen shows the local login; a key and a move of the tablet reach their drivers, whose first reports go to the serial console.
                $shot = Join-Path $work "screen.png"
                $s.Mark = $s.Text.Length
                $qmp = Invoke-Qmp $qmpPort ((Get-ClickEvents 640 600) + @('{"execute":"send-key","arguments":{"keys":[{"type":"qcode","data":"esc"}]}}', ('{"execute":"screendump","arguments":{"filename":"' + ($shot -replace '\\', '/') + '","format":"png"}}')))
                $reports = Read-Until $s "usb: first keyboard report from 0627:0001 [^\n]*\n" 20
                $log = Get-Since $s
                Check ($reports -and $log -match "usb: first tablet report from 0627:0001 ") "a key and the tablet reach the USB drivers through the xHCI $what" ("$($qmp -join "`n")`n$log")
                $png = if (Test-Path $shot) { [IO.File]::ReadAllBytes($shot) } else { @() }
                Check ($png.Count -gt 1000 -and $png[1] -eq 0x50 -and $png[2] -eq 0x4E -and $png[3] -eq 0x47) "QEMU shows the ramfb screen $what" ("$($qmp -join "`n")")
                $answer = Invoke-Arm $s "help"
                Check ($answer -match "(?m)^  poweroff +turn the machine off half a second later; admins$" -and $answer -match "(?m)^  start ") "help lists the kernel's commands $what" $answer
                $first = Invoke-Arm $s "uptime"
                Start-Sleep -Milliseconds 1500
                $second = Invoke-Arm $s "uptime"
                if ($first -match "^up (\d+) s \((\d+) ticks\)$") {
                    $t1 = [long]$Matches[2]
                    if ($second -match "^up (\d+) s \((\d+) ticks\)$") {
                        Check ([long]$Matches[2] -ge $t1 + 100) "uptime advances by the timer's 100 Hz $what" "$first`n$second"
                    } else { Check $false "uptime answers twice $what" $second }
                } else { Check $false "uptime answers $what" $first }
                $answer = Invoke-Arm $s "ticks"
                Check ($answer -match "^\d+$" -and [long]$answer -gt 100) "ticks answers the count $what" $answer
                $today = (Get-Date).ToUniversalTime()
                $answer = Invoke-Arm $s "date"
                $dates = @($today.AddMinutes(-1).ToString("yyyy-MM-dd"), $today.AddMinutes(1).ToString("yyyy-MM-dd"))
                Check ($answer -match "^(\d{4}-\d{2}-\d{2}) \d{2}:\d{2}:\d{2} \+00:00$" -and $dates -contains $Matches[1]) "date reads the PL031 $what" $answer
                $answer = Invoke-Arm $s "echo hello  aarch64"
                Check ($answer -eq "hello  aarch64") "echo prints its text $what" $answer
                $answer = Invoke-Arm $s "frobnicate"
                Check ($answer -eq "unknown command: frobnicate") "an unknown command is named $what" $answer
                $answer = Invoke-Arm $s ("verx" + [char]127 + "sion")
                Check ($answer -eq "TamXOs $version") "delete erases the last byte $what" $answer
                $answer = Invoke-Arm $s "echo up again"
                $answer = Invoke-Arm $s ([string][char]27 + "[A")
                Check ($answer -eq "up again") "the arrow up brings the last line back $what" $answer
                $s.Mark = $s.Text.Length
                $bytes = [Text.Encoding]::ASCII.GetBytes("cores fault 2`r")
                $s.Stream.Write($bytes, 0, $bytes.Length)
                $restarted = Read-Until $s "smp: cpu 2 stopped after vector 37 at 0x[0-9a-f]{16}\n(.|\n)*smp: cpu 2 started again, restart 1\n" 20
                Check $restarted "a fault in a core's own code turns it off through PSCI, and CPU_ON starts it again $what" (Get-Since $s)
                $answer = Invoke-Arm $s ""
                $answer = Invoke-Arm $s "cores"
                Check ($answer -match "(?m)^cpu2 apic \d+ idle 0% restarts 1 ") "cores counts the restart $what" $answer
                $answer = Invoke-Arm $s "ls"
                Check ($answer -match "(?m)^etc/users +\d+$" -and $answer -match "(?m)^\d+ files, \d+/\d+ blocks$") "ls lists the disk $what" $answer

                $sent = (Send-File $s "hello.tmxl" (Get-Content (Join-Path $root "programs\hello.tmxl"))) -and
                    (Send-File $s "floats.tmxl" (Get-Content (Join-Path $root "programs\floats.tmxl"))) -and
                    (Send-File $s "par.tmxl" (Get-Content (Join-Path $root "programs\par.tmxl"))) -and
                    (Send-File $s "zero.tmxl" @("proc kmain(u: u64) -> u64 in boot", "var z = u", "return 5 / z", "end")) -and
                    (Send-File $s "index.tmxl" @("static a : [u64; 4]", "proc kmain(u: u64) -> u64 in boot", "return a[u + 9]", "end")) -and
                    (Send-File $s "far.tmxl" @("static a : [u8; 16]", "proc kmain(u: u64) -> u64 in boot", "p = &a[0]", "return p[u + 1099511627776] as u64", "end")) -and
                    (Send-File $s "forever.tmxl" @("proc kmain(u: u64) -> u64 in boot", "var n: u64 = u", "loop", "n <- n + 1", "end", "return n", "end"))
                Check $sent "append writes the programs onto the disk $what" ""
                $answer = Invoke-Arm $s "cores"
                Check ($answer -match "(?m)^cpu1 apic \d+ idle " -and $answer -match "(?m)^cpu3 apic \d+ idle ") "cores lists the started cores idle $what" $answer
                $id = Start-Program $s "hello.tmxl a b"
                $answer = Wait-State $s $id "done 7" 20
                Check ($id -gt 0 -and $answer -match "(?m)^ +$id tam +done 7 +\d+% +\d+K hello  cpu[1-3]$") "hello runs on a core at EL1 and ends with 7 $what" $answer
                $answer = Invoke-Arm $s "log $id"
                Check ($answer -match "(?m)^hello from a process$" -and $answer -match "(?m)^args: a b$") "its log holds what it wrote through the gate $what" $answer
                $answer = Invoke-Arm $s "run hello.tmxl"
                Check ($answer -match "(?m)^hello from a process$" -and $answer -match "(?m)^result: 7$") "run calls it in the run area $what" $answer
                $id = Start-Program $s "floats.tmxl 8"
                $answer = Wait-State $s $id "done" 90
                $log = Invoke-Arm $s "log $id"
                Check ($log -match "(?m)^floats: 8 threads, 0 wrong, sums ") "eight threads keep their floating point under preemption on the cores $what" "$answer`n$log"
                $id = Start-Program $s "par.tmxl count 8 10000"
                $answer = Wait-State $s $id "done" 60
                $log = Invoke-Arm $s "log $id"
                Check ($log -match "(?m)^par: count 80000 of 80000 on 8 threads ok$") "eight threads count under one lock on the cores $what" "$answer`n$log"
                $id = Start-Program $s "par.tmxl sum 1000000"
                $answer = Wait-State $s $id "done" 60
                $log = Invoke-Arm $s "log $id"
                Check ($log -match "(?m)^par: sum \d+ ok, one thread \d+ ms, 4 cores \d+ ms$") "a sum split over the four cores agrees with one thread $what" "$answer`n$log"
                $zero = Start-Program $s "zero.tmxl"
                $index = Start-Program $s "index.tmxl"
                $far = Start-Program $s "far.tmxl"
                $answer = Wait-State $s $far "bounds" 20
                Check ($answer -match "(?m)^ +$zero tam +fault " -and $answer -match "(?m)^ +$index tam +index " -and $answer -match "(?m)^ +$far tam +bounds ") "a division by zero, a failed index check and a pointer far outside end their programs $what" $answer
                $answer = Invoke-Arm $s "log $index"
                Check ($answer -eq "fault: index 9 out of range 4 at index.tmxl:3") "the index gate names the failed check $what" $answer
                $answer = Invoke-Arm $s "run forever.tmxl"
                Check ($answer -match "(?m)^timeout after 10 s$") "the watchdog ends a run program after 10 s $what" $answer
                $spin = Start-Program $s "par.tmxl spin"
                $answer = Wait-State $s $spin "\S+ +[2-9]\d\d%" 30
                $up = Invoke-Arm $s "uptime"
                Check ($spin -gt 0 -and $answer -match "(?m)^ +$spin tam +\S+ +[2-9]\d\d% " -and $up -match "^up \d+ s") "a program spinning on every core takes its slices while the shell answers $what" "$answer`n$up"
                $answer = Invoke-Arm $s "kill $spin"
                $state = Wait-State $s $spin "killed" 10
                Check ($answer -eq "killed $spin" -and $state -match "(?m)^ +$spin tam +killed ") "kill ends it $what" "$answer`n$state"

                $s.Mark = $s.Text.Length
                $bytes = [Text.Encoding]::ASCII.GetBytes("exit`r")
                $s.Stream.Write($bytes, 0, $bytes.Length)
                $fresh = Read-Until $s "exit\n(.|\n)*TamXOs shell\. Type help\.\n(.|\n)*$prompt" 10
                Check $fresh "exit opens a fresh session $what" (Get-Since $s)

                $s.Mark = $s.Text.Length
                $bytes = [Text.Encoding]::ASCII.GetBytes("reboot`r")
                $s.Stream.Write($bytes, 0, $bytes.Length)
                $again = Read-Until $s "rebooting\n(.|\n)*kernel: entered kmain\n(.|\n)*SELFTEST OK(.|\n)*TamXOs shell(.|\n)*\n$prompt" ($TimeoutSeconds * 2)
                Check $again "reboot restarts the machine through PSCI $what" (Get-Since $s)
                $answer = Invoke-Arm $s "ls"
                Check ($answer -match "(?m)^hello\.tmxl +\d+$" -and $answer -match "(?m)^par\.tmxl +\d+$") "the programs are still on the disk after the reboot $what" $answer
            }

            $s.Mark = $s.Text.Length
            $bytes = [Text.Encoding]::ASCII.GetBytes("poweroff`r")
            $s.Stream.Write($bytes, 0, $bytes.Length)
            $off = Read-Until $s "powering off\n" 10
            $exited = $s.Process.WaitForExit(10000)
            Check ($off -and $exited) "poweroff turns QEMU off through PSCI $what" (Get-Since $s)
        } finally {
            Stop-Arm $s
        }
        if ($script:failed -eq $before) { Write-Output "OK: TamXOs boots on aarch64 $what to the kernel's shell, pmm with $frames frames" }
    }
} finally {
    Pop-Location
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
if ($failed -ne 0) {
    Write-Output "FAIL: $failed checks failed"
    exit 1
}
Write-Output "OK: every boot of TamXOs on aarch64 passed"
exit 0
