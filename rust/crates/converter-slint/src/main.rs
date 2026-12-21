use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use converter_core::{
    AspectHandling, Dimensions, ResizeCondition, TargetSize, calculate_resize_plan, should_resize,
};
use slint::ComponentHandle;

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let window = MainWindow::new()?;
    let selected_files = Rc::new(RefCell::new(Vec::<PathBuf>::new()));

    connect_file_picker(&window, Rc::clone(&selected_files));
    connect_keep_ratio(&window, Rc::clone(&selected_files));
    connect_calculator(&window, selected_files);

    window.run()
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

fn connect_calculator(window: &MainWindow, selected_files: Rc<RefCell<Vec<PathBuf>>>) {
    let weak_window = window.as_weak();
    window.on_calculate(move || {
        let Some(window) = weak_window.upgrade() else {
            return;
        };

        let result = calculate_from_window(&window, &selected_files.borrow());
        window.set_result_text(match result {
            Ok(message) => message.into(),
            Err(message) => format!("Error: {message}").into(),
        });
    });
}

fn calculate_from_window(window: &MainWindow, files: &[PathBuf]) -> Result<String, String> {
    let first_file = files.first().ok_or("Select at least one input image.")?;
    let source_size = imagesize::size(first_file)
        .map_err(|error| format!("Could not read the first image dimensions: {error}"))?;
    let source = Dimensions {
        width: u32::try_from(source_size.width).map_err(|_| "Source width is too large.")?,
        height: u32::try_from(source_size.height).map_err(|_| "Source height is too large.")?,
    };

    let target = target_size_from_window(window)?;
    let divisible_by = if window.get_divisible_enabled() {
        Some(parse_u32(&window.get_divisible_by(), "Divisible by")?)
    } else {
        None
    };
    let dimensions =
        calculate_resize_plan(source, target, divisible_by).map_err(|error| error.to_string())?;
    let aspect = aspect_from_text(&window.get_aspect_handling())?;
    let condition = condition_from_text(&window.get_resize_condition())?;
    let applies =
        should_resize(source, dimensions, aspect, condition).map_err(|error| error.to_string())?;

    Ok(format!(
        "First image: {} x {}\nCalculated target: {} x {}\nResize condition: {}",
        source.width,
        source.height,
        dimensions.width,
        dimensions.height,
        if applies { "applies" } else { "does not apply" }
    ))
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
