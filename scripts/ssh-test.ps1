# Logs into the TamXOs SSH server from the developer machine and checks the shell's answers.
param(
    [string]$ServerHost = "",
    [int]$Port = 2222,
    [int]$WebPort = 8080,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")

$ErrorActionPreference = "Stop"
# The version the kernel reports, read from its source.
$kernelVersion = ([regex]::Match((Get-Content -Raw (Join-Path $PSScriptRoot "..\kernel\main.tmxl")), 'const VERSION: str = "([^"]+)"')).Groups[1].Value
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
    if (-not $PSBoundParameters.ContainsKey("WebPort")) { $WebPort = 8081 }
} elseif ($Instance -eq "arm") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2224 }
    if (-not $PSBoundParameters.ContainsKey("WebPort")) { $WebPort = 8082 }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next, arm or leave it out"
}
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost }

$identity = Get-SiteKey
# Since M40 the instance listens on SSH alone; the ways this test needs are opened here and closed again at its end.
$accessScript = Join-Path $PSScriptRoot "access.ps1"
$webWas = & $accessScript -Way web -State on -Instance $Instance -ServerHost $ServerHost

$options = @("-p", "$Port", "-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$failures = 0

function Run-Command([string]$command, [string]$expected) {
    $output = & ssh @options "$User@$ServerHost" $command 2>&1 | Out-String
    if ($output -match [regex]::Escape($expected)) {
        Write-Output "OK: '$command' answered '$expected'"
    } else {
        Write-Output "FAIL: '$command' did not answer '$expected'. Output:"
        Write-Output $output
        $script:failures++
    }
}

Run-Command "version" ("TamXOs " + $kernelVersion)
Run-Command "uptime" "up "
Run-Command "uptime -h" "up "
Run-Command "date" "20"
Run-Command "timezone" "timezone +"
Run-Command "echo ssh works" "ssh works"
Run-Command "mem" "MiB usable"

# Rekeying: a small RekeyLimit forces the client to renegotiate keys during a longer session.
$rekeyInput = (("help`r" * 40) + "exit`r")
$rekeyOutput = ($rekeyInput | & ssh @options "-o" "RekeyLimit=16K" "-tt" "$User@$ServerHost" 2>&1) | Out-String
$leaves = ([regex]::Matches($rekeyOutput, "leave the shell")).Count
if ($leaves -ge 40 -and $rekeyOutput -match "bye") {
    Write-Output "OK: session survived rekeying ($leaves help answers)"
} else {
    Write-Output "FAIL: rekeying session ($leaves help answers). Tail:"
    Write-Output ($rekeyOutput.Substring([Math]::Max(0, $rekeyOutput.Length - 400)))
    $failures++
}

# An interactive session with a pseudo-terminal: the banner, a command, the prompt and exit.
$ptyOutput = ("version`rexit`r" | & ssh @options "-tt" "$User@$ServerHost" 2>&1) | Out-String
if ($ptyOutput -match "TamXOs shell" -and $ptyOutput -match "tamxos:/# " -and $ptyOutput -match "bye") {
    Write-Output "OK: interactive session showed banner, prompt and bye"
} else {
    Write-Output "FAIL: interactive session output:"
    Write-Output $ptyOutput
    $failures++
}

# Several sessions at once: raw TCP clients hold sessions at the version exchange while ssh sessions run beside them.
$holders = New-Object System.Collections.ArrayList
function Add-Holder {
    $client = New-Object System.Net.Sockets.TcpClient
    $client.Connect($ServerHost, $Port)
    [void]$holders.Add($client)
    $client.ReceiveTimeout = 5000
    $buffer = New-Object byte[] 64
    $count = 0
    try { $count = $client.GetStream().Read($buffer, 0, $buffer.Length) } catch { $count = 0 }
    $line = [System.Text.Encoding]::ASCII.GetString($buffer, 0, $count)
    if ($line -notmatch '^SSH-2\.0-') {
        Write-Output "FAIL: held connection $($holders.Count) got no session (no identification line)"
        $script:failures++
    }
}

function Start-Ssh([string[]]$Extra, [string]$Text) {
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = (Get-Command ssh -CommandType Application | Select-Object -First 1).Source
    $quoted = foreach ($arg in ($options + $Extra + "$User@$ServerHost")) { if ($arg -match '\s') { '"' + $arg + '"' } else { $arg } }
    $info.Arguments = $quoted -join " "
    $info.UseShellExecute = $false
    $info.RedirectStandardInput = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.CreateNoWindow = $true
    $process = [System.Diagnostics.Process]::Start($info)
    $stdout = $process.StandardOutput.ReadToEndAsync()
    $stderr = $process.StandardError.ReadToEndAsync()
    $process.StandardInput.Write($Text)
    $process.StandardInput.Close()
    return [pscustomobject]@{ Process = $process; Stdout = $stdout; Stderr = $stderr }
}

function Wait-Ssh($run) {
    if (-not $run.Process.WaitForExit($TimeoutSeconds * 1000)) {
        try { $run.Process.Kill() } catch { }
        return "(no exit within $TimeoutSeconds s)"
    }
    return $run.Stdout.Result + $run.Stderr.Result
}

# One session held by a raw client, a second one answers a command.
Add-Holder
$second = & ssh @options "$User@$ServerHost" "version" 2>&1 | Out-String
if ($second -match [regex]::Escape("TamXOs " + $kernelVersion)) {
    Write-Output "OK: a second session answered 'version' while the first was held"
} else {
    Write-Output "FAIL: the second session did not answer 'version'. Output:"
    Write-Output $second
    $failures++
}

# A third and a fourth session with a pseudo-terminal run side by side.
$runs = @((Start-Ssh -Extra @("-tt") -Text "uptime`rexit`r"), (Start-Ssh -Extra @("-tt") -Text "uptime`rexit`r"))
$names = @("third", "fourth")
for ($i = 0; $i -lt $runs.Count; $i++) {
    $output = Wait-Ssh $runs[$i]
    if ($output -match "up ") {
        Write-Output "OK: the $($names[$i]) session answered 'uptime' beside the others"
    } else {
        Write-Output "FAIL: the $($names[$i]) session did not answer 'uptime'. Output:"
        Write-Output $output
        $failures++
    }
}

# With four sessions held a fifth client is closed at once and the desktop stays reachable.
Start-Sleep -Seconds 3
Add-Holder
Add-Holder
Add-Holder
$started = Get-Date
$fifth = & ssh @options "-o" "ConnectTimeout=5" "$User@$ServerHost" "version" 2>&1 | Out-String
$seconds = ((Get-Date) - $started).TotalSeconds
if ($fifth -notmatch "TamXOs 0" -and $seconds -lt 10) {
    Write-Output "OK: a fifth session was refused in $([Math]::Round($seconds, 1)) s"
} else {
    Write-Output "FAIL: a fifth session was not refused quickly ($([Math]::Round($seconds, 1)) s). Output:"
    Write-Output $fifth
    $failures++
}
try {
    $web = (New-Object System.Net.Http.HttpClient)
    $web.Timeout = [TimeSpan]::FromSeconds(10)
    $page = $web.GetAsync("http://${ServerHost}:$WebPort/").GetAwaiter().GetResult()
    if ($page.IsSuccessStatusCode) { Write-Output "OK: the desktop page answered while four ssh sessions were held" } else { Write-Output "FAIL: desktop page status $($page.StatusCode)"; $failures++ }
} catch {
    Write-Output "FAIL: the desktop page did not answer while four ssh sessions were held: $($_.Exception.Message)"
    $failures++
}
foreach ($holder in $holders) { $holder.Close() }
Start-Sleep -Seconds 3
Run-Command "version" ("TamXOs " + $kernelVersion)

if ($webWas -eq "off") { & $accessScript -Way web -State off -Instance $Instance -ServerHost $ServerHost | Out-Null }
if ($failures -eq 0) { Write-Output "OK: ssh login and shell commands work"; exit 0 }
Write-Output "FAIL: $failures command(s) failed"
exit 1
