param(
    [string]$OutputDir = "outputs"
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    & (Join-Path $PSScriptRoot 'setup.ps1')
    cargo build --locked --release
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
    $out = [IO.Path]::GetFullPath((Join-Path $root $OutputDir))
    $dist = Join-Path $out 'VESPER'
    $runtime = Join-Path $dist 'D3D12'
    New-Item -ItemType Directory -Path $runtime -Force | Out-Null
    Copy-Item -LiteralPath 'target/release/vesper.exe' -Destination (Join-Path $dist 'VESPER.exe') -Force
    Copy-Item -LiteralPath 'target/release/D3D12/D3D12Core.dll' -Destination $runtime -Force
    Copy-Item -LiteralPath 'work/d3d12/LICENSE.txt' -Destination (Join-Path $runtime 'LICENSE.txt') -Force
    Copy-Item -LiteralPath 'README.md' -Destination $dist -Force
    Copy-Item -LiteralPath 'README.en.md' -Destination $dist -Force
    Copy-Item -LiteralPath 'VALIDATION.md' -Destination $dist -Force
    Copy-Item -LiteralPath 'NOTICE.txt' -Destination $dist -Force
    Compress-Archive -LiteralPath $dist -DestinationPath (Join-Path $out 'VESPER-Windows-x64.zip') -Force
    Get-FileHash -LiteralPath (Join-Path $out 'VESPER-Windows-x64.zip') -Algorithm SHA256
} finally {
    Pop-Location
}
