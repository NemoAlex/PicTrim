use super::image::{
    crop_to_target, prepare_for_output, rotate_image, save_path_with_options, vips_error_detail,
};
use super::source::{file_size, temp_output_path};
use crate::model::{BatchSettings, OutputFormat, ResizeMode};
use crate::pdf;
use rs_vips::VipsImage;
use rs_vips::{
    enums::{BandFormat, Interpretation},
    voption::{Setter, VOption},
};
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const PDF_IMAGE_MEMORY_LIMIT: usize = 512 * 1024 * 1024;

pub(super) struct PdfProcessResult {
    pub(super) src_bytes: u64,
    pub(super) dst_bytes: u64,
    pub(super) embedded_images: usize,
    pub(super) warnings: Vec<String>,
}

pub(super) fn process_pdf(
    src: &Path,
    dst: &Path,
    settings: &BatchSettings,
    cancel: &AtomicBool,
) -> Result<PdfProcessResult, String> {
    let src_bytes = file_size(src);
    let mut document = pdf::Document::open(src).map_err(|err| format!("打开 PDF 失败: {err}"))?;
    let _input_was_encrypted = document.is_encrypted();
    let infos = document.images()?;
    let mut warnings = Vec::new();
    if document.has_signatures() {
        warnings.push("PDF 包含数字签名；处理后签名字段会保留，但原签名将失效".to_string());
    }

    if settings.output_format == OutputFormat::Keep {
        let mut processed_masks = HashSet::new();
        for info in &infos {
            if cancel.load(Ordering::Relaxed) {
                return Err("任务已取消".to_string());
            }
            replace_pdf_image(&mut document, info, settings, &mut processed_masks)?;
        }
        let temp = temp_output_path(dst);
        if let Err(err) = document.save(&temp) {
            let _ = fs::remove_file(&temp);
            return Err(format!("保存 PDF 失败: {err}"));
        }
        if let Err(err) = pdf::check(&temp) {
            let _ = fs::remove_file(&temp);
            return Err(format!("PDF 结构校验失败: {err}"));
        }
        fs::rename(&temp, dst).map_err(|err| {
            let _ = fs::remove_file(&temp);
            format!("发布 PDF 失败: {err}")
        })?;
        Ok(PdfProcessResult {
            src_bytes,
            dst_bytes: file_size(dst),
            embedded_images: infos.len(),
            warnings,
        })
    } else {
        let temp_dir = temp_output_path(dst);
        fs::create_dir(&temp_dir).map_err(|err| format!("创建 PDF 暂存目录失败: {err}"))?;
        let result = extract_pdf_images(&mut document, &infos, &temp_dir, settings, cancel);
        let dst_bytes = match result {
            Ok(dst_bytes) => {
                if let Err(err) = replace_directory(&temp_dir, dst) {
                    let _ = fs::remove_dir_all(&temp_dir);
                    return Err(format!("发布 PDF 图片目录失败: {err}"));
                }
                dst_bytes
            }
            Err(err) => {
                let _ = fs::remove_dir_all(&temp_dir);
                return Err(err);
            }
        };
        Ok(PdfProcessResult {
            src_bytes,
            dst_bytes,
            embedded_images: infos.len(),
            warnings,
        })
    }
}

fn replace_pdf_image(
    document: &mut pdf::Document,
    info: &pdf::ImageInfo,
    settings: &BatchSettings,
    processed_masks: &mut HashSet<(i32, i32)>,
) -> Result<(), String> {
    let image = process_pdf_vips_image(load_pdf_vips_image(document, info)?, settings)?;
    let width = image.get_width() as u32;
    let height = image.get_height() as u32;
    let components = image.get_bands() as u32;
    let color_space = match components {
        1 => pdf::COLOR_GRAY,
        3 => pdf::COLOR_RGB,
        4 => pdf::COLOR_CMYK,
        _ => return Err(format!("不支持的 PDF 输出通道数: {components}")),
    };
    let encoded = image
        .write_to_buffer(&format!(".jpg[Q={},strip,interlace]", settings.quality))
        .map_err(|err| format!("编码 PDF 内嵌图片失败: {err} {}", vips_error_detail()))?;
    document.replace_image(
        info,
        pdf::Replacement {
            data: &encoded,
            width,
            height,
            components,
            color_space,
            filter: pdf::FILTER_DCT,
        },
    )?;

    if info.smask_object_id > 0
        && processed_masks.insert((info.smask_object_id, info.smask_generation))
    {
        replace_pdf_mask(
            document,
            info.smask_object_id,
            info.smask_generation,
            settings,
        )?;
    }
    if info.mask_object_id > 0
        && processed_masks.insert((info.mask_object_id, info.mask_generation))
    {
        replace_pdf_mask(
            document,
            info.mask_object_id,
            info.mask_generation,
            settings,
        )?;
    }
    Ok(())
}

