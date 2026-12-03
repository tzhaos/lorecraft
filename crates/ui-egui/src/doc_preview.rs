//! LoreCraft v5 document island header & thin adapter over shared [`craft_preview_ui`] and [`craft_shell_ui`].
//!
//! Supports Word (`.docx`, `.doc`, `.rtf`), Markdown (`.md`), Excel (`.xlsx`, `.xls`, `.ods`),
//! PowerPoint (`.pptx`), and PDF (`.pdf`) with seamless `[视觉对比 | 预览 | 文本]` segmented switching.

use craft_preview_ui::{
    DiffPaneMeta, PreviewLabels, PreviewTheme, PreviewViewState, show_document_content, show_pptx_visual_diff, show_sheet_visual_diff,
    show_word_visual_diff_with_meta,
};
use craft_shell_ui::{ChipStyle, paint_hairline, paint_hairline_chip, segmented_toggle};
use egui::{Frame, Margin, RichText, Sense, Ui, Vec2};
use lorecraft_preview::DocumentModel;

use crate::diff_panel::{DiffPanelAction, DiffPanelState, show_embedded_text_diff, toolbar_icon_btn};
use crate::i18n::tr;
use crate::icons::{Icon, paint_file_icon_for_path};
use crate::palette::LorePalette;

/// Active view mode for the document inspector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DocViewMode {
    VisualDiff,
    #[default]
    Preview,
    TextDiff,
}

/// Transient UI state for the active read-only document preview.
#[derive(Default)]
pub struct DocPreviewState {
    pub active_path: String,
    pub mode: DocViewMode,
    pub view: PreviewViewState,
}

/// Converts LoreCraft's [`LorePalette`] into a shared [`PreviewTheme`] aligned with v5 floating islands.
#[must_use]
pub fn preview_theme_from_palette(palette: &LorePalette) -> PreviewTheme {
    let s = palette.suite;
    PreviewTheme {
        is_dark: s.is_dark,
        stage_bg: s.panel,
        card_bg: s.panel,
        sidebar_bg: s.panel_hdr,
        code_bg: s.chip,
        hover_bg: s.hover,
        border: s.border,
        divider: s.divider,
        text: s.text,
        text_sec: s.text_sec,
        text_muted: s.text_muted,
        accent: s.accent,
        syn_kw: s.syn_kw,
        syn_str: s.syn_str,
        syn_num: s.syn_num,
        syn_fn: s.syn_fn,
        syn_type: s.accent_text,
        syn_cmt: s.syn_cmt,
        log_err: s.err,
        log_warn: s.warn,
        log_info: s.info,
    }
}

/// Renders a read-only Office, Markdown, or PDF document preview with Visual Diff / Preview / Text Diff switching.
pub fn show_document_preview(
    ui: &mut Ui,
    path: &str,
    model: &DocumentModel,
    diff_state: &mut DiffPanelState,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    let doc_state = &mut diff_state.doc_preview;
    let has_visual_diff = model.word_visual_diff.is_some() || model.pptx_visual_diff.is_some() || model.sheet_visual_diff.is_some();
    let has_text_diff = model.text_diff.is_some();

    if doc_state.active_path != path {
        doc_state.active_path = path.to_owned();
        doc_state.mode = if has_visual_diff { DocViewMode::VisualDiff } else { DocViewMode::Preview };
        doc_state.view.active_sheet = 0;
        doc_state.view.active_slide = 0;
        doc_state.view.diff_category_filter = None;
        doc_state.view.sheet_show_formulas = false;
        doc_state.view.active_diff_change = 0;
    }
    if doc_state.mode == DocViewMode::VisualDiff && !has_visual_diff {
        doc_state.mode = DocViewMode::Preview;
    }
    if doc_state.mode == DocViewMode::TextDiff && !has_text_diff {
        doc_state.mode = DocViewMode::Preview;
    }

    ui.spacing_mut().item_spacing.y = 0.0;
    let action = show_doc_toolbar(ui, path, model, doc_state, palette);

    if doc_state.mode == DocViewMode::TextDiff
        && let Some(td) = &model.text_diff
    {
        show_embedded_text_diff(ui, td, diff_state.split_text_diff, palette);
        return action;
    }

    let theme = preview_theme_from_palette(palette);
    let labels = PreviewLabels {
        empty_document: tr("Empty document"),
        empty_worksheet: tr("Empty worksheet"),
        truncated_document: tr("Preview truncated for long document"),
        truncated_rows_prefix: tr("Showing first 250 of"),
        slide_prefix: tr("Slide"),
        showing_pages_prefix: tr("Showing first"),
        baseline_old: tr("Baseline (Old)"),
        working_new: tr("Working (New)"),
        changes_only: tr("Changes Only"),
        unchanged_blocks: tr("unchanged blocks"),
        diff_equations: tr("equations"),
        diff_charts: tr("charts"),
        diff_tables: tr("tables"),
        diff_figures: tr("figures"),
        diff_paragraphs: tr("paragraphs"),
        diff_slides: tr("slides"),
        diff_values: tr("values"),
        diff_formulas: tr("formulas"),
        values_mode: tr("Values"),
        formulas_mode: tr("fx Formulas"),
        element_changes_title: tr("Element-Level Semantic Diff"),
        formula_changes_title: tr("Formula Diff Inspector"),
        old_formula: tr("Old Formula"),
        new_formula: tr("New Formula"),
        change_badge_prefix: tr("Change"),
    };

    if doc_state.mode == DocViewMode::VisualDiff {
        let meta = DiffPaneMeta { old_size: model.old_size, new_size: model.new_size };
        if let Some(vdiff) = model.word_visual_diff.as_deref() {
            show_word_visual_diff_with_meta(ui, vdiff, meta, &mut doc_state.view, &theme, &labels);
            return action;
        }
        if let Some(pdiff) = model.pptx_visual_diff.as_deref() {
            show_pptx_visual_diff(ui, pdiff, meta, &mut doc_state.view, &theme, &labels);
            return action;
        }
        if let Some(sdiff) = model.sheet_visual_diff.as_deref() {
            show_sheet_visual_diff(ui, sdiff, &mut doc_state.view, &theme, &labels);
            return action;
        }
    }

    show_document_content(ui, path, &model.content, &mut doc_state.view, &theme, &labels);
    action
}

