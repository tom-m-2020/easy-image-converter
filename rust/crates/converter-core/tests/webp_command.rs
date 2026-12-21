use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use converter_core::{
    AspectHandling, Dimensions, MetadataSelection, ToolCommand, WebpCommandError,
    WebpCommandOptions, WebpSettings, build_webp_command,
};

fn options() -> WebpCommandOptions<'static> {
    WebpCommandOptions {
        dimensions: Dimensions {
            width: 1024,
            height: 768,
        },
        resize_required: false,
        aspect_handling: AspectHandling::Stretch,
        resize_filter: "Lanczos",
        background_color: "white",
        remove_alpha: false,
        metadata: MetadataSelection::default(),
    }
}

fn command_for(settings: &WebpSettings) -> ToolCommand {
    build_webp_command(
        Path::new(r"C:\Program Files\ImageMagick\magick.exe"),
        Path::new(r"C:\Images with spaces\input image.png"),
        Path::new(r"C:\Output with spaces\output image.webp"),
        settings,
        options(),
    )
    .unwrap()
}

fn contains_pair(arguments: &[OsString], option: &str, value: &str) -> bool {
    arguments
        .windows(2)
        .any(|pair| pair[0] == OsStr::new(option) && pair[1] == OsStr::new(value))
}

#[test]
fn webp_settings_build_expected_magick_arguments() {
    let command = command_for(&WebpSettings {
        quality: 82,
        lossless: true,
        target_size_bytes: Some(102_400),
        method: 6,
        filter_strength: 35,
        filter_sharpness: 4,
        use_sharp_yuv: true,
    });

    assert_eq!(
        command.program,
        PathBuf::from(r"C:\Program Files\ImageMagick\magick.exe")
    );
    assert!(contains_pair(&command.arguments, "-quality", "82"));
    for define in [
        "webp:lossless=true",
        "webp:target-size=102400",
        "webp:method=6",
        "webp:filter-strength=35",
        "webp:filter-sharpness=4",
        "webp:use-sharp-yuv=true",
    ] {
        assert!(contains_pair(&command.arguments, "-define", define));
    }
}

#[test]
fn disabled_target_size_is_omitted() {
    let command = command_for(&WebpSettings::default());
    assert!(
        !command
            .arguments
            .iter()
            .any(|argument| { argument.to_string_lossy().starts_with("webp:target-size=") })
    );
}

#[test]
fn invalid_webp_ranges_are_rejected() {
    let cases = [
        (
            WebpSettings {
                quality: 101,
                ..WebpSettings::default()
            },
            WebpCommandError::QualityOutOfRange(101),
        ),
        (
            WebpSettings {
                method: 7,
                ..WebpSettings::default()
            },
            WebpCommandError::MethodOutOfRange(7),
        ),
        (
            WebpSettings {
                filter_strength: 101,
                ..WebpSettings::default()
            },
            WebpCommandError::FilterStrengthOutOfRange(101),
        ),
        (
            WebpSettings {
                filter_sharpness: 8,
                ..WebpSettings::default()
            },
            WebpCommandError::FilterSharpnessOutOfRange(8),
        ),
        (
            WebpSettings {
                target_size_bytes: Some(0),
                ..WebpSettings::default()
            },
            WebpCommandError::InvalidTargetSize,
        ),
    ];
    for (settings, expected) in cases {
        assert_eq!(
            build_webp_command(
                Path::new("magick"),
                Path::new("input.png"),
                Path::new("output.webp"),
                &settings,
                options(),
            ),
            Err(expected)
        );
    }
}
