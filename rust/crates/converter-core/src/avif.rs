use std::error::Error;
use std::ffi::OsString;
use std::fmt::{self, Display, Formatter};
use std::path::Path;

use crate::{AspectHandling, Dimensions, ToolCommand, build_resize_arguments};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvifYuv {
    Yuv444,
    Yuv422,
    Yuv420,
    Yuv400,
}

impl AvifYuv {
    fn value(self) -> &'static str {
        match self {
            Self::Yuv444 => "444",
            Self::Yuv422 => "422",
            Self::Yuv420 => "420",
            Self::Yuv400 => "400",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvifSettings {
    pub codec: String,
    pub speed: u8,
    pub jobs: String,
    pub depth: u8,
    pub yuv: AvifYuv,
    pub sharp_yuv: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvifRateControl {
    Quality(u8),
    TargetSize(u64),
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AvifMetadataFiles<'a> {
    pub icc: Option<&'a Path>,
    pub exif: Option<&'a Path>,
    pub xmp: Option<&'a Path>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AvifCommandError {
    QualityOutOfRange(u8),
    InvalidTargetSize,
    InvalidDepth(u8),
    InvalidSpeed(u8),
    EmptyCodec,
    EmptyJobs,
    InvalidDimensions,
}

impl Display for AvifCommandError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::QualityOutOfRange(value) => {
                write!(
                    formatter,
                    "AVIF color quality must be between 0 and 100; got {value}"
                )
            }
            Self::InvalidTargetSize => formatter.write_str("AVIF target size must be positive"),
            Self::InvalidDepth(value) => {
                write!(formatter, "AVIF depth must be 8, 10, or 12; got {value}")
            }
            Self::InvalidSpeed(value) => {
                write!(
                    formatter,
                    "AVIF speed must be between 0 and 10; got {value}"
                )
            }
            Self::EmptyCodec => formatter.write_str("AVIF codec cannot be empty"),
            Self::EmptyJobs => formatter.write_str("AVIF worker jobs cannot be empty"),
            Self::InvalidDimensions => formatter.write_str("AVIF dimensions must be positive"),
        }
    }
}

impl Error for AvifCommandError {}

pub fn build_avif_command(
    avifenc_path: &Path,
    input_path: &Path,
    output_path: &Path,
    settings: &AvifSettings,
    rate_control: AvifRateControl,
    metadata: AvifMetadataFiles<'_>,
) -> Result<ToolCommand, AvifCommandError> {
    if !matches!(settings.depth, 8 | 10 | 12) {
        return Err(AvifCommandError::InvalidDepth(settings.depth));
    }
    if settings.speed > 10 {
        return Err(AvifCommandError::InvalidSpeed(settings.speed));
    }
    if settings.codec.trim().is_empty() {
        return Err(AvifCommandError::EmptyCodec);
    }
    if settings.jobs.trim().is_empty() {
        return Err(AvifCommandError::EmptyJobs);
    }

    let mut arguments = os_strings([
        "--codec",
        settings.codec.as_str(),
        "--speed",
        &settings.speed.to_string(),
        "--jobs",
        settings.jobs.as_str(),
        "--depth",
        &settings.depth.to_string(),
        "--yuv",
        settings.yuv.value(),
    ])
    .collect::<Vec<_>>();
    if settings.sharp_yuv && settings.yuv == AvifYuv::Yuv420 {
        arguments.push("--sharpyuv".into());
    }
    arguments.extend(os_strings([
        "--ignore-icc",
        "--ignore-exif",
        "--ignore-xmp",
    ]));
    for (option, path) in [
        ("--icc", metadata.icc),
        ("--exif", metadata.exif),
        ("--xmp", metadata.xmp),
    ] {
        if let Some(path) = path {
            arguments.push(option.into());
            arguments.push(path.as_os_str().to_owned());
        }
    }
    match rate_control {
        AvifRateControl::Quality(quality) => {
            if quality > 100 {
                return Err(AvifCommandError::QualityOutOfRange(quality));
            }
            arguments.extend(os_strings(["--qcolor", &quality.to_string()]));
        }
        AvifRateControl::TargetSize(bytes) => {
            if bytes == 0 {
                return Err(AvifCommandError::InvalidTargetSize);
            }
            arguments.extend(os_strings(["--target-size", &bytes.to_string()]));
        }
    }
    arguments.push("--".into());
    arguments.push(input_path.as_os_str().to_owned());
    arguments.push(output_path.as_os_str().to_owned());
    Ok(ToolCommand {
        program: avifenc_path.to_path_buf(),
        arguments,
    })
}

