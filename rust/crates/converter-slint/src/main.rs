use std::cell::RefCell;
use std::cmp::Ordering as CompareOrdering;
use std::collections::HashSet;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use converter_core::{
    AspectHandling, AvifIntermediateOptions, AvifMetadataFiles, AvifPlan, AvifPlanSettings,
    AvifQualitySearch, AvifRateControl, AvifSettings, AvifYuv, CollisionPolicy, ConversionPlan,
    Dimensions, JpegDctMethod, JpegPlanSettings, JpegQualityMode, JpegSettings, JpegSubsampling,
    MetadataSelection, PngFilter, PngPlanSettings, PngSettings, QualitySearchDecision,
    ResizeCondition, TargetSize, ToolCommand, WebpPlanSettings, WebpSettings, build_avif_command,
    build_avif_intermediate_command, build_avif_plan, build_jpeg_plan, build_png_plan,
    build_webp_plan, calculate_resize_plan, extract_jpeg_xmp, format_command, png_has_icc_profile,
    preserve_selected_png_metadata,
};
use slint::ComponentHandle;

use settings::AppSettings;

slint::include_modules!();

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
static PENDING_UI_LOG: Mutex<PendingUiLog> = Mutex::new(PendingUiLog {
    text: String::new(),
    update_scheduled: false,
});

struct PendingUiLog {
    text: String,
    update_scheduled: bool,
}

fn main() -> Result<(), slint::PlatformError> {
    let arguments = std::env::args().collect::<Vec<_>>();
    if arguments
        .iter()
        .any(|argument| argument == "--package-smoke-test")
    {
        run_package_smoke_test(
            arguments
                .iter()
                .any(|argument| argument == "--require-tools"),
        );
        return Ok(());
    }

    let window = MainWindow::new()?;
    let settings_window = SettingsWindow::new()?;
    let format_settings_window = FormatSettingsWindow::new()?;
    let about_window = AboutWindow::new()?;
    let selected_files = Rc::new(RefCell::new(Vec::<PathBuf>::new()));
    let cancellation = Arc::new(AtomicBool::new(false));

    match settings::settings_path().and_then(|path| settings::load(&path)) {
        Ok(mut settings) => {
            let missing_tools = discover_tool_paths(&mut settings);
            apply_settings(&window, &settings);
            show_missing_tool_message(&window, &missing_tools);
        }
        Err(error) => {
            let mut settings = AppSettings::default();
            let missing_tools = discover_tool_paths(&mut settings);
            apply_settings(&window, &settings);
            window.set_status_text(format!("Settings were not loaded: {error}").into());
            show_missing_tool_message(&window, &missing_tools);
        }
    }

    connect_file_picker(&window, Rc::clone(&selected_files));
    connect_output_folder_picker(&window);
    connect_settings(&window, &settings_window);
    connect_format_settings(&window, &format_settings_window);
    connect_menu(&window, &about_window);
    connect_keep_ratio(&window, Rc::clone(&selected_files));
    connect_preview(&window, Rc::clone(&selected_files));
    connect_conversion(&window, selected_files, cancellation);

    let result = window.run();
    if let Err(error) = save_window_settings(&window) {
        eprintln!("Could not save settings: {error}");
    }
    result
}

fn application_directory() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
}

fn discover_tool_paths(settings: &mut AppSettings) -> Vec<&'static str> {
    let application_directory = application_directory().unwrap_or_default();
    let mut missing = Vec::new();

    match tool_discovery::resolve(
        &application_directory,
        tool_discovery::MAGICK_BUNDLED_PATH,
        &settings.magick_path,
        "magick.exe",
    ) {
        Some(path) => settings.magick_path = path.to_string_lossy().into_owned(),
        None => missing.push("ImageMagick (magick.exe), required for all conversions"),
    }

    match tool_discovery::resolve(
        &application_directory,
        tool_discovery::AVIFENC_BUNDLED_PATH,
        &settings.avifenc_path,
        "avifenc.exe",
    ) {
        Some(path) => settings.avifenc_path = path.to_string_lossy().into_owned(),
        None => missing.push("libavif (avifenc.exe), required for AVIF output"),
    }

    missing
}

fn show_missing_tool_message(window: &MainWindow, missing_tools: &[&str]) {
    if missing_tools.is_empty() {
        return;
    }
    let message = format!(
        "Missing external tools:\n- {}\n\nSearched the bundled tools directory, saved paths, and system PATH. Configure missing tools under Tools > Settings.",
        missing_tools.join("\n- ")
    );
    window.set_status_text("External tool setup is required.".into());
    window.set_result_text(message.into());
}

fn run_package_smoke_test(require_tools: bool) {
    let mut settings = AppSettings::default();
    let missing_tools = discover_tool_paths(&mut settings);
    println!("Easy Image Converter {}", application_version());
    println!(
        "Executable directory: {}",
        application_directory().unwrap_or_default().display()
    );
    println!("ImageMagick: {}", settings.magick_path);
    println!("avifenc: {}", settings.avifenc_path);
    if !missing_tools.is_empty() {
        println!("Optional dependency check: {}", missing_tools.join("; "));
        if require_tools {
            std::process::exit(2);
        }
    }
}

fn apply_settings(window: &MainWindow, settings: &AppSettings) {
    window.set_magick_path(settings.magick_path.clone().into());
    window.set_avifenc_path(settings.avifenc_path.clone().into());
    window.set_output_folder(settings.output_folder.clone().into());
    window.set_primary_sort(settings.primary_sort.clone().into());
    window.set_secondary_sort(settings.secondary_sort.clone().into());
    window.set_output_summary(if settings.output_folder.is_empty() {
        "No output folder selected".into()
    } else {
        settings.output_folder.clone().into()
    });
    window.set_output_format(settings.output_format.clone().into());
    window.set_filename_template(settings.filename_template.clone().into());
    window.set_collision_policy(settings.collision_policy.clone().into());
    window.set_target_mode(settings.target_mode.clone().into());
    window.set_megapixels(settings.megapixels.clone().into());
    window.set_target_width(settings.target_width.clone().into());
    window.set_target_height(settings.target_height.clone().into());
    window.set_target_side(settings.target_side.clone().into());
    window.set_keep_ratio(settings.keep_ratio);
    window.set_aspect_handling(settings.aspect_handling.clone().into());
    window.set_resize_condition(settings.resize_condition.clone().into());
    window.set_divisible_enabled(settings.divisible_enabled);
    window.set_divisible_by(settings.divisible_by.clone().into());
    window.set_resize_filter(settings.resize_filter.clone().into());
    window.set_remove_alpha(settings.remove_alpha);
    window.set_background_color(settings.background_color.clone().into());
    window.set_keep_icc(settings.keep_icc);
    window.set_keep_exif(settings.keep_exif);
    window.set_keep_xmp(settings.keep_xmp);
    window.set_keep_parameters(settings.keep_parameters);
    window.set_keep_prompt(settings.keep_prompt);
    window.set_keep_workflow(settings.keep_workflow);
    window.set_png_interlaced(settings.png_interlaced);
    window.set_png_compression_level(i32::from(settings.png_compression_level));
    window.set_png_filter(settings.png_filter.clone().into());
    window.set_jpeg_use_estimated_quality(settings.jpeg_use_estimated_quality);
    window.set_jpeg_quality(i32::from(settings.jpeg_quality));
    window.set_jpeg_progressive(settings.jpeg_progressive);
    window.set_jpeg_optimize_huffman(settings.jpeg_optimize_huffman);
    window.set_jpeg_dct_method(settings.jpeg_dct_method.clone().into());
    window.set_jpeg_subsampling(settings.jpeg_subsampling.clone().into());
    window.set_webp_quality(i32::from(settings.webp_quality));
    window.set_webp_lossless(settings.webp_lossless);
    window.set_webp_target_size_enabled(settings.webp_target_size_enabled);
    window.set_webp_target_size_kb(i32::try_from(settings.webp_target_size_kb).unwrap_or(i32::MAX));
    window.set_webp_method(i32::from(settings.webp_method));
    window.set_webp_filter_strength(i32::from(settings.webp_filter_strength));
    window.set_webp_filter_sharpness(i32::from(settings.webp_filter_sharpness));
    window.set_webp_use_sharp_yuv(settings.webp_use_sharp_yuv);
    window.set_avif_quality_enabled(settings.avif_quality_enabled);
    window.set_avif_quality(i32::from(settings.avif_quality));
    window.set_avif_maximum_bytes_enabled(settings.avif_maximum_bytes_enabled);
    window.set_avif_maximum_bytes(settings.avif_maximum_bytes.clone().into());
    window.set_avif_search_step(i32::from(settings.avif_search_step));
    window.set_avif_reuse_previous_quality(settings.avif_reuse_previous_quality);
    window.set_avif_depth(settings.avif_depth.clone().into());
    window.set_avif_yuv(settings.avif_yuv.clone().into());
    window.set_avif_codec(settings.avif_codec.clone().into());
    window.set_avif_speed(i32::from(settings.avif_speed));
    window.set_avif_jobs(settings.avif_jobs.clone().into());
    window.set_avif_sharp_yuv(settings.avif_sharp_yuv);
}

