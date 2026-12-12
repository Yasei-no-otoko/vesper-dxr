#requires -Version 5.0

[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

$projectRoot = Split-Path -Parent $PSScriptRoot
$workDirectory = Join-Path $projectRoot 'work'

function Get-VerifiedPackage {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [Parameter(Mandatory = $true)][string]$Version,
        [Parameter(Mandatory = $true)][string]$Sha256,
        [Parameter(Mandatory = $true)][string]$ArchiveName,
        [Parameter(Mandatory = $true)][string]$ExtractDirectory,
        [Parameter(Mandatory = $true)][string]$RequiredFile
    )

    $archivePath = Join-Path $workDirectory $ArchiveName
    $extractPath = Join-Path $workDirectory $ExtractDirectory
    $requiredPath = Join-Path $extractPath $RequiredFile

    if (-not (Test-Path -LiteralPath $archivePath -PathType Leaf)) {
        $packageId = $Name.ToLowerInvariant()
        $uri = "https://api.nuget.org/v3-flatcontainer/$packageId/$Version/$packageId.$Version.nupkg"
        Write-Host "Downloading $Name $Version..."
        Invoke-WebRequest -Uri $uri -OutFile $archivePath -UseBasicParsing
    }

    $actualHash = (Get-FileHash -LiteralPath $archivePath -Algorithm SHA256).Hash
    if (-not [string]::Equals($actualHash, $Sha256, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "SHA-256 mismatch for '$archivePath'. Expected $Sha256; got $actualHash. The archive was not extracted."
    }

    if (-not (Test-Path -LiteralPath $requiredPath -PathType Leaf)) {
        if (-not (Test-Path -LiteralPath $extractPath -PathType Container)) {
            New-Item -ItemType Directory -Path $extractPath -Force | Out-Null
        }
        Write-Host "Extracting $Name $Version to $extractPath..."
        Expand-Archive -LiteralPath $archivePath -DestinationPath $extractPath -Force
    }

    if (-not (Test-Path -LiteralPath $requiredPath -PathType Leaf)) {
        throw "Package '$Name $Version' was extracted, but expected file '$requiredPath' is missing."
    }

    Write-Host "$Name $Version verified and ready at $extractPath"
}

if (-not (Test-Path -LiteralPath $workDirectory -PathType Container)) {
    New-Item -ItemType Directory -Path $workDirectory -Force | Out-Null
}

Get-VerifiedPackage `
    -Name 'Microsoft.Direct3D.D3D12' `
    -Version '1.621.0' `
    -Sha256 '560FB6B1904812529FB505A71840674EC1F34BBE48FBA47729170370CDAF0141' `
    -ArchiveName 'd3d12.zip' `
    -ExtractDirectory 'd3d12' `
    -RequiredFile 'build/native/bin/x64/D3D12Core.dll'

Get-VerifiedPackage `
    -Name 'Microsoft.Direct3D.DXC' `
    -Version '1.10.2611.19' `
    -Sha256 'DF55C8830E00DBDA9B43331BC9FDED0C48F9429F5CA1A5349D8B5AAC4BB22A9D' `
    -ArchiveName 'dxc.zip' `
    -ExtractDirectory 'dxc' `
    -RequiredFile 'build/native/bin/x64/dxc.exe'

Write-Host 'Setup complete. No system-wide installation was performed.'
