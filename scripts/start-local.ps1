param([int]$Port = 8787, [string]$BindAddress = '127.0.0.1')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Set-Location -LiteralPath $root
& "$PSScriptRoot/init.ps1"
$line = Get-Content -LiteralPath (Join-Path $root '.env') | Where-Object { $_ -match '^PAHANA_API_KEY=' } | Select-Object -First 1
if (!$line) { throw 'PAHANA_API_KEY missing in .env' }
$env:PAHANA_API_KEY = $line.Substring('PAHANA_API_KEY='.Length)
$exe = Join-Path $root 'dist/PAHANA.exe'
if (!(Test-Path -LiteralPath $exe)) { throw 'Build the Windows executable with scripts/build-portable.ps1 first.' }
& $exe --service --bind $BindAddress --port $Port
exit $LASTEXITCODE
