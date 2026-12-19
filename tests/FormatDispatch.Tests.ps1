Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$projectRoot = Split-Path -Parent $PSScriptRoot
$testDirectory = Join-Path ([System.IO.Path]::GetTempPath()) ('EasyImageConverter-FormatDispatch-' + [guid]::NewGuid().ToString('N'))
[System.IO.Directory]::CreateDirectory($testDirectory) | Out-Null

try {
    $settingsPath = Join-Path $testDirectory 'settings.json'
    $resultPath = Join-Path $testDirectory 'result.json'
    $logPath = Join-Path $testDirectory 'conversion.log'
    @{
        InputPaths = @('unsupported.bmp')
        OutputFormat = 'Same'
    } | ConvertTo-Json | Set-Content -LiteralPath $settingsPath -Encoding UTF8

    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $projectRoot 'src\ConvertImage.ps1') `
        -SettingsPath $settingsPath -ResultPath $resultPath -LogPath $logPath

    $result = Get-Content -LiteralPath $resultPath -Raw | ConvertFrom-Json
    if (-not $result.Success) { throw 'The worker did not return a batch result.' }
    if (-not $result.Results.Failed) { throw 'Same as original accepted an unsupported BMP input.' }
    if ($result.Results.Error -notmatch 'Supported original formats are AVIF, JPEG, PNG, and WebP') { throw 'The unsupported-format error was not actionable.' }

    Write-Output 'Format dispatch tests passed.'
}
finally {
    if (Test-Path -LiteralPath $testDirectory) {
        Remove-Item -LiteralPath $testDirectory -Recurse -Force
    }
}
