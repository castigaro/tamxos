# Fetches the TamXOs desktop page, creates temporary users over SSH, logs viewers in over the remote desktop WebSocket, counts tiles, types a command, moves and resizes the window with the serial log as proof, checks refused logins and the session rules, then removes the users.
param(
    [string]$ServerHost = "",
    [int]$Port = 8080,
    [int]$SshPort = 2222,
    [int]$TimeoutSeconds = 15,
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos",
    [string]$Instance = "next",
    # Skips the step that starts a program, for desk-load-test, whose builds refuse every start of the first core (M53).
    [switch]$NoStart
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 8081 }
    if (-not $PSBoundParameters.ContainsKey("SshPort")) { $SshPort = 2223 }
    if (-not $PSBoundParameters.ContainsKey("Container")) { $Container = "tamxos-next" }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next or leave it out"
}
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$base = "http://${ServerHost}:$Port"
$identity = Get-SiteKey
$sshOptions = @("-p", "$SshPort", "-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$iterations = 40000
$failures = 0

function Pass([string]$text) { Write-Output "OK: $text" }
function Fail([string]$text) { Write-Output "FAIL: $text"; $script:failures++ }

function Invoke-Tam([string]$command) {
    $ErrorActionPreference = "Continue"
    return (& ssh @sshOptions "tam@$ServerHost" $command 2>&1 | Out-String)
}

function New-Secret([string]$alphabet, [int]$length) {
    $bytes = [System.Security.Cryptography.RandomNumberGenerator]::GetBytes($length)
    return -join ($bytes | ForEach-Object { $alphabet[$_ % $alphabet.Length] })
}

function Get-Pbkdf2([string]$password, [byte[]]$salt, [int]$count) {
    return [System.Security.Cryptography.Rfc2898DeriveBytes]::Pbkdf2([System.Text.Encoding]::UTF8.GetBytes($password), $salt, $count, [System.Security.Cryptography.HashAlgorithmName]::SHA256, 32)
}

# A temporary user: a random name and password and the hash string computed here, so the password never crosses the network.
function New-TestUser([string]$prefix) {
    $name = $prefix + (New-Secret "abcdefghijklmnopqrstuvwxyz0123456789" 6)
    $password = New-Secret "abcdefghijkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789" 20
    $salt = [System.Security.Cryptography.RandomNumberGenerator]::GetBytes(16)
    $hash = Get-Pbkdf2 $password $salt $iterations
    $text = 'pbkdf2-sha256$' + $iterations + '$' + [Convert]::ToHexString($salt).ToLower() + '$' + [Convert]::ToHexString($hash).ToLower()
    return [pscustomobject]@{ Name = $name; Password = $password; Hash = $text }
}

function Test-UserListed([string]$name) {
    $listing = Invoke-Tam "users"
    return $listing -match ("(^|[^a-z0-9_-])" + [regex]::Escape($name) + "([^a-z0-9_-]|$)")
}

function Add-TestUser($user) {
    $output = Invoke-Tam "useradd $($user.Name) $($user.Hash)"
    if (Test-UserListed $user.Name) { Pass "useradd created $($user.Name)"; return $true }
    Fail "useradd $($user.Name) failed. Output:"
    Write-Output $output
    return $false
}

function Remove-TestUser($user) {
    $output = Invoke-Tam "userdel $($user.Name)"
    # userdel keeps the home, so the throwaway user's goes with it.
    Invoke-Tam "rm -r /home/$($user.Name)" | Out-Null
    if (-not (Test-UserListed $user.Name)) { Pass "userdel removed $($user.Name)" }
    else { Fail "userdel $($user.Name) left the user in place. Output:"; Write-Output $output }
}

# A viewer is a WebSocket with its own receive buffer, pending receive and partial message.
function New-Viewer {
    return [pscustomobject]@{
        Socket  = New-Object System.Net.WebSockets.ClientWebSocket
        Buffer  = New-Object byte[] 65536
        Pending = $null
        Partial = New-Object System.IO.MemoryStream
    }
}

function Connect-Viewer($viewer) {
    $cts = New-Object System.Threading.CancellationTokenSource($TimeoutSeconds * 1000)
    try {
        $viewer.Socket.ConnectAsync([Uri]"ws://${ServerHost}:$Port/ws", $cts.Token).GetAwaiter().GetResult() | Out-Null
    } finally {
        $cts.Dispose()
    }
}

# A receive that times out stays pending instead of being cancelled, because cancelling aborts the socket.
function Receive-Message($viewer, [int]$milliseconds) {
    $deadline = [DateTime]::UtcNow.AddMilliseconds($milliseconds)
    while ($true) {
        if ($null -eq $viewer.Pending) {
            if ($viewer.Socket.State -ne [System.Net.WebSockets.WebSocketState]::Open) { return $null }
            $segment = New-Object System.ArraySegment[byte] -ArgumentList @(, $viewer.Buffer)
            $viewer.Pending = $viewer.Socket.ReceiveAsync($segment, [System.Threading.CancellationToken]::None)
        }
        $left = [int]($deadline - [DateTime]::UtcNow).TotalMilliseconds
        if ($left -le 0) { return $null }
        try {
            if (-not $viewer.Pending.Wait($left)) { return $null }
        } catch {
            $viewer.Pending = $null
            return $null
        }
        $result = $viewer.Pending.Result
        $viewer.Pending = $null
        if ($result.MessageType -eq [System.Net.WebSockets.WebSocketMessageType]::Close) { return $null }
        $viewer.Partial.Write($viewer.Buffer, 0, $result.Count)
        if ($result.EndOfMessage) {
            $bytes = $viewer.Partial.ToArray()
            $viewer.Partial.SetLength(0)
            return , $bytes
        }
    }
}

# Waits for the next message of one of the kinds; tiles and other messages in between are skipped.
function Receive-Kind($viewer, [int[]]$kinds, [int]$milliseconds) {
    $deadline = [DateTime]::UtcNow.AddMilliseconds($milliseconds)
    while ($true) {
        $left = [int]($deadline - [DateTime]::UtcNow).TotalMilliseconds
        if ($left -le 0) { return $null }
        $message = Receive-Message $viewer $left
        if ($null -eq $message) { return $null }
        if ($message.Length -gt 0 -and $kinds -contains [int]$message[0]) { return , $message }
    }
}

# Counts the tiles of one message: a TILE is one, a TILES message (1.4.1) holds TILE messages behind their lengths as big-endian u16.
function Count-Tiles([byte[]]$message) {
    if ($message.Length -eq 0) { return 0 }
    if ($message[0] -eq 2) { return 1 }
    if ($message[0] -ne 0x21) { return 0 }
    $count = 0
    $at = 1
    while ($at + 2 -le $message.Length) {
        $at += 2 + [int]$message[$at] * 256 + [int]$message[$at + 1]
        if ($at -gt $message.Length) { break }
        $count++
    }
    return $count
}

function Collect-Tiles($viewer, [int]$seconds) {
    $tiles = 0
    $deadline = [DateTime]::UtcNow.AddSeconds($seconds)
    while ($viewer.Socket.State -eq [System.Net.WebSockets.WebSocketState]::Open) {
        $left = [int]($deadline - [DateTime]::UtcNow).TotalMilliseconds
        if ($left -le 0) { break }
        $message = Receive-Message $viewer $left
        if ($null -eq $message) { break }
        $tiles += Count-Tiles $message
    }
    return $tiles
}

function Send-Bytes($viewer, [byte[]]$bytes) {
    $segment = New-Object System.ArraySegment[byte] -ArgumentList @(, $bytes)
    $cts = New-Object System.Threading.CancellationTokenSource($TimeoutSeconds * 1000)
    $viewer.Socket.SendAsync($segment, [System.Net.WebSockets.WebSocketMessageType]::Binary, $true, $cts.Token).GetAwaiter().GetResult() | Out-Null
    $cts.Dispose()
}

function Send-Text($viewer, [string]$text) {
    foreach ($char in $text.ToCharArray()) { Send-Bytes $viewer ([byte[]]@(0x10, [byte][int]$char)) }
    Send-Bytes $viewer ([byte[]]@(0x10, 13))
}

# Sends key bytes as KEY messages, without the Enter that Send-Text adds.
function Send-Keys($viewer, [byte[]]$bytes) {
    foreach ($b in $bytes) { Send-Bytes $viewer ([byte[]]@(0x10, $b)) }
}

function Wait-Info($viewer) {
    $info = Receive-Message $viewer ($TimeoutSeconds * 1000)
    if ($null -ne $info -and $info.Length -ge 5 -and $info[0] -eq 1) { return , $info }
    return $null
}

# Sends LOGIN_USER, answers the challenge with HMAC-SHA256 under the PBKDF2 hash over the nonce and "tamxos-desktop-login", and reports the answer.
function Invoke-Login($viewer, [string]$name, [string]$password) {
    $result = [pscustomobject]@{ Kind = 0; Reason = 0; Name = ""; Salt = ""; Iterations = 0 }
    Send-Bytes $viewer ([byte[]](@(0x13) + [System.Text.Encoding]::ASCII.GetBytes($name)))
    $challenge = Receive-Kind $viewer @(4, 6) ($TimeoutSeconds * 1000)
    if ($null -eq $challenge) { return $result }
    if ($challenge[0] -eq 6) { $result.Kind = 6; $result.Reason = $challenge[1]; return $result }
    if ($challenge.Length -ne 37) { return $result }
    $result.Iterations = ([long]$challenge[1] -shl 24) -bor ([long]$challenge[2] -shl 16) -bor ([long]$challenge[3] -shl 8) -bor [long]$challenge[4]
    $salt = [byte[]]$challenge[5..20]
    $result.Salt = [Convert]::ToHexString($salt)
    $hash = Get-Pbkdf2 $password $salt ([int]$result.Iterations)
    $data = [byte[]]([byte[]]$challenge[21..36] + [System.Text.Encoding]::ASCII.GetBytes("tamxos-desktop-login"))
    $proof = [System.Security.Cryptography.HMACSHA256]::HashData($hash, $data)
    Send-Bytes $viewer ([byte[]](@(0x14) + $proof))
    $answer = Receive-Kind $viewer @(5, 6) ($TimeoutSeconds * 1000)
    if ($null -eq $answer) { return $result }
    $result.Kind = $answer[0]
    if ($answer[0] -eq 5) { $result.Name = [System.Text.Encoding]::ASCII.GetString($answer, 1, $answer.Length - 1) }
    elseif ($answer.Length -ge 2) { $result.Reason = $answer[1] }
    return $result
}

function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return ((& ssh $RemoteAlias $command 2>&1) -join "`n")
}

