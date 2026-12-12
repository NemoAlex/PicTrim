mod engine;
mod pdf;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use nsh_core::element::{Callback, JsError, Later};
use nsh_core::file_dialog::{FileFilter, OpenDialog};
use nsh_core::prelude::*;

mod model;
use engine::SUPPORTED_INPUT_EXTENSIONS;
use model::*;

static ACTIVE_BATCH_CANCEL: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

struct ActiveBatchGuard;

impl Drop for ActiveBatchGuard {
    fn drop(&mut self) {
        if let Ok(mut slot) = ACTIVE_BATCH_CANCEL.lock() {
            *slot = None;
        }
    }
}

fn choose_paths(dialog: OpenDialog) -> Later<Vec<String>> {
    Later::new(async move {
        let paths = pick_paths(dialog).await?.unwrap_or_default();
        Ok::<_, String>(
            paths
                .into_iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect(),
        )
    })
}

#[native_module("pictrim/native")]
fn native(registry: &mut Registry) {
    registry.module::<PicTrim>();
}

/// Native PicTrim image/PDF processing and desktop integration APIs.
#[module]
pub struct PicTrim;

#[module(flat)]
impl PicTrim {
    /// Initial configuration shared with settings migration.
    pub fn default_settings() -> BatchSettings {
        BatchSettings::default()
    }
    /// Upper bound enforced by batch validation.
    pub fn max_concurrency() -> usize {
        MAX_CONCURRENCY
    }

    /// Computes the default Output sibling folder for a given source path.
    pub fn default_output_directory(source_path: String) -> Option<String> {
        engine::default_output_directory(&source_path)
    }

    /// Decodes a local `file://` URI (or raw filesystem path) into a normalized path string.
    pub fn file_uri_to_path(uri: String) -> Option<String> {
        engine::file_uri_to_path(&uri)
    }

    /// Loads persisted batch settings from disk, or `null` if none exist yet.
    pub fn load_settings() -> Later<Option<BatchSettings>> {
        Later::new(async move {
            let loaded = blocking(engine::load_settings)
                .await
                .map_err(|err| err.to_string())??;
            Ok::<_, String>(loaded)
        })
    }

    /// Persists batch settings to disk.
    pub fn save_settings(settings: BatchSettings) -> Later<()> {
        Later::new(async move {
            blocking(move || engine::save_settings(&settings))
                .await
                .map_err(|err| err.to_string())??;
            Ok::<_, String>(())
        })
    }

    /// Classifies input paths as files, directories, or missing paths.
    pub fn classify_sources(paths: Vec<String>) -> Later<Vec<SourceEntry>> {
        Later::new(async move {
            let entries = blocking(move || engine::classify_sources(paths))
                .await
                .map_err(|err| err.to_string())?;
            Ok::<_, String>(entries)
        })
    }

    /// Opens the native multi-file dialog filtered to supported image and PDF formats.
    pub fn pick_files(title: String) -> Later<Vec<String>> {
        let dialog = OpenDialog::files()
            .multiple(true)
            .title(&title)
            .filter(FileFilter::new(&title, SUPPORTED_INPUT_EXTENSIONS.to_vec()));
        choose_paths(dialog)
    }

    /// Opens the native folder picker dialog (single or multiple selection).
    pub fn pick_folders(title: String, multiple: bool) -> Later<Vec<String>> {
        choose_paths(OpenDialog::folders().multiple(multiple).title(&title))
    }

    /// Loads one lazy-paged level of the preview directory tree.
    pub fn load_preview_directory(
        settings: BatchSettings,
        dir_path: Option<String>,
        offset: usize,
        limit: usize,
    ) -> Later<PreviewDirectoryPage> {
        Later::new(async move {
            let page = blocking(move || {
                engine::load_preview_directory_blocking(settings, dir_path, offset, limit)
            })
            .await
            .map_err(|err| err.to_string())??;
            Ok::<_, String>(page)
        })
    }

    /// Renders a before/after preview pair for an image file.
    pub fn render_preview(settings: BatchSettings, src_path: String) -> Later<PreviewPair> {
        Later::new(async move {
            let pair = blocking(move || engine::render_preview_blocking(settings, src_path))
                .await
                .map_err(|err| err.to_string())??;
            Ok::<_, String>(pair)
        })
    }

    /// Stream transient progress and return one authoritative final report.
    pub fn start_batch(
        settings: BatchSettings,
        #[args(event)] on_event: Callback<BatchProgress>,
    ) -> Result<Later<BatchReport>, JsError> {
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut active = ACTIVE_BATCH_CANCEL
                .lock()
                .map_err(|_| JsError::Error("Failed to acquire batch lock".into()))?;
            if active.is_some() {
                return Err(JsError::Error("已有任务正在运行".into()));
            }
            *active = Some(cancel.clone());
        }

        let guard = ActiveBatchGuard;
        // NSH callbacks stay on the engine thread. Slow views need only the latest snapshot.
        let (tx, mut rx) = tokio::sync::watch::channel(None);
        let worker = std::thread::Builder::new()
            .name("pictrim-batch".into())
            .spawn(move || {
                let _guard = guard;
                engine::run_batch(settings, &cancel, |progress| {
                    let _ = tx.send(Some(progress));
                })
            })
            .map_err(|err| JsError::Error(err.to_string()))?;
        Ok(Later::new(async move {
            while rx.changed().await.is_ok() {
                if let Some(progress) = rx.borrow_and_update().clone() {
                    on_event.post(progress);
                }
            }
            worker.join().map_err(|_| "批处理线程异常退出".to_string())
        }))
    }

    /// Signals the active batch run to stop after currently processing items finish.
    pub fn cancel_batch() {
        if let Ok(active) = ACTIVE_BATCH_CANCEL.lock() {
            if let Some(cancel) = active.as_ref() {
                cancel.store(true, Ordering::Relaxed);
            }
        }
    }
}
