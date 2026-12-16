# Runs the whole suite of tier 3 from scripts/suite.txt: each lane deploys its instance, runs its scripts in order and the lanes run side by side; every line of a log carries the seconds since its script started.
param(
    [string[]]$Only = @(),
    [string]$From = "",
    [string[]]$Lanes = @("server", "local"),
    [string]$Bootstrap = "",
    [switch]$SkipDeploy,
    [switch]$KeepLocal,
    [string]$LogDir = "",
    [string]$RunLane = "",
    [string]$Names = ""
)

. (Join-Path $PSScriptRoot "site.ps1")
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$inv = [System.Globalization.CultureInfo]::InvariantCulture

$localAlias = Get-SiteValue "TAMXOS_LOCAL_ALIAS" ""
$targets = @{
    server = @{ Alias = ""; Host = ""; Tree = ""; Wsl = "" }
    local  = @{ Alias = $localAlias; Host = (Get-SiteValue "TAMXOS_LOCAL_HOST" "localhost"); Tree = (Get-SiteValue "TAMXOS_LOCAL_TREE" ""); Wsl = (Get-SiteValue "TAMXOS_LOCAL_WSL" "") }
}
if ($localAlias -ne "" -and $targets.local.Tree -eq "") { throw "scripts/site.env: TAMXOS_LOCAL_TREE is missing next to TAMXOS_LOCAL_ALIAS" }

# Reads the list into entries of lane, script, arguments and a name for the log.
$entries = @()
foreach ($line in Get-Content (Join-Path $PSScriptRoot "suite.txt")) {
    $text = $line.Trim()
    if ($text -eq "" -or $text.StartsWith("#")) { continue }
    $parts = @($text -split '\s+')
    if ($parts.Count -lt 2 -or $parts[0] -notin @("server", "local")) { throw "scripts/suite.txt: cannot read '$text'" }
    $extra = @($parts | Select-Object -Skip 2)
    $name = (@($parts[1]) + @($extra | ForEach-Object { $_.TrimStart('-').ToLower() })) -join "-"
    $entries += [pscustomobject]@{ Lane = $parts[0]; Script = $parts[1]; Args = $extra; Name = $name }
}

# Runs one script with the lane's target and its own arguments, logs it with timestamps and returns whether it passed.
function Invoke-Entry([string]$lane, [hashtable]$target, [string]$name, [string]$script, [string[]]$extra) {
    $path = Join-Path $root "scripts\$script.ps1"
    $declared = (Get-Command $path).Parameters.Keys
    $params = @{}
    if ($target.Alias -ne "" -and $declared -contains "RemoteAlias") { $params["RemoteAlias"] = $target.Alias }
    if ($target.Host -ne "" -and $declared -contains "ServerHost") { $params["ServerHost"] = $target.Host }
    if ($script -eq "deploy" -and $target.Tree -ne "") { $params["RemoteDir"] = $target.Tree }
    if ($script -eq "deploy" -and $Bootstrap -ne "") { $params["Bootstrap"] = $Bootstrap }
    for ($i = 0; $i -lt $extra.Count; $i++) {
        $key = $extra[$i].TrimStart('-')
        if ($i + 1 -lt $extra.Count -and -not $extra[$i + 1].StartsWith("-")) { $params[$key] = $extra[$i + 1]; $i++ } else { $params[$key] = $true }
    }
    $log = Join-Path $LogDir "$lane-$name.log"
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $global:LASTEXITCODE = 0
    $code = 0
    try {
        & $path @params *>&1 | ForEach-Object { $sw.Elapsed.TotalSeconds.ToString("0.0", $inv).PadLeft(7) + " " + $_ } | Out-File -FilePath $log -Encoding utf8
        $code = $global:LASTEXITCODE
    } catch {
        ($sw.Elapsed.TotalSeconds.ToString("0.0", $inv).PadLeft(7) + " FAIL: the script stopped: $_") | Out-File -FilePath $log -Encoding utf8 -Append
        $code = 1
    }
    $sw.Stop()
    $fails = @(Select-String -Path $log -Pattern '\bFAIL\b').Count
    Add-Content -Path (Join-Path $LogDir "summary-$lane.txt") -Value ("{0}: exit {1}, {2} FAIL line(s), {3} s" -f $name, $code, $fails, $sw.Elapsed.TotalSeconds.ToString("0", $inv))
    return ($code -eq 0 -and $fails -eq 0)
}

