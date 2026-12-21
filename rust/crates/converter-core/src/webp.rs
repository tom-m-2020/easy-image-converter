use std::error::Error;
use std::ffi::OsString;
use std::fmt::{self, Display, Formatter};
use std::path::Path;

use crate::{AspectHandling, Dimensions, MetadataSelection, ToolCommand, build_resize_arguments};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebpSettings {
    pub quality: u8,
    pub lossless: bool,
    pub target_size_bytes: Option<u64>,
    pub method: u8,
    pub filter_strength: u8,
    pub filter_sharpness: u8,
    pub use_sharp_yuv: bool,
}

impl Default for WebpSettings {
    fn default() -> Self {
        Self {
            quality: 75,
            lossless: false,
            target_size_bytes: None,
            method: 4,
            filter_strength: 60,
            filter_sharpness: 0,
            use_sharp_yuv: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebpCommandError {
    QualityOutOfRange(u8),
    InvalidTargetSize,
    MethodOutOfRange(u8),
    FilterStrengthOutOfRange(u8),
    FilterSharpnessOutOfRange(u8),
    InvalidDimensions,
}

impl Display for WebpCommandError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::QualityOutOfRange(value) => {
                write!(
                    formatter,
                    "WebP quality must be between 0 and 100; got {value}"
                )
            }
            Self::InvalidTargetSize => formatter.write_str("WebP target size must be positive"),
            Self::MethodOutOfRange(value) => {
                write!(
                    formatter,
                    "WebP method must be between 0 and 6; got {value}"
                )
            }
            Self::FilterStrengthOutOfRange(value) => write!(
                formatter,
                "WebP filter strength must be between 0 and 100; got {value}"
            ),
            Self::FilterSharpnessOutOfRange(value) => write!(
                formatter,
                "WebP filter sharpness must be between 0 and 7; got {value}"
            ),
            Self::InvalidDimensions => formatter.write_str("WebP dimensions must be positive"),
        }
    }
}

impl Error for WebpCommandError {}

#[derive(Debug, Clone, Copy)]
pub struct WebpCommandOptions<'a> {
    pub dimensions: Dimensions,
    pub resize_required: bool,
    pub aspect_handling: AspectHandling,
    pub resize_filter: &'a str,
    pub background_color: &'a str,
    pub remove_alpha: bool,
    pub metadata: MetadataSelection,
}

pub fn build_webp_command(
    magick_path: &Path,
    input_path: &Path,
    output_path: &Path,
    settings: &WebpSettings,
    options: WebpCommandOptions<'_>,
) -> Result<ToolCommand, WebpCommandError> {
    if settings.quality > 100 {
        return Err(WebpCommandError::QualityOutOfRange(settings.quality));
    }
    if settings.target_size_bytes == Some(0) {
        return Err(WebpCommandError::InvalidTargetSize);
    }
    if settings.method > 6 {
        return Err(WebpCommandError::MethodOutOfRange(settings.method));
    }
    if settings.filter_strength > 100 {
        return Err(WebpCommandError::FilterStrengthOutOfRange(
            settings.filter_strength,
        ));
    }
    if settings.filter_sharpness > 7 {
        return Err(WebpCommandError::FilterSharpnessOutOfRange(
            settings.filter_sharpness,
        ));
    }
    if options.dimensions.width == 0 || options.dimensions.height == 0 {
        return Err(WebpCommandError::InvalidDimensions);
    }

    let mut arguments = vec![input_path.as_os_str().to_owned()];
    arguments.extend(os_strings(["-filter", options.resize_filter]));
    if options.resize_required {
        arguments.extend(
            build_resize_arguments(
                options.aspect_handling,
                options.dimensions,
                options.background_color,
            )
            .map_err(|_| WebpCommandError::InvalidDimensions)?,
        );
    }
    if options.remove_alpha {
        arguments.extend(os_strings([
            "-background",
            options.background_color,
            "-alpha",
            "remove",
            "-alpha",
            "off",
        ]));
    }
    arguments.extend(options.metadata.magick_removal_arguments());
    arguments.extend(os_strings(["-quality", &settings.quality.to_string()]));
    for define in [
        format!("webp:lossless={}", settings.lossless),
        format!("webp:method={}", settings.method),
        format!("webp:filter-strength={}", settings.filter_strength),
        format!("webp:filter-sharpness={}", settings.filter_sharpness),
        format!("webp:use-sharp-yuv={}", settings.use_sharp_yuv),
    ] {
        arguments.extend([OsString::from("-define"), OsString::from(define)]);
    }
    if let Some(bytes) = settings.target_size_bytes {
        arguments.extend([
            OsString::from("-define"),
            OsString::from(format!("webp:target-size={bytes}")),
        ]);
    }
    arguments.push(output_path.as_os_str().to_owned());
    Ok(ToolCommand {
        program: magick_path.to_path_buf(),
        arguments,
    })
}

fn os_strings<const N: usize>(values: [&str; N]) -> impl Iterator<Item = OsString> {
    values.into_iter().map(OsString::from)
}
