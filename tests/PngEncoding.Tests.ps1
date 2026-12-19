Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot '..\src\EasyImageConverter.Core.ps1')

function Assert-Contains {
    param([object[]]$Values, [string]$Expected, [string]$Message)
    if ($Values -notcontains $Expected) { throw "$Message Missing: $Expected" }
}

function Get-ImageDimensions { [pscustomobject]@{ Width = 200; Height = 100 } }
function Test-ImageHasProfile { return $false }
function Get-ImageTextProperty { return $null }
function Invoke-NativeTool {
    param([string]$FilePath, [string[]]$Arguments, [scriptblock]$Log, [switch]$CaptureOutput)
    $script:lastArguments = $Arguments
    [System.IO.File]::WriteAllBytes($Arguments[-1], [byte[]]::new(25))
}

$testDirectory = Join-Path ([System.IO.Path]::GetTempPath()) ('EasyImageConverter-PngEncoding-' + [guid]::NewGuid().ToString('N'))
[System.IO.Directory]::CreateDirectory($testDirectory) | Out-Null
try {
    $inputPath = Join-Path $testDirectory 'input.jpg'
    [System.IO.File]::WriteAllBytes($inputPath, [byte[]]::new(1))
    $settings = @{
        OutputDirectory = $testDirectory; MagickPath = 'fake-magick'
        TargetSizeMode = 'Width x Height'; TargetMegapixels = 1; TargetWidth = 200; TargetHeight = 100; TargetLength = 100
        AspectHandling = 'Stretch'; DivisibleEnabled = $false; DivisibleBy = 1; ResizeCondition = 'Always'; ResizeFilter = 'Lanczos'
        FilenameTemplate = '{Filename}_{Index}'; CollisionPolicy = 'Overwrite'
        RemoveAlpha = $false; BackgroundColor = 'white'
        PreserveIcc = $false; PreserveExif = $false; PreserveXmp = $false
        PreserveParameters = $false; PreservePrompt = $false; PreserveWorkflow = $false
        PngInterlaced = $true; PngCompressionLevel = 9; PngFilter = 'Paeth'
    }

    $result = Invoke-PngConversion -Settings $settings -InputPath $inputPath -Index 1
    if ([System.IO.Path]::GetExtension($result.OutputPath) -ne '.png') { throw 'PNG conversion used the wrong output extension.' }
    Assert-Contains $script:lastArguments '-interlace' 'PNG interlace option.'
    Assert-Contains $script:lastArguments 'PNG' 'PNG interlace value.'
    Assert-Contains $script:lastArguments 'png:compression-level=9' 'PNG compression level.'
    Assert-Contains $script:lastArguments 'png:compression-filter=4' 'PNG Paeth filter mapping.'

    $settings.PngInterlaced = $false
    $settings.PngCompressionLevel = 0
    $settings.PngFilter = 'Adaptive'
    $result = Invoke-PngConversion -Settings $settings -InputPath $inputPath -Index 2
    Assert-Contains $script:lastArguments 'None' 'PNG non-interlaced value.'
    Assert-Contains $script:lastArguments 'png:compression-level=0' 'PNG zero compression level.'
    Assert-Contains $script:lastArguments 'png:compression-filter=5' 'PNG adaptive filter mapping.'

    $settings.TargetWidth = 100
    $settings.TargetHeight = 100
    $settings.AspectHandling = 'Crop'
    $result = Invoke-PngConversion -Settings $settings -InputPath $inputPath -Index 3
    Assert-Contains $script:lastArguments '100x100^' 'Centered crop resize geometry.'
    Assert-Contains $script:lastArguments '-extent' 'Centered crop extent.'

    $settings.AspectHandling = 'Pad'
    $settings.BackgroundColor = 'black'
    $result = Invoke-PngConversion -Settings $settings -InputPath $inputPath -Index 4
    Assert-Contains $script:lastArguments '100x100' 'Pad resize geometry.'
    Assert-Contains $script:lastArguments 'black' 'Pad background color.'
    Assert-Contains $script:lastArguments '-extent' 'Pad extent.'

    Write-Output 'PNG encoding tests passed.'
}
finally {
    if (Test-Path -LiteralPath $testDirectory) {
        Remove-Item -LiteralPath $testDirectory -Recurse -Force
    }
}
