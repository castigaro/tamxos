# Builds tools/tamfs for Windows and Linux, puts a tree on TamFS of tamxos-next over scp, copies the root disk while the container is stopped, and lets the host tool read it: info, check, ls, cat and get with every checksum here, and on the home server a FUSE mount as root and as a plain user with every checksum; an encrypted disk takes TAMXOS_DISK_PASSPHRASE from the local .env.
param(
    [string]$ServerHost = "",
    [string]$RemoteAlias = "",
    [string]$Container = "tamxos-next",
    [string]$Volume = "tamxos-next_tamxos-data",
    [int]$Port = 2223,
    [string]$User = "tam",
    [int]$TimeoutSeconds = 20,
    [int]$BootSeconds = 240,
    [string]$Instance = "next"
)

. (Join-Path $PSScriptRoot "site.ps1")
if ($RemoteAlias -eq "") { $RemoteAlias = Get-SiteAlias }

$ErrorActionPreference = "Stop"
# The test copies the disk of tamxos-next, which may stop for it.
if ($Instance -ne "next") { throw "tamfs-test runs on the instance next only" }
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$identity = Get-SiteKey
$sshOptions = @("-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
$target = "$User@$ServerHost"
$helper = "tamxos-dualboot:local"
$failures = 0
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

function Check([bool]$ok, [string]$what, [string]$detail) {
    if ($ok) {
        Write-Output "OK: $what"
    } else {
        Write-Output "FAIL: $what"
        if ($detail -ne "") { Write-Output $detail }
        $script:failures++
    }
}

# Retries on an empty answer, since a connection right after the boot may be dropped.
function Remote([string]$command) {
    $ErrorActionPreference = "Continue"
    $out = ""
    for ($try = 1; $try -le 3; $try++) {
        $out = (& ssh -p $Port @sshOptions $target $command 2>&1 | Out-String)
        if ($out.Trim() -ne "") { return $out }
        Start-Sleep -Seconds 3
    }
    return $out
}

function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return ((& ssh $RemoteAlias $command 2>&1) -join "`n")
}

# The helper with FUSE, which ntfs-3g needs to write the volume.
function Helper([string]$command) {
    return Server "docker run --rm --device /dev/fuse --cap-add SYS_ADMIN --security-opt apparmor=unconfined -v ${Volume}:/data $helper sh -c '$command'"
}

# Starts the stopped container and returns its log once the pattern shows up or the time is over.
function Start-Wait([string]$pattern) {
    $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
    Server "docker start $Container" | Out-Null
    $deadline = (Get-Date).AddSeconds($BootSeconds)
    $log = ""
    do {
        Start-Sleep -Seconds 3
        $log = Server "docker logs --since $since $Container 2>&1"
    } while ($log -notmatch $pattern -and (Get-Date) -lt $deadline)
    Start-Sleep -Seconds 3
    return Server "docker logs --since $since $Container 2>&1"
}

# The lines of a shell answer between the echoed command and the next prompt, with CR removed.
function Body([string]$text) {
    $lines = @($text -split "`n" | ForEach-Object { $_.TrimEnd("`r") })
    $out = @()
    $in = $false
    foreach ($l in $lines) {
        if ($l -match '^tamxos:\S*[$#] ') { if ($in) { break } else { $in = $true; continue } }
        if ($in) { $out += $l }
    }
    return ($out -join "`n").Trim()
}

$tool = Join-Path $root "tools\tamfs\target\release\tamfs.exe"
$linuxTool = Join-Path $root "tools\tamfs\target\x86_64-unknown-linux-musl\release\tamfs"
# The server's folder for the disk copy and the Linux tool; it holds the machine's keys, so it goes at the end.
$serverWork = "/tmp/tamxos-tamfs"
$work = Join-Path ([System.IO.Path]::GetTempPath()) "tamxos-tamfs-test"
$image = Join-Path $work "disk.img"
$passFile = Join-Path $work "pass.txt"
$tree = Join-Path $work "tree"
$out = Join-Path $work "out"