fn settings_from_window(window: &MainWindow) -> Result<AppSettings, String> {
    let png_compression_level = u8::try_from(window.get_png_compression_level())
        .map_err(|_| "PNG compression level must be between 0 and 9.")?;
    let jpeg_quality = u8::try_from(window.get_jpeg_quality())
        .map_err(|_| "JPEG quality must be between 1 and 100.")?;
    let webp_quality = u8::try_from(window.get_webp_quality())
        .map_err(|_| "WebP quality must be between 0 and 100.")?;
    let webp_target_size_kb = u32::try_from(window.get_webp_target_size_kb())
        .map_err(|_| "WebP target size must be positive.")?;
    let webp_method = u8::try_from(window.get_webp_method())
        .map_err(|_| "WebP method must be between 0 and 6.")?;
    let webp_filter_strength = u8::try_from(window.get_webp_filter_strength())
        .map_err(|_| "WebP filter strength must be between 0 and 100.")?;
    let webp_filter_sharpness = u8::try_from(window.get_webp_filter_sharpness())
        .map_err(|_| "WebP filter sharpness must be between 0 and 7.")?;
    let avif_quality = u8::try_from(window.get_avif_quality())
        .map_err(|_| "AVIF color quality must be between 0 and 100.")?;
    let avif_search_step = u8::try_from(window.get_avif_search_step())
        .map_err(|_| "AVIF search step must be between 1 and 100.")?;
    let avif_speed = u8::try_from(window.get_avif_speed())
        .map_err(|_| "AVIF speed must be between 0 and 10.")?;
    Ok(AppSettings {
        version: 1,
        magick_path: window.get_magick_path().to_string(),
        avifenc_path: window.get_avifenc_path().to_string(),
        output_folder: window.get_output_folder().to_string(),
        primary_sort: window.get_primary_sort().to_string(),
        secondary_sort: window.get_secondary_sort().to_string(),
        output_format: window.get_output_format().to_string(),
        filename_template: window.get_filename_template().to_string(),
        collision_policy: window.get_collision_policy().to_string(),
        target_mode: window.get_target_mode().to_string(),
        megapixels: window.get_megapixels().to_string(),
        target_width: window.get_target_width().to_string(),
        target_height: window.get_target_height().to_string(),
        target_side: window.get_target_side().to_string(),
        keep_ratio: window.get_keep_ratio(),
        aspect_handling: window.get_aspect_handling().to_string(),
        resize_condition: window.get_resize_condition().to_string(),
        divisible_enabled: window.get_divisible_enabled(),
        divisible_by: window.get_divisible_by().to_string(),
        resize_filter: window.get_resize_filter().to_string(),
        remove_alpha: window.get_remove_alpha(),
        background_color: window.get_background_color().to_string(),
        keep_icc: window.get_keep_icc(),
        keep_exif: window.get_keep_exif(),
        keep_xmp: window.get_keep_xmp(),
        keep_parameters: window.get_keep_parameters(),
        keep_prompt: window.get_keep_prompt(),
        keep_workflow: window.get_keep_workflow(),
        png_interlaced: window.get_png_interlaced(),
        png_compression_level,
        png_filter: window.get_png_filter().to_string(),
        jpeg_use_estimated_quality: window.get_jpeg_use_estimated_quality(),
        jpeg_quality,
        jpeg_progressive: window.get_jpeg_progressive(),
        jpeg_optimize_huffman: window.get_jpeg_optimize_huffman(),
        jpeg_dct_method: window.get_jpeg_dct_method().to_string(),
        jpeg_subsampling: window.get_jpeg_subsampling().to_string(),
        webp_quality,
        webp_lossless: window.get_webp_lossless(),
        webp_target_size_enabled: window.get_webp_target_size_enabled(),
        webp_target_size_kb,
        webp_method,
        webp_filter_strength,
        webp_filter_sharpness,
        webp_use_sharp_yuv: window.get_webp_use_sharp_yuv(),
        avif_quality_enabled: window.get_avif_quality_enabled(),
        avif_quality,
        avif_maximum_bytes_enabled: window.get_avif_maximum_bytes_enabled(),
        avif_maximum_bytes: window.get_avif_maximum_bytes().to_string(),
        avif_search_step,
        avif_reuse_previous_quality: window.get_avif_reuse_previous_quality(),
        avif_depth: window.get_avif_depth().to_string(),
        avif_yuv: window.get_avif_yuv().to_string(),
        avif_codec: window.get_avif_codec().to_string(),
        avif_speed,
        avif_jobs: window.get_avif_jobs().to_string(),
        avif_sharp_yuv: window.get_avif_sharp_yuv(),
    })
}

fn save_window_settings(window: &MainWindow) -> Result<(), String> {
    let path = settings::settings_path().map_err(|error| error.to_string())?;
    let settings = settings_from_window(window)?;
    settings::save(&path, &settings).map_err(|error| error.to_string())
}

fn connect_output_folder_picker(window: &MainWindow) {
    let weak_window = window.as_weak();
    window.on_select_output_folder(move || {
        let Some(folder) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        let Some(window) = weak_window.upgrade() else {
            return;
        };
        let folder = folder.to_string_lossy().into_owned();
        window.set_output_folder(folder.clone().into());
        window.set_output_summary(folder.into());
        if let Err(error) = save_window_settings(&window) {
            window.set_status_text(format!("Could not save settings: {error}").into());
        }
    });
}

fn connect_settings(window: &MainWindow, settings_window: &SettingsWindow) {
    let weak_window = window.as_weak();
    let weak_settings = settings_window.as_weak();
    window.on_open_dependency_settings(move || {
        let (Some(window), Some(settings)) = (weak_window.upgrade(), weak_settings.upgrade())
        else {
            return;
        };
        settings.set_magick_path(window.get_magick_path());
        settings.set_avifenc_path(window.get_avifenc_path());
        if let Err(error) = settings.show() {
            window.set_result_text(format!("Error: Could not open Settings: {error}").into());
        }
    });

    let weak_settings = settings_window.as_weak();
    settings_window.on_browse_magick(move || {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("ImageMagick executable", &["exe"])
            .pick_file()
        else {
            return;
        };
        if let Some(settings) = weak_settings.upgrade() {
            settings.set_magick_path(path.to_string_lossy().into_owned().into());
        }
    });

    let weak_settings = settings_window.as_weak();
    settings_window.on_browse_avifenc(move || {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("avifenc executable", &["exe"])
            .pick_file()
        else {
            return;
        };
        if let Some(settings) = weak_settings.upgrade() {
            settings.set_avifenc_path(path.to_string_lossy().into_owned().into());
        }
    });

    let weak_window = window.as_weak();
    let weak_settings = settings_window.as_weak();
    settings_window.on_save_settings(move || {
        let (Some(window), Some(settings)) = (weak_window.upgrade(), weak_settings.upgrade())
        else {
            return;
        };
        window.set_magick_path(settings.get_magick_path());
        window.set_avifenc_path(settings.get_avifenc_path());
        if let Err(error) = save_window_settings(&window) {
            window.set_status_text(format!("Could not save settings: {error}").into());
        }
        let _ = settings.hide();
    });

    let weak_settings = settings_window.as_weak();
    settings_window.on_cancel_settings(move || {
        if let Some(settings) = weak_settings.upgrade() {
            let _ = settings.hide();
        }
    });
}

fn connect_format_settings(window: &MainWindow, format_window: &FormatSettingsWindow) {
    let weak_window = window.as_weak();
    let weak_format = format_window.as_weak();
    window.on_open_format_settings(move || {
        let (Some(window), Some(format_window)) = (weak_window.upgrade(), weak_format.upgrade())
        else {
            return;
        };

        let format_name = match window.get_output_format().as_str() {
            "JPEG - JPEG / JFIF" => "JPEG",
            "WebP - WebP" => "WebP",
            "AVIF - AV1 Image File Format" => "AVIF",
            _ => "PNG",
        };
        format_window.set_format_name(format_name.into());
        copy_format_settings_to_dialog(&window, &format_window);
        if let Err(error) = format_window.show() {
            window
                .set_result_text(format!("Error: Could not open format settings: {error}").into());
        }
    });

    let weak_window = window.as_weak();
    let weak_format = format_window.as_weak();
    format_window.on_save_format_settings(move || {
        let (Some(window), Some(format_window)) = (weak_window.upgrade(), weak_format.upgrade())
        else {
            return;
        };
        copy_format_settings_from_dialog(&format_window, &window);
        if let Err(error) = save_window_settings(&window) {
            window.set_status_text(format!("Could not save settings: {error}").into());
            return;
        }
        window
            .set_status_text(format!("{} settings saved.", format_window.get_format_name()).into());
        let _ = format_window.hide();
    });

    let weak_format = format_window.as_weak();
    format_window.on_cancel_format_settings(move || {
        if let Some(format_window) = weak_format.upgrade() {
            let _ = format_window.hide();
        }
    });
}

fn copy_format_settings_to_dialog(window: &MainWindow, dialog: &FormatSettingsWindow) {
    dialog.set_png_interlaced(window.get_png_interlaced());
    dialog.set_png_compression_level(window.get_png_compression_level());
    dialog.set_png_filter(window.get_png_filter());
    dialog.set_jpeg_use_estimated_quality(window.get_jpeg_use_estimated_quality());
    dialog.set_jpeg_quality(window.get_jpeg_quality());
    dialog.set_jpeg_progressive(window.get_jpeg_progressive());
    dialog.set_jpeg_optimize_huffman(window.get_jpeg_optimize_huffman());
    dialog.set_jpeg_dct_method(window.get_jpeg_dct_method());
    dialog.set_jpeg_subsampling(window.get_jpeg_subsampling());
    dialog.set_webp_quality(window.get_webp_quality());
    dialog.set_webp_lossless(window.get_webp_lossless());
    dialog.set_webp_target_size_enabled(window.get_webp_target_size_enabled());
    dialog.set_webp_target_size_kb(window.get_webp_target_size_kb());
    dialog.set_webp_method(window.get_webp_method());
    dialog.set_webp_filter_strength(window.get_webp_filter_strength());
    dialog.set_webp_filter_sharpness(window.get_webp_filter_sharpness());
    dialog.set_webp_use_sharp_yuv(window.get_webp_use_sharp_yuv());
    dialog.set_avif_quality_enabled(window.get_avif_quality_enabled());
    dialog.set_avif_quality(window.get_avif_quality());
    dialog.set_avif_maximum_bytes_enabled(window.get_avif_maximum_bytes_enabled());
    dialog.set_avif_maximum_bytes(window.get_avif_maximum_bytes());
    dialog.set_avif_search_step(window.get_avif_search_step());
    dialog.set_avif_reuse_previous_quality(window.get_avif_reuse_previous_quality());
    dialog.set_avif_depth(window.get_avif_depth());
    dialog.set_avif_yuv(window.get_avif_yuv());
    dialog.set_avif_codec(window.get_avif_codec());
    dialog.set_avif_speed(window.get_avif_speed());
    dialog.set_avif_jobs(window.get_avif_jobs());
    dialog.set_avif_sharp_yuv(window.get_avif_sharp_yuv());
}

fn copy_format_settings_from_dialog(dialog: &FormatSettingsWindow, window: &MainWindow) {
    window.set_png_interlaced(dialog.get_png_interlaced());
    window.set_png_compression_level(dialog.get_png_compression_level());
    window.set_png_filter(dialog.get_png_filter());
    window.set_jpeg_use_estimated_quality(dialog.get_jpeg_use_estimated_quality());
    window.set_jpeg_quality(dialog.get_jpeg_quality());
    window.set_jpeg_progressive(dialog.get_jpeg_progressive());
    window.set_jpeg_optimize_huffman(dialog.get_jpeg_optimize_huffman());
    window.set_jpeg_dct_method(dialog.get_jpeg_dct_method());
    window.set_jpeg_subsampling(dialog.get_jpeg_subsampling());
    window.set_webp_quality(dialog.get_webp_quality());
    window.set_webp_lossless(dialog.get_webp_lossless());
    window.set_webp_target_size_enabled(dialog.get_webp_target_size_enabled());
    window.set_webp_target_size_kb(dialog.get_webp_target_size_kb());
    window.set_webp_method(dialog.get_webp_method());
    window.set_webp_filter_strength(dialog.get_webp_filter_strength());
    window.set_webp_filter_sharpness(dialog.get_webp_filter_sharpness());
    window.set_webp_use_sharp_yuv(dialog.get_webp_use_sharp_yuv());
    window.set_avif_quality_enabled(dialog.get_avif_quality_enabled());
    window.set_avif_quality(dialog.get_avif_quality());
    window.set_avif_maximum_bytes_enabled(dialog.get_avif_maximum_bytes_enabled());
    window.set_avif_maximum_bytes(dialog.get_avif_maximum_bytes());
    window.set_avif_search_step(dialog.get_avif_search_step());
    window.set_avif_reuse_previous_quality(dialog.get_avif_reuse_previous_quality());
    window.set_avif_depth(dialog.get_avif_depth());
    window.set_avif_yuv(dialog.get_avif_yuv());
    window.set_avif_codec(dialog.get_avif_codec());
    window.set_avif_speed(dialog.get_avif_speed());
    window.set_avif_jobs(dialog.get_avif_jobs());
    window.set_avif_sharp_yuv(dialog.get_avif_sharp_yuv());
}

