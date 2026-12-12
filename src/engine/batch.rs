use super::image::{ensure_vips, resize_image};
use super::pdf_images::{pdf_output_dir, process_pdf};
use super::settings::validate_settings;
use super::source::{
    file_rel, file_size, is_hidden_name, is_pdf, is_supported_image, is_temp_output_name,
    output_path, same_file_path, temp_output_path,
};
use super::{SourcePathKind, WorkItem, WorkKind};
use crate::model::{
    BatchPhase, BatchProgress, BatchReport, BatchSettings, FailureEntry, OutputFormat, WarningEntry,
};
use rayon::{
    iter::{ParallelBridge, ParallelIterator},
    ThreadPoolBuilder,
};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use walkdir::WalkDir;

const PROGRESS_INTERVAL_MS: u64 = 100;

#[derive(Default)]
struct Counters {
    total: OnceLock<usize>,
    processed: AtomicUsize,
    images: AtomicUsize,
    pdfs: AtomicUsize,
    embedded_images: AtomicUsize,
    copied: AtomicUsize,
    skipped: AtomicUsize,
    failed: AtomicUsize,
    total_src_bytes: AtomicU64,
    total_dst_bytes: AtomicU64,
    failures: Mutex<Vec<FailureEntry>>,
    warnings: Mutex<Vec<WarningEntry>>,
}

impl Counters {
    fn snapshot(
        &self,
        phase: BatchPhase,
        current: Option<String>,
        message: Option<String>,
    ) -> BatchProgress {
        BatchProgress {
            phase,
            total: self.total.get().copied(),
            processed: self.processed.load(Ordering::Relaxed),
            images: self.images.load(Ordering::Relaxed),
            pdfs: self.pdfs.load(Ordering::Relaxed),
            embedded_images: self.embedded_images.load(Ordering::Relaxed),
            copied: self.copied.load(Ordering::Relaxed),
            skipped: self.skipped.load(Ordering::Relaxed),
            failed: self.failed.load(Ordering::Relaxed),
            total_src_bytes: self.total_src_bytes.load(Ordering::Relaxed),
            total_dst_bytes: self.total_dst_bytes.load(Ordering::Relaxed),
            current,
            message,
        }
    }
}

/// Progress is advisory. Only the returned report ends a run.
pub fn run_batch(
    settings: BatchSettings,
    cancel: &AtomicBool,
    notify: impl Fn(BatchProgress) + Sync,
) -> BatchReport {
    let counters = Counters::default();
    let result = execute(&settings, cancel, &counters, &notify);
    let (phase, message) = match result {
        Err(err) => (BatchPhase::Error, Some(err)),
        Ok(()) if cancel.load(Ordering::Relaxed) => (BatchPhase::Cancelled, None),
        Ok(()) => (BatchPhase::Done, None),
    };
    BatchReport {
        progress: counters.snapshot(phase, None, message),
        failures: counters.failures.into_inner().unwrap_or_default(),
        warnings: counters.warnings.into_inner().unwrap_or_default(),
    }
}