fn show_doc_toolbar(
    ui: &mut Ui,
    path: &str,
    model: &DocumentModel,
    doc_state: &mut DocPreviewState,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    let mut action = None;
    let has_visual_diff = model.word_visual_diff.is_some() || model.pptx_visual_diff.is_some() || model.sheet_visual_diff.is_some();
    let has_text_diff = model.text_diff.is_some();

    // 38px clean transparent floating island header (`V5-L01` / `V5-L02` / `V5-L03`) so top 8px corners remain sharp
    Frame::new().inner_margin(Margin::symmetric(14, 5)).show(ui, |ui| {
        let w = ui.available_width();
        ui.allocate_ui_with_layout(Vec2::new(w, 27.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;

            let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
            paint_file_icon_for_path(ui.painter(), ic_r, path);

            ui.label(RichText::new(path).size(12.0).strong().monospace().color(palette.text));

            let badge_w = if model.format_badge.len() <= 2 {
                32.0
            } else if model.format_badge.len() == 3 {
                38.0
            } else {
                44.0
            };
            let (br, _) = ui.allocate_exact_size(Vec2::new(badge_w, 20.0), Sense::hover());
            paint_hairline_chip(
                ui.painter(),
                br,
                model.format_badge,
                ChipStyle { fg: palette.suite.text_sec, bg: palette.suite.chip, border: palette.suite.border, dot: None, mono: true, font_size: 9.5 },
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if toolbar_icon_btn(ui, Icon::Clock, false, palette.text_sec, tr("File History"), palette).clicked() {
                    action = Some(DiffPanelAction::LoadFileHistory(path.to_owned()));
                }
                if toolbar_icon_btn(ui, Icon::External, false, palette.text_sec, tr("Open"), palette).clicked() {
                    action = Some(DiffPanelAction::OpenExternal(path.to_owned()));
                }
                if !model.plain_text.is_empty() && toolbar_icon_btn(ui, Icon::Copy, false, palette.text_sec, tr("Copy Text"), palette).clicked() {
                    action = Some(DiffPanelAction::CopyToClipboard(model.plain_text.clone()));
                }
                if has_visual_diff || has_text_diff {
                    show_doc_mode_toggle(ui, &mut doc_state.mode, has_visual_diff, has_text_diff, palette);
                }
            });
        });
    });

    paint_hairline(ui, palette.suite.divider);
    action
}

fn show_doc_mode_toggle(ui: &mut Ui, mode: &mut DocViewMode, has_visual: bool, has_text: bool, palette: &LorePalette) {
    let mut modes: Vec<DocViewMode> = Vec::with_capacity(3);
    let mut labels: Vec<&str> = Vec::with_capacity(3);
    if has_visual {
        modes.push(DocViewMode::VisualDiff);
        labels.push(tr("Visual Diff"));
    }
    modes.push(DocViewMode::Preview);
    labels.push(tr("Preview"));
    if has_text {
        modes.push(DocViewMode::TextDiff);
        labels.push(tr("Text"));
    }
    let active_idx = modes.iter().position(|&m| m == *mode).unwrap_or(0);
    if let Some(next) = segmented_toggle(ui, "doc_mode_seg", &labels, active_idx, &palette.suite) {
        *mode = modes[next];
    }
}
