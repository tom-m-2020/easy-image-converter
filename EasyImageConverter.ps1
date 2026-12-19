Set-StrictMode -Version Latest

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
. (Join-Path $PSScriptRoot 'src\EasyImageConverter.Core.ps1')

[System.Windows.Forms.Application]::EnableVisualStyles()

$form = [System.Windows.Forms.Form]::new()
$form.Text = 'Easy Image Converter'
$form.StartPosition = 'CenterScreen'
$form.ClientSize = [System.Drawing.Size]::new(980, 850)
$form.MinimumSize = [System.Drawing.Size]::new(820, 700)

$table = [System.Windows.Forms.TableLayoutPanel]::new()
$table.Dock = 'Fill'
$table.Padding = [System.Windows.Forms.Padding]::new(12)
$table.ColumnCount = 3
$table.RowCount = 19
$table.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Absolute, 150))
$table.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Percent, 100))
$table.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Absolute, 90))
for ($row = 0; $row -lt 18; $row++) {
    $table.RowStyles.Add([System.Windows.Forms.RowStyle]::new([System.Windows.Forms.SizeType]::AutoSize))
}
$table.RowStyles.Add([System.Windows.Forms.RowStyle]::new([System.Windows.Forms.SizeType]::Percent, 100))
$form.Controls.Add($table)

function Add-PathRow {
    param([int]$Row, [string]$Label, [string]$Filter, [string]$Mode)

    $labelControl = [System.Windows.Forms.Label]::new()
    $labelControl.Text = $Label
    $labelControl.Anchor = 'Left'
    $labelControl.AutoSize = $true

    $textBox = [System.Windows.Forms.TextBox]::new()
    $textBox.Dock = 'Fill'

    $button = [System.Windows.Forms.Button]::new()
    $button.Text = 'Browse...'
    $button.Dock = 'Fill'
    $button.Add_Click({
        if ($Mode -eq 'Folder') {
            $dialog = [System.Windows.Forms.FolderBrowserDialog]::new()
            if ($textBox.Text) { $dialog.SelectedPath = $textBox.Text }
        }
        else {
            $dialog = [System.Windows.Forms.OpenFileDialog]::new()
            $dialog.Filter = $Filter
            $dialog.Multiselect = ($Mode -eq 'OpenMulti')
        }
        if ($dialog.ShowDialog() -eq 'OK') {
            if ($Mode -eq 'Folder') {
                $textBox.Text = $dialog.SelectedPath
            }
            elseif ($Mode -eq 'OpenMulti') {
                $textBox.Tag = [string[]]$dialog.FileNames
                $textBox.Text = "$($textBox.Tag.Count) image(s) selected"
            }
            else {
                $textBox.Text = $dialog.FileName
            }
        }
        $dialog.Dispose()
    }.GetNewClosure())

    $table.Controls.Add($labelControl, 0, $Row)
    $table.Controls.Add($textBox, 1, $Row)
    $table.Controls.Add($button, 2, $Row)
    return $textBox
}

function Add-SettingRow {
    param([int]$Row, [string]$Label, [System.Windows.Forms.Control]$Control)
    $labelControl = [System.Windows.Forms.Label]::new()
    $labelControl.Text = $Label
    $labelControl.Anchor = 'Left'
    $labelControl.AutoSize = $true
    $Control.Dock = 'Fill'
    $table.Controls.Add($labelControl, 0, $Row)
    $table.Controls.Add($Control, 1, $Row)
    $table.SetColumnSpan($Control, 2)
}

$inputBox = Add-PathRow 0 'Input images' 'Images|*.png;*.jpg;*.jpeg;*.webp;*.tif;*.tiff;*.bmp;*.avif|All files|*.*' 'OpenMulti'
$inputBox.ReadOnly = $true
$inputBox.Tag = [string[]]@()
$outputBox = Add-PathRow 1 'Output folder' '' 'Folder'
$magickBox = Add-PathRow 2 'magick.exe' 'ImageMagick|magick.exe|Executable|*.exe' 'OpenSingle'
$avifEncBox = Add-PathRow 3 'avifenc.exe' 'avifenc|avifenc.exe|Executable|*.exe' 'OpenSingle'

$totalPixels = [System.Windows.Forms.NumericUpDown]::new()
$totalPixels.Minimum = 0
$totalPixels.Maximum = 100000
$totalPixels.DecimalPlaces = 2
$totalPixels.Increment = 0.05
$totalPixels.Value = 1.00
Add-SettingRow 4 'Target MP (1 MP = 1024²)' $totalPixels

$dimensionPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
$dimensionPanel.AutoSize = $true
$keepRatio = [System.Windows.Forms.CheckBox]::new()
$keepRatio.Text = 'Keep ratio'
$keepRatio.Checked = $true
$divisibleLabel = [System.Windows.Forms.Label]::new()
$divisibleLabel.Text = 'Divisible by:'
$divisibleLabel.AutoSize = $true
$divisibleLabel.Margin = [System.Windows.Forms.Padding]::new(18, 7, 2, 0)
$divisibleBy = [System.Windows.Forms.NumericUpDown]::new()
$divisibleBy.Minimum = 1
$divisibleBy.Maximum = 65536
$divisibleBy.Value = 8
$divisibleBy.Width = 80
$dimensionPanel.Controls.AddRange(@($keepRatio, $divisibleLabel, $divisibleBy))
Add-SettingRow 5 'Dimensions' $dimensionPanel

$resizeFilter = [System.Windows.Forms.ComboBox]::new()
$resizeFilter.DropDownStyle = 'DropDownList'
[void]$resizeFilter.Items.AddRange([object[]]@('Lanczos', 'Mitchell', 'Catrom', 'Triangle', 'Point', 'Box'))
$resizeFilter.SelectedItem = 'Lanczos'
$resizeCondition = [System.Windows.Forms.ComboBox]::new()
$resizeCondition.DropDownStyle = 'DropDownList'
[void]$resizeCondition.Items.AddRange([object[]]@('Always', 'Reduce only', 'Enlarge only'))
$resizeCondition.SelectedItem = 'Always'
Add-SettingRow 6 'Enlarge / Reduce' $resizeCondition
Add-SettingRow 7 'Scaling method' $resizeFilter

$quality = [System.Windows.Forms.NumericUpDown]::new()
$quality.Minimum = 0
$quality.Maximum = 100
$quality.Value = 60
$qualityPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
$qualityPanel.AutoSize = $true
$qualityEnabled = [System.Windows.Forms.CheckBox]::new()
$qualityEnabled.Text = 'Enabled'
$qualityEnabled.Checked = $true
$qualityStepLabel = [System.Windows.Forms.Label]::new()
$qualityStepLabel.Text = 'Search step:'
$qualityStepLabel.AutoSize = $true
$qualityStepLabel.Margin = [System.Windows.Forms.Padding]::new(16, 7, 2, 0)
$qualitySearchStep = [System.Windows.Forms.NumericUpDown]::new()
$qualitySearchStep.Minimum = 1
$qualitySearchStep.Maximum = 100
$qualitySearchStep.Value = 5
$qualitySearchStep.Width = 70
$qualityPanel.Controls.Add($qualityEnabled)
$qualityPanel.Controls.Add($quality)
$qualityPanel.Controls.Add($qualityStepLabel)
$qualityPanel.Controls.Add($qualitySearchStep)
Add-SettingRow 8 'Quality for color' $qualityPanel

$maximumBytes = [System.Windows.Forms.NumericUpDown]::new()
$maximumBytes.Minimum = 1
$maximumBytes.Maximum = 2000000000
$maximumBytes.Value = 100000
$maximumBytes.ThousandsSeparator = $true
$maximumBytesPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
$maximumBytesPanel.AutoSize = $true
$maximumBytesEnabled = [System.Windows.Forms.CheckBox]::new()
$maximumBytesEnabled.Text = 'Enabled'
$maximumBytesEnabled.Checked = $true
$maximumBytesPanel.Controls.Add($maximumBytesEnabled)
$maximumBytesPanel.Controls.Add($maximumBytes)
Add-SettingRow 9 'Maximum bytes' $maximumBytesPanel

$encodingPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
$encodingPanel.AutoSize = $true
$encodingPanel.WrapContents = $false
foreach ($item in @(
    @('Depth', @('8', '10', '12'), '10'),
    @('YUV', @('444', '422', '420', '400'), '420'),
    @('Codec', @('aom'), 'aom'),
    @('Speed', (0..10 | ForEach-Object { [string]$_ }), '0')
)) {
    $encodingPanel.Controls.Add([System.Windows.Forms.Label]@{ Text = $item[0]; AutoSize = $true; Margin = [System.Windows.Forms.Padding]::new(8, 8, 2, 0) })
    $combo = [System.Windows.Forms.ComboBox]::new()
    $combo.DropDownStyle = 'DropDownList'
    [void]$combo.Items.AddRange([object[]]$item[1])
    $combo.SelectedItem = $item[2]
    $combo.Width = 75
    $encodingPanel.Controls.Add($combo)
    switch ($item[0]) {
        'Depth' { $depthBox = $combo }
        'YUV' { $yuvBox = $combo }
        'Codec' { $codecBox = $combo }
        'Speed' { $speedBox = $combo }
    }
}
Add-SettingRow 10 'Encoding' $encodingPanel