fn connect_menu(window: &MainWindow, about_window: &AboutWindow) {
    let weak_window = window.as_weak();
    window.on_exit_application(move || {
        if let Some(window) = weak_window.upgrade() {
            let _ = window.hide();
        }
    });

    let weak_window = window.as_weak();
    let weak_about = about_window.as_weak();
    window.on_show_about(move || {
        let (Some(window), Some(about)) = (weak_window.upgrade(), weak_about.upgrade()) else {
            return;
        };
        about.set_version(application_version().into());
        if let Err(error) = about.show() {
            window.set_result_text(format!("Error: Could not open About: {error}").into());
        }
    });

    let weak_about = about_window.as_weak();
    about_window.on_close_about(move || {
        if let Some(about) = weak_about.upgrade() {
            let _ = about.hide();
        }
    });
}

fn application_version() -> String {
    serde_json::from_str::<serde_json::Value>(include_str!("../../../../app-version.json"))
        .ok()
        .and_then(|value| value.get("version")?.as_str().map(str::to_owned))
        .unwrap_or_else(|| "Unknown".into())
}

fn connect_keep_ratio(window: &MainWindow, selected_files: Rc<RefCell<Vec<PathBuf>>>) {
    let weak_window = window.as_weak();
    let width_files = Rc::clone(&selected_files);
    window.on_width_edited(move |value| {
        let Some(window) = weak_window.upgrade() else {
            return;
        };
        if !window.get_keep_ratio() || window.get_target_mode().as_str() != "Width x Height" {
            return;
        }
        if let Ok(dimensions) = proportional_dimensions(&width_files.borrow(), Some(&value), None) {
            window.set_target_height(dimensions.height.to_string().into());
        }
    });

    let weak_window = window.as_weak();
    window.on_height_edited(move |value| {
        let Some(window) = weak_window.upgrade() else {
            return;
        };
        if !window.get_keep_ratio() || window.get_target_mode().as_str() != "Width x Height" {
            return;
        }
        if let Ok(dimensions) =
            proportional_dimensions(&selected_files.borrow(), None, Some(&value))
        {
            window.set_target_width(dimensions.width.to_string().into());
        }
    });
}

fn proportional_dimensions(
    files: &[PathBuf],
    width: Option<&str>,
    height: Option<&str>,
) -> Result<Dimensions, String> {
    let first_file = files.first().ok_or("Select at least one input image.")?;
    let size = imagesize::size(first_file)
        .map_err(|error| format!("Could not read the first image dimensions: {error}"))?;
    let source = Dimensions {
        width: u32::try_from(size.width).map_err(|_| "Source width is too large.")?,
        height: u32::try_from(size.height).map_err(|_| "Source height is too large.")?,
    };
    let target = match (width, height) {
        (Some(value), None) => TargetSize::Width(parse_u32(value, "Width")?),
        (None, Some(value)) => TargetSize::Height(parse_u32(value, "Height")?),
        _ => return Err("Specify either width or height.".into()),
    };
    calculate_resize_plan(source, target, None).map_err(|error| error.to_string())
}

fn connect_file_picker(window: &MainWindow, selected_files: Rc<RefCell<Vec<PathBuf>>>) {
    let weak_window = window.as_weak();
    window.on_select_images(move || {
        let Some(files) = rfd::FileDialog::new()
            .add_filter(
                "Images",
                &[
                    "avif", "bmp", "gif", "jpeg", "jpg", "jxl", "png", "tif", "tiff", "webp",
                ],
            )
            .pick_files()
        else {
            return;
        };

        let Some(window) = weak_window.upgrade() else {
            return;
        };
        let first_file = files.first().cloned();
        *selected_files.borrow_mut() = files;
        window.set_input_summary(
            format!("{} image(s) selected", selected_files.borrow().len()).into(),
        );

        let Some(first_file) = first_file else {
            return;
        };
        match imagesize::size(&first_file) {
            Ok(size) => {
                window.set_source_size(format!("{} x {}", size.width, size.height).into());
                window.set_target_width(size.width.to_string().into());
                window.set_target_height(size.height.to_string().into());
                window.set_result_text("Ready to calculate.".into());
            }
            Err(error) => {
                window.set_source_size("Unknown".into());
                window.set_result_text(
                    format!("Could not read the first image dimensions: {error}").into(),
                );
            }
        }
    });
}

fn connect_preview(window: &MainWindow, selected_files: Rc<RefCell<Vec<PathBuf>>>) {
    let weak_window = window.as_weak();
    window.on_preview_conversion(move || {
        let Some(window) = weak_window.upgrade() else {
            return;
        };

        let result = build_batch_from_window(&window, &selected_files.borrow())
            .map(|batch| format_batch_preview(&batch));
        if let Err(error) = save_window_settings(&window) {
            window.set_status_text(format!("Could not save settings: {error}").into());
        }
        window.set_result_text(match result {
            Ok(message) => message.into(),
            Err(message) => format!("Error: {message}").into(),
        });
    });
}

