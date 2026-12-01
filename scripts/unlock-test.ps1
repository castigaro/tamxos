# Boots the encrypted disk of tamxos-next once without TAMXOS_DISK_PASSPHRASE in the deployed .env and unlocks it over SSH: the locked shell refuses other commands, a wrong passphrase leaves it locked, unlock finishes the boot, and the .env is put back and unlocks from fw_cfg again.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 180,
    [string]$Instance = "next",
    [string]$EnvPath = ""
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports and runs in its own container from its own tree.
$tree = Get-SiteTree $Instance
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
    if (-not $PSBoundParameters.ContainsKey("Container")) { $Container = "tamxos-next" }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next or leave it out"
}
if ($PSVersionTable.PSVersion.Major -lt 7) { throw "PowerShell 7 is needed for ProcessStartInfo.ArgumentList; run the script with pwsh" }
if ($EnvPath -eq "") { $EnvPath = "$tree/.env" }
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

# The passphrase is read the way kernel/keys.tmxl reads it: the last line wins, outer spaces and one pair of matching quotes are dropped.
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$localEnv = Join-Path $root ".env"
$passphrase = ""
if (Test-Path $localEnv) {
    foreach ($line in Get-Content $localEnv) {
        if ($line -match '^\s*TAMXOS_DISK_PASSPHRASE\s*=(.*)$') { $passphrase = $Matches[1].Trim() }
    }
}
if ($passphrase.Length -ge 2 -and ($passphrase[0] -eq '"' -or $passphrase[0] -eq "'") -and $passphrase[-1] -eq $passphrase[0]) {
    $passphrase = $passphrase.Substring(1, $passphrase.Length - 2)
}
if ($passphrase -eq "") { Write-Output "FAIL: TAMXOS_DISK_PASSPHRASE is missing in $localEnv"; exit 1 }

$identity = Get-SiteKey
$common = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $common
$target = "$User@$ServerHost"
$backup = "$EnvPath.unlock-test"
$failures = 0

function Hide([string]$text) { return $text.Replace($passphrase, "<passphrase>") }

function Check([bool]$ok, [string]$what, [string]$detail) {
    if ($ok) {
        Write-Output "OK: $what"
    } else {
        Write-Output "FAIL: $what"
        if ($detail -ne "") { Write-Output (Hide $detail) }
        $script:failures++
    }
}

function Remote-Once([string]$command) {
    $ErrorActionPreference = "Continue"
    return (& ssh @sshOptions $target $command 2>&1 | Out-String)
}

# Retries on an empty answer, since a connection during the boot may be dropped.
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

function Log-Since([string]$since) { return (Server "docker logs --since $since $Container 2>&1") }

function Server-Time { return (Server "date +%Y-%m-%dT%H:%M:%S").Trim() }