$jobsBox = [System.Windows.Forms.TextBox]::new()
$jobsBox.Text = 'all'
Add-SettingRow 11 'Worker jobs' $jobsBox

$sharpYuv = [System.Windows.Forms.CheckBox]::new()
$sharpYuv.Text = 'Use SharpYUV for YUV 4:2:0'
$sharpYuv.Checked = $true
Add-SettingRow 12 'Chroma conversion' $sharpYuv

$alphaPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
$alphaPanel.AutoSize = $true
$removeAlpha = [System.Windows.Forms.CheckBox]::new()
$removeAlpha.Text = 'Remove alpha over background:'
$removeAlpha.Checked = $true
$backgroundBox = [System.Windows.Forms.TextBox]::new()
$backgroundBox.Text = 'white'
$backgroundBox.Width = 160
$alphaPanel.Controls.Add($removeAlpha)
$alphaPanel.Controls.Add($backgroundBox)
Add-SettingRow 13 'Alpha' $alphaPanel

$metadataPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
$metadataPanel.AutoSize = $true
$metadataPanel.WrapContents = $true
$metadataControls = @{}
foreach ($item in @(
    @('Icc', 'ICC', $true),
    @('Exif', 'EXIF', $true),
    @('Xmp', 'XMP', $true),
    @('Parameters', 'Parameters', $true),
    @('Prompt', 'Prompt', $true),
    @('Workflow', 'Workflow', $true)
)) {
    $checkBox = [System.Windows.Forms.CheckBox]::new()
    $checkBox.Text = $item[1]
    $checkBox.Checked = $item[2]
    $checkBox.AutoSize = $true
    $metadataPanel.Controls.Add($checkBox)
    $metadataControls[$item[0]] = $checkBox
}
Add-SettingRow 14 'Keep metadata' $metadataPanel

$outputPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
$outputPanel.AutoSize = $true
$templateLabel = [System.Windows.Forms.Label]@{ Text = 'Template:'; AutoSize = $true; Margin = [System.Windows.Forms.Padding]::new(0, 7, 2, 0) }
$templateBox = [System.Windows.Forms.TextBox]::new()
$templateBox.Text = '{Filename}'
$templateBox.Width = 300
$collisionLabel = [System.Windows.Forms.Label]@{ Text = 'If file exists:'; AutoSize = $true; Margin = [System.Windows.Forms.Padding]::new(16, 7, 2, 0) }
$collisionBox = [System.Windows.Forms.ComboBox]::new()
$collisionBox.DropDownStyle = 'DropDownList'
[void]$collisionBox.Items.AddRange([object[]]@('Add number', 'Skip', 'Overwrite'))
$collisionBox.SelectedItem = 'Add number'
$collisionBox.Width = 110
$outputPanel.Controls.AddRange(@($templateLabel, $templateBox, $collisionLabel, $collisionBox))
Add-SettingRow 15 'Output naming' $outputPanel

$buttonPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
$buttonPanel.FlowDirection = 'LeftToRight'
$buttonPanel.AutoSize = $true
$convertButton = [System.Windows.Forms.Button]::new()
$convertButton.Text = 'Convert'
$convertButton.AutoSize = $true
$openOutputButton = [System.Windows.Forms.Button]::new()
$openOutputButton.Text = 'Open output folder'
$openOutputButton.AutoSize = $true
$wrapLog = [System.Windows.Forms.CheckBox]::new()
$wrapLog.Text = 'Wrap log lines'
$wrapLog.AutoSize = $true
$wrapLog.Margin = [System.Windows.Forms.Padding]::new(16, 6, 0, 0)
$buttonPanel.Controls.Add($convertButton)
$buttonPanel.Controls.Add($openOutputButton)
$buttonPanel.Controls.Add($wrapLog)
Add-SettingRow 16 'Action' $buttonPanel

$statusLabel = [System.Windows.Forms.Label]::new()
$statusLabel.Text = 'Ready.'
$statusLabel.AutoSize = $true
Add-SettingRow 17 'Status' $statusLabel

$logBox = [System.Windows.Forms.TextBox]::new()
$logBox.Multiline = $true
$logBox.ReadOnly = $true
$logBox.ScrollBars = 'Both'
$logBox.WordWrap = $false
$logBox.Dock = 'Fill'
$table.Controls.Add($logBox, 0, 18)
$table.SetColumnSpan($logBox, 3)

