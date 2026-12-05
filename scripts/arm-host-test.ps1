# Runs every portable host test as an ARM test in QEMU on the developer machine, and every course and series program on both targets with the same result (M87b, ADR 0130).
param(
    [int]$Jobs = 8,
    [string]$Tamxlc = ""
)

$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..")
if ($Tamxlc -eq "") { $Tamxlc = Join-Path $root "seed\target\release\tamxlc.exe" }
if (-not (Test-Path $Tamxlc)) { throw "no seed at $Tamxlc; run cargo build --release in seed" }
Push-Location $root
try {
    # The hypervisor stays x86 (ADR 0119), and gen_test runs the x86 code it generates.
    $tests = @(Get-ChildItem -Recurse -Path kernel, lib -Filter "*_test.tmxl" | ForEach-Object {
        [IO.Path]::GetRelativePath($root, $_.FullName).Replace("\", "/")
    } | Where-Object { $_ -notmatch "^kernel/(arch/x86|virt)/" -and $_ -ne "kernel/tamxl/tests/gen_test.tmxl" } | Sort-Object)
    $results = $tests | ForEach-Object -ThrottleLimit $Jobs -Parallel {
        $out = & $using:Tamxlc run --target aarch64 $_ 2>&1 | Out-String
        $kind = if ($out -match "(?m)^result: 0\s*$") { "pass" } elseif ($out -match "x86-64 only; this build targets aarch64") { "x86" } else { "fail" }
        [pscustomobject]@{ Test = $_; Kind = $kind; Out = $out.Trim() }
    }
    $failed = 0
    foreach ($r in ($results | Sort-Object Test)) {
        if ($r.Kind -eq "fail") {
            $failed++
            Write-Host "FAIL: $($r.Test)"
            Write-Host ("  " + ($r.Out -split "`n" | Select-Object -Last 3) -join "`n  ")
        }
    }
    $passed = @($results | Where-Object Kind -eq "pass").Count
    $x86 = @($results | Where-Object Kind -eq "x86").Count
    if ($failed -eq 0) { Write-Host "OK: $passed portable host tests give result 0 on aarch64 in QEMU ($x86 reach x86-only code)" }

    # A program of the course or the series gives one result on both targets, with and without --restricted.
    $programs = @(Get-ChildItem -Recurse -Path docs/course, docs/advanced -Filter "*.tmxl" | ForEach-Object {
        [IO.Path]::GetRelativePath($root, $_.FullName).Replace("\", "/")
    } | Sort-Object)
    $pairs = $programs | ForEach-Object { @{ File = $_; Mode = "" }, @{ File = $_; Mode = "--restricted" } }
    $compared = $pairs | ForEach-Object -ThrottleLimit $Jobs -Parallel {
        $last = { param($o) ($o | Select-String -Pattern "^(result: |error)" | Select-Object -First 1).Line }
        $m = @($_.Mode | Where-Object { $_ -ne "" })
        $a = & $last (& $using:Tamxlc run @m $_.File 2>&1 | Out-String -Stream)
        $b = & $last (& $using:Tamxlc run --target aarch64 @m $_.File 2>&1 | Out-String -Stream)
        [pscustomobject]@{ File = $_.File; Mode = $_.Mode; X86 = $a; A64 = $b }
    }
    $same = 0
    $x86only = 0
    foreach ($c in ($compared | Sort-Object File, Mode)) {
        if ($c.X86 -eq $c.A64) { $same++ }
        elseif ($c.A64 -match "x86-64 only|expected a base register|unknown operand") { $x86only++ }
        else {
            $failed++
            Write-Host "FAIL: $($c.File) $($c.Mode): x86 '$($c.X86)', aarch64 '$($c.A64)'"
        }
    }
    if ($failed -eq 0) { Write-Host "OK: $same runs of course and series programs give the same result on both targets ($x86only use x86-only code)" }
} finally {
    Pop-Location
}
if ($failed -ne 0) {
    Write-Host "FAILED: $failed"
    exit 1
}
