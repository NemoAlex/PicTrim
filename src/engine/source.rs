use super::{InputSource, SourcePathKind};
use crate::model::{BatchSettings, OutputFormat, SourceEntry, SourceKind};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub const SUPPORTED_INPUT_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff", "gif", "jfif", "pdf",
];

pub(super) static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(super) fn is_supported_file(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .map(|ext| {
            SUPPORTED_INPUT_EXTENSIONS
                .iter()
                .any(|item| item.eq_ignore_ascii_case(ext))
        })
        .unwrap_or(false)
}

pub fn default_output_directory(source_path: &str) -> Option<String> {
    let trimmed = source_path.trim();
    if trimmed.is_empty() {
        return None;
    }
    Path::new(trimmed)
        .parent()
        .map(|parent| parent.join("Output").to_string_lossy().to_string())
}

pub fn file_uri_to_path(uri: &str) -> Option<String> {
    let trimmed = uri.trim();
    if trimmed.is_empty() {
        return None;
    }
    let raw_path = if let Some(rest) = trimmed.strip_prefix("file://") {
        let stripped = if rest.starts_with("localhost/") {
            &rest["localhost".len()..]
        } else if rest.starts_with('/') {
            rest
        } else {
            return None;
        };
        percent_decode(stripped)?
    } else {
        trimmed.to_string()
    };

    #[cfg(target_os = "windows")]
    let raw_path = {
        let bytes = raw_path.as_bytes();
        if bytes.len() >= 3
            && bytes[0] == b'/'
            && bytes[1].is_ascii_alphabetic()
            && bytes[2] == b':'
        {
            raw_path[1..].to_string()
        } else {
            raw_path
        }
    };

    if raw_path.is_empty() {
        None
    } else {
        Some(raw_path)
    }
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn classify_sources(paths: Vec<String>) -> Vec<SourceEntry> {
    paths
        .into_iter()
        .map(|path| {
            let kind = classify_path(Path::new(&path))
                .map(|kind| match kind {
                    SourcePathKind::File => SourceKind::File,
                    SourcePathKind::Directory => SourceKind::Directory,
                })
                .unwrap_or(SourceKind::Missing);
            let supported = match kind {
                SourceKind::Directory => true,
                SourceKind::File => is_supported_file(Path::new(&path)),
                SourceKind::Missing => false,
            };
            SourceEntry {
                path,
                kind,
                supported,
            }
        })
        .collect()
}

pub(super) fn input_sources(settings: &BatchSettings) -> Result<Vec<InputSource>, String> {
    let mut sources = Vec::with_capacity(settings.input_sources.len());
    for source in &settings.input_sources {
        let path = PathBuf::from(source);
        let kind = classify_path(&path).ok_or_else(|| format!("输入来源不存在: {source}"))?;
        sources.push(InputSource { path, kind });
    }
    Ok(sources)
}

pub(super) fn classify_path(path: &Path) -> Option<SourcePathKind> {
    match fs::metadata(path) {
        Ok(meta) if meta.is_dir() => Some(SourcePathKind::Directory),
        Ok(meta) if meta.is_file() => Some(SourcePathKind::File),
        _ => None,
    }
}

pub(super) fn output_inside_input(input: &Path, output: &Path) -> bool {
    let input = fs::canonicalize(input).unwrap_or_else(|_| input.to_path_buf());
    let output = resolve_existing_ancestor(output);
    output != input && output.starts_with(&input)
}

fn resolve_existing_ancestor(path: &Path) -> PathBuf {
    let mut current = path.to_path_buf();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if let Ok(resolved) = fs::canonicalize(&current) {
            let mut result = resolved;
            for part in tail.iter().rev() {
                result.push(part);
            }
            return result;
        }
        match (current.file_name(), current.parent()) {
            (Some(name), Some(parent)) => {
                tail.push(name.to_os_string());
                current = parent.to_path_buf();
            }
            _ => return path.to_path_buf(),
        }
    }
}

pub(super) fn file_rel(path: &Path) -> PathBuf {
    path.file_name()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("file"))
}

pub(super) fn output_path(output_dir: &Path, rel: &Path, format: OutputFormat) -> PathBuf {
    let mut dst = output_dir.join(rel);
    match format {
        OutputFormat::Jpg => {
            dst.set_extension("jpg");
        }
        OutputFormat::Png => {
            dst.set_extension("png");
        }
        OutputFormat::Webp => {
            dst.set_extension("webp");
        }
        OutputFormat::Keep => {}
    }
    dst
}

pub(super) fn temp_output_path(dst: &Path) -> PathBuf {
    let parent = dst.parent().unwrap_or_else(|| Path::new("."));
    let stem = dst
        .file_stem()
        .and_then(OsStr::to_str)
        .filter(|value| !value.is_empty())
        .unwrap_or("pictrim");
    let count = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = match dst.extension().and_then(OsStr::to_str) {
        Some(ext) if !ext.is_empty() => {
            format!("{stem}.pictrim-tmp-{}-{count}.{ext}", std::process::id())
        }
        _ => format!("{stem}.pictrim-tmp-{}-{count}", std::process::id()),
    };
    parent.join(name)
}

pub(super) fn same_file_path(left: &Path, right: &Path) -> bool {
    match (fs::canonicalize(left), fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => left == right,
    }
}

pub fn is_supported_image(path: &Path) -> bool {
    is_supported_file(path) && !is_pdf(path)
}

pub(super) fn is_pdf(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
}

pub(super) fn is_hidden_name(name: &OsStr) -> bool {
    name.to_string_lossy().starts_with('.')
}

pub(super) fn is_temp_output_name(name: &OsStr) -> bool {
    name.to_string_lossy().contains(".pictrim-tmp-")
}

pub(super) fn file_size(path: &Path) -> u64 {
    fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
}