fn replace_pdf_mask(
    document: &mut pdf::Document,
    object_id: i32,
    generation: i32,
    settings: &BatchSettings,
) -> Result<(), String> {
    let info = document.object_info(object_id, generation)?;
    let image = process_pdf_vips_image(load_pdf_vips_image(document, &info)?, settings)?;
    if image.get_bands() != 1 {
        return Err("PDF 透明蒙版不是单通道图片".to_string());
    }
    let width = image.get_width() as u32;
    let height = image.get_height() as u32;
    let raw = image.write_to_memory();
    checked_pdf_image_size(width, height, 1, 8)?;
    document.replace_image(
        &info,
        pdf::Replacement {
            data: &raw,
            width,
            height,
            components: 1,
            color_space: pdf::COLOR_GRAY,
            filter: pdf::FILTER_FLATE,
        },
    )
}

fn extract_pdf_images(
    document: &mut pdf::Document,
    infos: &[pdf::ImageInfo],
    temp_dir: &Path,
    settings: &BatchSettings,
    cancel: &AtomicBool,
) -> Result<u64, String> {
    let mut page_counts = HashMap::<u32, usize>::new();
    let mut total_bytes = 0u64;
    for info in infos {
        if cancel.load(Ordering::Relaxed) {
            return Err("任务已取消".to_string());
        }
        let mut image = process_pdf_vips_image(load_pdf_vips_image(document, info)?, settings)?;
        let mask_ref = if info.smask_object_id > 0 {
            Some((info.smask_object_id, info.smask_generation))
        } else if info.mask_object_id > 0 {
            Some((info.mask_object_id, info.mask_generation))
        } else {
            None
        };
        if let Some((object_id, generation)) = mask_ref {
            let mask_info = document.object_info(object_id, generation)?;
            let mask =
                process_pdf_vips_image(load_pdf_vips_image(document, &mask_info)?, settings)?;
            if mask.get_width() != image.get_width() || mask.get_height() != image.get_height() {
                return Err("PDF 主图与透明蒙版处理后的尺寸不一致".to_string());
            }
            image = VipsImage::bandjoin(&[image, mask])
                .map_err(|err| format!("合并 PDF 透明通道失败: {err} {}", vips_error_detail()))?;
        }
        let page_index = page_counts.entry(info.first_page).or_default();
        *page_index += 1;
        let ext = output_format_extension(settings.output_format);
        let filename = format!("page-{:04}-image-{:04}.{ext}", info.first_page, *page_index);
        let path = temp_dir.join(filename);
        let image = prepare_for_output(image, settings.output_format)?;
        let save_path = save_path_with_options(&path, settings.output_format, settings.quality);
        image
            .write_to_file(&save_path)
            .map_err(|err| format!("写入 PDF 内嵌图片失败: {err} {}", vips_error_detail()))?;
        total_bytes = total_bytes.saturating_add(file_size(&path));
    }
    Ok(total_bytes)
}

