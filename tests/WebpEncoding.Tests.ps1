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
    $script:argumentHistory += ,@($Arguments)
    $outputPath = $Arguments[-1]
    if ([System.IO.Path]::GetExtension($outputPath) -eq '.webp') {
        $qualityIndex = [array]::IndexOf($Arguments, '-quality')
        $size = if ($qualityIndex -ge 0) { ([int]$Arguments[$qualityIndex + 1] + 1) * 1000 } else { 25000 }
        [System.IO.File]::WriteAllBytes($outputPath, [byte[]]::new($size))
    }
    else { [System.IO.File]::WriteAllBytes($outputPath, [byte[]]::new(1)) }
}

$testDirectory = Join-Path ([System.IO.Path]::GetTempPath()) ('EasyImageConverter-WebpEncoding-' + [guid]::NewGuid().ToString('N'))
[System.IO.Directory]::CreateDirectory($testDirectory) | Out-Null
try {
    $inputPath = Join-Path $testDirectory 'input.png'
    [System.IO.File]::WriteAllBytes($inputPath, [byte[]]::new(1))
    $settings = @{
        OutputDirectory = $testDirectory; MagickPath = 'fake-magick'
        TargetSizeMode = 'Width x Height'; TargetMegapixels = 1; TargetWidth = 200; TargetHeight = 100; TargetLength = 100
        AspectHandling = 'Stretch'; DivisibleEnabled = $false; DivisibleBy = 1; ResizeCondition = 'Always'; ResizeFilter = 'Lanczos'
        FilenameTemplate = '{Filename}_{Index}'; CollisionPolicy = 'Overwrite'
        RemoveAlpha = $false; BackgroundColor = 'white'
        PreserveIcc = $false; PreserveExif = $false; PreserveXmp = $false
        PreserveParameters = $false; PreservePrompt = $false; PreserveWorkflow = $false
        WebpQualityEnabled = $true; WebpQuality = 80; WebpLossless = $false
        WebpFileSizeEnabled = $false; WebpFileSizeKb = 50; WebpMethod = 6
        WebpFilterStrength = 75; WebpFilterSharpness = 3; WebpSharpYuv = $true
    }

    $script:argumentHistory = @()
    $result = Invoke-WebpConversion -Settings $settings -InputPath $inputPath -Index 1
    if ([System.IO.Path]::GetExtension($result.OutputPath) -ne '.webp') { throw 'WebP conversion used the wrong output extension.' }
    $encodeArguments = $script:argumentHistory[-1]
    Assert-Contains $encodeArguments '-quality' 'WebP quality option.'
    Assert-Contains $encodeArguments '80' 'WebP quality value.'
    Assert-Contains $encodeArguments 'webp:method=6' 'WebP method.'
    Assert-Contains $encodeArguments 'webp:filter-strength=75' 'WebP filter strength.'
    Assert-Contains $encodeArguments 'webp:filter-sharpness=3' 'WebP filter sharpness.'
    Assert-Contains $encodeArguments 'webp:use-sharp-yuv=true' 'WebP sharp YUV.'
    Assert-Contains $encodeArguments 'webp:lossless=false' 'Explicit lossy mode.'

    $settings.WebpQualityEnabled = $false
    $settings.WebpFileSizeEnabled = $true
    $script:argumentHistory = @()
    $result = Invoke-WebpConversion -Settings $settings -InputPath $inputPath -Index 2
    $webpEncodes = @($script:argumentHistory | Where-Object { [System.IO.Path]::GetExtension($_[-1]) -eq '.webp' })
    if ($webpEncodes.Count -ne 1) { throw "File-size-only mode performed $($webpEncodes.Count) WebP encodes instead of one native target-size encode." }
    Assert-Contains $webpEncodes[0] 'webp:target-size=50000' 'Native ImageMagick target size.'

    $settings.WebpLossless = $true
    $script:argumentHistory = @()
    $result = Invoke-WebpConversion -Settings $settings -InputPath $inputPath -Index 3
    $encodeArguments = $script:argumentHistory[-1]
    Assert-Contains $encodeArguments 'webp:lossless=true' 'WebP lossless mode.'
    Assert-Contains $encodeArguments '100' 'Exact lossless quality value.'
    if ($encodeArguments -contains 'webp:filter-strength=75' -or $encodeArguments -contains 'webp:use-sharp-yuv=true') { throw 'Lossless mode passed lossy filter controls.' }

    $settings.WebpLossless = $false
    $settings.WebpQualityEnabled = $true
    $settings.WebpFileSizeEnabled = $true
    $settings.WebpQuality = 80
    $script:argumentHistory = @()
    $result = Invoke-WebpConversion -Settings $settings -InputPath $inputPath -Index 4
    if ($result.Quality -ne 49 -or $result.Bytes -ne 50000) { throw "Combined quality/size search selected quality $($result.Quality) at $($result.Bytes) bytes instead of quality 49 at 50000 bytes." }
    if (@($script:argumentHistory[-1] | Where-Object { $_ -like 'webp:target-size=*' }).Count -ne 0) { throw 'Combined mode incorrectly used native target-size instead of the app quality search.' }

    Write-Output 'WebP encoding tests passed.'
}
finally {
    if (Test-Path -LiteralPath $testDirectory) { Remove-Item -LiteralPath $testDirectory -Recurse -Force }
}
