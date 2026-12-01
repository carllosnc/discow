<#
.SYNOPSIS
    Generates the Windows icon and PNG assets for Discow from the master artwork.
.DESCRIPTION
    Requires ImageMagick (`magick`). Install with: winget install ImageMagick.ImageMagick
    Inputs (assets/):
      - icon-1024.png         (required) square master icon, transparent background
      - logo-1024.png         (optional) wordmark/logo master
      - wizard_banner.png     (optional) installer side banner, 328x628 or larger
    Outputs (assets/):
      - icon.ico              multi-resolution (256, 128, 64, 48, 32, 24, 16)
      - icon.png              256x256
      - logo.png              128px tall
      - wizard_banner.bmp     164x314   (Inno Setup 100%)
      - wizard_banner_2x.bmp  328x628   (Inno Setup 200%)
#>
$ErrorActionPreference = "Stop"
$assetsDir = Join-Path (Get-Item $PSScriptRoot).Parent.FullName "assets"

if (-not (Get-Command magick -ErrorAction SilentlyContinue)) {
    throw "ImageMagick (magick) not found. Install with: winget install ImageMagick.ImageMagick"
}

$masterIcon = Join-Path $assetsDir "icon-1024.png"
if (-not (Test-Path $masterIcon)) {
    throw "Master icon not found: $masterIcon"
}

Write-Host "Generating icon.png and icon.ico from icon-1024.png..."
& magick $masterIcon -filter Lanczos -resize 256x256 (Join-Path $assetsDir "icon.png")
& magick $masterIcon -define icon:auto-resize=256,128,64,48,32,24,16 (Join-Path $assetsDir "icon.ico")

$masterLogo = Join-Path $assetsDir "logo-1024.png"
if (Test-Path $masterLogo) {
    Write-Host "Generating logo.png from logo-1024.png..."
    & magick $masterLogo -filter Lanczos -resize x128 (Join-Path $assetsDir "logo.png")
}

$banner = Join-Path $assetsDir "wizard_banner.png"
if (Test-Path $banner) {
    Write-Host "Generating installer wizard banners..."
    & magick $banner -resize 164x314^ -gravity center -extent 164x314 -background black -alpha remove -type TrueColor "BMP3:$(Join-Path $assetsDir 'wizard_banner.bmp')"
    & magick $banner -resize 328x628^ -gravity center -extent 328x628 -background black -alpha remove -type TrueColor "BMP3:$(Join-Path $assetsDir 'wizard_banner_2x.bmp')"
}

Write-Host "Assets generated in $assetsDir" -ForegroundColor Green
