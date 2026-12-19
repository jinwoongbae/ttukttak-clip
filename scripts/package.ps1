# Builds the release exe and puts together the folder people get:
#   dist\ttukttak-clip-<version>-windows-x64\  and a .zip of it.
# Run from anywhere:  powershell -ExecutionPolicy Bypass -File scripts\package.ps1
#   -SkipBuild      use the exe already in target\release
param([switch]$SkipBuild)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$name = "ttukttak-clip-$version-windows-x64"
$out = Join-Path $root "dist\$name"

if (-not (Test-Path 'third_party\ffmpeg\ffmpeg.exe')) {
    & (Join-Path $PSScriptRoot 'fetch_ffmpeg.ps1')
}
if (-not $SkipBuild) {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
}

if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force (Join-Path $out 'ffmpeg') | Out-Null
Copy-Item target\release\ttukttak-clip.exe $out
Copy-Item LICENSE, README.md, THIRD_PARTY_NOTICES.md $out
foreach ($f in 'ffmpeg.exe', 'ffprobe.exe', 'LICENSE.txt', 'README.md') {
    Copy-Item (Join-Path 'third_party\ffmpeg' $f) (Join-Path $out 'ffmpeg')
}

$zip = Join-Path $root "dist\$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
& (Join-Path $env:SystemRoot "System32\tar.exe") -a -c -f $zip -C (Join-Path $root 'dist') $name
if ($LASTEXITCODE -ne 0) { throw 'zip failed' }
Write-Host "folder: $out"
Write-Host "zip:    $zip"
