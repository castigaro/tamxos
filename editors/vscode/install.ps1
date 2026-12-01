# Copies the TamXL extension into the VS Code extensions folder of the current user, replacing older copies of it, or removes it with -Uninstall
param(
    [switch]$Uninstall,
    [string]$ExtensionsDir = (Join-Path $env:USERPROFILE ".vscode\extensions")
)

$ErrorActionPreference = "Stop"
$source = $PSScriptRoot
$manifest = Get-Content -Raw -Encoding UTF8 (Join-Path $source "package.json") | ConvertFrom-Json
$id = "$($manifest.publisher).$($manifest.name)"
$folder = "$id-$($manifest.version)"
$target = Join-Path $ExtensionsDir $folder
$pattern = "^" + [regex]::Escape($id) + "-\d+\.\d+\.\d+$"
$parts = @("package.json", "extension.js", "language-configuration.json", "README.md", "lib", "syntaxes", "themes", "snippets")

# VS Code deletes folders listed in .obsolete at start-up, so a reinstalled version must not stay listed there.
function Clear-ObsoleteMark([string]$Name) {
    $file = Join-Path $ExtensionsDir ".obsolete"
    if (-not (Test-Path -LiteralPath $file)) { return }
    $marks = Get-Content -Raw -LiteralPath $file | ConvertFrom-Json
    if ($null -eq $marks -or -not ($marks.PSObject.Properties.Name -contains $Name)) { return }
    $marks.PSObject.Properties.Remove($Name)
    $json = $marks | ConvertTo-Json -Compress
    if ([string]::IsNullOrWhiteSpace($json)) { $json = "{}" }
    [System.IO.File]::WriteAllText($file, $json, (New-Object System.Text.UTF8Encoding $false))
}

$old = @()
if (Test-Path -LiteralPath $ExtensionsDir) {
    $old = @(Get-ChildItem -LiteralPath $ExtensionsDir -Directory | Where-Object { $_.Name -match $pattern })
}

if ($Uninstall) {
    if ($old.Count -eq 0) {
        Write-Output "TamXL is not installed in $ExtensionsDir."
        return
    }
    foreach ($dir in $old) {
        Remove-Item -LiteralPath $dir.FullName -Recurse -Force
        Write-Output "Removed $($dir.FullName)."
    }
    Write-Output "Reload VS Code (Ctrl+Shift+P, Developer: Reload Window) to finish."
    return
}

foreach ($dir in $old) {
    Remove-Item -LiteralPath $dir.FullName -Recurse -Force
    if ($dir.Name -ne $folder) { Write-Output "Removed the older copy $($dir.Name)." }
}
New-Item -ItemType Directory -Force -Path $target | Out-Null
foreach ($part in $parts) {
    Copy-Item -LiteralPath (Join-Path $source $part) -Destination $target -Recurse -Force
}
Clear-ObsoleteMark $folder

Write-Output "Installed TamXL $($manifest.version) to $target."
Write-Output "Reload VS Code: Ctrl+Shift+P, Developer: Reload Window (or restart it)."
Write-Output "Select the theme: Ctrl+K Ctrl+T (Preferences: Color Theme), then TamXOs Dark."
Write-Output "Diagnostics need the seed compiler: cd seed; cargo build --release (or set tamxl.compilerPath)."