struct PlannedBatch {
    jobs: Vec<PlannedJob>,
    skipped: Vec<PathBuf>,
    verification_tools: Vec<(&'static str, PathBuf)>,
}

enum PlannedJob {
    Direct(DirectConversionPlan),
    Avif(AvifConversionPlan),
}

struct DirectConversionPlan {
    plan: ConversionPlan,
    metadata: MetadataSelection,
    output_kind: OutputKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OutputKind {
    Png,
    Jpeg,
    Webp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OriginalOutputFormat {
    Png,
    Jpeg,
    Webp,
    Avif,
}

impl OutputKind {
    fn name(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::Webp => "WebP",
        }
    }
}

struct AvifConversionPlan {
    plan: AvifPlan,
    magick_path: PathBuf,
    avifenc_path: PathBuf,
    settings: AvifSettings,
    rate_policy: AvifRatePolicy,
    reuse_previous_quality: bool,
    aspect_handling: AspectHandling,
    resize_filter: String,
    background_color: String,
    remove_alpha: bool,
    metadata: MetadataSelection,
}

#[derive(Clone, Copy)]
enum AvifRatePolicy {
    Quality(u8),
    TargetSize(u64),
    StrictMaximum {
        starting_quality: u8,
        search_step: u8,
        maximum_bytes: u64,
    },
}

fn metadata_selection_from_window(window: &MainWindow) -> MetadataSelection {
    MetadataSelection {
        icc: window.get_keep_icc(),
        exif: window.get_keep_exif(),
        xmp: window.get_keep_xmp(),
        parameters: window.get_keep_parameters(),
        prompt: window.get_keep_prompt(),
        workflow: window.get_keep_workflow(),
    }
}

fn original_output_format(input_path: &Path) -> Result<OriginalOutputFormat, String> {
    let extension = input_path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| {
            format!(
                "{}: Same as original requires a supported filename extension.",
                input_path.display()
            )
        })?;
    match extension.as_str() {
        "png" => Ok(OriginalOutputFormat::Png),
        "jpg" | "jpeg" => Ok(OriginalOutputFormat::Jpeg),
        "webp" => Ok(OriginalOutputFormat::Webp),
        "avif" => Ok(OriginalOutputFormat::Avif),
        _ => Err(format!(
            "{}: Same as original does not support .{} files.",
            input_path.display(),
            extension
        )),
    }
}

fn png_settings_from_window(window: &MainWindow) -> Result<PngSettings, String> {
    let compression_level = u8::try_from(window.get_png_compression_level())
        .ok()
        .filter(|level| *level <= 9)
        .ok_or("PNG compression level must be between 0 and 9.")?;
    Ok(PngSettings {
        interlaced: window.get_png_interlaced(),
        compression_level,
        filter: png_filter_from_text(&window.get_png_filter())?,
    })
}

fn jpeg_settings_from_window(window: &MainWindow) -> Result<JpegSettings, String> {
    let quality = u16::try_from(window.get_jpeg_quality())
        .ok()
        .filter(|quality| (1..=100).contains(quality))
        .ok_or("JPEG quality must be between 1 and 100.")?;
    Ok(JpegSettings {
        quality_mode: if window.get_jpeg_use_estimated_quality() {
            JpegQualityMode::EstimatedWhenPossible
        } else {
            JpegQualityMode::Explicit
        },
        quality,
        progressive: window.get_jpeg_progressive(),
        optimize_huffman: window.get_jpeg_optimize_huffman(),
        dct_method: jpeg_dct_from_text(&window.get_jpeg_dct_method())?,
        subsampling: jpeg_subsampling_from_text(&window.get_jpeg_subsampling())?,
    })
}

fn webp_settings_from_window(window: &MainWindow) -> Result<WebpSettings, String> {
    let quality = u8::try_from(window.get_webp_quality())
        .ok()
        .filter(|quality| *quality <= 100)
        .ok_or("WebP quality must be between 0 and 100.")?;
    let method = u8::try_from(window.get_webp_method())
        .ok()
        .filter(|method| *method <= 6)
        .ok_or("WebP method must be between 0 and 6.")?;
    let filter_strength = u8::try_from(window.get_webp_filter_strength())
        .ok()
        .filter(|strength| *strength <= 100)
        .ok_or("WebP filter strength must be between 0 and 100.")?;
    let filter_sharpness = u8::try_from(window.get_webp_filter_sharpness())
        .ok()
        .filter(|sharpness| *sharpness <= 7)
        .ok_or("WebP filter sharpness must be between 0 and 7.")?;
    let target_size_bytes = if window.get_webp_target_size_enabled() {
        let kilobytes = u64::try_from(window.get_webp_target_size_kb())
            .ok()
            .filter(|value| *value > 0)
            .ok_or("WebP target size must be positive.")?;
        Some(
            kilobytes
                .checked_mul(1024)
                .ok_or("WebP target size is too large.")?,
        )
    } else {
        None
    };
    Ok(WebpSettings {
        quality,
        lossless: window.get_webp_lossless(),
        target_size_bytes,
        method,
        filter_strength,
        filter_sharpness,
        use_sharp_yuv: window.get_webp_use_sharp_yuv(),
    })
}

fn avif_settings_from_window(
    window: &MainWindow,
) -> Result<(AvifSettings, AvifRatePolicy), String> {
    let quality_enabled = window.get_avif_quality_enabled();
    let maximum_enabled = window.get_avif_maximum_bytes_enabled();
    if !quality_enabled && !maximum_enabled {
        return Err("Enable AVIF color quality, maximum bytes, or both.".into());
    }
    let quality = u8::try_from(window.get_avif_quality())
        .ok()
        .filter(|quality| *quality <= 100)
        .ok_or("AVIF color quality must be between 0 and 100.")?;
    let maximum_bytes = if maximum_enabled {
        Some(parse_u64(
            &window.get_avif_maximum_bytes(),
            "AVIF maximum bytes",
        )?)
    } else {
        None
    };
    let search_step = u8::try_from(window.get_avif_search_step())
        .ok()
        .filter(|step| *step > 0)
        .ok_or("AVIF search step must be between 1 and 100.")?;
    let rate_policy = match (quality_enabled, maximum_bytes) {
        (true, Some(maximum_bytes)) => AvifRatePolicy::StrictMaximum {
            starting_quality: quality,
            search_step,
            maximum_bytes,
        },
        (true, None) => AvifRatePolicy::Quality(quality),
        (false, Some(maximum_bytes)) => AvifRatePolicy::TargetSize(maximum_bytes),
        (false, None) => unreachable!(),
    };
    Ok((
        AvifSettings {
            codec: window.get_avif_codec().to_string(),
            speed: u8::try_from(window.get_avif_speed())
                .ok()
                .filter(|speed| *speed <= 10)
                .ok_or("AVIF speed must be between 0 and 10.")?,
            jobs: window.get_avif_jobs().to_string(),
            depth: parse_u8(&window.get_avif_depth(), "AVIF depth")?,
            yuv: avif_yuv_from_text(&window.get_avif_yuv())?,
            sharp_yuv: window.get_avif_sharp_yuv(),
        },
        rate_policy,
    ))
}

fn build_batch_from_window(window: &MainWindow, files: &[PathBuf]) -> Result<PlannedBatch, String> {
    if files.is_empty() {
        return Err("Select at least one input image.".into());
    }
    let files = sorted_input_files(
        files,
        input_sort_from_text(&window.get_primary_sort())?,
        input_sort_from_text(&window.get_secondary_sort())?,
    )?;
    let output_directory = PathBuf::from(window.get_output_folder().as_str());
    if !output_directory.is_dir() {
        return Err("Select an existing output folder.".into());
    }
    let magick_path = PathBuf::from(window.get_magick_path().as_str().trim());
    validate_tool_path(&magick_path, "ImageMagick")?;
    let target = target_size_from_window(window)?;
    let divisible_by = if window.get_divisible_enabled() {
        Some(parse_u32(&window.get_divisible_by(), "Divisible by")?)
    } else {
        None
    };
    let aspect = aspect_from_text(&window.get_aspect_handling())?;
    let condition = condition_from_text(&window.get_resize_condition())?;
    let collision_policy = collision_from_text(&window.get_collision_policy())?;
    let filename_template = window.get_filename_template();
    let resize_filter = window.get_resize_filter();
    if resize_filter.trim().is_empty() {
        return Err("Select a scaling method.".into());
    }
    let background_color = window.get_background_color();
    if background_color.trim().is_empty()
        && (window.get_remove_alpha() || aspect == AspectHandling::Pad)
    {
        return Err("Enter a background color for padding or alpha removal.".into());
    }
    let mut reserved_paths = HashSet::new();
    let mut jobs = Vec::new();
    let mut skipped = Vec::new();
    let mut verification_tools = vec![("ImageMagick", magick_path.clone())];
    let metadata = metadata_selection_from_window(window);

    match window.get_output_format().as_str() {
        "Same as original" => {
            for (offset, input_path) in files.iter().enumerate() {
                let source = image_dimensions(input_path)?;
                match original_output_format(input_path)? {
                    OriginalOutputFormat::Png => {
                        let settings = PngPlanSettings {
                            magick_path: &magick_path,
                            output_directory: &output_directory,
                            filename_template: filename_template.as_str(),
                            collision_policy,
                            target_size: target,
                            divisible_by,
                            aspect_handling: aspect,
                            resize_condition: condition,
                            resize_filter: resize_filter.as_str(),
                            background_color: background_color.as_str(),
                            remove_alpha: window.get_remove_alpha(),
                            png: png_settings_from_window(window)?,
                            metadata,
                        };
                        collect_plan(
                            input_path,
                            build_png_plan(
                                input_path,
                                source,
                                offset + 1,
                                &settings,
                                &mut reserved_paths,
                            ),
                            &mut jobs,
                            &mut skipped,
                            metadata,
                            OutputKind::Png,
                        )?;
                    }
                    OriginalOutputFormat::Jpeg => {
                        let settings = JpegPlanSettings {
                            magick_path: &magick_path,
                            output_directory: &output_directory,
                            filename_template: filename_template.as_str(),
                            collision_policy,
                            target_size: target,
                            divisible_by,
                            aspect_handling: aspect,
                            resize_condition: condition,
                            resize_filter: resize_filter.as_str(),
                            background_color: background_color.as_str(),
                            remove_alpha: window.get_remove_alpha(),
                            jpeg: jpeg_settings_from_window(window)?,
                            metadata,
                        };
                        collect_plan(
                            input_path,
                            build_jpeg_plan(
                                input_path,
                                source,
                                offset + 1,
                                &settings,
                                &mut reserved_paths,
                            ),
                            &mut jobs,
                            &mut skipped,
                            metadata,
                            OutputKind::Jpeg,
                        )?;
                    }
                    OriginalOutputFormat::Webp => {
                        let settings = WebpPlanSettings {
                            magick_path: &magick_path,
                            output_directory: &output_directory,
                            filename_template: filename_template.as_str(),
                            collision_policy,
                            target_size: target,
                            divisible_by,
                            aspect_handling: aspect,
                            resize_condition: condition,
                            resize_filter: resize_filter.as_str(),
                            background_color: background_color.as_str(),
                            remove_alpha: window.get_remove_alpha(),
                            webp: webp_settings_from_window(window)?,
                            metadata,
                        };
                        collect_plan(
                            input_path,
                            build_webp_plan(
                                input_path,
                                source,
                                offset + 1,
                                &settings,
                                &mut reserved_paths,
                            ),
                            &mut jobs,
                            &mut skipped,
                            metadata,
                            OutputKind::Webp,
                        )?;
                    }
                    OriginalOutputFormat::Avif => {
                        let avifenc_path = PathBuf::from(window.get_avifenc_path().as_str().trim());
                        validate_tool_path(&avifenc_path, "avifenc")?;
                        if !verification_tools
                            .iter()
                            .any(|(name, _)| *name == "avifenc")
                        {
                            verification_tools.push(("avifenc", avifenc_path.clone()));
                        }
                        let (settings, rate_policy) = avif_settings_from_window(window)?;
                        let plan_settings = AvifPlanSettings {
                            output_directory: &output_directory,
                            filename_template: filename_template.as_str(),
                            collision_policy,
                            target_size: target,
                            divisible_by,
                            aspect_handling: aspect,
                            resize_condition: condition,
                        };
                        match build_avif_plan(
                            input_path,
                            source,
                            offset + 1,
                            &plan_settings,
                            &mut reserved_paths,
                        )
                        .map_err(|error| format!("{}: {error}", input_path.display()))?
                        {
                            Some(plan) => {
                                reject_in_place_output(input_path, &plan.output_path)?;
                                jobs.push(PlannedJob::Avif(AvifConversionPlan {
                                    plan,
                                    magick_path: magick_path.clone(),
                                    avifenc_path,
                                    settings,
                                    rate_policy,
                                    reuse_previous_quality: window
                                        .get_avif_reuse_previous_quality(),
                                    aspect_handling: aspect,
                                    resize_filter: resize_filter.to_string(),
                                    background_color: background_color.to_string(),
                                    remove_alpha: window.get_remove_alpha(),
                                    metadata,
                                }));
                            }
                            None => skipped.push(input_path.clone()),
                        }
                    }
                }
            }
        }
        "PNG - Portable Network Graphics" => {
            let compression_level = u8::try_from(window.get_png_compression_level())
                .ok()
                .filter(|level| *level <= 9)
                .ok_or("PNG compression level must be between 0 and 9.")?;
            let settings = PngPlanSettings {
                magick_path: &magick_path,
                output_directory: &output_directory,
                filename_template: filename_template.as_str(),
                collision_policy,
                target_size: target,
                divisible_by,
                aspect_handling: aspect,
                resize_condition: condition,
                resize_filter: resize_filter.as_str(),
                background_color: background_color.as_str(),
                remove_alpha: window.get_remove_alpha(),
                png: PngSettings {
                    interlaced: window.get_png_interlaced(),
                    compression_level,
                    filter: png_filter_from_text(&window.get_png_filter())?,
                },
                metadata,
            };
            for (offset, input_path) in files.iter().enumerate() {
                let source = image_dimensions(input_path)?;
                collect_plan(
                    input_path,
                    build_png_plan(
                        input_path,
                        source,
                        offset + 1,
                        &settings,
                        &mut reserved_paths,
                    ),
                    &mut jobs,
                    &mut skipped,
                    metadata,
                    OutputKind::Png,
                )?;
            }
        }
        "JPEG - JPEG / JFIF" => {
            let quality = u16::try_from(window.get_jpeg_quality())
                .ok()
                .filter(|quality| (1..=100).contains(quality))
                .ok_or("JPEG quality must be between 1 and 100.")?;
            let settings = JpegPlanSettings {
                magick_path: &magick_path,
                output_directory: &output_directory,
                filename_template: filename_template.as_str(),
                collision_policy,
                target_size: target,
                divisible_by,
                aspect_handling: aspect,
                resize_condition: condition,
                resize_filter: resize_filter.as_str(),
                background_color: background_color.as_str(),
                remove_alpha: window.get_remove_alpha(),
                jpeg: JpegSettings {
                    quality_mode: if window.get_jpeg_use_estimated_quality() {
                        JpegQualityMode::EstimatedWhenPossible
                    } else {
                        JpegQualityMode::Explicit
                    },
                    quality,
                    progressive: window.get_jpeg_progressive(),
                    optimize_huffman: window.get_jpeg_optimize_huffman(),
                    dct_method: jpeg_dct_from_text(&window.get_jpeg_dct_method())?,
                    subsampling: jpeg_subsampling_from_text(&window.get_jpeg_subsampling())?,
                },
                metadata,
            };
            for (offset, input_path) in files.iter().enumerate() {
                let source = image_dimensions(input_path)?;
                collect_plan(
                    input_path,
                    build_jpeg_plan(
                        input_path,
                        source,
                        offset + 1,
                        &settings,
                        &mut reserved_paths,
                    ),
                    &mut jobs,
                    &mut skipped,
                    metadata,
                    OutputKind::Jpeg,
                )?;
            }
        }
        "WebP - WebP" => {
            let quality = u8::try_from(window.get_webp_quality())
                .ok()
                .filter(|quality| *quality <= 100)
                .ok_or("WebP quality must be between 0 and 100.")?;
            let method = u8::try_from(window.get_webp_method())
                .ok()
                .filter(|method| *method <= 6)
                .ok_or("WebP method must be between 0 and 6.")?;
            let filter_strength = u8::try_from(window.get_webp_filter_strength())
                .ok()
                .filter(|strength| *strength <= 100)
                .ok_or("WebP filter strength must be between 0 and 100.")?;
            let filter_sharpness = u8::try_from(window.get_webp_filter_sharpness())
                .ok()
                .filter(|sharpness| *sharpness <= 7)
                .ok_or("WebP filter sharpness must be between 0 and 7.")?;
            let target_size_bytes = if window.get_webp_target_size_enabled() {
                let kilobytes = u64::try_from(window.get_webp_target_size_kb())
                    .ok()
                    .filter(|value| *value > 0)
                    .ok_or("WebP target size must be positive.")?;
                Some(
                    kilobytes
                        .checked_mul(1024)
                        .ok_or("WebP target size is too large.")?,
                )
            } else {
                None
            };
            let settings = WebpPlanSettings {
                magick_path: &magick_path,
                output_directory: &output_directory,
                filename_template: filename_template.as_str(),
                collision_policy,
                target_size: target,
                divisible_by,
                aspect_handling: aspect,
                resize_condition: condition,
                resize_filter: resize_filter.as_str(),
                background_color: background_color.as_str(),
                remove_alpha: window.get_remove_alpha(),
                webp: WebpSettings {
                    quality,
                    lossless: window.get_webp_lossless(),
                    target_size_bytes,
                    method,
                    filter_strength,
                    filter_sharpness,
                    use_sharp_yuv: window.get_webp_use_sharp_yuv(),
                },
                metadata,
            };
            for (offset, input_path) in files.iter().enumerate() {
                let source = image_dimensions(input_path)?;
                collect_plan(
                    input_path,
                    build_webp_plan(
                        input_path,
                        source,
                        offset + 1,
                        &settings,
                        &mut reserved_paths,
                    ),
                    &mut jobs,
                    &mut skipped,
                    metadata,
                    OutputKind::Webp,
                )?;
            }
        }
        "AVIF - AV1 Image File Format" => {
            let avifenc_path = PathBuf::from(window.get_avifenc_path().as_str().trim());
            validate_tool_path(&avifenc_path, "avifenc")?;
            verification_tools.push(("avifenc", avifenc_path.clone()));
            let quality_enabled = window.get_avif_quality_enabled();
            let maximum_enabled = window.get_avif_maximum_bytes_enabled();
            if !quality_enabled && !maximum_enabled {
                return Err("Enable AVIF color quality, maximum bytes, or both.".into());
            }
            let quality = u8::try_from(window.get_avif_quality())
                .ok()
                .filter(|quality| *quality <= 100)
                .ok_or("AVIF color quality must be between 0 and 100.")?;
            let maximum_bytes = if maximum_enabled {
                Some(parse_u64(
                    &window.get_avif_maximum_bytes(),
                    "AVIF maximum bytes",
                )?)
            } else {
                None
            };
            let search_step = u8::try_from(window.get_avif_search_step())
                .ok()
                .filter(|step| *step > 0)
                .ok_or("AVIF search step must be between 1 and 100.")?;
            let rate_policy = match (quality_enabled, maximum_bytes) {
                (true, Some(maximum_bytes)) => AvifRatePolicy::StrictMaximum {
                    starting_quality: quality,
                    search_step,
                    maximum_bytes,
                },
                (true, None) => AvifRatePolicy::Quality(quality),
                (false, Some(maximum_bytes)) => AvifRatePolicy::TargetSize(maximum_bytes),
                (false, None) => unreachable!(),
            };
            let avif_settings = AvifSettings {
                codec: window.get_avif_codec().to_string(),
                speed: u8::try_from(window.get_avif_speed())
                    .ok()
                    .filter(|speed| *speed <= 10)
                    .ok_or("AVIF speed must be between 0 and 10.")?,
                jobs: window.get_avif_jobs().to_string(),
                depth: parse_u8(&window.get_avif_depth(), "AVIF depth")?,
                yuv: avif_yuv_from_text(&window.get_avif_yuv())?,
                sharp_yuv: window.get_avif_sharp_yuv(),
            };
            let settings = AvifPlanSettings {
                output_directory: &output_directory,
                filename_template: filename_template.as_str(),
                collision_policy,
                target_size: target,
                divisible_by,
                aspect_handling: aspect,
                resize_condition: condition,
            };
            for (offset, input_path) in files.iter().enumerate() {
                let source = image_dimensions(input_path)?;
                match build_avif_plan(
                    input_path,
                    source,
                    offset + 1,
                    &settings,
                    &mut reserved_paths,
                )
                .map_err(|error| format!("{}: {error}", input_path.display()))?
                {
                    Some(plan) => {
                        reject_in_place_output(input_path, &plan.output_path)?;
                        jobs.push(PlannedJob::Avif(AvifConversionPlan {
                            plan,
                            magick_path: magick_path.clone(),
                            avifenc_path: avifenc_path.clone(),
                            settings: avif_settings.clone(),
                            rate_policy,
                            reuse_previous_quality: window.get_avif_reuse_previous_quality(),
                            aspect_handling: aspect,
                            resize_filter: resize_filter.to_string(),
                            background_color: background_color.to_string(),
                            remove_alpha: window.get_remove_alpha(),
                            metadata,
                        }));
                    }
                    None => skipped.push(input_path.clone()),
                }
            }
        }
        value => return Err(format!("Unsupported output format: {value}")),
    }

    Ok(PlannedBatch {
        jobs,
        skipped,
        verification_tools,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InputSort {
    FileName,
    FileSize,
    TotalPixels,
}

#[derive(Debug)]
struct SortableInput {
    path: PathBuf,
    file_name: String,
    file_size: u64,
    total_pixels: u64,
}

fn input_sort_from_text(value: &str) -> Result<InputSort, String> {
    match value {
        "File name" => Ok(InputSort::FileName),
        "File size" => Ok(InputSort::FileSize),
        "Total pixels" => Ok(InputSort::TotalPixels),
        _ => Err(format!("Unknown input sort option: {value}")),
    }
}

fn compare_input(left: &SortableInput, right: &SortableInput, sort: InputSort) -> CompareOrdering {
    match sort {
        InputSort::FileName => left.file_name.cmp(&right.file_name),
        InputSort::FileSize => left.file_size.cmp(&right.file_size),
        InputSort::TotalPixels => left.total_pixels.cmp(&right.total_pixels),
    }
}

fn sort_input_records(records: &mut [SortableInput], primary: InputSort, secondary: InputSort) {
    records.sort_by(|left, right| {
        compare_input(left, right, primary).then_with(|| compare_input(left, right, secondary))
    });
}

fn sorted_input_files(
    files: &[PathBuf],
    primary: InputSort,
    secondary: InputSort,
) -> Result<Vec<PathBuf>, String> {
    if primary == secondary {
        return Err("Primary and secondary input sorting must use different options.".into());
    }

    let mut records = Vec::with_capacity(files.len());
    for path in files {
        let dimensions = imagesize::size(path)
            .map_err(|error| format!("Could not read {} dimensions: {error}", path.display()))?;
        let width = u64::try_from(dimensions.width)
            .map_err(|_| format!("{} width is too large.", path.display()))?;
        let height = u64::try_from(dimensions.height)
            .map_err(|_| format!("{} height is too large.", path.display()))?;
        let total_pixels = width
            .checked_mul(height)
            .ok_or_else(|| format!("{} pixel count is too large.", path.display()))?;
        let file_size = fs::metadata(path)
            .map_err(|error| format!("Could not read {} file size: {error}", path.display()))?
            .len();
        let file_name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .to_lowercase();
        records.push(SortableInput {
            path: path.clone(),
            file_name,
            file_size,
            total_pixels,
        });
    }

    sort_input_records(&mut records, primary, secondary);
    Ok(records.into_iter().map(|record| record.path).collect())
}

fn collect_plan(
    input_path: &Path,
    result: Result<Option<ConversionPlan>, converter_core::PlanError>,
    jobs: &mut Vec<PlannedJob>,
    skipped: &mut Vec<PathBuf>,
    metadata: MetadataSelection,
    output_kind: OutputKind,
) -> Result<(), String> {
    match result.map_err(|error| format!("{}: {error}", input_path.display()))? {
        Some(plan) => {
            reject_in_place_output(input_path, &plan.output_path)?;
            jobs.push(PlannedJob::Direct(DirectConversionPlan {
                plan,
                metadata,
                output_kind,
            }));
        }
        None => skipped.push(input_path.to_path_buf()),
    }
    Ok(())
}

fn reject_in_place_output(input_path: &Path, output_path: &Path) -> Result<(), String> {
    let input = comparable_path(input_path);
    let output = comparable_path(output_path);
    #[cfg(windows)]
    let same = input
        .to_string_lossy()
        .eq_ignore_ascii_case(&output.to_string_lossy());
    #[cfg(not(windows))]
    let same = input == output;
    if same {
        return Err(format!(
            "{}: the output path is the source file. Choose Add number, another filename template, or another output folder.",
            input_path.display()
        ));
    }
    Ok(())
}

fn comparable_path(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| {
        let Some(parent) = path.parent() else {
            return path.to_path_buf();
        };
        let Some(filename) = path.file_name() else {
            return path.to_path_buf();
        };
        fs::canonicalize(parent)
            .map(|parent| parent.join(filename))
            .unwrap_or_else(|_| path.to_path_buf())
    })
}

fn format_batch_preview(batch: &PlannedBatch) -> String {
    let mut preview = Vec::new();
    for (offset, job) in batch.jobs.iter().enumerate() {
        match job {
            PlannedJob::Direct(plan) => {
                let mut commands = format_command(&plan.plan.command);
                if let Some(fallback) = &plan.plan.oversized_fallback {
                    commands.push_str(&format!(
                        "\nIf the first output exceeds {} bytes, retry with native target-size:\n{}",
                        fallback.target_bytes,
                        format_command(&fallback.command)
                    ));
                }
                preview.push(format!(
                    "[{}] {} -> {} ({} x {})\n{}",
                    offset + 1,
                    plan.plan.input_path.display(),
                    plan.plan.output_path.display(),
                    plan.plan.dimensions.width,
                    plan.plan.dimensions.height,
                    commands
                ));
            }
            PlannedJob::Avif(avif) => {
                let intermediate = Path::new(r"<temporary>\intermediate.png");
                let candidate = Path::new(r"<temporary>\candidate.avif");
                let magick = build_avif_intermediate_command(
                    &avif.magick_path,
                    &avif.plan.input_path,
                    intermediate,
                    avif_intermediate_options(avif),
                )
                .map(|command| format_command(&command))
                .unwrap_or_else(|error| format!("Invalid ImageMagick command: {error}"));
                let rate_control = initial_avif_rate_control(avif.rate_policy);
                let encoder = build_avif_command(
                    &avif.avifenc_path,
                    intermediate,
                    candidate,
                    &avif.settings,
                    rate_control,
                    AvifMetadataFiles::default(),
                )
                .map(|command| format_command(&command))
                .unwrap_or_else(|error| format!("Invalid avifenc command: {error}"));
                let queue_policy = if avif.reuse_previous_quality {
                    "\nQueue search: later AVIF images start from the previous final quality."
                } else {
                    ""
                };
                preview.push(format!(
                    "[{}] {} -> {} ({} x {})\n{}{}\n{}\n{}",
                    offset + 1,
                    avif.plan.input_path.display(),
                    avif.plan.output_path.display(),
                    avif.plan.dimensions.width,
                    avif.plan.dimensions.height,
                    avif_policy_description(avif.rate_policy),
                    queue_policy,
                    magick,
                    encoder
                ));
            }
        }
    }
    for input_path in &batch.skipped {
        preview.push(format!(
            "Skipped input because its planned output already exists: {}",
            input_path.display()
        ));
    }
    preview.join("\n\n")
}

fn connect_conversion(
    window: &MainWindow,
    selected_files: Rc<RefCell<Vec<PathBuf>>>,
    cancellation: Arc<AtomicBool>,
) {
    let cancel_flag = Arc::clone(&cancellation);
    window.on_cancel_conversion(move || {
        cancel_flag.store(true, Ordering::Relaxed);
    });

    let weak_window = window.as_weak();
    window.on_start_conversion(move || {
        let Some(window) = weak_window.upgrade() else {
            return;
        };
        let batch = match build_batch_from_window(&window, &selected_files.borrow()) {
            Ok(batch) => batch,
            Err(error) => {
                window.set_result_text(format!("Error: {error}").into());
                window.set_status_text("Could not start conversion.".into());
                return;
            }
        };
        if let Err(error) = save_window_settings(&window) {
            window.set_status_text(format!("Could not save settings: {error}").into());
        }
        if batch.jobs.is_empty() {
            window.set_result_text(format_batch_preview(&batch).into());
            window.set_status_text("Nothing to convert.".into());
            return;
        }

        cancellation.store(false, Ordering::Relaxed);
        clear_pending_log();
        window.set_converting(true);
        window.set_status_text("Verifying dependencies...".into());
        window.set_result_text("".into());

        let worker_window = window.as_weak();
        let worker_cancellation = Arc::clone(&cancellation);
        thread::spawn(move || execute_batch(batch, worker_cancellation, worker_window));
    });
}

fn execute_batch(
    batch: PlannedBatch,
    cancellation: Arc<AtomicBool>,
    window: slint::Weak<MainWindow>,
) {
    let skipped = batch.skipped.len();
    if batch.jobs.is_empty() {
        finish_conversion(&window, 0, skipped, 0, false);
        return;
    }

    for (name, path) in &batch.verification_tools {
        if let Err(error) = verify_tool(name, path, &window) {
            post_log(&window, error);
            finish_conversion(&window, 0, skipped, batch.jobs.len(), false);
            return;
        }
    }

    let total = batch.jobs.len();
    let mut converted = 0;
    let mut failed = 0;
    let mut previous_avif_quality = None;
    for (offset, job) in batch.jobs.into_iter().enumerate() {
        if cancellation.load(Ordering::Relaxed) {
            finish_conversion(&window, converted, skipped, failed, true);
            return;
        }
        post_status(&window, format!("Converting {} of {total}...", offset + 1));
        let (input_path, output_path, dimensions) = job_details(&job);
        let output_existed = output_path.exists();
        post_log(
            &window,
            format!(
                "\n[{}] {} -> {} ({} x {})",
                offset + 1,
                input_path.display(),
                output_path.display(),
                dimensions.width,
                dimensions.height
            ),
        );
        let result = match &job {
            PlannedJob::Direct(plan) => {
                run_direct_conversion(plan, &cancellation, &window).map(|()| None)
            }
            PlannedJob::Avif(plan) => {
                run_avif_conversion(plan, previous_avif_quality, &cancellation, &window)
            }
        };
        match result {
            Ok(selected_quality) => {
                if let Some(quality) = selected_quality {
                    previous_avif_quality = Some(quality);
                }
                converted += 1;
                let format = output_path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .unwrap_or("image")
                    .to_uppercase();
                post_log(
                    &window,
                    format!("Wrote {format}: {}", output_path.display()),
                );
            }
            Err(error) if cancellation.load(Ordering::Relaxed) => {
                remove_new_failed_output(output_path, output_existed, &window);
                post_log(&window, error);
                finish_conversion(&window, converted, skipped, failed, true);
                return;
            }
            Err(error) => {
                remove_new_failed_output(output_path, output_existed, &window);
                failed += 1;
                post_log(&window, format!("Conversion failed: {error}"));
            }
        }
    }

    finish_conversion(&window, converted, skipped, failed, false);
}

fn remove_new_failed_output(
    output_path: &Path,
    output_existed: bool,
    window: &slint::Weak<MainWindow>,
) {
    if output_existed || !output_path.exists() {
        return;
    }
    match fs::remove_file(output_path) {
        Ok(()) => post_log(
            window,
            format!("Removed incomplete output: {}", output_path.display()),
        ),
        Err(error) => post_log(
            window,
            format!(
                "Could not remove incomplete output {}: {error}",
                output_path.display()
            ),
        ),
    }
}

fn run_direct_conversion(
    direct: &DirectConversionPlan,
    cancellation: &AtomicBool,
    window: &slint::Weak<MainWindow>,
) -> Result<(), String> {
    let source_profiles = inspect_and_log_metadata(
        &direct.plan.command.program,
        &direct.plan.input_path,
        direct.metadata,
        direct.output_kind.name(),
        window,
    )?;
    let png_icc = if direct.output_kind == OutputKind::Png
        && direct.metadata.icc
        && source_profiles.contains("icc")
    {
        let profile = extract_profile_bytes(
            &direct.plan.command.program,
            &direct.plan.input_path,
            "icc",
            cancellation,
            window,
        )?;
        post_log(
            window,
            "Metadata ICC: extracted for explicit PNG storage.".into(),
        );
        Some(profile)
    } else {
        None
    };
    let png_xmp = if direct.output_kind == OutputKind::Png && direct.metadata.xmp {
        let xmp = if let Some(xmp) = extract_jpeg_xmp(&direct.plan.input_path)
            .map_err(|error| format!("JPEG XMP inspection failed: {error}"))?
        {
            Some(xmp)
        } else if source_profiles.contains("xmp") {
            Some(extract_profile_bytes(
                &direct.plan.command.program,
                &direct.plan.input_path,
                "xmp",
                cancellation,
                window,
            )?)
        } else {
            None
        };
        if xmp.is_some() {
            post_log(
                window,
                "Metadata XMP: extracted for XnView-compatible PNG storage.".into(),
            );
        }
        xmp
    } else {
        None
    };
    post_log(window, format_command(&direct.plan.command));
    run_tool_command(&direct.plan.command, cancellation, window)?;

    if let Some(fallback) = &direct.plan.oversized_fallback {
        let initial_bytes = fs::metadata(&direct.plan.output_path)
            .map_err(|error| format!("Could not measure WebP output: {error}"))?
            .len();
        post_log(
            window,
            format!(
                "WebP quality output produced {initial_bytes} bytes; target is {} bytes.",
                fallback.target_bytes
            ),
        );
        if initial_bytes > fallback.target_bytes {
            post_log(
                window,
                "Quality output exceeds the target; retrying with native WebP target-size mode."
                    .into(),
            );
            post_log(window, format_command(&fallback.command));
            run_tool_command(&fallback.command, cancellation, window)?;
            let final_bytes = fs::metadata(&direct.plan.output_path)
                .map_err(|error| format!("Could not measure final WebP output: {error}"))?
                .len();
            post_log(
                window,
                format!("Native WebP target-size output produced {final_bytes} bytes."),
            );
        } else {
            post_log(
                window,
                "Quality output is within the target; native target-size mode was not needed."
                    .into(),
            );
        }
    }

    if direct.output_kind == OutputKind::Png {
        let preserved = preserve_selected_png_metadata(
            &direct.plan.input_path,
            &direct.plan.output_path,
            direct.metadata,
            png_icc.as_deref(),
            png_xmp.as_deref(),
        )
        .map_err(|error| format!("PNG text metadata preservation failed: {error}"))?;
        for field in preserved {
            if field.found {
                post_log(window, format!("Metadata {}: preserved.", field.keyword));
            }
        }
    }

    verify_preserved_profiles(
        &direct.plan.command.program,
        &direct.plan.output_path,
        direct.metadata,
        &source_profiles,
        window,
    )
}

fn extract_profile_bytes(
    magick_path: &Path,
    input_path: &Path,
    profile: &str,
    cancellation: &AtomicBool,
    window: &slint::Weak<MainWindow>,
) -> Result<Vec<u8>, String> {
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let output_path = std::env::temp_dir().join(format!(
        "EasyImageConverter-Rust-{}-{counter}.{profile}",
        std::process::id()
    ));
    let command = ToolCommand {
        program: magick_path.to_path_buf(),
        arguments: vec![
            input_path.as_os_str().to_owned(),
            format!("{profile}:{}", output_path.display()).into(),
        ],
    };
    post_log(window, format_command(&command));
    let result = run_tool_command(&command, cancellation, window).and_then(|()| {
        fs::read(&output_path).map_err(|error| {
            format!(
                "Could not read extracted {} metadata: {error}",
                profile.to_ascii_uppercase()
            )
        })
    });
    let _ = fs::remove_file(&output_path);
    let bytes = result?;
    if bytes.is_empty() {
        return Err(format!(
            "Extracted {} metadata was empty.",
            profile.to_ascii_uppercase()
        ));
    }
    Ok(bytes)
}

fn inspect_and_log_metadata(
    magick_path: &Path,
    input_path: &Path,
    selection: MetadataSelection,
    output_format: &str,
    window: &slint::Weak<MainWindow>,
) -> Result<HashSet<String>, String> {
    let mut profiles = inspect_profiles(magick_path, input_path)?;
    if selection.xmp
        && !profiles.contains("xmp")
        && extract_jpeg_xmp(input_path)
            .map_err(|error| format!("JPEG XMP inspection failed: {error}"))?
            .is_some()
    {
        profiles.insert("xmp".into());
    }
    for (name, enabled) in [
        ("ICC", selection.icc),
        ("EXIF", selection.exif),
        ("XMP", selection.xmp),
    ] {
        let present = profiles.contains(&name.to_ascii_lowercase());
        let status = if !enabled {
            "disabled"
        } else if present {
            "present; preserving"
        } else {
            "missing"
        };
        post_log(window, format!("Metadata {name}: {status}."));
    }
    for (name, enabled) in selection.text_keywords() {
        if !enabled {
            post_log(window, format!("Metadata {name}: disabled."));
            continue;
        }
        let present = inspect_property(magick_path, input_path, name)?;
        if !present {
            post_log(window, format!("Metadata {name}: missing."));
        } else if output_format == "PNG" {
            post_log(window, format!("Metadata {name}: present; preserving."));
        } else {
            post_log(
                window,
                format!(
                    "Metadata {name}: present but unsupported for {output_format}; not preserved."
                ),
            );
        }
    }
    Ok(profiles)
}

fn inspect_profiles(magick_path: &Path, input_path: &Path) -> Result<HashSet<String>, String> {
    let output = Command::new(magick_path)
        .args(["identify", "-quiet", "-format", "%[profiles]", "--"])
        .arg(input_path)
        .output()
        .map_err(|error| format!("Metadata inspection failed: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "Metadata profile inspection failed for {}: {}",
            input_path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .split(|character: char| character.is_whitespace() || character == ',')
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_lowercase)
        .collect())
}

fn inspect_property(magick_path: &Path, input_path: &Path, name: &str) -> Result<bool, String> {
    let format = format!("%[property:{name}]");
    let output = Command::new(magick_path)
        .args(["identify", "-quiet", "-format", format.as_str(), "--"])
        .arg(input_path)
        .output()
        .map_err(|error| format!("Metadata {name} inspection failed: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "Metadata {name} inspection failed for {}: {}",
            input_path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(!output.stdout.is_empty())
}

fn verify_preserved_profiles(
    magick_path: &Path,
    output_path: &Path,
    selection: MetadataSelection,
    source_profiles: &HashSet<String>,
    window: &slint::Weak<MainWindow>,
) -> Result<(), String> {
    let output_profiles = inspect_profiles(magick_path, output_path)?;
    for (name, enabled) in [
        ("ICC", selection.icc),
        ("EXIF", selection.exif),
        ("XMP", selection.xmp),
    ] {
        let key = name.to_ascii_lowercase();
        if enabled && source_profiles.contains(&key) {
            let preserved = if key == "icc"
                && output_path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("png"))
            {
                png_has_icc_profile(output_path)
                    .map_err(|error| format!("Metadata ICC verification failed: {error}"))?
            } else {
                output_profiles.contains(&key)
            };
            if !preserved {
                return Err(format!("Metadata {name}: preservation failed."));
            }
            post_log(window, format!("Metadata {name}: preserved."));
        }
    }
    Ok(())
}

fn verify_tool(name: &str, path: &Path, window: &slint::Weak<MainWindow>) -> Result<(), String> {
    let version_argument = if name == "ImageMagick" {
        "-version"
    } else {
        "--version"
    };
    post_log(window, format!("{} {version_argument}", path.display()));
    match Command::new(path).arg(version_argument).output() {
        Ok(output) if output.status.success() => {
            post_bytes(window, &output.stdout);
            post_bytes(window, &output.stderr);
            Ok(())
        }
        Ok(output) => {
            post_bytes(window, &output.stdout);
            post_bytes(window, &output.stderr);
            Err(format!(
                "{name} verification failed with {}.",
                output.status
            ))
        }
        Err(error) => Err(format!("Could not start {name}: {error}")),
    }
}

fn job_details(job: &PlannedJob) -> (&Path, &Path, Dimensions) {
    match job {
        PlannedJob::Direct(plan) => (
            &plan.plan.input_path,
            &plan.plan.output_path,
            plan.plan.dimensions,
        ),
        PlannedJob::Avif(plan) => (
            &plan.plan.input_path,
            &plan.plan.output_path,
            plan.plan.dimensions,
        ),
    }
}

fn avif_intermediate_options(plan: &AvifConversionPlan) -> AvifIntermediateOptions<'_> {
    AvifIntermediateOptions {
        dimensions: plan.plan.dimensions,
        resize_required: plan.plan.resize_required,
        aspect_handling: plan.aspect_handling,
        resize_filter: &plan.resize_filter,
        background_color: &plan.background_color,
        remove_alpha: plan.remove_alpha,
    }
}

fn initial_avif_rate_control(policy: AvifRatePolicy) -> AvifRateControl {
    match policy {
        AvifRatePolicy::Quality(quality) => AvifRateControl::Quality(quality),
        AvifRatePolicy::TargetSize(bytes) => AvifRateControl::TargetSize(bytes),
        AvifRatePolicy::StrictMaximum {
            starting_quality, ..
        } => AvifRateControl::Quality(starting_quality),
    }
}

fn avif_policy_description(policy: AvifRatePolicy) -> String {
    match policy {
        AvifRatePolicy::Quality(quality) => format!("AVIF color quality: {quality}"),
        AvifRatePolicy::TargetSize(bytes) => {
            format!("AVIF native target size: {bytes} bytes (closest-size mode)")
        }
        AvifRatePolicy::StrictMaximum {
            starting_quality,
            search_step,
            maximum_bytes,
        } => format!(
            "AVIF strict maximum: start at quality {starting_quality}, step {search_step}, maximum {maximum_bytes} bytes"
        ),
    }
}

#[derive(Default)]
struct PreparedAvifMetadata {
    icc: Option<PathBuf>,
    exif: Option<PathBuf>,
    xmp: Option<PathBuf>,
}

impl PreparedAvifMetadata {
    fn files(&self) -> AvifMetadataFiles<'_> {
        AvifMetadataFiles {
            icc: self.icc.as_deref(),
            exif: self.exif.as_deref(),
            xmp: self.xmp.as_deref(),
        }
    }
}

fn prepare_avif_metadata(
    plan: &AvifConversionPlan,
    temp_directory: &Path,
    cancellation: &AtomicBool,
    window: &slint::Weak<MainWindow>,
) -> Result<PreparedAvifMetadata, String> {
    let profiles = inspect_and_log_metadata(
        &plan.magick_path,
        &plan.plan.input_path,
        plan.metadata,
        "AVIF",
        window,
    )?;
    let mut prepared = PreparedAvifMetadata::default();
    for (name, enabled, slot) in [
        ("icc", plan.metadata.icc, &mut prepared.icc),
        ("exif", plan.metadata.exif, &mut prepared.exif),
        ("xmp", plan.metadata.xmp, &mut prepared.xmp),
    ] {
        if !enabled || !profiles.contains(name) {
            continue;
        }
        let path = temp_directory.join(format!("source.{name}"));
        let command = ToolCommand {
            program: plan.magick_path.clone(),
            arguments: vec![
                plan.plan.input_path.as_os_str().to_owned(),
                format!("{name}:{}", path.display()).into(),
            ],
        };
        post_log(window, format_command(&command));
        run_tool_command(&command, cancellation, window).map_err(|error| {
            format!(
                "Metadata {} extraction failed: {error}",
                name.to_ascii_uppercase()
            )
        })?;
        post_log(
            window,
            format!(
                "Metadata {}: extracted and included in every AVIF candidate.",
                name.to_ascii_uppercase()
            ),
        );
        *slot = Some(path);
    }
    Ok(prepared)
}

fn run_avif_conversion(
    plan: &AvifConversionPlan,
    previous_quality: Option<u8>,
    cancellation: &AtomicBool,
    window: &slint::Weak<MainWindow>,
) -> Result<Option<u8>, String> {
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_directory = std::env::temp_dir().join(format!(
        "EasyImageConverter-Rust-{}-{counter}",
        std::process::id()
    ));
    fs::create_dir(&temp_directory).map_err(|error| {
        format!(
            "Could not create temporary directory {}: {error}",
            temp_directory.display()
        )
    })?;
    let result = run_avif_conversion_in_directory(
        plan,
        &temp_directory,
        previous_quality,
        cancellation,
        window,
    );
    if let Err(error) = fs::remove_dir_all(&temp_directory) {
        post_log(
            window,
            format!(
                "Could not remove temporary directory {}: {error}",
                temp_directory.display()
            ),
        );
    }
    result
}

fn run_avif_conversion_in_directory(
    plan: &AvifConversionPlan,
    temp_directory: &Path,
    previous_quality: Option<u8>,
    cancellation: &AtomicBool,
    window: &slint::Weak<MainWindow>,
) -> Result<Option<u8>, String> {
    let intermediate = temp_directory.join("intermediate.png");
    let candidate = temp_directory.join("candidate.avif");
    let best = temp_directory.join("best.avif");
    let magick = build_avif_intermediate_command(
        &plan.magick_path,
        &plan.plan.input_path,
        &intermediate,
        avif_intermediate_options(plan),
    )
    .map_err(|error| error.to_string())?;
    post_log(window, format_command(&magick));
    run_tool_command(&magick, cancellation, window)?;
    let prepared_metadata = prepare_avif_metadata(plan, temp_directory, cancellation, window)?;
    let metadata = prepared_metadata.files();

    match plan.rate_policy {
        AvifRatePolicy::Quality(quality) => {
            run_avif_encode(
                plan,
                &intermediate,
                &candidate,
                AvifRateControl::Quality(quality),
                metadata,
                cancellation,
                window,
            )?;
            finalize_avif_output(
                &candidate,
                &plan.plan.output_path,
                &prepared_metadata,
                window,
            )
            .map(|()| None)
        }
        AvifRatePolicy::TargetSize(bytes) => {
            run_avif_encode(
                plan,
                &intermediate,
                &candidate,
                AvifRateControl::TargetSize(bytes),
                metadata,
                cancellation,
                window,
            )?;
            finalize_avif_output(
                &candidate,
                &plan.plan.output_path,
                &prepared_metadata,
                window,
            )
            .map(|()| None)
        }
        AvifRatePolicy::StrictMaximum {
            starting_quality,
            search_step,
            maximum_bytes,
        } => {
            let previous_quality = previous_quality.filter(|_| plan.reuse_previous_quality);
            let mut quality = previous_quality
                .map(|quality| quality.min(starting_quality))
                .unwrap_or(starting_quality);
            let search_starting_quality = quality;
            let mut search = if previous_quality.is_some() {
                post_log(
                    window,
                    format!(
                        "Starting AVIF search from previous final quality {quality}; configured maximum is {starting_quality}."
                    ),
                );
                AvifQualitySearch::adaptive(search_step, maximum_bytes, starting_quality)
                    .map_err(str::to_owned)?
            } else {
                AvifQualitySearch::new(search_step, maximum_bytes).map_err(str::to_owned)?
            };
            loop {
                post_log(window, format!("Testing AVIF color quality {quality}..."));
                run_avif_encode(
                    plan,
                    &intermediate,
                    &candidate,
                    AvifRateControl::Quality(quality),
                    metadata,
                    cancellation,
                    window,
                )?;
                let bytes = fs::metadata(&candidate)
                    .map_err(|error| format!("Could not measure AVIF candidate: {error}"))?
                    .len();
                post_log(window, format!("Quality {quality} produced {bytes} bytes."));
                if bytes <= maximum_bytes {
                    fs::copy(&candidate, &best)
                        .map_err(|error| format!("Could not retain AVIF candidate: {error}"))?;
                }
                match search.record(quality, bytes) {
                    QualitySearchDecision::Test(next) => quality = next,
                    QualitySearchDecision::Finished(selected) => {
                        post_log(
                            window,
                            format!(
                                "Selected quality {selected}; final size is within {maximum_bytes} bytes."
                            ),
                        );
                        finalize_avif_output(
                            &best,
                            &plan.plan.output_path,
                            &prepared_metadata,
                            window,
                        )?;
                        return Ok(plan.reuse_previous_quality.then_some(selected));
                    }
                    QualitySearchDecision::NoFit => {
                        return Err(format!(
                            "No AVIF quality from {search_starting_quality} down to 0 fit within {maximum_bytes} bytes."
                        ));
                    }
                }
            }
        }
    }
}

fn run_avif_encode(
    plan: &AvifConversionPlan,
    intermediate: &Path,
    candidate: &Path,
    rate_control: AvifRateControl,
    metadata: AvifMetadataFiles<'_>,
    cancellation: &AtomicBool,
    window: &slint::Weak<MainWindow>,
) -> Result<(), String> {
    let command = build_avif_command(
        &plan.avifenc_path,
        intermediate,
        candidate,
        &plan.settings,
        rate_control,
        metadata,
    )
    .map_err(|error| error.to_string())?;
    post_log(window, format_command(&command));
    run_tool_command(&command, cancellation, window)
}

fn copy_output(source: &Path, destination: &Path) -> Result<(), String> {
    fs::copy(source, destination)
        .map(|_| ())
        .map_err(|error| format!("Could not write {}: {error}", destination.display()))
}

fn finalize_avif_output(
    source: &Path,
    destination: &Path,
    metadata: &PreparedAvifMetadata,
    window: &slint::Weak<MainWindow>,
) -> Result<(), String> {
    copy_output(source, destination)?;
    let output = fs::read(destination)
        .map_err(|error| format!("Could not inspect finished AVIF metadata: {error}"))?;
    for (name, path) in [
        ("ICC", metadata.icc.as_deref()),
        ("EXIF", metadata.exif.as_deref()),
        ("XMP", metadata.xmp.as_deref()),
    ] {
        let Some(path) = path else {
            continue;
        };
        let expected = fs::read(path)
            .map_err(|error| format!("Metadata {name} round-trip check failed: {error}"))?;
        if expected.is_empty()
            || !output
                .windows(expected.len())
                .any(|window| window == expected)
        {
            return Err(format!("Metadata {name}: preservation failed."));
        }
        post_log(window, format!("Metadata {name}: preserved."));
    }
    Ok(())
}

fn run_tool_command(
    command: &ToolCommand,
    cancellation: &AtomicBool,
    window: &slint::Weak<MainWindow>,
) -> Result<(), String> {
    let mut child = Command::new(&command.program)
        .args(&command.arguments)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let (sender, receiver) = mpsc::channel();
    let stdout_thread = child
        .stdout
        .take()
        .map(|stdout| spawn_log_reader(stdout, sender.clone()));
    let stderr_thread = child
        .stderr
        .take()
        .map(|stderr| spawn_log_reader(stderr, sender.clone()));
    drop(sender);
    let mut buffered_output = String::new();
    let mut last_output_flush = Instant::now();

    let status = loop {
        while let Ok(line) = receiver.try_recv() {
            append_log_line(&mut buffered_output, &line);
        }
        if last_output_flush.elapsed() >= Duration::from_millis(100) && !buffered_output.is_empty()
        {
            post_log(window, std::mem::take(&mut buffered_output));
            last_output_flush = Instant::now();
        }
        if cancellation.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            join_reader(stdout_thread);
            join_reader(stderr_thread);
            return Err("Conversion cancelled.".into());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => thread::sleep(Duration::from_millis(40)),
            Err(error) => return Err(error.to_string()),
        }
    };

    join_reader(stdout_thread);
    join_reader(stderr_thread);
    while let Ok(line) = receiver.try_recv() {
        append_log_line(&mut buffered_output, &line);
    }
    if !buffered_output.is_empty() {
        post_log(window, buffered_output);
    }
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "{} exited with {status}.",
            command.program.display()
        ))
    }
}

