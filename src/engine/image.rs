use super::source::{file_size, temp_output_path};
use crate::model::{
    BatchSettings, CropHorizontal, CropVertical, OutputFormat, PreviewImage, ResizeMode, Rotation,
};
use base64::{engine::general_purpose, Engine as _};
use rs_vips::{
    bindings,
    voption::{call, call_option_string, Setter, VOption},
    Vips, VipsImage,
};
use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use std::ptr::null_mut;
use std::sync::OnceLock;

const PREVIEW_MAX_SIDE: i32 = 1600;
static VIPS_INIT: OnceLock<bool> = OnceLock::new();

pub(super) fn vips_error_detail() -> String {
    Vips::error_buffer()
        .ok()
        .map(|detail| detail.trim().to_string())
        .filter(|detail| !detail.is_empty())
        .unwrap_or_default()
}

pub fn ensure_vips() -> Result<(), String> {
    let initialized = VIPS_INIT.get_or_init(|| {
        if Vips::init("PicTrim").is_ok() {
            Vips::concurrency_set(1);
            true
        } else {
            false
        }
    });
    if *initialized {
        Ok(())
    } else {
        Err("libvips 初始化失败".to_string())
    }
}

pub(super) fn resize_image(
    src: &Path,
    dst: &Path,
    settings: &BatchSettings,
) -> Result<(u64, u64), String> {
    let src_bytes = file_size(src);
    let temp = temp_output_path(dst);
    {
        let image = processed_image(src, settings)?;
        let format = effective_output_format(src, settings.output_format);
        let save_path = save_path_with_options(&temp, format, settings.quality);
        image.write_to_file(&save_path).map_err(|err| {
            let _ = fs::remove_file(&temp);
            format!("写入失败: {err}")
        })?;
    }

    fs::rename(&temp, dst).map_err(|err| {
        let _ = fs::remove_file(&temp);
        format!("替换失败: {err}")
    })?;
    Ok((src_bytes, file_size(dst)))
}

fn processed_image(src: &Path, settings: &BatchSettings) -> Result<VipsImage, String> {
    let load_source = thumbnail_load_source(src, settings.output_format);
    let image = match settings.resize_mode {
        ResizeMode::FitLongestSide | ResizeMode::FitBox => thumbnail_image(&load_source, settings)?,
        ResizeMode::FitWidth | ResizeMode::FitHeight | ResizeMode::FixedCrop => {
            manual_resize_image(src, settings)?
        }
    };
    prepare_for_output(image, effective_output_format(src, settings.output_format))
}

pub(super) fn prepare_for_output(
    mut image: VipsImage,
    format: OutputFormat,
) -> Result<VipsImage, String> {
    if format == OutputFormat::Jpg && image.hasalpha() {
        let mut flattened = VipsImage::from(null_mut() as *mut bindings::VipsImage);
        let bg = [255.0_f64, 255.0, 255.0];
        let result = call(
            "flatten",
            VOption::new()
                .set("in", &image)
                .set("background", &bg[..])
                .set("out", &mut flattened),
        )
        .map_err(|e| format!("透明背景处理失败: {e} {}", vips_error_detail()))?;
        if result < 0 {
            return Err(format!("透明背景处理失败: {}", vips_error_detail()));
        }
        image = flattened;
    }
    Ok(image)
}

pub(super) fn preview_original_image(src: &Path) -> Result<PreviewImage, String> {
    let image = VipsImage::new_from_file(src)
        .map_err(|e| format!("读取失败: {e} {}", vips_error_detail()))?;
    let width = image.get_width();
    let height = image.get_height();
    let data = encode_preview_png(image)?;
    Ok(PreviewImage {
        data: general_purpose::STANDARD.encode(data),
        mime: "image/png".to_string(),
        width,
        height,
        bytes: Some(file_size(src)),
    })
}

pub(super) fn preview_processed_image(
    src: &Path,
    settings: &BatchSettings,
) -> Result<PreviewImage, String> {
    let image = processed_image(src, settings)?;
    let width = image.get_width();
    let height = image.get_height();
    let format = effective_output_format(src, settings.output_format);
    let data = encode_preview_output(image, format, settings.quality)?;
    // A downsampled or PNG-substituted preview does not measure the output file.
    let bytes = (width.max(height) <= PREVIEW_MAX_SIDE && format != OutputFormat::Keep)
        .then_some(data.len() as u64);
    Ok(PreviewImage {
        width,
        height,
        bytes,
        mime: mime_for_output_format(format).to_string(),
        data: general_purpose::STANDARD.encode(data),
    })
}

