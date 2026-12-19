Set-StrictMode -Version Latest

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
. (Join-Path $PSScriptRoot 'src\EasyImageConverter.Core.ps1')

[System.Windows.Forms.Application]::EnableVisualStyles()

$appVersion = 'Development build'
$versionPath = Join-Path $PSScriptRoot 'app-version.json'
if (Test-Path -LiteralPath $versionPath) {
    try {
        $versionInfo = Get-Content -LiteralPath $versionPath -Raw | ConvertFrom-Json
        if ($versionInfo.version) { $appVersion = [string]$versionInfo.version }
    }
    catch {
        $appVersion = 'Unknown version'
    }
}

$settingsDirectory = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'EasyImageConverter'
$appSettingsPath = Join-Path $settingsDirectory 'settings.json'
$appSettings = @{
    MagickPath = ''
    AvifEncPath = ''
    Avif = @{
        QualityEnabled = $true
        Quality = 60
        QualitySearchStep = 5
        MaximumBytesEnabled = $true
        MaximumBytes = 100000
        Depth = '10'
        Yuv = '420'
        Codec = 'aom'
        Speed = '0'
        Jobs = 'all'
        SharpYuv = $true
    }
    Png = @{
        Interlaced = $false
        CompressionLevel = 9
        Filter = 'Adaptive'
    }
    Webp = @{
        QualityEnabled = $true
        Quality = 80
        Lossless = $false
        FileSizeEnabled = $false
        FileSizeKb = 100
        Method = 4
        FilterStrength = 60
        FilterSharpness = 0
        SharpYuv = $false
    }
    Jpeg = @{
        QualityMode = 'Explicit'
        Quality = 85
        Progressive = $false
        OptimizeCoding = $true
        DctMethod = 'Default'
        Subsampling = 'Automatic'
    }
}
if (Test-Path -LiteralPath $appSettingsPath) {
    try {
        $savedSettings = Get-Content -LiteralPath $appSettingsPath -Raw | ConvertFrom-Json
        if ($savedSettings.MagickPath) { $appSettings.MagickPath = [string]$savedSettings.MagickPath }
        if ($savedSettings.AvifEncPath) { $appSettings.AvifEncPath = [string]$savedSettings.AvifEncPath }
        if ($savedSettings.Avif) {
            foreach ($name in @('QualityEnabled', 'Quality', 'QualitySearchStep', 'MaximumBytesEnabled', 'MaximumBytes', 'Depth', 'Yuv', 'Codec', 'Speed', 'Jobs', 'SharpYuv')) {
                $property = $savedSettings.Avif.PSObject.Properties[$name]
                if ($null -ne $property) { $appSettings.Avif[$name] = $property.Value }
            }
        }
        if ($savedSettings.Png) {
            foreach ($name in @('Interlaced', 'CompressionLevel', 'Filter')) {
                $property = $savedSettings.Png.PSObject.Properties[$name]
                if ($null -ne $property) { $appSettings.Png[$name] = $property.Value }
            }
        }
        if ($savedSettings.PSObject.Properties['Webp'] -and $savedSettings.Webp) {
            foreach ($name in @('QualityEnabled', 'Quality', 'Lossless', 'FileSizeEnabled', 'FileSizeKb', 'Method', 'FilterStrength', 'FilterSharpness', 'SharpYuv')) {
                $property = $savedSettings.Webp.PSObject.Properties[$name]
                if ($null -ne $property) { $appSettings.Webp[$name] = $property.Value }
            }
        }
        if ($savedSettings.PSObject.Properties['Jpeg'] -and $savedSettings.Jpeg) {
            foreach ($name in @('QualityMode', 'Quality', 'Progressive', 'OptimizeCoding', 'DctMethod', 'Subsampling')) {
                $property = $savedSettings.Jpeg.PSObject.Properties[$name]
                if ($null -ne $property) { $appSettings.Jpeg[$name] = $property.Value }
            }
        }
    }
    catch {
        [System.Windows.Forms.MessageBox]::Show(
            "Could not read the saved settings file.`r`n`r`n$($_.Exception.Message)",
            'Settings warning', 'OK', 'Warning') | Out-Null
    }
}

function Save-AppSettings {
    param([hashtable]$Settings, [string]$SettingsPath)

    [System.IO.Directory]::CreateDirectory([System.IO.Path]::GetDirectoryName($SettingsPath)) | Out-Null
    [ordered]@{
        MagickPath = $Settings.MagickPath
        AvifEncPath = $Settings.AvifEncPath
        Avif = [ordered]@{
            QualityEnabled = [bool]$Settings.Avif.QualityEnabled
            Quality = [int]$Settings.Avif.Quality
            QualitySearchStep = [int]$Settings.Avif.QualitySearchStep
            MaximumBytesEnabled = [bool]$Settings.Avif.MaximumBytesEnabled
            MaximumBytes = [int64]$Settings.Avif.MaximumBytes
            Depth = [string]$Settings.Avif.Depth
            Yuv = [string]$Settings.Avif.Yuv
            Codec = [string]$Settings.Avif.Codec
            Speed = [string]$Settings.Avif.Speed
            Jobs = [string]$Settings.Avif.Jobs
            SharpYuv = [bool]$Settings.Avif.SharpYuv
        }
        Png = [ordered]@{
            Interlaced = [bool]$Settings.Png.Interlaced
            CompressionLevel = [int]$Settings.Png.CompressionLevel
            Filter = [string]$Settings.Png.Filter
        }
        Webp = [ordered]@{
            QualityEnabled = [bool]$Settings.Webp.QualityEnabled
            Quality = [int]$Settings.Webp.Quality
            Lossless = [bool]$Settings.Webp.Lossless
            FileSizeEnabled = [bool]$Settings.Webp.FileSizeEnabled
            FileSizeKb = [int64]$Settings.Webp.FileSizeKb
            Method = [int]$Settings.Webp.Method
            FilterStrength = [int]$Settings.Webp.FilterStrength
            FilterSharpness = [int]$Settings.Webp.FilterSharpness
            SharpYuv = [bool]$Settings.Webp.SharpYuv
        }
        Jpeg = [ordered]@{
            QualityMode = [string]$Settings.Jpeg.QualityMode
            Quality = [int]$Settings.Jpeg.Quality
            Progressive = [bool]$Settings.Jpeg.Progressive
            OptimizeCoding = [bool]$Settings.Jpeg.OptimizeCoding
            DctMethod = [string]$Settings.Jpeg.DctMethod
            Subsampling = [string]$Settings.Jpeg.Subsampling
        }
    } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $SettingsPath -Encoding UTF8
}
foreach ($tool in @(@('MagickPath', 'magick.exe'), @('AvifEncPath', 'avifenc.exe'))) {
    if (-not $appSettings[$tool[0]]) {
        $resolved = Get-Command $tool[1] -ErrorAction SilentlyContinue
        if ($resolved) { $appSettings[$tool[0]] = $resolved.Source }
    }
}

