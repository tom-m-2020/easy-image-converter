use std::ffi::{OsStr, OsString};
use std::path::Path;

use converter_core::{
    AspectHandling, AvifMetadataFiles, AvifPlanSettings, AvifQualitySearch, AvifRateControl,
    AvifSettings, AvifYuv, CollisionPolicy, Dimensions, QualitySearchDecision, ResizeCondition,
    TargetSize, build_avif_command, build_avif_plan,
};
use std::collections::HashSet;

fn settings() -> AvifSettings {
    AvifSettings {
        codec: "aom".into(),
        speed: 0,
        jobs: "all".into(),
        depth: 10,
        yuv: AvifYuv::Yuv420,
        sharp_yuv: true,
    }
}

fn contains_pair(arguments: &[OsString], option: &str, value: &str) -> bool {
    arguments
        .windows(2)
        .any(|pair| pair[0] == OsStr::new(option) && pair[1] == OsStr::new(value))
}

#[test]
fn quality_command_contains_requested_encoder_options() {
    let command = build_avif_command(
        Path::new("avifenc.exe"),
        Path::new("intermediate.png"),
        Path::new("output.avif"),
        &settings(),
        AvifRateControl::Quality(60),
        AvifMetadataFiles::default(),
    )
    .unwrap();

    assert!(contains_pair(&command.arguments, "--codec", "aom"));
    assert!(contains_pair(&command.arguments, "--speed", "0"));
    assert!(contains_pair(&command.arguments, "--jobs", "all"));
    assert!(contains_pair(&command.arguments, "--depth", "10"));
    assert!(contains_pair(&command.arguments, "--yuv", "420"));
    assert!(contains_pair(&command.arguments, "--qcolor", "60"));
    assert!(command.arguments.contains(&OsString::from("--sharpyuv")));
    assert!(
        !command
            .arguments
            .contains(&OsString::from("--ignore-alpha"))
    );
}

#[test]
fn target_size_uses_native_avifenc_option() {
    let command = build_avif_command(
        Path::new("avifenc.exe"),
        Path::new("intermediate.png"),
        Path::new("output.avif"),
        &settings(),
        AvifRateControl::TargetSize(100_000),
        AvifMetadataFiles::default(),
    )
    .unwrap();

    assert!(contains_pair(&command.arguments, "--target-size", "100000"));
    assert!(!command.arguments.contains(&OsString::from("--qcolor")));
}

#[test]
fn metadata_files_are_passed_explicitly() {
    let command = build_avif_command(
        Path::new("avifenc.exe"),
        Path::new("intermediate.png"),
        Path::new("output.avif"),
        &settings(),
        AvifRateControl::Quality(60),
        AvifMetadataFiles {
            icc: Some(Path::new("source.icc")),
            exif: Some(Path::new("source.exif")),
            xmp: Some(Path::new("source.xmp")),
        },
    )
    .unwrap();

    assert!(contains_pair(&command.arguments, "--icc", "source.icc"));
    assert!(contains_pair(&command.arguments, "--exif", "source.exif"));
    assert!(contains_pair(&command.arguments, "--xmp", "source.xmp"));
}

#[test]
fn stepped_search_brackets_then_refines_to_highest_fit() {
    let mut search = AvifQualitySearch::new(5, 100_000).unwrap();
    assert_eq!(search.record(60, 174_000), QualitySearchDecision::Test(55));
    assert_eq!(search.record(55, 144_000), QualitySearchDecision::Test(50));
    assert_eq!(search.record(50, 124_000), QualitySearchDecision::Test(45));
    assert_eq!(search.record(45, 105_000), QualitySearchDecision::Test(40));
    assert_eq!(search.record(40, 87_000), QualitySearchDecision::Test(42));
    assert_eq!(search.record(42, 92_000), QualitySearchDecision::Test(43));
    assert_eq!(search.record(43, 96_000), QualitySearchDecision::Test(44));
    assert_eq!(
        search.record(44, 99_000),
        QualitySearchDecision::Finished(44)
    );
}

#[test]
fn first_quality_that_fits_finishes_immediately() {
    let mut search = AvifQualitySearch::new(5, 100_000).unwrap();
    assert_eq!(
        search.record(60, 90_000),
        QualitySearchDecision::Finished(60)
    );
}

#[test]
fn adaptive_search_steps_up_without_exceeding_configured_quality() {
    let mut search = AvifQualitySearch::adaptive(5, 100_000, 80).unwrap();
    assert_eq!(search.record(74, 90_000), QualitySearchDecision::Test(79));
    assert_eq!(search.record(79, 105_000), QualitySearchDecision::Test(76));
    assert_eq!(search.record(76, 94_000), QualitySearchDecision::Test(77));
    assert_eq!(search.record(77, 97_000), QualitySearchDecision::Test(78));
    assert_eq!(
        search.record(78, 99_000),
        QualitySearchDecision::Finished(78)
    );
}

#[test]
fn adaptive_search_stops_at_configured_maximum_quality() {
    let mut search = AvifQualitySearch::adaptive(5, 100_000, 80).unwrap();
    assert_eq!(search.record(79, 90_000), QualitySearchDecision::Test(80));
    assert_eq!(
        search.record(80, 95_000),
        QualitySearchDecision::Finished(80)
    );
}

#[test]
fn avif_plan_applies_resize_naming_and_extension() {
    let settings = AvifPlanSettings {
        output_directory: Path::new(r"C:\out"),
        filename_template: "{Filename}_{Width}x{Height}",
        collision_policy: CollisionPolicy::AddNumber,
        target_size: TargetSize::Megapixels(1.0),
        divisible_by: None,
        aspect_handling: AspectHandling::Stretch,
        resize_condition: ResizeCondition::Always,
    };
    let plan = build_avif_plan(
        Path::new(r"C:\images\photo.png"),
        Dimensions {
            width: 1920,
            height: 1080,
        },
        1,
        &settings,
        &mut HashSet::new(),
    )
    .unwrap()
    .unwrap();

    assert_eq!(plan.dimensions.width, 1365);
    assert_eq!(plan.dimensions.height, 768);
    assert_eq!(plan.output_path, Path::new(r"C:\out\photo_1365x768.avif"));
}
