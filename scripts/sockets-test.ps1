# Checks the network services of programs (M103, ADR 0154) with programs/pingpong.tmxl: a listener and the ports refused, two processes over the loop to 127.0.0.1 and to the own address, a client from the developer machine on the program port, the limits of the programs' sockets and their end; with -Peer, serve on the other machine with ask and bulk from this one, then the other way where the other reaches this one (arm: tamxos-arm over the Docker host; else a real machine's address).
[CmdletBinding()]
param(
    [string]$ServerHost = "",
    [int]$Port = 0,
    [string]$Instance = "next",
    [string]$User = "tam",
    [string]$Key = "",
    [int]$ProgPort = 0,
    [string]$Peer = "",
    [string]$PeerUser = "tam",
    [string]$PeerKey = "",
    [int]$PeerSshPort = 22,
    [string]$RemoteAlias = "",
    [int]$TimeoutSeconds = 120
)

. (Join-Path $PSScriptRoot "site.ps1")

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

function Expand-Key([string]$k) {
    if ($k -eq "") { return Get-SiteKey }
    if ($k.StartsWith("~")) { return Join-Path $HOME $k.Substring(1).TrimStart('/', '\') }
    return $k
}

# The instances listen on their own ports, and the containers forward the program port 7300 to 7301 and 7302.
if ($Instance -eq "next") {
    if ($Port -eq 0) { $Port = 2223 }
    if ($ProgPort -eq 0) { $ProgPort = 7301 }
} elseif ($Instance -eq "arm") {
    if ($Port -eq 0) { $Port = 2224 }
    if ($ProgPort -eq 0) { $ProgPort = 7302 }
} elseif ($Instance -eq "") {
    if ($Port -eq 0) { $Port = 22 }
    if ($ProgPort -eq 0) { $ProgPort = 7300 }
    if ($ServerHost -eq "") { throw "a real machine needs -ServerHost" }
} else {
    throw "unknown instance $Instance; use next, arm or leave it out"
}
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$failed = 0
function Check([bool]$ok, [string]$what, [string]$detail = "") {
    if ($ok) { Write-Output "OK: $what"; return }
    $script:failed++
    Write-Output "FAIL: $what"
    if ($detail -ne "") { Write-Output "  $($detail.Trim())" }
}

function New-Machine([string]$name, [string]$hostName, [int]$sshPort, [string]$user, [string]$key, [bool]$container) {
    $opts = @("-p", "$sshPort", "-i", (Expand-Key $key), "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "BatchMode=yes", "-o", "ConnectTimeout=20", "-o", "LogLevel=ERROR")
    return @{ Name = $name; Host = $hostName; SshPort = $sshPort; User = $user; Opts = $opts; Container = $container; Ip = "" }
}

function Invoke-Tam($m, [string]$command) {
    return (& ssh @($m.Opts) "$($m.User)@$($m.Host)" $command 2>&1 | Out-String)
}

# Ends what an earlier run left of pingpong, copies the program to /programs/pingpong.tmxl and reads the machine's own address from net.
function Initialize-Machine($m) {
    foreach ($line in ((Invoke-Tam $m "ps") -split "`r?`n")) {
        if ($line -match "^\s*(\d+)\s+\S+\s+(running|ready|sleep|wait|page)\s.*\bpingpong\b") { Invoke-Tam $m "kill $($Matches[1])" | Out-Null }
    }
    Invoke-Tam $m "mkdir /programs" | Out-Null
    $scpOpts = @("-O", "-P", "$($m.SshPort)") + ($m.Opts | Select-Object -Skip 2)
    $o = & scp @scpOpts (Join-Path $root "programs\pingpong.tmxl") "$($m.User)@$($m.Host):/programs/pingpong.tmxl" 2>&1 | Out-String
    $copied = $LASTEXITCODE -eq 0
    $net = Invoke-Tam $m "net"
    if ($net -match "ip (\d+\.\d+\.\d+\.\d+)/") { $m.Ip = $Matches[1] }
    Check ($copied -and $m.Ip -ne "" -and $m.Ip -ne "0.0.0.0") "$($m.Name): pingpong copied, its address is $($m.Ip)" "$o $net"
}

# Starts pingpong with the arguments; its process id, 0 after a failed check.
function Start-Pingpong($m, [string]$arguments) {
    $o = Invoke-Tam $m "start /programs/pingpong.tmxl $arguments"
    if ($o -match "started (\d+)") { return [int]$Matches[1] }
    # The check's lines go to the host, so that the caller gets the id alone.
    Check $false "$($m.Name): start pingpong $arguments" $o | ForEach-Object { Write-Host $_ }
    return 0
}

# The process's log once it matches the pattern, or the last one after the timeout.
function Wait-Log($m, [int]$id, [string]$pattern, [int]$seconds = $TimeoutSeconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    do {
        $log = Invoke-Tam $m "log $id"
        if ($log -match $pattern) { return $log }
        Start-Sleep -Milliseconds 500
    } while ((Get-Date) -lt $deadline)
    return $log
}

function Get-ProgramLines($m) {
    return @((Invoke-Tam $m "net") -split "`r?`n" | Where-Object { $_ -match "^program \d+ pingpong " })
}

# Runs ask with count records to address and port on machine m; $script:asked tells whether it passed.
function Invoke-Ask($m, [string]$address, [int]$port, [int]$count, [string]$what) {
    $script:asked = $false
    $id = Start-Pingpong $m "ask $address $port $count"
    if ($id -eq 0) { return }
    $log = Wait-Log $m $id "pingpong: (ok|bad|no answer|refused)"
    if ($log -match "pingpong: ok $count total (\d+) median (\d+) max (\d+) mean (\d+) us") {
        $script:asked = $true
        Check $true "$what`: $count round trips, median $($Matches[2]) ms, max $($Matches[3]) ms, mean $($Matches[4]) us, $($Matches[1]) ms in all"
        return
    }
    Check $false $what $log
}

function Invoke-Bulk($m, [string]$address, [int]$port, [int]$kib, [string]$what) {
    $id = Start-Pingpong $m "bulk $address $port $kib"
    if ($id -eq 0) { return }
    $log = Wait-Log $m $id "pingpong: (bulk \d+ KiB in|bad|no answer|refused|bulk stalled)"
    $ok = $log -match "pingpong: bulk $kib KiB in (\d+) ms"
    $rate = ""
    if ($ok -and [int]$Matches[1] -gt 0) { $rate = ", {0:N2} MiB/s" -f ($kib / 1024.0 / ([int]$Matches[1] / 1000.0)) }
    if ($ok) { Check $true "$what`: $kib KiB through the echo in $($Matches[1]) ms$rate"; return }
    Check $false $what $log
}

function Read-Exactly($stream, [int]$count, [int]$timeoutMs) {
    $buf = New-Object byte[] $count
    $got = 0
    $deadline = [DateTime]::UtcNow.AddMilliseconds($timeoutMs)
    while ($got -lt $count) {
        $left = ($deadline - [DateTime]::UtcNow).TotalMilliseconds
        if ($left -le 0) { break }
        $stream.ReadTimeout = [int][Math]::Max(1, $left)
        try { $n = $stream.Read($buf, $got, $count - $got) } catch [System.IO.IOException] { break }
        if ($n -le 0) { break }
        $got += $n
    }
    if ($got -lt $count) { return $null }
    return $buf
}

function Test-Same([byte[]]$a, [byte[]]$b) {
    if ($null -eq $a -or $null -eq $b -or $a.Length -ne $b.Length) { return $false }
    for ($i = 0; $i -lt $a.Length; $i++) { if ($a[$i] -ne $b[$i]) { return $false } }
    return $true
}

# The checks on one machine: the listener, the refusals, the loop, a client from outside, the limits and the end.
function Test-Single($t) {
    $serve = Start-Pingpong $t "serve 7300"
    if ($serve -eq 0) { return }
    $log = Wait-Log $t $serve "pingpong: (serving|listen)"
    Check ($log -match "pingpong: serving 7300") "$($t.Name): serve listens on 7300" $log
    $net = Invoke-Tam $t "net"
    Check ($net -match "(?m)^program $serve pingpong listen 7300" -and $net -match "(?m)^loop \d+ dropped \d+") "$($t.Name): net shows the listener of process $serve and the loop" $net

    foreach ($p in @(22, 80, 1023, 5900, 7300)) {
        $id = Start-Pingpong $t "serve $p"
        if ($id -eq 0) { continue }
        $l = Wait-Log $t $id "pingpong: (listen \d+ refused|serving)" 60
        Check ($l -match "pingpong: listen $p refused port not allowed or taken") "$($t.Name): a second program may not listen on $p" $l
    }

    $loopBefore = 0
    if ((Invoke-Tam $t "net") -match "(?m)^loop (\d+)") { $loopBefore = [int64]$Matches[1] }
    Invoke-Ask $t "127.0.0.1" 7300 200 "$($t.Name): two processes over the loop to 127.0.0.1"
    Invoke-Ask $t $t.Ip 7300 200 "$($t.Name): two processes over the loop to the own address $($t.Ip)"
    Invoke-Bulk $t "127.0.0.1" 7300 1024 "$($t.Name): bulk over the loop"
    $loopAfter = 0
    if ((Invoke-Tam $t "net") -match "(?m)^loop (\d+) dropped (\d+)") { $loopAfter = [int64]$Matches[1] }
    Check ($loopAfter -gt $loopBefore + 800) "$($t.Name): the loop delivered $($loopAfter - $loopBefore) packets"

    # A client on the developer machine, through the container's forwarded port or straight to a real machine.
    $client = New-Object System.Net.Sockets.TcpClient
    try {
        $client.Connect($ServerHost, $ProgPort)
        $client.NoDelay = $true
        $stream = $client.GetStream()
        $rtts = New-Object System.Collections.Generic.List[double]
        $good = 0
        for ($i = 0; $i -lt 100; $i++) {
            $rec = New-Object byte[] 16
            [BitConverter]::GetBytes([uint64]$i).CopyTo($rec, 0)
            [BitConverter]::GetBytes([uint64][DateTime]::UtcNow.Ticks).CopyTo($rec, 8)
            $sw = [Diagnostics.Stopwatch]::StartNew()
            $stream.Write($rec, 0, 16)
            $echo = Read-Exactly $stream 16 10000
            $rtts.Add($sw.Elapsed.TotalMilliseconds)
            if (Test-Same $rec $echo) { $good++ } else { break }
        }
        $sorted = $rtts | Sort-Object
        $median = if ($sorted.Count -gt 0) { "{0:N2}" -f $sorted[[int]($sorted.Count / 2)] } else { "-" }
        Check ($good -eq 100) "$($t.Name): 100 records from the developer machine to ${ServerHost}:$ProgPort come back, median $median ms" "$good of 100"
        $bytes = New-Object byte[] (1MB)
        (New-Object Random 103).NextBytes($bytes)
        $sw = [Diagnostics.Stopwatch]::StartNew()
        $same = $true
        for ($off = 0; $off -lt $bytes.Length -and $same; $off += 16384) {
            $stream.Write($bytes, $off, 16384)
            $back = Read-Exactly $stream 16384 20000
            $piece = New-Object byte[] 16384
            [Array]::Copy($bytes, $off, $piece, 0, 16384)
            $same = Test-Same $piece $back
        }
        $ms = [int]$sw.Elapsed.TotalMilliseconds
        Check $same "$($t.Name): 1 MiB of random bytes from the developer machine through the echo intact in $ms ms"
    } catch {
        Check $false "$($t.Name): a client from the developer machine on ${ServerHost}:$ProgPort" $_.Exception.Message
    } finally {
        $client.Close()
    }
    # QEMU's forward keeps the client's own address, so serve names one that is not the machine's.
    $pattern = "pingpong: client (?!" + [regex]::Escape($t.Ip) + ":)\d+\.\d+\.\d+\.\d+:\d+"
    $log = Wait-Log $t $serve $pattern 10
    Check ($log -match $pattern) "$($t.Name): serve logged the client from outside" $log

    # TIME_WAIT of the earlier connections counts to the programs' share for 2 s.
    Start-Sleep -Seconds 3
    $holds = @()
    for ($k = 0; $k -lt 3; $k++) {
        $id = Start-Pingpong $t "hold 127.0.0.1 7300 30"
        if ($id -ne 0) {
            $holds += $id
            $l = Wait-Log $t $id "pingpong: (holding|refused|no answer)" 60
            Check ($l -match "pingpong: holding") "$($t.Name): hold $($k + 1) is connected" $l
        }
    }
    $lines = Get-ProgramLines $t
    $conns = @($lines | Where-Object { $_ -notmatch " listen \d+$" })
    Check ($conns.Count -eq 6) "$($t.Name): net shows six programs' connections beside the listener" ($lines -join "`n")
    $fourth = Start-Pingpong $t "hold 127.0.0.1 7300 30"
    if ($fourth -ne 0) {
        $l = Wait-Log $t $fourth "pingpong: (holding|refused|no answer)" 60
        Check ($l -match "pingpong: refused too many sockets") "$($t.Name): a fourth hold is refused, all programs hold six TCP slots" $l
    }

    $k = Invoke-Tam $t "kill $serve"
    Check ($k -match "killed $serve") "$($t.Name): serve is killed" $k
    foreach ($id in $holds) {
        $l = Wait-Log $t $id "pingpong: (closed by peer|released)" 30
        Check ($l -match "pingpong: closed by peer") "$($t.Name): hold $id sees the end of serve" $l
    }
    Start-Sleep -Seconds 3
    $lines = Get-ProgramLines $t
    Check ($lines.Count -eq 0) "$($t.Name): net shows no program's socket after the end" ($lines -join "`n")
}

# serve on machine b, ask and bulk from machine a to address and port; $script:asked tells whether a reached b.
function Test-Direction($a, $b, [string]$address, [int]$port) {
    $script:asked = $false
    $serve = Start-Pingpong $b "serve 7300"
    if ($serve -eq 0) { return }
    $log = Wait-Log $b $serve "pingpong: (serving|listen)"
    Check ($log -match "pingpong: serving 7300") "$($b.Name): serve listens on 7300" $log
    Invoke-Ask $a $address $port 200 "$($a.Name) -> $($b.Name) at ${address}:$port"
    $reached = $script:asked
    if ($reached) { Invoke-Bulk $a $address $port 1024 "$($a.Name) -> $($b.Name)" }
    Invoke-Tam $b "kill $serve" | Out-Null
    Start-Sleep -Seconds 3
    $script:asked = $reached
}

# The Docker host's IPv4 address, which TamXOs needs as a number.
function Get-HostIp {
    if ($ServerHost -match '^\d+\.\d+\.\d+\.\d+$') { return $ServerHost }
    return ([System.Net.Dns]::GetHostAddresses($ServerHost) | Where-Object { $_.AddressFamily -eq "InterNetwork" } | Select-Object -First 1).ToString()
}

$target = New-Machine $(if ($Instance -eq "") { $ServerHost } else { "tamxos-$Instance" }) $ServerHost $Port $User $Key ($Instance -ne "")
Initialize-Machine $target
Test-Single $target

if ($Peer -ne "") {
    $startedArm = $false
    if ($Peer -eq "arm") {
        if ($Instance -ne "next") { throw "-Peer arm pairs with -Instance next" }
        $names = & ssh $RemoteAlias "docker ps --format '{{.Names}}'" 2>&1 | Out-String
        if ($names -notmatch "(?m)^tamxos-arm\s*$") {
            & (Join-Path $PSScriptRoot "deploy.ps1") -Instance arm | Out-Host
            $startedArm = $true
        }
        $peerM = New-Machine "tamxos-arm" $ServerHost 2224 "tam" "" $true
    } else {
        $peerM = New-Machine $Peer $Peer $PeerSshPort $PeerUser $PeerKey $false
    }
    try {
        Initialize-Machine $peerM
        if ($Peer -eq "arm") {
            # Both containers reach each other through the Docker host's forwarded ports; the bridge's gateway is the second way.
            $hostIp = Get-HostIp
            Test-Direction $target $peerM $hostIp 7302
            if (-not $script:asked) {
                $gw = (& ssh $RemoteAlias "docker network inspect bridge --format '{{range .IPAM.Config}}{{.Gateway}}{{end}}'" 2>&1 | Out-String).Trim()
                Write-Output "NOTE: trying the bridge's gateway $gw instead of $hostIp"
                $hostIp = $gw
                Test-Direction $target $peerM $hostIp 7302
            }
            if ($script:asked) { Test-Direction $peerM $target $hostIp 7301 }
        } else {
            Test-Direction $target $peerM $peerM.Ip 7300
            # A container is not reachable from the LAN; a real machine is reached at its own address.
            if (-not $target.Container) { Test-Direction $peerM $target $target.Ip 7300 }
        }
    } finally {
        if ($startedArm) { & (Join-Path $PSScriptRoot "deploy.ps1") -Instance arm -Down | Out-Host }
    }
}

if ($failed -ne 0) {
    Write-Output "FAIL: $failed checks failed"
    exit 1
}
Write-Output "OK: programs talk TCP"
exit 0