function Show-SettingsDialog {
    param([hashtable]$Settings, [string]$SettingsPath, [System.Windows.Forms.IWin32Window]$Owner)

    $settingsForm = [System.Windows.Forms.Form]::new()
    $settingsForm.Text = 'Settings'
    $settingsForm.StartPosition = 'CenterParent'
    $settingsForm.ClientSize = [System.Drawing.Size]::new(650, 155)
    $settingsForm.FormBorderStyle = 'FixedDialog'
    $settingsForm.MaximizeBox = $false
    $settingsForm.MinimizeBox = $false

    $settingsTable = [System.Windows.Forms.TableLayoutPanel]::new()
    $settingsTable.Dock = 'Fill'
    $settingsTable.Padding = [System.Windows.Forms.Padding]::new(12)
    $settingsTable.ColumnCount = 3
    $settingsTable.RowCount = 3
    $settingsTable.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Absolute, 95))
    $settingsTable.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Percent, 100))
    $settingsTable.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Absolute, 90))
    $settingsForm.Controls.Add($settingsTable)

    $pathBoxes = @{}
    foreach ($item in @(@(0, 'magick.exe', 'MagickPath'), @(1, 'avifenc.exe', 'AvifEncPath'))) {
        $label = [System.Windows.Forms.Label]::new()
        $label.Text = $item[1]
        $label.Anchor = 'Left'
        $label.AutoSize = $true
        $pathBox = [System.Windows.Forms.TextBox]::new()
        $pathBox.Text = $Settings[$item[2]]
        $pathBox.Dock = 'Fill'
        $browseButton = [System.Windows.Forms.Button]::new()
        $browseButton.Text = 'Browse...'
        $browseButton.Dock = 'Fill'
        $browseButton.Add_Click({
            $dialog = [System.Windows.Forms.OpenFileDialog]::new()
            $dialog.Filter = "Executable|$($item[1])|All executables|*.exe"
            if ($pathBox.Text) { $dialog.FileName = $pathBox.Text }
            if ($dialog.ShowDialog($settingsForm) -eq 'OK') { $pathBox.Text = $dialog.FileName }
            $dialog.Dispose()
        }.GetNewClosure())
        $settingsTable.Controls.Add($label, 0, $item[0])
        $settingsTable.Controls.Add($pathBox, 1, $item[0])
        $settingsTable.Controls.Add($browseButton, 2, $item[0])
        $pathBoxes[$item[2]] = $pathBox
    }

    $buttonPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
    $buttonPanel.FlowDirection = 'RightToLeft'
    $buttonPanel.Dock = 'Fill'
    $saveButton = [System.Windows.Forms.Button]::new()
    $saveButton.Text = 'Save'
    $saveButton.AutoSize = $true
    $cancelButton = [System.Windows.Forms.Button]::new()
    $cancelButton.Text = 'Cancel'
    $cancelButton.AutoSize = $true
    $cancelButton.DialogResult = 'Cancel'
    $buttonPanel.Controls.AddRange(@($cancelButton, $saveButton))
    $settingsTable.Controls.Add($buttonPanel, 0, 2)
    $settingsTable.SetColumnSpan($buttonPanel, 3)
    $settingsForm.AcceptButton = $saveButton
    $settingsForm.CancelButton = $cancelButton

    $saveButton.Add_Click({
        try {
            $newMagickPath = $pathBoxes.MagickPath.Text.Trim()
            $newAvifEncPath = $pathBoxes.AvifEncPath.Text.Trim()
            $newSettings = @{
                MagickPath = $newMagickPath
                AvifEncPath = $newAvifEncPath
                Avif = $Settings.Avif
                Png = $Settings.Png
                Webp = $Settings.Webp
                Jpeg = $Settings.Jpeg
            }
            Save-AppSettings $newSettings $SettingsPath
            $Settings.MagickPath = $newMagickPath
            $Settings.AvifEncPath = $newAvifEncPath
            $settingsForm.DialogResult = 'OK'
            $settingsForm.Close()
        }
        catch {
            [System.Windows.Forms.MessageBox]::Show(
                $settingsForm, $_.Exception.Message, 'Could not save settings', 'OK', 'Error') | Out-Null
        }
    }.GetNewClosure())

    [void]$settingsForm.ShowDialog($Owner)
    $settingsForm.Dispose()
}

