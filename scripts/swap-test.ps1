# Checks M55 over SSH on tamxos-next: swap switched on with a size, its file held against changes, two programs committing more than the RAM whose pages go out to the swap and come back intact, no plain page on the disk, a container killed and started again with swap on afresh, and swap switched off and removed at the end.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [string]$Container = "tamxos",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 180,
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
$failures = 0
# The marker the fill program writes into every page, which the disk must never hold in the plain.
$marker = "TAMXOS-SWAP-MARKER-5524"
$disk = "/data/tamxos-disk.img"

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

function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return ((& ssh $RemoteAlias $command 2>&1) -join "`n")
}

function Started([string]$out) {
    if ($out -match "started (\d+) ") { return $Matches[1] }
    return "0"
}

# Waits until every log of the ids holds the pattern, at most seconds long; returns the logs.
function Wait-Logs([string[]]$ids, [string]$pattern, [int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    $logs = @{}
    do {
        Start-Sleep -Seconds 2
        $done = 0
        foreach ($id in $ids) {
            $logs[$id] = Remote "log $id"
            if ($logs[$id] -match $pattern) { $done++ }
        }
    } while ($done -lt $ids.Count -and (Get-Date) -lt $deadline)
    return $logs
}

function Kill-Leftovers() {
    $ps = Remote "ps"
    foreach ($line in ($ps -split "`n")) {
        if ($line -match '^\s*(\d+)\s+\S+\s+(running|ready|sleep|wait|page)\s') { Remote "kill $($Matches[1])" | Out-Null }
    }
}

# The swap's size and use in MiB and its pages out and back, from swap.
function Swap-Now() {
    $out = Remote "swap"
    $s = @{ text = $out; on = $false; size = 0; used = 0; outs = 0; ins = 0; bad = -1; errors = -1 }
    if ($out -match "swap: on, (\d+) MiB in /var/swap \(\d+ extents\), (\d+) MiB in use") {
        $s.on = $true
        $s.size = [long]$Matches[1]
        $s.used = [long]$Matches[2]
    }
    if ($out -match "swap: (\d+) pages out, (\d+) back, (\d+) bad seals, (\d+) disk errors") {
        $s.outs = [long]$Matches[1]
        $s.ins = [long]$Matches[2]
        $s.bad = [long]$Matches[3]
        $s.errors = [long]$Matches[4]
    }
    return $s
}

# How often the disk holds the marker in the plain.
function Marker-Count() {
    $n = (Server "docker exec $Container sh -c 'grep -a -o $marker $disk | wc -l'").Trim()
    if ($n -match '^\d+$') { return [long]$n }
    return -1
}

function Restart-Boot() {
    $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
    Server "docker kill $Container; docker start $Container" | Out-Null
    $deadline = (Get-Date).AddSeconds($BootSeconds)
    $log = ""
    do {
        Start-Sleep -Seconds 3
        $log = Server "docker logs --since $since $Container 2>&1"
    } while ($log -notmatch "TamXOs \S+ booted" -and (Get-Date) -lt $deadline)
    Start-Sleep -Seconds 5
    return $log
}

try {
    $boot = Server "docker logs $Container 2>&1"
    Check ($boot -match "swap: (on|none)") "the boot log names the swap" ""
    $root = Split-Path $PSScriptRoot -Parent
    Remote "mkdir /programs" | Out-Null
    & scp @scpOptions (Join-Path $root "programs\fill.tmxl") "${target}:/programs/fill.tmxl" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "fill.tmxl uploaded" ""
    Kill-Leftovers

    # On with a size: the volume is far below 16 GiB, so only a size switches it on, cut to a quarter of the free space.
    $on = Remote "swap on 64"
    Check ($on -match "swap: on, \d+ MiB in /var/swap") "swap on 64 switches it on" $on
    $bad = Remote "swap on 0"
    Check ($bad -match "usage: swap") "swap on 0 is refused" $bad
    $s = Swap-Now
    Check ($s.on -and $s.size -ge 4 -and $s.used -eq 0) "swap shows $($s.size) MiB, none in use" $s.text
    $ls = Remote "ls -l /var"
    Check ($ls -match "(?m)^------- system\s+\d+ swap") "/var/swap belongs to the system with mode 0" $ls
    $rm = Remote "rm /var/swap"
    $mv = Remote "mv /var/swap /var/swap2"
    $ls2 = Remote "ls -l /var"
    Check ($ls2 -match "(?m) swap\r?$" -and $ls2 -notmatch "swap2") "the file cannot be removed or renamed while swap is on" "$rm`n$mv`n$ls2"
    $enc = Remote "encrypt"
    Check ($enc -match "swap is on") "encrypt refuses while swap is on" $enc
    # A program as large as the RAM leaves makes the caches give their frames back, which would otherwise cover a swap this small.
    $mem = Remote "mem"
    $room = 0
    if ($mem -match "may take \d+ MiB, (\d+) MiB for admins") { $room = [long]$Matches[1] - $s.size - 1 - [long][Math]::Ceiling([long]$Matches[1] / 512) }
    $e = Started (Remote "start /programs/fill.tmxl $room 1 1")
    $logs = Wait-Logs @($e) "fill: wrote|refused|fault:" 120
    Remote "kill $e" | Out-Null
    Start-Sleep -Seconds 2
    $mem = Remote "mem"
    Check ($mem -match "caches: file \d+ MiB, screen 0 MiB") "a program of $room MiB emptied the caches" "$($logs[$e])`n$mem"
    $mem = Remote "mem"
    Check ($mem -match "(?m)^swap: $($s.size) MiB, 0 MiB in use") "mem names the swap" $mem
    $may = 0
    if ($mem -match "may take \d+ MiB, (\d+) MiB for admins") { $may = [long]$Matches[1] }
    Check ($may -gt $s.size + 64) "programs may take $may MiB with the swap" $mem

    # Two programs together beyond the RAM: the first fills what the RAM leaves, the second takes nearly all of the swap.
    # A charge also promises a page table per 2 MiB.
    $bigMiB = $may - $s.size - 1 - [long][Math]::Ceiling($may / 512)
    $smallMiB = $s.size - 1
    $a = Started (Remote "start /programs/fill.tmxl $bigMiB 4 3")
    Check ($a -ne "0") "fill $bigMiB started" ""
    $logs = Wait-Logs @($a) "fill: wrote|refused|fault:" 120
    Check ($logs[$a] -match "fill: wrote $bigMiB MiB") "the first program wrote $bigMiB MiB" $logs[$a]
    $b = Started (Remote "start /programs/fill.tmxl $smallMiB 4 3")
    Check ($b -ne "0") "fill $smallMiB started" ""
    # A third program beyond RAM and swap is refused: at its start, or at its charge.
    $third = Remote "start /programs/fill.tmxl 64 1 1"
    $c = Started $third
    $why = $third
    if ($c -ne "0") {
        $logs = Wait-Logs @($c) "fill: wrote|refused|fault:" 30
        $why = $logs[$c]
    }
    Check ($c -eq "0" -or $why -match "fill: refused") "a third charge beyond RAM and swap is refused" $why
    $logs = Wait-Logs @($b) "fill: round 1|refused|fault:" 120
    $mid = Swap-Now
    Check ($mid.outs -ge 512) "pages went out to the swap: $($mid.outs) pages, $($mid.used) MiB in use" $mid.text
    $plain = Marker-Count
    Check ($plain -eq 0) "the disk holds no page in the plain while pages are in the swap ($plain)" ""
    $logs = Wait-Logs @($a, $b) "fill: done|wrong|refused|fault:" 300
    $all = "[$a] $($logs[$a])`n[$b] $($logs[$b])"
    $rounds = ([regex]::Matches($logs[$a] + $logs[$b], "fill: round \d+ ok")).Count
    Check ($rounds -eq 8 -and $logs[$a] -match "fill: done" -and $logs[$b] -match "fill: done") "both programs read every page back intact in four rounds each" $all
    $end = Swap-Now
    Check ($end.ins -gt 0 -and $end.bad -eq 0 -and $end.errors -eq 0) "pages came back: $($end.outs) out, $($end.ins) back, no bad seal, no disk error" $end.text
    Start-Sleep -Seconds 2
    $after = Swap-Now
    Check ($after.used -eq 0) "the swap is empty once the programs ended" $after.text
    $version = Remote "version"
    Check ($version -match "TamXOs") "the shell answers" $version

    # A container killed and started again: swap comes back on with a fresh key and nothing in it.
    $log = Restart-Boot
    Check ($log -match "swap: on, \d+ MiB in /var/swap") "after a restart swap is on again from /etc/swap" ""
    $s2 = Swap-Now
    Check ($s2.on -and $s2.used -eq 0 -and $s2.outs -eq 0) "it starts empty" $s2.text
    $plain = Marker-Count
    Check ($plain -eq 0) "the disk holds no page in the plain after the restart ($plain)" ""
} catch {
    Write-Output "FAIL: $($_.Exception.Message)"
    $failures++
} finally {
    Kill-Leftovers
    $off = Remote "swap off"
    Check ($off -match "swap: off") "swap off" $off
    Remote "rm /etc/swap" | Out-Null
    Remote "rm /var/swap" | Out-Null
    $ls = Remote "ls /var"
    Check ($ls -notmatch "swap") "the file and the setting are gone" $ls
    Remote "rm /programs/fill.tmxl" | Out-Null
}

if ($failures -eq 0) { Write-Output "OK: swap test passed"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
