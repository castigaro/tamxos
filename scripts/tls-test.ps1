# Checks the desktop over TLS 1.3: the handshake with TLS_CHACHA20_POLY1305_SHA256 and the certificate of the boot log (openssl on the server), the page over HTTPS (curl on the server), a WSS login of a throwaway user with tiles (Python's ssl on the server), refused AES-only and TLS 1.2 offers, and the page in headless Edge.
param(
    [string]$ServerHost = "",
    [int]$Port = 8080,
    [int]$HttpsPort = 8444,
    [int]$SshPort = 2222,
    [int]$TimeoutSeconds = 15,
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [string]$Instance = "next",
    [string]$Edge = "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    [switch]$NoEdge,
    [int]$EdgePort = 9333
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 8081 }
    if (-not $PSBoundParameters.ContainsKey("HttpsPort")) { $HttpsPort = 8445 }
    if (-not $PSBoundParameters.ContainsKey("SshPort")) { $SshPort = 2223 }
    if (-not $PSBoundParameters.ContainsKey("Container")) { $Container = "tamxos-next" }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next or leave it out"
}
if ($PSVersionTable.PSVersion.Major -lt 7) { throw "PowerShell 7 is needed for Rfc2898DeriveBytes.Pbkdf2; run the script with pwsh" }
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$identity = Get-SiteKey
$sshOptions = @("-p", "$SshPort", "-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
# Must equal USERS_ITERATIONS in kernel/users.tmxl.
$iterations = 40000
$failures = 0

function Pass([string]$text) { Write-Output "OK: $text" }
function Fail([string]$text) { Write-Output "FAIL: $text"; $script:failures++ }

function Show([string]$output) {
    Write-Output (($output -split "`n" | Select-Object -Last 25) -join "`n")
}

function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return ((& ssh $RemoteAlias $command 2>&1) -join "`n")
}

function Invoke-Tam([string]$command) {
    $ErrorActionPreference = "Continue"
    return (& ssh @sshOptions "tam@$ServerHost" $command 2>&1 | Out-String)
}

function New-Secret([string]$alphabet, [int]$length) {
    $bytes = [System.Security.Cryptography.RandomNumberGenerator]::GetBytes($length)
    return -join ($bytes | ForEach-Object { $alphabet[$_ % $alphabet.Length] })
}

function Test-UserListed([string]$name) {
    $listing = Invoke-Tam "users"
    return $listing -match ("(^|[^a-z0-9_-])" + [regex]::Escape($name) + "([^a-z0-9_-]|$)")
}

# The colon-separated uppercase SHA-256 of DER bytes, the form of the boot log and of openssl.
function Get-Fingerprint([byte[]]$der) {
    $hex = [Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData($der))
    return (($hex -split '(..)' | Where-Object { $_ -ne "" }) -join ":")
}

# The WebSocket client of step 4: Python's ssl module offers ChaCha20-Poly1305, which Windows' Schannel lacks; the PBKDF2 hash replaces @@KEY@@ so that it never appears on a command line.
$wssClient = @'
import base64, hashlib, hmac, os, socket, ssl, struct, sys, time

port = int(sys.argv[1])
user = sys.argv[2].encode()
salt = bytes.fromhex(sys.argv[3])
key = bytes.fromhex("@@KEY@@")
ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
ctx.check_hostname = False
ctx.verify_mode = ssl.CERT_NONE
ctx.minimum_version = ssl.TLSVersion.TLSv1_3
sock = ctx.wrap_socket(socket.create_connection(("127.0.0.1", port), timeout=15), server_hostname="tamxos")
print("cipher", sock.cipher()[0], sock.version())
print("fingerprint", hashlib.sha256(sock.getpeercert(True)).hexdigest())
buf = b""


def more():
    global buf
    data = sock.recv(65536)
    if not data:
        raise EOFError("closed")
    buf += data


def frame():
    global buf
    while True:
        if len(buf) >= 2:
            n = buf[1] & 127
            at = 2
            if n == 126:
                n = struct.unpack(">H", buf[2:4])[0] if len(buf) >= 4 else None
                at = 4
            elif n == 127:
                n = struct.unpack(">Q", buf[2:10])[0] if len(buf) >= 10 else None
                at = 10
            if n is not None and len(buf) >= at + n:
                op = buf[0] & 15
                payload = buf[at:at + n]
                buf = buf[at + n:]
                return op, payload
        more()


