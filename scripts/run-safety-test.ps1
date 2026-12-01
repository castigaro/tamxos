# Uploads six small programs and checks that run on TamXOs prints their output, survives a fault, an endless loop and accesses outside the run buffer, and rejects trust.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [double]$LoopMinSeconds = 9.5,
    [double]$LoopMaxSeconds = 13,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The second instance tamxos-next listens on its own ports and runs in its own container.
if ($Instance -eq "next") {
    if (-not $PSBoundParameters.ContainsKey("Port")) { $Port = 2223 }
} elseif ($Instance -ne "") {
    throw "unknown instance $Instance; use next or leave it out"
}
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$identity = Get-SiteKey
$common = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$sshOptions = @("-p", "$Port") + $common
$scpOptions = @("-O", "-P", "$Port") + $common
$target = "$User@$ServerHost"
$tmp = [System.IO.Path]::GetTempPath()
$failures = 0

function Check([bool]$ok, [string]$what, [string]$detail) {
    if ($ok) {
        Write-Output "OK: $what"
    } else {
        Write-Output "FAIL: $what"
        if ($detail -ne "") { Write-Output $detail }
        $script:failures++
    }
}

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

# The kernel must still answer after every program.
function Check-Alive([string]$after) {
    $v = Remote "version"
    Check ($v -match "TamXOs \d+\.\d+\.\d+") "version answers after $after" $v
}

$programs = [ordered]@{
    "hello.tmxl" = @'
-- Writes a greeting through sys.write and returns 7.
proc kmain(u: u64) -> u64 in boot
    s = "hello from TamXOs\n"
    sys.write(&s.bytes[0], s.len)
    return 7
end
'@
    "fault.tmxl" = @'
-- Writes a line, then reads through a null pointer.
proc kmain(u: u64) -> u64 in boot
    s = "before\n"
    sys.write(&s.bytes[0], s.len)
    var p: @u64 = 0
    return p^
end
'@
    "loop.tmxl" = @'
-- Never returns; the time limit of run stops it.
proc kmain(u: u64) -> u64 in boot
    var n: u64 = 0
    loop
        n <- n + 1
    end
    return n
end
'@
    "oob.tmxl" = @'
-- Writes through a pointer far beyond a static array of four, 8 TiB past the array and outside the run buffer.
static a : [u64; 4]

proc kmain(u: u64) -> u64 in boot
    var i: u64 = 1
    i <- i << 40
    p = &a[0]
    p[i] <- 1
    return 5
end
'@
    "oobread.tmxl" = @'
-- Reads through a pointer far beyond a static array of four, 8 TiB past the array and outside the run buffer.
static a : [u64; 4]

proc kmain(u: u64) -> u64 in boot
    var i: u64 = 1
    i <- i << 40
    p = &a[0]
    return p[i]
end
'@
    "index.tmxl" = @'
-- Writes the array of four at the index 7, which the index check stops.
static a : [u64; 4]

proc kmain(u: u64) -> u64 in boot
    var i: u64 = 7
    a[i] <- 1
    return 5
end
'@
    "forbidden.tmxl" = @'
-- Turns the address of a local into a number and back, which needs trust.
proc kmain(u: u64) -> u64 in boot
    var x: u64 = 9
    a = trust u64 &x
    p = trust @u64 a
    return p^
end
'@
}

$stageRoot = Join-Path $tmp "tamxos-run-safety"
if (Test-Path $stageRoot) { Remove-Item -Recurse -Force $stageRoot }
$runDir = Join-Path $stageRoot "tests\run"
New-Item -ItemType Directory -Path $runDir -Force | Out-Null
foreach ($name in $programs.Keys) {
    $text = $programs[$name] -replace "`r`n", "`n"
    [System.IO.File]::WriteAllText((Join-Path $runDir $name), $text + "`n", (New-Object System.Text.UTF8Encoding $false))
}
# scp runs in the staging folder with relative names, so no client sends a Windows path as a name.
Push-Location $stageRoot
& scp @scpOptions -r "tests" "${target}:" 2>&1 | Out-Null
Pop-Location
$uploaded = ($LASTEXITCODE -eq 0)
Remove-Item -Recurse -Force $stageRoot
Check $uploaded "scp uploaded the six programs to tests/run/" "scp exit code $LASTEXITCODE"
if (-not $uploaded) { Write-Output "FAIL: $failures check(s) failed"; exit 1 }

