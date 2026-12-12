//! Filesystem, image processing and batch scheduling. The native bridge lives in lib.rs.
use std::path::PathBuf;

mod batch;
mod image;
mod pdf_images;
mod preview;
mod settings;
mod source;
#[cfg(test)]
mod tests;

pub use batch::run_batch;
pub use preview::{load_preview_directory_blocking, render_preview_blocking};
pub use settings::{load_settings, save_settings};
pub use source::{
    classify_sources, default_output_directory, file_uri_to_path, SUPPORTED_INPUT_EXTENSIONS,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SourcePathKind {
    File,
    Directory,
}

#[derive(Debug, Clone)]
struct InputSource {
    path: PathBuf,
    kind: SourcePathKind,
}

#[derive(Debug, Clone)]
struct WorkItem {
    src: PathBuf,
    rel: PathBuf,
    dst: PathBuf,
    kind: WorkKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkKind {
    RasterImage,
    Pdf,
    Other,
}
