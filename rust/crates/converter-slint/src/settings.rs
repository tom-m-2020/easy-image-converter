use std::env;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const SETTINGS_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppSettings {
    pub version: u32,
    pub magick_path: String,
    pub avifenc_path: String,
    pub output_folder: String,
    pub primary_sort: String,
    pub secondary_sort: String,
    pub output_format: String,
    pub filename_template: String,
    pub collision_policy: String,
    pub target_mode: String,
    pub megapixels: String,
    pub target_width: String,
    pub target_height: String,
    pub target_side: String,
    pub keep_ratio: bool,
    pub aspect_handling: String,
    pub resize_condition: String,
    pub divisible_enabled: bool,
    pub divisible_by: String,
    pub resize_filter: String,
    pub remove_alpha: bool,
    pub background_color: String,
    pub keep_icc: bool,
    pub keep_exif: bool,
    pub keep_xmp: bool,
    pub keep_parameters: bool,
    pub keep_prompt: bool,
    pub keep_workflow: bool,
    pub png_interlaced: bool,
    pub png_compression_level: u8,
    pub png_filter: String,
    pub jpeg_use_estimated_quality: bool,
    pub jpeg_quality: u8,
    pub jpeg_progressive: bool,
    pub jpeg_optimize_huffman: bool,
    pub jpeg_dct_method: String,
    pub jpeg_subsampling: String,
    pub webp_quality: u8,
    pub webp_lossless: bool,
    pub webp_target_size_enabled: bool,
    pub webp_target_size_kb: u32,
    pub webp_method: u8,
    pub webp_filter_strength: u8,
    pub webp_filter_sharpness: u8,
    pub webp_use_sharp_yuv: bool,
    pub avif_quality_enabled: bool,
    pub avif_quality: u8,
    pub avif_maximum_bytes_enabled: bool,
    pub avif_maximum_bytes: String,
    pub avif_search_step: u8,
    pub avif_reuse_previous_quality: bool,
    pub avif_depth: String,
    pub avif_yuv: String,
    pub avif_codec: String,
    pub avif_speed: u8,
    pub avif_jobs: String,
    pub avif_sharp_yuv: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            magick_path: "magick.exe".into(),
            avifenc_path: "avifenc.exe".into(),
            output_folder: String::new(),
            primary_sort: "File name".into(),
            secondary_sort: "File size".into(),
            output_format: "PNG - Portable Network Graphics".into(),
            filename_template: "{Filename}".into(),
            collision_policy: "Add number".into(),
            target_mode: "Megapixels".into(),
            megapixels: "1.00".into(),
            target_width: "1024".into(),
            target_height: "1024".into(),
            target_side: "1024".into(),
            keep_ratio: true,
            aspect_handling: "Stretch".into(),
            resize_condition: "Always".into(),
            divisible_enabled: false,
            divisible_by: "8".into(),
            resize_filter: "Lanczos".into(),
            remove_alpha: false,
            background_color: "white".into(),
            keep_icc: true,
            keep_exif: true,
            keep_xmp: true,
            keep_parameters: true,
            keep_prompt: true,
            keep_workflow: true,
            png_interlaced: false,
            png_compression_level: 9,
            png_filter: "Adaptive".into(),
            jpeg_use_estimated_quality: false,
            jpeg_quality: 85,
            jpeg_progressive: false,
            jpeg_optimize_huffman: true,
            jpeg_dct_method: "Default".into(),
            jpeg_subsampling: "Automatic".into(),
            webp_quality: 75,
            webp_lossless: false,
            webp_target_size_enabled: false,
            webp_target_size_kb: 100,
            webp_method: 4,
            webp_filter_strength: 60,
            webp_filter_sharpness: 0,
            webp_use_sharp_yuv: false,
            avif_quality_enabled: true,
            avif_quality: 60,
            avif_maximum_bytes_enabled: false,
            avif_maximum_bytes: "100000".into(),
            avif_search_step: 5,
            avif_reuse_previous_quality: false,
            avif_depth: "10".into(),
            avif_yuv: "420".into(),
            avif_codec: "aom".into(),
            avif_speed: 0,
            avif_jobs: "all".into(),
            avif_sharp_yuv: true,
        }
    }
}

#[derive(Debug)]
pub enum SettingsError {
    MissingConfigurationDirectory,
    Io(io::Error),
    Json(serde_json::Error),
    UnsupportedVersion(u32),
}

impl Display for SettingsError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingConfigurationDirectory => {
                formatter.write_str("could not determine the user configuration directory")
            }
            Self::Io(error) => Display::fmt(error, formatter),
            Self::Json(error) => Display::fmt(error, formatter),
            Self::UnsupportedVersion(version) => {
                write!(formatter, "unsupported settings version {version}")
            }
        }
    }
}

impl Error for SettingsError {}

impl From<io::Error> for SettingsError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for SettingsError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

pub fn settings_path() -> Result<PathBuf, SettingsError> {
    if let Some(path) = env::var_os("APPDATA") {
        return Ok(PathBuf::from(path)
            .join("EasyImageConverter")
            .join("settings.json"));
    }
    if let Some(path) = env::var_os("XDG_CONFIG_HOME") {
        return Ok(PathBuf::from(path)
            .join("easy-image-converter")
            .join("settings.json"));
    }
    if let Some(path) = env::var_os("HOME") {
        return Ok(PathBuf::from(path)
            .join(".config")
            .join("easy-image-converter")
            .join("settings.json"));
    }
    Err(SettingsError::MissingConfigurationDirectory)
}

pub fn load(path: &Path) -> Result<AppSettings, SettingsError> {
    if !path.exists() {
        return Ok(AppSettings::default());
    }
    let settings: AppSettings = serde_json::from_reader(BufReader::new(File::open(path)?))?;
    if settings.version != SETTINGS_VERSION {
        return Err(SettingsError::UnsupportedVersion(settings.version));
    }
    Ok(settings)
}

pub fn save(path: &Path, settings: &AppSettings) -> Result<(), SettingsError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let writer = BufWriter::new(File::create(path)?);
    serde_json::to_writer_pretty(writer, settings)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_through_json() {
        let expected = AppSettings {
            png_filter: "Paeth".into(),
            remove_alpha: true,
            ..AppSettings::default()
        };

        let json = serde_json::to_string(&expected).unwrap();
        let actual: AppSettings = serde_json::from_str(&json).unwrap();

        assert_eq!(actual, expected);
    }

    #[test]
    fn missing_fields_receive_defaults() {
        let settings: AppSettings = serde_json::from_str(r#"{"version":1}"#).unwrap();
        assert_eq!(settings.png_compression_level, 9);
        assert_eq!(settings.resize_filter, "Lanczos");
        assert_eq!(settings.primary_sort, "File name");
        assert_eq!(settings.secondary_sort, "File size");
    }
}