$testStart = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()

# The geometry of the test's own window as the log last reported a move of it, or where it opened, the first shell window since the test began (M101 opens it in the middle), or the default 16,32 size 80x24: only lines since the test began count, since another session before it (a user who maximized a window, 0.56.1) would be taken for the test's fresh window otherwise.
function Get-Geometry {
    $log = Server "docker logs --since $testStart $Container 2>&1"
    $at = $log.LastIndexOf("kernel: entered kmain")
    if ($at -ge 0) { $log = $log.Substring($at) }
    $found = [regex]::Matches($log, "desktop: window at (\d+),(\d+) size (\d+)x(\d+)")
    if ($found.Count -eq 0) {
        $opened = [regex]::Matches($log, "desktop: window opened at (\d+),(\d+) size (\d+)x(\d+)")
        if ($opened.Count -eq 0) { return [pscustomobject]@{ X = 16; Y = 32; Cols = 80; Rows = 24 } }
        $first = $opened[0]
        return [pscustomobject]@{ X = [int]$first.Groups[1].Value; Y = [int]$first.Groups[2].Value; Cols = [int]$first.Groups[3].Value; Rows = [int]$first.Groups[4].Value }
    }
    $last = $found[$found.Count - 1]
    return [pscustomobject]@{ X = [int]$last.Groups[1].Value; Y = [int]$last.Groups[2].Value; Cols = [int]$last.Groups[3].Value; Rows = [int]$last.Groups[4].Value }
}

