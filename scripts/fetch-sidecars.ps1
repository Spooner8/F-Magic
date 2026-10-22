# Downloads ffmpeg + pandoc and places them as Tauri sidecar binaries in
# src-tauri/binaries/ with the platform target-triple suffix Tauri expects.
# Run once after cloning, or whenever src-tauri/binaries/ is empty.

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$binDir = Join-Path $root "src-tauri\binaries"
New-Item -ItemType Directory -Force -Path $binDir | Out-Null
$tmp = Join-Path $env:TEMP "f-magic-sidecars"
New-Item -ItemType Directory -Force -Path $tmp | Out-Null

$triple = "x86_64-pc-windows-msvc"

Write-Host "==> ffmpeg ($triple)"
$ffmpegZip = Join-Path $tmp "ffmpeg-win64.zip"
Invoke-WebRequest -Uri "https://github.com/BtbN/FFmpeg-Builds/releases/latest/download/ffmpeg-master-latest-win64-gpl.zip" -OutFile $ffmpegZip
$ffmpegExtract = Join-Path $tmp "ffmpeg-win64"
Expand-Archive -Path $ffmpegZip -DestinationPath $ffmpegExtract -Force
$ffmpegExe = Get-ChildItem -Path $ffmpegExtract -Filter "ffmpeg.exe" -Recurse | Select-Object -First 1
Copy-Item $ffmpegExe.FullName (Join-Path $binDir "ffmpeg-$triple.exe") -Force

Write-Host "==> pandoc ($triple)"
$release = Invoke-RestMethod -Uri "https://api.github.com/repos/jgm/pandoc/releases/latest"
$asset = $release.assets | Where-Object { $_.name -like "*windows-x86_64.zip" } | Select-Object -First 1
$pandocZip = Join-Path $tmp "pandoc-win64.zip"
Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $pandocZip
$pandocExtract = Join-Path $tmp "pandoc-win64"
Expand-Archive -Path $pandocZip -DestinationPath $pandocExtract -Force
$pandocExe = Get-ChildItem -Path $pandocExtract -Filter "pandoc.exe" -Recurse | Select-Object -First 1
Copy-Item $pandocExe.FullName (Join-Path $binDir "pandoc-$triple.exe") -Force

Write-Host "Done. Sidecars in $binDir`:"
Get-ChildItem $binDir | Select-Object Name, Length
