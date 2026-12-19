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

$testDirectory = Join-Path ([System.IO.Path]::GetTempPath()) ('EasyImageConverter-JpegEncoding-' + [guid]::NewGuid().ToString('N'))
[System.IO.Directory]::CreateDirectory($testDirectory) | Out-Null
try {
    $inputPath = Join-Path $testDirectory 'input.png'
    [System.IO.File]::WriteAllBytes($inputPath, [byte[]]::new(1))
    $settings = @{
        OutputDirectory = $testDirectory; MagickPath = 'fake-magick'
        TargetSizeMode = 'Width x Height'; TargetMegapixels = 1; TargetWidth = 200; TargetHeight = 100; TargetLength = 100
        AspectHandling = 'Stretch'; DivisibleEnabled = $false; DivisibleBy = 1; ResizeCondition = 'Always'; ResizeFilter = 'Lanczos'
        FilenameTemplate = '{Filename}_{Index}'; CollisionPolicy = 'Overwrite'
        RemoveAlpha = $true; BackgroundColor = 'white'
        PreserveIcc = $false; PreserveExif = $false; PreserveXmp = $false
        PreserveParameters = $false; PreservePrompt = $false; PreserveWorkflow = $false
        JpegQualityMode = 'Explicit'; JpegQuality = 85; JpegProgressive = $true
        JpegOptimizeCoding = $true; JpegDctMethod = 'ISlow'; JpegSubsampling = '4:2:0'
    }

    $result = Invoke-JpegConversion -Settings $settings -InputPath $inputPath -Index 1
    if ([System.IO.Path]::GetExtension($result.OutputPath) -ne '.jpg') { throw 'JPEG conversion used the wrong output extension.' }
    Assert-Contains $script:lastArguments 'Plane' 'JPEG progressive mode.'
    Assert-Contains $script:lastArguments 'jpeg:optimize-coding=true' 'JPEG Huffman optimization.'
    Assert-Contains $script:lastArguments 'jpeg:dct-method=islow' 'JPEG DCT method.'
    Assert-Contains $script:lastArguments '4:2:0' 'JPEG subsampling.'
    Assert-Contains $script:lastArguments '85' 'JPEG explicit quality.'

    $settings.JpegQualityMode = 'Estimated when possible'
    $settings.JpegProgressive = $false
    $settings.JpegOptimizeCoding = $false
    $settings.JpegDctMethod = 'Default'
    $settings.JpegSubsampling = 'Automatic'
    $result = Invoke-JpegConversion -Settings $settings -InputPath $inputPath -Index 2
    Assert-Contains $script:lastArguments 'None' 'JPEG baseline mode.'
    Assert-Contains $script:lastArguments 'jpeg:optimize-coding=false' 'Disabled JPEG Huffman optimization.'
    Assert-Contains $script:lastArguments 'jpeg:dct-method=default' 'Default JPEG DCT method.'
    if ($script:lastArguments -contains '-quality') { throw 'Estimated JPEG quality unexpectedly supplied -quality.' }
    if ($script:lastArguments -contains '-sampling-factor') { throw 'Automatic JPEG subsampling unexpectedly supplied -sampling-factor.' }

    Write-Output 'JPEG encoding tests passed.'
}
finally {
    if (Test-Path -LiteralPath $testDirectory) {
        Remove-Item -LiteralPath $testDirectory -Recurse -Force
    }
}
