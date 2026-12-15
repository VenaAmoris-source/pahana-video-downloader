param([Parameter(Mandatory=$true)][string]$Video)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$source = (Get-Item -LiteralPath $Video).FullName
$work = Join-Path ([IO.Path]::GetTempPath()) ('pahana-codec-' + [guid]::NewGuid())
$dir = (New-Item -ItemType Directory -Path $work).FullName
try {
    $env:PAHANA_CODEC_TEST_DIR = $dir
    & ffmpeg -v error -i $source -t 2 -map 0:v:0 -map 0:a:0 -c copy (Join-Path $dir 'remux.mkv')
    if ($LASTEXITCODE) { throw 'Real MKV remux fixture failed.' }
    & ffmpeg -v error -i $source -t 2 -map 0:v:0 -map 0:a:0 -c:v libvpx-vp9 -threads 2 -c:a libopus (Join-Path $dir 'convert.mkv')
    if ($LASTEXITCODE) { throw 'Real VP9/Opus fixture failed.' }
    & ffmpeg -v error -i $source -frames:v 1 (Join-Path $dir 'frame.bmp')
    if ($LASTEXITCODE) { throw 'Frame extraction failed.' }
    & cargo test --locked --offline --manifest-path (Join-Path $root 'native/Cargo.toml') process_local_media -- --ignored --nocapture
    if ($LASTEXITCODE) { throw 'Windows codec test failed.' }
    foreach ($file in 'remux.mp4','convert.mp4','frame.png') {
        & ffprobe -v error -show_entries stream=codec_name,width,height -of compact (Join-Path $dir $file)
        if ($LASTEXITCODE) { throw "ffprobe failed for $file" }
    }
} finally {
    Remove-Item Env:PAHANA_CODEC_TEST_DIR -ErrorAction SilentlyContinue
    if ((Resolve-Path -LiteralPath $work).Path -eq $dir -and (Split-Path $dir -Parent) -eq ([IO.Path]::GetTempPath()).TrimEnd('\')) {
        Remove-Item -LiteralPath $dir -Recurse -Force
    }
}
