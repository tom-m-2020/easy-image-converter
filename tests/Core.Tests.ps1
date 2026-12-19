Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot '..\src\EasyImageConverter.Core.ps1')

function Assert-Equal {
    param($Expected, $Actual, [string]$Message)
    if ($Expected -ne $Actual) { throw "$Message Expected $Expected, got $Actual." }
}

$square = Get-ResizePlan -SourceWidth 2000 -SourceHeight 2000 -TargetSizeMode 'Megapixels' -TargetMegapixels 1 -TargetWidth 1 -TargetHeight 1 -TargetLength 1 -DivisibleEnabled $false -DivisibleBy 8
Assert-Equal 1024 $square.Width 'Square width.'
Assert-Equal 1024 $square.Height 'Square height.'

$strict = Get-ResizePlan -SourceWidth 1920 -SourceHeight 1080 -TargetSizeMode 'Megapixels' -TargetMegapixels 1 -TargetWidth 1 -TargetHeight 1 -TargetLength 1 -DivisibleEnabled $false -DivisibleBy 8
Assert-Equal 1365 $strict.Width 'Ratio-preserving width.'
Assert-Equal 768 $strict.Height 'Ratio-preserving height.'

$coprime = Get-ResizePlan -SourceWidth 2058 -SourceHeight 1067 -TargetSizeMode 'Megapixels' -TargetMegapixels 1 -TargetWidth 1 -TargetHeight 1 -TargetLength 1 -DivisibleEnabled $false -DivisibleBy 8
Assert-Equal 1422 $coprime.Width 'Coprime-ratio width.'
Assert-Equal 737 $coprime.Height 'Coprime-ratio height.'
if ([math]::Abs(($coprime.Width * $coprime.Height) - 1048576) -gt 2048) { throw 'Coprime resize missed the target pixel count.' }

$rounded = Get-ResizePlan -SourceWidth 1920 -SourceHeight 1080 -TargetSizeMode 'Megapixels' -TargetMegapixels 1 -TargetWidth 1 -TargetHeight 1 -TargetLength 1 -DivisibleEnabled $true -DivisibleBy 8
Assert-Equal 1368 $rounded.Width 'Divisible width.'
Assert-Equal 768 $rounded.Height 'Divisible height.'
Assert-Equal 0 ($rounded.Width % 8) 'Width divisibility.'
Assert-Equal 0 ($rounded.Height % 8) 'Height divisibility.'

$fixed = Get-ResizePlan -SourceWidth 1920 -SourceHeight 1080 -TargetSizeMode 'Width x Height' -TargetMegapixels 1 -TargetWidth 800 -TargetHeight 600 -TargetLength 1 -DivisibleEnabled $false -DivisibleBy 8
Assert-Equal 800 $fixed.Width 'Fixed width.'
Assert-Equal 600 $fixed.Height 'Fixed height.'
$widthOnly = Get-ResizePlan -SourceWidth 1920 -SourceHeight 1080 -TargetSizeMode 'Width' -TargetMegapixels 1 -TargetWidth 1000 -TargetHeight 1 -TargetLength 1 -DivisibleEnabled $false -DivisibleBy 8
Assert-Equal 1000 $widthOnly.Width 'Width-only width.'
Assert-Equal 563 $widthOnly.Height 'Width-only derived height.'
$heightOnly = Get-ResizePlan -SourceWidth 1920 -SourceHeight 1080 -TargetSizeMode 'Height' -TargetMegapixels 1 -TargetWidth 1 -TargetHeight 500 -TargetLength 1 -DivisibleEnabled $false -DivisibleBy 8
Assert-Equal 889 $heightOnly.Width 'Height-only derived width.'
Assert-Equal 500 $heightOnly.Height 'Height-only height.'
$longest = Get-ResizePlan -SourceWidth 1920 -SourceHeight 1080 -TargetSizeMode 'Longest side' -TargetMegapixels 1 -TargetWidth 1 -TargetHeight 1 -TargetLength 1000 -DivisibleEnabled $false -DivisibleBy 8
Assert-Equal 1000 $longest.Width 'Longest-side width.'
Assert-Equal 563 $longest.Height 'Longest-side height.'
$shortest = Get-ResizePlan -SourceWidth 1920 -SourceHeight 1080 -TargetSizeMode 'Shortest side' -TargetMegapixels 1 -TargetWidth 1 -TargetHeight 1 -TargetLength 500 -DivisibleEnabled $false -DivisibleBy 8
Assert-Equal 889 $shortest.Width 'Shortest-side width.'
Assert-Equal 500 $shortest.Height 'Shortest-side height.'

$resizeArguments = [System.Collections.ArrayList]::new()
Add-ResizeArguments -Arguments $resizeArguments -AspectHandling 'Crop' -Width 800 -Height 600 -BackgroundColor 'white'
Assert-Equal '-resize,800x600^,-gravity,center,-extent,800x600' ($resizeArguments -join ',') 'Centered crop arguments.'
$resizeArguments = [System.Collections.ArrayList]::new()
Add-ResizeArguments -Arguments $resizeArguments -AspectHandling 'Pad' -Width 800 -Height 600 -BackgroundColor 'black'
Assert-Equal '-resize,800x600,-background,black,-gravity,center,-extent,800x600' ($resizeArguments -join ',') 'Pad arguments.'
Assert-Equal $false (Test-ResizeAllowed -SourceWidth 1600 -SourceHeight 900 -TargetWidth 1000 -TargetHeight 1000 -AspectHandling 'Crop' -ResizeCondition 'Reduce only') 'Crop cover scale honors Reduce only.'
Assert-Equal $true (Test-ResizeAllowed -SourceWidth 1600 -SourceHeight 900 -TargetWidth 1000 -TargetHeight 1000 -AspectHandling 'Pad' -ResizeCondition 'Reduce only') 'Pad fit scale honors Reduce only.'

$xmpPath = Join-Path ([System.IO.Path]::GetTempPath()) ("EasyImageConverter-test-" + [guid]::NewGuid().ToString('N') + '.xmp')
try {
    $unexpectedOutput = @(Add-CustomFieldsToXmp -OutputPath $xmpPath -Fields @{ prompt = 'test' })
    Assert-Equal 0 $unexpectedOutput.Count 'XMP helper pipeline output.'
    [xml]$xmp = Get-Content -LiteralPath $xmpPath -Raw
    Assert-Equal 'xmpmeta' $xmp.DocumentElement.LocalName 'XMP root element.'
}
finally {
    if (Test-Path -LiteralPath $xmpPath) { Remove-Item -LiteralPath $xmpPath -Force }
}

$nativeLog = [System.Collections.Generic.List[string]]::new()
Invoke-NativeTool -FilePath $env:ComSpec -Arguments @('/d', '/s', '/c', '(echo stdout)&(echo stderr 1>&2)') -Log { param($line) $nativeLog.Add($line) }
Assert-Equal 'stdout,stderr' (($nativeLog | Select-Object -Last 2 | ForEach-Object { $_.Trim() }) -join ',') 'Merged native CLI output.'
$captured = Invoke-NativeTool -FilePath $env:ComSpec -Arguments @('/d', '/s', '/c', 'echo captured') -CaptureOutput
Assert-Equal 'captured' $captured.Trim() 'Captured native CLI output.'

Write-Output 'Core tests passed.'