fn spawn_log_reader(
    stream: impl Read + Send + 'static,
    sender: mpsc::Sender<String>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            let _ = sender.send(line);
        }
    })
}

fn join_reader(reader: Option<thread::JoinHandle<()>>) {
    if let Some(reader) = reader {
        let _ = reader.join();
    }
}

fn append_log_line(buffer: &mut String, line: &str) {
    if !buffer.is_empty() {
        buffer.push('\n');
    }
    buffer.push_str(line);
}

fn post_bytes(window: &slint::Weak<MainWindow>, bytes: &[u8]) {
    let text = String::from_utf8_lossy(bytes);
    for line in text.lines() {
        post_log(window, line.to_owned());
    }
}

fn post_log(window: &slint::Weak<MainWindow>, message: String) {
    let should_schedule = {
        let mut pending = PENDING_UI_LOG
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        append_log_line(&mut pending.text, &message);
        if pending.update_scheduled {
            false
        } else {
            pending.update_scheduled = true;
            true
        }
    };
    if !should_schedule {
        return;
    }

    if window
        .upgrade_in_event_loop(move |window| {
            let pending_text = {
                let mut pending = PENDING_UI_LOG
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());
                pending.update_scheduled = false;
                std::mem::take(&mut pending.text)
            };
            if pending_text.is_empty() {
                return;
            }
            let existing = window.get_result_text();
            let updated = if existing.is_empty() {
                pending_text
            } else {
                format!("{existing}\n{pending_text}")
            };
            window.set_result_text(updated.into());
        })
        .is_err()
    {
        let mut pending = PENDING_UI_LOG
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        pending.update_scheduled = false;
    }
}

