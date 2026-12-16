# Uploads a staged source tree to TamXOs and sends only the files whose SHA-256 differs from the list /.tree.sha256 that the last upload left there.

# Sends the given local files into a directory of tam's home unless TamXOs holds them already, compared by downloading them, which is far faster than an upload; returns the number sent or -1.
function Send-Changed([string[]]$files, [string]$remoteDir, [string[]]$scpOptions, [string]$target) {
    $back = Join-Path ([System.IO.Path]::GetTempPath()) "tamxos-compare-$PID"
    New-Item -ItemType Directory -Force -Path $back | Out-Null
    $changed = @()
    try {
        foreach ($f in $files) {
            $name = Split-Path $f -Leaf
            $copy = Join-Path $back $name
            & scp @scpOptions "${target}:$remoteDir/$name" $copy 2>&1 | Out-Null
            $same = ($LASTEXITCODE -eq 0) -and (Test-Path $copy) -and ((Get-FileHash -Algorithm SHA256 $copy).Hash -eq (Get-FileHash -Algorithm SHA256 $f).Hash)
            if (-not $same) { $changed += $f }
        }
    } finally { Remove-Item -Recurse -Force $back -ErrorAction SilentlyContinue }
    if ($changed.Count -eq 0) { return 0 }
    & scp @scpOptions @changed "${target}:$remoteDir/" 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { return -1 }
    return $changed.Count
}

# Sends the files below $stageRoot to tam's home and returns the number of files sent, or -1 when an scp failed.
function Send-Tree([string]$stageRoot, [string[]]$scpOptions, [string[]]$sshOptions, [string]$target) {
    $listName = ".tree.sha256"
    $stage = (Resolve-Path $stageRoot).Path
    $local = [ordered]@{}
    Get-ChildItem $stage -Recurse -File | Sort-Object FullName | ForEach-Object {
        $rel = $_.FullName.Substring($stage.Length + 1).Replace("\", "/")
        $local[$rel] = (Get-FileHash -Algorithm SHA256 $_.FullName).Hash.ToLower()
    }

    # The list of the last upload; a missing or unreadable list means every file goes up.
    $known = @{}
    $listFile = Join-Path $stage ".remote-$listName"
    & scp @scpOptions "${target}:$listName" $listFile 2>&1 | Out-Null
    if ($LASTEXITCODE -eq 0 -and (Test-Path $listFile)) {
        foreach ($line in Get-Content $listFile) {
            if ($line -match '^([0-9a-f]{64})  (.+)$') { $known[$Matches[2]] = $Matches[1] }
        }
        Remove-Item $listFile
    }
    $changed = @($local.Keys | Where-Object { $known[$_] -ne $local[$_] })
    if ($changed.Count -eq 0) { return 0 }

    # The list goes first, so an upload that stops halfway leaves no list that claims files TamXOs lacks.
    & ssh @sshOptions $target "rm /$listName" 2>&1 | Out-Null
    $ok = $true
    Push-Location $stage
    try {
        if ($known.Count -eq 0 -or $changed.Count * 2 -gt $local.Count) {
            # scp runs in the staging folder with relative names, so no client sends a Windows path as a name.
            $tops = @(Get-ChildItem $stage | Where-Object { $_.Name -notlike ".remote-*" } | ForEach-Object { $_.Name })
            & scp @scpOptions -r @tops "${target}:" 2>&1 | Out-Null
            if ($LASTEXITCODE -ne 0) { $ok = $false }
        } else {
            $dirs = @($changed | ForEach-Object { $i = $_.LastIndexOf("/"); if ($i -lt 0) { "" } else { $_.Substring(0, $i) } } | Sort-Object -Unique)
            $knownDirs = @{}
            foreach ($k in $known.Keys) { $i = $k.LastIndexOf("/"); while ($i -gt 0) { $knownDirs[$k.Substring(0, $i)] = $true; $i = $k.LastIndexOf("/", $i - 1) } }
            foreach ($d in $dirs) {
                # A directory no earlier upload held is made level by level, since mkdir makes one at a time.
                if ($d -ne "" -and -not $knownDirs.ContainsKey($d)) {
                    $parts = $d.Split("/")
                    for ($n = 1; $n -le $parts.Count; $n++) {
                        $p = ($parts[0..($n - 1)] -join "/")
                        if (-not $knownDirs.ContainsKey($p)) { & ssh @sshOptions $target "mkdir /$p" 2>&1 | Out-Null; $knownDirs[$p] = $true }
                    }
                }
                $files = @($changed | Where-Object { ($_.LastIndexOf("/") -lt 0 -and $d -eq "") -or ($_.LastIndexOf("/") -ge 0 -and $_.Substring(0, $_.LastIndexOf("/")) -eq $d) })
                $dest = if ($d -eq "") { "${target}:" } else { "${target}:$d/" }
                for ($s = 0; $s -lt $files.Count; $s += 40) {
                    $chunk = @($files[$s..([Math]::Min($s + 39, $files.Count - 1))] | ForEach-Object { $_.Replace("/", "\") })
                    & scp @scpOptions @chunk $dest 2>&1 | Out-Null
                    if ($LASTEXITCODE -ne 0) { $ok = $false }
                }
            }
        }
    } finally { Pop-Location }
    if (-not $ok) { return -1 }

    # The new list keeps what earlier uploads of other files sent, so deploy, selfhost-test and dev-test share one list.
    foreach ($k in $local.Keys) { $known[$k] = $local[$k] }
    $newList = Join-Path ([System.IO.Path]::GetTempPath()) "tamxos-tree-$PID.sha256"
    $known.Keys | Sort-Object | ForEach-Object { "$($known[$_])  $_" } | Set-Content -Path $newList -Encoding ascii
    & scp @scpOptions $newList "${target}:$listName" 2>&1 | Out-Null
    $sent = $LASTEXITCODE
    Remove-Item $newList -ErrorAction SilentlyContinue
    if ($sent -ne 0) { return -1 }
    return $changed.Count
}
