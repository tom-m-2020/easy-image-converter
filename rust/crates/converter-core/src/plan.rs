use std::collections::HashSet;
use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::fmt::{self, Display, Formatter};
use std::path::{Path, PathBuf};

use crate::{
    AspectHandling, Dimensions, JpegCommandOptions, JpegSettings, MetadataSelection,
    PngCommandOptions, PngSettings, ResizeCondition, ResizeError, TargetSize, ToolCommand,
    WebpCommandOptions, WebpSettings, build_jpeg_command, build_png_command, build_webp_command,
    calculate_resize_plan, should_resize,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollisionPolicy {
    Overwrite,
    Skip,
    AddNumber,
}

#[derive(Debug, Clone)]
pub struct PngPlanSettings<'a> {
    pub magick_path: &'a Path,
    pub output_directory: &'a Path,
    pub filename_template: &'a str,
    pub collision_policy: CollisionPolicy,
    pub target_size: TargetSize,
    pub divisible_by: Option<u32>,
    pub aspect_handling: AspectHandling,
    pub resize_condition: ResizeCondition,
    pub resize_filter: &'a str,
    pub background_color: &'a str,
    pub remove_alpha: bool,
    pub png: PngSettings,
    pub metadata: MetadataSelection,
}

#[derive(Debug, Clone)]
pub struct JpegPlanSettings<'a> {
    pub magick_path: &'a Path,
    pub output_directory: &'a Path,
    pub filename_template: &'a str,
    pub collision_policy: CollisionPolicy,
    pub target_size: TargetSize,
    pub divisible_by: Option<u32>,
    pub aspect_handling: AspectHandling,
    pub resize_condition: ResizeCondition,
    pub resize_filter: &'a str,
    pub background_color: &'a str,
    pub remove_alpha: bool,
    pub jpeg: JpegSettings,
    pub metadata: MetadataSelection,
}

#[derive(Debug, Clone)]
pub struct WebpPlanSettings<'a> {
    pub magick_path: &'a Path,
    pub output_directory: &'a Path,
    pub filename_template: &'a str,
    pub collision_policy: CollisionPolicy,
    pub target_size: TargetSize,
    pub divisible_by: Option<u32>,
    pub aspect_handling: AspectHandling,
    pub resize_condition: ResizeCondition,
    pub resize_filter: &'a str,
    pub background_color: &'a str,
    pub remove_alpha: bool,
    pub webp: WebpSettings,
    pub metadata: MetadataSelection,
}

#[derive(Debug, Clone)]
pub struct AvifPlanSettings<'a> {
    pub output_directory: &'a Path,
    pub filename_template: &'a str,
    pub collision_policy: CollisionPolicy,
    pub target_size: TargetSize,
    pub divisible_by: Option<u32>,
    pub aspect_handling: AspectHandling,
    pub resize_condition: ResizeCondition,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvifPlan {
    pub input_path: PathBuf,
    pub output_path: PathBuf,
    pub dimensions: Dimensions,
    pub resize_required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionPlan {
    pub input_path: PathBuf,
    pub output_path: PathBuf,
    pub dimensions: Dimensions,
    pub resize_required: bool,
    pub command: ToolCommand,
    pub oversized_fallback: Option<OversizedFallback>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OversizedFallback {
    pub target_bytes: u64,
    pub command: ToolCommand,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    EmptyFilename,
    MissingFilename,
    MissingParentFolder,
    Resize(ResizeError),
    Png(String),
    Jpeg(String),
    Webp(String),
}

impl Display for PlanError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyFilename => {
                formatter.write_str("the filename template produced an empty filename")
            }
            Self::MissingFilename => formatter.write_str("the input path has no filename"),
            Self::MissingParentFolder => formatter.write_str("the input path has no parent folder"),
            Self::Resize(error) => Display::fmt(error, formatter),
            Self::Png(error) => formatter.write_str(error),
            Self::Jpeg(error) => formatter.write_str(error),
            Self::Webp(error) => formatter.write_str(error),
        }
    }
}