$wrapLog.Add_CheckedChanged({
    $logBox.WordWrap = $wrapLog.Checked
    if ($wrapLog.Checked) {
        $logBox.ScrollBars = 'Vertical'
    }
    else {
        $logBox.ScrollBars = 'Both'
    }
})

foreach ($tool in @(@($magickBox, 'magick.exe'), @($avifEncBox, 'avifenc.exe'))) {
    $resolved = Get-Command $tool[1] -ErrorAction SilentlyContinue
    if ($resolved) { $tool[0].Text = $resolved.Source }
}

$inputBox.Add_TextChanged({
    if ($inputBox.Tag.Count -gt 0 -and -not $outputBox.Text) {
        $outputBox.Text = [System.IO.Path]::GetDirectoryName($inputBox.Tag[0])
    }
})

$keepRatio.Add_CheckedChanged({
    $divisibleLabel.Enabled = -not $keepRatio.Checked
    $divisibleBy.Enabled = -not $keepRatio.Checked
})
$divisibleLabel.Enabled = $false
$divisibleBy.Enabled = $false
$updateQualityControls = {
    $quality.Enabled = $qualityEnabled.Checked
    $maximumBytes.Enabled = $maximumBytesEnabled.Checked
    $searchEnabled = $qualityEnabled.Checked -and $maximumBytesEnabled.Checked
    $qualityStepLabel.Enabled = $searchEnabled
    $qualitySearchStep.Enabled = $searchEnabled
}
$qualityEnabled.Add_CheckedChanged($updateQualityControls)
$maximumBytesEnabled.Add_CheckedChanged($updateQualityControls)
& $updateQualityControls

$openOutputButton.Add_Click({
    if ($outputBox.Text -and (Test-Path -LiteralPath $outputBox.Text)) { Start-Process explorer.exe $outputBox.Text }
})

$workerState = @{
    Process = $null
    Directory = $null
    LogPath = $null
    ResultPath = $null
    LogLength = [int64]0
}

$workerTimer = [System.Windows.Forms.Timer]::new()
$workerTimer.Interval = 250
$workerTimer.Add_Tick({
    if ($workerState.LogPath -and (Test-Path -LiteralPath $workerState.LogPath)) {
        $stream = $null
        try {
            $stream = [System.IO.File]::Open($workerState.LogPath, 'Open', 'Read', 'ReadWrite')
            $availableBytes = $stream.Length - $workerState.LogLength
            if ($availableBytes -gt 0) {
                $stream.Position = $workerState.LogLength
                $buffer = [byte[]]::new([int]$availableBytes)
                $bytesRead = 0
                while ($bytesRead -lt $buffer.Length) {
                    $count = $stream.Read($buffer, $bytesRead, $buffer.Length - $bytesRead)
                    if ($count -eq 0) { break }
                    $bytesRead += $count
                }
                if ($bytesRead -gt 0) {
                    $logBox.AppendText([System.Text.Encoding]::UTF8.GetString($buffer, 0, $bytesRead))
                    $workerState.LogLength += $bytesRead
                }
            }
        }
        catch [System.IO.IOException] {
            # The next timer tick retries without advancing the log offset.
        }
        finally {
            if ($stream) { $stream.Dispose() }
        }
    }

    if ($workerState.Process -and $workerState.Process.HasExited) {
        $workerTimer.Stop()
        $convertButton.Enabled = $true
        try {
            if (-not (Test-Path -LiteralPath $workerState.ResultPath)) {
                throw "Conversion worker exited without writing a result (exit code $($workerState.Process.ExitCode))."
            }
            $result = Get-Content -LiteralPath $workerState.ResultPath -Raw | ConvertFrom-Json
            if (-not $result.Success) { throw [string]$result.Error }
            $completed = @($result.Results | Where-Object { -not $_.Skipped -and -not $_.Failed }).Count
            $skipped = @($result.Results | Where-Object { $_.Skipped }).Count
            $failed = @($result.Results | Where-Object { $_.Failed }).Count
            $statusLabel.Text = "Done: $completed converted, $skipped skipped, $failed failed."
            [System.Windows.Forms.MessageBox]::Show($statusLabel.Text, 'Conversion complete', 'OK', 'Information') | Out-Null
        }
        catch {
            $statusLabel.Text = 'Failed.'
            [System.Windows.Forms.MessageBox]::Show($_.Exception.Message, 'Conversion failed', 'OK', 'Error') | Out-Null
        }
        finally {
            $workerState.Process.Dispose()
            $workerState.Process = $null
            if ($workerState.Directory -and (Test-Path -LiteralPath $workerState.Directory)) {
                Remove-Item -LiteralPath $workerState.Directory -Recurse -Force
            }
            $workerState.Directory = $null
        }
    }
})

