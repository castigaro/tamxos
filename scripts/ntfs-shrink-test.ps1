# Builds an NTFS disk with ntfs-3g as nvme0 of tamxos-next, filled so that files lie past 120 MiB with holes below them, boots the stick image, runs parts and ntfs info, stops a shrink in the middle and undoes it, then shrinks the volume to 120 MiB; ntfsfix, ntfsresize and the checksum of every file show that the volume is sound and its files are intact, and install-part plans a partition in the gap.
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
# Only tamxos-next has the test disks this test needs.
if ($Instance -ne "next") { throw "ntfs-shrink-test runs on the instance next only" }
if ($ServerHost -eq "") { $ServerHost = Get-SiteHost $RemoteAlias }

$identity = Get-SiteKey
$sshOptions = @("-p", "$Port", "-i", $identity, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=$env:TEMP/tamxos-known-hosts", "-o", "ConnectTimeout=$TimeoutSeconds", "-o", "PreferredAuthentications=publickey", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR")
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
        $out = (& ssh @sshOptions $target $command 2>&1 | Out-String)
        if ($out.Trim() -ne "") { return $out }
        Start-Sleep -Seconds 3
    }
    return $out
}

function Server([string]$command) {
    $ErrorActionPreference = "Continue"
    return ((& ssh $RemoteAlias $command 2>&1) -join "`n")
}