pub fn build_webp_plan(
    input_path: &Path,
    source: Dimensions,
    index: usize,
    settings: &WebpPlanSettings<'_>,
    reserved_paths: &mut HashSet<PathBuf>,
) -> Result<Option<ConversionPlan>, PlanError> {
    let calculated = calculate_resize_plan(source, settings.target_size, settings.divisible_by)
        .map_err(PlanError::Resize)?;
    let resize_required = settings.target_size != TargetSize::Original
        && should_resize(
            source,
            calculated,
            settings.aspect_handling,
            settings.resize_condition,
        )
        .map_err(PlanError::Resize)?;
    let dimensions = if resize_required { calculated } else { source };
    let filename = output_filename(
        settings.filename_template,
        input_path,
        index,
        dimensions,
        "webp",
    )?;
    let Some(output_path) = resolve_output_path(
        settings.output_directory,
        &filename,
        settings.collision_policy,
        reserved_paths,
    ) else {
        return Ok(None);
    };
    reserved_paths.insert(output_path.clone());

    let mut initial_settings = settings.webp.clone();
    let target_bytes = initial_settings.target_size_bytes.take();
    let command = build_webp_command(
        settings.magick_path,
        input_path,
        &output_path,
        &initial_settings,
        WebpCommandOptions {
            dimensions,
            resize_required,
            aspect_handling: settings.aspect_handling,
            resize_filter: settings.resize_filter,
            background_color: settings.background_color,
            remove_alpha: settings.remove_alpha,
            metadata: settings.metadata,
        },
    )
    .map_err(|error| PlanError::Webp(error.to_string()))?;
    let oversized_fallback = target_bytes
        .map(|target_bytes| {
            build_webp_command(
                settings.magick_path,
                input_path,
                &output_path,
                &settings.webp,
                WebpCommandOptions {
                    dimensions,
                    resize_required,
                    aspect_handling: settings.aspect_handling,
                    resize_filter: settings.resize_filter,
                    background_color: settings.background_color,
                    remove_alpha: settings.remove_alpha,
                    metadata: settings.metadata,
                },
            )
            .map(|command| OversizedFallback {
                target_bytes,
                command,
            })
        })
        .transpose()
        .map_err(|error| PlanError::Webp(error.to_string()))?;

    Ok(Some(ConversionPlan {
        input_path: input_path.to_path_buf(),
        output_path,
        dimensions,
        resize_required,
        command,
        oversized_fallback,
    }))
}

pub fn build_jpeg_plan(
    input_path: &Path,
    source: Dimensions,
    index: usize,
    settings: &JpegPlanSettings<'_>,
    reserved_paths: &mut HashSet<PathBuf>,
) -> Result<Option<ConversionPlan>, PlanError> {
    let calculated = calculate_resize_plan(source, settings.target_size, settings.divisible_by)
        .map_err(PlanError::Resize)?;
    let resize_required = settings.target_size != TargetSize::Original
        && should_resize(
            source,
            calculated,
            settings.aspect_handling,
            settings.resize_condition,
        )
        .map_err(PlanError::Resize)?;
    let dimensions = if resize_required { calculated } else { source };
    let filename = output_filename(
        settings.filename_template,
        input_path,
        index,
        dimensions,
        "jpg",
    )?;
    let Some(output_path) = resolve_output_path(
        settings.output_directory,
        &filename,
        settings.collision_policy,
        reserved_paths,
    ) else {
        return Ok(None);
    };
    reserved_paths.insert(output_path.clone());

    let command = build_jpeg_command(
        settings.magick_path,
        input_path,
        &output_path,
        &settings.jpeg,
        JpegCommandOptions {
            dimensions,
            resize_required,
            aspect_handling: settings.aspect_handling,
            resize_filter: settings.resize_filter,
            background_color: settings.background_color,
            remove_alpha: settings.remove_alpha,
            metadata: settings.metadata,
        },
    )
    .map_err(|error| PlanError::Jpeg(error.to_string()))?;

    Ok(Some(ConversionPlan {
        input_path: input_path.to_path_buf(),
        output_path,
        dimensions,
        resize_required,
        command,
        oversized_fallback: None,
    }))
}

impl Error for PlanError {}

pub fn build_avif_plan(
    input_path: &Path,
    source: Dimensions,
    index: usize,
    settings: &AvifPlanSettings<'_>,
    reserved_paths: &mut HashSet<PathBuf>,
) -> Result<Option<AvifPlan>, PlanError> {
    let calculated = calculate_resize_plan(source, settings.target_size, settings.divisible_by)
        .map_err(PlanError::Resize)?;
    let resize_required = settings.target_size != TargetSize::Original
        && should_resize(
            source,
            calculated,
            settings.aspect_handling,
            settings.resize_condition,
        )
        .map_err(PlanError::Resize)?;
    let dimensions = if resize_required { calculated } else { source };
    let filename = output_filename(
        settings.filename_template,
        input_path,
        index,
        dimensions,
        "avif",
    )?;
    let Some(output_path) = resolve_output_path(
        settings.output_directory,
        &filename,
        settings.collision_policy,
        reserved_paths,
    ) else {
        return Ok(None);
    };
    reserved_paths.insert(output_path.clone());
    Ok(Some(AvifPlan {
        input_path: input_path.to_path_buf(),
        output_path,
        dimensions,
        resize_required,
    }))
}

