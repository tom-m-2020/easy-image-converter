Set-StrictMode -Version Latest

function ConvertTo-NativeArgument {
    param([Parameter(Mandatory)][AllowEmptyString()][string]$Value)

    if ($Value -notmatch '[\s"]') {
        return $Value
    }

    return '"' + ($Value -replace '(\\*)"', '$1$1\"' -replace '(\\+)$', '$1$1') + '"'
}

function Format-NativeCommand {
    param(
        [Parameter(Mandatory)][string]$FilePath,
        [Parameter(Mandatory)][string[]]$Arguments
    )

    return (@($FilePath) + ($Arguments | ForEach-Object { ConvertTo-NativeArgument $_ })) -join ' '
}

function Invoke-NativeTool {
    param(
        [Parameter(Mandatory)][string]$FilePath,
        [Parameter(Mandatory)][string[]]$Arguments,
        [scriptblock]$Log = { param($Message) },
        [switch]$CaptureOutput
    )

    if (-not (Test-Path -LiteralPath $FilePath -PathType Leaf)) {
        throw "Tool not found: $FilePath"
    }

    & $Log (Format-NativeCommand -FilePath $FilePath -Arguments $Arguments)

    if ($CaptureOutput) {
        $output = @(& $FilePath @Arguments 2>&1)
        $exitCode = $LASTEXITCODE
        if ($exitCode -ne 0) {
            foreach ($line in $output) { & $Log ([string]$line) }
            throw "Tool exited with code $exitCode`: $FilePath"
        }
        return (($output | ForEach-Object { [string]$_ }) -join [Environment]::NewLine)
    }

    & $FilePath @Arguments 2>&1 | ForEach-Object { & $Log ([string]$_) }
    $exitCode = $LASTEXITCODE
    if ($exitCode -ne 0) {
        throw "Tool exited with code $exitCode`: $FilePath"
    }
}

function Get-ResizePlan {
    param(
        [Parameter(Mandatory)][int]$SourceWidth,
        [Parameter(Mandatory)][int]$SourceHeight,
        [Parameter(Mandatory)][string]$TargetSizeMode,
        [Parameter(Mandatory)][double]$TargetMegapixels,
        [Parameter(Mandatory)][int]$TargetWidth,
        [Parameter(Mandatory)][int]$TargetHeight,
        [Parameter(Mandatory)][int]$TargetLength,
        [Parameter(Mandatory)][bool]$DivisibleEnabled,
        [Parameter(Mandatory)][int]$DivisibleBy
    )

    if ($SourceWidth -lt 1 -or $SourceHeight -lt 1) { throw 'Source dimensions must be positive.' }
    switch ($TargetSizeMode) {
        'Megapixels' {
            if ($TargetMegapixels -le 0) { throw 'Target megapixels must be positive.' }
            $targetPixels = $TargetMegapixels * 1048576
            $scale = [math]::Sqrt($targetPixels / ([double]$SourceWidth * $SourceHeight))
            $width = [math]::Max(1, [int][math]::Round($SourceWidth * $scale, [MidpointRounding]::AwayFromZero))
            $height = [math]::Max(1, [int][math]::Round($SourceHeight * $scale, [MidpointRounding]::AwayFromZero))
        }
        'Width x Height' {
            if ($TargetWidth -lt 1 -or $TargetHeight -lt 1) { throw 'Target width and height must be positive.' }
            $width = $TargetWidth
            $height = $TargetHeight
        }
        'Width' {
            if ($TargetWidth -lt 1) { throw 'Target width must be positive.' }
            $width = $TargetWidth
            $height = [math]::Max(1, [int][math]::Round($SourceHeight * ($TargetWidth / [double]$SourceWidth), [MidpointRounding]::AwayFromZero))
        }
        'Height' {
            if ($TargetHeight -lt 1) { throw 'Target height must be positive.' }
            $height = $TargetHeight
            $width = [math]::Max(1, [int][math]::Round($SourceWidth * ($TargetHeight / [double]$SourceHeight), [MidpointRounding]::AwayFromZero))
        }
        'Longest side' {
            if ($TargetLength -lt 1) { throw 'Target longest side must be positive.' }
            $scale = $TargetLength / [double][math]::Max($SourceWidth, $SourceHeight)
            $width = [math]::Max(1, [int][math]::Round($SourceWidth * $scale, [MidpointRounding]::AwayFromZero))
            $height = [math]::Max(1, [int][math]::Round($SourceHeight * $scale, [MidpointRounding]::AwayFromZero))
        }
        'Shortest side' {
            if ($TargetLength -lt 1) { throw 'Target shortest side must be positive.' }
            $scale = $TargetLength / [double][math]::Min($SourceWidth, $SourceHeight)
            $width = [math]::Max(1, [int][math]::Round($SourceWidth * $scale, [MidpointRounding]::AwayFromZero))
            $height = [math]::Max(1, [int][math]::Round($SourceHeight * $scale, [MidpointRounding]::AwayFromZero))
        }
        default { throw "Unknown target size mode: $TargetSizeMode" }
    }

    if ($DivisibleEnabled) {
        $step = [math]::Max(1, $DivisibleBy)
        $width = [math]::Max($step, [int][math]::Round($width / $step) * $step)
        $height = [math]::Max($step, [int][math]::Round($height / $step) * $step)
    }
    return [pscustomobject]@{ Width = $width; Height = $height }
}

function Add-ResizeArguments {
    param(
        [Parameter(Mandatory)][AllowEmptyCollection()][System.Collections.ArrayList]$Arguments,
        [Parameter(Mandatory)][string]$AspectHandling,
        [Parameter(Mandatory)][int]$Width,
        [Parameter(Mandatory)][int]$Height,
        [Parameter(Mandatory)][string]$BackgroundColor
    )

    $geometry = "${Width}x${Height}"
    switch ($AspectHandling) {
        'Stretch' { [void]$Arguments.AddRange([object[]]@('-resize', "$geometry!")) }
        'Crop' { [void]$Arguments.AddRange([object[]]@('-resize', "$geometry^", '-gravity', 'center', '-extent', $geometry)) }
        'Pad' { [void]$Arguments.AddRange([object[]]@('-resize', $geometry, '-background', $BackgroundColor, '-gravity', 'center', '-extent', $geometry)) }
        default { throw "Unknown aspect handling: $AspectHandling" }
    }
}