fn clear_pending_log() {
    let mut pending = PENDING_UI_LOG
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    pending.text.clear();
}

fn post_status(window: &slint::Weak<MainWindow>, status: String) {
    let _ = window.upgrade_in_event_loop(move |window| {
        window.set_status_text(status.into());
    });
}

fn finish_conversion(
    window: &slint::Weak<MainWindow>,
    converted: usize,
    skipped: usize,
    failed: usize,
    cancelled: bool,
) {
    let _ = window.upgrade_in_event_loop(move |window| {
        window.set_converting(false);
        let prefix = if cancelled { "Cancelled" } else { "Done" };
        window.set_status_text(
            format!("{prefix}: {converted} converted, {skipped} skipped, {failed} failed.").into(),
        );
    });
}

fn image_dimensions(path: &Path) -> Result<Dimensions, String> {
    let size = imagesize::size(path)
        .map_err(|error| format!("Could not read {} dimensions: {error}", path.display()))?;
    Ok(Dimensions {
        width: u32::try_from(size.width).map_err(|_| "Source width is too large.")?,
        height: u32::try_from(size.height).map_err(|_| "Source height is too large.")?,
    })
}

fn validate_tool_path(path: &Path, name: &str) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Err(format!("Configure {name} in Settings."));
    }
    if path.components().count() > 1 && !path.is_file() {
        return Err(format!("{name} executable not found: {}", path.display()));
    }
    Ok(())
}