fn load_pdf_vips_image(
    document: &mut pdf::Document,
    info: &pdf::ImageInfo,
) -> Result<VipsImage, String> {
    validate_pdf_image_info(info)?;
    if matches!(info.filter, pdf::FILTER_DCT | pdf::FILTER_JPX) {
        if info.bits_per_component != 8 {
            return Err(format!("暂不支持 {}-bit PDF 图片", info.bits_per_component));
        }
        let memory_components = if info.color_space == pdf::COLOR_INDEXED {
            4
        } else {
            info.components.max(1)
        };
        checked_pdf_image_size(info.width, info.height, memory_components, 8)?;
        let encoded = document.read_raw(info)?;
        if encoded.len() > PDF_IMAGE_MEMORY_LIMIT {
            return Err("PDF 内嵌图片编码数据超过 512 MiB".to_string());
        }
        let image = VipsImage::new_from_buffer(&encoded, "")
            .map_err(|err| format!("解码 PDF 内嵌图片失败: {err} {}", vips_error_detail()))?;
        checked_pdf_image_size(
            image.get_width() as u32,
            image.get_height() as u32,
            image.get_bands() as u32,
            8,
        )?;
        if image.get_width() as u32 != info.width || image.get_height() as u32 != info.height {
            return Err("PDF 图片字典尺寸与编码数据不一致".to_string());
        }
        let image = set_pdf_interpretation(image, info)?;
        let image = apply_pdf_decode(image, info)?;
        return apply_pdf_icc(document, info, image);
    }

    let decoded = document.read_decoded(info)?;
    let (pixels, components, interpretation) = if info.color_space == pdf::COLOR_INDEXED {
        if info.bits_per_component != 8 {
            return Err("暂不支持非 8-bit Indexed PDF 图片".to_string());
        }
        let base_components = match info.indexed_base_color_space {
            pdf::COLOR_GRAY => 1,
            pdf::COLOR_RGB => 3,
            pdf::COLOR_CMYK => 4,
            _ => return Err("不支持的 Indexed PDF 基础色彩空间".to_string()),
        };
        checked_pdf_image_size(info.width, info.height, 1, 8)?;
        let palette = document.read_palette(info)?;
        let required_palette = (info.indexed_high_value as usize + 1)
            .checked_mul(base_components)
            .ok_or_else(|| "PDF Indexed 调色板尺寸溢出".to_string())?;
        if palette.len() < required_palette {
            return Err("PDF Indexed 调色板数据不足".to_string());
        }
        let pixel_count = (info.width as usize)
            .checked_mul(info.height as usize)
            .ok_or_else(|| "PDF 图片尺寸溢出".to_string())?;
        let decoded = normalize_pdf_decoded_length(decoded, pixel_count)?;
        if decoded.len() != pixel_count {
            return Err("PDF Indexed 解码数据长度不匹配".to_string());
        }
        let output_len = pixel_count
            .checked_mul(base_components)
            .ok_or_else(|| "PDF 图片尺寸溢出".to_string())?;
        if output_len > PDF_IMAGE_MEMORY_LIMIT {
            return Err("PDF 图片解码内存超过 512 MiB".to_string());
        }
        let mut pixels = Vec::with_capacity(output_len);
        for index in decoded {
            let index = if info.decode_mode == 1 {
                info.indexed_high_value.saturating_sub(index as u32) as usize
            } else {
                index as usize
            };
            if index > info.indexed_high_value as usize {
                return Err("PDF Indexed 图片包含越界索引".to_string());
            }
            let offset = index * base_components;
            pixels.extend_from_slice(&palette[offset..offset + base_components]);
        }
        (
            pixels,
            base_components as i32,
            interpretation_for_components(base_components as u32),
        )
    } else {
        let components = info.components;
        let expected =
            checked_pdf_image_size(info.width, info.height, components, info.bits_per_component)?;
        let mut pixels = if info.bits_per_component == 8 {
            normalize_pdf_decoded_length(decoded, expected)?
        } else if info.image_mask != 0 && matches!(info.bits_per_component, 1 | 2 | 4) {
            unpack_pdf_samples(&decoded, info.width, info.height, info.bits_per_component)?
        } else {
            return Err(format!("暂不支持 {}-bit PDF 图片", info.bits_per_component));
        };
        if info.decode_mode == 1 {
            for sample in &mut pixels {
                *sample = 255 - *sample;
            }
        }
        (
            pixels,
            components as i32,
            interpretation_for_components(components),
        )
    };
    let image = VipsImage::new_from_memory_copy(
        &pixels,
        info.width as i32,
        info.height as i32,
        components,
        BandFormat::Uchar,
    )
    .map_err(|err| format!("载入 PDF 像素数据失败: {err} {}", vips_error_detail()))?;
    let image = image
        .copy_with_opts(VOption::new().set("interpretation", interpretation as i32))
        .map_err(|err| format!("设置 PDF 色彩空间失败: {err} {}", vips_error_detail()))?;
    apply_pdf_icc(document, info, image)
}

fn normalize_pdf_decoded_length(mut data: Vec<u8>, expected: usize) -> Result<Vec<u8>, String> {
    if data.len() == expected {
        return Ok(data);
    }
    if data.len() > expected
        && data.len() - expected <= 2
        && data[expected..].iter().all(u8::is_ascii_whitespace)
    {
        data.truncate(expected);
        return Ok(data);
    }
    Err(format!(
        "PDF 图片解码数据长度不匹配: 期望 {expected}，实际 {}",
        data.len()
    ))
}