# A lane runs in a process of its own whose standard input is empty, as a script started from a console-less shell sees it.
if ($RunLane -ne "") {
    Set-Location $root
    try { [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false) } catch { }
    $target = $targets[$RunLane]
    # The lane's host wins over scripts/site.env for every script, also for those a script starts itself.
    if ($target.Alias -ne "") { $env:TAMXOS_SSH_ALIAS = $target.Alias }
    if ($target.Host -ne "") { $env:TAMXOS_SERVER_HOST = $target.Host }
    if ($target.Tree -ne "") { $env:TAMXOS_TREE_NEXT = $target.Tree }
    $summary = Join-Path $LogDir "summary-$RunLane.txt"
    $laneWatch = [Diagnostics.Stopwatch]::StartNew()
    if (-not $SkipDeploy) {
        foreach ($step in @("deploy", "smoke")) {
            if (-not (Invoke-Entry $RunLane $target $step $step @())) { Add-Content -Path $summary -Value "STOPPED: $step failed"; exit 1 }
        }
    }
    foreach ($n in @($Names -split ',' | Where-Object { $_ -ne "" })) {
        $e = $entries | Where-Object { $_.Name -eq $n } | Select-Object -First 1
        Invoke-Entry $RunLane $target $e.Name $e.Script @($e.Args) | Out-Null
    }
    Add-Content -Path $summary -Value ("LANE DONE in {0} s" -f $laneWatch.Elapsed.TotalSeconds.ToString("0", $inv))
    exit 0
}