fn collision_from_text(value: &str) -> Result<CollisionPolicy, String> {
    match value {
        "Add number" => Ok(CollisionPolicy::AddNumber),
        "Overwrite" => Ok(CollisionPolicy::Overwrite),
        "Skip" => Ok(CollisionPolicy::Skip),
        _ => Err(format!("Unknown collision policy: {value}")),
    }
}

fn png_filter_from_text(value: &str) -> Result<PngFilter, String> {
    match value {
        "Adaptive" => Ok(PngFilter::Adaptive),
        "None" => Ok(PngFilter::None),
        "Sub" => Ok(PngFilter::Sub),
        "Up" => Ok(PngFilter::Up),
        "Average" => Ok(PngFilter::Average),
        "Paeth" => Ok(PngFilter::Paeth),
        _ => Err(format!("Unknown PNG filter: {value}")),
    }
}

fn jpeg_dct_from_text(value: &str) -> Result<JpegDctMethod, String> {
    match value {
        "Default" => Ok(JpegDctMethod::Default),
        "Fastest" => Ok(JpegDctMethod::Fastest),
        "Float" => Ok(JpegDctMethod::Float),
        "IFast" => Ok(JpegDctMethod::IFast),
        "ISlow" => Ok(JpegDctMethod::ISlow),
        _ => Err(format!("Unknown JPEG DCT method: {value}")),
    }
}

