# Easy Image Converter

A small Windows GUI for repeatable, metadata-aware AVIF, PNG, and WebP conversion with ImageMagick and libavif's `avifenc`.

## Current workflow

- Select and convert multiple images in one batch.
- Resize once from each source image using a floating-point MP target where 1 MP is 1,048,576 pixels.
- Preserve the source aspect ratio to the nearest representable integer-pixel dimensions, or round each dimension to a configurable multiple.
- Apply the target resize always, only when reducing, or only when enlarging.
- Choose Lanczos, Mitchell, Catrom, Triangle, Point, or Box resampling.
- Optionally remove alpha against an explicit background color.
- Explicitly preserve selected ICC, EXIF, and XMP payloads.
- Store PNG `parameters`, `prompt`, and `workflow` text in an Easy Image Converter XMP namespace.
- Encode 8-, 10-, or 12-bit AVIF with explicit codec, speed, jobs, YUV, and SharpYUV settings.
- Encode once at a selected color quality, enforce a strict complete-file byte limit, or combine both policies.
- Name outputs from a template and choose how existing files are handled.
- Choose explicit AVIF, PNG, or WebP output, or Same as original for those input formats.
- Toggle line wrapping in the live conversion log.

The application does not install or modify external tools. Configure `magick.exe` and `avifenc.exe` under **Tools > Settings**. Installations on `PATH` are detected automatically when no saved path exists. Tool paths are saved in `%LOCALAPPDATA%\EasyImageConverter\settings.json`.

## Run

Double-click `Launch.cmd`, or run:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\EasyImageConverter.ps1
```

`100000` bytes means decimal 100 KB. Use `102400` for 100 KiB.

The menu bar provides **File > Select images**, **File > Exit**, **Tools > Settings**, and **Help > About**. The About dialog reads its version from `app-version.json`; release packaging should use the same value as its version source.

AVIF quality, byte limit, depth, YUV, codec, speed, worker jobs, and SharpYUV controls are stored under the **Format** row's **Settings** button. PNG settings provide Adam7 interlacing, zlib compression level 0-9, and Adaptive, None, Sub, Up, Average, or Paeth filtering. WebP settings provide quality, exact lossless encoding, target file size, compression method, filter strength, filter sharpness, and sharp RGB-to-YUV conversion. These saved settings are applied whenever their format is selected explicitly or resolved through Same as original. Resizing always requires re-encoding the resulting pixels; Same as original preserves the file format, not the original compressed byte stream.

For WebP, file-size-only mode performs one ImageMagick encode using the native `webp:target-size` define. The value is decimal kB (100 kB = 100,000 bytes), and the native result is a target rather than a guaranteed maximum. When both WebP quality and file size are enabled, the application first tries the selected quality and, only if it is too large, binary-searches lower qualities for the highest complete output within the requested size. Lossless mode forces exact lossless WebP and disables the lossy file-size and filtering controls.

PNG compression remains lossless at every compression level and filter setting. Higher compression levels generally trade more encoding time for a smaller file. PNG filters transform scanline values before zlib compression without changing the decoded pixels; Adaptive lets the encoder choose a filter rather than forcing one filter for every row.

The quality and byte controls have independent enable checkboxes:

- Quality only encodes once at the selected `--qcolor` value.
- Quality plus maximum bytes tries the selected quality first. It stops if that file fits; otherwise it decreases by the selected search step until a fitting quality brackets the limit, then binary-searches the untested qualities inside that final bracket.
- Maximum bytes only binary-searches qualities 0 through 100 for the highest result within the strict limit.
- Disabling both is rejected because it leaves no encoding-quality policy.

The combined-mode search step defaults to 5 and accepts values from 1 through 100. A step of 1 is a descending linear search; larger steps bracket the limit faster and then use binary refinement. Byte-only mode continues to binary-search the complete 0-100 range. Native ImageMagick and `avifenc` output is merged and streamed into the status log while each command runs.

Filename templates support `{Filename}`, `{Extension}`, `{Index}`, `{Width}`, `{Height}`, `{MP}`, and `{ParentFolder}`. The AVIF extension is added automatically.

Keep ratio mode scales both source dimensions by the same factor and rounds them to the nearest whole pixels. This reaches the requested MP target closely, but exact rational equality is impossible for many resized integer dimensions. When Keep ratio is off, each dimension is rounded with `round(dimension / DivisibleBy) * DivisibleBy`.

Enlarge / Reduce controls whether the MP resize is applied: Always permits either direction, Reduce only leaves sources at or below the target unchanged, and Enlarge only leaves sources at or above the target unchanged.

ICC, EXIF, and XMP use AVIF's standard metadata payloads. Parameters, prompt, and workflow are preserved as custom XMP fields; software expecting the original PNG text-chunk locations may not automatically recognize them.

WebP likewise preserves selected ICC, EXIF, and XMP payloads. Selected parameters, prompt, and workflow text is added to the custom XMP packet because WebP does not provide equivalent arbitrary PNG text chunks.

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
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tests\FormatDispatch.Tests.ps1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tests\PngEncoding.Tests.ps1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tests\WebpEncoding.Tests.ps1
```
