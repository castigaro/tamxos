# Checks the Raspberry Pi 400 over its Ethernet (M94, ADR 0144): SSH with tam's key, the card GENET with its link, the time from NTP, a round trip of 1 MiB through scp and sftp, the web desktop over HTTPS in headless Edge, and with -Kernel the kernel copied over scp and cp onto the card's /boot; the Pi's address comes from -PiHost or TAMXOS_PI_HOST of scripts/site.env.
param(
    [string]$PiHost = "",
    [switch]$Kernel,
    [string]$Tamxlc = ""
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ($Tamxlc -eq "") { $Tamxlc = Join-Path $root "seed\target\release\tamxlc.exe" }
$site = @{}
Get-Content (Join-Path $PSScriptRoot "site.env") | Where-Object { $_ -match '^\s*([A-Z_]+)=(.*)$' } | ForEach-Object { $site[$Matches[1]] = $Matches[2].Trim().Trim('"') }
if ($PiHost -eq "") { $PiHost = $site["TAMXOS_PI_HOST"] }
if (-not $PiHost) { Write-Output "FAIL: no Pi address; give -PiHost or TAMXOS_PI_HOST in scripts/site.env"; exit 1 }
$key = $site["TAMXOS_SSH_KEY"]
$opts = @("-i", $key, "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=NUL", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "-o", "LogLevel=ERROR")
$failed = 0
function Check([bool]$ok, [string]$what, [string]$detail) {
    if ($ok) { Write-Output "OK: $what"; return }
    $script:failed++
    Write-Output "FAIL: $what"
    if ($detail -ne "") { Write-Output "  $($detail.Trim())" }
}
function Invoke-Pi([string]$command) {
    return (ssh @opts "tam@$PiHost" $command 2>&1 | Out-String)
}

$t = Measure-Command { $v = Invoke-Pi "version" }
Check ($v -match "TamXOs \d+\.\d+\.\d+") "tam logs in over SSH with the key in $([int]$t.TotalMilliseconds) ms" $v
$net = Invoke-Pi "net"
Check ($net -match "(?m)^nic genet v5 link up ip \S+ gateway \S+ dhcp") "the card is GENET v5 with its link and a lease from DHCP" $net
$date = Invoke-Pi "date"
Check ($date -match "(?m)^20[2-9]\d-\d\d-\d\d \d\d:\d\d:\d\d") "the clock has a date, from NTP since the Pi has no clock of its own" $date

$work = Join-Path ([IO.Path]::GetTempPath()) "tamxos-pi-net-$PID"
New-Item -ItemType Directory -Force $work | Out-Null
try {
    $up = Join-Path $work "up.bin"
    $bytes = New-Object byte[] (1MB)
    (New-Object Random 94).NextBytes($bytes)
    [IO.File]::WriteAllBytes($up, $bytes)
    $back = Join-Path $work "back.bin"
    $t1 = Measure-Command { $o1 = scp -O @opts $up "tam@${PiHost}:/pi-net-test.bin" 2>&1 | Out-String }
    $t2 = Measure-Command { $o2 = scp -O @opts "tam@${PiHost}:/pi-net-test.bin" $back 2>&1 | Out-String }
    $same = (Test-Path $back) -and (Get-FileHash $up).Hash -eq (Get-FileHash $back).Hash
    Check $same "1 MiB goes up through scp in $([int]$t1.TotalMilliseconds) ms and comes back intact in $([int]$t2.TotalMilliseconds) ms" "$o1 $o2"
    $batch = Join-Path $work "sftp.txt"
    Set-Content $batch "ls -l /pi-net-test.bin`nrm /pi-net-test.bin`nbye"
    $s = sftp @opts -b $batch "tam@$PiHost" 2>&1 | Out-String
    Check ($s -match "1048576 .*pi-net-test\.bin" -and (Invoke-Pi "ls /") -notmatch "pi-net-test\.bin") "sftp lists the file and removes it" $s

    # The web desktop over HTTPS, opened for the check and closed again.
    $was = Invoke-Pi "access"
    Invoke-Pi "access web on" | Out-Null
    $edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
    if (-not (Test-Path $edge)) { $edge = "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe" }
    $profileDir = Join-Path $work "edge"
    $dom = & $edge --headless=new --disable-gpu --no-first-run "--user-data-dir=$profileDir" --ignore-certificate-errors --dump-dom "https://$PiHost/" 2>$null | Out-String
    Check ($dom -match "<title>TamXOs</title>" -and $dom -match 'id="status"') "the web desktop's page comes over HTTPS in Edge" ("$($dom.Length) bytes")
    if ($was -notmatch "web on") { Invoke-Pi "access web off" | Out-Null }

    if ($Kernel) {
        Push-Location $root
        try { $b = & $Tamxlc build tamxos-pi.toml 2>&1 | Out-String } finally { Pop-Location }
        $img = Join-Path $root "build\tamxos-pi.img"
        # scp writes TamFS only, so the kernel goes there first and the shell's cp, which reaches the mounted /boot, puts it onto the card.
        $t3 = Measure-Command { $o3 = scp -O @opts $img "tam@${PiHost}:/tamxos-pi.img" 2>&1 | Out-String }
        $cp = Invoke-Pi "cp /tamxos-pi.img /boot/tamxos-pi.img"
        $ls = Invoke-Pi "ls /boot"
        Invoke-Pi "rm /tamxos-pi.img" | Out-Null
        $size = (Get-Item $img).Length
        Check ($ls -match "(?m)^tamxos-pi\.img $size\s*$") "the kernel of $size bytes reaches the card's /boot over scp in $([int]$t3.TotalMilliseconds) ms and cp, for the start from the card" "$o3 $cp $ls"
    }
} finally {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
if ($failed -ne 0) {
    Write-Output "FAIL: $failed checks failed"
    exit 1
}
Write-Output "OK: the Pi answers over its Ethernet"
exit 0
