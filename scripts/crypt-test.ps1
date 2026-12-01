# Encrypts the disk of TamXOs in place with TAMXOS_DISK_PASSPHRASE from the local .env, reboots and unlocks it from fw_cfg, kills the container during a large upload and checks the journal with disk check, and changes the passphrase there and back.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 120,
    [int]$EncryptSeconds = 900,
    [int]$BigMiB = 8,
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
if ($PSVersionTable.PSVersion.Major -lt 7) { throw "PowerShell 7 is needed for ProcessStartInfo.ArgumentList; run the script with pwsh" }
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

# The passphrase is read the way kernel/keys.tmxl reads it: the last line wins, outer spaces and one pair of matching quotes are dropped.
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$envPath = Join-Path $root ".env"
if (-not (Test-Path $envPath)) { Write-Output "FAIL: no .env at $envPath; run scripts/init-env.ps1 first"; exit 1 }
$passLine = ""
foreach ($line in Get-Content $envPath) {
    if ($line -match '^\s*TAMXOS_DISK_PASSPHRASE\s*=') { $passLine = $line }
}
$passphrase = ""
if ($passLine -match '^\s*TAMXOS_DISK_PASSPHRASE\s*=(.*)$') {
    $passphrase = $Matches[1].Trim()
    if ($passphrase.Length -ge 2 -and ($passphrase[0] -eq '"' -or $passphrase[0] -eq "'") -and $passphrase[-1] -eq $passphrase[0]) {
        $passphrase = $passphrase.Substring(1, $passphrase.Length - 2)
    }
}
if ($passphrase -eq "") {
    Write-Output "FAIL: TAMXOS_DISK_PASSPHRASE is missing in $envPath; set it with scripts/init-env.ps1 -DiskPassphrase <text> and deploy the .env"
    exit 1
}
if ($passphrase.Length -lt 8 -or $passphrase.Length -gt 128 -or $passphrase -notmatch '^[\x20-\x7E]+$') {
    Write-Output "FAIL: TAMXOS_DISK_PASSPHRASE in $envPath needs 8 to 128 printable ASCII characters"
    exit 1
}