function Show-AvifSettingsDialog {
    param([hashtable]$Settings, [string]$SettingsPath, [System.Windows.Forms.IWin32Window]$Owner)

    $avifForm = [System.Windows.Forms.Form]::new()
    $avifForm.Text = 'AVIF settings'
    $avifForm.StartPosition = 'CenterParent'
    $avifForm.ClientSize = [System.Drawing.Size]::new(720, 300)
    $avifForm.FormBorderStyle = 'FixedDialog'
    $avifForm.MaximizeBox = $false
    $avifForm.MinimizeBox = $false

    $avifTable = [System.Windows.Forms.TableLayoutPanel]::new()
    $avifTable.Dock = 'Fill'
    $avifTable.Padding = [System.Windows.Forms.Padding]::new(12)
    $avifTable.ColumnCount = 2
    $avifTable.RowCount = 7
    $avifTable.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Absolute, 145))
    $avifTable.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Percent, 100))
    for ($row = 0; $row -lt 6; $row++) {
        $avifTable.RowStyles.Add([System.Windows.Forms.RowStyle]::new([System.Windows.Forms.SizeType]::AutoSize))
    }
    $avifTable.RowStyles.Add([System.Windows.Forms.RowStyle]::new([System.Windows.Forms.SizeType]::Percent, 100))
    $avifForm.Controls.Add($avifTable)

    function Add-AvifRow {
        param([int]$Row, [string]$Label, [System.Windows.Forms.Control]$Control)
        $labelControl = [System.Windows.Forms.Label]::new()
        $labelControl.Text = $Label
        $labelControl.Anchor = 'Left'
        $labelControl.AutoSize = $true
        $Control.Dock = 'Fill'
        $avifTable.Controls.Add($labelControl, 0, $Row)
        $avifTable.Controls.Add($Control, 1, $Row)
    }

    $qualityPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
    $qualityPanel.AutoSize = $true
    $qualityEnabled = [System.Windows.Forms.CheckBox]::new()
    $qualityEnabled.Text = 'Enabled'
    $qualityEnabled.Checked = [bool]$Settings.Avif.QualityEnabled
    $quality = [System.Windows.Forms.NumericUpDown]::new()
    $quality.Minimum = 0
    $quality.Maximum = 100
    $quality.Value = [decimal]$Settings.Avif.Quality
    $quality.Width = 75
    $stepLabel = [System.Windows.Forms.Label]::new()
    $stepLabel.Text = 'Search step:'
    $stepLabel.AutoSize = $true
    $stepLabel.Margin = [System.Windows.Forms.Padding]::new(16, 7, 2, 0)
    $qualityStep = [System.Windows.Forms.NumericUpDown]::new()
    $qualityStep.Minimum = 1
    $qualityStep.Maximum = 100
    $qualityStep.Value = [decimal]$Settings.Avif.QualitySearchStep
    $qualityStep.Width = 70
    $qualityPanel.Controls.AddRange(@($qualityEnabled, $quality, $stepLabel, $qualityStep))
    Add-AvifRow 0 'Quality for color' $qualityPanel

    $maximumPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
    $maximumPanel.AutoSize = $true
    $maximumEnabled = [System.Windows.Forms.CheckBox]::new()
    $maximumEnabled.Text = 'Enabled'
    $maximumEnabled.Checked = [bool]$Settings.Avif.MaximumBytesEnabled
    $maximumBytes = [System.Windows.Forms.NumericUpDown]::new()
    $maximumBytes.Minimum = 1
    $maximumBytes.Maximum = 2000000000
    $maximumBytes.Value = [decimal]$Settings.Avif.MaximumBytes
    $maximumBytes.ThousandsSeparator = $true
    $maximumBytes.Width = 130
    $maximumPanel.Controls.AddRange(@($maximumEnabled, $maximumBytes))
    Add-AvifRow 1 'Maximum bytes' $maximumPanel

    $encodingPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
    $encodingPanel.AutoSize = $true
    $encodingPanel.WrapContents = $false
    foreach ($item in @(
        @('Depth', @('8', '10', '12'), [string]$Settings.Avif.Depth),
        @('YUV', @('444', '422', '420', '400'), [string]$Settings.Avif.Yuv),
        @('Codec', @('aom'), [string]$Settings.Avif.Codec),
        @('Speed', (0..10 | ForEach-Object { [string]$_ }), [string]$Settings.Avif.Speed)
    )) {
        $encodingPanel.Controls.Add([System.Windows.Forms.Label]@{ Text = $item[0]; AutoSize = $true; Margin = [System.Windows.Forms.Padding]::new(8, 8, 2, 0) })
        $combo = [System.Windows.Forms.ComboBox]::new()
        $combo.DropDownStyle = 'DropDownList'
        [void]$combo.Items.AddRange([object[]]$item[1])
        $combo.SelectedItem = $item[2]
        $combo.Width = 65
        $encodingPanel.Controls.Add($combo)
        switch ($item[0]) {
            'Depth' { $depthBox = $combo }
            'YUV' { $yuvBox = $combo }
            'Codec' { $codecBox = $combo }
            'Speed' { $speedBox = $combo }
        }
    }
    Add-AvifRow 2 'Encoding' $encodingPanel

    $jobsBox = [System.Windows.Forms.TextBox]::new()
    $jobsBox.Text = [string]$Settings.Avif.Jobs
    Add-AvifRow 3 'Worker jobs' $jobsBox

    $sharpYuv = [System.Windows.Forms.CheckBox]::new()
    $sharpYuv.Text = 'Use SharpYUV for YUV 4:2:0'
    $sharpYuv.Checked = [bool]$Settings.Avif.SharpYuv
    Add-AvifRow 4 'Chroma conversion' $sharpYuv

    $note = [System.Windows.Forms.Label]::new()
    $note.Text = 'These settings are used whenever AVIF is the resolved output format.'
    $note.AutoSize = $true
    Add-AvifRow 5 'Scope' $note

    $buttons = [System.Windows.Forms.FlowLayoutPanel]::new()
    $buttons.FlowDirection = 'RightToLeft'
    $buttons.Dock = 'Fill'
    $saveButton = [System.Windows.Forms.Button]::new()
    $saveButton.Text = 'Save'
    $saveButton.AutoSize = $true
    $cancelButton = [System.Windows.Forms.Button]::new()
    $cancelButton.Text = 'Cancel'
    $cancelButton.AutoSize = $true
    $cancelButton.DialogResult = 'Cancel'
    $buttons.Controls.AddRange(@($cancelButton, $saveButton))
    $avifTable.Controls.Add($buttons, 0, 6)
    $avifTable.SetColumnSpan($buttons, 2)
    $avifForm.AcceptButton = $saveButton
    $avifForm.CancelButton = $cancelButton

    $updateControls = {
        $quality.Enabled = $qualityEnabled.Checked
        $maximumBytes.Enabled = $maximumEnabled.Checked
        $stepEnabled = $qualityEnabled.Checked -and $maximumEnabled.Checked
        $stepLabel.Enabled = $stepEnabled
        $qualityStep.Enabled = $stepEnabled
        $sharpYuv.Enabled = ([string]$yuvBox.SelectedItem -eq '420')
    }
    $qualityEnabled.Add_CheckedChanged($updateControls)
    $maximumEnabled.Add_CheckedChanged($updateControls)
    $yuvBox.Add_SelectedIndexChanged($updateControls)
    & $updateControls

    $saveButton.Add_Click({
        try {
            if (-not $qualityEnabled.Checked -and -not $maximumEnabled.Checked) {
                throw 'Enable Quality for color, Maximum bytes, or both.'
            }
            if (-not $jobsBox.Text.Trim()) { throw 'Enter a Worker jobs value.' }
            $newAvif = @{
                QualityEnabled = $qualityEnabled.Checked
                Quality = [int]$quality.Value
                QualitySearchStep = [int]$qualityStep.Value
                MaximumBytesEnabled = $maximumEnabled.Checked
                MaximumBytes = [int64]$maximumBytes.Value
                Depth = [string]$depthBox.SelectedItem
                Yuv = [string]$yuvBox.SelectedItem
                Codec = [string]$codecBox.SelectedItem
                Speed = [string]$speedBox.SelectedItem
                Jobs = $jobsBox.Text.Trim()
                SharpYuv = $sharpYuv.Checked
            }
            $newSettings = @{
                MagickPath = $Settings.MagickPath
                AvifEncPath = $Settings.AvifEncPath
                Avif = $newAvif
                Png = $Settings.Png
                Webp = $Settings.Webp
                Jpeg = $Settings.Jpeg
            }
            Save-AppSettings $newSettings $SettingsPath
            $Settings.Avif = $newAvif
            $avifForm.DialogResult = 'OK'
            $avifForm.Close()
        }
        catch {
            [System.Windows.Forms.MessageBox]::Show(
                $avifForm, $_.Exception.Message, 'Could not save AVIF settings', 'OK', 'Error') | Out-Null
        }
    }.GetNewClosure())

    [void]$avifForm.ShowDialog($Owner)
    $avifForm.Dispose()
}

