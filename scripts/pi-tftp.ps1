# A read-only TFTP server for the Raspberry Pi's start over the network (M91b, ADR 0141): serves the files of -Root (build\pi-boot by default, which tamxlc netboot fills) with the options blksize and tsize, drops the serial number the Pi's bootloader puts before every name, and logs each transfer; it runs until stopped.
param(
    [string]$Root = "",
    [int]$Port = 69,
    [int]$Requests = 0
)

$ErrorActionPreference = "Stop"
# A background job has no script folder, so the default is found only when no root is given.
if ($Root -eq "") { $Root = Join-Path (Resolve-Path (Join-Path $PSScriptRoot "..")).Path "build\pi-boot" }
$Root = (Resolve-Path $Root).Path

# The parts of a packet: opcodes, error codes, the default block size and the waits.
$OP_RRQ = 1; $OP_DATA = 3; $OP_ACK = 4; $OP_ERROR = 5; $OP_OACK = 6
$DEFAULT_SIZE = 512
$TRIES = 5
$WAIT_MS = 1000

# A UDP socket on port; Windows would report an ICMP port unreachable of an earlier send as a reset of the next receive (SIO_UDP_CONNRESET), which a server must not take for its own end.
function New-Udp([int]$port) {
    $u = New-Object Net.Sockets.UdpClient($port)
    [void]$u.Client.IOControl(-1744830452, [byte[]](0, 0, 0, 0), $null)
    return $u
}

function Get-U16([byte[]]$b, [int]$at) { return [int]$b[$at] * 256 + [int]$b[$at + 1] }

function New-Packet([int]$op, [int]$value, [byte[]]$data) {
    $p = New-Object byte[] (4 + $data.Length)
    $p[0] = 0; $p[1] = $op; $p[2] = [byte](($value -shr 8) -band 0xFF); $p[3] = [byte]($value -band 0xFF)
    [Array]::Copy($data, 0, $p, 4, $data.Length)
    return ,$p
}

function Send-Error($udp, $peer, [int]$code, [string]$text) {
    $msg = [Text.Encoding]::ASCII.GetBytes($text + [char]0)
    $p = New-Packet $OP_ERROR $code $msg
    [void]$udp.Send($p, $p.Length, $peer)
}

# The file a requested name stands for: a leading serial number (eight hex digits) and backslashes are dropped, and nothing outside the root is served.
function Resolve-Request([string]$name) {
    $parts = @($name -replace '\\', '/' -split '/' | Where-Object { $_ -ne "" -and $_ -ne "." })
    if ($parts.Count -gt 1 -and $parts[0] -match '^[0-9a-fA-F]{8}$') { $parts = $parts[1..($parts.Count - 1)] }
    if ($parts.Count -eq 0 -or ($parts | Where-Object { $_ -eq ".." })) { return $null }
    $path = Join-Path $Root ($parts -join "\")
    if (-not (Test-Path $path -PathType Leaf)) { return $null }
    return $path
}

# Sends packet p and waits for the ACK of block, the socket's receive timeout ending each wait; false after the tries.
function Send-Acked($udp, $peer, [byte[]]$p, [int]$block) {
    $udp.Client.ReceiveTimeout = $WAIT_MS
    for ($t = 0; $t -lt $TRIES; $t++) {
        [void]$udp.Send($p, $p.Length, $peer)
        $deadline = (Get-Date).AddMilliseconds($WAIT_MS)
        while ((Get-Date) -lt $deadline) {
            $from = New-Object Net.IPEndPoint([Net.IPAddress]::Any, 0)
            try { $r = $udp.Receive([ref]$from) } catch [Net.Sockets.SocketException] { break }
            if (-not $from.Equals($peer) -or $r.Length -lt 4) { continue }
            $op = Get-U16 $r 0
            if ($op -eq $OP_ERROR) { return $false }
            if ($op -eq $OP_ACK -and (Get-U16 $r 2) -eq ($block -band 0xFFFF)) { return $true }
        }
    }
    return $false
}

# Serves one read request from its own port, as TFTP's transfer identifiers want.
function Invoke-Transfer($peer, [byte[]]$req) {
    $fields = [Text.Encoding]::ASCII.GetString($req, 2, $req.Length - 2).Split([char]0)
    $name = $fields[0]
    $udp = New-Udp 0
    try {
        $path = Resolve-Request $name
        if (-not $path) {
            Send-Error $udp $peer 1 "file not found"
            Write-Output ("{0:HH:mm:ss} {1} {2} not found" -f (Get-Date), $peer.Address, $name)
            return
        }
        $bytes = [IO.File]::ReadAllBytes($path)
        $size = $DEFAULT_SIZE
        $answers = @()
        for ($i = 2; $i + 1 -lt $fields.Count; $i += 2) {
            $opt = $fields[$i].ToLower(); $val = $fields[$i + 1]
            if ($opt -eq "blksize" -and [int]::TryParse($val, [ref]$null)) {
                $size = [Math]::Max(8, [Math]::Min(65464, [int]$val)); $answers += "blksize"; $answers += "$size"
            } elseif ($opt -eq "tsize") {
                $answers += "tsize"; $answers += "$($bytes.Length)"
            }
        }
        if ($answers.Count -gt 0) {
            $oack = [Text.Encoding]::ASCII.GetBytes((($answers -join [char]0) + [char]0))
            $p = New-Object byte[] (2 + $oack.Length)
            $p[1] = $OP_OACK
            [Array]::Copy($oack, 0, $p, 2, $oack.Length)
            if (-not (Send-Acked $udp $peer $p 0)) { Write-Output ("{0:HH:mm:ss} {1} {2} no ACK of the options" -f (Get-Date), $peer.Address, $name); return }
        }
        $block = 1
        $at = 0
        do {
            $n = [Math]::Min($size, $bytes.Length - $at)
            $chunk = New-Object byte[] $n
            [Array]::Copy($bytes, $at, $chunk, 0, $n)
            $p = New-Packet $OP_DATA ($block -band 0xFFFF) $chunk
            if (-not (Send-Acked $udp $peer $p $block)) { Write-Output ("{0:HH:mm:ss} {1} {2} stopped at block {3}" -f (Get-Date), $peer.Address, $name, $block); return }
            $at += $n
            $block++
        } while ($n -eq $size)
        Write-Output ("{0:HH:mm:ss} {1} {2} {3} bytes" -f (Get-Date), $peer.Address, $name, $bytes.Length)
    } finally {
        $udp.Close()
    }
}

$server = New-Udp $Port
Write-Output "tftp: serving $Root on UDP port $Port"
$served = 0
try {
    while ($Requests -eq 0 -or $served -lt $Requests) {
        $from = New-Object Net.IPEndPoint([Net.IPAddress]::Any, 0)
        $req = $server.Receive([ref]$from)
        if ($req.Length -lt 4 -or (Get-U16 $req 0) -ne $OP_RRQ) {
            $err = New-Udp 0
            Send-Error $err $from 4 "only reads"
            $err.Close()
            continue
        }
        Invoke-Transfer $from $req
        $served++
    }
} finally {
    $server.Close()
}
