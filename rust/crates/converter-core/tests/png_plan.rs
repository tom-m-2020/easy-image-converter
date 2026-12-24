use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use converter_core::{
    AspectHandling, CollisionPolicy, Dimensions, MetadataSelection, PngFilter, PngPlanSettings,
    PngSettings, ResizeCondition, TargetSize, build_png_plan, format_command,
};

fn settings<'a>(output: &'a Path) -> PngPlanSettings<'a> {
    PngPlanSettings {
        magick_path: Path::new(r"C:\Program Files\ImageMagick\magick.exe"),
        output_directory: output,
        filename_template: "{Filename}_{Index}_{Width}x{Height}_{MP}",
        collision_policy: CollisionPolicy::AddNumber,
        target_size: TargetSize::Megapixels(1.0),
        divisible_by: None,
        aspect_handling: AspectHandling::Pad,
        resize_condition: ResizeCondition::ReduceOnly,
        resize_filter: "Lanczos",
        background_color: "white",
        remove_alpha: true,
        png: PngSettings {
            interlaced: false,
            compression_level: 9,
            filter: PngFilter::Adaptive,
        },
        metadata: MetadataSelection::default(),
    }
}

#[test]
fn png_plan_builds_name_dimensions_and_complete_command() {
    let output = Path::new(r"C:\output folder");
    let plan = build_png_plan(
        Path::new(r"C:\images\photo.jpg"),
        Dimensions {
            width: 1920,
            height: 1080,
        },
        1,
        &settings(output),
        &mut HashSet::new(),
    )
    .unwrap()
    .unwrap();

    assert_eq!(
        plan.dimensions,
        Dimensions {
            width: 1365,
            height: 768
        }
    );
    assert_eq!(
        plan.output_path,
        PathBuf::from(r"C:\output folder\photo_1_1365x768_1.00.png")
    );
    assert_eq!(
        plan.command.arguments.first(),
        Some(&OsString::from(r"C:\images\photo.jpg"))
    );
    let command = format_command(&plan.command);
    assert!(command.contains("-resize 1365x768"));
    assert!(command.contains("png:compression-level=9"));
    assert!(command.contains("png:compression-filter=5"));
    assert!(command.contains("-alpha remove -alpha off"));
    assert!(command.contains("\"C:\\output folder\\photo_1_1365x768_1.00.png\""));
}

#[test]
fn resize_condition_keeps_source_dimensions_when_reduction_does_not_apply() {
    let output = Path::new(r"C:\out");
    let mut settings = settings(output);
    settings.target_size = TargetSize::Width(2000);
    let plan = build_png_plan(
        Path::new(r"C:\images\small.png"),
        Dimensions {
            width: 800,
            height: 600,
        },
        1,
        &settings,
        &mut HashSet::new(),
    )
    .unwrap()
    .unwrap();

    assert!(!plan.resize_required);
    assert_eq!(
        plan.dimensions,
        Dimensions {
            width: 800,
            height: 600
        }
    );
    assert!(!format_command(&plan.command).contains("-resize"));
}

#[test]
fn original_size_omits_resize_arguments() {
    let output = Path::new(r"C:\out");
    let input = Path::new(r"C:\images\source.jpg");
    let mut settings = settings(output);
    settings.target_size = TargetSize::Original;
    settings.divisible_by = Some(8);
    settings.resize_condition = ResizeCondition::Always;
    let mut reserved = HashSet::new();

    let plan = build_png_plan(
        input,
        Dimensions {
            width: 101,
            height: 99,
        },
        1,
        &settings,
        &mut reserved,
    )
    .unwrap()
    .unwrap();

    assert_eq!(
        plan.dimensions,
        Dimensions {
            width: 101,
            height: 99
        }
    );
    assert!(!plan.resize_required);
    assert!(
        !plan
            .command
            .arguments
            .iter()
            .any(|value| value == "-resize")
    );
}

#[test]
fn reserved_output_names_receive_numbers() {
    let output = Path::new(r"C:\out");
    let mut settings = settings(output);
    settings.filename_template = "same";
    let mut reserved = HashSet::new();
    let first = build_png_plan(
        Path::new(r"C:\images\one.png"),
        Dimensions {
            width: 1000,
            height: 1000,
        },
        1,
        &settings,
        &mut reserved,
    )
    .unwrap()
    .unwrap();
    let second = build_png_plan(
        Path::new(r"C:\images\two.png"),
        Dimensions {
            width: 1000,
            height: 1000,
        },
        2,
        &settings,
        &mut reserved,
    )
    .unwrap()
    .unwrap();

    assert_eq!(first.output_path, PathBuf::from(r"C:\out\same.png"));
    assert_eq!(second.output_path, PathBuf::from(r"C:\out\same (2).png"));
}
