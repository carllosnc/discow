<#
.SYNOPSIS
    Packages Discow into a standalone redistributable zip archive for Windows.
.PARAMETER OutDir
    Output directory for the packaged release (defaults to 'dist').
.PARAMETER SkipBuild
    Reuse an existing target\release\discow.exe instead of compiling again.
#>
param (
    [string]$OutDir = "dist",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$rootDir = (Get-Item $PSScriptRoot).Parent.FullName

# 1. Extract version from [workspace.package] in Cargo.toml
$cargoToml = Get-Content (Join-Path $rootDir "Cargo.toml") -Raw
if ($cargoToml -match '(?ms)\[workspace\.package\].*?version\s*=\s*"([^"]+)"') {
    $version = $matches[1]
} else {
    throw "Could not read [workspace.package] version from Cargo.toml."
}

# 2. Build release binary
$releaseExe = Join-Path $rootDir "target\release\discow.exe"
if (-not $SkipBuild) {
    Write-Host "Building Discow v$version in release mode (LTO + strip)..."
    Push-Location $rootDir
    try {
        cargo build --release -p discow-ui
        if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed." }
    } finally {
        Pop-Location
    }
}
if (-not (Test-Path $releaseExe)) {
    throw "Executable not found at $releaseExe"
}

# 3. Prepare staging folder
$distRoot = Join-Path $rootDir $OutDir
$bundleName = "discow-v$version-windows-x86_64"
$stageDir = Join-Path $distRoot $bundleName

if (Test-Path $stageDir) { Remove-Item $stageDir -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stageDir | Out-Null

Write-Host "Copying files to $stageDir..."
Copy-Item $releaseExe -Destination $stageDir
Copy-Item (Join-Path $rootDir "README.md") -Destination $stageDir
Copy-Item (Join-Path $rootDir "LICENSE") -Destination $stageDir

# 4. Create ZIP archive
$zipPath = Join-Path $distRoot "$bundleName.zip"
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }

Write-Host "Compressing to $zipPath..."
Compress-Archive -Path "$stageDir\*" -DestinationPath $zipPath -CompressionLevel Optimal

# 5. Generate SHA256 checksum
$hash = (Get-FileHash -Path $zipPath -Algorithm SHA256).Hash.ToLower()
Set-Content -Path "$zipPath.sha256" -Value "$hash  $bundleName.zip" -NoNewline

$zipMb = [math]::Round((Get-Item $zipPath).Length / 1MB, 2)
$exeMb = [math]::Round((Get-Item $releaseExe).Length / 1MB, 2)

Write-Host "=================================================" -ForegroundColor Green
Write-Host "Discow v$version packaged successfully!" -ForegroundColor Green
Write-Host " - Executable : $exeMb MB"
Write-Host " - ZIP archive: $zipPath ($zipMb MB)"
Write-Host " - SHA256     : $hash"
Write-Host "=================================================" -ForegroundColor Green
