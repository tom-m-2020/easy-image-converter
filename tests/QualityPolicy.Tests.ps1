Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot '..\src\EasyImageConverter.Core.ps1')

function Assert-Equal {
    param($Expected, $Actual, [string]$Message)
    if ($Expected -ne $Actual) { throw "$Message Expected $Expected, got $Actual." }
}

function Get-ImageDimensions { [pscustomobject]@{ Width = 100; Height = 100 } }
function Test-ImageHasProfile { return $false }
function Get-ImageTextProperty { return $null }
function Invoke-NativeTool {
    param([string]$FilePath, [string[]]$Arguments, [scriptblock]$Log, [switch]$CaptureOutput)

    $outputPath = $Arguments[-1]
    if ($FilePath -eq 'fake-avifenc') {
        $qualityIndex = [array]::IndexOf($Arguments, '--qcolor') + 1
        $testedQuality = [int]$Arguments[$qualityIndex]
        $script:testedQualities.Add($testedQuality)
        [System.IO.File]::WriteAllBytes($outputPath, [byte[]]::new(1000 + ($testedQuality * 100)))
    }
    elseif ($outputPath.EndsWith('.png')) {
        [System.IO.File]::WriteAllBytes($outputPath, [byte[]]::new(1))
    }
}

$testDirectory = Join-Path ([System.IO.Path]::GetTempPath()) ("EasyImageConverter-policy-test-" + [guid]::NewGuid().ToString('N'))
[System.IO.Directory]::CreateDirectory($testDirectory) | Out-Null
try {
    $inputPath = Join-Path $testDirectory 'input.png'
    [System.IO.File]::WriteAllBytes($inputPath, [byte[]]::new(1))
    $settings = @{
        OutputDirectory = $testDirectory; MagickPath = 'fake-magick'; AvifEncPath = 'fake-avifenc'
        TargetSizeMode = 'Width x Height'; TargetMegapixels = 1; TargetWidth = 100; TargetHeight = 100; TargetLength = 100
        AspectHandling = 'Stretch'; DivisibleEnabled = $false; DivisibleBy = 1; ResizeCondition = 'Always'; ResizeFilter = 'Lanczos'
        FilenameTemplate = '{Filename}_{Index}'; CollisionPolicy = 'Overwrite'
        QualityEnabled = $true; Quality = 60; QualitySearchStep = 5; MaximumBytesEnabled = $true; MaximumBytes = 8000
        Depth = '10'; Yuv = '420'; Codec = 'aom'; Speed = '0'; Jobs = 'all'; SharpYuv = $true
        RemoveAlpha = $true; BackgroundColor = 'white'
        PreserveIcc = $false; PreserveExif = $false; PreserveXmp = $false
        PreserveParameters = $false; PreservePrompt = $false; PreserveWorkflow = $false
    }

    $script:testedQualities = [System.Collections.Generic.List[int]]::new()
    $result = Invoke-AvifConversion -Settings $settings -InputPath $inputPath -Index 1
    Assert-Equal 60 $result.Quality 'Combined mode fitting quality.'
    Assert-Equal '60' (($script:testedQualities | ForEach-Object { [string]$_ }) -join ',') 'Combined mode fitting attempts.'

    $settings.MaximumBytes = 6500
    $script:testedQualities.Clear()
    $result = Invoke-AvifConversion -Settings $settings -InputPath $inputPath -Index 1
    Assert-Equal 55 $result.Quality 'Combined mode lowered quality.'
    Assert-Equal 60 $script:testedQualities[0] 'Combined mode first attempt.'
    Assert-Equal 55 $script:testedQualities[1] 'Combined mode first step.'
    if (@($script:testedQualities | Where-Object { $_ -ge 60 }).Count -ne 1) { throw 'Combined mode searched outside the lower-quality range.' }

    $settings.QualityEnabled = $false
    $script:testedQualities.Clear()
    $result = Invoke-AvifConversion -Settings $settings -InputPath $inputPath -Index 1
    Assert-Equal 55 $result.Quality 'Byte-only mode quality.'

    $settings.QualityEnabled = $true
    $settings.MaximumBytesEnabled = $false
    $script:testedQualities.Clear()
    $result = Invoke-AvifConversion -Settings $settings -InputPath $inputPath -Index 1
    Assert-Equal 60 $result.Quality 'Quality-only mode quality.'
    Assert-Equal 1 $script:testedQualities.Count 'Quality-only attempt count.'

    $settings.QualityEnabled = $false
    $script:testedQualities.Clear()
    try {
        Invoke-AvifConversion -Settings $settings -InputPath $inputPath -Index 1
        throw 'Both-disabled mode was not rejected.'
    }
    catch {
        if ($_.Exception.Message -notmatch 'cannot both be disabled') { throw }
    }

    $settings.QualityEnabled = $true
    $settings.MaximumBytesEnabled = $false
    $settings.TargetSizeMode = 'Megapixels'
    $settings.TargetMegapixels = 1
    $settings.ResizeCondition = 'Reduce only'
    $result = Invoke-AvifConversion -Settings $settings -InputPath $inputPath -Index 1
    Assert-Equal 100 $result.Width 'Reduce-only retained width.'
    Assert-Equal 100 $result.Height 'Reduce-only retained height.'

    $settings.ResizeCondition = 'Enlarge only'
    $result = Invoke-AvifConversion -Settings $settings -InputPath $inputPath -Index 1
    Assert-Equal 1024 $result.Width 'Enlarge-only width.'
    Assert-Equal 1024 $result.Height 'Enlarge-only height.'
}
finally {
    if (Test-Path -LiteralPath $testDirectory) { Remove-Item -LiteralPath $testDirectory -Recurse -Force }
}

Write-Output 'Quality policy tests passed.'
