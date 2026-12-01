# Checks the program windows of M49 over SSH: a program with 100 MiB of statics and its memory in mem and ps, a write into its own code, a stack that overflows, a read from a hole of the window, a service handed a pointer into a hole, and more processes at once than the old eight regions held.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [int]$Port = 2222,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$Many = 12,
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

# A connection right after another may be dropped, so an empty answer is retried.
function Remote([string]$command) {
    $ErrorActionPreference = "Continue"
    $out = ""
    for ($try = 1; $try -le 3; $try++) {
        $out = (& ssh @sshOptions $target $command 2>&1 | Out-String)
        if ($out.Trim() -ne "") { return $out }
        Start-Sleep -Seconds 3
    }
    return $out
}

function Programs-MiB() {
    $m = Remote "mem"
    if ($m -match "programs: (\d+) MiB") { return [long]$Matches[1] }
    return -1
}

function Start-Id([string]$file, [string]$name) {
    $out = Remote "start wins/$file"
    if ($out -match "started (\d+) $name") { return $Matches[1] }
    Write-Output $out
    return "0"
}

$programs = [ordered]@{
    "big.tmxl" = @'
-- Holds 100 MiB of statics, touches both ends and stays a while, so mem and ps can see its memory.
use "/lib/sys.tmxl"
static big : [u8; 104857600]

proc kmain(u: u64) -> u64 in boot
    big[0] <- 1
    big[104857599] <- 2
    sys_print("big ok\n")
    sys_sleep(15000)
    return big[0] as u64 + big[104857599] as u64
end
'@
    "codewrite.tmxl" = @'
-- Writes a page below its first static, which in a tiny program lies in its read-only code page.
use "/lib/sys.tmxl"
static x : [u8; 8]

proc kmain(u: u64) -> u64 in boot
    sys_print("writing\n")
    p = &x[0]
    var k: u64 = 0
    k <- k - 4096
    p[k] <- 0xCC
    sys_print("survived\n")
    return 1
end
'@
    "deep.tmxl" = @'
-- Recurses until the stack of 1 MiB runs into the unmapped page below it.
use "/lib/sys.tmxl"

proc down(n: u64) -> u64 in any
    if n == 0 then return 0 end
    return down(n - 1) + 1
end

proc kmain(u: u64) -> u64 in boot
    sys_print("diving\n")
    return down(100000000)
end
'@
    "hole.tmxl" = @'
-- Reads 1 GiB above its statics, inside its window but where nothing is mapped.
use "/lib/sys.tmxl"
static x : [u8; 8]

proc kmain(u: u64) -> u64 in boot
    sys_print("hole\n")
    p = &x[0]
    var k: u64 = 1
    k <- k << 30
    return p[k] as u64
end
'@
    "svc.tmxl" = @'
-- Hands sys.write a pointer into a hole of its window, which the service refuses, and goes on.
use "/lib/sys.tmxl"
static x : [u8; 8]

proc kmain(u: u64) -> u64 in boot
    p = &x[0]
    var k: u64 = 1
    k <- k << 30
    sys.write(&p[k], 16)
    sys_print("still here\n")
    return 4
end
'@
    "nap.tmxl" = @'
-- Sleeps half a minute, one of many at once.
use "/lib/sys.tmxl"

proc kmain(u: u64) -> u64 in boot
    sys_sleep(30000)
    return 6
end
'@
}

$stage = Join-Path $tmp "tamxos-windows-test"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Path (Join-Path $stage "wins") -Force | Out-Null
foreach ($name in $programs.Keys) {
    [System.IO.File]::WriteAllText((Join-Path (Join-Path $stage "wins") $name), $programs[$name].Replace("`r`n", "`n"), (New-Object System.Text.UTF8Encoding $false))
}
$ErrorActionPreference = "Continue"
# scp runs in the staging folder with relative names, so no client sends a Windows path as a name.
Push-Location $stage
& scp @scpOptions -r "wins" "${target}:" 2>&1 | Out-Null
Pop-Location
$ErrorActionPreference = "Stop"
Check ($LASTEXITCODE -eq 0) "programs uploaded" ""
Remove-Item -Recurse -Force $stage

