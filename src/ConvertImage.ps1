param(
    [Parameter(Mandatory)][string]$SettingsPath,
    [Parameter(Mandatory)][string]$ResultPath,
    [Parameter(Mandatory)][string]$LogPath
)

Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot 'EasyImageConverter.Core.ps1')

function Write-ConversionLog {
    param([string]$Message)

    $stream = [System.IO.FileStream]::new($LogPath, 'Append', 'Write', 'ReadWrite')
    try {
        $writer = [System.IO.StreamWriter]::new($stream, [System.Text.UTF8Encoding]::new($false))
        try { $writer.WriteLine($Message) }
        finally { $writer.Dispose() }
    }
    finally { $stream.Dispose() }
}

try {
    $settingsObject = Get-Content -LiteralPath $SettingsPath -Raw | ConvertFrom-Json
    $settings = @{}
    foreach ($property in $settingsObject.PSObject.Properties) {
        $settings[$property.Name] = $property.Value
    }

    $results = @()
    $index = 0
    foreach ($inputPath in $settingsObject.InputPaths) {
        $index++
        try {
            $outputFormat = if ($settings.ContainsKey('OutputFormat')) { [string]$settings.OutputFormat } else { 'Avif' }
            if ($outputFormat -eq 'Same') {
                $outputFormat = switch ([System.IO.Path]::GetExtension([string]$inputPath).ToLowerInvariant()) {
                    '.avif' { 'Avif' }
                    '.jpg' { 'Jpeg' }
                    '.jpeg' { 'Jpeg' }
                    '.png' { 'Png' }
                    '.webp' { 'Webp' }
                    default { throw "Same as original does not support '$([System.IO.Path]::GetExtension([string]$inputPath))' input yet. Supported original formats are AVIF, JPEG, PNG, and WebP." }
                }
            }
            switch ($outputFormat) {
                'Avif' { $conversionOutput = @(Invoke-AvifConversion -Settings $settings -InputPath ([string]$inputPath) -Index $index -Log ${function:Write-ConversionLog}) }
                'Jpeg' { $conversionOutput = @(Invoke-JpegConversion -Settings $settings -InputPath ([string]$inputPath) -Index $index -Log ${function:Write-ConversionLog}) }
                'Png' { $conversionOutput = @(Invoke-PngConversion -Settings $settings -InputPath ([string]$inputPath) -Index $index -Log ${function:Write-ConversionLog}) }
                'Webp' { $conversionOutput = @(Invoke-WebpConversion -Settings $settings -InputPath ([string]$inputPath) -Index $index -Log ${function:Write-ConversionLog}) }
                default { throw "Unsupported output format: $outputFormat" }
            }
            if ($conversionOutput.Count -ne 1 -or -not $conversionOutput[0].PSObject.Properties['Skipped']) {
                throw 'Conversion returned an invalid result.'
            }
            $results += $conversionOutput[0]
        }
        catch {
            Write-ConversionLog ("ERROR: " + $_.Exception.Message)
            $results += [pscustomobject]@{
                Skipped = $false
                Failed = $true
                InputPath = [string]$inputPath
                Error = $_.Exception.Message
            }
        }
    }
    @{
        Success = $true
        Results = $results
    } | ConvertTo-Json | Set-Content -LiteralPath $ResultPath -Encoding UTF8
    exit 0
}
catch {
    Write-ConversionLog ("ERROR: " + $_.Exception.Message)
    @{
        Success = $false
        Error = $_.Exception.Message
    } | ConvertTo-Json | Set-Content -LiteralPath $ResultPath -Encoding UTF8
    exit 1
}