function Send-Mouse($viewer, [int]$x, [int]$y, [int]$buttons) {
    Send-Bytes $viewer ([byte[]]@(0x11, ($x -shr 8), ($x -band 255), ($y -shr 8), ($y -band 255), $buttons))
    Start-Sleep -Milliseconds 50
}

# Drags with the left button from x, y by dx, dy through MOUSE messages and waits for the serial line with the expected geometry.
function Drag-Window($viewer, [int]$x, [int]$y, [int]$dx, [int]$dy, [string]$expect, [string]$what) {
    $pattern = [regex]::Escape("desktop: window at $expect")
    $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
    $before = ([regex]::Matches((Server "docker logs --since $since $Container 2>&1"), $pattern)).Count
    Send-Mouse $viewer $x $y 0
    Send-Mouse $viewer $x $y 1
    Send-Mouse $viewer ($x + [int]($dx / 2)) ($y + [int]($dy / 2)) 1
    Send-Mouse $viewer ($x + $dx) ($y + $dy) 1
    Send-Mouse $viewer ($x + $dx) ($y + $dy) 0
    Collect-Tiles $viewer 1 | Out-Null
    $deadline = (Get-Date).AddSeconds(10)
    $log = ""
    do {
        $log = Server "docker logs --since $since $Container 2>&1"
        if (([regex]::Matches($log, $pattern)).Count -gt $before) { Pass "$what reported 'desktop: window at $expect'"; return }
        Start-Sleep -Seconds 1
    } while ((Get-Date) -lt $deadline)
    Fail "$what did not report 'desktop: window at $expect'. Log:"
    Write-Output (($log -split "`n" | Select-Object -Last 20) -join "`n")
}

