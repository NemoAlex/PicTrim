use super::source::{input_sources, output_inside_input, temp_output_path};
use super::{InputSource, SourcePathKind};
use crate::model::{BatchSettings, ResizeMode, MAX_CONCURRENCY};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const APP_ID: &str = "com.nemoalex.pictrim";

pub fn load_settings() -> Result<Option<BatchSettings>, String> {
    let path = settings_path()?;
    let data = match fs::read_to_string(&path) {
        Ok(data) => data,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(format!("读取设置失败: {err}")),
    };
    let value: serde_json::Value =
        serde_json::from_str(&data).map_err(|err| format!("解析设置失败: {err}"))?;
    let migrated = migrate_settings_value(value);
    serde_json::from_value(migrated)
        .map(Some)
        .map_err(|err| format!("加载设置失败: {err}"))
}

pub fn save_settings(settings: &BatchSettings) -> Result<(), String> {
    let path = settings_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("创建设置目录失败: {err}"))?;
    }
    let data =
        serde_json::to_vec_pretty(settings).map_err(|err| format!("序列化设置失败: {err}"))?;

    write_atomic(&path, &data).map_err(|err| format!("保存设置失败: {err}"))
}

pub(super) fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let temp = temp_output_path(path);
    let mut file = fs::File::create_new(&temp)?;
    let result = (|| {
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn settings_path() -> Result<PathBuf, String> {
    settings_dir().map(|dir| dir.join("settings.json"))
}

fn settings_dir() -> Result<PathBuf, String> {
    #[cfg(target_os = "macos")]
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return Ok(PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join(APP_ID));
        }
    }

    #[cfg(target_os = "windows")]
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return Ok(PathBuf::from(appdata).join(APP_ID));
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.is_empty() {
                return Ok(PathBuf::from(xdg).join(APP_ID));
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                return Ok(PathBuf::from(home).join(".config").join(APP_ID));
            }
        }
    }

    Err("定位设置目录失败: 无法确定配置目录".to_string())
}

pub fn migrate_settings_value(mut value: serde_json::Value) -> serde_json::Value {
    if let Some(object) = value.as_object_mut() {
        if !object.contains_key("inputSources") {
            if let Some(input_dir) = object.remove("inputDir") {
                let sources = input_dir
                    .as_str()
                    .filter(|path| !path.is_empty())
                    .map(|path| vec![serde_json::Value::String(path.to_string())])
                    .unwrap_or_default();
                object.insert(
                    "inputSources".to_string(),
                    serde_json::Value::Array(sources),
                );
            }
        }

        if object.remove("thumbnail").and_then(|v| v.as_bool()) == Some(true)
            || object.get("resizeMode").and_then(|v| v.as_str()) == Some("fillCrop")
        {
            object.insert("resizeMode".into(), serde_json::json!("fixedCrop"));
        }
    }
    value
}

pub(super) fn validate_settings(settings: &BatchSettings) -> Result<Vec<InputSource>, String> {
    let sources = validate_preview_settings(settings)?;
    if settings.output_dir.trim().is_empty() {
        return Err("请选择输出目录".to_string());
    }
    if settings.concurrency < 1 || settings.concurrency > MAX_CONCURRENCY {
        return Err("并发数必须在 1 到 128 之间".to_string());
    }
    for source in sources
        .iter()
        .filter(|source| source.kind == SourcePathKind::Directory)
    {
        if output_inside_input(&source.path, Path::new(&settings.output_dir)) {
            return Err("输出目录不能位于输入目录内部，请另选位置".to_string());
        }
    }
    Ok(sources)
}

pub(super) fn validate_preview_settings(
    settings: &BatchSettings,
) -> Result<Vec<InputSource>, String> {
    let sources = input_sources(settings)?;
    if sources.is_empty() {
        return Err("请选择输入来源".to_string());
    }
    validate_dimensions(settings)?;
    if settings.quality < 1 || settings.quality > 100 {
        return Err("质量必须在 1 到 100 之间".to_string());
    }
    Ok(sources)
}

fn validate_dimensions(settings: &BatchSettings) -> Result<(), String> {
    match settings.resize_mode {
        ResizeMode::FitLongestSide => {
            if settings.max_side < 1 || settings.max_side > 50000 {
                return Err("最长边必须在 1 到 50000 之间".to_string());
            }
        }
        ResizeMode::FitBox | ResizeMode::FixedCrop => {
            if settings.width < 1 || settings.width > 50000 {
                return Err("宽度必须在 1 到 50000 之间".to_string());
            }
            if settings.height < 1 || settings.height > 50000 {
                return Err("高度必须在 1 到 50000 之间".to_string());
            }
        }
        ResizeMode::FitWidth => {
            if settings.width < 1 || settings.width > 50000 {
                return Err("宽度必须在 1 到 50000 之间".to_string());
            }
        }
        ResizeMode::FitHeight => {
            if settings.height < 1 || settings.height > 50000 {
                return Err("高度必须在 1 到 50000 之间".to_string());
            }
        }
    }
    Ok(())
}
