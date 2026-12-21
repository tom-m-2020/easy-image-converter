use std::collections::HashSet;
use std::path::Path;

use converter_core::{
    AspectHandling, CollisionPolicy, Dimensions, MetadataSelection, ResizeCondition, TargetSize,
    WebpPlanSettings, WebpSettings, build_webp_plan, format_command,
};

#[test]
fn webp_plan_uses_shared_resize_naming_and_metadata_path() {
    let plan = build_webp_plan(
        Path::new(r"C:\images\photo.png"),
        Dimensions {
            width: 1920,
            height: 1080,
        },
        1,
        &WebpPlanSettings {
            magick_path: Path::new("magick.exe"),
            output_directory: Path::new(r"C:\output"),
            filename_template: "{Filename}_{Width}x{Height}",
            collision_policy: CollisionPolicy::AddNumber,
            target_size: TargetSize::Width(1280),
            divisible_by: None,
            aspect_handling: AspectHandling::Stretch,
            resize_condition: ResizeCondition::ReduceOnly,
            resize_filter: "Lanczos",
            background_color: "white",
            remove_alpha: false,
            webp: WebpSettings::default(),
            metadata: MetadataSelection {
                icc: true,
                xmp: true,
                ..MetadataSelection::default()
            },
        },
        &mut HashSet::new(),
    )
    .unwrap()
    .unwrap();

    assert_eq!(plan.dimensions.width, 1280);
    assert_eq!(plan.dimensions.height, 720);
    assert_eq!(
        plan.output_path,
        Path::new(r"C:\output\photo_1280x720.webp")
    );
    let command = format_command(&plan.command);
    assert!(command.contains("-resize 1280x720!"));
    assert!(command.contains("webp:method=4"));
    assert!(command.ends_with(r"C:\output\photo_1280x720.webp"));
}
