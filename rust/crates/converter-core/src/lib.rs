mod command;
mod jpeg;
mod plan;
mod png;
mod resize;

pub use command::ToolCommand;
pub use jpeg::{
    JpegCommandError, JpegDctMethod, JpegQualityMode, JpegSettings, JpegSubsampling,
    build_jpeg_command,
};
pub use plan::{
    CollisionPolicy, ConversionPlan, PlanError, PngPlanSettings, build_png_plan, format_command,
};
pub use png::{PngCommandError, PngCommandOptions, PngFilter, PngSettings, build_png_command};
pub use resize::{
    AspectHandling, Dimensions, ResizeCondition, ResizeError, TargetSize, build_resize_arguments,
    calculate_resize_plan, should_resize,
};