function Test-ResizeAllowed {
    param(
        [Parameter(Mandatory)][int]$SourceWidth,
        [Parameter(Mandatory)][int]$SourceHeight,
        [Parameter(Mandatory)][int]$TargetWidth,
        [Parameter(Mandatory)][int]$TargetHeight,
        [Parameter(Mandatory)][string]$AspectHandling,
        [Parameter(Mandatory)][string]$ResizeCondition
    )

    $widthScale = $TargetWidth / [double]$SourceWidth
    $heightScale = $TargetHeight / [double]$SourceHeight
    $scale = switch ($AspectHandling) {
        'Stretch' { [math]::Sqrt($widthScale * $heightScale) }
        'Crop' { [math]::Max($widthScale, $heightScale) }
        'Pad' { [math]::Min($widthScale, $heightScale) }
        default { throw "Unknown aspect handling: $AspectHandling" }
    }
    switch ($ResizeCondition) {
        'Always' { return $true }
        'Reduce only' { return ($scale -lt 1) }
        'Enlarge only' { return ($scale -gt 1) }
        default { throw "Unknown Enlarge / Reduce mode: $ResizeCondition" }
    }
}

function Get-ImageDimensions {
    param([string]$MagickPath, [string]$InputPath, [scriptblock]$Log)

    $value = Invoke-NativeTool -FilePath $MagickPath -Arguments @('identify', '-quiet', '-format', '%w %h', '--', $InputPath) -Log $Log -CaptureOutput
    if ($value.Trim() -notmatch '^(\d+)\s+(\d+)$') { throw "Could not read image dimensions: $InputPath" }
    return [pscustomobject]@{ Width = [int]$Matches[1]; Height = [int]$Matches[2] }
}

function Test-ImageHasProfile {
    param(
        [Parameter(Mandatory)][string]$MagickPath,
        [Parameter(Mandatory)][string]$InputPath,
        [Parameter(Mandatory)][string]$ProfileName,
        [scriptblock]$Log = { param($Message) }
    )

    $profiles = Invoke-NativeTool -FilePath $MagickPath -Arguments @('identify', '-quiet', '-format', '%[profiles]', '--', $InputPath) -Log $Log -CaptureOutput
    return (($profiles -split ',') -contains $ProfileName)
}

function Get-ImageTextProperty {
    param([string]$MagickPath, [string]$InputPath, [string]$Name, [scriptblock]$Log)

    $format = "%[property:$Name]"
    $value = Invoke-NativeTool -FilePath $MagickPath -Arguments @('identify', '-quiet', '-format', $format, '--', $InputPath) -Log $Log -CaptureOutput
    if ($value -eq $format -or [string]::IsNullOrEmpty($value)) { return $null }
    return $value
}

function Add-CustomFieldsToXmp {
    param(
        [string]$ExistingXmpPath,
        [Parameter(Mandatory)][string]$OutputPath,
        [Parameter(Mandatory)][hashtable]$Fields
    )

    if ($ExistingXmpPath -and (Test-Path -LiteralPath $ExistingXmpPath)) {
        [xml]$document = Get-Content -LiteralPath $ExistingXmpPath -Raw
    }
    else {
        [xml]$document = '<?xml version="1.0" encoding="UTF-8"?><x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"/></x:xmpmeta>'
    }

    $namespaces = [System.Xml.XmlNamespaceManager]::new($document.NameTable)
    $namespaces.AddNamespace('rdf', 'http://www.w3.org/1999/02/22-rdf-syntax-ns#')
    $rdf = $document.SelectSingleNode('//rdf:RDF', $namespaces)
    if (-not $rdf) { throw 'The source XMP packet does not contain an RDF element.' }

    $description = $document.CreateElement('rdf', 'Description', 'http://www.w3.org/1999/02/22-rdf-syntax-ns#')
    [void]$description.SetAttribute('about', 'http://www.w3.org/1999/02/22-rdf-syntax-ns#', '')
    foreach ($name in $Fields.Keys) {
        if ($null -eq $Fields[$name]) { continue }
        $element = $document.CreateElement('eic', $name, 'https://easy-image-converter.local/metadata/1.0/')
        $element.InnerText = [string]$Fields[$name]
        [void]$description.AppendChild($element)
    }
    [void]$rdf.AppendChild($description)

    $settings = [System.Xml.XmlWriterSettings]::new()
    $settings.Encoding = [System.Text.UTF8Encoding]::new($false)
    $settings.Indent = $true
    $writer = [System.Xml.XmlWriter]::Create($OutputPath, $settings)
    try { $document.Save($writer) }
    finally { $writer.Dispose() }
}

function Get-SafeOutputName {
    param(
        [Parameter(Mandatory)][string]$Template,
        [Parameter(Mandatory)][string]$InputPath,
        [Parameter(Mandatory)][int]$Index,
        [Parameter(Mandatory)][int]$Width,
        [Parameter(Mandatory)][int]$Height,
        [string]$OutputExtension = '.avif'
    )

    $source = Get-Item -LiteralPath $InputPath
    $values = @{
        Filename = [System.IO.Path]::GetFileNameWithoutExtension($source.Name)
        Extension = $source.Extension.TrimStart('.')
        Index = [string]$Index
        Width = [string]$Width
        Height = [string]$Height
        MP = (($Width * [double]$Height) / 1048576).ToString('0.00', [Globalization.CultureInfo]::InvariantCulture)
        ParentFolder = $source.Directory.Name
    }
    $name = $Template
    foreach ($key in $values.Keys) { $name = $name.Replace("{$key}", $values[$key]) }
    foreach ($character in [System.IO.Path]::GetInvalidFileNameChars()) { $name = $name.Replace([string]$character, '_') }
    $name = $name.Trim().TrimEnd('.')
    if (-not $name) { throw 'The filename template produced an empty filename.' }
    if (-not $OutputExtension.StartsWith('.')) { $OutputExtension = '.' + $OutputExtension }
    return $name + $OutputExtension.ToLowerInvariant()
}

