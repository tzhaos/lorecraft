//! Lore VCS preview adapter built on the shared `craft-preview` crate (`craft-ext`).

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod folder;

use std::path::Path;

use lorecraft_backend::FileDetailInfo;

pub use craft_preview::{
    CellDiffKind, CsvDiffModel, CsvDiffRow, DiffCell, DocumentContent, DocumentKind, DocumentModel, FORCED_TEXT_PREVIEW_BYTES, ImageDiffMetrics,
    ImageDiffMode, ImageDiffModel, LineKind, MAX_DOCUMENT_PREVIEW_BYTES, MAX_TEXT_DIFF_BYTES, PdfPagePreview, PresentationSlide, RgbaBitmap,
    RichSpan, SideBySideRow, SpreadsheetSheet, TextDiffModel, UnifiedRow, WordBlock, build_image_diff, compute_csv_diff, compute_text_diff,
    compute_text_diff_with_meta, decode_text_bytes, format_bytes, inspect_document_pair, is_document_path, is_image_path, is_tabular_path,
    load_preview_bitmap, load_thumbnail_bitmap, looks_binary, parse_document_bytes, parse_markdown_str, read_bounded_text_preview,
};

pub use crate::folder::{FolderGroup, group_entries_by_folder, parent_dir};

/// Inspection summary for large or opaque binary assets (`.safetensors`, `.uasset`, `.pt`, `.parquet`, etc.).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BinaryInspection {
    pub path: String,
    pub extension: String,
    pub old_size: Option<u64>,
    pub new_size: Option<u64>,
    pub magic_hex: String,
    pub asset_kind: &'static str,
    pub lore_detail: Option<FileDetailInfo>,
}

/// High-level preview payload rendered in the main right-hand inspector.
#[derive(Clone, Debug)]
pub enum PreviewPayload {
    Empty,
    Text {
        path: String,
        model: TextDiffModel,
    },
    Image {
        path: String,
        model: ImageDiffModel,
    },
    Csv {
        path: String,
        model: CsvDiffModel,
    },
    Document {
        path: String,
        model: Box<DocumentModel>,
        lore_detail: Option<FileDetailInfo>,
    },
    Binary(BinaryInspection),
    Folder {
        group: FolderGroup,
        thumbnails: Vec<(String, RgbaBitmap)>,
    },
    /// Merge conflict adjudicator comparing Mine (`old`) vs Theirs (`new`) visually (`D06`).
    Conflict {
        path: String,
        mine_label: String,
        theirs_label: String,
        inner: Box<PreviewPayload>,
    },
    Error {
        path: String,
        message: String,
    },
}

/// Builds a [`PreviewPayload`] from optional baseline (`old_file`) and working/target (`new_file`) paths on disk
/// via the shared content-first [`craft_preview::inspect_pair`] router.
#[must_use]
pub fn inspect_file_pair(repo_path: &str, old_file: Option<&Path>, new_file: Option<&Path>, detail: Option<FileDetailInfo>) -> PreviewPayload {
    match craft_preview::inspect_pair(repo_path, old_file, new_file) {
        craft_preview::FilePreview::Text { path, model } => PreviewPayload::Text { path, model },
        craft_preview::FilePreview::Image { path, model } => PreviewPayload::Image { path, model },
        craft_preview::FilePreview::Csv { path, model } => PreviewPayload::Csv { path, model },
        craft_preview::FilePreview::Document { path, model } => PreviewPayload::Document { path, model: Box::new(model), lore_detail: detail },
        craft_preview::FilePreview::Binary { path, extension, old_size, new_size, magic_hex, asset_kind } => {
            PreviewPayload::Binary(BinaryInspection { path, extension, old_size, new_size, magic_hex, asset_kind, lore_detail: detail })
        }
    }
}