# Moves the window back to 16,32 first, so the default size always fits, then resizes it to 80x24.
function Restore-Window($viewer) {
    $g = Get-Geometry
    if ($g.X -ne 16 -or $g.Y -ne 32) {
        Drag-Window $viewer ($g.X + 100) ($g.Y + 6) (16 - $g.X) (32 - $g.Y) "16,32 size $($g.Cols)x$($g.Rows)" "moving the window back"
    }
    if ($g.Cols -ne 80 -or $g.Rows -ne 24) {
        Drag-Window $viewer (16 + 100) (32 + $g.Rows * 10 + 22 - 4) ((80 - $g.Cols) * 8) ((24 - $g.Rows) * 10) "16,32 size 80x24" "resizing the window back"
    }
}

function Close-Viewer($viewer) {
    try {
        if ($viewer.Socket.State -eq [System.Net.WebSockets.WebSocketState]::Open) {
            $cts = New-Object System.Threading.CancellationTokenSource($TimeoutSeconds * 1000)
            $viewer.Socket.CloseOutputAsync([System.Net.WebSockets.WebSocketCloseStatus]::NormalClosure, "done", $cts.Token).GetAwaiter().GetResult() | Out-Null
            $cts.Dispose()
        }
    } catch {
    }
    $viewer.Socket.Dispose()
}
# Since M40 the instance listens on SSH alone; the ways this test needs are opened here and closed again at its end.
$accessScript = Join-Path $PSScriptRoot "access.ps1"
$webWas = & $accessScript -Way web -State on -Instance $Instance -ServerHost $ServerHost

try {
    $page = Invoke-WebRequest -Uri "$base/" -UseBasicParsing -TimeoutSec $TimeoutSeconds
    if ($page.StatusCode -eq 200 -and $page.Content -match '<canvas' -and $page.Content -match 'type="password"') { Pass "GET / answered 200 with a canvas and a login form" }
    else { Fail "GET / answered $($page.StatusCode) without a canvas and a login form" }
} catch {
    Fail "GET / failed: $($_.Exception.Message)"
}

try {
    Invoke-WebRequest -Uri "$base/missing" -UseBasicParsing -TimeoutSec $TimeoutSeconds | Out-Null
    Fail "GET /missing did not answer 404"
} catch {
    $response = $_.Exception.Response
    if ($null -ne $response -and [int]$response.StatusCode -eq 404) { Pass "GET /missing answered 404" }
    else { Fail "GET /missing failed: $($_.Exception.Message)" }
}

