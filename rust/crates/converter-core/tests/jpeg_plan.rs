use std::collections::HashSet;
use std::path::{Path, PathBuf};

use converter_core::{
    AspectHandling, CollisionPolicy, Dimensions, JpegDctMethod, JpegPlanSettings, JpegQualityMode,
    JpegSettings, JpegSubsampling, MetadataSelection, ResizeCondition, TargetSize, build_jpeg_plan,
    format_command,
};

fn settings<'a>(output: &'a Path) -> JpegPlanSettings<'a> {
    JpegPlanSettings {
        magick_path: Path::new(r"C:\Program Files\ImageMagick\magick.exe"),
        output_directory: output,
        filename_template: "{Filename}_{Width}x{Height}",
        collision_policy: CollisionPolicy::AddNumber,
        target_size: TargetSize::Width(1280),
        divisible_by: None,
        aspect_handling: AspectHandling::Crop,
        resize_condition: ResizeCondition::ReduceOnly,
        resize_filter: "Lanczos",
        background_color: "white",
        remove_alpha: true,
        jpeg: JpegSettings {
            quality_mode: JpegQualityMode::Explicit,
            quality: 88,
            progressive: true,
            optimize_huffman: true,
            dct_method: JpegDctMethod::ISlow,
            subsampling: JpegSubsampling::Yuv420,
        },
        metadata: MetadataSelection::default(),
    }
}

#[test]
fn jpeg_plan_builds_name_resize_and_encoder_options() {
    let plan = build_jpeg_plan(
        Path::new(r"C:\images\photo.png"),
        Dimensions {
            width: 1920,
            height: 1080,
        },
        1,
        &settings(Path::new(r"C:\output folder")),
        &mut HashSet::new(),
    )
    .unwrap()
    .unwrap();

    assert_eq!(
        plan.dimensions,
        Dimensions {
            width: 1280,
            height: 720,
        }
    );
    assert_eq!(
        plan.output_path,
        PathBuf::from(r"C:\output folder\photo_1280x720.jpg")
    );
    let command = format_command(&plan.command);
    assert!(command.contains("-filter Lanczos"));
    assert!(command.contains("-resize 1280x720^"));
    assert!(command.contains("-quality 88"));
    assert!(command.contains("-interlace Plane"));
    assert!(command.contains("jpeg:optimize-coding=true"));
    assert!(command.contains("jpeg:dct-method=islow"));
    assert!(command.contains("-sampling-factor 4:2:0"));
    assert!(command.contains("-alpha remove -alpha off"));
}

#[test]
fn estimated_quality_omits_explicit_quality() {
    let mut settings = settings(Path::new(r"C:\out"));
    settings.jpeg.quality_mode = JpegQualityMode::EstimatedWhenPossible;
    let plan = build_jpeg_plan(
        Path::new(r"C:\images\photo.jpg"),
        Dimensions {
            width: 640,
            height: 480,
        },
        1,
        &settings,
        &mut HashSet::new(),
    )
    .unwrap()
    .unwrap();

    assert!(!format_command(&plan.command).contains("-quality"));
}
