# Checks the AArch64 encoder's canonical vectors against QEMU's decoder in the container: every word must decode to the encoder's text (M86, ADR 0127).
param(
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Container")) { $Container = "tamxos-next" }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next or leave it out"
}

$base = 0x40200000
$tmp = Join-Path ([IO.Path]::GetTempPath()) "tamxos-a64-decode"
New-Item -ItemType Directory -Force $tmp | Out-Null
$vectors = Join-Path $tmp "vectors.txt"
$bin = Join-Path $tmp "a64.bin"

# The seed writes its vectors as word<TAB>text lines.
$env:A64_VECTORS = $vectors
Push-Location (Join-Path $PSScriptRoot "..\seed")
try {
    cargo test --quiet --lib a64::tests::dump_vectors -- --ignored --exact 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "cargo test could not dump the vectors" }
} finally {
    Pop-Location
    Remove-Item Env:A64_VECTORS
}
$rows = @(Get-Content $vectors | ForEach-Object {
    $parts = $_ -split "`t", 2
    [pscustomobject]@{ Word = [Convert]::ToUInt32($parts[0], 16); Text = $parts[1] }
})
$bytes = New-Object byte[] ($rows.Count * 4)
for ($i = 0; $i -lt $rows.Count; $i++) {
    [BitConverter]::GetBytes($rows[$i].Word).CopyTo($bytes, $i * 4)
}
[IO.File]::WriteAllBytes($bin, $bytes)

# QEMU loads the words into the virt machine's RAM, stays stopped and disassembles them through its monitor.
scp -q $bin "${RemoteAlias}:/tmp/tamxos-a64.bin"
if ($LASTEXITCODE -ne 0) { throw "scp failed" }
$count = $rows.Count
$qemu = "qemu-system-aarch64 -M virt -cpu cortex-a72 -display none -serial null -S -monitor stdio -device loader,file=/tmp/tamxos-a64.bin,addr=$base"
$remote = "docker cp /tmp/tamxos-a64.bin ${Container}:/tmp/tamxos-a64.bin && printf 'xp /${count}i $base\nquit\n' | docker exec -i $Container $qemu; rm -f /tmp/tamxos-a64.bin"
$out = @(ssh $RemoteAlias $remote 2>&1)
$decoded = @{}
foreach ($line in $out) {
    if ("$line" -match '^\s*0x([0-9a-fA-F]+):\s+(?:[0-9a-fA-F]{8}\s+)?(.+?)\s*$') {
        $decoded[[Convert]::ToInt64($Matches[1], 16)] = $Matches[2]
    }
}
if ($decoded.Count -eq 0) {
    $out | Select-Object -First 20 | ForEach-Object { Write-Output "  $_" }
    throw "QEMU printed no disassembly; is qemu-system-arm in the container?"
}

# Both sides lose case, spacing and number bases; $+n and $-n become the absolute target QEMU prints.
function Format-Asm([string]$s, [long]$pc, [bool]$page) {
    $s = $s.ToLowerInvariant() -replace '\s*//.*$', '' -replace '\s*;.*$', ''
    $s = [regex]::Replace($s, '\$([+-])(0x[0-9a-f]+|\d+)', {
        param($m)
        $v = if ($m.Groups[2].Value.StartsWith("0x")) { [Convert]::ToInt64($m.Groups[2].Value.Substring(2), 16) } else { [long]$m.Groups[2].Value }
        if ($m.Groups[1].Value -eq "-") { $v = -$v }
        $from = if ($page) { $pc -band (-bnot 0xFFF) } else { $pc }
        "#" + ($from + $v)
    })
    $s = [regex]::Replace($s, '(?<![\w.])(-?)(0x[0-9a-f]+|\d+)(?![\w.])', {
        param($m)
        $t = $m.Groups[2].Value
        $v = if ($t.StartsWith("0x")) { [UInt64]::Parse($t.Substring(2), [Globalization.NumberStyles]::HexNumber) } else { [UInt64]::Parse($t) }
        if ($m.Groups[1].Value -eq "-") { $v = [UInt64]::MaxValue - $v + 1 }
        "$v"
    })
    $s = $s -replace '\s+', ' ' -replace '\s*,\s*', ',' -replace '\[\s*', '[' -replace '\s*\]', ']'
    return $s.Trim()
}

$fail = 0
for ($i = 0; $i -lt $rows.Count; $i++) {
    $pc = [long]$base + 4 * $i
    $row = $rows[$i]
    $page = $row.Text.StartsWith("adrp ")
    $expect = Format-Asm $row.Text $pc $page
    $got = if ($decoded.ContainsKey($pc)) { Format-Asm $decoded[$pc] $pc $false } else { "(nothing)" }
    if ($expect -ne $got) {
        $fail++
        Write-Output ("FAIL: {0:x8} {1,-36} QEMU: {2}" -f $row.Word, $row.Text, $decoded[$pc])
    }
}
if ($fail -gt 0) {
    Write-Output "FAIL: $fail of $($rows.Count) words decode differently"
} else {
    Write-Output "OK: all $($rows.Count) canonical words decode to the encoder's text in QEMU"
}

# QEMU's text goes back through the seed's assembler at the word's address and must give the word again (M86b).
$trip = Join-Path $tmp "roundtrip.txt"
$tripLines = for ($i = 0; $i -lt $rows.Count; $i++) {
    $pc = [long]$base + 4 * $i
    "{0:x}`t{1:x8}`t{2}" -f $pc, $rows[$i].Word, "$($decoded[$pc])".ToLowerInvariant()
}
Set-Content -Path $trip -Value $tripLines -Encoding ascii
$env:A64_ROUNDTRIP = $trip
Push-Location (Join-Path $PSScriptRoot "..\seed")
try {
    $tripOut = @(cargo test --quiet --lib asm::tests_a64::roundtrip -- --ignored --exact 2>&1)
    $tripCode = $LASTEXITCODE
} finally {
    Pop-Location
    Remove-Item Env:A64_ROUNDTRIP
}
if ($tripCode -ne 0) {
    $fail++
    $tripOut | Where-Object { "$_" -match "differ|^[0-9a-f]{8} " } | ForEach-Object { Write-Output "FAIL: $_" }
    Write-Output "FAIL: QEMU's text does not assemble back to every word"
} else {
    Write-Output "OK: QEMU's text of all $($rows.Count) words assembles back to the same words"
}
if ($fail -gt 0) {
    exit 1
}
exit 0