fn apply_pdf_icc(
    document: &mut pdf::Document,
    info: &pdf::ImageInfo,
    mut image: VipsImage,
) -> Result<VipsImage, String> {
    if info.color_space != pdf::COLOR_ICC {
        return Ok(image);
    }
    let profile = document.read_icc_profile(info)?;
    image
        .set_blob_copy("icc-profile-data", &profile)
        .map_err(|err| format!("附加 PDF ICC 配置失败: {err}"))?;
    image
        .icc_transform_with_opts("srgb", VOption::new().set("embedded", true))
        .map_err(|err| format!("转换 PDF ICC 色彩失败: {err} {}", vips_error_detail()))
}

fn validate_pdf_image_info(info: &pdf::ImageInfo) -> Result<(), String> {
    if info.width == 0 || info.height == 0 {
        return Err("PDF 图片尺寸无效".to_string());
    }
    if !matches!(
        info.filter,
        pdf::FILTER_DCT | pdf::FILTER_JPX | pdf::FILTER_FLATE | pdf::FILTER_LZW
    ) {
        return Err("不支持的 PDF 图片编码（仅支持 JPEG/JPX/Flate/LZW）".to_string());
    }
    if !matches!(
        info.color_space,
        pdf::COLOR_GRAY | pdf::COLOR_RGB | pdf::COLOR_CMYK | pdf::COLOR_INDEXED | pdf::COLOR_ICC
    ) && info.image_mask == 0
    {
        return Err("不支持的 PDF 图片色彩空间".to_string());
    }
    if info.has_color_key_mask != 0 {
        return Err("暂不支持 PDF 颜色键 Mask".to_string());
    }
    if info.decode_mode == 2 {
        return Err("暂不支持 PDF 图片的非标准 Decode 数组".to_string());
    }
    Ok(())
}

fn apply_pdf_decode(image: VipsImage, info: &pdf::ImageInfo) -> Result<VipsImage, String> {
    if info.decode_mode != 1 {
        return Ok(image);
    }
    image
        .linear(&[-1.0], &[255.0])
        .map_err(|err| format!("应用 PDF Decode 数组失败: {err} {}", vips_error_detail()))
}

fn checked_pdf_image_size(
    width: u32,
    height: u32,
    components: u32,
    bits_per_component: u32,
) -> Result<usize, String> {
    if width == 0 || height == 0 || components == 0 || bits_per_component == 0 {
        return Err("PDF 图片参数无效".to_string());
    }
    let bits = (width as usize)
        .checked_mul(height as usize)
        .and_then(|value| value.checked_mul(components as usize))
        .and_then(|value| value.checked_mul(bits_per_component as usize))
        .ok_or_else(|| "PDF 图片尺寸乘法溢出".to_string())?;
    let bytes = bits
        .checked_add(7)
        .ok_or_else(|| "PDF 图片尺寸乘法溢出".to_string())?
        / 8;
    let decoded_bytes = (width as usize)
        .checked_mul(height as usize)
        .and_then(|value| value.checked_mul(components as usize))
        .ok_or_else(|| "PDF 图片尺寸乘法溢出".to_string())?;
    if bytes > PDF_IMAGE_MEMORY_LIMIT || decoded_bytes > PDF_IMAGE_MEMORY_LIMIT {
        return Err("PDF 图片解码内存超过 512 MiB".to_string());
    }
    Ok(if bits_per_component == 8 {
        decoded_bytes
    } else {
        bytes
    })
}

fn unpack_pdf_samples(
    input: &[u8],
    width: u32,
    height: u32,
    bits_per_component: u32,
) -> Result<Vec<u8>, String> {
    let packed_row = (width as usize * bits_per_component as usize).div_ceil(8);
    let expected = packed_row
        .checked_mul(height as usize)
        .ok_or_else(|| "PDF 蒙版尺寸溢出".to_string())?;
    if input.len() != expected {
        return Err("PDF 蒙版解码数据长度不匹配".to_string());
    }
    let max_value = (1u16 << bits_per_component) - 1;
    let mut output = Vec::with_capacity(width as usize * height as usize);
    for row in input.chunks_exact(packed_row) {
        let mut bit_offset = 0usize;
        for _ in 0..width {
            let byte = row[bit_offset / 8];
            let shift = 8 - bits_per_component as usize - (bit_offset % 8);
            let value = ((byte >> shift) & max_value as u8) as u16;
            output.push(((value * 255) / max_value) as u8);
            bit_offset += bits_per_component as usize;
        }
    }
    Ok(output)
}

