use std::error::Error;
use std::ffi::OsString;
use std::fmt::{self, Display, Formatter};
use std::path::Path;

use crate::{AspectHandling, Dimensions, MetadataSelection, ToolCommand, build_resize_arguments};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JpegQualityMode {
    Explicit,
    EstimatedWhenPossible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JpegDctMethod {
    Default,
    Fastest,
    Float,
    IFast,
    ISlow,
}

impl JpegDctMethod {
    fn magick_value(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Fastest => "fastest",
            Self::Float => "float",
            Self::IFast => "ifast",
            Self::ISlow => "islow",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JpegSubsampling {
    Automatic,
    Yuv444,
    Yuv422,
    Yuv420,
}

impl JpegSubsampling {
    fn magick_value(self) -> Option<&'static str> {
        match self {
            Self::Automatic => None,
            Self::Yuv444 => Some("4:4:4"),
            Self::Yuv422 => Some("4:2:2"),
            Self::Yuv420 => Some("4:2:0"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JpegSettings {
    pub quality_mode: JpegQualityMode,
    pub quality: u16,
    pub progressive: bool,
    pub optimize_huffman: bool,
    pub dct_method: JpegDctMethod,
    pub subsampling: JpegSubsampling,
}

impl Default for JpegSettings {
    fn default() -> Self {
        Self {
            quality_mode: JpegQualityMode::Explicit,
            quality: 85,
            progressive: false,
            optimize_huffman: true,
            dct_method: JpegDctMethod::Default,
            subsampling: JpegSubsampling::Automatic,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JpegCommandError {
    QualityOutOfRange(u16),
    InvalidDimensions,
}

impl Display for JpegCommandError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::QualityOutOfRange(quality) => {
                write!(
                    formatter,
                    "JPEG quality must be between 1 and 100; got {quality}"
                )
            }
            Self::InvalidDimensions => formatter.write_str("JPEG dimensions must be positive"),
        }
    }
}

impl Error for JpegCommandError {}

#[derive(Debug, Clone, Copy)]
pub struct JpegCommandOptions<'a> {
    pub dimensions: Dimensions,
    pub resize_required: bool,
    pub aspect_handling: AspectHandling,
    pub resize_filter: &'a str,
    pub background_color: &'a str,
    pub remove_alpha: bool,
    pub metadata: MetadataSelection,
}

pub fn build_jpeg_command(
    magick_path: &Path,
    input_path: &Path,
    output_path: &Path,
    settings: &JpegSettings,
    options: JpegCommandOptions<'_>,
) -> Result<ToolCommand, JpegCommandError> {
    if !(1..=100).contains(&settings.quality) {
        return Err(JpegCommandError::QualityOutOfRange(settings.quality));
    }
    if options.dimensions.width == 0 || options.dimensions.height == 0 {
        return Err(JpegCommandError::InvalidDimensions);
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
            .map_err(|_| JpegCommandError::InvalidDimensions)?,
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
    arguments.extend(os_strings([
        "-interlace",
        if settings.progressive {
            "Plane"
        } else {
            "None"
        },
        "-define",
        if settings.optimize_huffman {
            "jpeg:optimize-coding=true"
        } else {
            "jpeg:optimize-coding=false"
        },
        "-define",
        &format!("jpeg:dct-method={}", settings.dct_method.magick_value()),
    ]));

    if let Some(value) = settings.subsampling.magick_value() {
        arguments.extend(os_strings(["-sampling-factor", value]));
    }

    if settings.quality_mode == JpegQualityMode::Explicit {
        arguments.extend(os_strings(["-quality", &settings.quality.to_string()]));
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
