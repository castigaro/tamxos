# Checks the tools of the Pi's start over the network on the developer machine (M91b, ADR 0141): tamxlc netboot writes the boot files, pi-tftp.ps1 serves them to a TFTP client of this script with and without blksize and tsize, behind the Pi's serial number, and refuses a missing file and a path outside its folder; pi-eeprom.ps1 replaces only bootconf.txt of the bootloader image and signs the result.
param(
    [string]$Tamxlc = ""
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ($Tamxlc -eq "") { $Tamxlc = Join-Path $root "seed\target\release\tamxlc.exe" }
$work = Join-Path ([IO.Path]::GetTempPath()) "tamxos-pi-loop-$PID"
New-Item -ItemType Directory -Force $work | Out-Null
$failed = 0
function Check([bool]$ok, [string]$what, [string]$detail) {
    if ($ok) { return }
    $script:failed++
    Write-Output "FAIL: $what"
    if ($detail -ne "") { Write-Output "  $detail" }
}

function Get-FreeUdpPort {
    $u = New-Object Net.Sockets.UdpClient(0)
    $port = $u.Client.LocalEndPoint.Port
    $u.Close()
    return $port
}

# A TFTP client: reads name from the server at port, asking for blksize 1468 and tsize when options is set; the file's bytes, or the error's text.
function Get-Tftp([int]$port, [string]$name, [bool]$options) {
    $u = New-Object Net.Sockets.UdpClient(0)
    [void]$u.Client.IOControl(-1744830452, [byte[]](0, 0, 0, 0), $null)
    $u.Client.ReceiveTimeout = 5000
    $server = New-Object Net.IPEndPoint([Net.IPAddress]::Loopback, $port)
    $req = "$name$([char]0)octet$([char]0)"
    if ($options) { $req += "blksize$([char]0)1468$([char]0)tsize$([char]0)0$([char]0)" }
    $body = [Text.Encoding]::ASCII.GetBytes($req)
    $p = New-Object byte[] (2 + $body.Length)
    $p[1] = 1
    [Array]::Copy($body, 0, $p, 2, $body.Length)
    [void]$u.Send($p, $p.Length, $server)
    $size = 512
    $data = New-Object IO.MemoryStream
    $expect = 1
    $tsize = -1
    try {
        while ($true) {
            $from = New-Object Net.IPEndPoint([Net.IPAddress]::Any, 0)
            $r = $u.Receive([ref]$from)
            $op = [int]$r[1]
            if ($op -eq 5) { return "error " + [Text.Encoding]::ASCII.GetString($r, 4, $r.Length - 5) }
            if ($op -eq 6) {
                $f = [Text.Encoding]::ASCII.GetString($r, 2, $r.Length - 2).Split([char]0)
                for ($i = 0; $i + 1 -lt $f.Count; $i += 2) {
                    if ($f[$i] -eq "blksize") { $size = [int]$f[$i + 1] }
                    if ($f[$i] -eq "tsize") { $tsize = [long]$f[$i + 1] }
                }
                $ack = [byte[]](0, 4, 0, 0)
                [void]$u.Send($ack, 4, $from)
                continue
            }
            if ($op -ne 3) { return "error unexpected opcode $op" }
            $block = [int]$r[2] * 256 + [int]$r[3]
            if ($block -eq ($expect -band 0xFFFF)) {
                $data.Write($r, 4, $r.Length - 4)
                $expect++
            }
            $ack = [byte[]](0, 4, $r[2], $r[3])
            [void]$u.Send($ack, 4, $from)
            if ($r.Length - 4 -lt $size) { break }
        }
    } finally {
        $u.Close()
    }
    $bytes = $data.ToArray()
    if ($options -and $tsize -ne $bytes.Length) { return "error tsize $tsize for $($bytes.Length) bytes" }
    return ,$bytes
}

function Same([object]$got, [byte[]]$want) {
    if ($got -isnot [byte[]] -or $got.Length -ne $want.Length) { return $false }
    for ($i = 0; $i -lt $want.Length; $i++) { if ($got[$i] -ne $want[$i]) { return $false } }
    return $true
}

Push-Location $root
try {
    $boot = Join-Path $work "boot"
    $out = & $Tamxlc netboot tamxos-pi.toml --out $boot 2>&1 | Out-String
    Check ($out -match "wrote .* \(config\.txt, the firmware and tamxos-pi\.img of \d+ bytes, for the Pi's start over the network\)" -and (Test-Path (Join-Path $boot "BCM4345C5.hcd"))) "tamxlc netboot writes the boot files" $out
    $config = Get-Content (Join-Path $boot "config.txt") -Raw
    Check ($config -match "(?m)^kernel=tamxos-pi\.img$" -and $config -match "(?m)^hdmi_force_hotplug=1$" -and $config -notmatch "disable-bt") "the folder's config.txt is the card's, with the PL011 for the radio" $config

    $port = Get-FreeUdpPort
    $job = Start-Job -FilePath (Join-Path $PSScriptRoot "pi-tftp.ps1") -ArgumentList $boot, $port, 4
    $deadline = (Get-Date).AddSeconds(30)
    while (-not ((Receive-Job $job -Keep | Out-String) -match "tftp: serving") -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 200 }
    try {
        $kernel = [IO.File]::ReadAllBytes((Join-Path $boot "tamxos-pi.img"))
        $got = Get-Tftp $port "1a2b3c4d/tamxos-pi.img" $true
        Check (Same $got $kernel) "the kernel comes over TFTP with blksize and tsize behind the serial number" "$(if ($got -is [string]) { $got } else { "$($got.Length) bytes" })"
        $patch = [IO.File]::ReadAllBytes((Join-Path $boot "BCM4345C5.hcd"))
        $got = Get-Tftp $port "BCM4345C5.hcd" $false
        Check (Same $got $patch) "a Bluetooth patch comes in 512-byte blocks without options" "$(if ($got -is [string]) { $got } else { "$($got.Length) bytes" })"
        $got = Get-Tftp $port "1a2b3c4d/missing.bin" $true
        Check ($got -eq "error file not found") "a missing file is refused" "$got"
        $got = Get-Tftp $port "../../secret.txt" $false
        Check ($got -eq "error file not found") "a path outside the folder is refused" "$got"
    } finally {
        Stop-Job $job -ErrorAction SilentlyContinue
        $log = Receive-Job $job -ErrorAction SilentlyContinue | Out-String
        Remove-Job $job -Force -ErrorAction SilentlyContinue
    }
    Check ($log -match "tamxos-pi\.img $($kernel.Length) bytes" -and $log -match "missing\.bin not found") "the server logs each transfer" $log

    $eeprom = Join-Path $work "eeprom"
    $text = & (Join-Path $PSScriptRoot "pi-eeprom.ps1") -TftpIp 192.0.2.1 -Out $eeprom 2>&1 | Out-String
    Check ($text -match "(?m)^BOOT_ORDER=0xf21\r?$" -and $text -match "(?m)^TFTP_IP=192\.0\.2\.1\r?$" -and $text -match "(?m)^BOOT_UART=1\r?$") "pi-eeprom.ps1 sets the card first, the PC as the TFTP server and the bootloader's log" $text
    $upd = [IO.File]::ReadAllBytes((Join-Path $eeprom "pieeprom.upd"))
    $orig = [IO.File]::ReadAllBytes((Join-Path $root "build\pi-eeprom-src\pieeprom-2026-11-17.bin"))
    $first = -1
    $last = -1
    for ($i = 0; $i -lt $orig.Length; $i++) { if ($orig[$i] -ne $upd[$i]) { if ($first -lt 0) { $first = $i }; $last = $i } }
    $conf = [Text.Encoding]::ASCII.GetString($upd, 449816, 160)
    Check ($upd.Length -eq 524288 -and $first -ge 449792 -and $last -lt 520192 -and $conf.Contains("TFTP_IP=192.0.2.1")) "only bootconf.txt of the image changes" "first $first last $last"
    $sig = (Get-Content (Join-Path $eeprom "pieeprom.sig") -Raw) -split "`n"
    Check ($sig[0] -eq (Get-FileHash (Join-Path $eeprom "pieeprom.upd") -Algorithm SHA256).Hash.ToLower() -and $sig[1] -match "^ts: \d+$" -and (Test-Path (Join-Path $eeprom "recovery.bin"))) "pieeprom.sig holds the image's SHA-256 and a time stamp, beside recovery.bin" ($sig -join " | ")
} finally {
    Pop-Location
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
if ($failed -ne 0) {
    Write-Output "FAIL: $failed checks failed"
    exit 1
}
Write-Output "OK: the tools of the Pi's start over the network work"
exit 0
