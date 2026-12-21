# Easy Image Converter

A small Windows GUI for repeatable, metadata-aware AVIF, JPEG, PNG, and WebP conversion with ImageMagick and libavif's `avifenc`.

## Current workflow

- Select and convert multiple images in one batch.
- Resize once from each source image using Megapixels, Width x Height, Width, Height, Longest side, or Shortest side targets.
- Place the source into the calculated frame by stretching, center-cropping, or padding while optionally rounding both frame dimensions to a configurable multiple.
- Apply the target resize always, only when reducing, or only when enlarging.
- Choose Lanczos, Mitchell, Catrom, Triangle, Point, or Box resampling.
- Optionally remove alpha against an explicit background color.
- Explicitly preserve selected ICC, EXIF, and XMP payloads.
- Store PNG `parameters`, `prompt`, and `workflow` text in an Easy Image Converter XMP namespace.
- Encode 8-, 10-, or 12-bit AVIF with explicit codec, speed, jobs, YUV, and SharpYUV settings.
- Encode once at a selected color quality, enforce a strict complete-file byte limit, or combine both policies.
- Name outputs from a template and choose how existing files are handled.
- Choose explicit AVIF, JPEG, PNG, or WebP output, or Same as original for those input formats.
- Toggle line wrapping in the live conversion log.

The application does not install or modify external tools. Configure `magick.exe` and `avifenc.exe` under **Tools > Settings**. Installations on `PATH` are detected automatically when no saved path exists. Tool paths are saved in `%LOCALAPPDATA%\EasyImageConverter\settings.json`.

## Run

