# Uploads the sources and runs every host-style test on TamXOs through the shell command test (run without the restricted checker), the fuzz tests that fit a process region as processes on a core through start -t.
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
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
} elseif ($Instance -eq "arm") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2224 }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next, arm or leave it out"
}
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$identity = Get-SiteKey
$common = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $common
$scpOptions = @("-O", "-P", "$Port") + $common
$target = "$User@$ServerHost"
$tmp = [System.IO.Path]::GetTempPath()

# The server takes one SSH session per client slot; a connection right after another may be dropped, so an empty answer is retried.
function Remote([string]$command) {
    $out = ""
    for ($try = 1; $try -le 3; $try++) {
        $out = (& ssh @sshOptions $target $command 2>&1 | Out-String)
        if ($out.Trim() -ne "") { return $out }
        Start-Sleep -Seconds 3
    }
    return $out
}

$kernelDir = (Resolve-Path (Join-Path $root "kernel")).Path
if (-not $SkipUpload) {
    $stageRoot = Join-Path $tmp "tamxos-dev-upload"
    if (Test-Path $stageRoot) { Remove-Item -Recurse -Force $stageRoot }
    New-Item -ItemType Directory -Path (Join-Path $stageRoot "boot") -Force | Out-Null
    Copy-Item (Join-Path $root "tamxos.toml") (Join-Path $stageRoot "tamxos.toml")
    Copy-Item (Join-Path $root "boot\stage1.asm") (Join-Path $stageRoot "boot\stage1.asm")
    Copy-Item (Join-Path $root "boot\stage2.asm") (Join-Path $stageRoot "boot\stage2.asm")
    Copy-Item (Join-Path $root "boot\uefi.asm") (Join-Path $stageRoot "boot\uefi.asm")
    New-Item -ItemType Directory -Path (Join-Path $stageRoot "clients\web") -Force | Out-Null
    Copy-Item (Join-Path $root "clients\web\index.html") (Join-Path $stageRoot "clients\web\index.html")
    New-Item -ItemType Directory -Path (Join-Path $stageRoot "docs\guide") -Force | Out-Null
    Copy-Item (Join-Path $root "docs\guide\shell.md") (Join-Path $stageRoot "docs\guide\shell.md")
    # The kernel embeds lib\sys.tmxl, so a build needs it like the page and the guide.
    Copy-Item -Recurse (Join-Path $root "lib") (Join-Path $stageRoot "lib")
    # The kernel embeds the programs of the desktop, one directory each under programs\; a program's pictures for shortcuts go with it.
    Get-ChildItem (Join-Path $root "programs") -Directory | ForEach-Object {
        New-Item -ItemType Directory -Path (Join-Path $stageRoot "programs\$($_.Name)") -Force | Out-Null
        Copy-Item (Join-Path $_.FullName "*.tmxl") (Join-Path $stageRoot "programs\$($_.Name)")
        Copy-Item (Join-Path $_.FullName "*.ppm") (Join-Path $stageRoot "programs\$($_.Name)")
    }
    # The fixtures in kernel/tests/data go up with the sources, since tests embed them.
    @(Get-ChildItem $kernelDir -Recurse -File -Filter *.tmxl) + @(Get-ChildItem (Join-Path $kernelDir "tests\data") -File) | ForEach-Object {
        $rel = $_.FullName.Substring($kernelDir.Length + 1)
        $dest = Join-Path (Join-Path $stageRoot "kernel") $rel
        New-Item -ItemType Directory -Force (Split-Path $dest) | Out-Null
        Copy-Item $_.FullName $dest
    }
    & scp @scpOptions (Join-Path $stageRoot "tamxos.toml") "${target}:tamxos.toml" 2>&1 | Out-Null
    # scp runs in the staging folder with relative names, so no client sends a Windows path as a name.
    Push-Location $stageRoot
    & scp @scpOptions -r "boot" "kernel" "clients" "docs" "lib" "programs" "${target}:" 2>&1 | Out-Null
    Pop-Location
    if ($LASTEXITCODE -ne 0) { Write-Output "FAIL: upload failed with scp exit code $LASTEXITCODE"; exit 1 }
    Remove-Item -Recurse -Force $stageRoot
    Write-Output "OK: sources uploaded"
}