function Show-PngSettingsDialog {
    param([hashtable]$Settings, [string]$SettingsPath, [System.Windows.Forms.IWin32Window]$Owner)

    $pngForm = [System.Windows.Forms.Form]::new()
    $pngForm.Text = 'PNG settings'
    $pngForm.StartPosition = 'CenterParent'
    $pngForm.ClientSize = [System.Drawing.Size]::new(430, 180)
    $pngForm.FormBorderStyle = 'FixedDialog'
    $pngForm.MaximizeBox = $false
    $pngForm.MinimizeBox = $false

    $pngTable = [System.Windows.Forms.TableLayoutPanel]::new()
    $pngTable.Dock = 'Fill'
    $pngTable.Padding = [System.Windows.Forms.Padding]::new(12)
    $pngTable.ColumnCount = 2
    $pngTable.RowCount = 4
    $pngTable.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Absolute, 140))
    $pngTable.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Percent, 100))
    $pngForm.Controls.Add($pngTable)

    $interlaced = [System.Windows.Forms.CheckBox]::new()
    $interlaced.Text = 'Interlaced (Adam7)'
    $interlaced.Checked = [bool]$Settings.Png.Interlaced
    $compressionLevel = [System.Windows.Forms.NumericUpDown]::new()
    $compressionLevel.Minimum = 0
    $compressionLevel.Maximum = 9
    $compressionLevel.Value = [decimal]$Settings.Png.CompressionLevel
    $compressionLevel.Width = 70
    $filterBox = [System.Windows.Forms.ComboBox]::new()
    $filterBox.DropDownStyle = 'DropDownList'
    [void]$filterBox.Items.AddRange([object[]]@('Adaptive', 'None', 'Sub', 'Up', 'Average', 'Paeth'))
    $filterBox.SelectedItem = [string]$Settings.Png.Filter
    if ($filterBox.SelectedIndex -lt 0) { $filterBox.SelectedItem = 'Adaptive' }

    foreach ($item in @(
        @(0, 'Interlacing', $interlaced),
        @(1, 'Compression level', $compressionLevel),
        @(2, 'Filter', $filterBox)
    )) {
        $label = [System.Windows.Forms.Label]::new()
        $label.Text = $item[1]
        $label.Anchor = 'Left'
        $label.AutoSize = $true
        $item[2].Dock = 'Fill'
        $pngTable.Controls.Add($label, 0, $item[0])
        $pngTable.Controls.Add($item[2], 1, $item[0])
    }

    $buttons = [System.Windows.Forms.FlowLayoutPanel]::new()
    $buttons.FlowDirection = 'RightToLeft'
    $buttons.Dock = 'Fill'
    $saveButton = [System.Windows.Forms.Button]::new()
    $saveButton.Text = 'Save'
    $saveButton.AutoSize = $true
    $cancelButton = [System.Windows.Forms.Button]::new()
    $cancelButton.Text = 'Cancel'
    $cancelButton.AutoSize = $true
    $cancelButton.DialogResult = 'Cancel'
    $buttons.Controls.AddRange(@($cancelButton, $saveButton))
    $pngTable.Controls.Add($buttons, 0, 3)
    $pngTable.SetColumnSpan($buttons, 2)
    $pngForm.AcceptButton = $saveButton
    $pngForm.CancelButton = $cancelButton

    $saveButton.Add_Click({
        try {
            $newPng = @{
                Interlaced = $interlaced.Checked
                CompressionLevel = [int]$compressionLevel.Value
                Filter = [string]$filterBox.SelectedItem
            }
            $newSettings = @{
                MagickPath = $Settings.MagickPath
                AvifEncPath = $Settings.AvifEncPath
                Avif = $Settings.Avif
                Png = $newPng
                Webp = $Settings.Webp
                Jpeg = $Settings.Jpeg
            }
            Save-AppSettings $newSettings $SettingsPath
            $Settings.Png = $newPng
            $pngForm.DialogResult = 'OK'
            $pngForm.Close()
        }
        catch {
            [System.Windows.Forms.MessageBox]::Show(
                $pngForm, $_.Exception.Message, 'Could not save PNG settings', 'OK', 'Error') | Out-Null
        }
    }.GetNewClosure())

    [void]$pngForm.ShowDialog($Owner)
    $pngForm.Dispose()
}

function Show-WebpSettingsDialog {
    param([hashtable]$Settings, [string]$SettingsPath, [System.Windows.Forms.IWin32Window]$Owner)

    $webpForm = [System.Windows.Forms.Form]::new()
    $webpForm.Text = 'WebP settings'
    $webpForm.StartPosition = 'CenterParent'
    $webpForm.ClientSize = [System.Drawing.Size]::new(500, 310)
    $webpForm.FormBorderStyle = 'FixedDialog'
    $webpForm.MaximizeBox = $false
    $webpForm.MinimizeBox = $false

    $webpTable = [System.Windows.Forms.TableLayoutPanel]::new()
    $webpTable.Dock = 'Fill'
    $webpTable.Padding = [System.Windows.Forms.Padding]::new(12)
    $webpTable.ColumnCount = 2
    $webpTable.RowCount = 8
    $webpTable.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Absolute, 150))
    $webpTable.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Percent, 100))
    $webpForm.Controls.Add($webpTable)

    function Add-WebpRow {
        param([int]$Row, [string]$Label, [System.Windows.Forms.Control]$Control)
        $labelControl = [System.Windows.Forms.Label]::new()
        $labelControl.Text = $Label
        $labelControl.Anchor = 'Left'
        $labelControl.AutoSize = $true
        $Control.Dock = 'Fill'
        $webpTable.Controls.Add($labelControl, 0, $Row)
        $webpTable.Controls.Add($Control, 1, $Row)
    }

    $qualityPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
    $qualityPanel.AutoSize = $true
    $qualityEnabled = [System.Windows.Forms.CheckBox]::new()
    $qualityEnabled.Text = 'Enabled'
    $qualityEnabled.Checked = [bool]$Settings.Webp.QualityEnabled
    $quality = [System.Windows.Forms.NumericUpDown]::new()
    $quality.Minimum = 0
    $quality.Maximum = 100
    $quality.Value = [decimal]$Settings.Webp.Quality
    $quality.Width = 75
    $qualityPanel.Controls.AddRange(@($qualityEnabled, $quality))
    Add-WebpRow 0 'Quality' $qualityPanel

    $lossless = [System.Windows.Forms.CheckBox]::new()
    $lossless.Text = 'Use exact lossless encoding'
    $lossless.Checked = [bool]$Settings.Webp.Lossless
    Add-WebpRow 1 'Lossless' $lossless

    $fileSizePanel = [System.Windows.Forms.FlowLayoutPanel]::new()
    $fileSizePanel.AutoSize = $true
    $fileSizeEnabled = [System.Windows.Forms.CheckBox]::new()
    $fileSizeEnabled.Text = 'Enabled'
    $fileSizeEnabled.Checked = [bool]$Settings.Webp.FileSizeEnabled
    $fileSizeKb = [System.Windows.Forms.NumericUpDown]::new()
    $fileSizeKb.Minimum = 1
    $fileSizeKb.Maximum = 2000000
    $fileSizeKb.Value = [decimal]$Settings.Webp.FileSizeKb
    $fileSizeKb.ThousandsSeparator = $true
    $fileSizeKb.Width = 110
    $fileSizePanel.Controls.AddRange(@($fileSizeEnabled, $fileSizeKb))
    Add-WebpRow 2 'File size (kB)' $fileSizePanel

    $method = [System.Windows.Forms.NumericUpDown]::new()
    $method.Minimum = 0
    $method.Maximum = 6
    $method.Value = [decimal]$Settings.Webp.Method
    Add-WebpRow 3 'Compression method' $method

    $filterStrength = [System.Windows.Forms.NumericUpDown]::new()
    $filterStrength.Minimum = 0
    $filterStrength.Maximum = 100
    $filterStrength.Value = [decimal]$Settings.Webp.FilterStrength
    Add-WebpRow 4 'Filter strength' $filterStrength

    $filterSharpness = [System.Windows.Forms.NumericUpDown]::new()
    $filterSharpness.Minimum = 0
    $filterSharpness.Maximum = 7
    $filterSharpness.Value = [decimal]$Settings.Webp.FilterSharpness
    Add-WebpRow 5 'Filter sharpness' $filterSharpness

    $sharpYuv = [System.Windows.Forms.CheckBox]::new()
    $sharpYuv.Text = 'Use sharp RGB to YUV conversion'
    $sharpYuv.Checked = [bool]$Settings.Webp.SharpYuv
    Add-WebpRow 6 'Chroma conversion' $sharpYuv

    $buttons = [System.Windows.Forms.FlowLayoutPanel]::new()
    $buttons.FlowDirection = 'RightToLeft'
    $buttons.Dock = 'Fill'
    $saveButton = [System.Windows.Forms.Button]::new()
    $saveButton.Text = 'Save'
    $saveButton.AutoSize = $true
    $cancelButton = [System.Windows.Forms.Button]::new()
    $cancelButton.Text = 'Cancel'
    $cancelButton.AutoSize = $true
    $cancelButton.DialogResult = 'Cancel'
    $buttons.Controls.AddRange(@($cancelButton, $saveButton))
    $webpTable.Controls.Add($buttons, 0, 7)
    $webpTable.SetColumnSpan($buttons, 2)
    $webpForm.AcceptButton = $saveButton
    $webpForm.CancelButton = $cancelButton

    $updateControls = {
        $qualityEnabled.Enabled = -not $lossless.Checked
        $quality.Enabled = -not $lossless.Checked -and $qualityEnabled.Checked
        $fileSizeEnabled.Enabled = -not $lossless.Checked
        $fileSizeKb.Enabled = -not $lossless.Checked -and $fileSizeEnabled.Checked
        $filterStrength.Enabled = -not $lossless.Checked
        $filterSharpness.Enabled = -not $lossless.Checked
        $sharpYuv.Enabled = -not $lossless.Checked
    }
    $qualityEnabled.Add_CheckedChanged($updateControls)
    $fileSizeEnabled.Add_CheckedChanged($updateControls)
    $lossless.Add_CheckedChanged($updateControls)
    & $updateControls

    $saveButton.Add_Click({
        try {
            if (-not $lossless.Checked -and -not $qualityEnabled.Checked -and -not $fileSizeEnabled.Checked) {
                throw 'Enable Quality, File size, or Lossless.'
            }
            $newWebp = @{
                QualityEnabled = $qualityEnabled.Checked
                Quality = [int]$quality.Value
                Lossless = $lossless.Checked
                FileSizeEnabled = $(if ($lossless.Checked) { $false } else { $fileSizeEnabled.Checked })
                FileSizeKb = [int64]$fileSizeKb.Value
                Method = [int]$method.Value
                FilterStrength = [int]$filterStrength.Value
                FilterSharpness = [int]$filterSharpness.Value
                SharpYuv = $sharpYuv.Checked
            }
            $newSettings = @{
                MagickPath = $Settings.MagickPath
                AvifEncPath = $Settings.AvifEncPath
                Avif = $Settings.Avif
                Png = $Settings.Png
                Webp = $newWebp
                Jpeg = $Settings.Jpeg
            }
            Save-AppSettings $newSettings $SettingsPath
            $Settings.Webp = $newWebp
            $webpForm.DialogResult = 'OK'
            $webpForm.Close()
        }
        catch {
            [System.Windows.Forms.MessageBox]::Show(
                $webpForm, $_.Exception.Message, 'Could not save WebP settings', 'OK', 'Error') | Out-Null
        }
    }.GetNewClosure())

    [void]$webpForm.ShowDialog($Owner)
    $webpForm.Dispose()
}