fn set_pdf_interpretation(image: VipsImage, info: &pdf::ImageInfo) -> Result<VipsImage, String> {
    let interpretation = if info.color_space == pdf::COLOR_ICC {
        interpretation_for_components(info.components)
    } else {
        match info.color_space {
            pdf::COLOR_GRAY => Interpretation::BW,
            pdf::COLOR_RGB | pdf::COLOR_INDEXED => Interpretation::Srgb,
            pdf::COLOR_CMYK => Interpretation::Cmyk,
            _ => return Err("不支持的 PDF 图片色彩空间".to_string()),
        }
    };
    image
        .copy_with_opts(VOption::new().set("interpretation", interpretation as i32))
        .map_err(|err| format!("设置 PDF 色彩空间失败: {err} {}", vips_error_detail()))
}

fn interpretation_for_components(components: u32) -> Interpretation {
    match components {
        1 => Interpretation::BW,
        4 => Interpretation::Cmyk,
        _ => Interpretation::Srgb,
    }
}

fn process_pdf_vips_image(
    mut image: VipsImage,
    settings: &BatchSettings,
) -> Result<VipsImage, String> {
    image = rotate_image(image, settings.rotation)?;
    let src_width = image.get_width().max(1) as f64;
    let src_height = image.get_height().max(1) as f64;
    let scale = match settings.resize_mode {
        ResizeMode::FitLongestSide => settings.max_side as f64 / src_width.max(src_height),
        ResizeMode::FitBox => {
            (settings.width as f64 / src_width).min(settings.height as f64 / src_height)
        }
        ResizeMode::FitWidth => settings.width as f64 / src_width,
        ResizeMode::FitHeight => settings.height as f64 / src_height,
        ResizeMode::FixedCrop => {
            (settings.width as f64 / src_width).max(settings.height as f64 / src_height) + 0.000001
        }
    };
    let scale = if settings.resize_mode == ResizeMode::FixedCrop || settings.allow_upscale {
        scale
    } else {
        scale.min(1.0)
    };
    let projected_width = (src_width * scale).ceil().max(1.0) as u32;
    let projected_height = (src_height * scale).ceil().max(1.0) as u32;
    checked_pdf_image_size(
        projected_width,
        projected_height,
        image.get_bands() as u32,
        8,
    )?;
    if (scale - 1.0).abs() > f64::EPSILON {
        image = image
            .resize(scale)
            .map_err(|err| format!("缩放 PDF 图片失败: {err} {}", vips_error_detail()))?;
    }
    if settings.resize_mode == ResizeMode::FixedCrop {
        image = crop_to_target(image, settings)?;
    }
    Ok(image)
}

fn output_format_extension(format: OutputFormat) -> &'static str {
    match format {
        OutputFormat::Jpg => "jpg",
        OutputFormat::Png => "png",
        OutputFormat::Webp => "webp",
        OutputFormat::Keep => "pdf",
    }
}

pub(super) fn pdf_output_dir(output_dir: &Path, rel: &Path) -> PathBuf {
    let parent = rel.parent().unwrap_or_else(|| Path::new(""));
    let stem = rel
        .file_stem()
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| OsStr::new("pdf"));
    output_dir.join(parent).join(stem)
}

fn replace_directory(temp: &Path, dst: &Path) -> std::io::Result<()> {
    if !dst.exists() {
        return fs::rename(temp, dst);
    }
    // Only replace a previous export with the same output names. A PDF can
    // share its stem with an unrelated input folder, even in the same batch.
    if !dst.symlink_metadata()?.is_dir() {
        return Err(std::io::Error::other("PDF 输出路径不是普通目录"));
    }
    for entry in fs::read_dir(dst)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() || !temp.join(entry.file_name()).is_file() {
            return Err(std::io::Error::other(format!(
                "PDF 输出目录包含其他文件: {}",
                entry.path().display()
            )));
        }
    }
    let backup = temp_output_path(&dst.with_extension("pictrim-backup"));
    fs::rename(dst, &backup)?;
    match fs::rename(temp, dst) {
        Ok(()) => {
            let _ = fs::remove_dir_all(backup);
            Ok(())
        }
        Err(err) => {
            let _ = fs::rename(&backup, dst);
            Err(err)
        }
    }
}