$convertButton.Add_Click({
    if ($workerState.Process -and -not $workerState.Process.HasExited) { return }
    $logBox.Clear()
    $statusLabel.Text = 'Converting...'
    $convertButton.Enabled = $false

    $settings = @{
        InputPaths = [string[]]$inputBox.Tag
        OutputDirectory = $outputBox.Text
        MagickPath = $magickBox.Text
        AvifEncPath = $avifEncBox.Text
        TargetMegapixels = [double]$totalPixels.Value
        KeepRatio = $keepRatio.Checked
        DivisibleBy = [int]$divisibleBy.Value
        ResizeCondition = [string]$resizeCondition.SelectedItem
        ResizeFilter = [string]$resizeFilter.SelectedItem
        FilenameTemplate = $templateBox.Text
        CollisionPolicy = [string]$collisionBox.SelectedItem
        QualityEnabled = $qualityEnabled.Checked
        Quality = [int]$quality.Value
        QualitySearchStep = [int]$qualitySearchStep.Value
        MaximumBytesEnabled = $maximumBytesEnabled.Checked
        MaximumBytes = [int64]$maximumBytes.Value
        Depth = [string]$depthBox.SelectedItem
        Yuv = [string]$yuvBox.SelectedItem
        Codec = [string]$codecBox.SelectedItem
        Speed = [string]$speedBox.SelectedItem
        Jobs = $jobsBox.Text
        SharpYuv = $sharpYuv.Checked
        RemoveAlpha = $removeAlpha.Checked
        BackgroundColor = $backgroundBox.Text
        PreserveIcc = $metadataControls.Icc.Checked
        PreserveExif = $metadataControls.Exif.Checked
        PreserveXmp = $metadataControls.Xmp.Checked
        PreserveParameters = $metadataControls.Parameters.Checked
        PreservePrompt = $metadataControls.Prompt.Checked
        PreserveWorkflow = $metadataControls.Workflow.Checked
    }
    try {
        if ($inputBox.Tag.Count -eq 0) { throw 'Select at least one input image.' }
        if (-not $outputBox.Text) { throw 'Select an output folder.' }
        if (-not $templateBox.Text.Trim()) { throw 'Enter a filename template.' }
        if (-not $qualityEnabled.Checked -and -not $maximumBytesEnabled.Checked) { throw 'Enable Quality for color, Maximum bytes, or both.' }
        $workerState.Directory = Join-Path ([System.IO.Path]::GetTempPath()) ("EasyImageConverter-GUI-" + [guid]::NewGuid().ToString('N'))
        [System.IO.Directory]::CreateDirectory($workerState.Directory) | Out-Null
        $settingsPath = Join-Path $workerState.Directory 'settings.json'
        $workerState.ResultPath = Join-Path $workerState.Directory 'result.json'
        $workerState.LogPath = Join-Path $workerState.Directory 'conversion.log'
        $workerState.LogLength = [int64]0
        $settings | ConvertTo-Json | Set-Content -LiteralPath $settingsPath -Encoding UTF8

        $workerScript = Join-Path $PSScriptRoot 'src\ConvertImage.ps1'
        $workerArguments = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $workerScript, '-SettingsPath', $settingsPath, '-ResultPath', $workerState.ResultPath, '-LogPath', $workerState.LogPath)
        $startInfo = [System.Diagnostics.ProcessStartInfo]::new()
        $startInfo.FileName = (Get-Command powershell.exe -ErrorAction Stop).Source
        $startInfo.Arguments = ($workerArguments | ForEach-Object { ConvertTo-NativeArgument $_ }) -join ' '
        $startInfo.UseShellExecute = $false
        $startInfo.CreateNoWindow = $true
        $workerState.Process = [System.Diagnostics.Process]::Start($startInfo)
        $workerTimer.Start()
    }
    catch {
        $convertButton.Enabled = $true
        $statusLabel.Text = 'Failed to start.'
        if ($workerState.Directory -and (Test-Path -LiteralPath $workerState.Directory)) {
            Remove-Item -LiteralPath $workerState.Directory -Recurse -Force
        }
        [System.Windows.Forms.MessageBox]::Show($_.Exception.Message, 'Conversion failed', 'OK', 'Error') | Out-Null
    }
})

[void]$form.ShowDialog()