function Show-JpegSettingsDialog {
    param([hashtable]$Settings, [string]$SettingsPath, [System.Windows.Forms.IWin32Window]$Owner)

    $jpegForm = [System.Windows.Forms.Form]::new()
    $jpegForm.Text = 'JPEG settings'
    $jpegForm.StartPosition = 'CenterParent'
    $jpegForm.ClientSize = [System.Drawing.Size]::new(470, 285)
    $jpegForm.FormBorderStyle = 'FixedDialog'
    $jpegForm.MaximizeBox = $false
    $jpegForm.MinimizeBox = $false

    $jpegTable = [System.Windows.Forms.TableLayoutPanel]::new()
    $jpegTable.Dock = 'Fill'
    $jpegTable.Padding = [System.Windows.Forms.Padding]::new(12)
    $jpegTable.ColumnCount = 2
    $jpegTable.RowCount = 7
    $jpegTable.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Absolute, 160))
    $jpegTable.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Percent, 100))
    $jpegForm.Controls.Add($jpegTable)

    $qualityPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
    $qualityPanel.AutoSize = $true
    $qualityMode = [System.Windows.Forms.ComboBox]::new()
    $qualityMode.DropDownStyle = 'DropDownList'
    [void]$qualityMode.Items.AddRange([object[]]@('Explicit', 'Estimated when possible'))
    $qualityMode.SelectedItem = [string]$Settings.Jpeg.QualityMode
    if ($qualityMode.SelectedIndex -lt 0) { $qualityMode.SelectedItem = 'Explicit' }
    $qualityMode.Width = 175
    $quality = [System.Windows.Forms.NumericUpDown]::new()
    $quality.Minimum = 1
    $quality.Maximum = 100
    $quality.Value = [decimal]$Settings.Jpeg.Quality
    $quality.Width = 70
    $qualityPanel.Controls.AddRange(@($qualityMode, $quality))

    $progressive = [System.Windows.Forms.CheckBox]::new()
    $progressive.Text = 'Progressive JPEG'
    $progressive.Checked = [bool]$Settings.Jpeg.Progressive
    $optimizeCoding = [System.Windows.Forms.CheckBox]::new()
    $optimizeCoding.Text = 'Optimize Huffman tables'
    $optimizeCoding.Checked = [bool]$Settings.Jpeg.OptimizeCoding

    $dctMethod = [System.Windows.Forms.ComboBox]::new()
    $dctMethod.DropDownStyle = 'DropDownList'
    [void]$dctMethod.Items.AddRange([object[]]@('Default', 'Fastest', 'Float', 'IFast', 'ISlow'))
    $dctMethod.SelectedItem = [string]$Settings.Jpeg.DctMethod
    if ($dctMethod.SelectedIndex -lt 0) { $dctMethod.SelectedItem = 'Default' }

    $subsampling = [System.Windows.Forms.ComboBox]::new()
    $subsampling.DropDownStyle = 'DropDownList'
    [void]$subsampling.Items.AddRange([object[]]@('Automatic', '4:4:4', '4:2:2', '4:2:0'))
    $subsampling.SelectedItem = [string]$Settings.Jpeg.Subsampling
    if ($subsampling.SelectedIndex -lt 0) { $subsampling.SelectedItem = 'Automatic' }

    foreach ($item in @(
        @(0, 'Quality', $qualityPanel),
        @(1, 'Encoding', $progressive),
        @(2, 'Huffman coding', $optimizeCoding),
        @(3, 'DCT method', $dctMethod),
        @(4, 'Subsampling', $subsampling)
    )) {
        $label = [System.Windows.Forms.Label]::new()
        $label.Text = $item[1]
        $label.Anchor = 'Left'
        $label.AutoSize = $true
        $item[2].Dock = 'Fill'
        $jpegTable.Controls.Add($label, 0, $item[0])
        $jpegTable.Controls.Add($item[2], 1, $item[0])
    }

    $buttons = [System.Windows.Forms.FlowLayoutPanel]::new()
    $buttons.FlowDirection = 'RightToLeft'
    $buttons.Dock = 'Fill'
    $saveButton = [System.Windows.Forms.Button]::new()
    $saveButton.Text = 'Save'
    $saveButton.AutoSize = $true
    $cancelButton = [System.Windows.Forms.Button]::new()
    $cancelButton.Text = 'Cancel'
    $cancelButton.AutoSize = $true
    $cancelButton.DialogResult = 'Cancel'
    $buttons.Controls.AddRange(@($cancelButton, $saveButton))
    $jpegTable.Controls.Add($buttons, 0, 6)
    $jpegTable.SetColumnSpan($buttons, 2)
    $jpegForm.AcceptButton = $saveButton
    $jpegForm.CancelButton = $cancelButton

    $updateQuality = { $quality.Enabled = ([string]$qualityMode.SelectedItem -eq 'Explicit') }
    $qualityMode.Add_SelectedIndexChanged($updateQuality)
    & $updateQuality

    $saveButton.Add_Click({
        try {
            $newJpeg = @{
                QualityMode = [string]$qualityMode.SelectedItem
                Quality = [int]$quality.Value
                Progressive = $progressive.Checked
                OptimizeCoding = $optimizeCoding.Checked
                DctMethod = [string]$dctMethod.SelectedItem
                Subsampling = [string]$subsampling.SelectedItem
            }
            $newSettings = @{
                MagickPath = $Settings.MagickPath
                AvifEncPath = $Settings.AvifEncPath
                Avif = $Settings.Avif
                Png = $Settings.Png
                Webp = $Settings.Webp
                Jpeg = $newJpeg
            }
            Save-AppSettings $newSettings $SettingsPath
            $Settings.Jpeg = $newJpeg
            $jpegForm.DialogResult = 'OK'
            $jpegForm.Close()
        }
        catch {
            [System.Windows.Forms.MessageBox]::Show(
                $jpegForm, $_.Exception.Message, 'Could not save JPEG settings', 'OK', 'Error') | Out-Null
        }
    }.GetNewClosure())

    [void]$jpegForm.ShowDialog($Owner)
    $jpegForm.Dispose()
}

