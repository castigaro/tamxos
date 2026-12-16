# Checks TamXOs' own sound drivers (M70, M95) over SSH on the nested machine: one start with QEMU's HD Audio controller and its output codec, the boot line and snd naming the controller, the codec and its output path, programs/tone.tmxl playing its tone through the mixer to the speakers at the system volume of 30 (the bytes played rising with little silence); one start with QEMU's USB sound card, the volume back from /etc/volume, the boot line and snd naming the card and the tone played through it; and the plain start afterwards without a sound device, the volume set back to 100.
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
if ($Instance -eq "next") {
    $Container = "tamxos-next"
    $Port = 2223
} elseif ($Instance -ne "") {
    throw "snd-test runs on tamxos-next only; use -Instance next or leave it out"
}
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$root = Split-Path -Parent $PSScriptRoot
$identity = Get-SiteKey
$commonOptions = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $commonOptions
$scpOptions = @("-O", "-q", "-P", "$Port") + $commonOptions
$target = "$User@$ServerHost"
$failures = 0
$toneId = "0"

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

# Runs a command on the home server itself.
function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return (& ssh $RemoteAlias $command 2>&1 | Out-String)
}

function Started([string]$out) {
    if ($out -match "started (\d+) ") { return $Matches[1] }
    return "0"
}

# The lines of a text that match a pattern.
function Lines-Of([string]$text, [string]$pattern) {
    return (($text -split "`r?`n" | Select-String $pattern) -join "`n")
}