#[derive(Debug, Clone, Copy)]
pub struct AvifIntermediateOptions<'a> {
    pub dimensions: Dimensions,
    pub resize_required: bool,
    pub aspect_handling: AspectHandling,
    pub resize_filter: &'a str,
    pub background_color: &'a str,
    pub remove_alpha: bool,
}

pub fn build_avif_intermediate_command(
    magick_path: &Path,
    input_path: &Path,
    output_path: &Path,
    options: AvifIntermediateOptions<'_>,
) -> Result<ToolCommand, AvifCommandError> {
    if options.dimensions.width == 0 || options.dimensions.height == 0 {
        return Err(AvifCommandError::InvalidDimensions);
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
            .map_err(|_| AvifCommandError::InvalidDimensions)?,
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
    arguments.push(output_path.as_os_str().to_owned());
    Ok(ToolCommand {
        program: magick_path.to_path_buf(),
        arguments,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualitySearchDecision {
    Test(u8),
    Finished(u8),
    NoFit,
}

#[derive(Debug, Clone)]
pub struct AvifQualitySearch {
    step: u8,
    maximum_bytes: u64,
    maximum_quality: u8,
    probe_higher: bool,
    fitting: Option<u8>,
    oversized: Option<u8>,
}

impl AvifQualitySearch {
    pub fn new(step: u8, maximum_bytes: u64) -> Result<Self, &'static str> {
        if step == 0 {
            return Err("AVIF search step must be positive");
        }
        if maximum_bytes == 0 {
            return Err("AVIF maximum bytes must be positive");
        }
        Ok(Self {
            step,
            maximum_bytes,
            maximum_quality: 100,
            probe_higher: false,
            fitting: None,
            oversized: None,
        })
    }

    pub fn adaptive(
        step: u8,
        maximum_bytes: u64,
        maximum_quality: u8,
    ) -> Result<Self, &'static str> {
        if maximum_quality > 100 {
            return Err("AVIF maximum quality must be between 0 and 100");
        }
        let mut search = Self::new(step, maximum_bytes)?;
        search.maximum_quality = maximum_quality;
        search.probe_higher = true;
        Ok(search)
    }

    pub fn record(&mut self, quality: u8, bytes: u64) -> QualitySearchDecision {
        if bytes <= self.maximum_bytes {
            self.fitting = Some(self.fitting.map_or(quality, |value| value.max(quality)));
            let Some(oversized) = self.oversized else {
                if !self.probe_higher || quality >= self.maximum_quality {
                    return QualitySearchDecision::Finished(quality);
                }
                return QualitySearchDecision::Test(
                    quality.saturating_add(self.step).min(self.maximum_quality),
                );
            };
            let fitting = self.fitting.unwrap_or(quality);
            if oversized <= fitting + 1 {
                return QualitySearchDecision::Finished(fitting);
            }
            return QualitySearchDecision::Test(fitting + (oversized - fitting) / 2);
        }

        self.oversized = Some(self.oversized.map_or(quality, |value| value.min(quality)));
        if let Some(fitting) = self.fitting {
            let oversized = self.oversized.unwrap_or(quality);
            if oversized <= fitting + 1 {
                return QualitySearchDecision::Finished(fitting);
            }
            return QualitySearchDecision::Test(fitting + (oversized - fitting) / 2);
        }
        if quality == 0 {
            return QualitySearchDecision::NoFit;
        }
        QualitySearchDecision::Test(quality.saturating_sub(self.step))
    }
}

fn os_strings<const N: usize>(values: [&str; N]) -> impl Iterator<Item = OsString> {
    values.into_iter().map(OsString::from)
}