function Resolve-OutputPath {
    param([string]$OutputDirectory, [string]$FileName, [string]$CollisionPolicy)

    $path = Join-Path $OutputDirectory $FileName
    if (-not (Test-Path -LiteralPath $path)) { return $path }
    switch ($CollisionPolicy) {
        'Overwrite' { return $path }
        'Skip' { return $null }
        'Add number' {
            $stem = [System.IO.Path]::GetFileNameWithoutExtension($FileName)
            $extension = [System.IO.Path]::GetExtension($FileName)
            for ($number = 2; ; $number++) {
                $candidate = Join-Path $OutputDirectory ("$stem ($number)$extension")
                if (-not (Test-Path -LiteralPath $candidate)) { return $candidate }
            }
        }
        default { throw "Unknown collision policy: $CollisionPolicy" }
    }
}

function Invoke-PngConversion {
    param(
        [Parameter(Mandatory)][hashtable]$Settings,
        [Parameter(Mandatory)][string]$InputPath,
        [Parameter(Mandatory)][int]$Index,
        [scriptblock]$Log = { param($Message) }
    )

    $inputPath = [System.IO.Path]::GetFullPath($InputPath)
    if (-not (Test-Path -LiteralPath $inputPath -PathType Leaf)) {
        throw "Input image not found: $inputPath"
    }

    $outputDirectory = [System.IO.Path]::GetFullPath([string]$Settings.OutputDirectory)
    [System.IO.Directory]::CreateDirectory($outputDirectory) | Out-Null
    $sourceDimensions = Get-ImageDimensions -MagickPath $Settings.MagickPath -InputPath $inputPath -Log $Log
    $dimensions = Get-ResizePlan -SourceWidth $sourceDimensions.Width -SourceHeight $sourceDimensions.Height -TargetSizeMode ([string]$Settings.TargetSizeMode) -TargetMegapixels ([double]$Settings.TargetMegapixels) -TargetWidth ([int]$Settings.TargetWidth) -TargetHeight ([int]$Settings.TargetHeight) -TargetLength ([int]$Settings.TargetLength) -DivisibleEnabled ([bool]$Settings.DivisibleEnabled) -DivisibleBy ([int]$Settings.DivisibleBy)
    $resizeRequired = Test-ResizeAllowed -SourceWidth $sourceDimensions.Width -SourceHeight $sourceDimensions.Height -TargetWidth $dimensions.Width -TargetHeight $dimensions.Height -AspectHandling ([string]$Settings.AspectHandling) -ResizeCondition ([string]$Settings.ResizeCondition)
    if (-not $resizeRequired) { $dimensions = $sourceDimensions }
    $fileName = Get-SafeOutputName -Template ([string]$Settings.FilenameTemplate) -InputPath $inputPath -Index $Index -Width $dimensions.Width -Height $dimensions.Height -OutputExtension '.png'
    $outputPath = Resolve-OutputPath -OutputDirectory $outputDirectory -FileName $fileName -CollisionPolicy ([string]$Settings.CollisionPolicy)
    if (-not $outputPath) {
        & $Log "Skipped existing output: $fileName"
        return [pscustomobject]@{ Skipped = $true; Failed = $false; InputPath = $inputPath; OutputPath = $null; Width = $dimensions.Width; Height = $dimensions.Height }
    }

    $filterValues = @{ Adaptive = 5; None = 0; Sub = 1; Up = 2; Average = 3; Paeth = 4 }
    $pngFilter = [string]$Settings.PngFilter
    if (-not $filterValues.ContainsKey($pngFilter)) { throw "Unknown PNG filter: $pngFilter" }
    $compressionLevel = [int]$Settings.PngCompressionLevel
    if ($compressionLevel -lt 0 -or $compressionLevel -gt 9) { throw 'PNG compression level must be between 0 and 9.' }

    $temporaryDirectory = Join-Path ([System.IO.Path]::GetTempPath()) ("EasyImageConverter-" + [guid]::NewGuid().ToString('N'))
    [System.IO.Directory]::CreateDirectory($temporaryDirectory) | Out-Null
    try {
        & $Log "[$Index] $inputPath -> $outputPath ($($dimensions.Width)x$($dimensions.Height))"
        $profilePaths = @()
        foreach ($profile in @(@('PreserveIcc', 'icc'), @('PreserveExif', 'exif'), @('PreserveXmp', 'xmp'))) {
            if ([bool]$Settings[$profile[0]] -and (Test-ImageHasProfile -MagickPath $Settings.MagickPath -InputPath $inputPath -ProfileName $profile[1] -Log $Log)) {
                $profilePath = Join-Path $temporaryDirectory ("metadata." + $profile[1])
                Invoke-NativeTool -FilePath $Settings.MagickPath -Arguments @($inputPath, ($profile[1] + ':' + $profilePath)) -Log $Log
                $profilePaths += $profilePath
            }
        }

        $textFields = @{}
        foreach ($field in @(@('PreserveParameters', 'parameters'), @('PreservePrompt', 'prompt'), @('PreserveWorkflow', 'workflow'))) {
            if ([bool]$Settings[$field[0]]) {
                $value = Get-ImageTextProperty -MagickPath $Settings.MagickPath -InputPath $inputPath -Name $field[1] -Log $Log
                if ($null -ne $value) { $textFields[$field[1]] = $value }
            }
        }

        $candidatePath = Join-Path $temporaryDirectory 'candidate.png'
        $arguments = [System.Collections.ArrayList]@($inputPath, '-filter', [string]$Settings.ResizeFilter)
        if ($resizeRequired) { Add-ResizeArguments -Arguments $arguments -AspectHandling ([string]$Settings.AspectHandling) -Width $dimensions.Width -Height $dimensions.Height -BackgroundColor ([string]$Settings.BackgroundColor) }
        if ([bool]$Settings.RemoveAlpha) {
            $arguments += @('-background', [string]$Settings.BackgroundColor, '-alpha', 'remove', '-alpha', 'off')
        }
        $arguments += '-strip'
        foreach ($profilePath in $profilePaths) { $arguments += @('-profile', $profilePath) }
        foreach ($name in $textFields.Keys) { $arguments += @('-set', $name, [string]$textFields[$name]) }
        $arguments += @(
            '-interlace', $(if ([bool]$Settings.PngInterlaced) { 'PNG' } else { 'None' }),
            '-define', "png:compression-level=$compressionLevel",
            '-define', "png:compression-filter=$($filterValues[$pngFilter])",
            $candidatePath
        )
        Invoke-NativeTool -FilePath $Settings.MagickPath -Arguments $arguments -Log $Log
        Copy-Item -LiteralPath $candidatePath -Destination $outputPath -Force
        $bytes = (Get-Item -LiteralPath $outputPath).Length
        & $Log "Wrote PNG: $outputPath ($bytes bytes)."
        return [pscustomobject]@{ Skipped = $false; Failed = $false; InputPath = $inputPath; Bytes = $bytes; OutputPath = $outputPath; Width = $dimensions.Width; Height = $dimensions.Height }
    }
    finally {
        if (Test-Path -LiteralPath $temporaryDirectory) {
            Remove-Item -LiteralPath $temporaryDirectory -Recurse -Force
        }
    }
}

