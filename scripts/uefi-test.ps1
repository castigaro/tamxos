# Checks a TamXOs booted through UEFI: the boot log, the GPT partitions, the loader on the ESP at /boot, a file round trip through /boot, and a restart that boots the loader from the disk.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 120,
    [string]$ExpectEfi = "",
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
    if (-not $PSBoundParameters.ContainsKey("Container")) { $Container = "tamxos-next" }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next or leave it out"
}
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ($ExpectEfi -eq "") { $ExpectEfi = Join-Path $root "build\tamxos.efi" }
$identity = Get-SiteKey
$common = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $common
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

function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return ((& ssh $RemoteAlias $command 2>&1) -join "`n")
}

# The log of the last boot, from the start script's firmware line on.
function Last-Boot {
    $lines = (Server "docker logs $Container 2>&1") -split "`n"
    $start = 0
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match "^run-qemu: firmware ") { $start = $i }
    }
    return ($lines[$start..($lines.Count - 1)]) -join "`n"
}

function Check-Boot([string]$label, [string]$log) {
    Check ($log -match "run-qemu: firmware uefi") "$label - run-qemu boots through UEFI" ""
    Check ($log -match "kernel: firmware uefi") "$label - the kernel knows it came from UEFI" $log
    Check ($log -match "kernel: framebuffer \d+x\d+") "$label - the framebuffer from GOP" ""
    Check ($log -match "acpi: rsdp revision") "$label - acpi found the RSDP through UEFI" ""
    Check ($log -match "intr: apic mode") "$label - interrupts in APIC mode" ""
    Check ($log -match "esp: mounted") "$label - the ESP is mounted" ""
    Check ($log -match "SELFTEST OK") "$label - every selftest passed" ""
    Check ($log -match "TamXOs \S+ booted") "$label - the kernel booted" ""
}

$log = Last-Boot
Check-Boot "boot" $log

$disk = Remote "disk"
Check ($disk -match "partitions: gpt") "disk reports a GPT" $disk
Check ($disk -match "BIOS boot\s+34-8191") "disk lists the BIOS boot partition" $disk
Check ($disk -match "TamFS\s+8192-\d+") "disk lists the TamFS partition" $disk
Check ($disk -match "EFI system\s+\d+-\d+") "disk lists the EFI system partition" $disk

$list = Remote "ls /boot/EFI/BOOT"
Check ($list -match "BOOTX64\.EFI\s+(\d+)") "ls /boot/EFI/BOOT shows the loader" $list
if ((Test-Path $ExpectEfi) -and $list -match "BOOTX64\.EFI\s+(\d+)") {
    $size = (Get-Item $ExpectEfi).Length
    Check ([int64]$Matches[1] -eq $size) "the loader on the ESP has the size of the seed's tamxos.efi ($size bytes)" $list
} else {
    Write-Output "note: no $ExpectEfi to compare the loader's size with"
}

# A file is written to /boot, read back and removed again.
$text = "uefi-test-" + [guid]::NewGuid().ToString("N").Substring(0, 12)
$write = Remote "write /boot/UEFITEST.TXT $text"
$back = Remote "cat /boot/UEFITEST.TXT"
Check ($back -match [regex]::Escape($text)) "a file round-trips through /boot" "$write`n$back"
$rm = Remote "rm /boot/UEFITEST.TXT"
$after = Remote "ls /boot"
Check ($after -notmatch "UEFITEST") "the file is removed from /boot again" "$rm`n$after"

# bootmenu writes the menu's seconds into the installed loader and /etc/bootmenu, refuses 0 and goes back to 5.
$bm = Remote "bootmenu"
Check ($bm -match "bootmenu \d+ s in the loader") "bootmenu reads the seconds of the installed loader" $bm
$set = Remote "bootmenu 7"
$bm = Remote "bootmenu"
Check ($set -match "bootmenu 7 s from the next boot" -and $bm -match "bootmenu 7 s in the loader, 7 s from /etc/bootmenu") "bootmenu 7 reaches the loader on the ESP" "$set`n$bm"
$bad = Remote "bootmenu 0"
Check ($bad -match "usage: bootmenu") "bootmenu refuses 0 seconds" $bad
$set = Remote "bootmenu 5"
$bm = Remote "bootmenu"
Check ($bm -match "bootmenu 5 s in the loader, 5 s from /etc/bootmenu") "bootmenu 5 puts the default back" "$set`n$bm"

# A restart boots the loader that TamXOs installed on the ESP, not the bootstrap.
& ssh $RemoteAlias "docker restart $Container" 2>&1 | Out-Null
$deadline = (Get-Date).AddSeconds($BootSeconds)
$booted = $false
do {
    Start-Sleep -Seconds 3
    $log = Last-Boot
    if ($log -match "TamXOs \S+ booted") { $booted = $true }
} while (-not $booted -and (Get-Date) -lt $deadline)
Check $booted "the container restarted and booted within $BootSeconds s" $log
Check ($log -match "run-qemu: firmware uefi, loader from the disk") "after the restart the loader comes from the disk" $log
Check ($log -match "kernel: root disk vd0 \(.*, boot disk\)") "the loader named its partition and the kernel took that disk as root" $log
Check-Boot "after the restart" $log

if ($failures -eq 0) { Write-Output "OK: TamXOs boots through UEFI from its own ESP"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
