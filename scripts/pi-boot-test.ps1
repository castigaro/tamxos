# Builds tamxos-pi.toml and the SD card with the seed, its setup block holding a password drawn for this run, and boots the Pi's image in QEMU's raspi4b machine on the developer machine with the card attached and the device tree of the Pi's firmware; checks the boot lines up to the login on the mini UART, the bus addresses translated through the device tree's ranges, the card as the root disk with TamFS and /boot, the four cores of the spin table, the TamFS partition that write-stick.ps1 grows to a card of 2 GiB, the watchdog, the screen of the firmware's mailbox, a program on a core, the picture QEMU shows, the radio's Bluetooth node with the patches on the card, and a reboot through the watchdog that keeps the files and replaces an older config.txt, keeping it as config.bak and every other file of /boot; then a card without keys copied as it is, which grows to the card's end at its first start and opens tam's session without a password (M91a, M92, M97, M125, ADR 0139, ADR 0140, ADR 0147, ADR 0159).
param(
    [string]$Tamxlc = "",
    [int]$TimeoutSeconds = 60
)

$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..")
if ($Tamxlc -eq "") { $Tamxlc = Join-Path $root "seed\target\release\tamxlc.exe" }
if (-not (Test-Path $Tamxlc)) { throw "no seed at $Tamxlc; run cargo build --release in seed" }
$qemu = $env:TAMXLC_QEMU
if (-not $qemu) {
    $found = Get-Command qemu-system-aarch64 -ErrorAction SilentlyContinue
    $qemu = if ($found) { $found.Source } else { "C:\Program Files\qemu\qemu-system-aarch64.exe" }
}
if (-not (Test-Path $qemu)) { throw "no qemu-system-aarch64 at $qemu; set TAMXLC_QEMU" }
$version = [regex]::Match((Get-Content (Join-Path $root "kernel\main.tmxl") -Raw), 'const VERSION: str = "([^"]+)"').Groups[1].Value

# The firmware's device tree of the Pi 4 Model B, whose SoC the Pi 400 shares and QEMU emulates.
$firmware = Join-Path $root "build\pi-firmware"
& (Join-Path $PSScriptRoot "pi-firmware.ps1") -Out $firmware | Out-Null
if ($LASTEXITCODE -ne 0) { throw "the Pi's firmware could not be fetched; run scripts/pi-firmware.ps1" }
$dtb = Join-Path $firmware "bcm2711-rpi-4-b.dtb"

$work = Join-Path ([IO.Path]::GetTempPath()) "tamxos-pi-boot-$PID"
New-Item -ItemType Directory -Force $work | Out-Null
$failed = 0
function Check([bool]$ok, [string]$what, [string]$log) {
    if ($ok) { return }
    $script:failed++
    Write-Output "FAIL: $what"
    if ($log -ne "") { Write-Output ("  " + (($log.Trim() -split "`n" | Select-Object -Last 12) -join "`n  ")) }
}

function Get-FreePort {
    $probe = New-Object Net.Sockets.TcpListener([Net.IPAddress]::Loopback, 0)
    $probe.Start()
    $port = $probe.LocalEndpoint.Port
    $probe.Stop()
    return $port
}