# Waits until the log of id matches pattern or seconds pass; the log.
function Wait-Log([string]$id, [string]$pattern, [int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    $log = ""
    do {
        $log = Remote "log $id"
        if ($log -match $pattern) { return $log }
        Start-Sleep -Seconds 2
    } while ((Get-Date) -lt $deadline)
    return $log
}

# Restarts the container, with the one-shot HD Audio controller or USB sound card when asked, and returns the log of that boot once it booted.
function Restart-Boot([bool]$hda, [bool]$usbAudio = $false) {
    if ($hda) { Server "docker exec $Container sh -c 'touch /data/hda'" | Out-Null }
    if ($usbAudio) { Server "docker exec $Container sh -c 'touch /data/usbaudio'" | Out-Null }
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

# Ends the run: a program left over is stopped.
function Finish {
    if ($script:toneId -ne "0") { $null = Remote "kill $($script:toneId)" }
    if ($script:failures -gt 0) {
        Write-Output "FAIL: $($script:failures) check(s) failed"
        exit 1
    }
    Write-Output "OK: TamXOs' own sound driver played the test tone through QEMU's HD Audio controller on $Container"
    exit 0
}

# 1: a start with the HD Audio controller: the boot log names it with its codec and output path, snd shows the same and an idle playback.
$log = Restart-Boot $true
Check ($log -match "run-qemu: one-shot hd audio controller") "QEMU started with the HD Audio controller" (Lines-Of $log "run-qemu:")
Check ($log -match "hda: 00:\S+ 8086:2668 codec 0 vendor \S+, output pin 0x03 \(line out\) through 0x02, stream 1 at 48 kHz stereo") "the boot log names the controller, the codec and its output path" (Lines-Of $log "hda:")
$snd = Remote "snd"
Check ($snd -match "snd: hd audio 00:\S+ 8086:2668 codec 0") "snd names the controller" $snd
Check ($snd -match "output pin 0x03 \(line out\) through 0x02, stream 1 at 48 kHz stereo") "snd names the output path" $snd
Check ($snd -match "playback idle, played 0 bytes") "snd shows the playback idle before any sound" $snd
# The tones play at the system volume of 30, so the samples pass the kernel's scaling on their way to either device (1.20.0).
$vol = Remote "volume 30"
Check ($vol -match "(?m)^volume 30\s*$") "volume sets the speakers to 30" $vol
if ($failures -gt 0) { Finish }

# 2: the tone and its libraries from this tree, so a copy on the disk older than it cannot stand in.
$null = Remote "mkdir programs"
$null = Remote "mkdir lib"
$null = Remote "mkdir lib/audio"
& scp @scpOptions (Join-Path $root "programs\tone.tmxl") "${target}:programs/" 2>&1 | Out-Null
& scp @scpOptions (Join-Path $root "lib\sys.tmxl") "${target}:lib/" 2>&1 | Out-Null
& scp @scpOptions (Join-Path $root "lib\audio\mix.tmxl") "${target}:lib/audio/" 2>&1 | Out-Null

# 3: a tone of 5 s plays through the mixer to the speakers: the program names them, the controller's played bytes rise, little silence was filled.
$toneId = Started (Remote "start /programs/tone.tmxl 5")
Check ($toneId -ne "0") "tone.tmxl started" ""
$tlog = Wait-Log $toneId "tone: \d+ bytes|tone: no speakers" 30
Check ($tlog -match "tone: sound to the speakers") "the tone goes to the speakers" $tlog
Check ($tlog -match "tone: (\d+) bytes to the speakers in (\d+) ms" -and [int]$Matches[1] -ge 900000) "the mixer sent at least 900000 bytes of sound ($(if ($tlog -match 'tone: (\d+) bytes') { $Matches[1] } else { '?' }))" $tlog
Start-Sleep -Seconds 2
$snd = Remote "snd"
Check ($snd -match "playback idle") "the playback ended idle" $snd
Check ($snd -match "played (\d+) bytes" -and [int]$Matches[1] -ge 800000) "the controller played at least 800000 bytes ($(if ($snd -match 'played (\d+) bytes') { $Matches[1] } else { '?' }))" $snd
Check ($snd -match "silence (\d+) bytes" -and [int]$Matches[1] -lt 300000) "less than 300000 bytes of silence were filled ($(if ($snd -match 'silence (\d+) bytes') { $Matches[1] } else { '?' }))" $snd
Check ($snd -match "starts 1") "the stream started once" $snd
Check ($snd -match "timing: lowest lead (\d+) ms, longest poll gap (\d+) ms") "snd shows the playback's timing ($(if ($snd -match 'timing: (.+)') { $Matches[1].Trim() } else { '?' }))" $snd
$ps = Remote "ps"
Check ($ps -match "(?m)^\s*$toneId \S+\s+done 0\s") "tone.tmxl ended as done 0" $ps
$toneId = "0"

# 4: a start with QEMU's USB sound card: the boot log and snd name it, and the tone plays through it at 48 kHz stereo (M95).
$log = Restart-Boot $false $true
Check ($log -match "run-qemu: one-shot usb sound card") "QEMU started with the USB sound card" (Lines-Of $log "run-qemu:")
Check ($log -match "usb: audio 46f4:0002 on xhci\d+ port \d+, 48000 Hz stereo") "the boot log names the USB sound card" (Lines-Of $log "usb:")
Check ($log -match "volume: 30 from /etc/volume") "the volume came back from /etc/volume after the restart" (Lines-Of $log "volume:")
$snd = Remote "snd"
Check ($snd -match "snd: usb audio 46f4:0002 48000 Hz stereo, played 0 bytes") "snd names the card before any sound" $snd
$toneId = Started (Remote "start /programs/tone.tmxl 5")
Check ($toneId -ne "0") "tone.tmxl started for the card" ""
$tlog = Wait-Log $toneId "tone: \d+ bytes" 30
Check ($tlog -match "tone: sound to the speakers") "the tone goes to the speakers, the card" $tlog
Start-Sleep -Seconds 2
$snd = Remote "snd"
Check ($snd -match "played (\d+) bytes" -and [int]$Matches[1] -ge 800000) "the card played at least 800000 bytes ($(if ($snd -match 'played (\d+) bytes') { $Matches[1] } else { '?' }))" $snd
Check ($snd -match "ran dry (\d+), longest wait (\d+) ms") "snd names how often the queue ran dry and the longest wait ($(if ($snd -match 'ran dry \d+, longest wait \d+ ms') { $Matches[0] } else { '?' }))" $snd
$toneId = "0"
$vol = Remote "volume 100"
Check ($vol -match "(?m)^volume 100\s*$") "volume goes back to 100" $vol

# 5: the plain start has no sound device.
$log = Restart-Boot $false
Check ($log -match "hda: none") "the plain start names no HD Audio controller" (Lines-Of $log "hda:")
$snd = Remote "snd"
Check ($snd -match "snd: none") "snd says none" $snd

Finish
