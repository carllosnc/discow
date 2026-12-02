<#
.SYNOPSIS
    Builds the Inno Setup installer (.exe) for Discow on Windows.
.PARAMETER OutDir
    Output directory for the compiled installer (defaults to 'dist').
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
if (-not $SkipBuild) {
    Write-Host "Building Discow v$version in release mode..."
    Push-Location $rootDir
    try {
        cargo build --release -p discow-ui
        if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed." }
    } finally {
        Pop-Location
    }
}
if (-not (Test-Path (Join-Path $rootDir "target\release\discow.exe"))) {
    throw "target\release\discow.exe not found."
}

# 3. Locate ISCC.exe (Inno Setup Compiler)
$isccCandidates = @(
    "ISCC.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
    "C:\Program Files\Inno Setup 6\ISCC.exe"
)
$isccPath = $null
foreach ($candidate in $isccCandidates) {
    $cmd = Get-Command $candidate -ErrorAction SilentlyContinue
    if ($cmd) { $isccPath = $cmd.Source; break }
}
if (-not $isccPath) {
    throw "Inno Setup Compiler (ISCC.exe) not found. Install it with: winget install JRSoftware.InnoSetup"
}

# 4. Optional branding assets
$defines = @("/DMyAppVersion=$version")
if (Test-Path (Join-Path $rootDir "assets\icon.ico")) { $defines += "/DHasIcon" }
if (Test-Path (Join-Path $rootDir "assets\wizard_banner.bmp")) { $defines += "/DHasWizardBanner" }

# 5. Compile installer
$distDir = Join-Path $rootDir $OutDir
New-Item -ItemType Directory -Force -Path $distDir | Out-Null

$issScript = Join-Path $rootDir "scripts\installer.iss"
Write-Host "Compiling installer with Inno Setup ($isccPath)..."
& $isccPath @defines "/O$distDir" $issScript
if ($LASTEXITCODE -ne 0) { throw "Inno Setup compilation failed." }

# 6. Generate SHA256 checksum
$installerName = "discow-v$version-windows-x86_64-setup.exe"
$installerExe = Join-Path $distDir $installerName
if (-not (Test-Path $installerExe)) { throw "Installer not found at $installerExe" }

$hash = (Get-FileHash -Path $installerExe -Algorithm SHA256).Hash.ToLower()
Set-Content -Path "$installerExe.sha256" -Value "$hash  $installerName" -NoNewline

Write-Host "=================================================" -ForegroundColor Green
Write-Host "Installer built successfully!" -ForegroundColor Green
Write-Host " - File  : $installerExe"
Write-Host " - SHA256: $hash"
Write-Host "=================================================" -ForegroundColor Green
