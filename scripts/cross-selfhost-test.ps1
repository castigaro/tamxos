# Checks that the compiler on TamXOs generates the seed's AArch64 code: every portable host test checked with check --target aarch64 gives the seed's procedures, statics, text and image hash (M87c, ADR 0130).
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [switch]$SkipUpload,
    [string]$Only = "",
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

$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$seed = Join-Path $root "seed\target\release\tamxlc.exe"
if (-not (Test-Path $seed)) { throw "no seed at $seed; run cargo build --release in seed" }
$identity = Get-SiteKey
$common = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $common
$target = "$User@$ServerHost"

# The server takes one SSH session per client slot; an empty answer is retried.
function Remote([string]$command) {
    $out = ""
    for ($try = 1; $try -le 3; $try++) {
        $out = (& ssh @sshOptions $target $command 2>&1 | Out-String)
        if ($out.Trim() -ne "") { return $out }
        Start-Sleep -Seconds 3
    }
    return $out
}

# dev-test uploads the same tree; a filter that matches no test makes it upload only.
if (-not $SkipUpload) {
    $up = & (Join-Path $PSScriptRoot "dev-test.ps1") -RemoteAlias $RemoteAlias -Instance $Instance -Only "no-such-test" | Out-String
    if ($up -notmatch "OK: sources uploaded") { Write-Output "FAIL: upload: $($up.Trim())"; exit 1 }
    Write-Output "OK: sources uploaded"
}

Push-Location $root
try {
    # The hypervisor stays x86 (ADR 0119); a test the seed refuses for aarch64 reaches x86-only code.
    $tests = @(Get-ChildItem -Recurse -Path kernel, lib -Filter "*_test.tmxl" | ForEach-Object {
        [IO.Path]::GetRelativePath($root, $_.FullName).Replace("\", "/")
    } | Where-Object { $_ -notmatch "^kernel/(arch/x86|virt)/" } | Sort-Object)
    if ($Only -ne "") { $tests = @($tests | Where-Object { $_ -like "*$Only*" }) }
    $same = 0
    $skipped = 0
    $failed = 0
    $started = Get-Date
    foreach ($t in $tests) {
        $local = (& $seed check --target aarch64 $t 2>&1 | Out-String)
        $want = ($local -split "`n" | Where-Object { $_ -match "^checked for aarch64: .*image [0-9A-F]{16}" } | Select-Object -First 1)
        if (-not $want) { $skipped++; continue }
        $out = Remote "check --target aarch64 $t"
        $got = ($out -split "`n" | Where-Object { $_ -match "^checked for aarch64: " } | Select-Object -First 1)
        if ($got -and $got.Trim() -eq $want.Trim()) {
            $same++
        } else {
            $failed++
            $why = if ($got) { $got.Trim() } else { ($out -split "`n" | Where-Object { $_.Trim() -ne "" -and $_ -notmatch "^tamxos:|TamXOs shell|^bye" } | Select-Object -Last 1) }
            Write-Output "FAIL: ${t}: TamXOs '$why', seed '$($want.Trim())'"
        }
    }
} finally {
    Pop-Location
}
$total = [Math]::Round(((Get-Date) - $started).TotalSeconds, 1)
if ($failed -eq 0 -and $same -gt 0) {
    Write-Output "OK: $same portable host tests give the seed's AArch64 image on TamXOs in $total s ($skipped reach x86-only code)"
    exit 0
}
Write-Output "FAIL: $failed of $($same + $failed) images differ"
exit 1
