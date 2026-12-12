use nsh_core::prelude::{JsObject, PropEnum};
use serde::{Deserialize, Serialize};

pub const MAX_CONCURRENCY: usize = 128;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, PropEnum)]
#[serde(rename_all = "camelCase")]
pub enum BatchPhase {
    Processing,
    Done,
    Cancelled,
    Error,
}

#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct BatchReport {
    pub progress: BatchProgress,
    pub failures: Vec<FailureEntry>,
    pub warnings: Vec<WarningEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, JsObject)]
#[serde(default, rename_all = "camelCase")]
pub struct BatchSettings {
    pub input_sources: Vec<String>,
    pub output_dir: String,
    pub resize_mode: ResizeMode,
    pub max_side: i32,
    pub width: i32,
    pub height: i32,
    pub allow_upscale: bool,
    pub crop_horizontal: CropHorizontal,
    pub crop_vertical: CropVertical,
    pub rotation: Rotation,
    pub quality: i32,
    pub concurrency: usize,
    pub output_format: OutputFormat,
    pub copy_non_images: bool,
    pub skip_existing: bool,
}

impl Default for BatchSettings {
    fn default() -> Self {
        let concurrency = std::thread::available_parallelism()
            .map(|n| n.get().min(MAX_CONCURRENCY))
            .unwrap_or(8);
        Self {
            input_sources: Vec::new(),
            output_dir: String::new(),
            resize_mode: ResizeMode::FitLongestSide,
            max_side: 2000,
            width: 2000,
            height: 2000,
            allow_upscale: false,
            crop_horizontal: CropHorizontal::Center,
            crop_vertical: CropVertical::Center,
            rotation: Rotation::Auto,
            quality: 85,
            concurrency,
            output_format: OutputFormat::Keep,
            copy_non_images: false,
            skip_existing: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, PropEnum)]
#[serde(rename_all = "camelCase")]
pub enum OutputFormat {
    Jpg,
    Png,
    Webp,
    Keep,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, PropEnum)]
#[serde(rename_all = "camelCase")]
pub enum ResizeMode {
    FitLongestSide,
    FitBox,
    FitWidth,
    FitHeight,
    FixedCrop,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, PropEnum)]
#[serde(rename_all = "camelCase")]
pub enum CropHorizontal {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, PropEnum)]
#[serde(rename_all = "camelCase")]
pub enum CropVertical {
    Top,
    Center,
    Bottom,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, PropEnum)]
#[serde(rename_all = "camelCase")]
pub enum Rotation {
    Auto,
    Rotate0,
    Rotate90,
    Rotate180,
    Rotate270,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PropEnum)]
#[serde(rename_all = "camelCase")]
pub enum SourceKind {
    File,
    Directory,
    Missing,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, JsObject)]
#[serde(rename_all = "camelCase")]
pub struct SourceEntry {
    pub supported: bool,
    pub path: String,
    pub kind: SourceKind,
}

#[derive(Debug, Clone, Serialize, PartialEq, JsObject)]
#[serde(rename_all = "camelCase")]
pub struct PreviewDirectoryPage {
    pub dir_path: Option<String>,
    pub entries: Vec<PreviewDirectoryEntry>,
    pub next_offset: Option<usize>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, JsObject)]
#[serde(rename_all = "camelCase")]
pub struct PreviewDirectoryEntry {
    pub kind: String,
    pub path: String,
    pub rel: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, JsObject)]
#[serde(rename_all = "camelCase")]
pub struct PreviewPair {
    pub rel: String,
    pub before: PreviewImage,
    pub after: PreviewImage,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, JsObject)]
#[serde(rename_all = "camelCase")]
pub struct PreviewImage {
    pub data: String,
    pub mime: String,
    pub width: i32,
    pub height: i32,
    pub bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, JsObject)]
#[serde(rename_all = "camelCase")]
pub struct BatchProgress {
    pub phase: BatchPhase,
    pub total: Option<usize>,
    pub processed: usize,
    pub images: usize,
    pub pdfs: usize,
    pub embedded_images: usize,
    pub copied: usize,
    pub skipped: usize,
    pub failed: usize,
    pub total_src_bytes: u64,
    pub total_dst_bytes: u64,
    pub current: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, JsObject)]
#[serde(rename_all = "camelCase")]
pub struct FailureEntry {
    pub rel: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, JsObject)]
#[serde(rename_all = "camelCase")]
pub struct WarningEntry {
    pub rel: String,
    pub message: String,
}
