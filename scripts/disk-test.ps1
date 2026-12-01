# Installs TamXOs onto the SATA and the NVMe test disk with install-disk, boots once from each of them with every disk attached and checks that the boot disk became the root, the unlock, SSH and a file written before; then boots normally again.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 120,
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

# Restarts the container, optionally with a one-shot boot from a test disk, and returns the log of that boot once it booted.
function Restart-Boot([string]$from) {
    if ($from -ne "") { Server "docker exec $Container sh -c 'echo $from > /data/boot-from'" | Out-Null }
    $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
    Server "docker restart $Container" | Out-Null
    $deadline = (Get-Date).AddSeconds($BootSeconds)
    $log = ""
    do {
        Start-Sleep -Seconds 3
        $log = Server "docker logs --since $since $Container 2>&1"
    } while ($log -notmatch "TamXOs \S+ booted" -and (Get-Date) -lt $deadline)
    Start-Sleep -Seconds 2
    return $log
}

$disks = Remote "disks"
Check ($disks -match "(?m)^vd0 .*root") "disks lists vd0 as the root" $disks
Check ($disks -match "(?m)^sd0 ahci") "disks lists the SATA disk sd0" $disks
Check ($disks -match "(?m)^nvme0 nvme") "disks lists the NVMe disk nvme0" $disks

$marker = "disk-test-" + [guid]::NewGuid().ToString("N").Substring(0, 12)
Remote "write disktest.txt $marker" | Out-Null
Check ((Remote "cat disktest.txt") -match $marker) "a marker file is on the root" ""

foreach ($dev in "sd0", "nvme0") {
    $out = Remote "install-disk $dev erase"
    Check ($out -match "install-disk: $dev holds TamXOs") "install-disk $dev erase" $out
}
$disks = Remote "disks"
Check ($disks -match "(?m)^sd0 .*tamxos") "disks shows sd0 as a TamXOs disk" $disks
Check ($disks -match "(?m)^nvme0 .*tamxos") "disks shows nvme0 as a TamXOs disk" $disks

foreach ($pair in @(@("sata", "sd0"), @("nvme", "nvme0"))) {
    $from = $pair[0]; $dev = $pair[1]
    $log = Restart-Boot $from
    Check ($log -match "run-qemu: one-shot boot from the $from disk") "run-qemu boots once from the $from disk" $log
    Check ($log -match "TamXOs \S+ booted") "TamXOs booted from $dev" $log
    Check ($log -match "kernel: root disk $dev \(.*, boot disk\)") "the kernel took the boot disk $dev as its root, not vd0 before it" $log
    Check ($log -match "kernel: file system mounted") "the file system on $dev mounted" $log
    Check ($log -match "esp: mounted") "the ESP on $dev mounted" $log
    Check ($log -match "SELFTEST OK") "every selftest passed on $dev" $log
    Check ((Remote "cat disktest.txt") -match $marker) "the marker file is on $dev" ""
    $disks = Remote "disks"
    Check (($disks -match "(?m)^$dev .*root") -and ($disks -match "(?m)^vd0 .*tamxos")) "disks shows $dev as root and vd0 as another TamXOs disk" $disks
}

$log = Restart-Boot ""
Check ($log -match "kernel: root disk vd0 \(.*, boot disk\)") "the normal boot takes vd0 again as the boot disk" $log
Check ($log -match "SELFTEST OK") "every selftest passed after the normal boot" $log
Remote "rm disktest.txt" | Out-Null

if ($failures -eq 0) { Write-Output "OK: TamXOs installs onto SATA and NVMe and boots from them"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
