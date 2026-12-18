# Easy Image Converter

A small Windows GUI for repeatable, metadata-aware AVIF conversion with ImageMagick and libavif's `avifenc`.

## Current workflow

- Select and convert multiple images in one batch.
- Resize once from each source image using a floating-point MP target where 1 MP is 1,048,576 pixels.
- Strictly preserve the reduced integer aspect ratio, or round each dimension to a configurable multiple.
- Choose Lanczos, Mitchell, Catrom, Triangle, Point, or Box resampling.
- Optionally remove alpha against an explicit background color.
- Explicitly preserve selected ICC, EXIF, and XMP payloads.
- Store PNG `parameters`, `prompt`, and `workflow` text in an Easy Image Converter XMP namespace.
- Encode 8-, 10-, or 12-bit AVIF with explicit codec, speed, jobs, YUV, and SharpYUV settings.
- Encode once at a selected color quality, enforce a strict complete-file byte limit, or combine both policies.
- Name outputs from a template and choose how existing files are handled.

The application does not install or modify external tools. Select `magick.exe` and `avifenc.exe` in the GUI if they are not on `PATH`.

## Run

Double-click `Launch.cmd`, or run:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\EasyImageConverter.ps1
```

`100000` bytes means decimal 100 KB. Use `102400` for 100 KiB.

The quality and byte controls have independent enable checkboxes:

- Quality only encodes once at the selected `--qcolor` value.
- Quality plus maximum bytes tries the selected quality first. It stops if that file fits; otherwise it binary-searches only lower qualities.
- Maximum bytes only binary-searches qualities 0 through 100 for the highest result within the strict limit.
- Disabling both is rejected because it leaves no encoding-quality policy.

Combined mode has no fixed decrement. After an oversized selected-quality encode, it binary-searches the lower integer range: test the midpoint, discard the impossible half, and repeat until no untested integer quality remains. Native ImageMagick and `avifenc` output is merged and streamed into the status log while each command runs.

Filename templates support `{Filename}`, `{Extension}`, `{Index}`, `{Width}`, `{Height}`, `{MP}`, and `{ParentFolder}`. The AVIF extension is added automatically.

Strict ratio mode chooses integer dimensions that are exact multiples of the source's reduced ratio. The resulting pixel count is therefore the closest representable value, not necessarily the exact MP target. When strict ratio is off, each dimension is rounded with `round(dimension / DivisibleBy) * DivisibleBy`.

ICC, EXIF, and XMP use AVIF's standard metadata payloads. Parameters, prompt, and workflow are preserved as custom XMP fields; software expecting the original PNG text-chunk locations may not automatically recognize them.

## Requirements

- Windows PowerShell 5.1 or PowerShell 7
- ImageMagick 7 (`magick.exe`)
- libavif (`avifenc.exe`)

No PowerShell modules or other packages are required.

## Tests

Run the dependency-free core tests with:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tests\Core.Tests.ps1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tests\QualityPolicy.Tests.ps1
```