fn jpeg_subsampling_from_text(value: &str) -> Result<JpegSubsampling, String> {
    match value {
        "Automatic" => Ok(JpegSubsampling::Automatic),
        "4:4:4" => Ok(JpegSubsampling::Yuv444),
        "4:2:2" => Ok(JpegSubsampling::Yuv422),
        "4:2:0" => Ok(JpegSubsampling::Yuv420),
        _ => Err(format!("Unknown JPEG subsampling: {value}")),
    }
}

fn avif_yuv_from_text(value: &str) -> Result<AvifYuv, String> {
    match value {
        "444" => Ok(AvifYuv::Yuv444),
        "422" => Ok(AvifYuv::Yuv422),
        "420" => Ok(AvifYuv::Yuv420),
        "400" => Ok(AvifYuv::Yuv400),
        _ => Err(format!("Unknown AVIF YUV format: {value}")),
    }
}

fn target_size_from_window(window: &MainWindow) -> Result<TargetSize, String> {
    match window.get_target_mode().as_str() {
        "No resizing" => Ok(TargetSize::Original),
        "Megapixels" => Ok(TargetSize::Megapixels(parse_f64(
            &window.get_megapixels(),
            "Megapixels",
        )?)),
        "Width x Height" => Ok(TargetSize::WidthHeight(Dimensions {
            width: parse_u32(&window.get_target_width(), "Width")?,
            height: parse_u32(&window.get_target_height(), "Height")?,
        })),
        "Width" => Ok(TargetSize::Width(parse_u32(
            &window.get_target_width(),
            "Width",
        )?)),
        "Height" => Ok(TargetSize::Height(parse_u32(
            &window.get_target_height(),
            "Height",
        )?)),
        "Longest side" => Ok(TargetSize::LongestSide(parse_u32(
            &window.get_target_side(),
            "Side length",
        )?)),
        "Shortest side" => Ok(TargetSize::ShortestSide(parse_u32(
            &window.get_target_side(),
            "Side length",
        )?)),
        value => Err(format!("Unknown target size mode: {value}")),
    }
}

fn aspect_from_text(value: &str) -> Result<AspectHandling, String> {
    match value {
        "Stretch" => Ok(AspectHandling::Stretch),
        "Crop" => Ok(AspectHandling::Crop),
        "Pad" => Ok(AspectHandling::Pad),
        _ => Err(format!("Unknown aspect handling mode: {value}")),
    }
}

fn condition_from_text(value: &str) -> Result<ResizeCondition, String> {
    match value {
        "Always" => Ok(ResizeCondition::Always),
        "Reduce only" => Ok(ResizeCondition::ReduceOnly),
        "Enlarge only" => Ok(ResizeCondition::EnlargeOnly),
        _ => Err(format!("Unknown resize condition: {value}")),
    }
}

fn parse_u32(value: &str, name: &str) -> Result<u32, String> {
    value
        .trim()
        .parse()
        .map_err(|_| format!("{name} must be a positive whole number."))
}

fn parse_u8(value: &str, name: &str) -> Result<u8, String> {
    value
        .trim()
        .parse()
        .map_err(|_| format!("{name} must be a whole number."))
}

fn parse_u64(value: &str, name: &str) -> Result<u64, String> {
    value
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|number| *number > 0)
        .ok_or_else(|| format!("{name} must be a positive whole number."))
}

fn parse_f64(value: &str, name: &str) -> Result<f64, String> {
    value
        .trim()
        .parse()
        .map_err(|_| format!("{name} must be a positive number."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_as_original_dispatches_supported_extensions_case_insensitively() {
        let cases = [
            ("image.PNG", OriginalOutputFormat::Png),
            ("image.jpg", OriginalOutputFormat::Jpeg),
            ("image.JPEG", OriginalOutputFormat::Jpeg),
            ("image.webp", OriginalOutputFormat::Webp),
            ("image.AVIF", OriginalOutputFormat::Avif),
        ];
        for (path, expected) in cases {
            assert_eq!(original_output_format(Path::new(path)), Ok(expected));
        }
        assert!(original_output_format(Path::new("image.gif")).is_err());
        assert!(original_output_format(Path::new("image-without-extension")).is_err());
    }

    #[test]
    fn source_file_cannot_be_used_as_its_own_output() {
        let input = std::env::current_exe().unwrap();
        assert!(reject_in_place_output(&input, &input).is_err());
        assert!(
            reject_in_place_output(&input, &input.with_file_name("different-output.png")).is_ok()
        );
    }

    #[test]
    fn application_version_comes_from_the_shared_version_file() {
        let version = application_version();
        assert!(!version.is_empty());
        assert_ne!(version, "Unknown");
    }

    #[test]
    fn input_sort_uses_secondary_key_within_equal_primary_groups() {
        let mut records = vec![
            SortableInput {
                path: PathBuf::from("b.png"),
                file_name: "b.png".into(),
                file_size: 20,
                total_pixels: 250_000,
            },
            SortableInput {
                path: PathBuf::from("c.png"),
                file_name: "c.png".into(),
                file_size: 5,
                total_pixels: 1_000_000,
            },
            SortableInput {
                path: PathBuf::from("a.png"),
                file_name: "a.png".into(),
                file_size: 30,
                total_pixels: 250_000,
            },
        ];

        sort_input_records(&mut records, InputSort::TotalPixels, InputSort::FileName);

        let paths = records
            .iter()
            .map(|record| record.path.as_path())
            .collect::<Vec<_>>();
        assert_eq!(
            paths,
            [Path::new("a.png"), Path::new("b.png"), Path::new("c.png")]
        );
    }

    #[test]
    fn input_sort_rejects_duplicate_keys() {
        assert!(sorted_input_files(&[], InputSort::FileSize, InputSort::FileSize).is_err());
    }
}

mod settings;
mod tool_discovery;