fn encode_preview_png(image: VipsImage) -> Result<Vec<u8>, String> {
    let image = downscale_for_preview(image)?;
    image
        .write_to_buffer(".png[compression=6,strip]")
        .map_err(|err| format!("生成预览失败: {err} {}", vips_error_detail()))
}

fn encode_preview_output(
    image: VipsImage,
    format: OutputFormat,
    quality: i32,
) -> Result<Vec<u8>, String> {
    let image = downscale_for_preview(image)?;
    let suffix = buffer_suffix_with_options(format, quality);
    image
        .write_to_buffer(&suffix)
        .map_err(|err| format!("生成预览失败: {err} {}", vips_error_detail()))
}

fn downscale_for_preview(image: VipsImage) -> Result<VipsImage, String> {
    let width = image.get_width().max(1);
    let height = image.get_height().max(1);
    let longest = width.max(height);
    if longest <= PREVIEW_MAX_SIDE {
        return Ok(image);
    }
    let scale = PREVIEW_MAX_SIDE as f64 / longest as f64;
    image
        .resize(scale)
        .map_err(|e| format!("生成预览缩略图失败: {e} {}", vips_error_detail()))
}

#[derive(Debug, Clone, Copy)]
struct ResizeTarget {
    width: i32,
    height: i32,
    size: &'static str,
}

fn resize_target(settings: &BatchSettings) -> ResizeTarget {
    let (width, height) = match settings.resize_mode {
        ResizeMode::FitLongestSide => (settings.max_side, settings.max_side),
        ResizeMode::FitBox
            if matches!(settings.rotation, Rotation::Rotate90 | Rotation::Rotate270) =>
        {
            (settings.height, settings.width)
        }
        ResizeMode::FitBox
        | ResizeMode::FitWidth
        | ResizeMode::FitHeight
        | ResizeMode::FixedCrop => (settings.width, settings.height),
    };
    ResizeTarget {
        width,
        height,
        size: if settings.allow_upscale {
            "both"
        } else {
            "down"
        },
    }
}

fn thumbnail_image(load_source: &str, settings: &BatchSettings) -> Result<VipsImage, String> {
    let target = resize_target(settings);
    let mut out = VipsImage::from(null_mut() as *mut bindings::VipsImage);
    let options = VOption::new()
        .set("filename", load_source)
        .set("width", target.width)
        .set("height", target.height)
        .set("size", target.size)
        .set("no-rotate", settings.rotation != Rotation::Auto)
        .set("import-profile", "srgb")
        .set("export-profile", "srgb")
        .set("out", &mut out);
    let result = call_option_string("thumbnail", "", options)
        .map_err(|e| format!("读取失败: {e} {}", vips_error_detail()))?;
    if result < 0 {
        return Err(format!("读取失败: {}", vips_error_detail()));
    }
    rotate_image(out, settings.rotation)
}

fn manual_resize_image(src: &Path, settings: &BatchSettings) -> Result<VipsImage, String> {
    let mut image = VipsImage::new_from_file(src)
        .map_err(|e| format!("读取失败: {e} {}", vips_error_detail()))?;
    if settings.rotation == Rotation::Auto {
        image = image
            .autorot()
            .map_err(|e| format!("EXIF方向校正失败: {e} {}", vips_error_detail()))?;
    } else {
        image = rotate_image(image, settings.rotation)?;
    }

    let src_width = image.get_width().max(1) as f64;
    let src_height = image.get_height().max(1) as f64;
    let scale = match settings.resize_mode {
        ResizeMode::FitWidth => settings.width as f64 / src_width,
        ResizeMode::FitHeight => settings.height as f64 / src_height,
        ResizeMode::FixedCrop => {
            let scale_x = settings.width as f64 / src_width;
            let scale_y = settings.height as f64 / src_height;
            scale_x.max(scale_y) + 0.000001
        }
        ResizeMode::FitLongestSide | ResizeMode::FitBox => 1.0,
    };
    let scale = if settings.resize_mode == ResizeMode::FixedCrop || settings.allow_upscale {
        scale
    } else {
        scale.min(1.0)
    };
    if (scale - 1.0).abs() > f64::EPSILON {
        image = image
            .resize(scale)
            .map_err(|e| format!("缩放失败: {e} {}", vips_error_detail()))?;
    }

    if settings.resize_mode == ResizeMode::FixedCrop {
        image = crop_to_target(image, settings)?;
    }
    Ok(image)
}

