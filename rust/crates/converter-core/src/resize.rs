use std::error::Error;
use std::ffi::OsString;
use std::fmt::{self, Display, Formatter};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dimensions {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TargetSize {
    Original,
    Megapixels(f64),
    WidthHeight(Dimensions),
    Width(u32),
    Height(u32),
    LongestSide(u32),
    ShortestSide(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AspectHandling {
    Stretch,
    Crop,
    Pad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeCondition {
    Always,
    ReduceOnly,
    EnlargeOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResizeError {
    SourceDimensionsMustBePositive,
    TargetDimensionsMustBePositive,
    TargetMegapixelsMustBePositive,
    TargetDimensionsTooLarge,
}

impl Display for ResizeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::SourceDimensionsMustBePositive => "source dimensions must be positive",
            Self::TargetDimensionsMustBePositive => "target dimensions must be positive",
            Self::TargetMegapixelsMustBePositive => "target megapixels must be positive",
            Self::TargetDimensionsTooLarge => "calculated target dimensions are too large",
        };
        formatter.write_str(message)
    }
}

impl Error for ResizeError {}

pub fn calculate_resize_plan(
    source: Dimensions,
    target: TargetSize,
    divisible_by: Option<u32>,
) -> Result<Dimensions, ResizeError> {
    validate_source(source)?;
    if target == TargetSize::Original {
        return Ok(source);
    }

    let mut result = match target {
        TargetSize::Original => unreachable!(),
        TargetSize::Megapixels(megapixels) => {
            if !megapixels.is_finite() || megapixels <= 0.0 {
                return Err(ResizeError::TargetMegapixelsMustBePositive);
            }
            let target_pixels = megapixels * 1_048_576.0;
            let source_pixels = f64::from(source.width) * f64::from(source.height);
            let scale = (target_pixels / source_pixels).sqrt();
            Dimensions {
                width: rounded_dimension(f64::from(source.width) * scale)?,
                height: rounded_dimension(f64::from(source.height) * scale)?,
            }
        }
        TargetSize::WidthHeight(dimensions) => {
            validate_target(dimensions)?;
            dimensions
        }
        TargetSize::Width(width) => {
            if width == 0 {
                return Err(ResizeError::TargetDimensionsMustBePositive);
            }
            Dimensions {
                width,
                height: rounded_dimension(
                    f64::from(source.height) * f64::from(width) / f64::from(source.width),
                )?,
            }
        }
        TargetSize::Height(height) => {
            if height == 0 {
                return Err(ResizeError::TargetDimensionsMustBePositive);
            }
            Dimensions {
                width: rounded_dimension(
                    f64::from(source.width) * f64::from(height) / f64::from(source.height),
                )?,
                height,
            }
        }
        TargetSize::LongestSide(length) => {
            result_for_side(source, length, source.width.max(source.height))?
        }
        TargetSize::ShortestSide(length) => {
            result_for_side(source, length, source.width.min(source.height))?
        }
    };

    if let Some(step) = divisible_by {
        let step = step.max(1);
        result.width = round_to_multiple(result.width, step)?;
        result.height = round_to_multiple(result.height, step)?;
    }

    Ok(result)
}

pub fn should_resize(
    source: Dimensions,
    target: Dimensions,
    aspect_handling: AspectHandling,
    condition: ResizeCondition,
) -> Result<bool, ResizeError> {
    validate_source(source)?;
    validate_target(target)?;

    let width_scale = f64::from(target.width) / f64::from(source.width);
    let height_scale = f64::from(target.height) / f64::from(source.height);
    let effective_scale = match aspect_handling {
        AspectHandling::Stretch => (width_scale * height_scale).sqrt(),
        AspectHandling::Crop => width_scale.max(height_scale),
        AspectHandling::Pad => width_scale.min(height_scale),
    };

    Ok(match condition {
        ResizeCondition::Always => true,
        ResizeCondition::ReduceOnly => effective_scale < 1.0,
        ResizeCondition::EnlargeOnly => effective_scale > 1.0,
    })
}

pub fn build_resize_arguments(
    aspect_handling: AspectHandling,
    target: Dimensions,
    background_color: &str,
) -> Result<Vec<OsString>, ResizeError> {
    validate_target(target)?;
    let geometry = format!("{}x{}", target.width, target.height);
    let values = match aspect_handling {
        AspectHandling::Stretch => vec!["-resize".into(), format!("{geometry}!").into()],
        AspectHandling::Crop => vec![
            "-resize".into(),
            format!("{geometry}^").into(),
            "-gravity".into(),
            "center".into(),
            "-extent".into(),
            geometry.into(),
        ],
        AspectHandling::Pad => vec![
            "-resize".into(),
            geometry.clone().into(),
            "-background".into(),
            background_color.into(),
            "-gravity".into(),
            "center".into(),
            "-extent".into(),
            geometry.into(),
        ],
    };
    Ok(values)
}

fn result_for_side(
    source: Dimensions,
    target_length: u32,
    source_reference: u32,
) -> Result<Dimensions, ResizeError> {
    if target_length == 0 {
        return Err(ResizeError::TargetDimensionsMustBePositive);
    }
    let scale = f64::from(target_length) / f64::from(source_reference);
    Ok(Dimensions {
        width: rounded_dimension(f64::from(source.width) * scale)?,
        height: rounded_dimension(f64::from(source.height) * scale)?,
    })
}

fn rounded_dimension(value: f64) -> Result<u32, ResizeError> {
    let rounded = value.round().max(1.0);
    if !rounded.is_finite() || rounded > f64::from(u32::MAX) {
        return Err(ResizeError::TargetDimensionsTooLarge);
    }
    Ok(rounded as u32)
}

fn round_to_multiple(value: u32, step: u32) -> Result<u32, ResizeError> {
    let rounded_steps = (f64::from(value) / f64::from(step)).round_ties_even();
    let rounded = (rounded_steps * f64::from(step)).max(f64::from(step));
    if rounded > f64::from(u32::MAX) {
        return Err(ResizeError::TargetDimensionsTooLarge);
    }
    Ok(rounded as u32)
}

fn validate_source(dimensions: Dimensions) -> Result<(), ResizeError> {
    if dimensions.width == 0 || dimensions.height == 0 {
        return Err(ResizeError::SourceDimensionsMustBePositive);
    }
    Ok(())
}

fn validate_target(dimensions: Dimensions) -> Result<(), ResizeError> {
    if dimensions.width == 0 || dimensions.height == 0 {
        return Err(ResizeError::TargetDimensionsMustBePositive);
    }
    Ok(())
}