def send(payload, op=2):
    mask = os.urandom(4)
    n = len(payload)
    head = bytes([0x80 | op]) + (bytes([0x80 | n]) if n < 126 else bytes([0xFE]) + struct.pack(">H", n))
    sock.sendall(head + mask + bytes(b ^ mask[i % 4] for i, b in enumerate(payload)))


def message(kinds, seconds):
    deadline = time.time() + seconds
    while time.time() < deadline:
        sock.settimeout(max(0.1, deadline - time.time()))
        try:
            op, p = frame()
        except (socket.timeout, EOFError, ssl.SSLError, OSError):
            return None
        if op == 8:
            return None
        if op == 2 and p and p[0] in kinds:
            return p
    return None


wskey = base64.b64encode(os.urandom(16)).decode()
sock.sendall(("GET /ws HTTP/1.1\r\nHost: tamxos\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: " + wskey + "\r\nSec-WebSocket-Version: 13\r\n\r\n").encode())
while b"\r\n\r\n" not in buf:
    more()
head, buf = buf.split(b"\r\n\r\n", 1)
accept = base64.b64encode(hashlib.sha1((wskey + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest())
print("upgrade", head.split(b"\r\n")[0].decode().replace(" ", "_"), "accept-ok" if accept in head else "accept-bad")
info = message({1}, 15)
print("info", "%dx%d" % struct.unpack(">HH", info[1:5]) if info and len(info) >= 5 else "none")
send(b"\x13" + user)
challenge = message({4, 6}, 15)
if challenge and challenge[0] == 4 and len(challenge) == 37:
    print("salt", "ok" if challenge[5:21] == salt else "bad")
    send(b"\x14" + hmac.new(key, challenge[21:37] + b"tamxos-desktop-login", hashlib.sha256).digest())
    answer = message({5, 6}, 15)
    if answer and answer[0] == 5:
        print("login ok", answer[1:].decode())
    else:
        print("login fail", answer[1] if answer and len(answer) > 1 else "none")
    tiles = 0
    deadline = time.time() + 5
    while time.time() < deadline:
        m = message({2, 0x21}, deadline - time.time())
        if m is None:
            break
        if m[0] == 2:
            tiles += 1
            continue
        at = 1
        while at + 2 <= len(m):
            at += 2 + struct.unpack(">H", m[at:at + 2])[0]
            if at > len(m):
                break
            tiles += 1
    print("tiles", tiles)
else:
    print("challenge none" if not challenge else "challenge kind %d" % challenge[0])
send(b"\x03\xe8", 8)
message(set(), 2)
sock.close()
print("done")
'@

# Since M40 the instance listens on SSH alone; the ways this test needs are opened here and closed again at its end.
$accessScript = Join-Path $PSScriptRoot "access.ps1"
$webWas = & $accessScript -Way web -State on -Instance $Instance -ServerHost $ServerHost

# 1: the boot log names the certificate and its fingerprint.
$log = Server "docker logs --tail 5000 $Container 2>&1"
$at = $log.LastIndexOf("kernel: entered kmain")
if ($at -ge 0) { $log = $log.Substring($at) }
$bootPrint = ""
$origin = [regex]::Match($log, "tls: (certificate from disk|new certificate)")
$printLine = [regex]::Match($log, "tls: sha256 fingerprint ((?:[0-9A-F]{2}:){31}[0-9A-F]{2})")
if ($origin.Success -and $printLine.Success) {
    $bootPrint = $printLine.Groups[1].Value
    Pass "the boot log reports 'tls: $($origin.Groups[1].Value)' with fingerprint $bootPrint"
} else {
    Fail "the boot log of $Container has no 'tls:' certificate and fingerprint lines"
}
if ($log -match "access: [a-z ]*\bweb\b") { Pass "the log reports the web desktop opened" } else { Fail "the log does not report the web desktop opened" }

# 2: openssl completes a TLS 1.3 handshake offering only ChaCha20-Poly1305 and gets the boot log's certificate, signed with ECDSA and SHA-256.
$hello = Server "echo | timeout $TimeoutSeconds openssl s_client -connect 127.0.0.1:$HttpsPort -servername tamxos -tls1_3 -ciphersuites TLS_CHACHA20_POLY1305_SHA256 2>&1"
if ($hello -match "TLSv1\.3, Cipher is TLS_CHACHA20_POLY1305_SHA256") { Pass "openssl negotiated TLSv1.3 with TLS_CHACHA20_POLY1305_SHA256" }
else { Fail "openssl did not negotiate TLS_CHACHA20_POLY1305_SHA256. Output:"; Show $hello }
if ($hello -match "Peer signature type: ECDSA" -and $hello -match "Peer signing digest: SHA256") { Pass "the server signed the handshake with ECDSA and SHA-256" }
else { Fail "the handshake signature is not ECDSA with SHA-256" }
if ($hello -match "subject=\s*CN\s*=\s*(TamXOs[^\r\n]*)") { Pass "the certificate's subject is CN = $($Matches[1].Trim())" }
else { Fail "the certificate's subject is not CN = TamXOs ..." }
$pem = [regex]::Match($hello, "-----BEGIN CERTIFICATE-----([A-Za-z0-9+/=\s]+)-----END CERTIFICATE-----")
$certPrint = ""
if ($pem.Success) {
    $certPrint = Get-Fingerprint ([Convert]::FromBase64String(($pem.Groups[1].Value -replace '\s', '')))
    if ($certPrint -eq $bootPrint) { Pass "the certificate's fingerprint equals the boot log's" }
    else { Fail "the certificate's fingerprint $certPrint differs from the boot log's $bootPrint" }
} else {
    Fail "openssl showed no certificate"
}

# 3: plain HTTP serves the same certificate and the page that offers HTTPS; curl fetches the page over TLS 1.3 with ChaCha20-Poly1305.
$crtType = Server "curl -s -m $TimeoutSeconds -o /dev/null -w '%{http_code} %{content_type}' http://127.0.0.1:$Port/tamxos.crt"
$crtHash = (Server "curl -s -m $TimeoutSeconds http://127.0.0.1:$Port/tamxos.crt | sha256sum").Split(" ")[0].ToUpper()
if ($crtType -match "^200 application/x-x509-ca-cert" -and $bootPrint -ne "" -and $crtHash -eq ($bootPrint -replace ":", "")) { Pass "GET /tamxos.crt over HTTP served the certificate of the boot log" }
else { Fail "GET /tamxos.crt answered '$crtType' with SHA-256 $crtHash" }
$plainPage = Server "curl -s -m $TimeoutSeconds http://127.0.0.1:$Port/"
if ($plainPage -match 'id="secure"' -and $plainPage -match 'switch to HTTPS') { Pass "the page over HTTP offers the switch to HTTPS" }
else { Fail "the page over HTTP has no HTTPS link" }
$page = Server "curl -sk -m $TimeoutSeconds --tlsv1.3 --tls13-ciphers TLS_CHACHA20_POLY1305_SHA256 -w '\nHTTP_CODE=%{http_code}' https://127.0.0.1:$HttpsPort/"
if ($page -match "HTTP_CODE=200" -and $page -match '<canvas' -and $page -match 'type="password"') { Pass "curl fetched the page over HTTPS (200, canvas and login form)" }
else { Fail "curl over HTTPS failed. Output:"; Show $page }
$missing = Server "curl -sk -m $TimeoutSeconds --tlsv1.3 -o /dev/null -w '%{http_code}' https://127.0.0.1:$HttpsPort/missing"
if ($missing -eq "404") { Pass "GET /missing over HTTPS answered 404" } else { Fail "GET /missing over HTTPS answered '$missing'" }

# 4: a throwaway user logs in over WSS and receives tiles.
$name = "tls" + (New-Secret "abcdefghijklmnopqrstuvwxyz0123456789" 6)
$password = New-Secret "abcdefghijkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789" 20
$salt = [System.Security.Cryptography.RandomNumberGenerator]::GetBytes(16)
$hash = [System.Security.Cryptography.Rfc2898DeriveBytes]::Pbkdf2([System.Text.Encoding]::UTF8.GetBytes($password), $salt, $iterations, [System.Security.Cryptography.HashAlgorithmName]::SHA256, 32)
$saltHex = [Convert]::ToHexString($salt).ToLower()
$hashHex = [Convert]::ToHexString($hash).ToLower()
$created = $false
try {
    $added = Invoke-Tam ("useradd $name " + 'pbkdf2-sha256$' + $iterations + '$' + $saltHex + '$' + $hashHex)
    if (Test-UserListed $name) { Pass "useradd created $name"; $created = $true }
    else { Fail "useradd $name failed. Output:"; Show $added }
    if ($created) {
        $ErrorActionPreference = "Continue"
        $wss = (($wssClient.Replace("@@KEY@@", $hashHex)) | & ssh $RemoteAlias "timeout 60 python3 - $HttpsPort $name $saltHex" 2>&1) -join "`n"
        $ErrorActionPreference = "Stop"
        if ($wss -match "cipher TLS_CHACHA20_POLY1305_SHA256 TLSv1\.3") { Pass "Python's ssl negotiated TLSv1.3 with TLS_CHACHA20_POLY1305_SHA256" }
        else { Fail "the WSS client did not negotiate ChaCha20-Poly1305 over TLS 1.3" }
        if ($wss -match "fingerprint ([0-9a-f]{64})" -and $Matches[1].ToUpper() -eq ($bootPrint -replace ":", "")) { Pass "the WSS client got the certificate of the boot log" }
        else { Fail "the WSS client got another certificate" }
        if ($wss -match "upgrade HTTP/1\.1_101\S* accept-ok") { Pass "GET /ws over TLS switched to the WebSocket with the right accept key" }
        else { Fail "the WebSocket upgrade over TLS failed" }
        if ($wss -match "info (\d+x\d+)") { Pass "INFO announced $($Matches[1]) over WSS" } else { Fail "no INFO over WSS" }
        if ($wss -match "salt ok") { Pass "the challenge carried the salt of $name" } else { Fail "the challenge did not carry the salt of $name" }
        if ($wss -match "login ok $name") { Pass "$name logged in over WSS (LOGIN_OK)" }
        elseif ($wss -match "login fail 2") { Fail "$name was refused because another user owns the desktop" }
        else { Fail "$name could not log in over WSS" }
        if ($wss -match "tiles (\d+)" -and [int]$Matches[1] -ge 10) { Pass "received $($Matches[1]) tiles over WSS" }
        else { Fail "too few tiles over WSS" }
        if ($wss -notmatch "(?m)^done$") { Fail "the WSS client did not finish. Output:"; Show $wss }
    }
} catch {
    Fail "WSS step failed: $($_.Exception.Message)"
} finally {
    Start-Sleep -Seconds 1
    if ($created) {
        $output = Invoke-Tam "userdel $name"
        # userdel keeps the home, so the throwaway user's goes with it.
        Invoke-Tam "rm -r /home/$name" | Out-Null
        if (-not (Test-UserListed $name)) { Pass "userdel removed $name" } else { Fail "userdel $name left the user in place. Output:"; Show $output }
    }
}

# 5: an offer of AES-GCM alone gets handshake_failure, TLS 1.2 alone gets protocol_version.
$aes = Server "echo | timeout $TimeoutSeconds openssl s_client -connect 127.0.0.1:$HttpsPort -servername tamxos -tls1_3 -ciphersuites TLS_AES_128_GCM_SHA256:TLS_AES_256_GCM_SHA384 2>&1"
if ($aes -match "alert handshake failure|alert number 40") { Pass "an AES-only offer got the alert handshake_failure" }
else { Fail "an AES-only offer did not get handshake_failure. Output:"; Show $aes }
$old = Server "echo | timeout $TimeoutSeconds openssl s_client -connect 127.0.0.1:$HttpsPort -servername tamxos -tls1_2 2>&1"
if ($old -match "alert protocol version|alert number 70") { Pass "a TLS 1.2 offer got the alert protocol_version" }
else { Fail "a TLS 1.2 offer did not get protocol_version. Output:"; Show $old }
$after = Server "echo | timeout $TimeoutSeconds openssl s_client -connect 127.0.0.1:$HttpsPort -servername tamxos -tls1_3 -ciphersuites TLS_CHACHA20_POLY1305_SHA256 2>&1"
if ($after -match "Cipher is TLS_CHACHA20_POLY1305_SHA256") { Pass "a handshake after the refused offers still works" } else { Fail "the server did not recover after the refused offers" }

# Waits for the page Edge opened, lets its script run, and returns its HTML through the DevTools protocol; empty when Edge does not answer.
function Get-EdgeDom([int]$port, [int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    $target = $null
    while (-not $target -and (Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 500
        try {
            $list = Invoke-RestMethod -Uri "http://127.0.0.1:$port/json" -TimeoutSec 2
            $target = $list | Where-Object { $_.type -eq "page" -and $_.url -like "https:*" } | Select-Object -First 1
        } catch { }
    }
    if (-not $target) { return "" }
    # The page's script logs in over WSS; the status settles within a few seconds.
    Start-Sleep -Seconds 6
    $ws = [System.Net.WebSockets.ClientWebSocket]::new()
    try {
        $ws.ConnectAsync([Uri]$target.webSocketDebuggerUrl, [Threading.CancellationToken]::None).Wait(5000) | Out-Null
        $request = '{"id":1,"method":"Runtime.evaluate","params":{"expression":"document.documentElement.outerHTML","returnByValue":true}}'
        $bytes = [Text.Encoding]::UTF8.GetBytes($request)
        $ws.SendAsync([ArraySegment[byte]]::new($bytes), [System.Net.WebSockets.WebSocketMessageType]::Text, $true, [Threading.CancellationToken]::None).Wait(5000) | Out-Null
        $buffer = New-Object byte[] 65536
        $text = New-Object System.Text.StringBuilder
        do {
            $task = $ws.ReceiveAsync([ArraySegment[byte]]::new($buffer), [Threading.CancellationToken]::None)
            if (-not $task.Wait(10000)) { break }
            [void]$text.Append([Text.Encoding]::UTF8.GetString($buffer, 0, $task.Result.Count))
        } while (-not $task.Result.EndOfMessage)
        $answer = $text.ToString() | ConvertFrom-Json
        return [string]$answer.result.result.value
    } catch {
        return ""
    } finally {
        $ws.Dispose()
    }
}

# 6: headless Edge loads the page over HTTPS from this machine; the status shows whether its script reached the WebSocket over WSS.
if ($NoEdge) {
    Write-Output "NOTE: Edge check skipped"
} elseif (-not (Test-Path $Edge)) {
    Fail "Edge not found at $Edge; pass -Edge <path> or -NoEdge"
} else {
    $profileDir = Join-Path ([System.IO.Path]::GetTempPath()) ("tamxos-tls-edge-" + [guid]::NewGuid().ToString("N"))
    $edgeProc = $null
    try {
        $ErrorActionPreference = "Continue"
        # Edge no longer prints --dump-dom, so the page is read through its DevTools protocol on a local port.
        $edgeArgs = @("--headless=new", "--disable-gpu", "--no-first-run", "--user-data-dir=$profileDir", "--ignore-certificate-errors", "--remote-debugging-port=$EdgePort", "https://${ServerHost}:$HttpsPort/")
        $edgeProc = Start-Process -FilePath $Edge -ArgumentList $edgeArgs -PassThru -WindowStyle Hidden
        $dom = Get-EdgeDom $EdgePort 20
        $ErrorActionPreference = "Stop"
        if ($dom -match '<canvas' -and $dom -match 'type="password"') { Pass "Edge loaded the page over HTTPS" } else { Fail "Edge did not load the page over HTTPS" }
        if ($dom -match '<span id="status">([^<]*)</span>') {
            $status = $Matches[1]
            if ($status -match "^connected") { Pass "the page in Edge reached the desktop over WSS (status '$status')" }
            else { Write-Output "NOTE: the page in Edge shows status '$status'" }
        }
    } finally {
        if ($edgeProc) { Stop-Process -Id $edgeProc.Id -Force -ErrorAction SilentlyContinue }
        Get-CimInstance Win32_Process -Filter "Name = 'msedge.exe'" | Where-Object { $_.CommandLine -like "*$profileDir*" } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Milliseconds 500
        if (Test-Path $profileDir) { Remove-Item -Recurse -Force $profileDir -ErrorAction SilentlyContinue }
    }
}

if ($webWas -eq "off") { & $accessScript -Way web -State off -Instance $Instance -ServerHost $ServerHost | Out-Null }
if ($failures -eq 0) { Write-Output "OK: the desktop works over TLS"; exit 0 }
Write-Output "FAIL: $failures step(s) failed"
exit 1