function Invoke-JpegConversion {
    param(
        [Parameter(Mandatory)][hashtable]$Settings,
        [Parameter(Mandatory)][string]$InputPath,
        [Parameter(Mandatory)][int]$Index,
        [scriptblock]$Log = { param($Message) }
    )

    $inputPath = [System.IO.Path]::GetFullPath($InputPath)
    if (-not (Test-Path -LiteralPath $inputPath -PathType Leaf)) { throw "Input image not found: $inputPath" }

    $outputDirectory = [System.IO.Path]::GetFullPath([string]$Settings.OutputDirectory)
    [System.IO.Directory]::CreateDirectory($outputDirectory) | Out-Null
    $sourceDimensions = Get-ImageDimensions -MagickPath $Settings.MagickPath -InputPath $inputPath -Log $Log
    $dimensions = Get-ResizePlan -SourceWidth $sourceDimensions.Width -SourceHeight $sourceDimensions.Height -TargetSizeMode ([string]$Settings.TargetSizeMode) -TargetMegapixels ([double]$Settings.TargetMegapixels) -TargetWidth ([int]$Settings.TargetWidth) -TargetHeight ([int]$Settings.TargetHeight) -TargetLength ([int]$Settings.TargetLength) -DivisibleEnabled ([bool]$Settings.DivisibleEnabled) -DivisibleBy ([int]$Settings.DivisibleBy)
    $resizeRequired = Test-ResizeAllowed -SourceWidth $sourceDimensions.Width -SourceHeight $sourceDimensions.Height -TargetWidth $dimensions.Width -TargetHeight $dimensions.Height -AspectHandling ([string]$Settings.AspectHandling) -ResizeCondition ([string]$Settings.ResizeCondition)
    if (-not $resizeRequired) { $dimensions = $sourceDimensions }
    $fileName = Get-SafeOutputName -Template ([string]$Settings.FilenameTemplate) -InputPath $inputPath -Index $Index -Width $dimensions.Width -Height $dimensions.Height -OutputExtension '.jpg'
    $outputPath = Resolve-OutputPath -OutputDirectory $outputDirectory -FileName $fileName -CollisionPolicy ([string]$Settings.CollisionPolicy)
    if (-not $outputPath) {
        & $Log "Skipped existing output: $fileName"
        return [pscustomobject]@{ Skipped = $true; Failed = $false; InputPath = $inputPath; OutputPath = $null; Width = $dimensions.Width; Height = $dimensions.Height }
    }

    $qualityMode = [string]$Settings.JpegQualityMode
    $quality = [int]$Settings.JpegQuality
    if ($qualityMode -notin @('Explicit', 'Estimated when possible')) { throw "Unknown JPEG quality mode: $qualityMode" }
    if ($quality -lt 1 -or $quality -gt 100) { throw 'JPEG quality must be between 1 and 100.' }
    $dctMethods = @{ Default = 'default'; Fastest = 'fastest'; Float = 'float'; IFast = 'ifast'; ISlow = 'islow' }
    $dctMethod = [string]$Settings.JpegDctMethod
    if (-not $dctMethods.ContainsKey($dctMethod)) { throw "Unknown JPEG DCT method: $dctMethod" }
    $samplingFactors = @{ '4:4:4' = '4:4:4'; '4:2:2' = '4:2:2'; '4:2:0' = '4:2:0' }
    $subsampling = [string]$Settings.JpegSubsampling
    if ($subsampling -ne 'Automatic' -and -not $samplingFactors.ContainsKey($subsampling)) { throw "Unknown JPEG subsampling: $subsampling" }

    $temporaryDirectory = Join-Path ([System.IO.Path]::GetTempPath()) ("EasyImageConverter-" + [guid]::NewGuid().ToString('N'))
    [System.IO.Directory]::CreateDirectory($temporaryDirectory) | Out-Null
    try {
        & $Log "[$Index] $inputPath -> $outputPath ($($dimensions.Width)x$($dimensions.Height))"
        $profilePaths = @()
        foreach ($profile in @(@('PreserveIcc', 'icc'), @('PreserveExif', 'exif'))) {
            if ([bool]$Settings[$profile[0]] -and (Test-ImageHasProfile -MagickPath $Settings.MagickPath -InputPath $inputPath -ProfileName $profile[1] -Log $Log)) {
                $profilePath = Join-Path $temporaryDirectory ("metadata." + $profile[1])
                Invoke-NativeTool -FilePath $Settings.MagickPath -Arguments @($inputPath, ($profile[1] + ':' + $profilePath)) -Log $Log
                $profilePaths += $profilePath
            }
        }

        $sourceXmpPath = $null
        if ([bool]$Settings.PreserveXmp -and (Test-ImageHasProfile -MagickPath $Settings.MagickPath -InputPath $inputPath -ProfileName 'xmp' -Log $Log)) {
            $sourceXmpPath = Join-Path $temporaryDirectory 'source.xmp'
            Invoke-NativeTool -FilePath $Settings.MagickPath -Arguments @($inputPath, "xmp:$sourceXmpPath") -Log $Log
        }
        $customFields = @{}
        foreach ($field in @(@('PreserveParameters', 'parameters'), @('PreservePrompt', 'prompt'), @('PreserveWorkflow', 'workflow'))) {
            if ([bool]$Settings[$field[0]]) {
                $customFields[$field[1]] = Get-ImageTextProperty -MagickPath $Settings.MagickPath -InputPath $inputPath -Name $field[1] -Log $Log
            }
        }
        if ($sourceXmpPath -or ($customFields.Values | Where-Object { $null -ne $_ })) {
            $finalXmpPath = Join-Path $temporaryDirectory 'metadata.xmp'
            Add-CustomFieldsToXmp -ExistingXmpPath $sourceXmpPath -OutputPath $finalXmpPath -Fields $customFields
            $profilePaths += $finalXmpPath
        }

        $candidatePath = Join-Path $temporaryDirectory 'candidate.jpg'
        $arguments = [System.Collections.ArrayList]@($inputPath, '-filter', [string]$Settings.ResizeFilter)
        if ($resizeRequired) { Add-ResizeArguments -Arguments $arguments -AspectHandling ([string]$Settings.AspectHandling) -Width $dimensions.Width -Height $dimensions.Height -BackgroundColor ([string]$Settings.BackgroundColor) }
        if ([bool]$Settings.RemoveAlpha) {
            $arguments += @('-background', [string]$Settings.BackgroundColor, '-alpha', 'remove', '-alpha', 'off')
        }
        $arguments += '-strip'
        foreach ($profilePath in $profilePaths) { $arguments += @('-profile', $profilePath) }
        $arguments += @(
            '-interlace', $(if ([bool]$Settings.JpegProgressive) { 'Plane' } else { 'None' }),
            '-define', "jpeg:optimize-coding=$(([bool]$Settings.JpegOptimizeCoding).ToString().ToLowerInvariant())",
            '-define', "jpeg:dct-method=$($dctMethods[$dctMethod])"
        )
        if ($subsampling -ne 'Automatic') { $arguments += @('-sampling-factor', $samplingFactors[$subsampling]) }
        if ($qualityMode -eq 'Explicit') { $arguments += @('-quality', [string]$quality) }
        else { & $Log 'Using ImageMagick estimated JPEG quality when possible (fallback 92).' }
        $arguments += $candidatePath

        Invoke-NativeTool -FilePath $Settings.MagickPath -Arguments $arguments -Log $Log
        Copy-Item -LiteralPath $candidatePath -Destination $outputPath -Force
        $bytes = (Get-Item -LiteralPath $outputPath).Length
        & $Log "Wrote JPEG: $outputPath ($bytes bytes)."
        return [pscustomobject]@{ Skipped = $false; Failed = $false; InputPath = $inputPath; Bytes = $bytes; OutputPath = $outputPath; Width = $dimensions.Width; Height = $dimensions.Height }
    }
    finally {
        if (Test-Path -LiteralPath $temporaryDirectory) { Remove-Item -LiteralPath $temporaryDirectory -Recurse -Force }
    }
}

