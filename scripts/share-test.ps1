# Checks shared memory of M56b over SSH: a program makes a share for others to write, a second maps it writable, finds every word and answers, a third maps it read-only and ends with a page fault when it writes, a private share and a dropped one are refused, and mem names the shares while they live and forgets them after.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [string]$Container = "tamxos",
    [int]$TimeoutSeconds = 20,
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

function Started([string]$out) {
    if ($out -match "started (\d+) ") { return $Matches[1] }
    return "0"
}

function Kill-Leftovers() {
    $ps = Remote "ps"
    foreach ($line in ($ps -split "`n")) {
        if ($line -match '^\s*(\d+)\s+\S+\s+(running|ready|sleep|wait|page)\s+\d+%\s+\d+[KM] share') { Remote "kill $($Matches[1])" | Out-Null }
    }
}

# Waits until the log of id matches pattern or seconds pass; the log.
function Wait-Log([string]$id, [string]$pattern, [int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    $log = ""
    do {
        $log = Remote "log $id"
        if ($log -match $pattern) { return $log }
        Start-Sleep -Seconds 1
    } while ((Get-Date) -lt $deadline)
    return $log
}

# The shares line of mem, "" when there is none.
function Shares-Line() {
    $mem = Remote "mem"
    if ($mem -match "(?m)^shares: .*$") { return $Matches[0].Trim() }
    return ""
}

try {
    Kill-Leftovers
    $local = Join-Path (Split-Path $PSScriptRoot -Parent) "programs\share.tmxl"
    Remote "mkdir share" | Out-Null
    & scp @scpOptions $local "${target}:share/share.tmxl" 2>&1 | Out-Null
    Check ($LASTEXITCODE -eq 0) "share.tmxl uploaded" ""
    Check ((Shares-Line) -eq "") "mem names no shares before" (Remote "mem")

    # 1: a share of 1 MiB that others may write, filled by its maker.
    $maker = Started (Remote "start share/share.tmxl make 1024 2")
    Check ($maker -ne "0") "the maker started" ""
    $log = Wait-Log $maker "share: made (\d+) of 1024 KiB" 15
    $id = if ($log -match "share: made (\d+) of 1024 KiB") { $Matches[1] } else { "0" }
    Check ($id -ne "0") "the maker made share $id of 1024 KiB" $log
    $line = Shares-Line
    Check ($line -eq "shares: 1, 1024 KiB") "mem names the share: $line" (Remote "mem")

    # 2: a second program maps it writable, finds every word and answers through it.
    $writer = Started (Remote "start share/share.tmxl map $id 1")
    $wlog = Wait-Log $writer "share: answered" 15
    Check ($wlog -match "share: mapped 1024 KiB, words ok" -and $wlog -match "share: answered") "the second program mapped the share writable, read every word and answered" $wlog
    $log = Wait-Log $maker "share: answer ok" 15
    Check ($log -match "share: answer ok") "the maker found the answer in its share" $log

    # 3: a third maps it read-only, reads every word, and its write ends it with a page fault.
    $reader = Started (Remote "start share/share.tmxl map $id 0")
    $rlog = Wait-Log $reader "fault: " 15
    Check ($rlog -match "share: mapped 1024 KiB, words ok" -and $rlog -match "fault: #PF" -and $rlog -notmatch "the write went through") "the third program read the share read-only and its write faulted" $rlog

    # 4: the maker drops its share once the others are gone; mem forgets it, and its id names nothing any more.
    $log = Wait-Log $maker "share: dropped|share: drop refused" 30
    Check ($log -match "share: dropped") "the maker dropped its share" $log
    Start-Sleep -Seconds 3
    $line = Shares-Line
    Check ($line -eq "") "mem names no shares after: $line" (Remote "mem")
    $late = Started (Remote "start share/share.tmxl map $id 0")
    $llog = Wait-Log $late "map refused|mapped" 15
    Check ($llog -match "share: map refused") "the id of the dropped share is refused" $llog

    # 5: a private share is refused to another program, and goes when its maker is killed.
    $private = Started (Remote "start share/share.tmxl make 64 0")
    $plog = Wait-Log $private "share: made (\d+) of 64 KiB" 15
    $pid2 = if ($plog -match "share: made (\d+) of 64 KiB") { $Matches[1] } else { "0" }
    Check ($pid2 -ne "0") "a private share $pid2 was made" $plog
    $other = Started (Remote "start share/share.tmxl map $pid2 0")
    $olog = Wait-Log $other "map refused|mapped" 15
    Check ($olog -match "share: map refused") "another program is refused the private share" $olog
    $k = Remote "kill $private"
    Check ($k -match "killed $private") "kill of the private share's maker" $k
    Start-Sleep -Seconds 3
    $line = Shares-Line
    Check ($line -eq "") "the private share went with its maker: $line" (Remote "mem")
} catch {
    Write-Output "FAIL: $($_.Exception.Message)"
    $failures++
} finally {
    Kill-Leftovers
    Remote "rm share/share.tmxl" | Out-Null
    Remote "rmdir share" | Out-Null
}

if ($failures -eq 0) { Write-Output "OK: share test passed"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