fn execute(
    settings: &BatchSettings,
    cancel: &AtomicBool,
    counters: &Counters,
    notify: &(impl Fn(BatchProgress) + Sync),
) -> Result<(), String> {
    let sources = validate_settings(settings)?;
    if cancel.load(Ordering::Relaxed) {
        return Ok(());
    }
    let output_dir = Path::new(&settings.output_dir);
    ensure_vips()?;
    let pool = ThreadPoolBuilder::new()
        .num_threads(settings.concurrency)
        .build()
        .map_err(|err| format!("创建处理线程池失败: {err}"))?;
    fs::create_dir_all(output_dir).map_err(|err| format!("写入失败: {err}"))?;
    let (tx, rx) = std::sync::mpsc::sync_channel(settings.concurrency * 4);
    let last_emit = AtomicU64::new(0);
    let start = Instant::now();

    std::thread::scope(|scope| {
        let producer = scope.spawn(move || -> Result<(), String> {
            let mut count = 0;
            let mut enqueue = |item| {
                count += 1;
                tx.send(item).is_ok()
            };
            let single = sources.len() == 1;
            for source in sources {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(());
                }
                let sent = match source.kind {
                    SourcePathKind::File => send_file_source(
                        &mut enqueue,
                        &source.path,
                        file_rel(&source.path),
                        output_dir,
                        settings,
                    ),
                    SourcePathKind::Directory => {
                        let prefix = if single {
                            None
                        } else {
                            source.path.file_name().map(PathBuf::from)
                        };
                        send_directory_source(
                            &mut enqueue,
                            &source.path,
                            prefix.as_deref(),
                            output_dir,
                            settings,
                            cancel,
                        )?
                    }
                };
                if !sent {
                    return Ok(());
                }
            }
            let _ = counters.total.set(count);
            Ok(())
        });

        // par_bridge pulls from the iterator only when a worker is available.
        // Dropping the receiver also releases a blocked producer on early exit.
        let mut seen = HashMap::new();
        let mut conflict = None;
        let items = rx.into_iter().map_while(|item| {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            if let Some(previous) = seen.insert(item.dst.clone(), item.src.clone()) {
                conflict = Some(format!(
                    "输出路径冲突: {} → {}, {} → {}",
                    previous.display(),
                    item.dst.display(),
                    item.src.display(),
                    item.dst.display()
                ));
                cancel.store(true, Ordering::Relaxed);
                return None;
            }
            Some(item)
        });
        pool.install(|| {
            items.par_bridge().for_each(|item| {
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                let result = process_item(&item, settings, cancel);
                apply_result(counters, &item, result);
                let elapsed = start.elapsed().as_millis() as u64;
                let last = last_emit.load(Ordering::Relaxed);
                if elapsed.saturating_sub(last) >= PROGRESS_INTERVAL_MS
                    && last_emit
                        .compare_exchange(last, elapsed, Ordering::Relaxed, Ordering::Relaxed)
                        .is_ok()
                {
                    notify(counters.snapshot(
                        BatchPhase::Processing,
                        Some(item.rel.to_string_lossy().into_owned()),
                        None,
                    ));
                }
            })
        });
        let scanned = producer
            .join()
            .map_err(|_| "扫描输入来源失败".to_string())?;
        match conflict {
            Some(err) => Err(err),
            None => scanned,
        }
    })
}