$boot = Remote "version"
Check ($boot -match "TamXOs \d+\.\d+\.\d+") "TamXOs answers" $boot
$before = Programs-MiB

# big: 100 MiB of statics in its window, counted in mem while it lives and given back when it ends.
$bigId = Start-Id "big.tmxl" "big"
Start-Sleep -Seconds 2
$log = Remote "log $bigId"
Check ($log -match "big ok") "a program with 100 MiB of statics runs" $log
$during = Programs-MiB
Check ($during -ge $before + 100) "mem counts its memory ($before MiB before, $during MiB while it runs)" ""
$ps = Remote "ps"
$kib = -1
if ($ps -match "\s$bigId tam\s+\S+\s+\d+%\s*(\d+)K\s") { $kib = [long]$Matches[1] }
elseif ($ps -match "\s$bigId tam\s+\S+\s+\d+%\s*(\d+)M\s") { $kib = [long]$Matches[1] * 1024 }
Check ($kib -ge 102400) "ps shows its $kib KiB" $ps
Start-Sleep -Seconds 15
$ps = Remote "ps"
Check ($ps -match "\s$bigId tam\s+done 3\s") "big ends with 3" $ps
$after = Programs-MiB
Check ($after -le $before + 2) "its memory came back ($after MiB)" ""

# codewrite: code is read-only, so the write faults and ends only the program.
$cwId = Start-Id "codewrite.tmxl" "codewrite"
Start-Sleep -Seconds 1
$log = Remote "log $cwId"
Check ($log -match "writing" -and $log -notmatch "survived" -and $log -match "#PF") "a write into the program's own code faults" $log

# deep: the stack runs into the unmapped page below it.
$deepId = Start-Id "deep.tmxl" "deep"
Start-Sleep -Seconds 2
$log = Remote "log $deepId"
Check ($log -match "diving" -and $log -match "#PF") "a stack that overflows faults" $log

# hole: a read inside the window where nothing is mapped.
$holeId = Start-Id "hole.tmxl" "hole"
Start-Sleep -Seconds 1
$log = Remote "log $holeId"
Check ($log -match "hole" -and $log -match "#PF") "a read from a hole of the window faults" $log
$ps = Remote "ps"
Check ($ps -match "\s$cwId tam\s+fault" -and $ps -match "\s$deepId tam\s+fault" -and $ps -match "\s$holeId tam\s+fault") "ps shows the three as faults" $ps

# svc: a service refuses a pointer into a hole instead of faulting in the kernel.
$svcId = Start-Id "svc.tmxl" "svc"
Start-Sleep -Seconds 1
$log = Remote "log $svcId"
$ps = Remote "ps"
Check ($log -match "still here" -and $ps -match "\s$svcId tam\s+done 4\s") "a service refuses a pointer into a hole and the program goes on" "$log`n$ps"
$v = Remote "version"
Check ($v -match "TamXOs \d+\.\d+\.\d+") "the kernel still answers" $v

# More processes at once than the eight regions of M34 held.
$ids = @()
for ($i = 0; $i -lt $Many; $i++) { $ids += (Start-Id "nap.tmxl" "nap") }
$ps = Remote "ps"
$live = ([regex]::Matches($ps, "\snap\s*$", "Multiline")).Count
$sleeping = 0
foreach ($id in $ids) { if ($ps -match "\s$id tam\s+(sleep|ready|running)\s") { $sleeping++ } }
Check ($sleeping -eq $Many) "$Many processes live at once ($sleeping seen)" $ps
Start-Sleep -Seconds 31
$ps = Remote "ps"
$done = 0
foreach ($id in $ids) { if ($ps -match "\s$id tam\s+done 6\s") { $done++ } }
Check ($done -eq $Many) "all $Many ended with 6 ($done seen)" $ps
$final = Programs-MiB
Check ($final -le $before + 2) "their memory came back ($final MiB)" ""

Remote "rm -r wins" | Out-Null
if ($failures -eq 0) { Write-Output "OK: programs live in windows of their own"; exit 0 }
Write-Output "FAIL: $failures check(s) failed"
exit 1
