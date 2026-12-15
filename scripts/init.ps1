$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$path = Join-Path $root '.env'
if (Test-Path -LiteralPath $path) {
    Write-Output 'Existing .env preserved.'
    return
}
$bytes = New-Object byte[] 36
$rng = [Security.Cryptography.RandomNumberGenerator]::Create()
try { $rng.GetBytes($bytes) } finally { $rng.Dispose() }
$value = [Convert]::ToBase64String($bytes)
$stream = [IO.File]::Open($path, 'CreateNew', 'Write', 'None')
try {
    $data = [Text.Encoding]::ASCII.GetBytes("PAHANA_API_KEY=$value" + [Environment]::NewLine)
    $stream.Write($data, 0, $data.Length)
} finally { $stream.Dispose() }
Write-Output 'API key created in .env.'
