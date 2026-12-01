# Tests the TamXOs TCP or UDP echo server on port 7007 from the developer machine.
[CmdletBinding()]
param(
    [string]$ServerHost,
    [int]$Port = 7007,
    [string]$Message = "hello TamXOs",
    [int]$TimeoutSeconds = 5,
    [switch]$Udp,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 7008 }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next or leave it out"
}

if (-not $ServerHost) { $ServerHost = Get-SiteHost }

$enc = [System.Text.Encoding]::UTF8
$deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)

function Read-Exactly($stream, [int]$count) {
    $buf = New-Object byte[] $count
    $got = 0
    while ($got -lt $count) {
        $left = ($deadline - [DateTime]::UtcNow).TotalMilliseconds
        if ($left -le 0) { break }
        $stream.ReadTimeout = [int][Math]::Max(1, $left)
        try {
            $n = $stream.Read($buf, $got, $count - $got)
        } catch [System.IO.IOException] {
            break
        }
        if ($n -le 0) { break }
        $got += $n
    }
    return $enc.GetString($buf, 0, $got)
}

function Test-TcpRound($stream, [string]$text) {
    $payload = $enc.GetBytes($text + "`n")
    $stream.Write($payload, 0, $payload.Length)
    $stream.Flush()
    $reply = Read-Exactly $stream $payload.Length
    return @{ Sent = $text + "`n"; Reply = $reply; Bytes = $payload.Length }
}

$messages = @($Message, "second round $Message")
$failed = $false

# Since M40 the echo answers only where /etc/access opens it; it is opened here and closed again at the end.
$echoWas = & (Join-Path $PSScriptRoot "access.ps1") -Way echo -State on -Instance $Instance -ServerHost $ServerHost
try {
    if ($Udp) {
        $client = New-Object System.Net.Sockets.UdpClient
        try {
            $client.Client.ReceiveTimeout = $TimeoutSeconds * 1000
            $client.Connect($ServerHost, $Port)
            foreach ($m in $messages) {
                $payload = $enc.GetBytes($m + "`n")
                [void]$client.Send($payload, $payload.Length)
                $remote = New-Object System.Net.IPEndPoint ([System.Net.IPAddress]::Any, 0)
                try {
                    $reply = $enc.GetString($client.Receive([ref]$remote))
                } catch {
                    Write-Host "FAIL: no UDP reply from ${ServerHost}:$Port within $TimeoutSeconds s ($($_.Exception.Message))"
                    exit 1
                }
                if ($reply -ceq ($m + "`n")) {
                    Write-Host "OK: echo matched ($($payload.Length) bytes)"
                } else {
                    Write-Host "FAIL: sent '$($m)' but received '$($reply.TrimEnd())' ($($reply.Length) bytes)"
                    $failed = $true
                }
            }
        } finally {
            $client.Close()
        }
    } else {
        $client = New-Object System.Net.Sockets.TcpClient
        try {
            $task = $client.ConnectAsync($ServerHost, $Port)
            $connected = $false
            try { $connected = $task.Wait($TimeoutSeconds * 1000) } catch { }
            if (-not $connected -or -not $client.Connected) {
                Write-Host "FAIL: could not connect to ${ServerHost}:$Port"
                exit 1
            }
            $stream = $client.GetStream()
            foreach ($m in $messages) {
                $r = Test-TcpRound $stream $m
                if ($r.Reply -ceq $r.Sent) {
                    Write-Host "OK: echo matched ($($r.Bytes) bytes)"
                } else {
                    Write-Host "FAIL: sent '$($m)' but received '$($r.Reply.TrimEnd())' ($($r.Reply.Length) of $($r.Bytes) bytes)"
                    $failed = $true
                    break
                }
            }
        } finally {
            $client.Close()
        }
    }
} finally {
    if ($echoWas -eq "off") { & (Join-Path $PSScriptRoot "access.ps1") -Way echo -State off -Instance $Instance -ServerHost $ServerHost | Out-Null }
}

if ($failed) { exit 1 }
exit 0