function Invoke-WebpConversion {
    param(
        [Parameter(Mandatory)][hashtable]$Settings,
        [Parameter(Mandatory)][string]$InputPath,
        [Parameter(Mandatory)][int]$Index,
        [scriptblock]$Log = { param($Message) }
    )

    $inputPath = [System.IO.Path]::GetFullPath($InputPath)
    if (-not (Test-Path -LiteralPath $inputPath -PathType Leaf)) { throw "Input image not found: $inputPath" }

    $outputDirectory = [System.IO.Path]::GetFullPath([string]$Settings.OutputDirectory)
    [System.IO.Directory]::CreateDirectory($outputDirectory) | Out-Null
    $sourceDimensions = Get-ImageDimensions -MagickPath $Settings.MagickPath -InputPath $inputPath -Log $Log
    $dimensions = Get-ResizePlan -SourceWidth $sourceDimensions.Width -SourceHeight $sourceDimensions.Height -TargetSizeMode ([string]$Settings.TargetSizeMode) -TargetMegapixels ([double]$Settings.TargetMegapixels) -TargetWidth ([int]$Settings.TargetWidth) -TargetHeight ([int]$Settings.TargetHeight) -TargetLength ([int]$Settings.TargetLength) -DivisibleEnabled ([bool]$Settings.DivisibleEnabled) -DivisibleBy ([int]$Settings.DivisibleBy)
    $resizeRequired = Test-ResizeAllowed -SourceWidth $sourceDimensions.Width -SourceHeight $sourceDimensions.Height -TargetWidth $dimensions.Width -TargetHeight $dimensions.Height -AspectHandling ([string]$Settings.AspectHandling) -ResizeCondition ([string]$Settings.ResizeCondition)
    if (-not $resizeRequired) { $dimensions = $sourceDimensions }
    $fileName = Get-SafeOutputName -Template ([string]$Settings.FilenameTemplate) -InputPath $inputPath -Index $Index -Width $dimensions.Width -Height $dimensions.Height -OutputExtension '.webp'
    $outputPath = Resolve-OutputPath -OutputDirectory $outputDirectory -FileName $fileName -CollisionPolicy ([string]$Settings.CollisionPolicy)
    if (-not $outputPath) {
        & $Log "Skipped existing output: $fileName"
        return [pscustomobject]@{ Skipped = $true; Failed = $false; InputPath = $inputPath; OutputPath = $null; Width = $dimensions.Width; Height = $dimensions.Height }
    }

    $quality = [int]$Settings.WebpQuality
    $method = [int]$Settings.WebpMethod
    $filterStrength = [int]$Settings.WebpFilterStrength
    $filterSharpness = [int]$Settings.WebpFilterSharpness
    if ($quality -lt 0 -or $quality -gt 100) { throw 'WebP quality must be between 0 and 100.' }
    if ($method -lt 0 -or $method -gt 6) { throw 'WebP compression method must be between 0 and 6.' }
    if ($filterStrength -lt 0 -or $filterStrength -gt 100) { throw 'WebP filter strength must be between 0 and 100.' }
    if ($filterSharpness -lt 0 -or $filterSharpness -gt 7) { throw 'WebP filter sharpness must be between 0 and 7.' }

    $lossless = [bool]$Settings.WebpLossless
    $qualityEnabled = [bool]$Settings.WebpQualityEnabled
    $fileSizeEnabled = [bool]$Settings.WebpFileSizeEnabled
    $targetBytes = [int64]$Settings.WebpFileSizeKb * 1000
    if (-not $lossless -and -not $qualityEnabled -and -not $fileSizeEnabled) { throw 'WebP Quality and File size cannot both be disabled.' }
    if ($fileSizeEnabled -and $targetBytes -lt 1) { throw 'WebP File size must be at least 1 kB.' }

    $temporaryDirectory = Join-Path ([System.IO.Path]::GetTempPath()) ("EasyImageConverter-" + [guid]::NewGuid().ToString('N'))
    [System.IO.Directory]::CreateDirectory($temporaryDirectory) | Out-Null
    try {
        & $Log "[$Index] $inputPath -> $outputPath ($($dimensions.Width)x$($dimensions.Height))"

        $profilePaths = @()
        foreach ($profile in @(@('PreserveIcc', 'icc'), @('PreserveExif', 'exif'))) {
            if ([bool]$Settings[$profile[0]] -and (Test-ImageHasProfile -MagickPath $Settings.MagickPath -InputPath $inputPath -ProfileName $profile[1] -Log $Log)) {
                $profilePath = Join-Path $temporaryDirectory ("metadata." + $profile[1])
                Invoke-NativeTool -FilePath $Settings.MagickPath -Arguments @($inputPath, ($profile[1] + ':' + $profilePath)) -Log $Log
                $profilePaths += $profilePath
            }
        }

        $sourceXmpPath = $null
        if ([bool]$Settings.PreserveXmp -and (Test-ImageHasProfile -MagickPath $Settings.MagickPath -InputPath $inputPath -ProfileName 'xmp' -Log $Log)) {
            $sourceXmpPath = Join-Path $temporaryDirectory 'source.xmp'
            Invoke-NativeTool -FilePath $Settings.MagickPath -Arguments @($inputPath, "xmp:$sourceXmpPath") -Log $Log
        }
        $customFields = @{}
        foreach ($field in @(@('PreserveParameters', 'parameters'), @('PreservePrompt', 'prompt'), @('PreserveWorkflow', 'workflow'))) {
            if ([bool]$Settings[$field[0]]) {
                $customFields[$field[1]] = Get-ImageTextProperty -MagickPath $Settings.MagickPath -InputPath $inputPath -Name $field[1] -Log $Log
            }
        }
        if ($sourceXmpPath -or ($customFields.Values | Where-Object { $null -ne $_ })) {
            $finalXmpPath = Join-Path $temporaryDirectory 'metadata.xmp'
            Add-CustomFieldsToXmp -ExistingXmpPath $sourceXmpPath -OutputPath $finalXmpPath -Fields $customFields
            $profilePaths += $finalXmpPath
        }

        $intermediatePath = Join-Path $temporaryDirectory 'intermediate.png'
        $stageArguments = [System.Collections.ArrayList]@($inputPath, '-filter', [string]$Settings.ResizeFilter)
        if ($resizeRequired) { Add-ResizeArguments -Arguments $stageArguments -AspectHandling ([string]$Settings.AspectHandling) -Width $dimensions.Width -Height $dimensions.Height -BackgroundColor ([string]$Settings.BackgroundColor) }
        if ([bool]$Settings.RemoveAlpha) {
            $stageArguments += @('-background', [string]$Settings.BackgroundColor, '-alpha', 'remove', '-alpha', 'off')
        }
        $stageArguments += @('-strip', $intermediatePath)
        Invoke-NativeTool -FilePath $Settings.MagickPath -Arguments $stageArguments -Log $Log

        $sharpYuvValue = ([bool]$Settings.WebpSharpYuv).ToString().ToLowerInvariant()
        $commonArguments = @($intermediatePath, '-strip')
        foreach ($profilePath in $profilePaths) { $commonArguments += @('-profile', $profilePath) }
        $commonArguments += @('-define', "webp:method=$method")
        if (-not $lossless) {
            $commonArguments += @(
            '-define', "webp:filter-strength=$filterStrength",
            '-define', "webp:filter-sharpness=$filterSharpness",
            '-define', "webp:use-sharp-yuv=$sharpYuvValue"
            )
        }

        $candidatePath = Join-Path $temporaryDirectory 'candidate.webp'
        $bestPath = Join-Path $temporaryDirectory 'best.webp'
        if ($lossless) {
            & $Log 'Encoding exact lossless WebP...'
            Invoke-NativeTool -FilePath $Settings.MagickPath -Arguments ($commonArguments + @('-quality', '100', '-define', 'webp:lossless=true', $candidatePath)) -Log $Log
            Copy-Item -LiteralPath $candidatePath -Destination $outputPath -Force
            $bytes = (Get-Item -LiteralPath $outputPath).Length
            & $Log "Wrote lossless WebP: $outputPath ($bytes bytes)."
            return [pscustomobject]@{ Skipped = $false; Failed = $false; InputPath = $inputPath; Bytes = $bytes; OutputPath = $outputPath; Width = $dimensions.Width; Height = $dimensions.Height; Lossless = $true }
        }

        if (-not $qualityEnabled) {
            & $Log "Encoding WebP with native ImageMagick target size $targetBytes bytes..."
            Invoke-NativeTool -FilePath $Settings.MagickPath -Arguments ($commonArguments + @('-define', 'webp:lossless=false', '-define', "webp:target-size=$targetBytes", $candidatePath)) -Log $Log
            Copy-Item -LiteralPath $candidatePath -Destination $outputPath -Force
            $bytes = (Get-Item -LiteralPath $outputPath).Length
            & $Log "Wrote WebP: $outputPath ($bytes bytes; native target $targetBytes bytes)."
            return [pscustomobject]@{ Skipped = $false; Failed = $false; InputPath = $inputPath; Bytes = $bytes; OutputPath = $outputPath; Width = $dimensions.Width; Height = $dimensions.Height }
        }

        & $Log "Testing selected WebP quality $quality..."
        Invoke-NativeTool -FilePath $Settings.MagickPath -Arguments ($commonArguments + @('-quality', [string]$quality, '-define', 'webp:lossless=false', $candidatePath)) -Log $Log
        $candidateBytes = (Get-Item -LiteralPath $candidatePath).Length
        & $Log "WebP quality $quality produced $candidateBytes bytes."
        if (-not $fileSizeEnabled -or $candidateBytes -le $targetBytes) {
            Copy-Item -LiteralPath $candidatePath -Destination $outputPath -Force
            return [pscustomobject]@{ Skipped = $false; Failed = $false; InputPath = $inputPath; Quality = $quality; Bytes = $candidateBytes; OutputPath = $outputPath; Width = $dimensions.Width; Height = $dimensions.Height }
        }

        $low = 0
        $high = $quality - 1
        $bestQuality = $null
        while ($low -le $high) {
            $probeQuality = [int][math]::Floor(($low + $high) / 2)
            & $Log "Testing WebP quality $probeQuality..."
            Invoke-NativeTool -FilePath $Settings.MagickPath -Arguments ($commonArguments + @('-quality', [string]$probeQuality, '-define', 'webp:lossless=false', $candidatePath)) -Log $Log
            $candidateBytes = (Get-Item -LiteralPath $candidatePath).Length
            & $Log "WebP quality $probeQuality produced $candidateBytes bytes."
            if ($candidateBytes -le $targetBytes) {
                Copy-Item -LiteralPath $candidatePath -Destination $bestPath -Force
                $bestQuality = $probeQuality
                $low = $probeQuality + 1
            }
            else { $high = $probeQuality - 1 }
        }
        if ($null -eq $bestQuality) { throw "The WebP exceeds $targetBytes bytes even at quality 0. Metadata and container overhead may be too large." }

        Copy-Item -LiteralPath $bestPath -Destination $outputPath -Force
        $bytes = (Get-Item -LiteralPath $outputPath).Length
        & $Log "Selected WebP quality $bestQuality; final size $bytes bytes."
        return [pscustomobject]@{ Skipped = $false; Failed = $false; InputPath = $inputPath; Quality = $bestQuality; Bytes = $bytes; OutputPath = $outputPath; Width = $dimensions.Width; Height = $dimensions.Height }
    }
    finally {
        if (Test-Path -LiteralPath $temporaryDirectory) { Remove-Item -LiteralPath $temporaryDirectory -Recurse -Force }
    }
}

