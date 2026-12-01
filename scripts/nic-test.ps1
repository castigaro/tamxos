# Boots TamXOs once with each network card QEMU emulates for the Intel drivers (e1000, e1000e, igb) and checks the boot line, the selftest, SSH, net, the TCP and UDP echo and an scp round trip of 1 MiB; then boots with virtio-net again.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 120,
    [string[]]$Cards = @("e1000", "e1000e", "igb"),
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
$common = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $common
$scpOptions = @("-O", "-P", "$Port") + $common
$target = "$User@$ServerHost"
$tmp = [System.IO.Path]::GetTempPath()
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

# Restarts the container, optionally with a one-shot network card, and returns the log of that boot once it booted.
function Restart-Boot([string]$card) {
    if ($card -ne "") { Server "docker exec $Container sh -c 'echo $card > /data/nic'" | Out-Null }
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

# Runs the echo test in its own process and reports whether it passed.
function Echo-Test([switch]$Udp) {
    $args = @("-NoProfile", "-File", (Join-Path $PSScriptRoot "echo-test.ps1"), "-ServerHost", $ServerHost)
    if ($Instance -ne "") { $args += @("-Instance", $Instance) }
    if ($Udp) { $args += "-Udp" }
    $out = (& pwsh @args 2>&1 | Out-String)
    return @(($LASTEXITCODE -eq 0), $out)
}

$upload = Join-Path $tmp "tamxos-nic-test.bin"
$download = Join-Path $tmp "tamxos-nic-test.back"
$bytes = New-Object byte[] 1048576
[System.Random]::new().NextBytes($bytes)
[System.IO.File]::WriteAllBytes($upload, $bytes)
$uploadHash = (Get-FileHash -Algorithm SHA256 $upload).Hash

foreach ($card in $Cards) {
    $log = Restart-Boot $card
    Check ($log -match "run-qemu: one-shot network card $card") "run-qemu starts once with the $card card" $log
    Check ($log -match "TamXOs \S+ booted") "TamXOs booted with the $card card" $log
    $line = ""
    if ($log -match "(?m)^net: nic .*$") { $line = $Matches[0].Trim() }
    Check ($line -match "^net: nic $card[ ]") "the kernel took the $card card: $line" $log
    Check ($log -match "SELFTEST OK") "every selftest passed with the $card card" $log
    $net = Remote "net"
    Check ($net -match "nic $card[ ].*link up") "net names the $card card with its link up" $net
    $r = Echo-Test
    Check $r[0] "the TCP echo answers through the $card card" $r[1]
    $r = Echo-Test -Udp
    Check $r[0] "the UDP echo answers through the $card card" $r[1]
    $name = "nictest.bin"
    $ErrorActionPreference = "Continue"
    & scp @scpOptions $upload "${target}:$name" 2>&1 | Out-Null
    $up = ($LASTEXITCODE -eq 0)
    if (Test-Path $download) { Remove-Item -Force $download }
    & scp @scpOptions "${target}:$name" $download 2>&1 | Out-Null
    $down = ($LASTEXITCODE -eq 0)
    $ErrorActionPreference = "Stop"
    $same = $down -and (Test-Path $download) -and ((Get-FileHash -Algorithm SHA256 $download).Hash -eq $uploadHash)
    Check ($up -and $same) "1 MiB goes up and comes back unchanged through the $card card" ""
    Remote "rm $name" | Out-Null
    $net2 = Remote "net"
    $irq1 = -1
    $irq2 = -1
    if ($net -match "\birq (\d+)") { $irq1 = [long]$Matches[1] }
    if ($net2 -match "\birq (\d+)") { $irq2 = [long]$Matches[1] }
    if ($line -match " msi$") {
        Check ($irq2 -gt $irq1) "the $card card interrupts through MSI ($irq1 to $irq2)" "$net`n$net2"
    } else {
        Write-Output "INFO: the $card card runs polled"
    }
}

$log = Restart-Boot ""
Check ($log -match "network card virtio-net-pci") "the next start has virtio-net again" $log
Check ($log -match "(?m)^net: nic virtio-net ") "the kernel took virtio-net again" $log
Check ($log -match "SELFTEST OK") "every selftest passed with virtio-net" $log
Remove-Item -Force $upload -ErrorAction SilentlyContinue
Remove-Item -Force $download -ErrorAction SilentlyContinue

if ($failures -eq 0) { Write-Output "OK: TamXOs runs on the e1000, e1000e and igb cards"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
