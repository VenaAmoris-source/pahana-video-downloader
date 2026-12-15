$ErrorActionPreference = 'Stop'
$project = Split-Path $PSScriptRoot -Parent
Set-Location -LiteralPath $project
$localRust = Join-Path $project '.tools/rust-native'
if (Test-Path -LiteralPath (Join-Path $localRust 'bin/cargo.exe')) {
    $linkerDir = Join-Path $localRust 'lib/rustlib/x86_64-pc-windows-gnu/bin/self-contained'
    $env:PATH = (Join-Path $localRust 'bin') + ';' + $linkerDir + ';' + $env:PATH
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = Join-Path $linkerDir 'x86_64-w64-mingw32-gcc.exe'
}
$env:CARGO_TARGET_DIR = Join-Path $project '.tools/rust-target'
$env:CARGO_HOME = Join-Path $project '.tools/cargo'
& cargo test --locked --offline --manifest-path native/Cargo.toml
if ($LASTEXITCODE) { throw 'Native tests failed.' }
& cargo build --release --locked --offline --manifest-path native/Cargo.toml
if ($LASTEXITCODE) { throw 'Native build failed.' }
New-Item -ItemType Directory -Force -Path dist | Out-Null
Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release/pahana.exe') -Destination 'dist/PAHANA.exe' -Force
Get-Item -LiteralPath 'dist/PAHANA.exe' | Select-Object FullName,Length
