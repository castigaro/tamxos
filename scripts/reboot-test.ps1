# Reboots TamXOs with the shell's reboot command and checks that QEMU ended, Docker restarted the container, the kernel booted again, a file written before survived and SSH answers with a fresh uptime.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 90,
    [int]$UptimeLimit = 60,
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
$marker = "reboot-test-" + [guid]::NewGuid().ToString("N").Substring(0, 12)
$markerFile = "$marker.txt"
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

function Log-Since([string]$since) {
    return (Server "docker logs --since $since $Container 2>&1")
}

$version = Remote "version"
if ($version -notmatch "TamXOs") {
    Write-Output "FAIL: TamXOs does not answer on port $Port"
    Write-Output $version
    exit 1
}

$write = Remote "write $markerFile $marker"
Check ($write -match "wrote \d+ bytes to $([regex]::Escape($markerFile))") "wrote $markerFile before the reboot" $write

$before = Restart-Count
Check ($before -ge 0) "the container $Container reports a restart count ($before)" ""
$since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
$start = Get-Date

# The reboot runs once only: a retry could reboot the machine a second time.
$answer = Remote-Once "reboot"
Check ($answer -match "(?m)^rebooting\r?$") "reboot answered 'rebooting'" $answer

$restarted = $false
$booted = $false
$log = ""
$deadline = $start.AddSeconds($BootSeconds)
do {
    Start-Sleep -Seconds 3
    $count = Restart-Count
    if ($count -gt $before) { $restarted = $true }
    $log = Log-Since $since
    $at = $log.LastIndexOf("kernel: rebooting")
    if ($at -ge 0 -and $log.IndexOf("booted", $at) -ge 0) { $booted = $true }
} while (-not ($restarted -and $booted) -and (Get-Date) -lt $deadline)
$elapsed = [int]((Get-Date) - $start).TotalSeconds
$tail = ($log -split "`n" | Select-Object -Last 40) -join "`n"
Check ($log -match "kernel: reboot requested by $User") "the serial console names $User as the one who asked" $tail
Check ($log -match "kernel: rebooting") "the kernel reported 'kernel: rebooting'" $tail
Check $restarted "the restart count of $Container rose above $before" "restart count now $(Restart-Count)"
Check $booted "the kernel booted again within $BootSeconds s (after $elapsed s)" $tail

$uptime = ""
$seconds = -1
$sshDeadline = (Get-Date).AddSeconds(30)
do {
    $uptime = Remote "uptime"
    if ($uptime -match "up (\d+) s \(\d+ ticks\)") { $seconds = [int]$Matches[1]; break }
    Start-Sleep -Seconds 3
} while ((Get-Date) -lt $sshDeadline)
Check ($seconds -ge 0 -and $seconds -lt $UptimeLimit) "SSH answers again with an uptime of $seconds s, under $UptimeLimit s" $uptime

$cat = Remote "cat $markerFile"
Check ($cat -match [regex]::Escape($marker)) "$markerFile survived the reboot" $cat
$rm = Remote "rm $markerFile"
Check ($rm -match "removed $([regex]::Escape($markerFile))") "removed $markerFile" $rm

if ($failures -eq 0) { Write-Output "OK: reboot restarts TamXOs"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
