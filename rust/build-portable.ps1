[CmdletBinding()]
param(
    [string]$OutputRoot = (Join-Path $PSScriptRoot 'dist'),
    [switch]$BundleTools,
    [string]$MagickDirectory,
    [string]$AvifEncDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repositoryRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$versionFile = Join-Path $repositoryRoot 'app-version.json'
$versionDocument = Get-Content -LiteralPath $versionFile -Raw | ConvertFrom-Json
$version = [string]$versionDocument.version
if ([string]::IsNullOrWhiteSpace($version) -or $version -notmatch '^[0-9A-Za-z][0-9A-Za-z._+-]*$') {
    throw "app-version.json contains an invalid packaging version: '$version'"
}

$resolvedOutputRoot = [System.IO.Path]::GetFullPath($OutputRoot)
$packageName = "EasyImageConverter-$version-windows-x64"
$packageDirectory = [System.IO.Path]::GetFullPath((Join-Path $resolvedOutputRoot $packageName))
if (-not $packageDirectory.StartsWith($resolvedOutputRoot + [System.IO.Path]::DirectorySeparatorChar, [System.StringComparison]::OrdinalIgnoreCase)) {
    throw "Unsafe package directory: $packageDirectory"
}

function Invoke-CargoStep {
    param([Parameter(Mandatory)][string[]]$Arguments)

    & cargo @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "cargo $($Arguments -join ' ') failed with exit code $LASTEXITCODE"
    }
}

function Get-SavedToolPath {
    param([Parameter(Mandatory)][string[]]$PropertyNames)

    $settingsFiles = @(
        (Join-Path $env:APPDATA 'EasyImageConverter\settings.json'),
        (Join-Path $env:LOCALAPPDATA 'EasyImageConverter\settings.json')
    )
    foreach ($settingsFile in $settingsFiles) {
        if (-not (Test-Path -LiteralPath $settingsFile -PathType Leaf)) {
            continue
        }
        $settings = Get-Content -LiteralPath $settingsFile -Raw | ConvertFrom-Json
        foreach ($propertyName in $PropertyNames) {
            $property = $settings.PSObject.Properties[$propertyName]
            if ($null -ne $property -and -not [string]::IsNullOrWhiteSpace([string]$property.Value)) {
                return [string]$property.Value
            }
        }
    }
    return $null
}

function Resolve-ToolDirectory {
    param(
        [string]$ExplicitDirectory,
        [AllowNull()]
        [string]$SavedPath,
        [Parameter(Mandatory)][string]$ExecutableName,
        [Parameter(Mandatory)][string]$DisplayName
    )

    $candidate = $ExplicitDirectory
    if ([string]::IsNullOrWhiteSpace($candidate)) {
        $candidate = $SavedPath
    }
    if ([string]::IsNullOrWhiteSpace($candidate)) {
        throw "No $DisplayName distribution was specified or found in saved settings. Pass its directory explicitly."
    }

    $resolvedCandidate = [System.IO.Path]::GetFullPath($candidate)
    if ($resolvedCandidate -like '*\Microsoft\WindowsApps' -or $resolvedCandidate -like '*\Microsoft\WindowsApps\*') {
        throw "$DisplayName is configured through WindowsApps. That alias is not a portable distribution. Pass the complete portable distribution directory explicitly."
    }
    if (Test-Path -LiteralPath $resolvedCandidate -PathType Leaf) {
        $resolvedCandidate = Split-Path -LiteralPath $resolvedCandidate -Parent
    }
    if (-not (Test-Path -LiteralPath $resolvedCandidate -PathType Container)) {
        throw "$DisplayName distribution directory does not exist: $resolvedCandidate"
    }
    if (-not (Test-Path -LiteralPath (Join-Path $resolvedCandidate $ExecutableName) -PathType Leaf)) {
        throw "$DisplayName distribution does not contain $ExecutableName at its top level: $resolvedCandidate"
    }
    return $resolvedCandidate
}

$magickSource = $null
$avifEncSource = $null
if ($BundleTools) {
    $savedMagick = Get-SavedToolPath -PropertyNames @('magick_path', 'MagickPath')
    $savedAvifEnc = Get-SavedToolPath -PropertyNames @('avifenc_path', 'AvifEncPath')
    $magickSource = Resolve-ToolDirectory `
        -ExplicitDirectory $MagickDirectory `
        -SavedPath $savedMagick `
        -ExecutableName 'magick.exe' `
        -DisplayName 'ImageMagick'
    $avifEncSource = Resolve-ToolDirectory `
        -ExplicitDirectory $AvifEncDirectory `
        -SavedPath $savedAvifEnc `
        -ExecutableName 'avifenc.exe' `
        -DisplayName 'libavif'
}

Push-Location $PSScriptRoot
try {
    Invoke-CargoStep @('fmt', '--all', '--check')
    Invoke-CargoStep @('test', '--workspace')
    Invoke-CargoStep @('clippy', '--workspace', '--all-targets', '--', '-D', 'warnings')
    Invoke-CargoStep @('build', '--release', '-p', 'converter-slint')
}
finally {
    Pop-Location
}

if (Test-Path -LiteralPath $packageDirectory) {
    Remove-Item -LiteralPath $packageDirectory -Recurse -Force
}
New-Item -ItemType Directory -Path $packageDirectory -Force | Out-Null

$releaseExecutable = Join-Path $PSScriptRoot 'target\release\converter-slint.exe'
Copy-Item -LiteralPath $releaseExecutable -Destination (Join-Path $packageDirectory 'EasyImageConverter.exe')
Copy-Item -LiteralPath (Join-Path $repositoryRoot 'README.md') -Destination $packageDirectory
Copy-Item -LiteralPath (Join-Path $repositoryRoot 'LICENSE') -Destination $packageDirectory
Copy-Item -LiteralPath $versionFile -Destination $packageDirectory

if ($BundleTools) {
    $toolsDirectory = Join-Path $packageDirectory 'tools'
    New-Item -ItemType Directory -Path $toolsDirectory -Force | Out-Null
    Copy-Item -LiteralPath $magickSource -Destination (Join-Path $toolsDirectory 'imagemagick') -Recurse
    Copy-Item -LiteralPath $avifEncSource -Destination (Join-Path $toolsDirectory 'libavif') -Recurse
}

$testRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("EasyImageConverter-package-test-" + [guid]::NewGuid().ToString('N'))
try {
    Copy-Item -LiteralPath $packageDirectory -Destination $testRoot -Recurse
    $testExecutable = Join-Path $testRoot 'EasyImageConverter.exe'
    $smokeArguments = @('--package-smoke-test')
    if ($BundleTools) {
        $smokeArguments += '--require-tools'
    }
    & $testExecutable @smokeArguments
    if ($LASTEXITCODE -ne 0) {
        throw "Packaged executable smoke test failed with exit code $LASTEXITCODE"
    }
}
finally {
    if (Test-Path -LiteralPath $testRoot) {
        Remove-Item -LiteralPath $testRoot -Recurse -Force
    }
}

Write-Host "Portable package created and tested: $packageDirectory"
