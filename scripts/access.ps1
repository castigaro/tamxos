# Switches one way in of TamXOs (ssh, web, viewer, echo) on or off over SSH and writes its state before as "on" or "off", so a test can open what it needs and restore it afterwards.
param(
    [Parameter(Mandatory = $true)][ValidateSet("web", "viewer", "echo")][string]$Way,
    [Parameter(Mandatory = $true)][ValidateSet("on", "off")][string]$State,
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
} elseif ($Instance -eq "arm") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2224 }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next, arm or leave it out"
}
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$identity = Get-SiteKey
$sshOptions = @("-p", "$Port", "-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$target = "$User@$ServerHost"

# The server takes one SSH session per client slot; a connection right after another may be dropped, so an empty answer is retried.
function Remote([string]$command) {
    $out = ""
    for ($try = 1; $try -le 3; $try++) {
        $out = (& ssh @sshOptions $target $command 2>&1 | Out-String)
        if ($out -match "access ssh") { return $out }
        Start-Sleep -Seconds 3
    }
    throw "access did not answer: $out"
}

$before = Remote "access"
$was = if ($before -match "\b$Way on\b") { "on" } else { "off" }
if ($was -ne $State) {
    $after = Remote "access $Way $State"
    if ($after -notmatch "\b$Way $State\b") { throw "access $Way $State failed: $after" }
}
Write-Output $was
