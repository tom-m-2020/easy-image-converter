use std::ffi::OsString;

use converter_core::{
    AspectHandling, Dimensions, ResizeCondition, ResizeError, TargetSize, build_resize_arguments,
    calculate_resize_plan, should_resize,
};

const HD: Dimensions = Dimensions {
    width: 1920,
    height: 1080,
};

#[test]
fn megapixels_matches_the_powershell_reference_values() {
    let cases = [
        (
            Dimensions {
                width: 2000,
                height: 2000,
            },
            Dimensions {
                width: 1024,
                height: 1024,
            },
        ),
        (
            HD,
            Dimensions {
                width: 1365,
                height: 768,
            },
        ),
        (
            Dimensions {
                width: 2058,
                height: 1067,
            },
            Dimensions {
                width: 1422,
                height: 737,
            },
        ),
    ];

    for (source, expected) in cases {
        assert_eq!(
            calculate_resize_plan(source, TargetSize::Megapixels(1.0), None),
            Ok(expected)
        );
    }
}

#[test]
fn every_target_size_mode_matches_the_powershell_reference() {
    let cases = [
        (
            TargetSize::WidthHeight(Dimensions {
                width: 800,
                height: 600,
            }),
            Dimensions {
                width: 800,
                height: 600,
            },
        ),
        (
            TargetSize::Width(1000),
            Dimensions {
                width: 1000,
                height: 563,
            },
        ),
        (
            TargetSize::Height(500),
            Dimensions {
                width: 889,
                height: 500,
            },
        ),
        (
            TargetSize::LongestSide(1000),
            Dimensions {
                width: 1000,
                height: 563,
            },
        ),
        (
            TargetSize::ShortestSide(500),
            Dimensions {
                width: 889,
                height: 500,
            },
        ),
    ];

    for (target, expected) in cases {
        assert_eq!(calculate_resize_plan(HD, target, None), Ok(expected));
    }
}

#[test]
fn divisibility_rounding_matches_dotnet_ties_to_even() {
    assert_eq!(
        calculate_resize_plan(HD, TargetSize::Megapixels(1.0), Some(8)),
        Ok(Dimensions {
            width: 1368,
            height: 768,
        })
    );
    assert_eq!(
        calculate_resize_plan(
            HD,
            TargetSize::WidthHeight(Dimensions {
                width: 20,
                height: 28,
            }),
            Some(8),
        ),
        Ok(Dimensions {
            width: 16,
            height: 32,
        })
    );
}

#[test]
fn aspect_handling_builds_the_expected_magick_arguments() {
    let target = Dimensions {
        width: 800,
        height: 600,
    };
    assert_eq!(
        build_resize_arguments(AspectHandling::Stretch, target, "white"),
        Ok(os_strings(["-resize", "800x600!"]))
    );
    assert_eq!(
        build_resize_arguments(AspectHandling::Crop, target, "white"),
        Ok(os_strings([
            "-resize", "800x600^", "-gravity", "center", "-extent", "800x600",
        ]))
    );
    assert_eq!(
        build_resize_arguments(AspectHandling::Pad, target, "black"),
        Ok(os_strings([
            "-resize",
            "800x600",
            "-background",
            "black",
            "-gravity",
            "center",
            "-extent",
            "800x600",
        ]))
    );
}

#[test]
fn resize_conditions_use_the_aspect_specific_effective_scale() {
    let source = Dimensions {
        width: 1600,
        height: 900,
    };
    let target = Dimensions {
        width: 1000,
        height: 1000,
    };
    assert_eq!(
        should_resize(
            source,
            target,
            AspectHandling::Crop,
            ResizeCondition::ReduceOnly,
        ),
        Ok(false)
    );
    assert_eq!(
        should_resize(
            source,
            target,
            AspectHandling::Pad,
            ResizeCondition::ReduceOnly,
        ),
        Ok(true)
    );
    assert_eq!(
        should_resize(
            source,
            source,
            AspectHandling::Stretch,
            ResizeCondition::EnlargeOnly,
        ),
        Ok(false)
    );
    assert_eq!(
        should_resize(
            source,
            source,
            AspectHandling::Stretch,
            ResizeCondition::Always,
        ),
        Ok(true)
    );
}

#[test]
fn invalid_dimensions_and_megapixels_are_rejected() {
    assert_eq!(
        calculate_resize_plan(
            Dimensions {
                width: 0,
                height: 100,
            },
            TargetSize::Width(50),
            None,
        ),
        Err(ResizeError::SourceDimensionsMustBePositive)
    );
    assert_eq!(
        calculate_resize_plan(HD, TargetSize::Width(0), None),
        Err(ResizeError::TargetDimensionsMustBePositive)
    );
    assert_eq!(
        calculate_resize_plan(HD, TargetSize::Megapixels(0.0), None),
        Err(ResizeError::TargetMegapixelsMustBePositive)
    );
    assert_eq!(
        calculate_resize_plan(HD, TargetSize::Megapixels(f64::NAN), None),
        Err(ResizeError::TargetMegapixelsMustBePositive)
    );
}

#[test]
fn original_size_ignores_divisibility() {
    let source = Dimensions {
        width: 101,
        height: 99,
    };
    assert_eq!(
        calculate_resize_plan(source, TargetSize::Original, Some(8)),
        Ok(source)
    );
}

fn os_strings<const N: usize>(values: [&str; N]) -> Vec<OsString> {
    values.into_iter().map(OsString::from).collect()
}
