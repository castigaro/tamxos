# Builds the bootstrap image with the seed and, with -Publish, publishes it as the asset of a GitHub release tagged bootstrap-<date>-<commit>.
param(
    [switch]$Publish
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$outDir = Join-Path $root "build\bootstrap"

Push-Location $root
try {
    if (Select-String -Path (Join-Path $root "tamxos.toml") -Pattern '^\[generated\]' -Quiet) {
        throw "tamxos.toml generates key files into the image; a bootstrap image must carry no keys"
    }
    Push-Location (Join-Path $root "seed")
    try {
        & cargo run -q --release -- build ../tamxos.toml --out ../build/bootstrap
        if ($LASTEXITCODE -ne 0) { throw "the seed could not build the image" }
    } finally {
        Pop-Location
    }
    $image = Join-Path $outDir "tamxos.img"
    $hash = (Get-FileHash $image -Algorithm SHA256).Hash.ToLower()
    $size = (Get-Item $image).Length
    Write-Output "bootstrap: $image ($size bytes, sha256 $hash)"

    if ($Publish) {
        if ((git status --porcelain) -ne $null) { throw "the working tree has changes; publish from a clean commit" }
        $commit = (git rev-parse HEAD).Trim()
        $remote = @(git branch -r --contains $commit)
        if ($remote.Count -eq 0) { throw "commit $commit is not on origin; push it first" }
        $short = $commit.Substring(0, 7)
        $tag = "bootstrap-" + (Get-Date -Format "yyyyMMdd") + "-" + $short
        $notes = "Image built by the seed from $short; $size bytes, sha256 $hash. It carries no keys: TamXOs reads them at boot through fw_cfg."
        $assets = @($image, (Join-Path $outDir "tamxos.map"))
        $efi = Join-Path $outDir "tamxos.efi"
        if (Test-Path $efi) { $assets += $efi }
        & gh release create $tag @assets --target $commit --title $tag --notes $notes
        if ($LASTEXITCODE -ne 0) { throw "gh release create failed" }
        Write-Output "published $tag"
    }
} finally {
    Pop-Location
}