$owner = New-TestUser "dta"
$other = New-TestUser "dtb"
$created = @()
try {
    foreach ($user in @($owner, $other)) {
        if (Add-TestUser $user) { $created += $user }
    }
    if ($created.Count -ne 2) { throw "the temporary users could not be created" }

    # Refused logins: a wrong password, then an unknown name twice, whose fake challenges carry the same salt; the third failure closes the connection.
    $viewer = New-Viewer
    try {
        Connect-Viewer $viewer
        if ($null -eq (Wait-Info $viewer)) { Fail "no INFO before the login" }
        $wrong = Invoke-Login $viewer $owner.Name ("x" + $owner.Password)
        if ($wrong.Kind -eq 6 -and $wrong.Reason -eq 1) { Pass "a wrong password was refused" } else { Fail "a wrong password got answer $($wrong.Kind) reason $($wrong.Reason)" }
        $unknown = "nouser" + (New-Secret "abcdefghijklmnopqrstuvwxyz" 6)
        $first = Invoke-Login $viewer $unknown "whatever password"
        $second = Invoke-Login $viewer $unknown "whatever password"
        if ($first.Kind -eq 6 -and $second.Kind -eq 6 -and $first.Salt.Length -eq 32 -and $first.Salt -eq $second.Salt -and $first.Iterations -gt 0) {
            Pass "an unknown user got a fake challenge with a stable salt and was refused"
        } else {
            Fail "unknown user: answers $($first.Kind) and $($second.Kind), salts '$($first.Salt)' and '$($second.Salt)'"
        }
        $closed = $null -eq (Receive-Message $viewer 3000)
        if ($closed -and $viewer.Socket.State -ne [System.Net.WebSockets.WebSocketState]::Open) { Pass "the third failure closed the connection" }
        else { Fail "the connection stayed open after three failures" }
    } catch {
        Fail "refused-login step failed: $($_.Exception.Message)"
    } finally {
        Close-Viewer $viewer
    }

    # One viewer: INFO, no tiles before the login, then the login, a full picture, a typed command and a mouse event.
    $viewer = New-Viewer
    try {
        Connect-Viewer $viewer
        Pass "WebSocket connected"
        $info = Wait-Info $viewer
        if ($null -ne $info) {
            $width = $info[1] * 256 + $info[2]
            $height = $info[3] * 256 + $info[4]
            # The screen size is the framebuffer's, which the kernel logs at boot: 1024x768 through the BIOS, the GOP mode through UEFI.
            $fbLines = [regex]::Matches((Server "docker logs --tail 5000 $Container 2>&1"), "kernel: framebuffer (\d+)x(\d+)")
            $expected = "1024x768"
            if ($fbLines.Count -gt 0) { $last = $fbLines[$fbLines.Count - 1]; $expected = $last.Groups[1].Value + "x" + $last.Groups[2].Value }
            if ("${width}x$height" -eq $expected) { Pass "INFO announced ${width}x$height" }
            else { Fail "INFO announced ${width}x$height, expected $expected" }
        } else {
            Fail "first message was not an INFO message"
        }
        Send-Text $viewer "version"
        $early = Collect-Tiles $viewer 2
        if ($early -eq 0) { Pass "no tiles before the login, keys ignored" } else { Fail "$early tiles arrived before the login" }

        $login = Invoke-Login $viewer $owner.Name $owner.Password
        if ($login.Kind -eq 5 -and $login.Name -eq $owner.Name) { Pass "$($owner.Name) logged in (LOGIN_OK)" }
        else { Fail "login of $($owner.Name) got answer $($login.Kind) reason $($login.Reason)" }

        # One place at a time (0.67.0): the viewer's login moved the desktop into memory, and the local screen shows the login screen, which the log names.
        if ((Server "docker logs --since $testStart $Container 2>&1") -match "desktop: the monitor shows the login screen for a viewer") { Pass "the log says the monitor shows the login screen while a viewer is in" } else { Fail "the log does not say the monitor shows the login screen" }
        Send-Bytes $viewer ([byte[]]@(0x10, 13))

        $tiles = Collect-Tiles $viewer 5
        if ($tiles -ge 10) { Pass "received $tiles tiles after the login and the shell window" } else { Fail "received only $tiles tiles, expected at least 10" }
        # The window opened in the middle (M101); the steps below point at the default corner, so it goes there first.
        Restore-Window $viewer
        Collect-Tiles $viewer 2 | Out-Null

        Send-Text $viewer "whoami"
        $tiles = Collect-Tiles $viewer 3
        if ($tiles -ge 1) { Pass "typing 'whoami' changed $tiles tiles" } else { Fail "no tile arrived after typing a command" }

        # The clipboard (M65): a drag over the first six cells of row 1 of the default window (grid at 18,46, cells 8x10) copies the prompt's "tamxos" and the server sends it back as a CLIP message; a PASTE message types a command into the shell, which changes tiles.
        Collect-Tiles $viewer 1 | Out-Null
        Send-Mouse $viewer (18 + 2) (46 + 10 + 3) 0
        Send-Mouse $viewer (18 + 2) (46 + 10 + 3) 1
        Send-Mouse $viewer (18 + 8 * 5 + 2) (46 + 10 + 3) 1
        Send-Mouse $viewer (18 + 8 * 5 + 2) (46 + 10 + 3) 0
        $clip = Receive-Kind $viewer @(0x17) 5000
        if ($null -ne $clip -and [System.Text.Encoding]::UTF8.GetString($clip, 1, $clip.Length - 1) -eq "tamxos") { Pass "the selection came back as the CLIP message 'tamxos'" }
        elseif ($null -ne $clip) { Fail "the CLIP message holds '$([System.Text.Encoding]::UTF8.GetString($clip, 1, $clip.Length - 1))', expected 'tamxos'" }
        else { Fail "no CLIP message after the selection" }
        Send-Bytes $viewer ([byte[]](@(0x16) + [System.Text.Encoding]::ASCII.GetBytes("echo pasted`n")))
        $tiles = Collect-Tiles $viewer 3
        if ($tiles -ge 1) { Pass "the PASTE message typed a command, $tiles tiles changed" } else { Fail "no tile arrived after the PASTE message" }

        # A shortcut (M65b): shortcut add puts a seventh icon on the desktop (at 400,40), a double click on it opens a second shell window that runs the command; the window is closed with exit and the shortcut removed. The icon lies under the default window, which moves down out of its way first and back afterwards.
        Send-Text $viewer "shortcut add Hi echo hi"
        Collect-Tiles $viewer 3 | Out-Null
        Drag-Window $viewer (16 + 100) (32 + 6) 0 200 "16,232 size 80x24" "moving the window below the icons"
        $opened = ([regex]::Matches((Server "docker logs --since $testStart $Container 2>&1"), "desktop: window opened at")).Count
        Send-Mouse $viewer 410 50 1
        Send-Mouse $viewer 410 50 0
        Send-Mouse $viewer 410 50 1
        Send-Mouse $viewer 410 50 0
        $tiles = Collect-Tiles $viewer 3
        $more = ([regex]::Matches((Server "docker logs --since $testStart $Container 2>&1"), "desktop: window opened at")).Count
        if ($tiles -ge 1 -and $more -gt $opened) { Pass "a double click on the shortcut's icon opened a shell window, $tiles tiles changed" } else { Fail "the double click on the shortcut's icon opened no shell window ($tiles tiles)" }
        Send-Text $viewer "exit"
        Collect-Tiles $viewer 2 | Out-Null
        Send-Text $viewer "shortcut rm Hi"
        Collect-Tiles $viewer 2 | Out-Null
        Drag-Window $viewer (16 + 100) (232 + 6) 0 (-200) "16,32 size 80x24" "moving the window back up"

        # Shortcuts at work (1.1.0): the right button on free space (900,500) opens the menu and Enter its new shortcut..., the form takes a name and a command and saves on Enter; ~/.shortcuts has it and ~/.desktop its cell 14 6; a drag moves it two cells on to 16 6; a click, Delete, Up and Enter delete it again.
        $owned = "/home/$($owner.Name)"
        Send-Mouse $viewer 900 500 2
        Send-Mouse $viewer 900 500 0
        Collect-Tiles $viewer 2 | Out-Null
        Send-Keys $viewer @(13)
        Collect-Tiles $viewer 2 | Out-Null
        Send-Keys $viewer ([System.Text.Encoding]::ASCII.GetBytes("Live`techo live`t"))
        Send-Keys $viewer @(13)
        Collect-Tiles $viewer 3 | Out-Null
        $list = Invoke-Tam "cat $owned/.shortcuts"
        if ($list -match "Live`techo live") { Pass "the form made the shortcut Live in ~/.shortcuts" } else { Fail "~/.shortcuts after the form: $list" }
        $places = Invoke-Tam "cat $owned/.desktop"
        if ($places -match "(?m)^14 6 s Live") { Pass "~/.desktop puts Live in the cell the right button pressed" } else { Fail "~/.desktop after the form: $places" }
        Send-Mouse $viewer 922 458 1
        Send-Mouse $viewer 960 458 1
        Send-Mouse $viewer 1050 458 1
        Send-Mouse $viewer 1050 458 0
        Collect-Tiles $viewer 3 | Out-Null
        $places = Invoke-Tam "cat $owned/.desktop"
        if ($places -match "(?m)^16 6 s Live" -and $places -match "(?m)^0 0 f shell") { Pass "a drag moved Live two cells on and ~/.desktop keeps every icon's place" } else { Fail "~/.desktop after the drag: $places" }
        Send-Mouse $viewer 1050 458 1
        Send-Mouse $viewer 1050 458 0
        Send-Keys $viewer @(27, 91, 51, 126)
        Collect-Tiles $viewer 2 | Out-Null
        Send-Keys $viewer @(27, 91, 65)
        Send-Keys $viewer @(13)
        Collect-Tiles $viewer 3 | Out-Null
        $list = Invoke-Tam "cat $owned/.shortcuts"
        if ($list -notmatch "Live") { Pass "Delete on the chosen icon and the question's delete took Live away" } else { Fail "~/.shortcuts after Delete: $list" }

        Send-Bytes $viewer ([byte[]]@(0x11, 0, 100, 0, 100, 0))
        if ($viewer.Socket.State -eq [System.Net.WebSockets.WebSocketState]::Open) { Pass "MOUSE message accepted" } else { Fail "socket closed after the MOUSE message" }

        # The window follows MOUSE messages: the title bar of the default window (16,32, 644x262) by +40,+30, then its bottom bar by -80,-50, and back.
        $start = Get-Geometry
        if ($start.X -ne 16 -or $start.Y -ne 32 -or $start.Cols -ne 80 -or $start.Rows -ne 24) {
            Write-Output "NOTE: the window was at $($start.X),$($start.Y) size $($start.Cols)x$($start.Rows); restoring the default first"
            Restore-Window $viewer
        }
        try {
            Drag-Window $viewer (16 + 100) (32 + 6) 40 30 "56,62 size 80x24" "dragging the title bar by +40,+30"
            Drag-Window $viewer (56 + 100) (62 + 262 - 4) (-80) (-50) "56,62 size 70x19" "dragging the bottom bar by -80,-50"
        } finally {
            Restore-Window $viewer
        }
        $end = Get-Geometry
        if ($end.X -eq 16 -and $end.Y -eq 32 -and $end.Cols -eq 80 -and $end.Rows -eq 24) { Pass "the window is back at 16,32 size 80x24" }
        else { Fail "the window stayed at $($end.X),$($end.Y) size $($end.Cols)x$($end.Rows)" }

        # Fingers (M83): a program that takes them makes the server send TOUCH_WANTED 1, a press, a move and a release over TOUCH reach it, and its end sends TOUCH_WANTED 0.
        if ($NoStart) {
            Write-Output "SKIP: fingers.tmxl is not started, since a build refuses every start"
        } else {
            $scpOptions = @("-O", "-P", "$SshPort") + $sshOptions[2..($sshOptions.Count - 1)]
            & scp @scpOptions (Join-Path (Split-Path $PSScriptRoot -Parent) "programs\fingers.tmxl") "tam@${ServerHost}:$owned/fingers.tmxl" 2>&1 | Out-Null
            if ($LASTEXITCODE -eq 0) { Pass "scp uploaded fingers.tmxl" } else { Fail "scp of fingers.tmxl failed" }
            Send-Text $viewer "start fingers.tmxl"
            $wanted = Receive-Kind $viewer @(0x20) 10000
            if ($null -ne $wanted -and $wanted.Length -ge 2 -and $wanted[1] -eq 1) { Pass "a program taking fingers made the server send TOUCH_WANTED 1" } else { Fail "no TOUCH_WANTED 1 after fingers.tmxl started" }
            Send-Bytes $viewer ([byte[]]@(0x1F, 0, 1, 1, 144, 0, 200))
            Send-Bytes $viewer ([byte[]]@(0x1F, 0, 2, 1, 154, 0, 205))
            Send-Bytes $viewer ([byte[]]@(0x1F, 0, 3, 1, 164, 0, 210))
            Start-Sleep -Milliseconds 800
            # The running one: ps keeps ended programs, such as those of an earlier run, until their slot is taken again.
            $fingersLine = (Invoke-Tam "ps") -split "`n" | Where-Object { $_ -match "fingers" -and $_ -notmatch "\s(killed|done)\s" } | Select-Object -Last 1
            $fingersId = if ($fingersLine) { ($fingersLine.Trim() -split '\s+')[0] } else { "" }
            $fingersLog = if ($fingersId) { Invoke-Tam "log $fingersId" } else { "" }
            if ($fingersLog -match "fingers: taken" -and $fingersLog -match "fingers: 0 down -?\d+ -?\d+" -and $fingersLog -match "fingers: 0 up -?\d+ -?\d+ moves 1") { Pass "fingers.tmxl logged the press, one move and the release" } else { Fail "the fingers' log: $fingersLog" }
            if ($fingersId) { Invoke-Tam "kill $fingersId" | Out-Null }
            $released = Receive-Kind $viewer @(0x20) 10000
            if ($null -ne $released -and $released.Length -ge 2 -and $released[1] -eq 0) { Pass "the program's end sent TOUCH_WANTED 0" } else { Fail "no TOUCH_WANTED 0 after fingers.tmxl ended" }
            Invoke-Tam "rm $owned/fingers.tmxl" | Out-Null
        }

        Close-Viewer $viewer
        Pass "WebSocket closed normally"
    } catch {
        Fail "WebSocket step failed: $($_.Exception.Message)"
        try { Close-Viewer $viewer } catch { }
    }

    # Several viewers: the first login owns the desktop, another user is refused, the same user joins and sees what viewer 1 types, a fifth viewer is refused while four are open.
    $viewers = @()
    try {
        Start-Sleep -Seconds 2
        foreach ($index in 1..2) {
            $next = New-Viewer
            $viewers += $next
            Connect-Viewer $next
        }
        Pass "two WebSockets connected at once"

        $infoCount = 0
        foreach ($next in $viewers) {
            if ($null -ne (Wait-Info $next)) { $infoCount++ }
        }
        if ($infoCount -eq 2) { Pass "both viewers received INFO" } else { Fail "only $infoCount of 2 viewers received INFO" }

        $login = Invoke-Login $viewers[0] $owner.Name $owner.Password
        if ($login.Kind -ne 5) { Fail "viewer 1 could not log in as $($owner.Name)" }
        $busy = Invoke-Login $viewers[1] $other.Name $other.Password
        if ($busy.Kind -eq 6 -and $busy.Reason -eq 2) { Pass "$($other.Name) was refused while $($owner.Name) owns the desktop" }
        else { Fail "$($other.Name) got answer $($busy.Kind) reason $($busy.Reason) while $($owner.Name) owns the desktop" }
        $join = Invoke-Login $viewers[1] $owner.Name $owner.Password
        if ($join.Kind -eq 5) { Pass "a second viewer joined as $($owner.Name)" } else { Fail "a second viewer could not join as $($owner.Name)" }
        Send-Bytes $viewers[0] ([byte[]]@(0x10, 13))

        $first = Collect-Tiles $viewers[0] 5
        $second = Collect-Tiles $viewers[1] 5
        if ($first -ge 10 -and $second -ge 10) { Pass "both viewers received a full picture ($first and $second tiles)" }
        else { Fail "tiles after the login: $first and $second, expected at least 10 each" }

        Send-Text $viewers[0] "version"
        $onSecond = Collect-Tiles $viewers[1] 3
        $onFirst = Collect-Tiles $viewers[0] 1
        if ($onSecond -ge 1) { Pass "a key typed on viewer 1 changed $onSecond tiles on viewer 2 ($onFirst on viewer 1)" }
        else { Fail "no tile reached viewer 2 after typing on viewer 1" }

        foreach ($index in 3..4) {
            $next = New-Viewer
            $viewers += $next
            Connect-Viewer $next
            if ($null -eq (Wait-Info $next)) { Fail "viewer $index received no INFO" }
            $login = Invoke-Login $next $owner.Name $owner.Password
            if ($login.Kind -ne 5) { Fail "viewer $index could not log in as $($owner.Name)" }
        }
        Pass "four WebSockets open and logged in"

        $fifth = New-Viewer
        $refused = $false
        try {
            Connect-Viewer $fifth
            $info = Receive-Message $fifth 3000
            if ($null -eq $info -or $fifth.Socket.State -ne [System.Net.WebSockets.WebSocketState]::Open) { $refused = $true }
        } catch {
            $refused = $true
        }
        $fifth.Socket.Dispose()
        if ($refused) { Pass "a fifth viewer was refused" } else { Fail "a fifth viewer was accepted" }

        $alive = 0
        foreach ($next in $viewers) {
            if ($next.Socket.State -eq [System.Net.WebSockets.WebSocketState]::Open) { $alive++ }
        }
        if ($alive -eq 4) { Pass "the four viewers stayed open" } else { Fail "only $alive of 4 viewers stayed open" }
    } catch {
        Fail "multi-viewer step failed: $($_.Exception.Message)"
    } finally {
        foreach ($next in $viewers) { Close-Viewer $next }
    }

    # When the last viewer has left, the desktop is logged out and another user may take it.
    $viewer = New-Viewer
    try {
        Start-Sleep -Seconds 2
        Connect-Viewer $viewer
        if ($null -eq (Wait-Info $viewer)) { Fail "no INFO after the viewers left" }
        if ((Server "docker logs --since $testStart $Container 2>&1") -match "desktop: the monitor shows the desktop again") { Pass "the log says the monitor shows the desktop again after the viewers left" } else { Fail "the log does not say the monitor shows the desktop again" }
        $login = Invoke-Login $viewer $other.Name $other.Password
        if ($login.Kind -eq 5) { Pass "after the last viewer left, $($other.Name) took over the desktop" }
        else { Fail "$($other.Name) got answer $($login.Kind) reason $($login.Reason) after the last viewer left" }
        $tiles = Collect-Tiles $viewer 5
        if ($tiles -ge 10) { Pass "the new session showed a full picture ($tiles tiles)" } else { Fail "the new session showed only $tiles tiles" }
    } catch {
        Fail "logout step failed: $($_.Exception.Message)"
    } finally {
        Close-Viewer $viewer
    }
} catch {
    Fail "$($_.Exception.Message)"
} finally {
    Start-Sleep -Seconds 1
    foreach ($user in $created) { Remove-TestUser $user }
}

if ($webWas -eq "off") { & $accessScript -Way web -State off -Instance $Instance -ServerHost $ServerHost | Out-Null }
if ($failures -eq 0) { Write-Output "OK: browser desktop works"; exit 0 }
Write-Output "FAIL: $failures step(s) failed"
exit 1
