Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot '..\src\EasyImageConverter.Core.ps1')

function Assert-Equal {
    param($Expected, $Actual, [string]$Message)
    if ($Expected -ne $Actual) { throw "$Message Expected $Expected, got $Actual." }
}

$square = Get-TargetDimensions -SourceWidth 2000 -SourceHeight 2000 -TargetPixels 1048576 -KeepRatio $true -DivisibleBy 8
Assert-Equal 1024 $square.Width 'Square width.'
Assert-Equal 1024 $square.Height 'Square height.'

$strict = Get-TargetDimensions -SourceWidth 1920 -SourceHeight 1080 -TargetPixels 1048576 -KeepRatio $true -DivisibleBy 8
Assert-Equal 1365 $strict.Width 'Ratio-preserving width.'
Assert-Equal 768 $strict.Height 'Ratio-preserving height.'

$coprime = Get-TargetDimensions -SourceWidth 2058 -SourceHeight 1067 -TargetPixels 1048576 -KeepRatio $true -DivisibleBy 8
Assert-Equal 1422 $coprime.Width 'Coprime-ratio width.'
Assert-Equal 737 $coprime.Height 'Coprime-ratio height.'
if ([math]::Abs(($coprime.Width * $coprime.Height) - 1048576) -gt 2048) { throw 'Coprime resize missed the target pixel count.' }

$rounded = Get-TargetDimensions -SourceWidth 1920 -SourceHeight 1080 -TargetPixels 1048576 -KeepRatio $false -DivisibleBy 8
Assert-Equal 1368 $rounded.Width 'Divisible width.'
Assert-Equal 768 $rounded.Height 'Divisible height.'
Assert-Equal 0 ($rounded.Width % 8) 'Width divisibility.'
Assert-Equal 0 ($rounded.Height % 8) 'Height divisibility.'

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
