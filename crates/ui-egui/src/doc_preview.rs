//! LoreCraft document toolbar & thin adapter over shared [`craft_preview_ui`].
//!
//! Supports Word (`.docx`, `.doc`, `.rtf`), Markdown (`.md`), Excel (`.xlsx`, `.xls`, `.ods`),
//! PowerPoint (`.pptx`), and PDF (`.pdf`) with seamless `[Visual Diff | Preview | Text Diff]` switching.

use craft_preview_ui::{
    DiffPaneMeta, PreviewLabels, PreviewTheme, PreviewViewState, show_document_content, show_pptx_visual_diff, show_sheet_visual_diff,
    show_word_visual_diff_with_meta,
};
use egui::{Color32, CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use lorecraft_preview::{DocumentContent, DocumentKind, DocumentModel, format_bytes};

use crate::diff_panel::{DiffPanelAction, DiffPanelState, show_embedded_text_diff, toolbar_icon_btn};
use crate::i18n::{tr, tr_fmt};
use crate::icons::{Icon, paint_file_icon_for_path, paint_icon};
use crate::palette::LorePalette;
use crate::widgets::paint_badge_pill;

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

/// Converts LoreCraft's [`LorePalette`] into a shared [`PreviewTheme`] for `craft-preview-ui`.
#[must_use]
pub fn preview_theme_from_palette(palette: &LorePalette) -> PreviewTheme {
    let stage_bg = if palette.is_dark { palette.canvas_bg } else { Color32::from_rgb(0xF5, 0xF7, 0xFA) };
    PreviewTheme {
        is_dark: palette.is_dark,
        stage_bg,
        card_bg: palette.card_bg,
        sidebar_bg: palette.sidebar_bg,
        code_bg: palette.input_bg,
        hover_bg: palette.hover_bg,
        border: palette.border,
        divider: palette.divider,
        text: palette.text,
        text_sec: palette.text_sec,
        text_muted: palette.text_muted,
        accent: palette.accent,
        syn_kw: palette.syn_kw,
        syn_str: palette.syn_str,
        syn_num: palette.syn_num,
        syn_fn: palette.syn_fn,
        syn_type: palette.accent_text,
        syn_cmt: palette.syn_cmt,
        log_err: palette.del_fg,
        log_warn: palette.mod_fg,
        log_info: palette.ren_fg,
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
    let (badge_fg, badge_bg) = match model.kind {
        DocumentKind::Word => (palette.ren_fg, palette.ren_bg),
        DocumentKind::Markdown => (palette.accent_text, palette.accent_soft),
        DocumentKind::Spreadsheet => (palette.add_fg, palette.add_bg),
        DocumentKind::Presentation => (palette.conflict_fg, palette.conflict_bg),
        DocumentKind::Pdf => (palette.del_fg, palette.del_bg),
    };
    let stats_summary = doc_stats_summary(model);
    let has_visual_diff = model.word_visual_diff.is_some() || model.pptx_visual_diff.is_some() || model.sheet_visual_diff.is_some();
    let has_text_diff = model.text_diff.is_some();

    Frame::new().fill(palette.chrome_bg).inner_margin(Margin::symmetric(14, 7)).show(ui, |ui| {
        let w = ui.available_width();
        ui.allocate_ui_with_layout(Vec2::new(w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;

            let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            paint_file_icon_for_path(ui.painter(), ic_r, path);

            let badge_w = if model.format_badge.len() <= 2 {
                34.0
            } else if model.format_badge.len() == 3 {
                38.0
            } else {
                44.0
            };
            let (br, _) = ui.allocate_exact_size(Vec2::new(badge_w, 20.0), Sense::hover());
            paint_badge_pill(ui.painter(), br, model.format_badge, badge_fg, badge_bg, true);

            ui.label(RichText::new(path).size(12.5).strong().monospace().color(palette.text));
            ui.label(RichText::new(stats_summary).size(11.0).monospace().color(palette.text_muted));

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

    let (div_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(div_r, 0.0, palette.border);
    action
}

fn show_doc_mode_toggle(ui: &mut Ui, mode: &mut DocViewMode, has_visual: bool, has_text: bool, palette: &LorePalette) {
    let mut items: Vec<(DocViewMode, Icon, &str, &str)> = Vec::with_capacity(3);
    if has_visual {
        items.push((DocViewMode::VisualDiff, Icon::Columns2, tr("Visual Diff"), "doc_mode_vdiff"));
    }
    items.push((DocViewMode::Preview, Icon::BookOpen, tr("Preview"), "doc_mode_preview"));
    if has_text {
        items.push((DocViewMode::TextDiff, Icon::CodeXml, tr("Text Diff"), "doc_mode_tdiff"));
    }

    let cell_w = 28.0;
    let total_w = cell_w * items.len() as f32 + 4.0;
    let (seg_r, _) = ui.allocate_exact_size(Vec2::new(total_w, 28.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(seg_r, CornerRadius::same(7), palette.input_bg);
    p.rect_stroke(seg_r, CornerRadius::same(7), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);

    for (idx, (item_mode, icon, tip, id_salt)) in items.into_iter().enumerate() {
        let cell_r = Rect::from_min_size(Pos2::new(seg_r.min.x + 2.0 + idx as f32 * cell_w, seg_r.min.y + 2.0), Vec2::new(cell_w, 24.0));
        let mut resp = ui.interact(cell_r, ui.scope_id().with(id_salt), Sense::click());
        if resp.hovered() {
            resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        let active = *mode == item_mode;
        if active {
            p.rect_filled(cell_r, CornerRadius::same(5), palette.chrome_elev);
            p.rect_stroke(cell_r, CornerRadius::same(5), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
        } else if resp.hovered() {
            p.rect_filled(cell_r, CornerRadius::same(5), palette.hover_bg);
        }
        let fg = if active { palette.accent_text } else { palette.text_muted };
        paint_icon(p, Rect::from_center_size(cell_r.center(), Vec2::splat(14.0)), icon, fg);
        if resp.on_hover_text(tip).clicked() {
            *mode = item_mode;
        }
    }
}

fn doc_stats_summary(model: &DocumentModel) -> String {
    let sz = format_bytes(model.new_size.or(model.old_size).unwrap_or(0));
    match &model.content {
        DocumentContent::Word { word_count, table_count, .. } => {
            let w = word_count.to_string();
            let t = table_count.to_string();
            if *table_count > 0 {
                tr_fmt("{size} · {words} words · {tables} tables", &[("size", &sz), ("words", &w), ("tables", &t)])
            } else {
                tr_fmt("{size} · {words} words", &[("size", &sz), ("words", &w)])
            }
        }
        DocumentContent::Spreadsheet { sheets } => {
            let s = sheets.len().to_string();
            tr_fmt("{size} · {count} sheets", &[("size", &sz), ("count", &s)])
        }
        DocumentContent::Presentation { total_slides, .. } => {
            let s = total_slides.to_string();
            tr_fmt("{size} · {count} slides", &[("size", &sz), ("count", &s)])
        }
        DocumentContent::Pdf { page_count, .. } => {
            let p = page_count.to_string();
            tr_fmt("{size} · {count} pages", &[("size", &sz), ("count", &p)])
        }
    }
}