# Runs a shell line in the helper container with FUSE, the instance's volume at /data and the server's /tmp at /in.
function Helper([string]$command) {
    return Server "docker run --rm --device /dev/fuse --cap-add SYS_ADMIN --security-opt apparmor=unconfined -v ${Volume}:/data -v /tmp:/in $helper sh -c '$command'"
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

function Lines([string]$text, [string]$pattern) {
    return (($text -split "`n" | Select-String $pattern) -join "`n")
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

# The lines of ntfs-tree with the paths below their directory, as one sorted text, so that two trees compare.
function Tree([string]$text) {
    return ((@($text -split "`n" | Where-Object { $_ -match '^[0-9a-f]{64} \./' }) | Sort-Object) -join "`n")
}

try {
    # 1: the helper image, built on the server from docker/dualboot.
    Server "rm -rf /tmp/tamxos-dualboot && mkdir -p /tmp/tamxos-dualboot" | Out-Null
    & scp -q (Join-Path $root "docker\dualboot\Dockerfile") (Join-Path $root "docker\dualboot\make-disk.sh") (Join-Path $root "docker\dualboot\make-fixture.sh") (Join-Path $root "docker\dualboot\make-ntfs-fixture.sh") (Join-Path $root "docker\dualboot\make-exfat-fixture.sh") "${RemoteAlias}:/tmp/tamxos-dualboot/"
    $built = Server "sed -i 's/\r$//' /tmp/tamxos-dualboot/*.sh && docker build -q -t $helper /tmp/tamxos-dualboot && echo BUILT"
    Check ($built -match "BUILT") "the helper image is built" $built

    # 2: the stick image from the seed, written into a file of a 4 GB stick's size.
    $seed = Join-Path $root "seed\target\release\tamxlc.exe"
    Push-Location $root
    $made = (& $seed stick tamxos.toml 2>&1 | Out-String)
    Pop-Location
    $image = Join-Path $root "build\tamxos-stick.img"
    Check ((Test-Path $image) -and $LASTEXITCODE -eq 0) "the seed wrote the stick image" $made
    $tmp = [System.IO.Path]::GetTempPath()
    $stickFile = Join-Path $tmp "tamxos-stick.img"
    $written = (& pwsh -NoProfile -File (Join-Path $PSScriptRoot "write-stick.ps1") -Image $image -TargetFile $stickFile -TargetMiB 3800 2>&1 | Out-String)
    Check ($LASTEXITCODE -eq 0) "write-stick.ps1 wrote the image into a 3800 MiB file" $written
    $pack = Join-Path $tmp "tamxos-stick.tgz"
    # Windows' own tar, since a GNU tar earlier in PATH takes "C:" for a remote host.
    & (Join-Path $env:SystemRoot "System32\tar.exe") -czf $pack -C $tmp "tamxos-stick.img"
    & scp -q $pack "${RemoteAlias}:/tmp/tamxos-stick.tgz"
    Remove-Item $pack, $stickFile -ErrorAction SilentlyContinue
    $unpacked = Server "cd /tmp && rm -f tamxos-stick.img && tar -xzf tamxos-stick.tgz && rm -f tamxos-stick.tgz && echo UNPACKED"
    Check ($unpacked -match "UNPACKED") "the stick image is on the server" $unpacked

    # 3: the NTFS disk as nvme0 and the stick, with the container stopped while the files change.
    Server "docker stop $Container" | Out-Null
    $disk = Helper "/make-disk.sh ntfs-shrink-build && cp /in/tamxos-stick.img /data/stick.img && touch /data/stick && rm -f /in/tamxos-stick.img"
    Check ($disk -match "make-disk: ntfs shrink disk built") "the helper built an NTFS disk with files past 120 MiB" $disk
    $treeBefore = Tree (Helper "/make-disk.sh ntfs-tree /")
    Check (($treeBefore -split "`n").Count -ge 33) "the checksum of every file is kept" $treeBefore
    $fix = Helper "/make-disk.sh ntfs-check"
    Check ($fix -notmatch "(?i)error|corrupt|dirty|chkdsk") "ntfsfix finds the new volume clean" $fix

    # 4: the boot from the stick, parts, ntfs info and a shrink that only plans.
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "kernel: root disk ub0 \(.*boot disk\)") "TamXOs booted from the stick" (Lines $log "root disk|booted|SELFTEST")
    $parts = Remote "parts"
    Check ($parts -match "(?m)^  nvme0p1 2048-524287 255 MiB ntfs ntfs") "parts shows the NTFS partition" $parts
    $info = Remote "ntfs info nvme0p1"
    Check ($info -match "(?m)^  check: every cluster has one owner and \`$Bitmap agrees" -and $info -match "(?m)^  shrink: possible") "ntfs info checks nvme0p1 and finds it shrinkable" $info
    Check ($info -match "(?m)^  state: clean" -and $info -match "(?m)^  smallest size: \d+ MiB, in whole MiB" -and $info -match 'label "WINDOWS"') "ntfs info shows the label, the state and the smallest size" $info
    $dry = Remote "shrink nvme0p1 120M"
    Check ($dry -match "shrink: nvme0p1 \(ntfs\) from 255 MiB to 120 MiB, in whole MiB" -and $dry -match "nothing written") "shrink without the name only plans" $dry
    $wrong = Remote "shrink nvme0p1 120M nvme0p2"
    Check ($wrong -match "nothing written; the last word must be nvme0p1") "shrink refuses a wrong name" $wrong

    # 5: a shrink stopped in the middle of its rewrite, the warning at the next boot, and the undo.
    $stop = Remote "write /var/shrink/stop-after 2"
    Check ($stop -match "wrote 1 bytes") "the stop file for the test is on the stick" $stop
    $since = (Server "date +%Y-%m-%dT%H:%M:%S").Trim()
    $ErrorActionPreference = "Continue"
    $hang = (& ssh @sshOptions -o ServerAliveInterval=5 -o ServerAliveCountMax=3 $target "shrink nvme0p1 120M nvme0p1" 2>&1 | Out-String)
    $ErrorActionPreference = "Stop"
    $stopped = Server "docker logs --since $since $Container 2>&1"
    Check ($stopped -match "shrink: stopped for the test") "the shrink stopped after two batches" ((Lines $stopped "shrink") + "`n" + $hang)
    Server "docker kill $Container" | Out-Null
    Helper "touch /data/stick" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "shrink: unfinished on nvme0p1, run shrink undo nvme0p1") "the next boot names the unfinished shrink" (Lines $log "shrink|root disk")
    $refused = Remote "shrink nvme0p1 120M nvme0p1"
    Check ($refused -match "shrink: unfinished on nvme0p1, run shrink undo nvme0p1") "shrink refuses the disk until the undo" $refused
    $undo = Remote "shrink undo nvme0p1"
    Check ($undo -match "shrink: nvme0p1 is back as it was before the shrink") "shrink undo puts nvme0p1 back" $undo
    $info = Remote "ntfs info nvme0p1"
    Check ($info -match "(?m)^  check: every cluster has one owner and \`$Bitmap agrees") "ntfs info finds the undone volume sound" $info
    Server "docker stop $Container" | Out-Null
    $fix = Helper "/make-disk.sh ntfs-check"
    Check ($fix -notmatch "(?i)error|corrupt|dirty|chkdsk") "ntfsfix finds the undone volume clean" $fix
    $treeUndone = Tree (Helper "/make-disk.sh ntfs-tree /")
    Check ($treeUndone -eq $treeBefore) "every file reads as before the interrupted shrink" ""

    # 6: the shrink to 120 MiB, the gap, and the check of the result.
    Helper "touch /data/stick" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -notmatch "shrink: unfinished") "no unfinished shrink is left" (Lines $log "shrink")
    $shrunk = Remote "shrink nvme0p1 120M nvme0p1"
    Check ($shrunk -match "shrink: nvme0p1 is now 120 MiB and checks out") "shrink makes nvme0p1 120 MiB" $shrunk
    Check ($shrunk -match "shrink: copying 100 % of \d+ MiB" -and $shrunk -match "rewriting the run lists") "shrink copied and rewrote" $shrunk
    $parts = Remote "parts"
    Check ($parts -match "(?m)^  nvme0p1 2048-247807 120 MiB ntfs ntfs" -and $parts -match "(?m)^  free 247808-\d+ \d+ MiB") "parts shows the smaller partition and the gap behind it" $parts
    $info = Remote "ntfs info nvme0p1"
    Check ($info -match "(?m)^  size 119 MiB" -and $info -match "(?m)^  check: every cluster has one owner and \`$Bitmap agrees") "ntfs info finds the shrunk volume sound" $info
    $plan = Remote "install-part nvme0 rest"
    Check ($plan -match "install-part: new partition nvme0p2 \(slot 2, type 0x7f\) at sectors 247808-" -and $plan -match "nothing written") "install-part plans TamXOs into the gap" $plan

    # 7: Linux's view of the result.
    Server "docker stop $Container" | Out-Null
    $check = Helper "/make-disk.sh ntfs-shrunk-check"
    Check ($check -match "make-disk: ntfs shrunk clean, 245760 sectors" -and $check -match "Current volume size: 125825536 bytes" -and $check -match "Current device size: 125829120 bytes") "ntfsfix and ntfsresize take the shrunk volume at its new size" $check
    $treeAfter = Tree (Helper "/make-disk.sh ntfs-tree /")
    Check ($treeAfter -eq $treeBefore) "ntfs-3g reads every file with its checksum after the shrink" ""
} catch {
    Check $false "ntfs shrink test stopped: $($_.Exception.Message)" ""
} finally {
    # The end: the test disk and the stick are removed, so the next start makes a blank disk and boots normally again.
    Server "docker stop $Container" | Out-Null
    Server "docker run --rm -v ${Volume}:/data $helper sh -c 'rm -f /data/nvme.img /data/stick.img /data/stick'" | Out-Null
    $log = Start-Wait "TamXOs \S+ booted"
    Check ($log -match "kernel: root disk vd0 \(.*boot disk\)" -and $log -match "SELFTEST OK") "the next start boots normally from vd0" (Lines $log "root disk|SELFTEST")
}

if ($failures -gt 0) {
    Write-Output "ntfs shrink test: $failures failure(s)"
    exit 1
}
Write-Output "OK: TamXOs shrinks an NTFS volume from the stick, undoes an interrupted shrink, and ntfs-3g finds the result sound with every file intact"
