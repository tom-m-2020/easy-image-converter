use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use converter_core::{
    AspectHandling, CollisionPolicy, Dimensions, PngFilter, PngPlanSettings, PngSettings,
    ResizeCondition, TargetSize, build_png_plan, calculate_resize_plan, format_command,
};
use slint::ComponentHandle;

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let window = MainWindow::new()?;
    let settings_window = SettingsWindow::new()?;
    let selected_files = Rc::new(RefCell::new(Vec::<PathBuf>::new()));

    connect_file_picker(&window, Rc::clone(&selected_files));
    connect_output_folder_picker(&window);
    connect_settings(&window, &settings_window);
    connect_keep_ratio(&window, Rc::clone(&selected_files));
    connect_preview(&window, selected_files);

    window.run()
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
    });
}

fn connect_settings(window: &MainWindow, settings_window: &SettingsWindow) {
    let weak_window = window.as_weak();
    let weak_settings = settings_window.as_weak();
    window.on_open_settings(move || {
        let (Some(window), Some(settings)) = (weak_window.upgrade(), weak_settings.upgrade())
        else {
            return;
        };
        settings.set_magick_path(window.get_magick_path());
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

    let weak_window = window.as_weak();
    let weak_settings = settings_window.as_weak();
    settings_window.on_save_settings(move || {
        let (Some(window), Some(settings)) = (weak_window.upgrade(), weak_settings.upgrade())
        else {
            return;
        };
        window.set_magick_path(settings.get_magick_path());
        let _ = settings.hide();
    });

    let weak_settings = settings_window.as_weak();
    settings_window.on_cancel_settings(move || {
        if let Some(settings) = weak_settings.upgrade() {
            let _ = settings.hide();
        }
    });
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

        let result = preview_from_window(&window, &selected_files.borrow());
        window.set_result_text(match result {
            Ok(message) => message.into(),
            Err(message) => format!("Error: {message}").into(),
        });
    });
}

fn preview_from_window(window: &MainWindow, files: &[PathBuf]) -> Result<String, String> {
    if files.is_empty() {
        return Err("Select at least one input image.".into());
    }
    if window.get_output_format().as_str() != "PNG - Portable Network Graphics" {
        return Err("Only PNG output is supported by this prototype.".into());
    }
    let output_directory = PathBuf::from(window.get_output_folder().as_str());
    if !output_directory.is_dir() {
        return Err("Select an existing output folder.".into());
    }
    let magick_path = PathBuf::from(window.get_magick_path().as_str().trim());
    validate_tool_path(&magick_path)?;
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
    let settings = PngPlanSettings {
        magick_path: &magick_path,
        output_directory: &output_directory,
        filename_template: filename_template.as_str(),
        collision_policy,
        target_size: target,
        divisible_by,
        aspect_handling: aspect,
        resize_condition: condition,
        resize_filter: "Lanczos",
        background_color: "white",
        remove_alpha: false,
        png: PngSettings {
            interlaced: false,
            compression_level: 9,
            filter: PngFilter::Adaptive,
        },
    };
    let mut reserved_paths = HashSet::new();
    let mut preview = Vec::new();

    for (offset, input_path) in files.iter().enumerate() {
        let source = image_dimensions(input_path)?;
        match build_png_plan(
            input_path,
            source,
            offset + 1,
            &settings,
            &mut reserved_paths,
        )
        .map_err(|error| format!("{}: {error}", input_path.display()))?
        {
            Some(plan) => preview.push(format!(
                "[{}] {} -> {} ({} x {})\n{}",
                offset + 1,
                plan.input_path.display(),
                plan.output_path.display(),
                plan.dimensions.width,
                plan.dimensions.height,
                format_command(&plan.command)
            )),
            None => preview.push(format!(
                "[{}] Skipped existing output for {}",
                offset + 1,
                input_path.display()
            )),
        }
    }

    Ok(preview.join("\n\n"))
}

fn image_dimensions(path: &Path) -> Result<Dimensions, String> {
    let size = imagesize::size(path)
        .map_err(|error| format!("Could not read {} dimensions: {error}", path.display()))?;
    Ok(Dimensions {
        width: u32::try_from(size.width).map_err(|_| "Source width is too large.")?,
        height: u32::try_from(size.height).map_err(|_| "Source height is too large.")?,
    })
}

fn validate_tool_path(path: &Path) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Err("Configure ImageMagick in Settings.".into());
    }
    if path.components().count() > 1 && !path.is_file() {
        return Err(format!(
            "ImageMagick executable not found: {}",
            path.display()
        ));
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

fn target_size_from_window(window: &MainWindow) -> Result<TargetSize, String> {
    match window.get_target_mode().as_str() {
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

fn parse_f64(value: &str, name: &str) -> Result<f64, String> {
    value
        .trim()
        .parse()
        .map_err(|_| format!("{name} must be a positive number."))
}