pub fn build_png_plan(
    input_path: &Path,
    source: Dimensions,
    index: usize,
    settings: &PngPlanSettings<'_>,
    reserved_paths: &mut HashSet<PathBuf>,
) -> Result<Option<ConversionPlan>, PlanError> {
    let calculated = calculate_resize_plan(source, settings.target_size, settings.divisible_by)
        .map_err(PlanError::Resize)?;
    let resize_required = settings.target_size != TargetSize::Original
        && should_resize(
            source,
            calculated,
            settings.aspect_handling,
            settings.resize_condition,
        )
        .map_err(PlanError::Resize)?;
    let dimensions = if resize_required { calculated } else { source };
    let filename = output_filename(
        settings.filename_template,
        input_path,
        index,
        dimensions,
        "png",
    )?;
    let Some(output_path) = resolve_output_path(
        settings.output_directory,
        &filename,
        settings.collision_policy,
        reserved_paths,
    ) else {
        return Ok(None);
    };
    reserved_paths.insert(output_path.clone());

    let command = build_png_command(
        settings.magick_path,
        input_path,
        &output_path,
        &settings.png,
        PngCommandOptions {
            dimensions,
            resize_required,
            aspect_handling: settings.aspect_handling,
            resize_filter: settings.resize_filter,
            background_color: settings.background_color,
            remove_alpha: settings.remove_alpha,
            metadata: settings.metadata,
        },
    )
    .map_err(|error| PlanError::Png(error.to_string()))?;

    Ok(Some(ConversionPlan {
        input_path: input_path.to_path_buf(),
        output_path,
        dimensions,
        resize_required,
        command,
        oversized_fallback: None,
    }))
}

pub fn format_command(command: &ToolCommand) -> String {
    std::iter::once(command.program.as_os_str())
        .chain(command.arguments.iter().map(OsString::as_os_str))
        .map(quote_argument)
        .collect::<Vec<_>>()
        .join(" ")
}

fn output_filename(
    template: &str,
    input_path: &Path,
    index: usize,
    dimensions: Dimensions,
    output_extension: &str,
) -> Result<String, PlanError> {
    let filename = input_path
        .file_stem()
        .and_then(OsStr::to_str)
        .ok_or(PlanError::MissingFilename)?;
    let extension = input_path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default();
    let parent = input_path
        .parent()
        .and_then(Path::file_name)
        .and_then(OsStr::to_str)
        .ok_or(PlanError::MissingParentFolder)?;
    let megapixels = f64::from(dimensions.width) * f64::from(dimensions.height) / 1_048_576.0;
    let mut name = template
        .replace("{Filename}", filename)
        .replace("{Extension}", extension)
        .replace("{Index}", &index.to_string())
        .replace("{Width}", &dimensions.width.to_string())
        .replace("{Height}", &dimensions.height.to_string())
        .replace("{MP}", &format!("{megapixels:.2}"))
        .replace("{ParentFolder}", parent);
    name = name
        .chars()
        .map(|character| {
            if character.is_control() || "<>:\"/\\|?*".contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect::<String>()
        .trim()
        .trim_end_matches('.')
        .to_owned();
    if name.is_empty() {
        return Err(PlanError::EmptyFilename);
    }
    Ok(format!(
        "{name}.{}",
        output_extension.trim_start_matches('.').to_lowercase()
    ))
}

fn resolve_output_path(
    output_directory: &Path,
    filename: &str,
    policy: CollisionPolicy,
    reserved_paths: &HashSet<PathBuf>,
) -> Option<PathBuf> {
    let path = output_directory.join(filename);
    if !path.exists() && !reserved_paths.contains(&path) {
        return Some(path);
    }
    match policy {
        CollisionPolicy::Overwrite => Some(path),
        CollisionPolicy::Skip => None,
        CollisionPolicy::AddNumber => {
            let stem = Path::new(filename).file_stem()?.to_string_lossy();
            let extension = Path::new(filename).extension()?.to_string_lossy();
            (2..).find_map(|number| {
                let candidate = output_directory.join(format!("{stem} ({number}).{extension}"));
                (!candidate.exists() && !reserved_paths.contains(&candidate)).then_some(candidate)
            })
        }
    }
}

fn quote_argument(value: &OsStr) -> String {
    let value = value.to_string_lossy();
    if !value.is_empty() && !value.chars().any(char::is_whitespace) && !value.contains('"') {
        return value.into_owned();
    }
    format!("\"{}\"", value.replace('"', "\\\""))
}