$form = [System.Windows.Forms.Form]::new()
$form.Text = 'Easy Image Converter'
$form.StartPosition = 'CenterScreen'
$form.ClientSize = [System.Drawing.Size]::new(980, 850)
$form.MinimumSize = [System.Drawing.Size]::new(820, 700)

$table = [System.Windows.Forms.TableLayoutPanel]::new()
$table.Dock = 'Fill'
$table.Padding = [System.Windows.Forms.Padding]::new(12)
$table.ColumnCount = 3
$table.RowCount = 13
$table.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Absolute, 150))
$table.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Percent, 100))
$table.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Absolute, 90))
for ($row = 0; $row -lt 12; $row++) {
    $table.RowStyles.Add([System.Windows.Forms.RowStyle]::new([System.Windows.Forms.SizeType]::AutoSize))
}
$table.RowStyles.Add([System.Windows.Forms.RowStyle]::new([System.Windows.Forms.SizeType]::Percent, 100))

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

$targetPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
$targetPanel.AutoSize = $true
$targetPanel.WrapContents = $false
$targetSizeMode = [System.Windows.Forms.ComboBox]::new()
$targetSizeMode.DropDownStyle = 'DropDownList'
[void]$targetSizeMode.Items.AddRange([object[]]@('Megapixels', 'Width x Height', 'Width', 'Height', 'Longest side', 'Shortest side'))
$targetSizeMode.SelectedItem = 'Megapixels'
$targetSizeMode.Width = 125
$targetMegapixels = [System.Windows.Forms.NumericUpDown]::new()
$targetMegapixels.Minimum = 0.01
$targetMegapixels.Maximum = 100000
$targetMegapixels.DecimalPlaces = 2
$targetMegapixels.Increment = 0.05
$targetMegapixels.Value = 1.00
$targetMegapixels.Width = 100
$targetWidthLabel = [System.Windows.Forms.Label]@{ Text = 'Width:'; AutoSize = $true; Margin = [System.Windows.Forms.Padding]::new(8, 7, 2, 0) }
$targetWidth = [System.Windows.Forms.NumericUpDown]::new()
$targetWidth.Minimum = 1
$targetWidth.Maximum = 1000000
$targetWidth.Value = 1024
$targetWidth.Width = 100
$targetHeightLabel = [System.Windows.Forms.Label]@{ Text = 'Height:'; AutoSize = $true; Margin = [System.Windows.Forms.Padding]::new(8, 7, 2, 0) }
$targetHeight = [System.Windows.Forms.NumericUpDown]::new()
$targetHeight.Minimum = 1
$targetHeight.Maximum = 1000000
$targetHeight.Value = 1024
$targetHeight.Width = 100
$targetLength = [System.Windows.Forms.NumericUpDown]::new()
$targetLength.Minimum = 1
$targetLength.Maximum = 1000000
$targetLength.Value = 1024
$targetLength.Width = 100
$targetPanel.Controls.AddRange(@($targetSizeMode, $targetMegapixels, $targetWidthLabel, $targetWidth, $targetHeightLabel, $targetHeight, $targetLength))
Add-SettingRow 2 'Target size' $targetPanel

$dimensionPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
$dimensionPanel.AutoSize = $true
$dimensionPanel.WrapContents = $false
$aspectHandling = [System.Windows.Forms.ComboBox]::new()
$aspectHandling.DropDownStyle = 'DropDownList'
[void]$aspectHandling.Items.AddRange([object[]]@('Stretch', 'Crop', 'Pad'))
$aspectHandling.SelectedItem = 'Pad'
$aspectHandling.Width = 90
$lockTargetRatio = [System.Windows.Forms.CheckBox]::new()
$lockTargetRatio.Text = 'Lock width/height ratio'
$lockTargetRatio.AutoSize = $true
$lockTargetRatio.Margin = [System.Windows.Forms.Padding]::new(16, 5, 0, 0)
$divisibleEnabled = [System.Windows.Forms.CheckBox]::new()
$divisibleEnabled.Text = 'Divisible by:'
$divisibleEnabled.AutoSize = $true
$divisibleEnabled.Margin = [System.Windows.Forms.Padding]::new(16, 5, 0, 0)
$divisibleBy = [System.Windows.Forms.NumericUpDown]::new()
$divisibleBy.Minimum = 1
$divisibleBy.Maximum = 65536
$divisibleBy.Value = 8
$divisibleBy.Width = 80
$dimensionPanel.Controls.AddRange(@($aspectHandling, $lockTargetRatio, $divisibleEnabled, $divisibleBy))
Add-SettingRow 3 'Aspect handling' $dimensionPanel

$resizeFilter = [System.Windows.Forms.ComboBox]::new()
$resizeFilter.DropDownStyle = 'DropDownList'
[void]$resizeFilter.Items.AddRange([object[]]@('Lanczos', 'Mitchell', 'Catrom', 'Triangle', 'Point', 'Box'))
$resizeFilter.SelectedItem = 'Lanczos'
$resizeCondition = [System.Windows.Forms.ComboBox]::new()
$resizeCondition.DropDownStyle = 'DropDownList'
[void]$resizeCondition.Items.AddRange([object[]]@('Always', 'Reduce only', 'Enlarge only'))
$resizeCondition.SelectedItem = 'Always'
Add-SettingRow 4 'Enlarge / Reduce' $resizeCondition
Add-SettingRow 5 'Scaling method' $resizeFilter

$alphaPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
$alphaPanel.AutoSize = $true
$removeAlpha = [System.Windows.Forms.CheckBox]::new()
$removeAlpha.Text = 'Remove alpha'
$removeAlpha.AutoSize = $true
$removeAlpha.Checked = $true
$backgroundLabel = [System.Windows.Forms.Label]@{ Text = 'Background / pad color:'; AutoSize = $true; Margin = [System.Windows.Forms.Padding]::new(16, 7, 2, 0) }
$backgroundBox = [System.Windows.Forms.TextBox]::new()
$backgroundBox.Text = 'white'
$backgroundBox.Width = 160
$alphaPanel.Controls.AddRange(@($removeAlpha, $backgroundLabel, $backgroundBox))
Add-SettingRow 6 'Alpha' $alphaPanel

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
Add-SettingRow 7 'Keep metadata' $metadataPanel