# Runs one command over SSH with lines on stdin, kept open until a line matches $until or the command ends.
function Remote-Input([string]$command, [string[]]$lines, [string]$until, [int]$seconds) {
    $psi = [System.Diagnostics.ProcessStartInfo]::new("ssh")
    foreach ($a in ($sshOptions + @($target, $command))) { $psi.ArgumentList.Add($a) }
    $psi.UseShellExecute = $false
    $psi.RedirectStandardInput = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $p = [System.Diagnostics.Process]::Start($psi)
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
            if (-not $closed -and $line -match $until) {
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
    if (-not $p.WaitForExit(30000)) { try { $p.Kill() } catch { } }
    if ($errTask.Wait(5000)) { [void]$out.Append($errTask.Result) }
    return $out.ToString()
}

# Waits until the log since the time holds the pattern, or the seconds pass; returns the log.
function Wait-Log([string]$since, [string]$pattern, [int]$seconds) {
    $log = ""
    $deadline = (Get-Date).AddSeconds($seconds)
    do {
        Start-Sleep -Seconds 3
        $log = Log-Since $since
        if ($log -match $pattern) { break }
    } while ((Get-Date) -lt $deadline)
    return $log
}

# The .env is a bind-mounted file, so it is rewritten in place and keeps its inode.
function Write-Env-Without {
    return Server "cp $EnvPath $backup && grep -v '^[[:space:]]*TAMXOS_DISK_PASSPHRASE[[:space:]]*=' $backup > $EnvPath.tmp; cat $EnvPath.tmp > $EnvPath && rm $EnvPath.tmp && echo written"
}

function Restore-Env {
    return Server "test -f $backup && cat $backup > $EnvPath && rm $backup && echo restored"
}

$changed = $false
try {
    $disk = Remote "disk"
    Check ($disk -match "(?m)^volume: encrypted") "the disk of $Container is encrypted (crypt-test leaves it so)" $disk
    if ($disk -notmatch "(?m)^volume: encrypted") { exit 1 }

    # 1: one boot without the passphrase in the deployed .env.
    $w = Write-Env-Without
    $changed = $w -match "written"
    Check $changed "the deployed .env lost TAMXOS_DISK_PASSPHRASE for one boot" $w
    if (-not $changed) { exit 1 }
    $since = Server-Time
    Server "docker restart $Container" | Out-Null
    $log = Wait-Log $since "TamXOs \d+\.\d+\.\d+ booted" $BootSeconds
    Check ($log -match "disk: locked, unlock it over SSH with unlock" -and $log -match "kernel: file system locked") "the boot leaves the disk locked for an unlock over SSH" ($log -split "`n" | Select-String "disk:|kernel: file|users:" | Out-String)
    Check ($log -match "users: no file system, tam is the only user") "without the file system tam is the only user" ""

    # 2: the locked shell knows only unlock and poweroff.
    $v = Remote "version"
    Check ($v -match "TamXOs \d+\.\d+\.\d+") "SSH answers with tam's key from the .env" $v
    $ls = Remote "ls /"
    Check ($ls -match "the disk is locked: only unlock and poweroff work until it is unlocked") "ls is refused while the disk is locked" $ls
    $banner = Remote-Input "unlock" @("wrong passphrase 123") "unlock: (wrong passphrase|the disk)" 120
    Check ($banner -match "disk passphrase:" -and $banner -match "unlock: wrong passphrase" -and $banner -notmatch "wrong passphrase 123") "a wrong passphrase leaves the disk locked, without echo" $banner

    # 3: the right one finishes the boot.
    $since2 = Server-Time
    $ok = Remote-Input "unlock" @($passphrase) "unlock: (wrong passphrase|the disk)" 120
    Check ($ok -match "unlock: the disk is unlocked; the boot goes on" -and $ok -notmatch [regex]::Escape($passphrase)) "unlock opens the disk, without echo" $ok
    $log2 = Wait-Log $since2 "kernel: boot finished after the unlock" 60
    Check ($log2 -match "disk: unlocked over a shell" -and $log2 -match "kernel: file system mounted with \d+ files" -and $log2 -match "kernel: boot finished after the unlock") "the boot goes on after the unlock: file system, users, keys" (($log2 -split "`n" | Select-Object -Last 20) -join "`n")
    Check ($log2 -match "users: \d+ users in /etc/users") "the users come from /etc/users again" ""
    $ls2 = Remote "ls /etc"
    Check ($ls2 -match "users" -and $ls2 -notmatch "the disk is locked") "ls works after the unlock" $ls2
    $again = Remote "unlock"
    Check ($again -match "the disk is not locked") "unlock knows the disk is open" $again
} catch {
    Check $false "unlock test stopped: $($_.Exception.Message)" ""
} finally {
    # 4: the .env is back and unlocks from fw_cfg at the next boot.
    if ($changed) {
        $r = Restore-Env
        Check ($r -match "restored") "the deployed .env has its passphrase again" $r
        $since3 = Server-Time
        Server "docker restart $Container" | Out-Null
        $log3 = Wait-Log $since3 "TamXOs \d+\.\d+\.\d+ booted" $BootSeconds
        Check ($log3 -match "disk: unlocked from fw_cfg") "the next boot unlocks from fw_cfg again" ($log3 -split "`n" | Select-String "disk:" | Out-String)
        $deadline = (Get-Date).AddSeconds(30)
        do {
            if ((Remote-Once "version") -match "TamXOs") { break }
            Start-Sleep -Seconds 3
        } while ((Get-Date) -lt $deadline)
    }
}

if ($failures -eq 0) {
    Write-Output "OK: the locked disk unlocks over SSH"
    exit 0
}
Write-Output "FAIL: $failures check(s) failed"
exit 1
