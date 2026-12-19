# Fetches the FFmpeg build 뚝딱클립 runs (ffmpeg.exe, ffprobe.exe) into
# third_party\ffmpeg\, checking it against the hash written here.
# Run from anywhere:  powershell -ExecutionPolicy Bypass -File scripts\fetch_ffmpeg.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$url = 'https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.zip'
$sha256 = 'b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd'
$dest = Join-Path $root 'third_party\ffmpeg'
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("ffmpeg-" + [guid]::NewGuid())
New-Item -ItemType Directory -Force $tmp | Out-Null
try {
    $zip = Join-Path $tmp 'ffmpeg.zip'
    Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing
    $got = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
    if ($got -ne $sha256) { throw "FFmpeg 묶음의 해시가 다릅니다: $got" }
    & (Join-Path $env:SystemRoot 'System32\tar.exe') -x -f $zip -C $tmp
    if ($LASTEXITCODE -ne 0) { throw 'unzip failed' }
    $bin = Get-ChildItem -Recurse -Directory $tmp | Where-Object { $_.Name -eq 'bin' } | Select-Object -First 1
    New-Item -ItemType Directory -Force $dest | Out-Null
    Copy-Item (Join-Path $bin.FullName 'ffmpeg.exe'), (Join-Path $bin.FullName 'ffprobe.exe') $dest
    Copy-Item (Join-Path $bin.Parent.FullName 'LICENSE') (Join-Path $dest 'LICENSE.txt')
    Write-Host "FFmpeg: $dest"
} finally {
    Remove-Item -Recurse -Force $tmp
}