$formatPanel = [System.Windows.Forms.FlowLayoutPanel]::new()
$formatPanel.AutoSize = $true
$formatPanel.WrapContents = $false
$formatBox = [System.Windows.Forms.ComboBox]::new()
$formatBox.DropDownStyle = 'DropDownList'
[void]$formatBox.Items.AddRange([object[]]@('Same as original', 'AVIF - AVIF', 'JPEG - JPEG / JFIF', 'PNG - Portable Network Graphics', 'WEBP - WebP'))
$formatBox.SelectedItem = 'AVIF - AVIF'
$formatBox.Width = 260
$formatSettingsButton = [System.Windows.Forms.Button]::new()
$formatSettingsButton.Text = 'Settings...'
$formatSettingsButton.AutoSize = $true
$formatPanel.Controls.AddRange(@($formatBox, $formatSettingsButton))
Add-SettingRow 8 'Format' $formatPanel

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
Add-SettingRow 9 'Output naming' $outputPanel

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
Add-SettingRow 10 'Action' $buttonPanel

$statusLabel = [System.Windows.Forms.Label]::new()
$statusLabel.Text = 'Ready.'
$statusLabel.AutoSize = $true
Add-SettingRow 11 'Status' $statusLabel

$logBox = [System.Windows.Forms.TextBox]::new()
$logBox.Multiline = $true
$logBox.ReadOnly = $true
$logBox.ScrollBars = 'Both'
$logBox.WordWrap = $false
$logBox.Dock = 'Fill'
$table.Controls.Add($logBox, 0, 12)
$table.SetColumnSpan($logBox, 3)

$menuStrip = [System.Windows.Forms.MenuStrip]::new()
$fileMenu = [System.Windows.Forms.ToolStripMenuItem]::new('&File')
$selectImagesMenuItem = [System.Windows.Forms.ToolStripMenuItem]::new('Select images...')
$exitMenuItem = [System.Windows.Forms.ToolStripMenuItem]::new('E&xit')
[void]$fileMenu.DropDownItems.Add($selectImagesMenuItem)
[void]$fileMenu.DropDownItems.Add([System.Windows.Forms.ToolStripSeparator]::new())
[void]$fileMenu.DropDownItems.Add($exitMenuItem)

$toolsMenu = [System.Windows.Forms.ToolStripMenuItem]::new('&Tools')
$settingsMenuItem = [System.Windows.Forms.ToolStripMenuItem]::new('&Settings...')
[void]$toolsMenu.DropDownItems.Add($settingsMenuItem)

$helpMenu = [System.Windows.Forms.ToolStripMenuItem]::new('&Help')
$aboutMenuItem = [System.Windows.Forms.ToolStripMenuItem]::new('&About')
[void]$helpMenu.DropDownItems.Add($aboutMenuItem)

[void]$menuStrip.Items.AddRange([System.Windows.Forms.ToolStripItem[]]@($fileMenu, $toolsMenu, $helpMenu))
$form.MainMenuStrip = $menuStrip
$rootLayout = [System.Windows.Forms.TableLayoutPanel]::new()
$rootLayout.Dock = 'Fill'
$rootLayout.ColumnCount = 1
$rootLayout.RowCount = 2
$rootLayout.ColumnStyles.Add([System.Windows.Forms.ColumnStyle]::new([System.Windows.Forms.SizeType]::Percent, 100))
$rootLayout.RowStyles.Add([System.Windows.Forms.RowStyle]::new([System.Windows.Forms.SizeType]::AutoSize))
$rootLayout.RowStyles.Add([System.Windows.Forms.RowStyle]::new([System.Windows.Forms.SizeType]::Percent, 100))
$menuStrip.Dock = 'Fill'
$rootLayout.Controls.Add($menuStrip, 0, 0)
$rootLayout.Controls.Add($table, 0, 1)
$form.Controls.Add($rootLayout)

$selectImagesButton = $table.GetControlFromPosition(2, 0)
$selectImagesMenuItem.Add_Click({ $selectImagesButton.PerformClick() })
$exitMenuItem.Add_Click({ $form.Close() })
$settingsMenuItem.Add_Click({ Show-SettingsDialog $appSettings $appSettingsPath $form })
$aboutMenuItem.Add_Click({
    [System.Windows.Forms.MessageBox]::Show(
        $form,
        "Easy Image Converter`r`nVersion $appVersion",
        'About Easy Image Converter',
        'OK',
        'Information') | Out-Null
})

$wrapLog.Add_CheckedChanged({
    $logBox.WordWrap = $wrapLog.Checked
    if ($wrapLog.Checked) {
        $logBox.ScrollBars = 'Vertical'
    }
    else {
        $logBox.ScrollBars = 'Both'
    }
})

$targetState = @{ Updating = $false; Ratio = 1.0; InitializedPath = '' }
$initializeTargetDimensions = {
    if ([string]$targetSizeMode.SelectedItem -ne 'Width x Height' -or $inputBox.Tag.Count -eq 0) { return }
    $sourcePath = [string]$inputBox.Tag[0]
    if ($targetState.InitializedPath -eq $sourcePath) { return }
    if (-not $appSettings.MagickPath -or -not (Test-Path -LiteralPath $appSettings.MagickPath -PathType Leaf)) { return }
    try {
        $sourceDimensions = Get-ImageDimensions -MagickPath $appSettings.MagickPath -InputPath $sourcePath -Log { param($Message) }
        $targetState.Updating = $true
        $targetWidth.Value = [decimal][math]::Min([int]$targetWidth.Maximum, $sourceDimensions.Width)
        $targetHeight.Value = [decimal][math]::Min([int]$targetHeight.Maximum, $sourceDimensions.Height)
        $targetState.Ratio = $targetWidth.Value / [double]$targetHeight.Value
        $targetState.InitializedPath = $sourcePath
    }
    catch {
        $statusLabel.Text = "Could not initialize target dimensions: $($_.Exception.Message)"
    }
    finally { $targetState.Updating = $false }
}

$updateTargetControls = {
    $mode = [string]$targetSizeMode.SelectedItem
    $targetMegapixels.Visible = ($mode -eq 'Megapixels')
    $targetWidthLabel.Visible = ($mode -eq 'Width x Height' -or $mode -eq 'Width')
    $targetWidth.Visible = $targetWidthLabel.Visible
    $targetHeightLabel.Visible = ($mode -eq 'Width x Height' -or $mode -eq 'Height')
    $targetHeight.Visible = $targetHeightLabel.Visible
    $targetLength.Visible = ($mode -eq 'Longest side' -or $mode -eq 'Shortest side')
    $lockTargetRatio.Enabled = ($mode -eq 'Width x Height')
    if ($mode -eq 'Width x Height') { & $initializeTargetDimensions }
}
$targetSizeMode.Add_SelectedIndexChanged($updateTargetControls)
$lockTargetRatio.Add_CheckedChanged({
    if ($lockTargetRatio.Checked) { $targetState.Ratio = $targetWidth.Value / [double]$targetHeight.Value }
})
$targetWidth.Add_ValueChanged({
    if ($targetState.Updating -or -not $lockTargetRatio.Checked -or [string]$targetSizeMode.SelectedItem -ne 'Width x Height') { return }
    $targetState.Updating = $true
    try {
        $newHeight = [math]::Max(1, [math]::Round($targetWidth.Value / $targetState.Ratio))
        $targetHeight.Value = [decimal][math]::Min([int]$targetHeight.Maximum, $newHeight)
    }
    finally { $targetState.Updating = $false }
})
$targetHeight.Add_ValueChanged({
    if ($targetState.Updating -or -not $lockTargetRatio.Checked -or [string]$targetSizeMode.SelectedItem -ne 'Width x Height') { return }
    $targetState.Updating = $true
    try {
        $newWidth = [math]::Max(1, [math]::Round($targetHeight.Value * $targetState.Ratio))
        $targetWidth.Value = [decimal][math]::Min([int]$targetWidth.Maximum, $newWidth)
    }
    finally { $targetState.Updating = $false }
})
$divisibleBy.Enabled = $divisibleEnabled.Checked
$divisibleEnabled.Add_CheckedChanged({ $divisibleBy.Enabled = $divisibleEnabled.Checked })
& $updateTargetControls