if ($LogDir -eq "") { $LogDir = Join-Path $root ("build\suite\" + (Get-Date -Format "yyyyMMdd-HHmmss")) }
New-Item -ItemType Directory -Force $LogDir | Out-Null

# A second run beside a running one would share the instances, so a lock with the runner's process id refuses it.
New-Item -ItemType Directory -Force (Join-Path $root "build\suite") | Out-Null
$lock = Join-Path $root "build\suite\running.lock"
if (Test-Path $lock) {
    $other = (Get-Content $lock -ErrorAction SilentlyContinue | Select-Object -First 1)
    if ($other -and (Get-Process -Id ([int]$other) -ErrorAction SilentlyContinue)) { throw "a suite runs already as process $other; stop it or delete $lock" }
}
Set-Content -Path $lock -Value $PID

# Without a local instance its scripts run first on tamxos-next, so the timing tests still end the run.
if ($localAlias -eq "") {
    $entries = @($entries | Where-Object { $_.Lane -eq "local" } | ForEach-Object { $_.Lane = "server"; $_ }) + @($entries | Where-Object { $_.Lane -eq "server" })
    $Lanes = @("server")
}
if ($Only.Count -gt 0) {
    $wanted = @($Only | ForEach-Object { $_ -replace '\.ps1$', '' })
    $entries = @($entries | Where-Object { $_.Name -in $wanted -or $_.Script -in $wanted -or ($_.Script -replace '-test$', '') -in $wanted })
}
$plan = [ordered]@{}
foreach ($lane in $Lanes) {
    $list = @($entries | Where-Object { $_.Lane -eq $lane })
    if ($From -ne "") {
        $at = -1
        for ($i = 0; $i -lt $list.Count; $i++) { if ($list[$i].Name -eq $From -or $list[$i].Script -eq $From -or $list[$i].Script -eq "$From-test") { $at = $i; break } }
        $list = if ($at -lt 0) { @() } else { @($list | Select-Object -Skip $at) }
    }
    if ($list.Count -gt 0 -or -not $SkipDeploy) { $plan[$lane] = $list }
}
if ($plan.Count -eq 0) { Remove-Item $lock; throw "no script of scripts/suite.txt matches" }

$keepalive = $null
$children = @{}
$started = Get-Date
try {
    # The seed is built once before the lanes start, so no script replaces tamxlc.exe while another runs it.
    Push-Location (Join-Path $root "seed")
    try {
        & cargo build --release -q 2>&1 | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed in seed" }
    } finally { Pop-Location }

    if ($plan.Contains("local")) {
        # WSL ends a distribution once no wsl.exe session is open, so a sleeping session keeps the local instance alive.
        if ($targets.local.Wsl -ne "") {
            $keepalive = Start-Process -FilePath "wsl.exe" -ArgumentList "-d $($targets.local.Wsl) -- sleep infinity" -WindowStyle Hidden -PassThru
        }
        $deadline = (Get-Date).AddSeconds(90)
        while ($true) {
            & ssh -o BatchMode=yes -o ConnectTimeout=5 $targets.local.Alias "docker info --format ok" 2>&1 | Out-Null
            if ($LASTEXITCODE -eq 0) { break }
            if ((Get-Date) -gt $deadline) { throw "the local instance's host $($targets.local.Alias) does not answer with Docker running" }
            Start-Sleep -Seconds 3
        }
        # Between runs the local instance stays stopped, so without a deploy it starts here and the lane waits until it is healthy.
        if ($SkipDeploy) {
            & ssh $targets.local.Alias "docker start tamxos-next" 2>&1 | Out-Null
            $deadline = (Get-Date).AddSeconds(180)
            while ((& ssh $targets.local.Alias "docker inspect -f '{{.State.Health.Status}}' tamxos-next" 2>&1 | Out-String).Trim() -ne "healthy") {
                if ((Get-Date) -gt $deadline) { break }
                Start-Sleep -Seconds 3
            }
        }
    }

    Write-Output ("Suite: {0} scripts; logs in {1}" -f (($plan.Keys | ForEach-Object { "$_ $($plan[$_].Count)" }) -join ", "), $LogDir)
    Write-Output "Leave the working tree alone until the suite ends: dev-test and selfhost-test upload it and storage-test hashes kernel/main.tmxl."
    $empty = Join-Path $LogDir "stdin.empty"
    New-Item -ItemType File -Force -Path $empty | Out-Null
    $pwsh = (Get-Process -Id $PID).Path
    foreach ($lane in $plan.Keys) {
        $argText = "-NoProfile -NonInteractive -File `"$PSCommandPath`" -RunLane $lane -LogDir `"$LogDir`""
        $laneNames = @($plan[$lane] | ForEach-Object { $_.Name }) -join ","
        if ($laneNames -ne "") { $argText += " -Names $laneNames" }
        if ($SkipDeploy) { $argText += " -SkipDeploy" }
        if ($Bootstrap -ne "") { $argText += " -Bootstrap `"$((Resolve-Path $Bootstrap).Path)`"" }
        $children[$lane] = Start-Process -FilePath $pwsh -ArgumentList $argText -RedirectStandardInput $empty -RedirectStandardOutput (Join-Path $LogDir "lane-$lane.out") -RedirectStandardError (Join-Path $LogDir "lane-$lane.err") -NoNewWindow -PassThru
    }

    # Reports each new summary line while the lanes run.
    $seen = @{}
    while ($true) {
        $running = @($children.Values | Where-Object { -not $_.HasExited })
        foreach ($lane in $plan.Keys) {
            $file = Join-Path $LogDir "summary-$lane.txt"
            if (-not (Test-Path $file)) { continue }
            $lines = @(Get-Content $file)
            $next = if ($seen.ContainsKey($lane)) { $seen[$lane] } else { 0 }
            for ($i = $next; $i -lt $lines.Count; $i++) { Write-Output "[$lane] $($lines[$i])" }
            $seen[$lane] = $lines.Count
        }
        if ($running.Count -eq 0) { break }
        Start-Sleep -Seconds 10
    }
} finally {
    foreach ($c in $children.Values) { if (-not $c.HasExited) { Stop-Process -Id $c.Id -Force -ErrorAction SilentlyContinue } }
    if ($plan.Contains("local") -and -not $KeepLocal) {
        & ssh $targets.local.Alias "docker stop tamxos-next" 2>&1 | Out-Null
    }
    if ($keepalive) { Stop-Process -Id $keepalive.Id -Force -ErrorAction SilentlyContinue }
    Remove-Item $lock -ErrorAction SilentlyContinue
}

# Joins the lanes' summaries into summary.txt with the failures and the time of the whole run.
$all = Join-Path $LogDir "summary.txt"
$failed = @()
foreach ($lane in $plan.Keys) {
    $file = Join-Path $LogDir "summary-$lane.txt"
    Add-Content -Path $all -Value "== $lane"
    if (Test-Path $file) {
        $lines = @(Get-Content $file)
        Add-Content -Path $all -Value $lines
        $failed += @($lines | Where-Object { $_ -match '^STOPPED' -or ($_ -match ': exit (\d+), (\d+) FAIL' -and ($Matches[1] -ne "0" -or $Matches[2] -ne "0")) } | ForEach-Object { "[$lane] $_" })
        if (-not ($lines | Where-Object { $_ -match '^(LANE DONE|STOPPED)' })) { $failed += "[$lane] did not finish, see lane-$lane.err" }
    } else {
        $failed += "[$lane] wrote no summary, see lane-$lane.err"
    }
}
$total = (Get-Date) - $started
Add-Content -Path $all -Value ("ALL DONE in {0} s, {1} failure(s)" -f $total.TotalSeconds.ToString("0", $inv), $failed.Count)
if ($failed.Count -gt 0) { Add-Content -Path $all -Value $failed }
Write-Output ("ALL DONE in {0} min, {1} failure(s); summary in {2}" -f $total.TotalMinutes.ToString("0", $inv), $failed.Count, $all)
$failed | ForEach-Object { Write-Output $_ }
if ($failed.Count -gt 0) { exit 1 }
exit 0