Double-click `Launch.cmd`, or run:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\EasyImageConverter.ps1
```

`100000` bytes means decimal 100 KB. Use `102400` for 100 KiB.

The menu bar provides **File > Select images**, **File > Exit**, **Tools > Settings**, and **Help > About**. The About dialog reads its version from `app-version.json`; release packaging should use the same value as its version source.

AVIF quality, byte limit, depth, YUV, codec, speed, worker jobs, and SharpYUV controls are stored under the **Format** row's **Settings** button. JPEG settings provide explicit or estimated quality, progressive encoding, Huffman-table optimization, DCT method, and chroma subsampling. PNG settings provide Adam7 interlacing, zlib compression level 0-9, and Adaptive, None, Sub, Up, Average, or Paeth filtering. WebP settings provide quality, exact lossless encoding, target file size, compression method, filter strength, filter sharpness, and sharp RGB-to-YUV conversion. These saved settings are applied whenever their format is selected explicitly or resolved through Same as original. Resizing always requires re-encoding the resulting pixels; Same as original preserves the file format, not the original compressed byte stream.

JPEG Estimated when possible mode omits ImageMagick's `-quality` option so it can estimate quality from the source when available and otherwise use its default. Automatic subsampling likewise leaves the choice to ImageMagick. The global ICC, EXIF, XMP, parameters, prompt, and workflow selections apply to JPEG as they do to the other formats.

For WebP, file-size-only mode performs one ImageMagick encode using the native `webp:target-size` define. The value is decimal kB (100 kB = 100,000 bytes), and the native result is a target rather than a guaranteed maximum. When both WebP quality and file size are enabled, the application first tries the selected quality and, only if it is too large, binary-searches lower qualities for the highest complete output within the requested size. Lossless mode forces exact lossless WebP and disables the lossy file-size and filtering controls.

PNG compression remains lossless at every compression level and filter setting. Higher compression levels generally trade more encoding time for a smaller file. PNG filters transform scanline values before zlib compression without changing the decoded pixels; Adaptive lets the encoder choose a filter rather than forcing one filter for every row.

The quality and byte controls have independent enable checkboxes:

- Quality only encodes once at the selected `--qcolor` value.
- Quality plus maximum bytes tries the selected quality first. It stops if that file fits; otherwise it decreases by the selected search step until a fitting quality brackets the limit, then binary-searches the untested qualities inside that final bracket.
- Maximum bytes only binary-searches qualities 0 through 100 for the highest result within the strict limit.
- Disabling both is rejected because it leaves no encoding-quality policy.

The combined-mode search step defaults to 5 and accepts values from 1 through 100. A step of 1 is a descending linear search; larger steps bracket the limit faster and then use binary refinement. Byte-only mode continues to binary-search the complete 0-100 range. Native ImageMagick and `avifenc` output is merged and streamed into the status log while each command runs.

Filename templates support `{Filename}`, `{Extension}`, `{Index}`, `{Width}`, `{Height}`, `{MP}`, and `{ParentFolder}`. The AVIF extension is added automatically.

Megapixels mode defines 1 MP as 1,048,576 pixels and derives a source-proportional frame near that area. Width and Height derive the unspecified dimension from each source ratio. Longest side and Shortest side scale the corresponding source dimension to the requested length. Width x Height creates an explicit fixed frame for every image in the batch.

Aspect handling controls how pixels enter the final frame: Stretch resizes directly and may distort the image; Crop preserves the source proportion, covers the frame, and crops excess pixels from the center; Pad preserves the source proportion, fits inside the frame, and fills the remaining canvas with the Background / pad color. Optional divisibility rounds both final frame dimensions with `round(dimension / DivisibleBy) * DivisibleBy` before aspect handling.

In Width x Height mode, Lock width/height ratio is a UI value lock rather than an encoding policy. The first selected image initializes the two fields. Enabling the lock captures the displayed target ratio, after which editing either dimension recalculates the other. Crop, Pad, or Stretch still determines how every batch source is placed into that shared frame.

Enlarge / Reduce controls whether the MP resize is applied: Always permits either direction, Reduce only leaves sources at or below the target unchanged, and Enlarge only leaves sources at or above the target unchanged.

ICC, EXIF, and XMP use AVIF's standard metadata payloads. Parameters, prompt, and workflow are preserved as custom XMP fields; software expecting the original PNG text-chunk locations may not automatically recognize them.

WebP likewise preserves selected ICC, EXIF, and XMP payloads. Selected parameters, prompt, and workflow text is added to the custom XMP packet because WebP does not provide equivalent arbitrary PNG text chunks.

## Requirements

- Windows PowerShell 5.1 or PowerShell 7
- ImageMagick 7 (`magick.exe`)
- libavif (`avifenc.exe`)

No PowerShell modules or other packages are required.

## License

Easy Image Converter's original source code and assets are available under the permissive [MIT License](LICENSE). Third-party libraries and optionally bundled conversion tools remain under their respective licenses.

## Rust portable package

The Rust application resolves external tools in this order:

1. `tools\imagemagick\magick.exe` or `tools\libavif\avifenc.exe` beside the packaged application.
2. The executable path saved under **Tools > Settings**.
3. `magick.exe` or `avifenc.exe` on the system `PATH`.

If a tool is unavailable, the first window explains what is missing, what feature requires it, and where to configure it. ImageMagick is required for every conversion; `avifenc` is required only for AVIF output.

Build and test an unbundled portable directory with:

```powershell
cd .\rust
.\build-portable.ps1
```

The script reads the package version from `app-version.json`, runs formatting checks, tests, Clippy, and a release build, then creates `rust\dist\EasyImageConverter-<version>-windows-x64`. It copies the release executable, README, and version document and runs the packaged executable from a temporary directory outside the repository.

To include complete tool distributions, use:

```powershell
.\build-portable.ps1 -BundleTools `
    -MagickDirectory C:\path\to\ImageMagick `
    -AvifEncDirectory C:\path\to\libavif
```

When explicit directories are omitted, the script tries the saved Rust and legacy PowerShell settings. The directory must contain its executable at the top level. A WindowsApps ImageMagick alias is rejected because it is not a self-contained portable distribution. Bundling copies each complete directory so adjacent DLLs, configuration, and codec modules are retained.

## Tests

Run the dependency-free core tests with:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tests\Core.Tests.ps1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tests\QualityPolicy.Tests.ps1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tests\FormatDispatch.Tests.ps1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tests\JpegEncoding.Tests.ps1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tests\PngEncoding.Tests.ps1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tests\WebpEncoding.Tests.ps1
```
