param(
    [string]$Version = "1.0.0-rc.1",
    [string]$Binary = "",
    [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ([string]::IsNullOrWhiteSpace($Binary)) {
    $Binary = Join-Path $RepoRoot "target\release\defending_earth.exe"
}
if ([string]::IsNullOrWhiteSpace($OutDir)) {
    $OutDir = Join-Path $RepoRoot "dist"
}

if (-not (Test-Path -LiteralPath $Binary -PathType Leaf)) {
    throw "ERROR: release binary not found: $Binary"
}

$RequiredFiles = @(
    (Join-Path $RepoRoot "assets\save-relay.json"),
    (Join-Path $RepoRoot "README.md"),
    (Join-Path $RepoRoot "CREDITS.md")
)

foreach ($req in $RequiredFiles) {
    if (-not (Test-Path -LiteralPath $req -PathType Leaf)) {
        throw "ERROR: required package file missing: $req"
    }
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$StageRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("defending-earth-win-" + [System.Guid]::NewGuid().ToString("N"))
$BundleDir = Join-Path $StageRoot "DefendingEarth"
$BundleAssets = Join-Path $BundleDir "assets"
$ZipPath = Join-Path $OutDir "DefendingEarth-$Version-windows-x86_64.zip"

try {
    New-Item -ItemType Directory -Force -Path $BundleAssets | Out-Null
    Copy-Item -LiteralPath $Binary -Destination (Join-Path $BundleDir "defending_earth.exe") -Force
    Copy-Item -LiteralPath (Join-Path $RepoRoot "assets\save-relay.json") -Destination (Join-Path $BundleAssets "save-relay.json") -Force
    Copy-Item -LiteralPath (Join-Path $RepoRoot "README.md") -Destination (Join-Path $BundleDir "README.md") -Force
    Copy-Item -LiteralPath (Join-Path $RepoRoot "CREDITS.md") -Destination (Join-Path $BundleDir "CREDITS.md") -Force

    $SpecFile = Join-Path $RepoRoot "SPEC.md"
    if (Test-Path -LiteralPath $SpecFile -PathType Leaf) {
        Copy-Item -LiteralPath $SpecFile -Destination (Join-Path $BundleDir "SPEC.md") -Force
    }

    if (Test-Path -LiteralPath $ZipPath) {
        Remove-Item -LiteralPath $ZipPath -Force
    }

    Compress-Archive -Path $BundleDir -DestinationPath $ZipPath -CompressionLevel Optimal -Force
    Write-Output "Built Windows portable archive: $ZipPath"
}
finally {
    if (Test-Path -LiteralPath $StageRoot) {
        Remove-Item -LiteralPath $StageRoot -Recurse -Force
    }
}