$tests = Get-ChildItem $kernelDir -Recurse -File -Filter *_test.tmxl | Where-Object { $_.FullName -match "[\\/]tests[\\/]" } | Sort-Object FullName
if ($Only -ne "") { $tests = $tests | Where-Object { $_.Name -like $Only } }
# The ARM kernel runs the portable host tests as arm-host-test picks them: the x86 layer and the hypervisor stay x86, and gen_test runs the x86 code it generates.
if ($Instance -eq "arm") { $tests = $tests | Where-Object { $_.FullName.Replace([string][char]92, "/") -notmatch "/kernel/(arch/x86|virt)/" -and $_.Name -ne "gen_test.tmxl" } }
$failed = 0
$passed = 0
$skipped = 0
$started = Get-Date
# The fuzz tests of M29 run as processes started with -t, so a core beside the kernel takes them; the others go through test on the first core.
function Run-OnCore([string]$rel) {
    $start = Remote "start -t $rel"
    # A test larger than a process region runs through test on the first core instead.
    if ($start -match "the run buffer holds") { return Remote "test $rel" }
    if ($start -notmatch "started (\d+) ") { return $start }
    $id = $Matches[1]
    $deadline = (Get-Date).AddSeconds(120)
    do {
        Start-Sleep -Seconds 1
        $ps = Remote "ps"
        if ($ps -match "(?m)^\s*$id\s+\S+\s+done (\d+)\s.*(cpu\d+)") { return "result: $($Matches[1]) on $($Matches[2])`n" }
        if ($ps -match "(?m)^\s*$id\s+\S+\s+(done \d+|fault|bounds|killed)") { return (Remote "log $id") + "ended $($Matches[1]) on the first core`n" }
    } while ((Get-Date) -lt $deadline)
    Remote "kill $id" | Out-Null
    return "timeout"
}

foreach ($t in $tests) {
    $rel = "kernel/" + $t.FullName.Substring($kernelDir.Length + 1).Replace("\", "/")
    $t0 = Get-Date
    if ($t.Name -like "fuzz_*_test.tmxl") { $out = Run-OnCore $rel } else { $out = Remote "test $rel" }
    # Under emulation a test may pass the 10 s of test; on tamxos-arm it runs again as a process on a core.
    if ($Instance -eq "arm" -and $out -match "timeout after \d+ s") { $out = Run-OnCore $rel }
    $seconds = [Math]::Round(((Get-Date) - $t0).TotalSeconds, 1)
    if ($out -match "result: 0\s") {
        Write-Output ("OK: {0} ({1} s)" -f $rel, $seconds)
        $passed++
    } elseif ($Instance -eq "arm" -and $out -match "x86-64 only; this build targets aarch64") {
        Write-Output ("SKIP: {0} reaches x86-only code" -f $rel)
        $skipped++
    } else {
        $line = ($out -split "`n" | Where-Object { $_.Trim() -ne "" -and $_ -notmatch "^tamxos:|checked:|TamXOs shell|^bye" } | Select-Object -Last 1)
        Write-Output ("FAIL: {0}: {1}" -f $rel, $line)
        $failed++
    }
}
$total = [Math]::Round(((Get-Date) - $started).TotalSeconds, 1)
$x86Note = if ($skipped -gt 0) { " ($skipped reach x86-only code)" } else { "" }
if ($failed -eq 0) { Write-Output "OK: $passed tests passed on TamXOs in $total s$x86Note"; exit 0 }
Write-Output "FAIL: $failed of $($passed + $failed) tests failed on TamXOs"
exit 1
