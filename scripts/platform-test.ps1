# Checks the q35 platform of TamXOs: the ACPI, APIC, HPET, ECAM and high-memory lines of the boot log, MSI-X interrupts of the network card, the calibrated timer and a power off through ACPI with the container coming back.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 90,
    [int]$TickSeconds = 5,
    [int]$HighMemoryMiB = -1,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports, runs in its own container and has 1 GiB above 4 GiB.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
    if (-not $PSBoundParameters.ContainsKey("Container")) { $Container = "tamxos-next" }
    if (-not $PSBoundParameters.ContainsKey("HighMemoryMiB")) { $HighMemoryMiB = 1024 }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next or leave it out"
}
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$identity = Get-SiteKey
$sshOptions = @("-p", "$Port", "-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$target = "$User@$ServerHost"
$failures = 0

function Check([bool]$ok, [string]$what, [string]$detail) {
    if ($ok) {
        Write-Output "OK: $what"
    } else {
        Write-Output "FAIL: $what"
        if ($detail -ne "") { Write-Output $detail }
        $script:failures++
    }
}

# One SSH command as tam; returns the output, empty when the connection failed.
function Remote-Once([string]$command) {
    $ErrorActionPreference = "Continue"
    return (& ssh @sshOptions $target $command 2>&1 | Out-String)
}

# Retries on an empty answer, since a connection right after another or during the boot may be dropped.
function Remote([string]$command) {
    $out = ""
    for ($try = 1; $try -le 3; $try++) {
        $out = Remote-Once $command
        if ($out.Trim() -ne "") { return $out }
        Start-Sleep -Seconds 3
    }
    return $out
}

function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return ((& ssh $RemoteAlias $command 2>&1) -join "`n")
}

function Restart-Count {
    $text = (Server "docker inspect -f '{{.RestartCount}}' $Container").Trim()
    if ($text -match '^\d+$') { return [int]$text }
    return -1
}

# The container log from the last start of run-qemu.sh on, which is the last boot.
function Last-Boot([string]$log) {
    $at = $log.LastIndexOf("run-qemu: machine ")
    if ($at -lt 0) { return "" }
    return $log.Substring($at)
}

# Checks the platform lines of one boot log; the label tells the first boot from the one after the power off.
function Check-Boot([string]$boot, [string]$label) {
    $tail = ($boot -split "`n" | Select-Object -First 60) -join "`n"
    Check ($boot -ne "") "$label - the log has a 'run-qemu: machine' line" "the container runs an older run-qemu.sh"
    Check ($boot -match "run-qemu: machine q35, memory \S+") "$label - run-qemu starts a q35 machine" $tail
    if ($Instance -eq "next") {
        Check ($boot -match "run-qemu: machine q35, memory 3G") "$label - run-qemu gives the guest 3G" $tail
    }
    Check ($boot -match "acpi: rsdp revision \d+, (xsdt|rsdt) with \d+ tables") "$label - acpi found the root table" $tail
    Check ($boot -match "acpi: madt \d+ cpus, lapic at 0x[0-9a-f]+, [1-9]\d* ioapics") "$label - acpi read the madt" $tail
    Check ($boot -match "acpi: mcfg at 0x[0-9a-f]+ buses \d+-\d+") "$label - acpi read the mcfg" $tail
    Check ($boot -match "acpi: hpet at 0x[0-9a-f]+") "$label - acpi read the hpet table" $tail
    Check ($boot -match "acpi: fadt pm1a 0x[0-9a-f]+, reset 0x[0-9a-f]+ = \d+, s5 \d+") "$label - acpi read the fadt and _S5_" $tail
    Check ($boot -match "intr: apic mode, lapic id \d+, \d+ ioapics with \d+ pins") "$label - interrupts run in apic mode" $tail
    Check ($boot -match "timer: apic timer at 100 Hz in 10 steps, calibrated with hpet, \d+ counts per step, tsc \d+ kHz") "$label - the apic timer is calibrated with the hpet" $tail
    Check ($boot -match "pci: ecam at 0x[0-9a-f]+") "$label - pci uses ecam" $tail
    if ($HighMemoryMiB -gt 0) {
        $high = -1
        if ($boot -match "kernel: memory above 4 GiB: (\d+) MiB") { $high = [int]$Matches[1] }
        Check ($high -eq $HighMemoryMiB) "$label - $HighMemoryMiB MiB above 4 GiB (log says $high)" $tail
    } elseif ($HighMemoryMiB -eq 0) {
        Check ($boot -notmatch "kernel: memory above 4 GiB") "$label - no memory above 4 GiB" $tail
    }
    Check ($boot -match "SELFTEST OK \(\d+ checks\)") "$label - every selftest passed" $tail
    Check ($boot -match "TamXOs \S+ booted") "$label - the kernel booted" $tail
}

