# Checks what virt.tmxl reads (M57): VT-x, EPT, unrestricted guests and VPID on the nested machine, no IOMMU there, then one start with QEMU's Intel IOMMU, whose unit, registers and devices the boot log and virt name, and the plain machine again.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 150,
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


# Restarts the container, optionally with the one-shot Intel IOMMU, and returns the log of that boot once it booted.
function Restart-Boot([bool]$iommu) {
    if ($iommu) { Server "docker exec $Container sh -c 'touch /data/iommu'" | Out-Null }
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

$restarted = $false
try {
    # 1: the normal boot, nested in KVM: VT-x with EPT, unrestricted guests and VPID, and no IOMMU.
    $boot = Remote "bootlog"
    Check ($boot -match "virt: vmx yes, ept yes, unrestricted yes, vpid yes, vmcs \d+ bytes rev 0x[0-9a-f]+") "the boot log names VT-x with EPT, unrestricted guests and VPID" $boot
    Check ($boot -match "virt: iommu none") "the boot log names no IOMMU on the plain machine" ""
    $virt = Remote "virt"
    Check ($virt -match "vmx: yes, ept yes \(4-level yes, write-back yes, 2 MiB yes") "virt shows EPT with 4 levels, write-back and 2 MiB pages" $virt
    Check ($virt -match "vmcs: 4096 bytes, revision 0x") "virt shows a VMCS of 4096 bytes" $virt
    Check ($virt -match "iommu: none") "virt shows no IOMMU" $virt

    # 2: a start with QEMU's Intel IOMMU and interrupt remapping: one unit naming each device in its scopes, its registers read, every PCI device covered by it.
    $log = Restart-Boot $true
    $restarted = $true
    Check ($log -match "run-qemu: one-shot intel iommu") "QEMU started with the Intel IOMMU" (($log -split "`n" | Select-Object -First 20) -join "`n")
    Check ($log -match "SELFTEST OK") "every selftest passed with the IOMMU and the split interrupt controller" (($log -split "`n" | Select-String "SELFTEST|FAIL") -join "`n")
    Check ($log -match "virt: iommu 1 units, width \d+ bits, interrupt remapping yes") "the boot log names one IOMMU unit with interrupt remapping" (($log -split "`n" | Select-String "virt:") -join "`n")
    Check ($log -match "virt: iommu unit 0 at 0xfed90000 version 1\.0, ir yes, qi yes") "unit 0 at 0xfed90000, version 1.0, with ir and qi" (($log -split "`n" | Select-String "virt:") -join "`n")
    $virt = Remote "virt"
    Check ($virt -match "unit 0 at 0xfed90000, version 1\.0, ir yes, qi yes, pass-through yes, 4-level yes, scopes [1-9]") "virt shows the unit with its device scopes" $virt
    $pci = Remote "pci"
    $devices = ([regex]::Matches($pci, "(?m)^[0-9a-f]{2}:[0-9a-f]{2}\.[0-9a-f] ")).Count
    $covered = ([regex]::Matches($virt, "(?m)^[0-9a-f]{2}:[0-9a-f]{2}\.[0-9a-f] [0-9a-f]{4}:[0-9a-f]{4} unit 0")).Count
    Check ($devices -gt 0 -and $covered -eq $devices) "unit 0 covers all $devices PCI devices ($covered in virt)" $virt
    $version = Remote "version"
    Check ($version -match "TamXOs \d+\.\d+\.\d+") "SSH answers under the split interrupt controller" $version
} catch {
    Write-Output "FAIL: $($_.Exception.Message)"
    $failures++
} finally {
    if ($restarted) {
        # 3: the next start is the plain machine again.
        $log = Restart-Boot $false
        Check ($log -match "TamXOs \S+ booted" -and $log -notmatch "one-shot intel iommu" -and $log -match "virt: iommu none") "the next start boots without the IOMMU" (($log -split "`n" | Select-String "virt:|booted|one-shot") -join "`n")
    }
}

if ($failures -gt 0) {
    Write-Output "FAIL: $failures check(s) failed"
    exit 1
}
Write-Output "OK: VT-x and the IOMMU read on $Container"