pub(super) fn send_directory_source(
    enqueue: &mut impl FnMut(WorkItem) -> bool,
    root: &Path,
    prefix: Option<&Path>,
    output_dir: &Path,
    settings: &BatchSettings,
    cancel: &AtomicBool,
) -> Result<bool, String> {
    for entry in WalkDir::new(root).into_iter().filter_entry(|entry| {
        if entry.depth() == 0 {
            return true;
        }
        !is_hidden_name(entry.file_name())
    }) {
        if cancel.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let entry = entry.map_err(|err| format!("扫描输入来源失败: {err}"))?;
        if !entry.file_type().is_file() {
            continue;
        }
        if is_temp_output_name(entry.file_name()) {
            continue;
        }
        let src = entry.path().to_path_buf();
        let inner_rel = match src.strip_prefix(root) {
            Ok(rel) => rel,
            Err(_) => continue,
        };
        if inner_rel
            .components()
            .any(|part| is_hidden_name(part.as_os_str()))
        {
            continue;
        }
        let rel = match prefix {
            Some(prefix) => prefix.join(inner_rel),
            None => inner_rel.to_path_buf(),
        };
        if !send_file_source(enqueue, &src, rel, output_dir, settings) {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn send_file_source(
    enqueue: &mut impl FnMut(WorkItem) -> bool,
    src: &Path,
    rel: PathBuf,
    output_dir: &Path,
    settings: &BatchSettings,
) -> bool {
    if is_hidden_name(src.file_name().unwrap_or_else(|| OsStr::new(""))) {
        return true;
    }
    if is_temp_output_name(src.file_name().unwrap_or_else(|| OsStr::new(""))) {
        return true;
    }
    let kind = if is_supported_image(src) {
        WorkKind::RasterImage
    } else if is_pdf(src) {
        WorkKind::Pdf
    } else {
        WorkKind::Other
    };
    if kind == WorkKind::Other && !settings.copy_non_images {
        return true;
    }
    let dst = match kind {
        WorkKind::RasterImage => output_path(output_dir, &rel, settings.output_format),
        WorkKind::Pdf if settings.output_format == OutputFormat::Keep => output_dir.join(&rel),
        WorkKind::Pdf => pdf_output_dir(output_dir, &rel),
        WorkKind::Other => output_dir.join(&rel),
    };
    enqueue(WorkItem {
        src: src.to_path_buf(),
        rel,
        dst,
        kind,
    })
}

#[derive(Debug)]
pub(super) enum ItemResult {
    Image {
        src_bytes: u64,
        dst_bytes: u64,
    },
    Pdf {
        src_bytes: u64,
        dst_bytes: u64,
        embedded_images: usize,
        warnings: Vec<String>,
    },
    Copied {
        src_bytes: u64,
        dst_bytes: u64,
    },
    Skipped,
    Cancelled,
    Failed(String),
}

pub(super) fn process_item(
    item: &WorkItem,
    settings: &BatchSettings,
    cancel: &AtomicBool,
) -> ItemResult {
    let dst = &item.dst;

    if settings.skip_existing && dst.exists() {
        return ItemResult::Skipped;
    }

    if let Some(parent) = dst.parent() {
        if let Err(err) = fs::create_dir_all(parent) {
            return ItemResult::Failed(err.to_string());
        }
    }

    match item.kind {
        WorkKind::RasterImage => match resize_image(&item.src, dst, settings) {
            Ok((src_bytes, dst_bytes)) => ItemResult::Image {
                src_bytes,
                dst_bytes,
            },
            Err(err) => ItemResult::Failed(err),
        },
        WorkKind::Pdf => match process_pdf(&item.src, dst, settings, cancel) {
            Ok(result) => ItemResult::Pdf {
                src_bytes: result.src_bytes,
                dst_bytes: result.dst_bytes,
                embedded_images: result.embedded_images,
                warnings: result.warnings,
            },
            Err(_) if cancel.load(Ordering::Relaxed) => ItemResult::Cancelled,
            Err(err) => ItemResult::Failed(err),
        },
        WorkKind::Other => {
            if same_file_path(&item.src, dst) {
                return ItemResult::Skipped;
            }
            let temp = temp_output_path(dst);
            let copied =
                fs::copy(&item.src, &temp).and_then(|size| fs::rename(&temp, dst).map(|()| size));
            match copied {
                Ok(dst_bytes) => {
                    let src_bytes = file_size(&item.src);
                    ItemResult::Copied {
                        src_bytes,
                        dst_bytes,
                    }
                }
                Err(err) => {
                    let _ = fs::remove_file(&temp);
                    ItemResult::Failed(err.to_string())
                }
            }
        }
    }
}

fn apply_result(counters: &Counters, item: &WorkItem, result: ItemResult) {
    if matches!(result, ItemResult::Cancelled) {
        return;
    }
    counters.processed.fetch_add(1, Ordering::Relaxed);
    match result {
        ItemResult::Image {
            src_bytes,
            dst_bytes,
        } => {
            counters.images.fetch_add(1, Ordering::Relaxed);
            counters
                .total_src_bytes
                .fetch_add(src_bytes, Ordering::Relaxed);
            counters
                .total_dst_bytes
                .fetch_add(dst_bytes, Ordering::Relaxed);
        }
        ItemResult::Pdf {
            src_bytes,
            dst_bytes,
            embedded_images,
            warnings,
        } => {
            counters.pdfs.fetch_add(1, Ordering::Relaxed);
            counters
                .embedded_images
                .fetch_add(embedded_images, Ordering::Relaxed);
            counters
                .total_src_bytes
                .fetch_add(src_bytes, Ordering::Relaxed);
            counters
                .total_dst_bytes
                .fetch_add(dst_bytes, Ordering::Relaxed);
            if let Ok(mut entries) = counters.warnings.lock() {
                for message in warnings {
                    entries.push(WarningEntry {
                        rel: item.rel.to_string_lossy().to_string(),
                        message,
                    });
                }
            }
        }
        ItemResult::Copied {
            src_bytes,
            dst_bytes,
        } => {
            counters.copied.fetch_add(1, Ordering::Relaxed);
            counters
                .total_src_bytes
                .fetch_add(src_bytes, Ordering::Relaxed);
            counters
                .total_dst_bytes
                .fetch_add(dst_bytes, Ordering::Relaxed);
        }
        ItemResult::Skipped => {
            counters.skipped.fetch_add(1, Ordering::Relaxed);
        }
        ItemResult::Cancelled => {}
        ItemResult::Failed(message) => {
            counters.failed.fetch_add(1, Ordering::Relaxed);
            if let Ok(mut failures) = counters.failures.lock() {
                failures.push(FailureEntry {
                    rel: item.rel.to_string_lossy().to_string(),
                    message,
                });
            }
        }
    }
}