function Invoke-AvifConversion {
    param(
        [Parameter(Mandatory)][hashtable]$Settings,
        [Parameter(Mandatory)][string]$InputPath,
        [Parameter(Mandatory)][int]$Index,
        [scriptblock]$Log = { param($Message) }
    )

    $inputPath = [System.IO.Path]::GetFullPath($InputPath)
    if (-not (Test-Path -LiteralPath $inputPath -PathType Leaf)) {
        throw "Input image not found: $inputPath"
    }

    $outputDirectory = [System.IO.Path]::GetFullPath([string]$Settings.OutputDirectory)
    [System.IO.Directory]::CreateDirectory($outputDirectory) | Out-Null
    $sourceDimensions = Get-ImageDimensions -MagickPath $Settings.MagickPath -InputPath $inputPath -Log $Log
    $dimensions = Get-ResizePlan -SourceWidth $sourceDimensions.Width -SourceHeight $sourceDimensions.Height -TargetSizeMode ([string]$Settings.TargetSizeMode) -TargetMegapixels ([double]$Settings.TargetMegapixels) -TargetWidth ([int]$Settings.TargetWidth) -TargetHeight ([int]$Settings.TargetHeight) -TargetLength ([int]$Settings.TargetLength) -DivisibleEnabled ([bool]$Settings.DivisibleEnabled) -DivisibleBy ([int]$Settings.DivisibleBy)
    $resizeRequired = Test-ResizeAllowed -SourceWidth $sourceDimensions.Width -SourceHeight $sourceDimensions.Height -TargetWidth $dimensions.Width -TargetHeight $dimensions.Height -AspectHandling ([string]$Settings.AspectHandling) -ResizeCondition ([string]$Settings.ResizeCondition)
    if (-not $resizeRequired) { $dimensions = $sourceDimensions }
    $fileName = Get-SafeOutputName -Template ([string]$Settings.FilenameTemplate) -InputPath $inputPath -Index $Index -Width $dimensions.Width -Height $dimensions.Height
    $outputPath = Resolve-OutputPath -OutputDirectory $outputDirectory -FileName $fileName -CollisionPolicy ([string]$Settings.CollisionPolicy)
    if (-not $outputPath) {
        & $Log "Skipped existing output: $fileName"
        return [pscustomobject]@{ Skipped = $true; Failed = $false; InputPath = $inputPath; OutputPath = $null; Width = $dimensions.Width; Height = $dimensions.Height }
    }

    $temporaryDirectory = Join-Path ([System.IO.Path]::GetTempPath()) ("EasyImageConverter-" + [guid]::NewGuid().ToString('N'))
    [System.IO.Directory]::CreateDirectory($temporaryDirectory) | Out-Null

    try {
        & $Log "[$Index] $inputPath -> $outputPath ($($dimensions.Width)x$($dimensions.Height))"
        $intermediatePath = Join-Path $temporaryDirectory 'intermediate.png'

        $magickArguments = [System.Collections.ArrayList]@($inputPath, '-filter', [string]$Settings.ResizeFilter)
        if ($resizeRequired) { Add-ResizeArguments -Arguments $magickArguments -AspectHandling ([string]$Settings.AspectHandling) -Width $dimensions.Width -Height $dimensions.Height -BackgroundColor ([string]$Settings.BackgroundColor) }
        if ([bool]$Settings.RemoveAlpha) {
            $magickArguments += @('-background', [string]$Settings.BackgroundColor, '-alpha', 'remove', '-alpha', 'off')
        }
        $magickArguments += $intermediatePath

        Invoke-NativeTool -FilePath $Settings.MagickPath -Arguments $magickArguments -Log $Log

        $commonArguments = @(
            '--codec', [string]$Settings.Codec,
            '--speed', [string]$Settings.Speed,
            '--jobs', [string]$Settings.Jobs,
            '--depth', [string]$Settings.Depth,
            '--yuv', [string]$Settings.Yuv,
            '--ignore-icc',
            '--ignore-exif',
            '--ignore-xmp'
        )
        if ([bool]$Settings.SharpYuv -and [string]$Settings.Yuv -eq '420') {
            $commonArguments += '--sharpyuv'
        }
        foreach ($profile in @(@('PreserveIcc', 'icc', '--icc'), @('PreserveExif', 'exif', '--exif'))) {
            if ([bool]$Settings[$profile[0]] -and (Test-ImageHasProfile -MagickPath $Settings.MagickPath -InputPath $inputPath -ProfileName $profile[1] -Log $Log)) {
                $profilePath = Join-Path $temporaryDirectory ("metadata." + $profile[1])
                Invoke-NativeTool -FilePath $Settings.MagickPath -Arguments @($inputPath, ($profile[1] + ':' + $profilePath)) -Log $Log
                $commonArguments += @($profile[2], $profilePath)
            }
        }

        $sourceXmpPath = $null
        if ([bool]$Settings.PreserveXmp -and (Test-ImageHasProfile -MagickPath $Settings.MagickPath -InputPath $inputPath -ProfileName 'xmp' -Log $Log)) {
            $sourceXmpPath = Join-Path $temporaryDirectory 'source.xmp'
            Invoke-NativeTool -FilePath $Settings.MagickPath -Arguments @($inputPath, "xmp:$sourceXmpPath") -Log $Log
        }
        $customFields = @{}
        foreach ($field in @(@('PreserveParameters', 'parameters'), @('PreservePrompt', 'prompt'), @('PreserveWorkflow', 'workflow'))) {
            if ([bool]$Settings[$field[0]]) {
                $customFields[$field[1]] = Get-ImageTextProperty -MagickPath $Settings.MagickPath -InputPath $inputPath -Name $field[1] -Log $Log
            }
        }
        if ($sourceXmpPath -or ($customFields.Values | Where-Object { $null -ne $_ })) {
            $finalXmpPath = Join-Path $temporaryDirectory 'metadata.xmp'
            Add-CustomFieldsToXmp -ExistingXmpPath $sourceXmpPath -OutputPath $finalXmpPath -Fields $customFields
            $commonArguments += @('--xmp', $finalXmpPath)
        }

        $qualityEnabled = [bool]$Settings.QualityEnabled
        $selectedQuality = [int]$Settings.Quality
        $maximumBytesEnabled = [bool]$Settings.MaximumBytesEnabled
        $maximumBytes = [int64]$Settings.MaximumBytes
        if (-not $qualityEnabled -and -not $maximumBytesEnabled) {
            throw 'Quality for color and Maximum bytes cannot both be disabled.'
        }

        $candidatePath = Join-Path $temporaryDirectory 'candidate.avif'
        $bestPath = Join-Path $temporaryDirectory 'best.avif'
        $bestQuality = $null
        $low = 0
        $high = 100

        if ($qualityEnabled) {
            & $Log "Testing selected quality $selectedQuality..."
            $arguments = $commonArguments + @('--qcolor', [string]$selectedQuality, '--', $intermediatePath, $candidatePath)
            Invoke-NativeTool -FilePath $Settings.AvifEncPath -Arguments $arguments -Log $Log
            $candidateBytes = (Get-Item -LiteralPath $candidatePath).Length
            & $Log "Quality $selectedQuality produced $candidateBytes bytes."

            if (-not $maximumBytesEnabled -or $candidateBytes -le $maximumBytes) {
                Copy-Item -LiteralPath $candidatePath -Destination $outputPath -Force
                return [pscustomobject]@{ Skipped = $false; Failed = $false; InputPath = $inputPath; Quality = $selectedQuality; Bytes = $candidateBytes; OutputPath = $outputPath; Width = $dimensions.Width; Height = $dimensions.Height }
            }

            $searchStep = [math]::Max(1, [int]$Settings.QualitySearchStep)
            & $Log "Selected quality exceeds $maximumBytes bytes; stepping down by $searchStep to bracket the limit."
            $upperTooLarge = $selectedQuality
            $probeQuality = [math]::Max(0, $selectedQuality - $searchStep)

            while ($selectedQuality -gt 0) {
                if (Test-Path -LiteralPath $candidatePath) {
                    Remove-Item -LiteralPath $candidatePath -Force
                }
                & $Log "Testing step quality $probeQuality..."
                $arguments = $commonArguments + @('--qcolor', [string]$probeQuality, '--', $intermediatePath, $candidatePath)
                Invoke-NativeTool -FilePath $Settings.AvifEncPath -Arguments $arguments -Log $Log
                $candidateBytes = (Get-Item -LiteralPath $candidatePath).Length
                & $Log "Quality $probeQuality produced $candidateBytes bytes."

                if ($candidateBytes -le $maximumBytes) {
                    Copy-Item -LiteralPath $candidatePath -Destination $bestPath -Force
                    $bestQuality = $probeQuality
                    $low = $probeQuality + 1
                    $high = $upperTooLarge - 1
                    & $Log "Limit bracketed between fitting quality $probeQuality and oversized quality $upperTooLarge; refining qualities $low through $high."
                    break
                }
                if ($probeQuality -eq 0) {
                    $high = -1
                    break
                }
                $upperTooLarge = $probeQuality
                $probeQuality = [math]::Max(0, $probeQuality - $searchStep)
            }

            if ($selectedQuality -eq 0) { $high = -1 }
        }

        while ($low -le $high) {
            $quality = [int][math]::Floor(($low + $high) / 2)
            if (Test-Path -LiteralPath $candidatePath) {
                Remove-Item -LiteralPath $candidatePath -Force
            }

            & $Log "Testing quality $quality..."
            $arguments = $commonArguments + @('--qcolor', [string]$quality, '--', $intermediatePath, $candidatePath)
            Invoke-NativeTool -FilePath $Settings.AvifEncPath -Arguments $arguments -Log $Log
            $candidateBytes = (Get-Item -LiteralPath $candidatePath).Length
            & $Log "Quality $quality produced $candidateBytes bytes."

            if ($candidateBytes -le $maximumBytes) {
                Copy-Item -LiteralPath $candidatePath -Destination $bestPath -Force
                $bestQuality = $quality
                $low = $quality + 1
            }
            else {
                $high = $quality - 1
            }
        }

        if ($null -eq $bestQuality) {
            throw "The AVIF exceeds $maximumBytes bytes even at quality 0. Metadata and container overhead may be too large."
        }

        Copy-Item -LiteralPath $bestPath -Destination $outputPath -Force
        $bytes = (Get-Item -LiteralPath $outputPath).Length
        & $Log "Selected quality $bestQuality; final size $bytes bytes."
        return [pscustomobject]@{ Skipped = $false; Failed = $false; InputPath = $inputPath; Quality = $bestQuality; Bytes = $bytes; OutputPath = $outputPath; Width = $dimensions.Width; Height = $dimensions.Height }
    }
    finally {
        if (Test-Path -LiteralPath $temporaryDirectory) {
            Remove-Item -LiteralPath $temporaryDirectory -Recurse -Force
        }
    }
}
