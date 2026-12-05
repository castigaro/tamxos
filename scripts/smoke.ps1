# Waits for all boot markers in the container's serial log on the home server.
param(
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [string[]]$Markers = @("SELFTEST OK", "booted", "keys: fw_cfg"),
    [int]$TimeoutSeconds = 60,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Container")) { $Container = "tamxos-next" }
} elseif ($Instance -eq "arm") {
    if (-not $PSBoundParameters.ContainsKey("Container")) { $Container = "tamxos-arm" }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next, arm or leave it out"
}
$deadline = (Get-Date).AddSeconds($TimeoutSeconds)
$log = ""
$missing = @()
do {
    $log = (ssh $RemoteAlias "docker logs --tail 200 $Container 2>&1") -join "`n"
    $missing = @($Markers | Where-Object { -not $log.Contains($_) })
    if ($missing.Count -eq 0) {
        foreach ($m in $Markers) { Write-Output "OK: found '$m'" }
        Write-Output $log
        exit 0
    }
    Start-Sleep -Seconds 3
} while ((Get-Date) -lt $deadline)

foreach ($m in $Markers) {
    if ($missing -contains $m) { Write-Output "MISSING: '$m'" } else { Write-Output "OK: found '$m'" }
}
Write-Output "FAIL: $($missing.Count) marker(s) not found within $TimeoutSeconds s"
Write-Output $log
exit 1