$version = Remote "version"
if ($version -notmatch "TamXOs") {
    Write-Output "FAIL: TamXOs does not answer on port $Port"
    Write-Output $version
    exit 1
}

# 1. The platform lines of the last boot.
Check-Boot (Last-Boot (Server "docker logs --tail 5000 $Container 2>&1")) "boot"

# 2. Interrupts of the network card rise with traffic; in apic mode they come through MSI-X.
$net1 = Remote "net"
for ($i = 0; $i -lt 3; $i++) { $null = Remote "version" }
$net2 = Remote "net"
$irq1 = -1
$irq2 = -1
if ($net1 -match "\birq (\d+)") { $irq1 = [long]$Matches[1] }
if ($net2 -match "\birq (\d+)") { $irq2 = [long]$Matches[1] }
Check ($irq1 -ge 0 -and $irq2 -gt $irq1) "net shows irq rising with traffic ($irq1 to $irq2)" "$net1`n$net2"

# 3. The timer runs at about 100 Hz; each reading is placed at the middle of its SSH round trip.
$clock = [System.Diagnostics.Stopwatch]::StartNew()
$a0 = $clock.Elapsed.TotalSeconds
$ticks1 = Remote-Once "ticks"
$a1 = $clock.Elapsed.TotalSeconds
Start-Sleep -Seconds $TickSeconds
$b0 = $clock.Elapsed.TotalSeconds
$ticks2 = Remote-Once "ticks"
$b1 = $clock.Elapsed.TotalSeconds
$t1 = -1
$t2 = -1
if ($ticks1 -match "(?m)^(\d+)\r?$") { $t1 = [long]$Matches[1] }
if ($ticks2 -match "(?m)^(\d+)\r?$") { $t2 = [long]$Matches[1] }
if ($t1 -ge 0 -and $t2 -ge 0) {
    $seconds = (($b0 + $b1) - ($a0 + $a1)) / 2
    $rate = [math]::Round(($t2 - $t1) / $seconds, 1)
    Check ($rate -ge 80 -and $rate -le 120) "ticks advance by $rate per second over $([math]::Round($seconds, 1)) s (80 to 120)" "$ticks1`n$ticks2"
} else {
    Check $false "ticks answers with a number" "$ticks1`n$ticks2"
}

# 4. Power off through ACPI: QEMU ends cleanly, Docker restarts the container and the kernel boots again.
$before = Restart-Count
Check ($before -ge 0) "the container $Container reports a restart count ($before)" ""
$since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
$start = Get-Date

# The power off runs once only: a retry could turn off the machine a second time.
$answer = Remote-Once "poweroff"
Check ($answer -match "(?m)^powering off\r?$") "poweroff answered 'powering off'" $answer

$count = $before
$booted = $false
$log = ""
$deadline = $start.AddSeconds($BootSeconds)
do {
    Start-Sleep -Seconds 3
    $count = Restart-Count
    $log = Server "docker logs --since $since $Container 2>&1"
    $at = $log.LastIndexOf("kernel: powering off")
    if ($at -ge 0) {
        $next = $log.IndexOf("run-qemu: machine ", $at)
        if ($next -ge 0 -and $log.IndexOf("booted", $next) -ge 0) { $booted = $true }
    }
} while (-not ($count -gt $before -and $booted) -and (Get-Date) -lt $deadline)
$elapsed = [int]((Get-Date) - $start).TotalSeconds
$tail = ($log -split "`n" | Select-Object -Last 40) -join "`n"
Check ($log -match "kernel: powering off") "the kernel reported 'kernel: powering off'" $tail
$off = $log.IndexOf("kernel: powering off")
$exit = $log.IndexOf("run-qemu: qemu exited with status ", [math]::Max($off, 0))
Check ($off -ge 0 -and $exit -gt $off -and $log.Substring($exit) -match "^run-qemu: qemu exited with status 0") "QEMU exited cleanly after the power off" $tail
Check ($off -ge 0 -and $exit -gt $off -and $log.Substring($off, $exit - $off) -notmatch "kernel: rebooting") "the machine was turned off, not reset" $tail
Check ($count -eq $before + 1) "the restart count of $Container rose by one ($before to $count)" ""
Check $booted "the kernel booted again within $BootSeconds s (after $elapsed s)" $tail

$again = ""
$sshDeadline = (Get-Date).AddSeconds(30)
do {
    $again = Remote "version"
    if ($again -match "TamXOs") { break }
    Start-Sleep -Seconds 3
} while ((Get-Date) -lt $sshDeadline)
Check ($again -match "TamXOs") "SSH answers again after the power off" $again
Check-Boot (Last-Boot $log) "after poweroff"

if ($failures -eq 0) { Write-Output "OK: the q35 platform works"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
