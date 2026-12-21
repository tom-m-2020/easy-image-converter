mod avif;
mod command;
mod jpeg;
mod plan;
mod png;
mod resize;

pub use avif::{
    AvifCommandError, AvifIntermediateOptions, AvifQualitySearch, AvifRateControl, AvifSettings,
    AvifYuv, QualitySearchDecision, build_avif_command, build_avif_intermediate_command,
};
pub use command::ToolCommand;
pub use jpeg::{
    JpegCommandError, JpegCommandOptions, JpegDctMethod, JpegQualityMode, JpegSettings,
    JpegSubsampling, build_jpeg_command,
};
pub use plan::{
    AvifPlan, AvifPlanSettings, CollisionPolicy, ConversionPlan, JpegPlanSettings, PlanError,
    PngPlanSettings, build_avif_plan, build_jpeg_plan, build_png_plan, format_command,
};
pub use png::{PngCommandError, PngCommandOptions, PngFilter, PngSettings, build_png_command};
pub use resize::{
    AspectHandling, Dimensions, ResizeCondition, ResizeError, TargetSize, build_resize_arguments,
    calculate_resize_plan, should_resize,
};
