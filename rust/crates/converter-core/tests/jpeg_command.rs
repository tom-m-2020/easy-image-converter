use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use converter_core::{
    AspectHandling, Dimensions, JpegCommandError, JpegCommandOptions, JpegDctMethod,
    JpegQualityMode, JpegSettings, JpegSubsampling, MetadataSelection, ToolCommand,
    build_jpeg_command,
};

fn options() -> JpegCommandOptions<'static> {
    JpegCommandOptions {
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

fn command_for(settings: &JpegSettings) -> ToolCommand {
    build_jpeg_command(
        Path::new(r"C:\Program Files\ImageMagick\magick.exe"),
        Path::new(r"C:\Images with spaces\input image.png"),
        Path::new(r"C:\Output with spaces\output image.jpg"),
        settings,
        options(),
    )
    .expect("valid JPEG settings should build a command")
}

fn contains_pair(arguments: &[OsString], option: &str, value: &str) -> bool {
    arguments
        .windows(2)
        .any(|pair| pair[0] == OsStr::new(option) && pair[1] == OsStr::new(value))
}

#[test]
fn explicit_quality_builds_the_expected_magick_arguments() {
    let settings = JpegSettings {
        quality_mode: JpegQualityMode::Explicit,
        quality: 85,
        progressive: true,
        optimize_huffman: true,
        dct_method: JpegDctMethod::ISlow,
        subsampling: JpegSubsampling::Yuv420,
    };

    let command = command_for(&settings);
    assert_eq!(
        command.program,
        PathBuf::from(r"C:\Program Files\ImageMagick\magick.exe")
    );
    assert_eq!(
        command.arguments.first().map(OsString::as_os_str),
        Some(OsStr::new(r"C:\Images with spaces\input image.png"))
    );
    assert_eq!(
        command.arguments.last().map(OsString::as_os_str),
        Some(OsStr::new(r"C:\Output with spaces\output image.jpg"))
    );
    assert!(contains_pair(&command.arguments, "-interlace", "Plane"));
    assert!(contains_pair(
        &command.arguments,
        "-define",
        "jpeg:optimize-coding=true"
    ));
    assert!(contains_pair(
        &command.arguments,
        "-define",
        "jpeg:dct-method=islow"
    ));
    assert!(contains_pair(
        &command.arguments,
        "-sampling-factor",
        "4:2:0"
    ));
    assert!(contains_pair(&command.arguments, "-quality", "85"));
}

#[test]
fn estimated_quality_and_automatic_subsampling_omit_their_options() {
    let settings = JpegSettings {
        quality_mode: JpegQualityMode::EstimatedWhenPossible,
        progressive: false,
        optimize_huffman: false,
        ..JpegSettings::default()
    };

    let command = command_for(&settings);
    assert!(contains_pair(&command.arguments, "-interlace", "None"));
    assert!(contains_pair(
        &command.arguments,
        "-define",
        "jpeg:optimize-coding=false"
    ));
    assert!(!command.arguments.contains(&OsString::from("-quality")));
    assert!(
        !command
            .arguments
            .contains(&OsString::from("-sampling-factor"))
    );
}

#[test]
fn all_dct_methods_map_to_magick_values() {
    let cases = [
        (JpegDctMethod::Default, "jpeg:dct-method=default"),
        (JpegDctMethod::Fastest, "jpeg:dct-method=fastest"),
        (JpegDctMethod::Float, "jpeg:dct-method=float"),
        (JpegDctMethod::IFast, "jpeg:dct-method=ifast"),
        (JpegDctMethod::ISlow, "jpeg:dct-method=islow"),
    ];

    for (dct_method, expected) in cases {
        let settings = JpegSettings {
            dct_method,
            ..JpegSettings::default()
        };
        let command = command_for(&settings);
        assert!(contains_pair(&command.arguments, "-define", expected));
    }
}

#[test]
fn all_explicit_subsampling_modes_map_to_magick_values() {
    let cases = [
        (JpegSubsampling::Yuv444, "4:4:4"),
        (JpegSubsampling::Yuv422, "4:2:2"),
        (JpegSubsampling::Yuv420, "4:2:0"),
    ];

    for (subsampling, expected) in cases {
        let settings = JpegSettings {
            subsampling,
            ..JpegSettings::default()
        };
        let command = command_for(&settings);
        assert!(contains_pair(
            &command.arguments,
            "-sampling-factor",
            expected
        ));
    }
}

#[test]
fn quality_outside_the_documented_range_is_rejected() {
    for quality in [0, 101] {
        let settings = JpegSettings {
            quality,
            ..JpegSettings::default()
        };
        let result = build_jpeg_command(
            Path::new("magick"),
            Path::new("input.png"),
            Path::new("output.jpg"),
            &settings,
            options(),
        );
        assert_eq!(result, Err(JpegCommandError::QualityOutOfRange(quality)));
    }
}