$identity = Get-SiteKey
$common = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $common
$scpOptions = @("-O", "-P", "$Port") + $common
$target = "$User@$ServerHost"
$tag = [guid]::NewGuid().ToString("N").Substring(0, 12)
$marker = "crypt-test-$tag"
$markerFile = "$marker.txt"
$bigFile = "crypt-test-$tag.bin"
$tempPass = "crypt-test-" + [guid]::NewGuid().ToString("N").Substring(0, 20)
$tempActive = $false
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("tamxos-crypt-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $work | Out-Null
$failures = 0

# Replaces both passphrases in a text before it is printed.
function Hide([string]$text) {
    return $text.Replace($passphrase, "<passphrase>").Replace($tempPass, "<temporary passphrase>")
}

function Check([bool]$ok, [string]$what, [string]$detail) {
    if ($ok) {
        Write-Output "OK: $what"
    } else {
        Write-Output "FAIL: $what"
        if ($detail -ne "") { Write-Output (Hide $detail) }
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

# Runs one shell line on the server through bash's stdin, which avoids a second level of quoting; the comment swallows the line end PowerShell appends.
function Server-Script([string]$script) {
    $ErrorActionPreference = "Continue"
    return ((($script + " #") | & ssh $RemoteAlias "bash -s" 2>&1) -join "`n")
}

function Log-Since([string]$since) {
    return (Server "docker logs --since $since $Container 2>&1")
}

function Server-Time {
    return (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
}

# Starts a native program with redirected streams and the arguments passed one by one.
function Start-Native([string]$file, [string[]]$arguments) {
    $psi = [System.Diagnostics.ProcessStartInfo]::new($file)
    foreach ($a in $arguments) { $psi.ArgumentList.Add($a) }
    $psi.UseShellExecute = $false
    $psi.RedirectStandardInput = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    return [System.Diagnostics.Process]::Start($psi)
}

# Runs a shell command over SSH with the given lines on stdin and keeps stdin open until a line matches $until or the command ends, since an early EOF may close the channel while a conversion still runs.
function Remote-Input([string]$command, [string[]]$lines, [string]$until, [int]$seconds) {
    $p = Start-Native "ssh" ($sshOptions + @($target, $command))
    $errTask = $p.StandardError.ReadToEndAsync()
    $p.StandardInput.NewLine = "`n"
    foreach ($l in $lines) { $p.StandardInput.WriteLine($l) }
    $p.StandardInput.Flush()
    $out = [System.Text.StringBuilder]::new()
    $deadline = (Get-Date).AddSeconds($seconds)
    $closed = $false
    $task = $p.StandardOutput.ReadLineAsync()
    while ($true) {
        if ($task.Wait(1000)) {
            $line = $task.Result
            if ($null -eq $line) { break }
            [void]$out.AppendLine($line)
            if (-not $closed -and $until -ne "" -and $line -match $until) {
                $p.StandardInput.Close()
                $closed = $true
            }
            $task = $p.StandardOutput.ReadLineAsync()
        } elseif ((Get-Date) -gt $deadline) {
            [void]$out.AppendLine("(no end within $seconds s)")
            break
        }
    }
    if (-not $closed) { try { $p.StandardInput.Close() } catch { } }
    if (-not $p.WaitForExit(30000)) {
        try { $p.Kill() } catch { }
        [void]$out.AppendLine("(ssh did not end and was stopped)")
    }
    if ($errTask.Wait(5000)) { [void]$out.Append($errTask.Result) }
    return $out.ToString()
}

# Waits until the log since the given time shows a boot after the marker, then until SSH answers; returns the log.
function Wait-Boot([string]$since, [string]$after) {
    $log = ""
    $deadline = (Get-Date).AddSeconds($BootSeconds)
    do {
        Start-Sleep -Seconds 3
        $log = Log-Since $since
        $at = 0
        if ($after -ne "") { $at = $log.LastIndexOf($after) }
        if ($at -ge 0 -and $log.IndexOf("booted", $at) -ge 0) { break }
    } while ((Get-Date) -lt $deadline)
    $sshDeadline = (Get-Date).AddSeconds(30)
    do {
        if ((Remote-Once "version") -match "TamXOs") { break }
        Start-Sleep -Seconds 3
    } while ((Get-Date) -lt $sshDeadline)
    return $log
}

function Tail([string]$log) {
    return ($log -split "`n" | Select-Object -Last 40) -join "`n"
}

function Check-Clean([string]$when) {
    $check = Remote "disk check"
    Check ($check -match "(?m)^disk check: clean\r?$") "disk check is clean $when" $check
}

try {
    $version = Remote "version"
    if ($version -notmatch "TamXOs") {
        Write-Output "FAIL: TamXOs does not answer on port $Port"
        Write-Output $version
        exit 1
    }

    # The container must hold the same passphrase, or the boot after encrypt waits at the prompt on the local screen.
    $localHash = ([System.BitConverter]::ToString([System.Security.Cryptography.SHA256]::HashData([System.Text.Encoding]::UTF8.GetBytes($passLine + "`n"))) -replace "-", "").ToLowerInvariant()
    $remoteHash = Server-Script "docker exec $Container sh -c 'grep -E `"^[[:space:]]*TAMXOS_DISK_PASSPHRASE[[:space:]]*=`" /run/secrets/tamxos_env | tail -n 1 | tr -d `"\r`" | sha256sum'"
    $same = $remoteHash -match '([0-9a-f]{64})' -and $Matches[1] -eq $localHash
    Check $same "the container $Container has the TAMXOS_DISK_PASSPHRASE of the local .env" "deploy the .env (scripts/deploy.ps1) before running this test"
    if (-not $same) { exit 1 }

    $disk = Remote "disk"
    $plain = $disk -match "(?m)^volume: plain\r?$"
    $converting = $disk -match "(?m)^volume: converting, "
    $encrypted = $disk -match "(?m)^volume: encrypted, ChaCha20-Poly1305, "
    if ($disk -match "(?m)^volume: encrypted, locked") {
        Write-Output "FAIL: the disk of $Container is locked"
        Write-Output $disk
        exit 1
    }
    Check ($plain -or $encrypted) "disk shows the volume ($(if ($plain) { 'plain' } elseif ($converting) { 'conversion unfinished' } else { 'encrypted' }))" $disk
    Check ($disk -match "(?m)^file system: TamFS 3, \d+ of \d+ blocks free" -and $disk -match "(?m)^journal: \d+ blocks, ") "disk shows TamFS 3 with a journal" $disk

    $write = Remote "write $markerFile $marker"
    Check ($write -match "wrote \d+ bytes to $([regex]::Escape($markerFile))") "wrote $markerFile" $write

    if ($plain) {
        $enc = Remote-Input "encrypt" @($passphrase, $passphrase) "^encrypt: (done|device error)" $EncryptSeconds
        $steps = ([regex]::Matches($enc, "(?m)^encrypt: \d+ %")).Count
        Check ($enc -match "encrypt: converting \d+ blocks in place") "encrypt took the passphrase twice and started the conversion" $enc
        Check ($steps -ge 2 -and $enc -match "(?m)^encrypt: 100 %") "encrypt reported its progress ($steps lines)" $enc
        Check ($enc -match "encrypt: done; the next boot needs the passphrase") "encrypt reported the end" $enc
        Check (-not $enc.Contains($passphrase)) "encrypt did not echo the passphrase" "the output holds the passphrase"
    } elseif ($converting) {
        $enc = Remote-Input "encrypt" @() "^encrypt: (done|device error)" $EncryptSeconds
        Check ($enc -match "encrypt: resuming the conversion" -and $enc -match "encrypt: done; ") "encrypt resumed and finished the unfinished conversion" $enc
    } else {
        Write-Output "SKIP: the disk is already encrypted; encrypt is not run"
    }
    $disk = Remote "disk"
    Check ($disk -match "(?m)^volume: encrypted, ChaCha20-Poly1305, PBKDF2-HMAC-SHA256 with \d+ iterations" -and $disk -notmatch "volume: converting") "disk shows the encrypted volume before the reboot" $disk

    # The reboot runs once only: a retry could reboot the machine a second time.
    $since = Server-Time
    $answer = Remote-Once "reboot"
    Check ($answer -match "(?m)^rebooting\r?$") "reboot answered 'rebooting'" $answer
    $log = Wait-Boot $since "kernel: rebooting"
    $at = [Math]::Max(0, $log.LastIndexOf("kernel: rebooting"))
    $boot = $log.Substring($at)
    Check ($boot -match "booted") "the kernel booted again within $BootSeconds s" ((Tail $log) + "`n(a log that ends at 'disk: waiting for the passphrase on the local keyboard' means the container has no matching passphrase)")
    Check ($boot -match "disk: unlocked from fw_cfg") "the console reports 'disk: unlocked from fw_cfg'" (Tail $log)
    Check ($boot -match "kernel: file system mounted with \d+ files") "the file system was mounted after the unlock" (Tail $log)
    Check ($boot -notmatch "failed authentication") "no block failed authentication" (Tail $log)

    $cat = Remote "cat $markerFile"
    Check ($cat -match [regex]::Escape($marker)) "$markerFile survived the encryption and the reboot" $cat
    $disk = Remote "disk"
    Check ($disk -match "(?m)^volume: encrypted, ChaCha20-Poly1305, PBKDF2-HMAC-SHA256 with \d+ iterations" -and $disk -match "(?m)^volume: \d+ blocks, tag table \d+ blocks" -and $disk -match "(?m)^file system: TamFS 3, ") "disk shows the encrypted volume with TamFS 3 after the reboot" $disk
    Check-Clean "after the reboot"

    # A large upload is cut off by killing the container, so the journal has to bring the file system back.
    $local = Join-Path $work $bigFile
    $bytes = New-Object byte[] ($BigMiB * 1MB)
    [System.Security.Cryptography.RandomNumberGenerator]::Fill($bytes)
    [System.IO.File]::WriteAllBytes($local, $bytes)
    $scp = Start-Native "scp" ($scpOptions + @($local, "${target}:$bigFile"))
    $scpOut = $scp.StandardOutput.ReadToEndAsync()
    $scpErr = $scp.StandardError.ReadToEndAsync()
    $scp.StandardInput.Close()
    $threshold = [int64]($BigMiB * 1MB / 4)
    $seen = [int64]0
    $deadline = (Get-Date).AddSeconds(180)
    do {
        Start-Sleep -Milliseconds 500
        if ($scp.HasExited) { break }
        $ls = Remote-Once "ls $bigFile"
        if ($ls -match "(?m)^$([regex]::Escape($bigFile))\s+(\d+)") { $seen = [int64]$Matches[1] }
    } while ($seen -lt $threshold -and (Get-Date) -lt $deadline)
    $running = -not $scp.HasExited
    Check $running "the upload of $BigMiB MiB was running when the container was killed ($seen bytes on the disk)" "the upload ended before the kill; run with a larger -BigMiB"
    $since = Server-Time
    $killed = Server "docker kill $Container"
    Check ($killed -match [regex]::Escape($Container)) "docker kill stopped $Container" $killed
    if (-not $scp.WaitForExit(60000)) { try { $scp.Kill() } catch { } }
    $null = $scpOut.Wait(5000)
    $null = $scpErr.Wait(5000)
    Check ($scp.ExitCode -ne 0) "scp failed when the container went away" "scp exit code $($scp.ExitCode)"
    $started = Server "docker start $Container"
    Check ($started -match [regex]::Escape($Container)) "docker start started $Container again" $started
    $log = Wait-Boot $since ""
    Check ($log -match "booted") "the kernel booted after the kill within $BootSeconds s" (Tail $log)
    Check ($log -match "disk: unlocked from fw_cfg") "the disk was unlocked from fw_cfg after the kill" (Tail $log)
    Check ($log -notmatch "failed authentication") "no block failed authentication after the kill" (Tail $log)
    if ($log -match "fs: journal replayed (\d+) transaction") {
        Write-Output "INFO: the boot after the kill replayed $($Matches[1]) journal transaction(s)"
    } else {
        Write-Output "INFO: the boot after the kill replayed no journal transaction"
    }
    Check-Clean "after the kill"
    $ls = Remote "ls $bigFile"
    if ($ls -match "(?m)^$([regex]::Escape($bigFile))\s+(\d+)") {
        Write-Output "INFO: $bigFile kept $($Matches[1]) of $($BigMiB * 1MB) bytes"
    } else {
        Write-Output "INFO: $bigFile is absent after the kill"
    }

    # diskpass changes the passphrase to a temporary one, refuses the old one then, and changes it back.
    $change = Remote-Input "diskpass" @($passphrase, $tempPass, $tempPass) "" 60
    $tempActive = $change -match "diskpass: passphrase changed"
    Check $tempActive "diskpass changed the passphrase to a temporary one" $change
    $wrong = Remote-Input "diskpass" @($passphrase, $passphrase, $passphrase) "" 60
    Check ($wrong -match "diskpass: wrong passphrase, nothing changed") "diskpass refuses the old passphrase afterwards" $wrong
    $back = Remote-Input "diskpass" @($tempPass, $passphrase, $passphrase) "" 60
    $restored = $back -match "diskpass: passphrase changed"
    if ($restored) { $tempActive = $false }
    Check $restored "diskpass changed the passphrase back" $back
    Check (-not ($change + $wrong + $back).Contains($passphrase) -and -not ($change + $wrong + $back).Contains($tempPass)) "diskpass echoed no passphrase" "the output holds a passphrase"
    $disk = Remote "disk"
    Check ($disk -match "(?m)^volume: encrypted, ") "the disk is still encrypted" $disk
} finally {
    try {
        Remote "rm $markerFile" | Out-Null
        Remote "rm $bigFile" | Out-Null
    } catch { }
    if ($tempActive) {
        # The .env no longer unlocks the disk, so the temporary passphrase is kept for a manual diskpass.
        $keep = Join-Path ([System.IO.Path]::GetTempPath()) "tamxos-crypt-test-passphrase.txt"
        [System.IO.File]::WriteAllText($keep, $tempPass)
        Write-Output "FAIL: the disk still has the temporary passphrase; it is in $keep – run diskpass with it before the next boot"
        $failures++
    }
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

$rmCheck = Remote "ls $marker"
Check ($rmCheck -notmatch ([regex]::Escape($marker) + "\.(txt|bin)")) "removed $markerFile and $bigFile" $rmCheck

if ($failures -eq 0) { Write-Output "OK: the disk encryption and the journal work"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
