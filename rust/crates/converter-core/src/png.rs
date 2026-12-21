use std::error::Error;
use std::ffi::OsString;
use std::fmt::{self, Display, Formatter};
use std::path::Path;

use crate::{AspectHandling, Dimensions, MetadataSelection, ToolCommand, build_resize_arguments};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PngFilter {
    Adaptive,
    None,
    Sub,
    Up,
    Average,
    Paeth,
}

impl PngFilter {
    fn magick_value(self) -> u8 {
        match self {
            Self::Adaptive => 5,
            Self::None => 0,
            Self::Sub => 1,
            Self::Up => 2,
            Self::Average => 3,
            Self::Paeth => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PngSettings {
    pub interlaced: bool,
    pub compression_level: u8,
    pub filter: PngFilter,
}

impl Default for PngSettings {
    fn default() -> Self {
        Self {
            interlaced: false,
            compression_level: 9,
            filter: PngFilter::Adaptive,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PngCommandError {
    CompressionLevelOutOfRange(u8),
    InvalidDimensions,
}

impl Display for PngCommandError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::CompressionLevelOutOfRange(level) => {
                write!(
                    formatter,
                    "PNG compression level must be between 0 and 9; got {level}"
                )
            }
            Self::InvalidDimensions => formatter.write_str("PNG dimensions must be positive"),
        }
    }
}

impl Error for PngCommandError {}

#[derive(Debug, Clone, Copy)]
pub struct PngCommandOptions<'a> {
    pub dimensions: Dimensions,
    pub resize_required: bool,
    pub aspect_handling: AspectHandling,
    pub resize_filter: &'a str,
    pub background_color: &'a str,
    pub remove_alpha: bool,
    pub metadata: MetadataSelection,
}

pub fn build_png_command(
    magick_path: &Path,
    input_path: &Path,
    output_path: &Path,
    png: &PngSettings,
    options: PngCommandOptions<'_>,
) -> Result<ToolCommand, PngCommandError> {
    if png.compression_level > 9 {
        return Err(PngCommandError::CompressionLevelOutOfRange(
            png.compression_level,
        ));
    }
    if options.dimensions.width == 0 || options.dimensions.height == 0 {
        return Err(PngCommandError::InvalidDimensions);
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
            .map_err(|_| PngCommandError::InvalidDimensions)?,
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
        if png.interlaced { "PNG" } else { "None" },
        "-define",
        &format!("png:compression-level={}", png.compression_level),
        "-define",
        &format!("png:compression-filter={}", png.filter.magick_value()),
    ]));
    arguments.push(output_path.as_os_str().to_owned());

    Ok(ToolCommand {
        program: magick_path.to_path_buf(),
        arguments,
    })
}

fn os_strings<const N: usize>(values: [&str; N]) -> impl Iterator<Item = OsString> {
    values.into_iter().map(OsString::from)
}