# The checksums of the files below dir, by their paths relative to it with slashes.
function Sums([string]$dir) {
    $h = @{}
    foreach ($f in Get-ChildItem -Recurse -File -LiteralPath $dir) {
        $rel = $f.FullName.Substring($dir.Length + 1).Replace("\", "/")
        $h[$rel] = (Get-FileHash -Algorithm SHA256 -LiteralPath $f.FullName).Hash
    }
    return $h
}

function Tool([string[]]$arguments) {
    $ErrorActionPreference = "Continue"
    $all = @()
    if (Test-Path $passFile) { $all += @("--passphrase-file", $passFile) }
    $all += $image
    $all += $arguments
    $text = (& $tool @all 2>&1 | Out-String) -replace "`r", ""
    return @{ text = $text.Trim(); code = $LASTEXITCODE }
}

try {
    # 1: the tool, and a tree on TamFS: nested directories, a name with umlauts, an empty file and 3 MB of noise.
    Push-Location (Join-Path $root "tools\tamfs")
    $build = (& cargo build --release 2>&1 | Out-String)
    $linuxBuild = (& cargo build --release --target x86_64-unknown-linux-musl --config 'target.x86_64-unknown-linux-musl.linker="rust-lld"' 2>&1 | Out-String)
    Pop-Location
    Check (Test-Path $tool) "the tool builds" $build
    Check (Test-Path $linuxTool) "the tool builds for Linux (musl, rust-lld)" $linuxBuild
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force (Join-Path $tree "a\b"), (Join-Path $tree "Fotos") | Out-Null
    [IO.File]::WriteAllText((Join-Path $tree "notes.txt"), "notes for the host tool`n")
    [IO.File]::WriteAllBytes((Join-Path $tree "a\empty.bin"), [byte[]]@())
    $noise = New-Object byte[] (3MB)
    (New-Object Random 42).NextBytes($noise)
    [IO.File]::WriteAllBytes((Join-Path $tree "a\b\noise.bin"), $noise)
    for ($i = 0; $i -lt 100; $i++) { [IO.File]::WriteAllText((Join-Path $tree "Fotos\IMG_$i.jpg"), "picture $i`n") }
    [IO.File]::WriteAllText((Join-Path $tree "Grüße.txt"), "umlauts`n")
    $want = Sums $tree
    Remote "rm -r /tamfstest" | Out-Null
    Remote "mkdir /tamfstest" | Out-Null
    & scp -O -q -r -P $Port @sshOptions $tree "${target}:/tamfstest" 2>&1 | Out-Null
    $ls = Body (Remote "ls /tamfstest/tree/Fotos")
    Check ($ls -match "(?m)^100 files") "scp put the tree on TamFS" (($ls -split "`n" | Select-Object -Last 1) -join "")

    # 2: the disk, copied while the container is stopped.
    Server "docker stop $Container" | Out-Null
    $copy = Server "rm -rf $serverWork && mkdir -p $serverWork && docker run --rm -v ${Volume}:/data -v ${serverWork}:/out $helper sh -c 'cp /data/tamxos-disk.img /out/disk.img && chmod 644 /out/disk.img && echo COPIED'"
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($copy -match "COPIED" -and $log -match "SELFTEST OK") "the disk was copied and TamXOs runs again" $copy
    & scp -q "${RemoteAlias}:$serverWork/disk.img" $image

    # 3: info, check, ls and get with the tool; the passphrase of an encrypted disk comes from the local .env.
    $info = Tool @("info")
    if ($info.text -match "the disk is encrypted") {
        $pass = ""
        foreach ($line in Get-Content (Join-Path $root ".env")) {
            if ($line -match '^TAMXOS_DISK_PASSPHRASE=(.*)$') { $pass = $Matches[1].Trim().Trim('"') }
        }
        [IO.File]::WriteAllText($passFile, $pass)
        $info = Tool @("info")
    }
    Check ($info.code -eq 0 -and $info.text -match "(?m)^file system: TAMFS003, \d+ blocks of 4 KiB, \d+ free, [1-9]\d* kept for admins" -and $info.text -match "(?m)^area: TamFS partition of a GPT disk") "info reads the partition, the volume and the file system" $info.text
    $check = Tool @("check")
    Check ($check.code -eq 0 -and $check.text -match "check: clean") "check finds the file system clean" $check.text
    $tl = Tool @("ls", "-l", "/tamfstest/tree")
    Check ($tl.text -match "Grüße\.txt" -and $tl.text -match "(?m)^d.* Fotos/$" -and $tl.text -match "(?m)^4 entries$") "ls -l lists the tree with umlauts" $tl.text
    $cat = Tool @("cat", "/tamfstest/tree/notes.txt")
    Check ($cat.text -eq "notes for the host tool") "cat prints a file" $cat.text
    $get = Tool @("get", "/tamfstest/tree", $out)
    $got = Sums $out
    $same = ($got.Count -eq $want.Count)
    foreach ($k in $want.Keys) { if ($got[$k] -ne $want[$k]) { $same = $false } }
    Check ($get.code -eq 0 -and $same) "get copies the tree with every checksum" "$($get.text)`n$($got.Count) of $($want.Count)"

    # 4: on the server, in the helper with FUSE: the Linux tool mounts the copy read-only as root through mount(2) and as user 1000 through fusermount3; checksums, a refused write, statfs and the end after umount.
    & scp -q $linuxTool "${RemoteAlias}:$serverWork/tamfs" 2>&1 | Out-Null
    $passArg = ""
    if (Test-Path $passFile) {
        & scp -q $passFile "${RemoteAlias}:$serverWork/pass.txt" 2>&1 | Out-Null
        $passArg = "--passphrase-file /w/pass.txt"
    }
    Server "chmod 755 $serverWork/tamfs && chmod 644 $serverWork/disk.img && chmod 755 $serverWork && (test ! -f $serverWork/pass.txt || chmod 644 $serverWork/pass.txt)" | Out-Null
    foreach ($as in @("root", "user")) {
        $prefix = if ($as -eq "user") { "setpriv --reuid=1000 --regid=1000 --clear-groups" } else { "" }
        # fusermount3 wants a name for the user, which the helper image lacks.
        $who = if ($as -eq "user") { "echo tamfstest:x:1000:1000::/tmp:/bin/sh >> /etc/passwd && " } else { "" }
        # Without allow_other only the user who mounted may look inside, so the checks run as that user too.
        $unmount = if ($as -eq "user") { "$prefix fusermount3 -u /m" } else { "umount /m" }
        $script = $who + "mkdir -p /m && chmod 777 /m && ($prefix /w/tamfs $passArg /w/disk.img mount /m 2>/w/mount-$as.log & echo \`$! > /w/pid) && " +
            "for i in \`$(seq 1 50); do grep -q ' /m ' /proc/mounts && break; sleep 0.2; done && " +
            "grep ' /m ' /proc/mounts && $prefix sh -c 'cd /m/tamfstest/tree && find . -type f -exec sha256sum {} +' && " +
            "($prefix sh -c 'echo x > /m/tamfstest/new.txt' 2>/dev/null && echo WRITE-OK || echo WRITE-REFUSED) && " +
            "$prefix stat -f -c 'STATFS %S %b %f %a' /m && $prefix ls /m/tamfstest/tree/Fotos | wc -l | sed 's/^/FOTOS /' && " +
            "$unmount && for i in \`$(seq 1 50); do kill -0 \`$(cat /w/pid) 2>/dev/null || break; sleep 0.2; done; " +
            "kill -0 \`$(cat /w/pid) 2>/dev/null && echo STILL-RUNNING || echo ENDED; cat /w/mount-$as.log"
        $res = Server "docker run --rm --device /dev/fuse --cap-add SYS_ADMIN --security-opt apparmor=unconfined -v ${serverWork}:/w $helper sh -c `"$script`""
        $sums = @{}
        foreach ($line in ($res -split "`n")) {
            if ($line -match '^([0-9a-f]{64})\s+\./(.+)$') { $sums[$Matches[2]] = $Matches[1].ToUpper() }
        }
        $sameMount = ($sums.Count -eq $want.Count)
        foreach ($k in $want.Keys) { if ($sums[$k] -ne $want[$k]) { $sameMount = $false } }
        Check ($res -match "/m fuse\.tamfs ro," -and $sameMount) "the mount as $as shows the tree with every checksum" "$($sums.Count) of $($want.Count)`n$res"
        # statfs gives plain users the free blocks less the admins' share.
        $fewer = ($res -match "STATFS 4096 \d+ (\d+) (\d+)") -and [long]$Matches[2] -lt [long]$Matches[1]
        Check ($res -match "WRITE-REFUSED" -and $fewer -and $res -match "FOTOS 100") "the mount as $as refuses a write, answers statfs with the admins' share kept and lists 100 pictures" $res
        Check ($res -match "ENDED") "tamfs ends after umount as $as" $res
    }
} catch {
    Check $false "tamfs test stopped: $($_.Exception.Message)" ""
} finally {
    # The copy holds the machine's keys; it never stays.
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
    Server "rm -rf $serverWork" | Out-Null
    Remote "rm -r /tamfstest" | Out-Null
}

if ($failures -gt 0) {
    Write-Output "tamfs test: $failures failure(s)"
    exit 1
}
Write-Output "OK: the host tool reads the TamFS disk of TamXOs with every file and mounts it on Linux"
