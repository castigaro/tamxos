# Reads scripts/site.env (KEY=value lines, never committed) and tells the scripts where the Docker host, its trees and the key for tam are.
$script:SiteValues = @{}
$siteFile = Join-Path $PSScriptRoot "site.env"
if (Test-Path $siteFile) {
    foreach ($siteLine in Get-Content $siteFile) {
        if ($siteLine -match '^\s*([A-Z0-9_]+)\s*=\s*(.*?)\s*$') { $script:SiteValues[$Matches[1]] = $Matches[2] }
    }
}

function Get-SiteValue([string]$Name, $Default = $null) {
    # An environment variable of the same name wins, so scripts/suite.ps1 can point a lane at another Docker host.
    $value = [Environment]::GetEnvironmentVariable($Name)
    if (-not $value) { $value = $script:SiteValues[$Name] }
    if ($value) { return $value }
    if ($null -ne $Default) { return $Default }
    throw "scripts/site.env: $Name is missing (see scripts/site.env.example)"
}

function Get-SiteAlias {
    return Get-SiteValue "TAMXOS_SSH_ALIAS"
}

function Get-SiteHost([string]$Alias = "") {
    $explicit = Get-SiteValue "TAMXOS_SERVER_HOST" ""
    if ($explicit) { return $explicit }
    if ($Alias -eq "") { $Alias = Get-SiteAlias }
    $config = Join-Path $HOME ".ssh\config"
    if (Test-Path $config) {
        $inBlock = $false
        foreach ($configLine in Get-Content $config) {
            if ($configLine -match '^\s*Host\s+(.+)$') {
                $inBlock = (($Matches[1].Trim() -split '\s+') -contains $Alias)
            } elseif ($inBlock -and $configLine -match '^\s*HostName\s+(\S+)') {
                return $Matches[1]
            }
        }
    }
    throw "no TAMXOS_SERVER_HOST in scripts/site.env and no HostName for '$Alias' in $config"
}

function Get-SiteKey {
    $key = Get-SiteValue "TAMXOS_SSH_KEY" "~/.ssh/id_ed25519"
    if ($key.StartsWith("~")) { $key = Join-Path $HOME $key.Substring(1).TrimStart('/', '\') }
    return $key
}

function Get-SiteTree([string]$Instance = "next") {
    if ($Instance -eq "next") { return Get-SiteValue "TAMXOS_TREE_NEXT" }
    if ($Instance -eq "arm") { return Get-SiteValue "TAMXOS_TREE_ARM" }
    return Get-SiteValue "TAMXOS_TREE"
}