pub(super) fn crop_to_target(
    image: VipsImage,
    settings: &BatchSettings,
) -> Result<VipsImage, String> {
    let width = image.get_width();
    let height = image.get_height();
    let target_width = settings.width.min(width).max(1);
    let target_height = settings.height.min(height).max(1);
    let left = crop_offset(width - target_width, settings.crop_horizontal);
    let top = crop_offset(height - target_height, settings.crop_vertical);
    image
        .crop(left, top, target_width, target_height)
        .map_err(|e| format!("裁剪失败: {e} {}", vips_error_detail()))
}

fn crop_offset(extra: i32, position: impl CropPosition) -> i32 {
    match position.anchor() {
        CropAnchor::Start => 0,
        CropAnchor::Center => extra / 2,
        CropAnchor::End => extra,
    }
    .max(0)
}

#[derive(Debug, Clone, Copy)]
enum CropAnchor {
    Start,
    Center,
    End,
}

trait CropPosition {
    fn anchor(self) -> CropAnchor;
}

impl CropPosition for CropHorizontal {
    fn anchor(self) -> CropAnchor {
        match self {
            CropHorizontal::Left => CropAnchor::Start,
            CropHorizontal::Center => CropAnchor::Center,
            CropHorizontal::Right => CropAnchor::End,
        }
    }
}

impl CropPosition for CropVertical {
    fn anchor(self) -> CropAnchor {
        match self {
            CropVertical::Top => CropAnchor::Start,
            CropVertical::Center => CropAnchor::Center,
            CropVertical::Bottom => CropAnchor::End,
        }
    }
}

pub(super) fn rotate_image(image: VipsImage, rotation: Rotation) -> Result<VipsImage, String> {
    let angle = match rotation {
        Rotation::Auto | Rotation::Rotate0 => return Ok(image),
        Rotation::Rotate90 => "d90",
        Rotation::Rotate180 => "d180",
        Rotation::Rotate270 => "d270",
    };
    let mut rotated = VipsImage::from(null_mut() as *mut bindings::VipsImage);
    let result = call(
        "rot",
        VOption::new()
            .set("in", &image)
            .set("angle", angle)
            .set("out", &mut rotated),
    )
    .map_err(|e| format!("旋转失败: {e} {}", vips_error_detail()))?;
    if result < 0 {
        return Err(format!("旋转失败: {}", vips_error_detail()));
    }
    Ok(rotated)
}

pub(super) fn effective_output_format(src: &Path, requested: OutputFormat) -> OutputFormat {
    if requested != OutputFormat::Keep {
        return requested;
    }
    match src
        .extension()
        .and_then(OsStr::to_str)
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => OutputFormat::Png,
        Some("webp") => OutputFormat::Webp,
        Some("jpg" | "jpeg" | "jfif") => OutputFormat::Jpg,
        _ => OutputFormat::Keep,
    }
}

fn thumbnail_load_source(src: &Path, requested: OutputFormat) -> String {
    let path = src.to_string_lossy();
    if loads_all_pages(src, requested) {
        format!("{path}[n=-1]")
    } else {
        path.to_string()
    }
}

fn loads_all_pages(src: &Path, requested: OutputFormat) -> bool {
    let ext = src
        .extension()
        .and_then(OsStr::to_str)
        .map(|ext| ext.to_ascii_lowercase());
    let ext = match ext.as_deref() {
        Some(ext) => ext,
        None => return false,
    };
    let is_animated_container = matches!(ext, "gif" | "webp" | "tif" | "tiff");
    if !is_animated_container {
        return false;
    }
    match requested {
        OutputFormat::Keep => true,
        OutputFormat::Webp => ext == "webp",
        OutputFormat::Jpg | OutputFormat::Png => false,
    }
}

pub(super) fn save_path_with_options(dst: &Path, format: OutputFormat, quality: i32) -> String {
    let path = dst.to_string_lossy();
    match format {
        OutputFormat::Jpg => format!("{path}[Q={quality},strip,interlace]"),
        OutputFormat::Webp => format!("{path}[Q={quality},strip]"),
        OutputFormat::Png => format!("{path}[compression=6,strip]"),
        OutputFormat::Keep => path.to_string(),
    }
}

pub(super) fn buffer_suffix_with_options(format: OutputFormat, quality: i32) -> String {
    match format {
        OutputFormat::Jpg => format!(".jpg[Q={quality},strip,interlace]"),
        OutputFormat::Webp => format!(".webp[Q={quality},strip]"),
        OutputFormat::Png | OutputFormat::Keep => ".png[compression=6,strip]".to_string(),
    }
}

pub(super) fn mime_for_output_format(format: OutputFormat) -> &'static str {
    match format {
        OutputFormat::Jpg => "image/jpeg",
        OutputFormat::Png | OutputFormat::Keep => "image/png",
        OutputFormat::Webp => "image/webp",
    }
}