# QEMU's second serial port, the mini UART that the device tree's stdout-path names, is a TCP server QEMU waits for; the first, the PL011, goes nowhere.
function Start-Pi([string]$image, [string]$card, [int]$qmpPort) {
    $port = Get-FreePort
    $qemuArgs = @("-M", "raspi4b", "-display", "none", "-dtb", "`"$dtb`"", "-serial", "null",
        "-serial", "tcp:127.0.0.1:$($port),server=on,wait=on", "-kernel", "`"$image`"",
        "-drive", "if=sd,format=raw,file=`"$card`"",
        "-qmp", "tcp:127.0.0.1:$($qmpPort),server=on,wait=off")
    $p = Start-Process -FilePath $qemu -ArgumentList $qemuArgs -PassThru -NoNewWindow -RedirectStandardError (Join-Path $work "qemu-err.txt")
    $client = $null
    $deadline = (Get-Date).AddSeconds(10)
    while (-not $client -and (Get-Date) -lt $deadline -and -not $p.HasExited) {
        try { $client = New-Object Net.Sockets.TcpClient("127.0.0.1", $port) } catch { Start-Sleep -Milliseconds 100 }
    }
    if (-not $client) { if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }; return $null }
    return @{ Process = $p; Client = $client; Stream = $client.GetStream(); Text = (New-Object Text.StringBuilder); Mark = 0 }
}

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

function Get-Since($s) {
    $text = $s.Text.ToString().Substring($s.Mark) -replace "`r", ""
    while ($text -match "[^\x08\n]\x08") { $text = $text -replace "[^\x08\n]\x08", "" }
    return $text
}

$prompt = "tamxos:/# $"
function Invoke-Pi($s, [string]$typed) {
    $s.Mark = $s.Text.Length
    $bytes = [Text.Encoding]::ASCII.GetBytes($typed + "`r")
    $s.Stream.Write($bytes, 0, $bytes.Length)
    if (-not (Read-Until $s "\n$prompt" 30)) { return "(no prompt)" }
    $lines = (Get-Since $s) -split "`n"
    if ($lines.Count -lt 3) { return "" }
    return ($lines[1..($lines.Count - 2)] -join "`n")
}

# Answers the login on the serial console: the name, then the password, which does not echo; true at the prompt.
function Enter-Login($s, [string]$password) {
    if (-not (Read-Until $s "login: $" 10)) { return $false }
    $s.Mark = $s.Text.Length
    $bytes = [Text.Encoding]::ASCII.GetBytes("tam`r")
    $s.Stream.Write($bytes, 0, $bytes.Length)
    if (-not (Read-Until $s "password: $" 10)) { return $false }
    $s.Mark = $s.Text.Length
    $bytes = [Text.Encoding]::ASCII.GetBytes("$password`r")
    $s.Stream.Write($bytes, 0, $bytes.Length)
    return (Read-Until $s "\n$prompt" 30)
}

function Stop-Pi($s) {
    if (-not $s) { return }
    $s.Client.Close()
    if (-not $s.Process.HasExited) { Stop-Process -Id $s.Process.Id -Force }
    $s.Process.WaitForExit()
}

function Invoke-Qmp([int]$port, [string[]]$commands) {
    $c = New-Object Net.Sockets.TcpClient("127.0.0.1", $port)
    $r = New-Object IO.StreamReader($c.GetStream())
    $w = New-Object IO.StreamWriter($c.GetStream())
    $w.AutoFlush = $true
    [void]$r.ReadLine()
    $answers = @()
    foreach ($cmd in @('{"execute":"qmp_capabilities"}') + $commands) {
        $w.WriteLine($cmd)
        do { $line = $r.ReadLine() } while ($line -and $line -match '^\{"event"')
        $answers += $line
    }
    $c.Close()
    return $answers
}

Push-Location $root
try {
    $build = & $Tamxlc build tamxos-pi.toml --out $work 2>&1 | Out-String
    $image = Join-Path $work "tamxos-pi.img"
    if ($build -notmatch "wrote .*tamxos-pi\.img \((\d+) bytes: loader (\d+) bytes, kernel (\d+) bytes\)" -or -not (Test-Path $image)) {
        Write-Output "FAIL: the seed builds tamxos-pi.toml"
        Write-Output $build.Trim()
        exit 1
    }
    Write-Output "OK: the seed builds tamxos-pi.img with $($Matches[1]) bytes, loader $($Matches[2]) and kernel $($Matches[3])"
    # The card's keys: a password drawn for this run, only its hash on the card, and a host key seed.
    $rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
    $hex = { param([byte[]]$b) ($b | ForEach-Object { $_.ToString("x2") }) -join "" }
    $pwBytes = New-Object byte[] 8
    $rng.GetBytes($pwBytes)
    $password = & $hex $pwBytes
    $salt = New-Object byte[] 16
    $rng.GetBytes($salt)
    $hash = [System.Security.Cryptography.Rfc2898DeriveBytes]::Pbkdf2([Text.Encoding]::UTF8.GetBytes($password), $salt, 40000, [System.Security.Cryptography.HashAlgorithmName]::SHA256, 32)
    $seed = New-Object byte[] 32
    $rng.GetBytes($seed)
    $keys = Join-Path $work "card.env"
    [IO.File]::WriteAllText($keys, "TAMXOS_HOST_SEED=$(& $hex $seed)`nTAMXOS_PASSWORD=pbkdf2-sha256`$40000`$$(& $hex $salt)`$$(& $hex $hash)`n")
    $sd = & $Tamxlc sdcard tamxos-pi.toml --firmware $firmware --keys $keys --out $work 2>&1 | Out-String
    $image1g = Join-Path $work "tamxos-sd.img"
    Check ($sd -match "wrote .*tamxos-sd\.img \(SD card of 1024 MiB: boot partition FAT32 8192-1056767 with config\.txt, the firmware and tamxos-pi\.img of \d+ bytes, TamFS 1056768-2097151, setup block with tam's password\)" -and (Test-Path $image1g) -and (Get-Item $image1g).Length -eq 1GB) "tamxlc sdcard writes the card with the boot partition, TamFS and the setup block" $sd
    # write-stick.ps1 puts the image onto a card of 2 GiB, as onto a real one, and grows its TamFS partition to the end (M93).
    $card = Join-Path $work "card-2g.img"
    $grow = & (Join-Path $PSScriptRoot "write-stick.ps1") -Image $image1g -TargetFile $card -TargetMiB 2048 2>&1 | Out-String
    Check ($grow -match "with its TamFS partition grown to the end" -and (Get-Item $card).Length -eq 2GB) "write-stick.ps1 grows the card's TamFS partition to a card of 2 GiB" $grow

    $qmpPort = Get-FreePort
    $what = "on QEMU's raspi4b"
    $s = Start-Pi $image $card $qmpPort
    if (-not $s) { Check $false "QEMU starts with its serial port $what" ""; exit 1 }
    try {
        $booted = Read-Until $s "login: $|halting|halted|SELFTEST FAIL" ($TimeoutSeconds * 2)
        $log = Get-Since $s
        Check ($booted -and $log -match "login: $") "the boot reaches the login of the serial console $what" $log
        Check ($log -match "(?m)^kernel: entered kmain\nkernel: firmware device tree$") "kmain runs on the BootInfo made from the firmware's device tree $what" $log
        Check ($log -match "(?m)^kernel: uart mini at 0x00000000fe215040 size 0x0000000000000040$") "stdout-path names the mini UART at its translated address $what" $log
        Check ($log -match "(?m)^kernel: memory at 0x0000000000000000 size 0x[0-9a-f]{16}$" -and $log -match "(?m)^kernel: reserved at 0x0000000000000000 size 0x0000000000001000$") "the RAM starts at 0 and the spin table's page is reserved $what" $log
        Check ($log -match "(?m)^kernel: machine Raspberry Pi 4 Model B, cpu arm,cortex-a72, midr 0x[0-9a-f]{16}$" -and $log -match "(?m)^kernel: no psci$") "the boot names the board, which has no PSCI $what" $log
        Check ($log -match "(?m)^kernel: watchdog at 0x00000000fe100000 size 0x0000000000000114$" -and $log -match "(?m)^kernel: firmware mailbox at 0x00000000fe00b880 size 0x0000000000000040$") "the watchdog and the firmware's mailbox come through the ranges $what" $log
        Check ($log -match "(?m)^kernel: firmware screen 1280x800 at 0x[0-9a-f]{16}$" -and $log -match "(?m)^kernel: desktop drawn$") "the firmware's mailbox gives the screen the desktop draws on $what" $log
        Check ($log -match "(?m)^kernel: gic v2 distributor at 0x00000000ff841000 size 0x0000000000001000$") "the GIC-400 lies at its translated address $what" $log
        Check ($log -match "(?m)^kernel: timer at \d+ kHz, ticks at 100 Hz in 10 steps on irq 27$") "the virtual timer ticks $what" $log
        Check ($log -match "(?m)^smp: the cores start through their spin table\nsmp: 4 cpus, started in \d+ ms$" -and $log -match "(?m)^selftest: smp ok$") "the spin table starts the four cores, each answering its probe $what" $log
        Check ($log -match "(?m)^kernel: sd controller emmc2 at 0x00000000fe340000 size 0x0000000000000100$" -and $log -match "(?m)^kernel: sd card at 0x00000000fe300000 with 4194304 sectors$") "the card answers on the second SD host, where QEMU attaches it $what" $log
        Check ($log -match "(?m)^pci: no host bridge in the device tree$" -and $log -match "(?m)^usb: no xhci controller$") "QEMU's raspi4b drops the PCIe bridge from the device tree, and the boot goes on without USB $what" $log
        Check ($log -match "(?m)^kernel: root disk mmc0 \(mmc card, TamFS 1064960-4194303, boot partition 8192\+1048576\)$") "the card's marked partition, grown to the card's end, makes it the root $what" $log
        Check ($log -match "(?m)^kernel: setup block of the install found$" -and $log -match "(?m)^kernel: file system formatted$") "the first boot takes the setup block and formats TamFS $what" $log
        Check ($log -match "(?m)^esp: mounted, \d+ KiB free$") "the boot partition is mounted as /boot $what" $log
        Check ($log -match "(?m)^bt: radio on the pl011 at 0x00000000fe201000 size 0x0000000000000200$" -and $log -match "(?m)^bt: irq 153, BT_ON is the firmware's gpio line 0, uart clock \d+ Hz, up to 3000000 baud$") "the radio's Bluetooth node names the PL011 beside the console, its interrupt and the firmware's line BT_ON $what" $log
        Check ($log -match "(?m)^SELFTEST OK \(17 checks, 4 skipped\)$" -and $log -match "(?m)^selftest: serror ok$" -and $log -match "(?m)^selftest: disk ok$" -and $log -match "(?m)^selftest: fs ok$") "every selftest passes or is skipped, the card's disk and file system too $what" $log
        Check ($log -match "(?m)^TamXOs $([regex]::Escape($version)) booted$") "TamXOs $version booted $what" $log
        Check (Enter-Login $s $password) "tam logs in with the password of the setup block $what" (Get-Since $s)

        $answer = Invoke-Pi $s "version"
        Check ($answer -eq "TamXOs $version") "version answers TamXOs $version $what" $answer
        $answer = Invoke-Pi $s "machine"
        Check ($answer -match "(?m)^firmware: device tree$" -and $answer -match "(?m)^cores: 4$") "machine names the device tree and four cores $what" $answer
        $answer = Invoke-Pi $s "cores"
        Check ($answer -match "(?m)^cpu1 apic \d+ idle " -and $answer -match "(?m)^cpu3 apic \d+ idle ") "cores lists the started cores idle $what" $answer
        $answer = Invoke-Pi $s "disks"
        Check ($answer -match "(?m)^mmc0 mmc 4194304 sectors 2048 MiB .*root") "disks names the card as the root $what" $answer
        $answer = Invoke-Pi $s "ls /boot"
        Check ($answer -match "(?m)^config\.txt +\d+$" -and $answer -match "(?m)^start4\.elf +2298912$" -and $answer -match "(?m)^tamxos-pi\.img +\d+$") "ls /boot lists config.txt, the firmware and the kernel $what" $answer
        Check ($answer -match "(?m)^BCM4345C0\.hcd +63806$" -and $answer -match "(?m)^BCM4345C5\.hcd +55676$" -and $answer -match "(?m)^LICENSE\.cypress +22118$" -and $answer -notmatch "overlays") "the card carries the Bluetooth patches with their licence and no overlay $what" $answer
        $answer = Invoke-Pi $s "bt"
        Check ($answer -match "(?m)^bt: on, (starting|failed at) " -and $answer -match "(?m)^bt: /boot/config\.txt as tamxlc sdcard writes it$") "bt names the chip's start, which QEMU's PL011 does not answer, and the card's config.txt as the current one $what" $answer
        $ok = $true
        foreach ($l in (Get-Content (Join-Path $root "programs\hello.tmxl"))) {
            $t = $l.Trim()
            if ($t -eq "" -or $t.StartsWith("--")) { continue }
            $at = $t.IndexOf(" -- ")
            if ($at -gt 0 -and -not $t.Substring(0, $at).Contains('"')) { $t = $t.Substring(0, $at).TrimEnd() }
            if ((Invoke-Pi $s "append hello.tmxl $t") -notmatch "^appended \d+ bytes to hello\.tmxl$") { $ok = $false; break }
        }
        Check $ok "append writes hello onto the card $what" ""
        $answer = Invoke-Pi $s "start hello.tmxl a b"
        $id = if ($answer -match "(?m)^started (\d+) ") { [int]$Matches[1] } else { 0 }
        $deadline = (Get-Date).AddSeconds(30)
        do {
            Start-Sleep -Milliseconds 500
            $answer = Invoke-Pi $s "ps"
        } while ($answer -notmatch "(?m)^ +$id tam +done 7 " -and (Get-Date) -lt $deadline)
        Check ($id -gt 0 -and $answer -match "(?m)^ +$id tam +done 7 +\d+% +\d+K hello  cpu[1-3]$") "hello runs on a core of the spin table and ends with 7 $what" $answer

        $shot = Join-Path $work "screen.png"
        $qmp = Invoke-Qmp $qmpPort @('{"execute":"screendump","arguments":{"filename":"' + ($shot -replace '\\', '/') + '","format":"png"}}')
        $png = if (Test-Path $shot) { [IO.File]::ReadAllBytes($shot) } else { @() }
        Check ($png.Count -gt 1000 -and $png[1] -eq 0x50 -and $png[2] -eq 0x4E -and $png[3] -eq 0x47) "QEMU shows the firmware's screen $what" ($qmp -join "`n")

        # The config.txt of 1.13.2 to 1.18, written line by line into TamFS and copied to /boot as an older card has it; the next start replaces it (M125).
        $older = @("# TamXOs on the Raspberry Pi 400, written by tamxlc sdcard.", "arm_64bit=1", "kernel=tamxos-pi.img", "kernel_address=0x200000", "device_tree_address=0x100000", "enable_uart=1", "dtoverlay=disable-bt", "disable_overscan=1", "hdmi_force_hotplug=1")
        $ok = $true
        foreach ($l in $older) { if ((Invoke-Pi $s "append /older.txt $l") -notmatch "^appended \d+ bytes to /older\.txt$") { $ok = $false } }
        $answer = Invoke-Pi $s "cp /older.txt /boot/config.txt"
        Check ($ok -and $answer -eq "copied 221 bytes to /boot/config.txt") "an older card's config.txt goes to /boot $what" $answer
        $before = Invoke-Pi $s "ls /boot"

        $s.Mark = $s.Text.Length
        $bytes = [Text.Encoding]::ASCII.GetBytes("reboot`r")
        $s.Stream.Write($bytes, 0, $bytes.Length)
        $again = Read-Until $s "rebooting\n(.|\n)*kernel: entered kmain\n(.|\n)*kernel: file system mounted with \d+ files(.|\n)*SELFTEST OK(.|\n)*login: $" ($TimeoutSeconds * 2)
        $log = Get-Since $s
        Check $again "reboot restarts the machine through the watchdog and mounts the card's TamFS $what" $log
        Check ($log -match "(?m)^bt: /boot/config\.txt was an earlier tamxlc sdcard's and now gives the PL011 to the radio, the old one is /boot/config\.bak; Bluetooth comes after the next restart$") "the start replaces the older config.txt $what" $log
        Check (Enter-Login $s $password) "tam logs in again after the reboot $what" (Get-Since $s)
        $answer = Invoke-Pi $s "ls"
        Check ($answer -match "(?m)^hello\.tmxl +\d+$") "hello is still on the card after the reboot $what" $answer
        $answer = Invoke-Pi $s "cat /boot/config.txt"
        Check ($answer -match "(?m)^# TamXOs on the Raspberry Pi 4 family \(Pi 4 Model B, Pi 400\), written by tamxlc sdcard\.$" -and $answer -match "(?m)^enable_uart=1\ndisable_overscan=1\nhdmi_force_hotplug=1$" -and $answer -notmatch "disable-bt") "config.txt is the current one, without disable-bt $what" $answer
        $answer = Invoke-Pi $s "cat /boot/config.bak"
        Check ($answer -eq ($older -join "`n")) "config.bak keeps the older one word for word $what" $answer
        $after = Invoke-Pi $s "ls /boot"
        $kept = @(($before -split "`n") | Where-Object { $_ -match "^\S+ +\d+$" -and $_ -notmatch "^(config\.|BOOTLOG)" })
        $now = @(($after -split "`n") | Where-Object { $_ -match "^\S+ +\d+$" -and $_ -notmatch "^(config\.|BOOTLOG)" })
        Check ($kept.Count -gt 5 -and ($kept -join "`n") -eq ($now -join "`n") -and $after -match "(?m)^config\.bak +221$") "every other file on /boot stays as it was, config.bak beside config.txt $what" ($before + "`n--`n" + $after)
        $answer = Invoke-Pi $s "bt"
        Check ($answer -match "(?m)^bt: /boot/config\.txt replaced at this start$") "bt names the replaced config.txt $what" $answer
    } finally {
        Stop-Pi $s
    }
    if ($failed -eq 0) { Write-Output "OK: TamXOs boots on QEMU's raspi4b with the firmware's device tree from its card, with four cores, the firmware's screen and its files kept" }

    # A card without keys copied as it is, as Raspberry Pi Imager, balenaEtcher or dd write it: the first start grows TamFS to the card's end, tam has no password and every way in stays closed (M97).
    $plainDir = Join-Path $work "plain"
    $plain = & $Tamxlc sdcard tamxos-pi.toml --firmware $firmware --out $plainDir 2>&1 | Out-String
    $plainImg = Join-Path $plainDir "tamxos-sd.img"
    Check ($plain -match "TamFS 1056768-2097151\)" -and $plain -notmatch "setup block" -and (Test-Path $plainImg)) "tamxlc sdcard without --keys writes a card without a setup block" $plain
    $copied = Join-Path $work "card-copied.img"
    Copy-Item $plainImg $copied
    $f = [IO.File]::Open($copied, "Open", "ReadWrite")
    $f.SetLength(2GB)
    $f.Close()
    $what = "on a copied card without keys"
    $s = Start-Pi $image $copied $qmpPort
    if (-not $s) { Check $false "QEMU starts with its serial port $what" ""; exit 1 }
    try {
        $booted = Read-Until $s "\n$prompt|login: $|halting|halted|SELFTEST FAIL" ($TimeoutSeconds * 2)
        $log = Get-Since $s
        Check ($log -match "(?m)^kernel: card's TamFS partition grown from 1040384 to 3137536 sectors, the card's end$" -and $log -match "(?m)^kernel: root disk mmc0 \(mmc card, TamFS 1064960-4194303, boot partition 8192\+1048576\)$" -and $log -match "(?m)^kernel: file system formatted$") "the first start grows the copied card's TamFS partition to the card's end and formats it $what" $log
        Check ($log -match "(?m)^keys: no fw_cfg device, new host key, 0 authorized keys, password off$" -and $log -match "(?m)^access: none$" -and $log -notmatch "setup block of the install found") "the host key is drawn at the first start, tam has no password and every way in stays closed $what" $log
        Check ($booted -and $log -match "\n$prompt") "the serial console opens tam's session without a password $what" $log
        $answer = Invoke-Pi $s "access"
        Check ($answer -eq "access ssh off, web off, viewer off, echo off") "access names every way closed $what" $answer
        $answer = Invoke-Pi $s "df"
        Check ($answer -match "^\d+ of 391155 blocks free") "TamFS spans the whole card of 2 GiB $what" $answer
        $answer = Invoke-Pi $s "ls /etc/ssh"
        Check ($answer -match "(?m)^/etc/ssh/host_key +32$") "the drawn host key is kept on the card $what" $answer
    } finally {
        Stop-Pi $s
    }
    if ($failed -eq 0) { Write-Output "OK: a card without keys, copied as it is, grows to the card's end and opens tam's session without a password" }
} finally {
    Pop-Location
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
if ($failed -ne 0) {
    Write-Output "FAIL: $failed checks failed"
    exit 1
}
Write-Output "OK: every check of the Pi's image passed"
exit 0