$inputBox.Add_TextChanged({
    if ($inputBox.Tag.Count -gt 0 -and -not $outputBox.Text) {
        $outputBox.Text = [System.IO.Path]::GetDirectoryName($inputBox.Tag[0])
    }
    $targetState.InitializedPath = ''
    & $initializeTargetDimensions
})
$formatSettingsButton.Add_Click({
    switch ([string]$formatBox.SelectedItem) {
        'AVIF - AVIF' { Show-AvifSettingsDialog $appSettings $appSettingsPath $form }
        'JPEG - JPEG / JFIF' { Show-JpegSettingsDialog $appSettings $appSettingsPath $form }
        'PNG - Portable Network Graphics' { Show-PngSettingsDialog $appSettings $appSettingsPath $form }
        'WEBP - WebP' { Show-WebpSettingsDialog $appSettings $appSettingsPath $form }
        default {
            [System.Windows.Forms.MessageBox]::Show(
                $form, 'Select a specific format to edit its saved settings.',
                'Format settings', 'OK', 'Information') | Out-Null
        }
    }
})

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
        OutputFormat = switch ([string]$formatBox.SelectedItem) {
            'Same as original' { 'Same' }
            'JPEG - JPEG / JFIF' { 'Jpeg' }
            'PNG - Portable Network Graphics' { 'Png' }
            'WEBP - WebP' { 'Webp' }
            default { 'Avif' }
        }
        MagickPath = $appSettings.MagickPath
        AvifEncPath = $appSettings.AvifEncPath
        TargetSizeMode = [string]$targetSizeMode.SelectedItem
        TargetMegapixels = [double]$targetMegapixels.Value
        TargetWidth = [int]$targetWidth.Value
        TargetHeight = [int]$targetHeight.Value
        TargetLength = [int]$targetLength.Value
        AspectHandling = [string]$aspectHandling.SelectedItem
        DivisibleEnabled = $divisibleEnabled.Checked
        DivisibleBy = [int]$divisibleBy.Value
        ResizeCondition = [string]$resizeCondition.SelectedItem
        ResizeFilter = [string]$resizeFilter.SelectedItem
        FilenameTemplate = $templateBox.Text
        CollisionPolicy = [string]$collisionBox.SelectedItem
        QualityEnabled = [bool]$appSettings.Avif.QualityEnabled
        Quality = [int]$appSettings.Avif.Quality
        QualitySearchStep = [int]$appSettings.Avif.QualitySearchStep
        MaximumBytesEnabled = [bool]$appSettings.Avif.MaximumBytesEnabled
        MaximumBytes = [int64]$appSettings.Avif.MaximumBytes
        Depth = [string]$appSettings.Avif.Depth
        Yuv = [string]$appSettings.Avif.Yuv
        Codec = [string]$appSettings.Avif.Codec
        Speed = [string]$appSettings.Avif.Speed
        Jobs = [string]$appSettings.Avif.Jobs
        SharpYuv = [bool]$appSettings.Avif.SharpYuv
        PngInterlaced = [bool]$appSettings.Png.Interlaced
        PngCompressionLevel = [int]$appSettings.Png.CompressionLevel
        PngFilter = [string]$appSettings.Png.Filter
        WebpQualityEnabled = [bool]$appSettings.Webp.QualityEnabled
        WebpQuality = [int]$appSettings.Webp.Quality
        WebpLossless = [bool]$appSettings.Webp.Lossless
        WebpFileSizeEnabled = [bool]$appSettings.Webp.FileSizeEnabled
        WebpFileSizeKb = [int64]$appSettings.Webp.FileSizeKb
        WebpMethod = [int]$appSettings.Webp.Method
        WebpFilterStrength = [int]$appSettings.Webp.FilterStrength
        WebpFilterSharpness = [int]$appSettings.Webp.FilterSharpness
        WebpSharpYuv = [bool]$appSettings.Webp.SharpYuv
        JpegQualityMode = [string]$appSettings.Jpeg.QualityMode
        JpegQuality = [int]$appSettings.Jpeg.Quality
        JpegProgressive = [bool]$appSettings.Jpeg.Progressive
        JpegOptimizeCoding = [bool]$appSettings.Jpeg.OptimizeCoding
        JpegDctMethod = [string]$appSettings.Jpeg.DctMethod
        JpegSubsampling = [string]$appSettings.Jpeg.Subsampling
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
        if (-not $appSettings.MagickPath -or -not (Test-Path -LiteralPath $appSettings.MagickPath -PathType Leaf)) {
            throw 'Configure a valid magick.exe path in Tools > Settings.'
        }
        $needsAvif = ([string]$formatBox.SelectedItem -eq 'AVIF - AVIF')
        if ([string]$formatBox.SelectedItem -eq 'Same as original') {
            $unsupportedInputs = @($inputBox.Tag | Where-Object { [System.IO.Path]::GetExtension($_) -inotmatch '^\.(avif|jpe?g|png|webp)$' })
            if ($unsupportedInputs.Count -gt 0) {
                $unsupportedFormats = @($unsupportedInputs | ForEach-Object {
                    $extension = [System.IO.Path]::GetExtension($_)
                    if ($extension) { $extension.ToLowerInvariant() } else { '(no extension)' }
                } | Sort-Object -Unique)
                throw "Same as original is not available for: $($unsupportedFormats -join ', '). Supported original formats are AVIF, JPEG, PNG, and WebP."
            }
            $needsAvif = @($inputBox.Tag | Where-Object { [System.IO.Path]::GetExtension($_) -ieq '.avif' }).Count -gt 0
        }
        if ($needsAvif -and (-not $appSettings.AvifEncPath -or -not (Test-Path -LiteralPath $appSettings.AvifEncPath -PathType Leaf))) {
            throw 'Configure a valid avifenc.exe path in Tools > Settings.'
        }
        if (-not $templateBox.Text.Trim()) { throw 'Enter a filename template.' }
        if ($needsAvif -and -not [bool]$appSettings.Avif.QualityEnabled -and -not [bool]$appSettings.Avif.MaximumBytesEnabled) {
            throw 'Click Settings next to Format and enable Quality for color, Maximum bytes, or both.'
        }
        $needsWebp = ([string]$formatBox.SelectedItem -eq 'WEBP - WebP') -or
            ([string]$formatBox.SelectedItem -eq 'Same as original' -and @($inputBox.Tag | Where-Object { [System.IO.Path]::GetExtension($_) -ieq '.webp' }).Count -gt 0)
        if ($needsWebp -and -not [bool]$appSettings.Webp.Lossless -and -not [bool]$appSettings.Webp.QualityEnabled -and -not [bool]$appSettings.Webp.FileSizeEnabled) {
            throw 'Click Settings next to Format and enable WebP Quality, File size, or Lossless.'
        }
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