$hello = Remote "run tests/run/hello.tmxl"
Check ($hello -match "hello from TamXOs" -and $hello -match "result: 7\s") "run hello.tmxl printed its greeting and result: 7" $hello
Check-Alive "hello.tmxl"

# Under run the range check refuses the null pointer before the access; test runs the same file unchecked into the page fault.
$fault = Remote "run tests/run/fault.tmxl"
$faultOk = $fault -match "before" -and $fault -match "fault: bounds at 0x0\s"
if ($faultOk) { $faultOk = $fault.IndexOf("before") -lt $fault.IndexOf("fault: bounds") }
Check $faultOk "run fault.tmxl printed its line, then fault: bounds at 0x0" $fault
Check-Alive "fault.tmxl"

$pageFault = Remote "test tests/run/fault.tmxl"
$pageFaultOk = $pageFault -match "before" -and $pageFault -match "fault: #PF at 0x[0-9a-f]+ \(address 0x0\)"
if ($pageFaultOk) { $pageFaultOk = $pageFault.IndexOf("before") -lt $pageFault.IndexOf("fault: #PF") }
Check $pageFaultOk "test fault.tmxl printed its line, then fault: #PF with address 0x0" $pageFault
Check-Alive "test fault.tmxl"

# The refused address is the element's: the array lies in the run window in the upper half (M49), 8 TiB past it.
foreach ($name in @("oob.tmxl", "oobread.tmxl")) {
    $oob = Remote "run tests/run/$name"
    $oobOk = $oob -match "fault: bounds at 0xffff[89a-f][0-9a-f]{11}\s" -and $oob -notmatch "result:"
    Check $oobOk "run $name ended with fault: bounds at the address past the run buffer" $oob
    Check-Alive $name
}

# An index past an array ends the program with the index, the length and its place (M42).
$index = Remote "run tests/run/index.tmxl"
Check ($index -match "fault: index 7 out of range 4 at index\.tmxl:6\s" -and $index -notmatch "result:") "run index.tmxl ended with fault: index 7 out of range 4 at index.tmxl:6" $index
Check-Alive "index.tmxl"
$index = Remote "test tests/run/index.tmxl"
Check ($index -match "fault: index 7 out of range 4 at index\.tmxl:6\s") "test index.tmxl ended the same way" $index
Check-Alive "test index.tmxl"

$t0 = Get-Date
$loop = Remote "run tests/run/loop.tmxl"
$seconds = ((Get-Date) - $t0).TotalSeconds
Check ($loop -match "timeout after 10 s") "run loop.tmxl ended with timeout after 10 s" $loop
Check ($seconds -ge $LoopMinSeconds -and $seconds -le $LoopMaxSeconds) ("the endless loop came back after {0:N1} s" -f $seconds) ("expected {0} to {1} s" -f $LoopMinSeconds, $LoopMaxSeconds)
Check-Alive "loop.tmxl"

$forbidden = Remote "run tests/run/forbidden.tmxl"
Check ($forbidden -match "tests/run/forbidden\.tmxl:4: trust is not allowed in a run program") "run forbidden.tmxl was rejected by the restricted checker" $forbidden
Check-Alive "forbidden.tmxl"

$unrestricted = Remote "test tests/run/forbidden.tmxl"
Check ($unrestricted -match "result: 9\s") "test forbidden.tmxl ran without the restrictions and returned 9" $unrestricted
Check-Alive "test forbidden.tmxl"

if ($failures -eq 0) { Write-Output "OK: run survives faults, endless loops and out-of-range accesses and keeps run programs restricted"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
