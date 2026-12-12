use super::image::{ensure_vips, preview_original_image, preview_processed_image};
use super::settings::validate_preview_settings;
use super::source::{
    file_rel, is_hidden_name, is_supported_file, is_supported_image, is_temp_output_name,
};
use super::{InputSource, SourcePathKind};
use crate::model::{BatchSettings, PreviewDirectoryEntry, PreviewDirectoryPage, PreviewPair};
use std::fs;
use std::path::{Path, PathBuf};

fn visible(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| !is_hidden_name(name) && !is_temp_output_name(name))
}

fn entry(path: &Path, rel: PathBuf, directory: bool) -> PreviewDirectoryEntry {
    PreviewDirectoryEntry {
        kind: if directory { "directory" } else { "file" }.into(),
        name: path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned(),
        path: path.to_string_lossy().into_owned(),
        rel: rel.to_string_lossy().into_owned(),
    }
}

fn page(
    dir_path: Option<String>,
    entries: impl Iterator<Item = PreviewDirectoryEntry>,
    offset: usize,
    limit: usize,
) -> PreviewDirectoryPage {
    let mut entries: Vec<_> = entries.skip(offset).take(limit + 1).collect();
    let next_offset = (entries.len() > limit).then(|| offset + limit);
    entries.truncate(limit);
    PreviewDirectoryPage {
        dir_path,
        entries,
        next_offset,
    }
}

pub fn load_preview_directory_blocking(
    settings: BatchSettings,
    dir_path: Option<String>,
    offset: usize,
    limit: usize,
) -> Result<PreviewDirectoryPage, String> {
    let sources = validate_preview_settings(&settings)?;
    let limit = limit.clamp(1, 500);
    let dir = match dir_path {
        Some(path) => PathBuf::from(path),
        None if sources.len() == 1 && sources[0].kind == SourcePathKind::Directory => {
            sources[0].path.clone()
        }
        None => {
            let entries = sources.iter().filter_map(|source| {
                let dir = source.kind == SourcePathKind::Directory;
                let path = &source.path;
                if !dir && (!visible(path) || !is_supported_file(path)) {
                    return None;
                }
                Some(entry(path, file_rel(path), dir))
            });
            return Ok(page(None, entries, offset, limit));
        }
    };
    if !dir.is_dir() {
        return Err("预览目录不存在".into());
    }
    let base = directory_relative_path(&sources, &dir).ok_or("预览目录不在输入来源中")?;
    let entries = fs::read_dir(&dir)
        .map_err(|err| format!("读取目录失败: {err}"))?
        .filter_map(Result::ok)
        .filter_map(|child| {
            let path = child.path();
            let kind = child.file_type().ok()?;
            if !visible(&path) || !(kind.is_dir() || kind.is_file() && is_supported_file(&path)) {
                return None;
            }
            Some(entry(&path, base.join(child.file_name()), kind.is_dir()))
        });
    Ok(page(
        Some(dir.to_string_lossy().into_owned()),
        entries,
        offset,
        limit,
    ))
}

fn directory_relative_path(sources: &[InputSource], path: &Path) -> Option<PathBuf> {
    sources
        .iter()
        .filter(|s| s.kind == SourcePathKind::Directory)
        .find_map(|source| {
            let inner = path.strip_prefix(&source.path).ok()?;
            if inner.components().any(|part| {
                !matches!(part, std::path::Component::Normal(_)) || is_hidden_name(part.as_os_str())
            }) {
                return None;
            }
            let prefix = if sources.len() == 1 {
                PathBuf::new()
            } else {
                file_rel(&source.path)
            };
            Some(prefix.join(inner))
        })
}

pub fn render_preview_blocking(
    settings: BatchSettings,
    src_path: String,
) -> Result<PreviewPair, String> {
    let sources = validate_preview_settings(&settings)?;
    let src = Path::new(&src_path);
    if !src.is_file() {
        return Err("预览文件不存在".into());
    }
    if !is_supported_image(src) || !visible(src) {
        return Err("不支持的图片格式".into());
    }
    let rel = if sources
        .iter()
        .any(|s| s.kind == SourcePathKind::File && s.path == src)
    {
        file_rel(src)
    } else {
        directory_relative_path(&sources, src).ok_or("预览文件不在输入来源中")?
    };
    ensure_vips()?;
    Ok(PreviewPair {
        rel: rel.to_string_lossy().into_owned(),
        before: preview_original_image(src)?,
        after: preview_processed_image(src, &settings)?,
    })
}
