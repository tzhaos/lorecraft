//! Main right-hand Diff & Inspector Workspace (v3 First-Principles Redesign):
//! - `V3-D01`/`V3-L01`: Full-height Text Split/Unified Diff with compact hunk nav & icon actions
//! - `V3-D02`/`V3-L02`: Full-width 4-Mode Image Visual Diff + 28px metrics strip + optional info drawer
//! - `V3-D03`/`V3-L03`: Lean Dataset Folder Header + unified filter pills + 4-col Thumbnail Wall
//! - `V3-D04`: Compact CSV Table Diff + lean 3-tile Binary Inspector
//! - `V3-D05`/`V3-L04`: Concise History Revision Inspector & clean optical snapshot preview
//! - `V3-D06`: Streamlined Merge Conflict Visual Resolver (`Keep Mine` vs `Use Theirs`)

use std::collections::{BTreeMap, HashMap};

use craft_preview_ui::{PreviewTheme, highlight_line_job};
use craft_shell_ui::{CRAFT_FOOTER_H, ChipStyle, IslandFooterSpec, paint_hairline, paint_hairline_chip, show_island_footer};
use craft_syntax::LineHighlighter;
use egui::{
    Color32, ColorImage, CornerRadius, CursorIcon, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, TextureOptions, Ui, Vec2,
};
use lorecraft_backend::{ChangeAction, ConflictResolution, FileHistoryEntry, RevisionDetail};
use lorecraft_engine::{ActiveSelection, LoreEngine};
use lorecraft_preview::{
    BinaryInspection, CellDiffKind, CsvDiffModel, FolderGroup, ImageDiffMode, ImageDiffModel, LineKind, PreviewPayload, RgbaBitmap, TextDiffModel,
    format_bytes, is_image_path, load_thumbnail_bitmap, parent_dir,
};

use crate::doc_preview::{DocPreviewState, preview_theme_from_palette, show_document_preview};
use crate::i18n::{tr, tr_fmt};
use crate::icons::{Icon, paint_file_icon_for_path, paint_folder_icon_for_name, paint_icon};
use crate::palette::LorePalette;
use crate::sidebar::format_timestamp_ms;
use crate::widgets::{accent_subtle_button, centered_row, modal_header, modal_scrim, paint_badge_pill, secondary_button};

/// Filter mode inside the Dataset Folder Thumbnail Wall (`D03`/`L03`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FolderFilter {
    #[default]
    All,
    Added,
    Modified,
    Deleted,
}

/// Mutable view controls for the right-hand diff/preview pane.
pub struct DiffPanelState {
    pub split_text_diff: bool,
    pub active_hunk: usize,
    pub scroll_to_hunk: Option<usize>,
    pub image_mode: ImageDiffMode,
    pub swipe_ratio: f32,
    pub onion_alpha: f32,
    pub csv_changed_only: bool,
    pub conflict_swipe_overlay: bool,
    pub folder_filter: FolderFilter,
    pub doc_preview: DocPreviewState,
    tex_cache_key: String,
    old_tex: Option<TextureHandle>,
    new_tex: Option<TextureHandle>,
    heat_tex: Option<TextureHandle>,
    folder_thumbs: HashMap<String, TextureHandle>,
}

impl Default for DiffPanelState {
    fn default() -> Self {
        Self {
            split_text_diff: true,
            active_hunk: 0,
            scroll_to_hunk: None,
            image_mode: ImageDiffMode::Swipe,
            swipe_ratio: 0.5,
            onion_alpha: 0.5,
            csv_changed_only: false,
            conflict_swipe_overlay: false,
            folder_filter: FolderFilter::All,
            doc_preview: DocPreviewState::default(),
            tex_cache_key: String::new(),
            old_tex: None,
            new_tex: None,
            heat_tex: None,
            folder_thumbs: HashMap::new(),
        }
    }
}

/// Actions emitted by the main right-hand inspector.
pub enum DiffPanelAction {
    ToggleSplitMode(bool),
    SelectFileFromFolder(String),
    StageFolderFiles(Vec<String>),
    UnstageFolderFiles(Vec<String>),
    ResetFolderFiles(Vec<String>),
    SelectHistoryFile { revision: String, file_path: String },
    RestoreHistoryFile { revision: String, file_path: String },
    RevertRevision(String),
    CherryPickRevision(String),
    OpenBranchModal,
    LoadFileHistory(String),
    OpenExternal(String),
    AcquireLock(String),
    ResolveConflict { path: String, resolution: ConflictResolution },
    AbortMerge,
    CopyToClipboard(String),
    ForceTextPreview(String),
}

/// Renders Island 2 of the `V5-L04` 3-Island History & DAG workbench:
/// `36px` header (`变更文件` + neutral count chip) + scrollable file list + embedded `26px` footer (`Rev #2 · e1bb3fa7`).
pub fn show_history_delta_island(
    ui: &mut Ui,
    detail: &RevisionDetail,
    revision: &str,
    selected_file: Option<&str>,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    let mut action = None;
    ui.spacing_mut().item_spacing.y = 0.0;
    let width = ui.available_width().max(180.0);

    // 36px transparent island header (`变更文件` + count chip) so top 8px island corners remain sharp
    Frame::new().inner_margin(Margin::symmetric(14, 0)).show(ui, |ui| {
        ui.set_min_height(35.0);
        ui.set_max_height(35.0);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(RichText::new(tr("Changed Files")).size(12.0).strong().color(palette.text));
            let cnt = detail.deltas.len().to_string();
            let (cr, _) = ui.allocate_exact_size(Vec2::new((cnt.len() as f32 * 7.0 + 14.0).max(24.0), 20.0), Sense::hover());
            paint_hairline_chip(
                ui.painter(),
                cr,
                &cnt,
                ChipStyle { fg: palette.text_sec, bg: palette.suite.chip, border: palette.border, dot: None, mono: true, font_size: 10.0 },
            );
        });
    });
    paint_hairline(ui, palette.divider);

    let list_h = (ui.available_height() - CRAFT_FOOTER_H).max(80.0);
    egui::ScrollArea::vertical().id_salt("rev_delta_island_list").min_scrolled_height(list_h).max_height(list_h).auto_shrink([false, false]).show(
        ui,
        |ui| {
            ui.set_min_height(list_h);
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add_space(6.0);
            for delta in &detail.deltas {
                let active = selected_file == Some(delta.path.as_str());
                let (row_r, mut resp) = ui.allocate_exact_size(Vec2::new(width, 42.0), Sense::click());
                if resp.hovered() {
                    resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                }
                let card_r = row_r.shrink2(Vec2::new(6.0, 1.0));
                let p = ui.painter();
                if active {
                    p.rect_filled(card_r, CornerRadius::same(6), palette.selected_bg);
                } else if resp.hovered() {
                    p.rect_filled(card_r, CornerRadius::same(6), palette.hover_bg);
                }

                let ic_r = Rect::from_min_size(Pos2::new(card_r.min.x + 10.0, card_r.center().y - 7.5), Vec2::splat(15.0));
                paint_file_icon_for_path(p, ic_r, &delta.path);

                let fname = delta.path.rsplit('/').next().unwrap_or(&delta.path);
                let name_clip =
                    Rect::from_min_size(Pos2::new(card_r.min.x + 32.0, card_r.min.y + 5.0), Vec2::new((card_r.width() - 62.0).max(60.0), 16.0));
                ui.painter_at(name_clip).text(
                    Pos2::new(name_clip.min.x, name_clip.center().y),
                    egui::Align2::LEFT_CENTER,
                    fname,
                    egui::FontId::monospace(11.5),
                    if active { palette.text } else { palette.text_sec },
                );
                p.text(
                    Pos2::new(card_r.min.x + 32.0, card_r.min.y + 23.0),
                    egui::Align2::LEFT_TOP,
                    format_bytes(delta.size),
                    egui::FontId::monospace(10.0),
                    palette.text_muted,
                );

                let (fg, _) = palette.action_colors(delta.action);
                p.text(
                    Pos2::new(card_r.max.x - 12.0, card_r.center().y),
                    egui::Align2::RIGHT_CENTER,
                    delta.action.badge(),
                    egui::FontId::monospace(10.5),
                    fg,
                );

                if resp.clicked() {
                    action = Some(DiffPanelAction::SelectHistoryFile { revision: revision.to_owned(), file_path: delta.path.clone() });
                }
            }
        },
    );

    let rev_lbl = format!("Rev #{} · {}", detail.summary.revision_number, detail.summary.short_hash());
    show_island_footer(ui, IslandFooterSpec { left: &rev_lbl, right: "", left_is_error: false, left_accent: None }, &palette.suite);
    action
}

/// Renders Island 3 of the `V5-L04` 3-Island History & DAG workbench:
/// `38px` snapshot header (`path` + `Rev #N` chip + `恢复此版本` CTA) + clean preview + embedded `26px` footer.
pub fn show_history_snapshot_island(
    ui: &mut Ui,
    engine: &LoreEngine,
    detail: &RevisionDetail,
    revision: &str,
    selected_file: Option<&str>,
    state: &mut DiffPanelState,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    let mut action = None;
    ui.spacing_mut().item_spacing.y = 0.0;

    if let Some(fp) = selected_file {
        Frame::new().inner_margin(Margin::symmetric(14, 5)).show(ui, |ui| {
            let w = ui.available_width();
            ui.allocate_ui_with_layout(Vec2::new(w, 27.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                paint_file_icon_for_path(ui.painter(), ic_r, fp);
                ui.label(RichText::new(fp).size(12.0).strong().monospace().color(palette.text));

                let rev_tag = format!("Rev #{}", detail.summary.revision_number);
                let (rr, _) = ui.allocate_exact_size(Vec2::new((rev_tag.len() as f32 * 7.0 + 14.0).max(52.0), 20.0), Sense::hover());
                paint_hairline_chip(
                    ui.painter(),
                    rr,
                    &rev_tag,
                    ChipStyle { fg: palette.text_sec, bg: palette.suite.chip, border: palette.border, dot: None, mono: true, font_size: 9.5 },
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_subtle_button(ui, tr("Restore Version"), Some(82.0), 24.0, palette).clicked() {
                        action = Some(DiffPanelAction::RestoreHistoryFile { revision: revision.to_owned(), file_path: fp.to_owned() });
                    }
                });
            });
        });
        paint_hairline(ui, palette.divider);
    }

    if selected_file.is_none() && matches!(engine.preview, PreviewPayload::Empty) {
        show_centered_empty_state(ui, tr("Select a file to inspect its snapshot."), palette);
    } else if let PreviewPayload::Image { path: img_path, model } = &engine.preview
        && model.old_image.is_none()
    {
        show_history_image_snapshot(ui, detail, img_path, model, state, palette);
    } else if let PreviewPayload::Document { path: doc_path, model, .. } = &engine.preview {
        // Render document snapshot directly without duplicating the header bar
        let theme = preview_theme_from_palette(palette);
        let labels = craft_preview_ui::PreviewLabels {
            empty_document: tr("Empty document"),
            empty_worksheet: tr("Empty worksheet"),
            truncated_document: tr("Preview truncated for long document"),
            truncated_rows_prefix: tr("Showing first 250 of"),
            slide_prefix: tr("Slide"),
            showing_pages_prefix: tr("Showing first"),
            ..craft_preview_ui::PreviewLabels::default()
        };
        craft_preview_ui::show_document_content(ui, doc_path, &model.content, &mut state.doc_preview.view, &theme, &labels);
    } else if let Some(a) = show_payload(ui, engine, &engine.preview, state, palette) {
        action = Some(a);
    }

    action
}

/// Renders the main workspace panel (History Revision Split Inspector when viewing a revision, else active preview payload).
pub fn show_diff_panel(ui: &mut Ui, engine: &LoreEngine, state: &mut DiffPanelState, palette: &LorePalette) -> Option<DiffPanelAction> {
    if let ActiveSelection::HistoryRevision { revision, file_path } = &engine.selection {
        if let Some(detail) = &engine.active_revision_detail {
            return show_history_revision_inspector(ui, engine, detail, revision, file_path.as_deref(), state, palette);
        }
        if matches!(engine.preview, PreviewPayload::Empty) {
            show_centered_empty_state(ui, tr("Select a revision to inspect."), palette);
            return None;
        }
    }

    show_payload(ui, engine, &engine.preview, state, palette)
}

fn show_centered_empty_state(ui: &mut Ui, message: &str, palette: &LorePalette) {
    ui.centered_and_justified(|ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(120.0);
            ui.label(RichText::new(message).size(14.5).strong().color(palette.text_sec));
        });
    });
}

fn show_history_revision_inspector(
    ui: &mut Ui,
    engine: &LoreEngine,
    detail: &RevisionDetail,
    revision: &str,
    selected_file: Option<&str>,
    state: &mut DiffPanelState,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut action = show_revision_header(ui, detail, revision, palette);

    // Lower 2-Column Split Body (`272px` Changed Files Pane + Right Read-Only Snapshot / Diff Preview, `D05` / `L04`)
    let total_h = ui.available_height().max(240.0);
    let total_w = ui.available_width();
    let delta_w = 272.0f32.min(total_w * 0.35);
    let preview_w = (total_w - delta_w).max(300.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        // Left Pane: Changed Files List (`sidebar_bg`, right 1px border)
        ui.allocate_ui_with_layout(Vec2::new(delta_w, total_h), egui::Layout::top_down(egui::Align::Min), |ui| {
            let pane_r = Rect::from_min_size(ui.cursor().min, Vec2::new(delta_w, total_h));
            ui.painter().rect_filled(pane_r, 0.0, palette.sidebar_bg);
            ui.painter().line_segment(
                [Pos2::new(pane_r.max.x - 0.5, pane_r.min.y), Pos2::new(pane_r.max.x - 0.5, pane_r.max.y)],
                Stroke::new(1.0, palette.border),
            );
            if let Some(a) = show_history_delta_pane(ui, detail, revision, selected_file, delta_w, palette) {
                action = Some(a);
            }
        });

        // Right Pane: Clean File Header (`path  W×H · size` | `Restore to Working Tree`) + Snapshot Preview
        ui.allocate_ui_with_layout(Vec2::new(preview_w, total_h), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if let Some(fp) = selected_file {
                let file_meta = if let PreviewPayload::Image { model, .. } = &engine.preview {
                    model
                        .new_image
                        .as_ref()
                        .or(model.old_image.as_ref())
                        .map(|b| format!("{}×{} · {}", b.orig_width, b.orig_height, format_bytes(b.byte_size)))
                } else {
                    detail.deltas.iter().find(|d| d.path == fp).map(|d| format_bytes(d.size))
                };

                Frame::new().fill(palette.chrome_bg).inner_margin(Margin::symmetric(14, 6)).show(ui, |ui| {
                    let w = ui.available_width();
                    ui.allocate_ui_with_layout(Vec2::new(w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        paint_file_icon_for_path(ui.painter(), ic_r, fp);
                        ui.label(RichText::new(fp).size(12.5).strong().monospace().color(palette.text));
                        if let Some(meta) = file_meta {
                            ui.label(RichText::new(meta).size(11.5).monospace().color(palette.text_muted));
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if toolbar_icon_btn(ui, Icon::RotateCcw, false, palette.accent_text, tr("Restore to Working Tree"), palette).clicked() {
                                action = Some(DiffPanelAction::RestoreHistoryFile { revision: revision.to_owned(), file_path: fp.to_owned() });
                            }
                        });
                    });
                });
                let (d_r, _) = ui.allocate_exact_size(Vec2::new(preview_w, 1.0), Sense::hover());
                ui.painter().rect_filled(d_r, 0.0, palette.border);
            }

            if selected_file.is_none() && matches!(engine.preview, PreviewPayload::Empty) {
                show_centered_empty_state(ui, tr("Select a file to inspect its snapshot."), palette);
            } else if let PreviewPayload::Image { path: img_path, model } = &engine.preview
                && model.old_image.is_none()
            {
                show_history_image_snapshot(ui, detail, img_path, model, state, palette);
            } else if let Some(a) = show_payload(ui, engine, &engine.preview, state, palette) {
                action = Some(a);
            }
        });
    });

    action
}

fn show_history_image_snapshot(
    ui: &mut Ui,
    detail: &RevisionDetail,
    path: &str,
    model: &ImageDiffModel,
    state: &mut DiffPanelState,
    palette: &LorePalette,
) {
    let cache_key = format!("hist:{}:{path}:{}", detail.summary.revision_number, model.new_image.as_ref().map_or(0, |b| b.byte_size));
    if state.tex_cache_key != cache_key {
        state.tex_cache_key = cache_key;
        state.new_tex = model.new_image.as_ref().map(|b| upload_bitmap(ui.ctx(), "hist_img", b));
        state.old_tex = None;
        state.heat_tex = None;
    }

    let bg = if palette.is_dark { palette.canvas_bg } else { Color32::from_rgb(0xF7, 0xF9, 0xFC) };
    Frame::new().fill(bg).inner_margin(Margin::symmetric(24, 20)).show(ui, |ui| {
        let avail = ui.available_size();
        ui.set_min_size(avail);
        let stage_w = avail.x.max(240.0);
        let stage_h = avail.y.max(240.0);
        let (img_card, _) = ui.allocate_exact_size(Vec2::new(stage_w, stage_h), Sense::hover());
        let p = ui.painter();
        p.rect_filled(img_card, CornerRadius::same(10), palette.optical_bg);
        p.rect_stroke(img_card, CornerRadius::same(10), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
        if let Some(tex) = &state.new_tex {
            let draw_r = fit_image_rect_tight(img_card, tex.size_vec2(), 18.0);
            p.image(tex.id(), draw_r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
    });
}

fn show_history_delta_pane(
    ui: &mut Ui,
    detail: &RevisionDetail,
    revision: &str,
    selected_file: Option<&str>,
    width: f32,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    let mut action = None;
    let (hdr_r, _) = ui.allocate_exact_size(Vec2::new(width - 1.0, 36.0), Sense::hover());
    let p = ui.painter();
    let count_str = detail.deltas.len().to_string();
    p.text(
        Pos2::new(hdr_r.min.x + 14.0, hdr_r.center().y),
        egui::Align2::LEFT_CENTER,
        tr_fmt("Changed Files ({count})", &[("count", &count_str)]),
        egui::FontId::proportional(12.0),
        palette.text_sec,
    );
    p.line_segment([Pos2::new(hdr_r.min.x, hdr_r.max.y - 0.5), Pos2::new(hdr_r.max.x, hdr_r.max.y - 0.5)], Stroke::new(1.0, palette.divider));

    egui::ScrollArea::vertical().id_salt("rev_delta_list").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.add_space(6.0);
        for delta in &detail.deltas {
            let active = selected_file == Some(delta.path.as_str());
            let (row_r, resp) = ui.allocate_exact_size(Vec2::new(width - 2.0, 38.0), Sense::click());
            let card_r = row_r.shrink2(Vec2::new(8.0, 1.0));
            let p = ui.painter();
            if active {
                p.rect_filled(card_r, CornerRadius::same(6), palette.selected_bg);
                p.rect_stroke(card_r, CornerRadius::same(6), Stroke::new(1.0, palette.selected_border), egui::StrokeKind::Inside);
            } else if resp.hovered() {
                p.rect_filled(card_r, CornerRadius::same(6), palette.hover_bg);
            }

            let fname = delta.path.rsplit('/').next().unwrap_or(&delta.path);
            let name_clip =
                Rect::from_min_size(Pos2::new(card_r.min.x + 10.0, card_r.min.y + 4.0), Vec2::new((card_r.width() - 42.0).max(60.0), 16.0));
            ui.painter_at(name_clip).text(
                Pos2::new(name_clip.min.x, name_clip.center().y),
                egui::Align2::LEFT_CENTER,
                fname,
                egui::FontId::monospace(11.5),
                palette.text,
            );
            p.text(
                Pos2::new(card_r.min.x + 10.0, card_r.min.y + 21.0),
                egui::Align2::LEFT_TOP,
                format_bytes(delta.size),
                egui::FontId::monospace(10.0),
                palette.text_muted,
            );

            let (fg, bg) = palette.action_colors(delta.action);
            let br = Rect::from_min_size(Pos2::new(card_r.max.x - 26.0, card_r.center().y - 9.0), Vec2::splat(18.0));
            p.rect_filled(br, CornerRadius::same(4), bg);
            p.text(br.center(), egui::Align2::CENTER_CENTER, delta.action.badge(), egui::FontId::monospace(10.5), fg);

            if resp.clicked() {
                action = Some(DiffPanelAction::SelectHistoryFile { revision: revision.to_owned(), file_path: delta.path.clone() });
            }
        }
    });

    action
}

fn show_payload(
    ui: &mut Ui,
    engine: &LoreEngine,
    payload: &PreviewPayload,
    state: &mut DiffPanelState,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    match payload {
        PreviewPayload::Empty => {
            show_centered_empty_state(ui, tr("Select a file or folder from the sidebar to inspect."), palette);
            None
        }
        PreviewPayload::Error { path, message } => {
            Frame::new().inner_margin(Margin::same(24)).show(ui, |ui| {
                ui.label(RichText::new(format!("Unable to preview `{path}`")).size(14.0).strong().color(palette.del_fg));
                ui.add_space(6.0);
                ui.label(RichText::new(message).size(12.5).color(palette.text_sec));
            });
            None
        }
        PreviewPayload::Text { path, model } => show_text_diff(ui, engine, path, model, state, palette),
        PreviewPayload::Image { path, model } => show_image_diff(ui, engine, path, model, state, palette),
        PreviewPayload::Csv { path, model } => show_csv_diff(ui, path, model, state, palette),
        PreviewPayload::Document { path, model, .. } => show_document_preview(ui, path, model, state, palette),
        PreviewPayload::Binary(info) => show_binary_inspector(ui, engine, info, palette),
        PreviewPayload::Folder { group, thumbnails } => show_folder_gallery(ui, group, thumbnails, state, palette),
        PreviewPayload::Conflict { path, mine_label, theirs_label, inner } => {
            show_conflict_workspace(ui, engine, &ConflictView { path, mine_label, theirs_label, inner }, state, palette)
        }
    }
}

struct ConflictView<'a> {
    path: &'a str,
    mine_label: &'a str,
    theirs_label: &'a str,
    inner: &'a PreviewPayload,
}

/// Renders the `D06` Merge Conflict Visual Adjudicator (`Mine` vs `Theirs` dual cards + Swipe toggle + Abort).
fn show_conflict_workspace(
    ui: &mut Ui,
    engine: &LoreEngine,
    view: &ConflictView<'_>,
    state: &mut DiffPanelState,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut action = show_conflict_banner(ui, engine, view.path, state, palette);

    if let PreviewPayload::Image { model, .. } = view.inner
        && !state.conflict_swipe_overlay
    {
        if let Some(a) = show_conflict_image_cards(ui, view, model, state, palette) {
            action = Some(a);
        }
    } else if let Some(a) = show_payload(ui, engine, view.inner, state, palette) {
        action = Some(a);
    }

    action
}

fn show_conflict_banner(ui: &mut Ui, engine: &LoreEngine, path: &str, state: &mut DiffPanelState, palette: &LorePalette) -> Option<DiffPanelAction> {
    let mut action = None;
    let conflicts = engine.unresolved_conflict_count().max(1);
    let conflicts_str = conflicts.to_string();
    let banner_lbl = if conflicts == 1 {
        tr_fmt("{count} unresolved conflict", &[("count", &conflicts_str)])
    } else {
        tr_fmt("{count} unresolved conflicts", &[("count", &conflicts_str)])
    };
    Frame::new().fill(palette.conflict_bg).inner_margin(Margin::symmetric(16, 6)).show(ui, |ui| {
        let w = ui.available_width();
        ui.allocate_ui_with_layout(Vec2::new(w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
            paint_icon(ui.painter(), ic_r, Icon::Alert, palette.conflict_fg);
            ui.label(RichText::new(banner_lbl).size(12.5).strong().color(palette.conflict_fg));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if toolbar_pill_btn(ui, tr("Mark Resolved"), None, palette.text, palette).clicked() {
                    action = Some(DiffPanelAction::ResolveConflict { path: path.to_owned(), resolution: ConflictResolution::WorkingCopy });
                }
                let g = ui.painter().layout_no_wrap(tr("Abort Merge").to_owned(), egui::FontId::proportional(11.5), palette.del_fg);
                let (ar, a_resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 20.0, 28.0), Sense::click());
                ui.painter().rect_filled(ar, CornerRadius::same(7), if a_resp.hovered() { palette.hover_bg } else { palette.chrome_elev });
                ui.painter().rect_stroke(ar, CornerRadius::same(7), Stroke::new(1.0, palette.conflict_border), egui::StrokeKind::Inside);
                ui.painter().galley(Pos2::new(ar.center().x - g.size().x * 0.5, ar.center().y - g.size().y * 0.5), g, palette.del_fg);
                if a_resp.clicked() {
                    action = Some(DiffPanelAction::AbortMerge);
                }
                if state.conflict_swipe_overlay && toolbar_pill_btn(ui, tr("Side-by-Side"), None, palette.accent_text, palette).clicked() {
                    state.conflict_swipe_overlay = false;
                }
            });
        });
    });
    let (div_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(div_r, 0.0, palette.conflict_border);
    action
}

struct ConflictSideSpec<'a> {
    badge: &'a str,
    branch_label: &'a str,
    is_mine: bool,
    tex: Option<&'a TextureHandle>,
    bitmap: Option<&'a RgbaBitmap>,
    cta_label: &'a str,
}

fn paint_conflict_side_card(ui: &mut Ui, w: f32, h: f32, spec: &ConflictSideSpec<'_>, palette: &LorePalette) -> bool {
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(10), palette.card_bg);
    p.rect_stroke(r, CornerRadius::same(10), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);

    // Card header (`h = 42px`): [MINE/THEIRS] branch · hash  ...  W×H · size
    let hdr = Rect::from_min_size(r.min, Vec2::new(w, 42.0));
    let (b_fill, b_stroke, b_fg) = if spec.is_mine {
        (palette.accent_soft, palette.accent_border, palette.accent_text)
    } else {
        (palette.conflict_bg, palette.conflict_border, palette.conflict_fg)
    };
    let bg_g = p.layout_no_wrap(spec.badge.to_owned(), egui::FontId::monospace(10.5), b_fg);
    let badge_r = Rect::from_min_size(Pos2::new(hdr.min.x + 14.0, hdr.center().y - 11.0), Vec2::new(bg_g.size().x + 16.0, 22.0));
    p.rect_filled(badge_r, CornerRadius::same(5), b_fill);
    p.rect_stroke(badge_r, CornerRadius::same(5), Stroke::new(1.0, b_stroke), egui::StrokeKind::Inside);
    p.galley(Pos2::new(badge_r.center().x - bg_g.size().x * 0.5, badge_r.center().y - bg_g.size().y * 0.5), bg_g, b_fg);

    let dims_str = spec.bitmap.map_or_else(String::new, |b| format!("{}×{} · {}", b.orig_width, b.orig_height, format_bytes(b.byte_size)));
    let dims_g = p.layout_no_wrap(dims_str, egui::FontId::monospace(11.0), palette.text_muted);
    let dims_w = dims_g.size().x;
    p.galley(Pos2::new(hdr.max.x - 14.0 - dims_w, hdr.center().y - dims_g.size().y * 0.5), dims_g, palette.text_muted);

    let lbl_clip =
        Rect::from_min_max(Pos2::new(badge_r.max.x + 10.0, hdr.min.y), Pos2::new((hdr.max.x - 24.0 - dims_w).max(badge_r.max.x + 20.0), hdr.max.y));
    ui.painter_at(lbl_clip).text(
        Pos2::new(lbl_clip.min.x, lbl_clip.center().y),
        egui::Align2::LEFT_CENTER,
        spec.branch_label,
        egui::FontId::monospace(11.5),
        palette.text,
    );

    // Dark optical image frame filling center of card
    let img_h = (h - 112.0).max(160.0);
    let img_r = Rect::from_min_size(Pos2::new(r.min.x + 14.0, r.min.y + 46.0), Vec2::new(w - 28.0, img_h));
    p.rect_filled(img_r, CornerRadius::same(8), palette.optical_bg);
    p.rect_stroke(img_r, CornerRadius::same(8), Stroke::new(1.0, palette.divider), egui::StrokeKind::Inside);
    if let Some(t) = spec.tex {
        let draw_r = fit_image_rect_tight(img_r, t.size_vec2(), 10.0);
        p.image(t.id(), draw_r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    }

    // Bottom full-width decision CTA button (`h = 38px`)
    let btn_r = Rect::from_min_size(Pos2::new(r.min.x + 14.0, r.max.y - 52.0), Vec2::new(w - 28.0, 38.0));
    let btn_resp = ui.interact(btn_r, ui.scope_id().with(("conflict_btn", spec.is_mine)), Sense::click());
    let p = ui.painter();
    let (cta_bg, cta_stroke, cta_fg) = if spec.is_mine {
        (palette.accent, palette.accent, palette.on_accent)
    } else {
        (if btn_resp.hovered() { palette.hover_bg } else { palette.chrome_elev }, palette.border, palette.text)
    };
    p.rect_filled(btn_r, CornerRadius::same(8), cta_bg);
    p.rect_stroke(btn_r, CornerRadius::same(8), Stroke::new(1.0, cta_stroke), egui::StrokeKind::Inside);
    p.text(btn_r.center(), egui::Align2::CENTER_CENTER, spec.cta_label, egui::FontId::proportional(12.5), cta_fg);

    btn_resp.clicked()
}

fn show_conflict_image_cards(
    ui: &mut Ui,
    view: &ConflictView<'_>,
    model: &ImageDiffModel,
    state: &mut DiffPanelState,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    let path = view.path;
    let mine_label = view.mine_label;
    let theirs_label = view.theirs_label;
    let mut action = None;
    let cache_key =
        format!("conf:{path}:{}:{}", model.old_image.as_ref().map_or(0, |b| b.byte_size), model.new_image.as_ref().map_or(0, |b| b.byte_size));
    if state.tex_cache_key != cache_key {
        state.tex_cache_key = cache_key;
        state.old_tex = model.old_image.as_ref().map(|b| upload_bitmap(ui.ctx(), "conf_mine", b));
        state.new_tex = model.new_image.as_ref().map(|b| upload_bitmap(ui.ctx(), "conf_theirs", b));
        state.heat_tex = model.heatmap.as_ref().map(|b| upload_bitmap(ui.ctx(), "conf_heat", b));
    }

    Frame::new().fill(palette.canvas_bg).inner_margin(Margin::symmetric(18, 12)).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        ui.spacing_mut().item_spacing.y = 12.0;

        // Clean single-line file header row: icon + path + single PSNR/SSIM | Swipe Compare + Open
        let hdr_w = ui.available_width();
        ui.allocate_ui_with_layout(Vec2::new(hdr_w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
            paint_icon(ui.painter(), ic_r, Icon::FileImg, palette.conflict_fg);
            ui.label(RichText::new(path).size(13.0).strong().monospace().color(palette.text));
            if let Some(m) = model.metrics {
                let psnr = m.psnr_db.map_or_else(|| "inf dB".to_owned(), |db| format!("{db:.2} dB"));
                ui.label(RichText::new(format!("PSNR {psnr} · SSIM {:.3}", m.ssim)).size(11.5).monospace().color(palette.text_muted));
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if toolbar_pill_btn(ui, tr("Open"), Some((Icon::External, palette.text_sec)), palette.text, palette).clicked() {
                    action = Some(DiffPanelAction::OpenExternal(path.to_owned()));
                }
                if toolbar_pill_btn(ui, tr("Swipe Compare"), Some((Icon::Layers, palette.text_sec)), palette.text, palette).clicked() {
                    state.conflict_swipe_overlay = true;
                    state.image_mode = ImageDiffMode::Swipe;
                }
            });
        });

        let gap = 16.0;
        let avail = ui.available_size();
        let card_w = ((avail.x - gap) * 0.5).max(260.0);
        let card_h = avail.y.max(320.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let mine_spec = ConflictSideSpec {
                badge: tr("MINE"),
                branch_label: mine_label,
                is_mine: true,
                tex: state.old_tex.as_ref(),
                bitmap: model.old_image.as_ref(),
                cta_label: tr("Keep Mine"),
            };
            if paint_conflict_side_card(ui, card_w, card_h, &mine_spec, palette) {
                action = Some(DiffPanelAction::ResolveConflict { path: path.to_owned(), resolution: ConflictResolution::Mine });
            }

            let theirs_spec = ConflictSideSpec {
                badge: tr("THEIRS"),
                branch_label: theirs_label,
                is_mine: false,
                tex: state.new_tex.as_ref(),
                bitmap: model.new_image.as_ref(),
                cta_label: tr("Use Theirs"),
            };
            if paint_conflict_side_card(ui, card_w, card_h, &theirs_spec, palette) {
                action = Some(DiffPanelAction::ResolveConflict { path: path.to_owned(), resolution: ConflictResolution::Theirs });
            }
        });
    });

    action
}

fn show_revision_header(ui: &mut Ui, detail: &RevisionDetail, revision: &str, palette: &LorePalette) -> Option<DiffPanelAction> {
    let mut action = None;
    let rev = &detail.summary;

    Frame::new().fill(palette.card_bg).inner_margin(Margin::symmetric(18, 12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 7.0;

        // Row 1: `#N` Badge + truncated Commit Summary on left | Lucide `New Branch`, `Revert`, `Cherry-pick` on right
        let w = ui.available_width();
        ui.allocate_ui_with_layout(Vec2::new(w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let num_txt = format!("#{}", rev.revision_number);
            let g = ui.painter().layout_no_wrap(num_txt, egui::FontId::monospace(12.0), palette.text);
            let badge_w = (g.size().x + 14.0).max(32.0);
            let (br, _) = ui.allocate_exact_size(Vec2::new(badge_w, 22.0), Sense::hover());
            ui.painter().rect_filled(br, CornerRadius::same(5), palette.chrome_elev);
            ui.painter().rect_stroke(br, CornerRadius::same(5), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
            ui.painter().galley(Pos2::new(br.center().x - g.size().x * 0.5, br.center().y - g.size().y * 0.5), g, palette.text);

            let right_btns_w = 28.0 * 3.0 + 6.0 * 2.0 + 12.0;
            let summary_w = (w - badge_w - right_btns_w - 16.0).max(80.0);
            ui.allocate_ui_with_layout(Vec2::new(summary_w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(rev.summary_line()).size(14.0).strong().color(palette.text)).truncate());
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if toolbar_icon_btn(ui, Icon::GitMerge, false, palette.text_sec, tr("Cherry-pick"), palette).clicked() {
                    action = Some(DiffPanelAction::CherryPickRevision(revision.to_owned()));
                }
                if toolbar_icon_btn(ui, Icon::RotateCcw, false, palette.text_sec, tr("Revert"), palette).clicked() {
                    action = Some(DiffPanelAction::RevertRevision(revision.to_owned()));
                }
                if toolbar_icon_btn(ui, Icon::Branch, false, palette.text_sec, tr("New Branch"), palette).clicked() {
                    action = Some(DiffPanelAction::OpenBranchModal);
                }
            });
        });

        // Row 2: `<short_hash> · <author> · <timestamp>` + inline Lore KV metadata chips
        let short_h = rev.short_hash();
        let ts = rev.timestamp_ms.map(format_timestamp_ms).unwrap_or_default();
        let meta_line = if ts.is_empty() { format!("{short_h}  ·  {}", rev.author) } else { format!("{short_h}  ·  {}  ·  {ts}", rev.author) };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
            ui.label(RichText::new(meta_line).size(11.5).monospace().color(palette.text_muted));
            for (k, v) in &rev.custom_metadata {
                Frame::new()
                    .fill(palette.meta_bg)
                    .stroke(Stroke::new(1.0, palette.meta_border))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(Margin::symmetric(7, 1))
                    .show(ui, |ui| {
                        ui.label(RichText::new(format!("{k}: {v}")).size(10.5).monospace().color(palette.meta_fg));
                    });
            }
        });

        // Optional extra commit message body lines
        let body: String = rev.message.lines().skip(1).map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
        if !body.is_empty() {
            ui.label(RichText::new(body).size(11.5).color(palette.text_sec));
        }
    });

    let (div_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(div_r, 0.0, palette.border);

    action
}

fn toolbar_pill_btn(ui: &mut Ui, label: &str, icon: Option<(Icon, Color32)>, fg: Color32, palette: &LorePalette) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), egui::FontId::proportional(11.5), fg);
    let icon_pad = if icon.is_some() { 18.0 } else { 0.0 };
    let w = (galley.size().x + icon_pad + 20.0).ceil();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
    let p = ui.painter();
    let fill = if resp.hovered() { palette.hover_bg } else { palette.chrome_elev };
    p.rect_filled(rect, CornerRadius::same(7), fill);
    p.rect_stroke(rect, CornerRadius::same(7), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
    let mut tx = rect.min.x + 10.0;
    if let Some((ic, col)) = icon {
        paint_icon(p, Rect::from_min_size(Pos2::new(tx, rect.center().y - 6.5), Vec2::splat(13.0)), ic, col);
        tx += 18.0;
    }
    p.galley(Pos2::new(tx, rect.center().y - galley.size().y * 0.5), galley, fg);
    resp
}

pub(crate) fn toolbar_icon_btn(ui: &mut Ui, icon: Icon, active: bool, fg: Color32, tooltip: &str, palette: &LorePalette) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    if resp.hovered() {
        resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    let p = ui.painter();
    if active {
        p.rect_filled(rect, CornerRadius::same(6), palette.selected_bg);
        p.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, palette.selected_border), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(6), palette.hover_bg);
        p.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
    }
    paint_icon(p, Rect::from_center_size(rect.center(), Vec2::splat(15.0)), icon, if active { palette.accent_text } else { fg });
    resp.on_hover_text(tooltip)
}

fn show_text_diff_toolbar(
    ui: &mut Ui,
    path: &str,
    model: &TextDiffModel,
    state: &mut DiffPanelState,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    let mut action = None;
    let hunk_count = model.hunk_starts.len();

    Frame::new().inner_margin(Margin::symmetric(14, 7)).show(ui, |ui| {
        let w = ui.available_width();
        ui.allocate_ui_with_layout(Vec2::new(w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            paint_file_icon_for_path(ui.painter(), ic_r, path);
            ui.label(RichText::new(path).size(13.0).strong().monospace().color(palette.text));
            ui.label(RichText::new(format!("+{}", model.added_lines)).size(11.5).strong().monospace().color(palette.add_fg));
            ui.label(RichText::new(format!("-{}", model.deleted_lines)).size(11.5).strong().monospace().color(palette.del_fg));
            if model.truncated {
                let (tr_r, _) = ui.allocate_exact_size(Vec2::new(50.0, 19.0), Sense::hover());
                paint_badge_pill(ui.painter(), tr_r, "256 KB", palette.mod_fg, palette.mod_bg, true);
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if toolbar_icon_btn(ui, Icon::Clock, false, palette.text_sec, tr("File History"), palette).clicked() {
                    action = Some(DiffPanelAction::LoadFileHistory(path.to_owned()));
                }
                if toolbar_icon_btn(ui, Icon::External, false, palette.text_sec, tr("Open in TextCraft"), palette).clicked() {
                    action = Some(DiffPanelAction::OpenExternal(path.to_owned()));
                }
                if toolbar_icon_btn(ui, Icon::Copy, false, palette.text_sec, tr("Copy"), palette).clicked() {
                    let copied: String =
                        model.unified.iter().filter(|r| r.kind != LineKind::Deleted).map(|r| r.text.as_str()).collect::<Vec<_>>().join("\n");
                    action = Some(DiffPanelAction::CopyToClipboard(copied));
                }
                if hunk_count > 0 {
                    // Compact `< 1 / N >` hunk navigation pill with Lucide chevrons
                    let lbl = format!("{} / {hunk_count}", state.active_hunk + 1);
                    let galley = ui.painter().layout_no_wrap(lbl, egui::FontId::monospace(11.0), palette.text_sec);
                    let pill_w = (galley.size().x + 42.0).max(74.0);
                    let (d_rect, _) = ui.allocate_exact_size(Vec2::new(pill_w, 28.0), Sense::hover());
                    let prev_r = Rect::from_min_size(d_rect.min, Vec2::new(22.0, 28.0));
                    let next_r = Rect::from_min_size(Pos2::new(d_rect.max.x - 22.0, d_rect.min.y), Vec2::new(22.0, 28.0));
                    let mid_r = Rect::from_min_max(Pos2::new(prev_r.max.x, d_rect.min.y), Pos2::new(next_r.min.x, d_rect.max.y));

                    let prev_resp = ui.interact(prev_r, ui.scope_id().with("hunk_prev"), Sense::click()).on_hover_text("Previous diff hunk");
                    let next_resp = ui.interact(next_r, ui.scope_id().with("hunk_next"), Sense::click()).on_hover_text("Next diff hunk");
                    let mid_resp = ui.interact(mid_r, ui.scope_id().with("hunk_mid"), Sense::click()).on_hover_text("Jump to next diff hunk");

                    let p = ui.painter();
                    p.rect_filled(d_rect, CornerRadius::same(7), palette.chrome_elev);
                    if prev_resp.hovered() {
                        p.rect_filled(prev_r, CornerRadius { nw: 7, ne: 0, sw: 7, se: 0 }, palette.hover_bg);
                    }
                    if next_resp.hovered() {
                        p.rect_filled(next_r, CornerRadius { nw: 0, ne: 7, sw: 0, se: 7 }, palette.hover_bg);
                    }
                    p.rect_stroke(d_rect, CornerRadius::same(7), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);

                    paint_icon(p, Rect::from_center_size(prev_r.center(), Vec2::splat(13.0)), Icon::ChevronLeft, palette.text_sec);
                    paint_icon(p, Rect::from_center_size(next_r.center(), Vec2::splat(13.0)), Icon::ChevronRight, palette.text_sec);

                    p.galley(
                        Pos2::new(d_rect.center().x - galley.size().x * 0.5, d_rect.center().y - galley.size().y * 0.5),
                        galley,
                        palette.text_sec,
                    );

                    if prev_resp.clicked() {
                        state.active_hunk = if state.active_hunk == 0 { hunk_count - 1 } else { state.active_hunk - 1 };
                        state.scroll_to_hunk = model.hunk_starts.get(state.active_hunk).copied();
                    } else if next_resp.clicked() || mid_resp.clicked() {
                        state.active_hunk = (state.active_hunk + 1) % hunk_count;
                        state.scroll_to_hunk = model.hunk_starts.get(state.active_hunk).copied();
                    }
                }

                // Compact Lucide 2-icon segmented [Split | Unified] track
                let cell_w = 28.0;
                let (seg_r, _) = ui.allocate_exact_size(Vec2::new(cell_w * 2.0 + 4.0, 28.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(seg_r, CornerRadius::same(7), palette.input_bg);
                p.rect_stroke(seg_r, CornerRadius::same(7), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);

                let left_r = Rect::from_min_size(Pos2::new(seg_r.min.x + 2.0, seg_r.min.y + 2.0), Vec2::new(cell_w, 24.0));
                let right_r = Rect::from_min_size(Pos2::new(left_r.max.x, seg_r.min.y + 2.0), Vec2::new(cell_w, 24.0));
                let mut left_resp = ui.interact(left_r, ui.scope_id().with("seg_split"), Sense::click());
                let mut right_resp = ui.interact(right_r, ui.scope_id().with("seg_unified"), Sense::click());
                if left_resp.hovered() {
                    left_resp = left_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                }
                if right_resp.hovered() {
                    right_resp = right_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                }

                let active_r = if state.split_text_diff { left_r } else { right_r };
                p.rect_filled(active_r, CornerRadius::same(5), palette.chrome_elev);
                p.rect_stroke(active_r, CornerRadius::same(5), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
                if state.split_text_diff && right_resp.hovered() {
                    p.rect_filled(right_r, CornerRadius::same(5), palette.hover_bg);
                } else if !state.split_text_diff && left_resp.hovered() {
                    p.rect_filled(left_r, CornerRadius::same(5), palette.hover_bg);
                }
                let split_fg = if state.split_text_diff { palette.accent_text } else { palette.text_muted };
                let unified_fg = if !state.split_text_diff { palette.accent_text } else { palette.text_muted };
                paint_icon(p, Rect::from_center_size(left_r.center(), Vec2::splat(14.0)), Icon::Columns2, split_fg);
                paint_icon(p, Rect::from_center_size(right_r.center(), Vec2::splat(14.0)), Icon::AlignJustify, unified_fg);
                if left_resp.on_hover_text(tr("Split")).clicked() && !state.split_text_diff {
                    state.split_text_diff = true;
                    action = Some(DiffPanelAction::ToggleSplitMode(true));
                }
                if right_resp.on_hover_text(tr("Unified")).clicked() && state.split_text_diff {
                    state.split_text_diff = false;
                    action = Some(DiffPanelAction::ToggleSplitMode(false));
                }
            });
        });
    });

    // Crisp 1px horizontal divider
    let (div_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(div_r, 0.0, palette.border);

    action
}

fn show_text_diff(
    ui: &mut Ui,
    engine: &LoreEngine,
    path: &str,
    model: &TextDiffModel,
    state: &mut DiffPanelState,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    let hunk_count = model.hunk_starts.len();
    if state.active_hunk >= hunk_count {
        state.active_hunk = 0;
    }

    ui.spacing_mut().item_spacing.y = 0.0;
    let action = show_text_diff_toolbar(ui, path, model, state, palette);

    if state.split_text_diff {
        let short_h: String = engine.head.revision.chars().take(8).collect();
        let left_lbl =
            if short_h.is_empty() { format!("#{}", engine.head.revision_number) } else { format!("#{} · {short_h}", engine.head.revision_number) };
        let right_lbl = tr("Working Tree");

        let (sub_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(sub_r, 0.0, palette.sidebar_bg);
        let mid_x = sub_r.center().x;
        p.line_segment([Pos2::new(mid_x, sub_r.min.y), Pos2::new(mid_x, sub_r.max.y)], Stroke::new(1.0, palette.border));
        p.line_segment([Pos2::new(sub_r.min.x, sub_r.max.y - 0.5), Pos2::new(sub_r.max.x, sub_r.max.y - 0.5)], Stroke::new(1.0, palette.divider));
        p.text(
            Pos2::new(sub_r.min.x + 14.0, sub_r.center().y),
            egui::Align2::LEFT_CENTER,
            left_lbl,
            egui::FontId::monospace(11.5),
            palette.text_muted,
        );
        p.text(Pos2::new(mid_x + 14.0, sub_r.center().y), egui::Align2::LEFT_CENTER, right_lbl, egui::FontId::monospace(11.5), palette.accent_text);
    }

    let scroll_target = state.scroll_to_hunk.take();
    let body_h = ui.available_height().max(160.0);

    let full_w = ui.available_width();
    let body_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(full_w, body_h));
    if state.split_text_diff {
        let half_w = (full_w * 0.5).floor();
        let bp = ui.painter();
        bp.rect_filled(Rect::from_min_size(body_rect.min, Vec2::new(48.0, body_h)), 0.0, palette.sidebar_bg);
        bp.rect_filled(Rect::from_min_size(Pos2::new(body_rect.min.x + half_w, body_rect.min.y), Vec2::new(48.0, body_h)), 0.0, palette.sidebar_bg);
        bp.line_segment(
            [Pos2::new(body_rect.min.x + half_w, body_rect.min.y), Pos2::new(body_rect.min.x + half_w, body_rect.max.y)],
            Stroke::new(1.0, palette.border),
        );
    }

    let is_empty = if state.split_text_diff { model.side_by_side.is_empty() } else { model.unified.is_empty() };
    if is_empty {
        let msg =
            if model.added_lines == 0 && model.deleted_lines == 0 { tr("File has no textual line changes.") } else { tr("No text diff available.") };
        show_centered_empty_state(ui, msg, palette);
        return action;
    }

    let preview_theme = preview_theme_from_palette(palette);
    egui::ScrollArea::both().id_salt("text_diff_scroll").max_height(body_h).auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(6.0);
        if state.split_text_diff {
            let half_w = (full_w * 0.5).floor().max(260.0);
            let mut left_hl = LineHighlighter::new(&model.language);
            let mut right_hl = LineHighlighter::new(&model.language);
            for (idx, row) in model.side_by_side.iter().enumerate() {
                let resp = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    paint_diff_cell(
                        ui,
                        &DiffCellSpec {
                            width: half_w,
                            line_no: row.left_line,
                            prefix: None,
                            text: &row.left_text,
                            kind: row.left_kind,
                            left_border: false,
                        },
                        &mut left_hl,
                        &preview_theme,
                        palette,
                    );
                    paint_diff_cell(
                        ui,
                        &DiffCellSpec {
                            width: full_w - half_w,
                            line_no: row.right_line,
                            prefix: None,
                            text: &row.right_text,
                            kind: row.right_kind,
                            left_border: true,
                        },
                        &mut right_hl,
                        &preview_theme,
                        palette,
                    );
                });
                if scroll_target == Some(idx) {
                    resp.response.scroll_to_me(Some(egui::Align::Center));
                }
            }
        } else {
            let w = full_w.max(480.0);
            let mut hl = LineHighlighter::new(&model.language);
            for row in &model.unified {
                let prefix = match row.kind {
                    LineKind::Added => Some("+"),
                    LineKind::Deleted => Some("-"),
                    LineKind::Unchanged | LineKind::Empty => None,
                };
                paint_diff_cell(
                    ui,
                    &DiffCellSpec { width: w, line_no: row.new_line.or(row.old_line), prefix, text: &row.text, kind: row.kind, left_border: false },
                    &mut hl,
                    &preview_theme,
                    palette,
                );
            }
        }
    });

    action
}

struct DiffCellSpec<'a> {
    width: f32,
    line_no: Option<usize>,
    prefix: Option<&'a str>,
    text: &'a str,
    kind: LineKind,
    left_border: bool,
}

fn paint_diff_cell(ui: &mut Ui, spec: &DiffCellSpec<'_>, highlighter: &mut LineHighlighter, theme: &PreviewTheme, palette: &LorePalette) {
    let (bg, bar_col, num_col) = match spec.kind {
        LineKind::Added => (palette.add_bg, Some(palette.add_fg), palette.add_fg),
        LineKind::Deleted => (palette.del_bg, Some(palette.del_fg), palette.del_fg),
        LineKind::Unchanged => (Color32::TRANSPARENT, None, palette.text_muted),
        LineKind::Empty => (palette.sidebar_bg, None, palette.text_muted),
    };

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(spec.width, 25.0), Sense::click());
    if !spec.text.is_empty() {
        resp.context_menu(|ui| {
            if ui.button(tr("Copy Line")).clicked() {
                ui.ctx().copy_text(spec.text.to_owned());
                ui.close();
            }
        });
    }
    let painter = ui.painter_at(rect);
    let gutter_rect = Rect::from_min_size(rect.min, Vec2::new(48.0, rect.height()));
    painter.rect_filled(gutter_rect, 0.0, palette.sidebar_bg);
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, 0.0, bg);
    }
    if spec.left_border {
        painter.line_segment([rect.min, Pos2::new(rect.min.x, rect.max.y)], Stroke::new(1.0, palette.border));
    }
    if let Some(bar) = bar_col {
        painter.rect_filled(Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())), 0.0, bar);
    }
    if let Some(n) = spec.line_no {
        painter.text(
            Pos2::new(rect.min.x + 39.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            n.to_string(),
            egui::FontId::monospace(11.5),
            num_col,
        );
    }
    if let Some(prefix) = spec.prefix {
        painter.text(Pos2::new(rect.min.x + 51.0, rect.center().y), egui::Align2::LEFT_CENTER, prefix, egui::FontId::monospace(12.0), num_col);
    }
    if spec.kind != LineKind::Empty && !spec.text.is_empty() {
        let code_x = if spec.prefix.is_some() { rect.min.x + 62.0 } else { rect.min.x + 56.0 };
        let job = highlight_line_job(spec.text, highlighter, 12.0, theme);
        let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
        painter.galley(Pos2::new(code_x, rect.center().y - galley.size().y * 0.5), galley, palette.text);
    }
}

/// Renders an embedded split/unified text diff body without a standalone file toolbar (used by document text-diff toggle).
pub(crate) fn show_embedded_text_diff(ui: &mut Ui, model: &TextDiffModel, split: bool, palette: &LorePalette) {
    let body_h = ui.available_height().max(160.0);
    let full_w = ui.available_width();
    let preview_theme = preview_theme_from_palette(palette);
    egui::ScrollArea::both().id_salt("doc_text_diff_scroll").max_height(body_h).auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(4.0);
        if split {
            let half_w = (full_w * 0.5).floor().max(260.0);
            let mut left_hl = LineHighlighter::new(&model.language);
            let mut right_hl = LineHighlighter::new(&model.language);
            for row in &model.side_by_side {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    paint_diff_cell(
                        ui,
                        &DiffCellSpec {
                            width: half_w,
                            line_no: row.left_line,
                            prefix: None,
                            text: &row.left_text,
                            kind: row.left_kind,
                            left_border: false,
                        },
                        &mut left_hl,
                        &preview_theme,
                        palette,
                    );
                    paint_diff_cell(
                        ui,
                        &DiffCellSpec {
                            width: full_w - half_w,
                            line_no: row.right_line,
                            prefix: None,
                            text: &row.right_text,
                            kind: row.right_kind,
                            left_border: true,
                        },
                        &mut right_hl,
                        &preview_theme,
                        palette,
                    );
                });
            }
        } else {
            let w = full_w.max(480.0);
            let mut hl = LineHighlighter::new(&model.language);
            for row in &model.unified {
                let prefix = match row.kind {
                    LineKind::Added => Some("+"),
                    LineKind::Deleted => Some("-"),
                    LineKind::Unchanged | LineKind::Empty => None,
                };
                paint_diff_cell(
                    ui,
                    &DiffCellSpec { width: w, line_no: row.new_line.or(row.old_line), prefix, text: &row.text, kind: row.kind, left_border: false },
                    &mut hl,
                    &preview_theme,
                    palette,
                );
            }
        }
    });
}

fn image_info_open_id() -> egui::Id {
    egui::Id::NULL.with("lorecraft_img_info_open")
}

fn show_image_diff_toolbar(
    ui: &mut Ui,
    engine: &LoreEngine,
    path: &str,
    state: &mut DiffPanelState,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    let mut action = None;
    let info_id = image_info_open_id();
    let info_open = ui.ctx().data(|d| d.get_temp::<bool>(info_id).unwrap_or(false));

    Frame::new().inner_margin(Margin::symmetric(14, 7)).show(ui, |ui| {
        let w = ui.available_width();
        ui.allocate_ui_with_layout(Vec2::new(w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            paint_file_icon_for_path(ui.painter(), ic_r, path);
            ui.label(RichText::new(path).size(13.0).strong().monospace().color(palette.text));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if toolbar_icon_btn(ui, Icon::Info, info_open, palette.text_sec, tr("Image info & metadata"), palette).clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp(info_id, !info_open));
                }
                if toolbar_icon_btn(ui, Icon::RotateCcw, false, palette.text_sec, tr("Restore baseline version"), palette).clicked() {
                    action =
                        Some(DiffPanelAction::RestoreHistoryFile { revision: engine.head.revision_number.to_string(), file_path: path.to_owned() });
                }
                if toolbar_icon_btn(ui, Icon::Maximize2, false, palette.text_sec, tr("Fit"), palette).clicked() {
                    state.swipe_ratio = 0.5;
                    state.onion_alpha = 0.5;
                }

                // Compact 4-mode Lucide icon segmented track (`Side-by-Side | Swipe | Onion | Pixel Diff`)
                let mode_specs = [
                    (ImageDiffMode::SideBySide, Icon::Columns2, tr("Side-by-Side")),
                    (ImageDiffMode::Swipe, Icon::SlidersHorizontal, tr("Swipe")),
                    (ImageDiffMode::OnionSkin, Icon::Layers, tr("Onion")),
                    (ImageDiffMode::PixelDiff, Icon::Grid2x2, tr("Pixel Diff")),
                ];
                let cell_w = 28.0;
                let seg_w = cell_w * mode_specs.len() as f32 + 4.0;
                let (seg_r, _) = ui.allocate_exact_size(Vec2::new(seg_w, 28.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(seg_r, CornerRadius::same(7), palette.input_bg);
                p.rect_stroke(seg_r, CornerRadius::same(7), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);

                let mut sx = seg_r.min.x + 2.0;
                for (idx, (mode, ic, tooltip)) in mode_specs.into_iter().enumerate() {
                    let active = state.image_mode == mode;
                    let r = Rect::from_min_size(Pos2::new(sx, seg_r.min.y + 2.0), Vec2::new(cell_w, 24.0));
                    let mut resp = ui.interact(r, ui.scope_id().with(("img_mode", idx)), Sense::click());
                    if resp.hovered() {
                        resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    }
                    if active {
                        p.rect_filled(r, CornerRadius::same(5), palette.chrome_elev);
                        p.rect_stroke(r, CornerRadius::same(5), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
                    } else if resp.hovered() {
                        p.rect_filled(r, CornerRadius::same(5), palette.hover_bg);
                    }
                    let fg = if active { palette.accent_text } else { palette.text_muted };
                    paint_icon(p, Rect::from_center_size(r.center(), Vec2::splat(14.0)), ic, fg);
                    if resp.on_hover_text(tooltip).clicked() {
                        state.image_mode = mode;
                    }
                    sx += cell_w;
                }
            });
        });
    });

    let (div_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(div_r, 0.0, palette.border);
    action
}

fn show_image_metrics_strip(ui: &mut Ui, path: &str, model: &ImageDiffModel, palette: &LorePalette) {
    let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("IMG").to_ascii_uppercase();
    let left_txt = match (&model.old_image, &model.new_image) {
        (Some(o), Some(n)) => {
            let diff = n.byte_size as i64 - o.byte_size as i64;
            let sign = if diff >= 0 { "+" } else { "-" };
            format!("{}×{} {ext} · {} ({sign}{})", n.orig_width, n.orig_height, format_bytes(n.byte_size), format_bytes(diff.unsigned_abs()))
        }
        (None, Some(n)) => format!("{}×{} {ext} · {} ({})", n.orig_width, n.orig_height, format_bytes(n.byte_size), tr("Added")),
        (Some(o), None) => format!("{}×{} {ext} · {} ({})", o.orig_width, o.orig_height, format_bytes(o.byte_size), tr("Deleted")),
        (None, None) => ext,
    };

    let (strip_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(strip_r, 0.0, palette.sidebar_bg);
    p.line_segment([Pos2::new(strip_r.min.x, strip_r.max.y - 0.5), Pos2::new(strip_r.max.x, strip_r.max.y - 0.5)], Stroke::new(1.0, palette.divider));
    p.text(
        Pos2::new(strip_r.min.x + 16.0, strip_r.center().y),
        egui::Align2::LEFT_CENTER,
        left_txt,
        egui::FontId::monospace(11.5),
        palette.text_muted,
    );

    if let Some(m) = model.metrics {
        let psnr_txt = m.psnr_db.map_or_else(|| "PSNR inf dB".to_owned(), |db| format!("PSNR {db:.2} dB"));
        let ssim_txt = format!("SSIM {:.3}", m.ssim);
        let delta_txt = format!("Δ {:.1}%", m.changed_pixel_pct);

        let g_ssim = p.layout_no_wrap(ssim_txt, egui::FontId::monospace(11.5), palette.text);
        let g_psnr = p.layout_no_wrap(psnr_txt, egui::FontId::monospace(11.5), palette.accent_text);
        let g_delta = p.layout_no_wrap(delta_txt, egui::FontId::monospace(11.5), palette.add_fg);

        let mut rx = strip_r.max.x - 16.0;
        let cy = strip_r.center().y;
        rx -= g_ssim.size().x;
        p.galley(Pos2::new(rx, cy - g_ssim.size().y * 0.5), g_ssim, palette.text);
        rx -= 18.0 + g_psnr.size().x;
        p.galley(Pos2::new(rx, cy - g_psnr.size().y * 0.5), g_psnr, palette.accent_text);
        rx -= 18.0 + g_delta.size().x;
        p.galley(Pos2::new(rx, cy - g_delta.size().y * 0.5), g_delta, palette.add_fg);
    }
}

fn show_image_info_drawer(
    ui: &mut Ui,
    engine: &LoreEngine,
    path: &str,
    model: &ImageDiffModel,
    palette: &LorePalette,
    drawer_w: f32,
    drawer_h: f32,
) -> Option<DiffPanelAction> {
    let mut action = None;
    let info_id = image_info_open_id();

    ui.allocate_ui_with_layout(Vec2::new(drawer_w, drawer_h), egui::Layout::top_down(egui::Align::Min), |ui| {
        Frame::new()
            .fill(palette.card_bg)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_min_size(Vec2::new((drawer_w - 28.0).max(160.0), (drawer_h - 28.0).max(180.0)));
                ui.spacing_mut().item_spacing.y = 10.0;

                // Header with close button
                let w = ui.available_width();
                ui.allocate_ui_with_layout(Vec2::new(w, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.label(RichText::new(tr("Image Info")).size(12.5).strong().color(palette.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (cr, c_resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                        if c_resp.hovered() {
                            ui.painter().rect_filled(cr, CornerRadius::same(4), palette.hover_bg);
                        }
                        let c = cr.center();
                        let st = Stroke::new(1.3, palette.text_muted);
                        ui.painter().line_segment([Pos2::new(c.x - 3.5, c.y - 3.5), Pos2::new(c.x + 3.5, c.y + 3.5)], st);
                        ui.painter().line_segment([Pos2::new(c.x + 3.5, c.y - 3.5), Pos2::new(c.x - 3.5, c.y + 3.5)], st);
                        if c_resp.clicked() {
                            ui.ctx().data_mut(|d| d.insert_temp(info_id, false));
                        }
                    });
                });

                let (sep_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(sep_r, 0.0, palette.divider);

                let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("IMG").to_ascii_uppercase();
                let dims = model
                    .new_image
                    .as_ref()
                    .or(model.old_image.as_ref())
                    .map_or_else(|| "—".to_owned(), |b| format!("{}×{} px", b.orig_width, b.orig_height));
                let old_sz = model.old_image.as_ref().map_or_else(|| "—".to_owned(), |b| format_bytes(b.byte_size));
                let new_sz = model.new_image.as_ref().map_or_else(|| "—".to_owned(), |b| format_bytes(b.byte_size));
                let cur_sz = model.new_image.as_ref().or(model.old_image.as_ref()).map_or_else(|| "—".to_owned(), |b| format_bytes(b.byte_size));
                let short_h: String = engine.head.revision.chars().take(8).collect();
                let hash_str = if short_h.is_empty() { tr("Pending commit").to_owned() } else { short_h };

                let format_val = model.format_label.clone().unwrap_or_else(|| format!("{ext} · RGBA 8-bit"));
                let mut rows = vec![
                    (tr("Format"), format_val),
                    (tr("Resolution"), dims),
                    (tr("Size"), cur_sz),
                    (tr("Baseline"), old_sz),
                    (tr("Working"), new_sz),
                ];
                if let Some(m) = model.metrics {
                    rows.push((tr("Changed Pixels"), format!("{:.1}%", m.changed_pixel_pct)));
                }
                rows.push(("HEAD", format!("#{} · {hash_str}", engine.head.revision_number)));
                for (k, v) in rows {
                    let rw = ui.available_width();
                    let (rr, _) = ui.allocate_exact_size(Vec2::new(rw, 18.0), Sense::hover());
                    ui.painter().text(
                        Pos2::new(rr.min.x, rr.center().y),
                        egui::Align2::LEFT_CENTER,
                        k,
                        egui::FontId::proportional(11.0),
                        palette.text_muted,
                    );
                    ui.painter().text(Pos2::new(rr.max.x, rr.center().y), egui::Align2::RIGHT_CENTER, v, egui::FontId::monospace(11.0), palette.text);
                }

                let (s2, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(s2, 0.0, palette.divider);
                ui.label(RichText::new(tr("Metadata")).size(11.0).color(palette.text_muted));
                let has_lore_meta = engine.history.first().is_some_and(|l| !l.custom_metadata.is_empty());
                let has_img_meta = !model.metadata_tags.is_empty();
                if has_lore_meta && let Some(latest) = engine.history.first() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                        for (k, v) in &latest.custom_metadata {
                            Frame::new()
                                .fill(palette.meta_bg)
                                .stroke(Stroke::new(1.0, palette.meta_border))
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(Margin::symmetric(7, 2))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(format!("{k}: {v}")).size(10.5).monospace().color(palette.meta_fg));
                                });
                        }
                    });
                }
                if has_img_meta {
                    for (k, v) in model.metadata_tags.iter().take(6) {
                        let rw = ui.available_width();
                        let (rr, _) = ui.allocate_exact_size(Vec2::new(rw, 17.0), Sense::hover());
                        let k_clip = Rect::from_min_size(rr.min, Vec2::new((rw * 0.44).max(60.0), rr.height()));
                        let v_clip = Rect::from_min_max(Pos2::new(k_clip.max.x + 6.0, rr.min.y), rr.max);
                        ui.painter_at(k_clip).text(
                            Pos2::new(k_clip.min.x, k_clip.center().y),
                            egui::Align2::LEFT_CENTER,
                            k,
                            egui::FontId::proportional(10.5),
                            palette.text_muted,
                        );
                        ui.painter_at(v_clip).text(
                            Pos2::new(v_clip.max.x, v_clip.center().y),
                            egui::Align2::RIGHT_CENTER,
                            v,
                            egui::FontId::monospace(10.5),
                            palette.text_sec,
                        );
                    }
                }
                if !has_lore_meta && !has_img_meta {
                    ui.label(RichText::new(tr("No metadata tags")).size(11.0).color(palette.text_muted));
                }

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if toolbar_icon_btn(ui, Icon::Clock, false, palette.text_sec, tr("File History"), palette).clicked() {
                        action = Some(DiffPanelAction::LoadFileHistory(path.to_owned()));
                    }
                    if toolbar_icon_btn(ui, Icon::External, false, palette.text_sec, tr("Open"), palette).clicked() {
                        action = Some(DiffPanelAction::OpenExternal(path.to_owned()));
                    }
                });
            });
    });

    action
}

fn show_image_filmstrip(
    ui: &mut Ui,
    engine: &LoreEngine,
    active_path: &str,
    state: &mut DiffPanelState,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    let mut action = None;
    let folder = parent_dir(active_path);
    let siblings: Vec<String> =
        engine.status_entries.iter().filter(|e| is_image_path(&e.path) && parent_dir(&e.path) == folder).map(|e| e.path.clone()).collect();
    let cur_idx = siblings.iter().position(|p| p == active_path).unwrap_or(0);

    // Keyboard Left / Right quick navigation across sibling changed images
    if siblings.len() > 1 && !ui.ctx().egui_wants_keyboard_input() {
        let (go_prev, go_next) = ui.ctx().input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight)));
        if go_prev {
            let next_i = if cur_idx == 0 { siblings.len() - 1 } else { cur_idx - 1 };
            action = Some(DiffPanelAction::SelectFileFromFolder(siblings[next_i].clone()));
        } else if go_next {
            let next_i = (cur_idx + 1) % siblings.len();
            action = Some(DiffPanelAction::SelectFileFromFolder(siblings[next_i].clone()));
        }
    }

    let (bar_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 100.0), Sense::hover());
    let p = ui.painter();
    p.line_segment([Pos2::new(bar_r.min.x, bar_r.min.y), Pos2::new(bar_r.max.x, bar_r.min.y)], Stroke::new(1.0, palette.divider));

    let dir_lbl = if folder == "." { "./".to_owned() } else { format!("{folder}/") };
    p.text(
        Pos2::new(bar_r.min.x, bar_r.min.y + 8.0),
        egui::Align2::LEFT_TOP,
        format!("{dir_lbl}  ·  {} / {}", cur_idx + 1, siblings.len().max(1)),
        egui::FontId::monospace(11.0),
        palette.text_muted,
    );

    let inner_w = bar_r.width();
    let slot_gap = 10.0;
    let max_slots = 6usize;
    let slot_w = ((inner_w - slot_gap * (max_slots as f32 - 1.0)) / max_slots as f32).clamp(110.0, 176.0);
    let slot_h = 68.0;
    let sy = bar_r.min.y + 28.0;

    for (idx, sib) in siblings.iter().take(max_slots).enumerate() {
        let sx = bar_r.min.x + idx as f32 * (slot_w + slot_gap);
        let sr = Rect::from_min_size(Pos2::new(sx, sy), Vec2::new(slot_w, slot_h));
        let resp = ui.interact(sr, ui.scope_id().with(("filmstrip", idx)), Sense::click());
        let is_active = sib == active_path;

        // Lazily load and cache sibling thumbnail from disk if not yet cached
        if !state.folder_thumbs.contains_key(sib)
            && let Some(repo) = &engine.repo_dir
            && let Ok(bmp) = load_thumbnail_bitmap(&repo.join(sib))
        {
            let tex = upload_bitmap(ui.ctx(), &format!("film_{sib}"), &bmp);
            state.folder_thumbs.insert(sib.clone(), tex);
        }

        let p = ui.painter();
        p.rect_filled(sr, CornerRadius::same(6), palette.optical_bg);
        if let Some(tex) = state.folder_thumbs.get(sib) {
            let draw_r = fit_image_rect_tight(sr, tex.size_vec2(), 3.0);
            p.image(tex.id(), draw_r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
        let stroke = if is_active {
            Stroke::new(2.0, palette.accent)
        } else if resp.hovered() {
            Stroke::new(1.5, palette.accent_border)
        } else {
            Stroke::new(1.0, palette.border)
        };
        p.rect_stroke(sr, CornerRadius::same(6), stroke, egui::StrokeKind::Inside);

        let fname = sib.rsplit('/').next().unwrap_or(sib);
        let cap_r = Rect::from_min_max(Pos2::new(sr.min.x + 2.0, sr.max.y - 18.0), Pos2::new(sr.max.x - 2.0, sr.max.y - 2.0));
        p.rect_filled(cap_r, CornerRadius::same(4), Color32::from_rgba_unmultiplied(13, 15, 20, 190));
        ui.painter_at(cap_r).text(
            Pos2::new(cap_r.min.x + 6.0, cap_r.center().y),
            egui::Align2::LEFT_CENTER,
            fname,
            egui::FontId::monospace(10.0),
            Color32::from_rgb(228, 232, 240),
        );

        if resp.clicked() && !is_active {
            action = Some(DiffPanelAction::SelectFileFromFolder(sib.clone()));
        }
    }

    action
}

fn show_image_diff(
    ui: &mut Ui,
    engine: &LoreEngine,
    path: &str,
    model: &ImageDiffModel,
    state: &mut DiffPanelState,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    ui.spacing_mut().item_spacing.y = 0.0;
    let cache_key = format!("{path}:{}:{}", model.old_image.as_ref().map_or(0, |b| b.byte_size), model.new_image.as_ref().map_or(0, |b| b.byte_size));
    if state.tex_cache_key != cache_key {
        state.tex_cache_key = cache_key;
        state.old_tex = model.old_image.as_ref().map(|b| upload_bitmap(ui.ctx(), "img_old", b));
        state.new_tex = model.new_image.as_ref().map(|b| upload_bitmap(ui.ctx(), "img_new", b));
        state.heat_tex = model.heatmap.as_ref().map(|b| upload_bitmap(ui.ctx(), "img_heat", b));
    }

    let mut action = show_image_diff_toolbar(ui, engine, path, state, palette);
    show_image_metrics_strip(ui, path, model, palette);

    let info_open = ui.ctx().data(|d| d.get_temp::<bool>(image_info_open_id()).unwrap_or(false));
    let stage_bg = if palette.is_dark { palette.canvas_bg } else { Color32::from_rgb(0xF5, 0xF7, 0xFA) };

    Frame::new().fill(stage_bg).inner_margin(Margin::symmetric(18, 12)).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        let avail = ui.available_size();
        let filmstrip_h = 100.0;
        let row_gap = 12.0;
        let upper_h = (avail.y - filmstrip_h - row_gap).max(260.0);
        let drawer_w = 248.0;
        let col_gap = 14.0;
        let card_w = if info_open { (avail.x - drawer_w - col_gap).max(320.0) } else { avail.x.max(320.0) };

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = col_gap;

            // Full-width calibrated optical stage (`#14161A` / `palette.optical_bg`, rounded 10px)
            let (card_r, _) = ui.allocate_exact_size(Vec2::new(card_w, upper_h), Sense::hover());
            let p = ui.painter();
            p.rect_filled(card_r, CornerRadius::same(10), palette.optical_bg);
            p.rect_stroke(card_r, CornerRadius::same(10), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);

            let inner_stage = card_r.shrink(2.0);
            match state.image_mode {
                ImageDiffMode::SideBySide => {
                    let half = inner_stage.width() * 0.5;
                    let left_r = Rect::from_min_size(inner_stage.min, Vec2::new(half - 1.0, inner_stage.height()));
                    let right_r = Rect::from_min_size(
                        Pos2::new(inner_stage.min.x + half + 1.0, inner_stage.min.y),
                        Vec2::new(half - 1.0, inner_stage.height()),
                    );
                    paint_optical_tile_rect(
                        ui,
                        left_r,
                        &format!("#{}", engine.head.revision_number),
                        state.old_tex.as_ref(),
                        tr("Added in working tree"),
                        false,
                        palette,
                    );
                    paint_optical_tile_rect(ui, right_r, tr("Working"), state.new_tex.as_ref(), tr("Deleted in working tree"), true, palette);
                    ui.painter().line_segment(
                        [Pos2::new(inner_stage.min.x + half, inner_stage.min.y), Pos2::new(inner_stage.min.x + half, inner_stage.max.y)],
                        Stroke::new(1.0, Color32::from_rgb(52, 58, 74)),
                    );
                }
                ImageDiffMode::PixelDiff => {
                    let empty_msg = if state.new_tex.is_none() { tr("Deleted in working tree") } else { tr("Added in working tree") };
                    paint_optical_tile_rect(
                        ui,
                        inner_stage,
                        tr("Pixel Diff"),
                        state.heat_tex.as_ref().or(state.new_tex.as_ref()),
                        empty_msg,
                        false,
                        palette,
                    );
                }
                ImageDiffMode::OnionSkin => {
                    paint_layered_viewport(ui, inner_stage, state.old_tex.as_ref(), state.new_tex.as_ref(), &mut state.onion_alpha, palette);
                }
                ImageDiffMode::Swipe => {
                    paint_swipe_viewport(
                        ui,
                        inner_stage,
                        state.old_tex.as_ref(),
                        state.new_tex.as_ref(),
                        &mut state.swipe_ratio,
                        engine.head.revision_number,
                        palette,
                    );
                }
            }

            if info_open && let Some(a) = show_image_info_drawer(ui, engine, path, model, palette, drawer_w, upper_h) {
                action = Some(a);
            }
        });

        ui.add_space(row_gap);
        if let Some(a) = show_image_filmstrip(ui, engine, path, state, palette) {
            action = Some(a);
        }
    });

    action
}

fn fit_image_rect_tight(stage: Rect, tex_size: Vec2, pad: f32) -> Rect {
    let avail = Vec2::new((stage.width() - pad * 2.0).max(32.0), (stage.height() - pad * 2.0).max(32.0));
    let scale = (avail.x / tex_size.x.max(1.0)).min(avail.y / tex_size.y.max(1.0)).min(3.5);
    Rect::from_center_size(stage.center(), tex_size * scale)
}

fn paint_optical_tile_rect(
    ui: &mut Ui,
    rect: Rect,
    caption: &str,
    tex: Option<&TextureHandle>,
    empty_label: &str,
    accent: bool,
    palette: &LorePalette,
) {
    let painter = ui.painter_at(rect);
    if let Some(t) = tex {
        let draw_r = fit_image_rect_tight(rect, t.size_vec2(), 16.0);
        painter.image(t.id(), draw_r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    } else {
        painter.text(rect.center(), egui::Align2::CENTER_CENTER, empty_label, egui::FontId::proportional(12.0), Color32::from_rgb(120, 128, 145));
    }
    let _ = (accent, palette);
    let g = painter.layout_no_wrap(caption.to_owned(), egui::FontId::proportional(11.0), Color32::WHITE);
    let badge_r = Rect::from_min_size(Pos2::new(rect.min.x + 12.0, rect.min.y + 12.0), Vec2::new(g.size().x + 18.0, 24.0));
    painter.rect_filled(badge_r, CornerRadius::same(6), Color32::from_rgba_unmultiplied(24, 24, 28, 220));
    painter.rect_stroke(badge_r, CornerRadius::same(6), Stroke::new(1.0, Color32::from_rgb(68, 70, 82)), egui::StrokeKind::Inside);
    painter.galley(Pos2::new(badge_r.center().x - g.size().x * 0.5, badge_r.center().y - g.size().y * 0.5), g, Color32::WHITE);
}

fn paint_layered_viewport(
    ui: &mut Ui,
    stage: Rect,
    old: Option<&TextureHandle>,
    new: Option<&TextureHandle>,
    alpha: &mut f32,
    palette: &LorePalette,
) {
    let painter = ui.painter_at(stage);
    if let Some(ref_tex) = new.or(old) {
        let img_rect = fit_image_rect_tight(stage, ref_tex.size_vec2(), 12.0);
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        if let Some(o) = old {
            painter.image(o.id(), img_rect, uv, Color32::WHITE);
        }
        if let Some(n) = new {
            let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
            painter.image(n.id(), img_rect, uv, Color32::from_rgba_unmultiplied(255, 255, 255, a));
        }
    }
    // Custom painted interactive blend track pill at bottom-center (zero scope_builder inside horizontal)
    let blend_fg = Color32::from_rgb(220, 224, 232);
    let blend_g = painter.layout_no_wrap(tr("Blend").to_owned(), egui::FontId::proportional(11.0), blend_fg);
    let blend_w = blend_g.size().x;
    let pill_w = (blend_w + 180.0).max(220.0);
    let pill_r = Rect::from_center_size(Pos2::new(stage.center().x, stage.max.y - 22.0), Vec2::new(pill_w, 26.0));
    painter.rect_filled(pill_r, CornerRadius::same(7), Color32::from_rgba_unmultiplied(29, 30, 33, 225));
    painter.rect_stroke(pill_r, CornerRadius::same(7), Stroke::new(1.0, Color32::from_rgb(77, 80, 92)), egui::StrokeKind::Inside);
    painter.galley(Pos2::new(pill_r.min.x + 10.0, pill_r.center().y - blend_g.size().y * 0.5), blend_g, blend_fg);
    let track_r = Rect::from_min_max(
        Pos2::new(pill_r.min.x + 20.0 + blend_w, pill_r.center().y - 8.0),
        Pos2::new(pill_r.max.x - 42.0, pill_r.center().y + 8.0),
    );
    let track_resp = ui.interact(track_r, ui.scope_id().with("onion_blend_track"), Sense::click_and_drag());
    if (track_resp.dragged() || track_resp.clicked())
        && let Some(pos) = track_resp.interact_pointer_pos()
    {
        *alpha = ((pos.x - track_r.min.x) / track_r.width().max(1.0)).clamp(0.0, 1.0);
    }
    let cy = track_r.center().y;
    let fill_x = track_r.min.x + track_r.width() * alpha.clamp(0.0, 1.0);
    painter.line_segment([Pos2::new(track_r.min.x, cy), Pos2::new(track_r.max.x, cy)], Stroke::new(3.0, Color32::from_rgb(72, 76, 88)));
    painter.line_segment([Pos2::new(track_r.min.x, cy), Pos2::new(fill_x, cy)], Stroke::new(3.0, palette.accent));
    painter.circle_filled(Pos2::new(fill_x, cy), 5.5, Color32::WHITE);
    let pct = (*alpha * 100.0).round() as u32;
    painter.text(Pos2::new(pill_r.max.x - 10.0, cy), egui::Align2::RIGHT_CENTER, format!("{pct}%"), egui::FontId::monospace(10.5), Color32::WHITE);
}

fn paint_swipe_viewport(
    ui: &mut Ui,
    stage: Rect,
    old: Option<&TextureHandle>,
    new: Option<&TextureHandle>,
    ratio: &mut f32,
    rev_num: u64,
    palette: &LorePalette,
) {
    let resp = ui.interact(stage, ui.scope_id().with("swipe_stage"), Sense::click_and_drag());
    let Some(ref_tex) = new.or(old) else {
        return;
    };
    let img_rect = fit_image_rect_tight(stage, ref_tex.size_vec2(), 12.0);
    if (resp.dragged() || resp.clicked())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        *ratio = ((pos.x - img_rect.min.x) / img_rect.width().max(1.0)).clamp(0.02, 0.98);
    }

    let split_x = img_rect.min.x + img_rect.width() * *ratio;
    let painter = ui.painter_at(stage);

    if let Some(o) = old {
        let left_rect = Rect::from_min_max(img_rect.min, Pos2::new(split_x, img_rect.max.y));
        let left_uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(*ratio, 1.0));
        painter.image(o.id(), left_rect, left_uv, Color32::WHITE);
    }
    if let Some(n) = new {
        let right_rect = Rect::from_min_max(Pos2::new(split_x, img_rect.min.y), img_rect.max);
        let right_uv = Rect::from_min_max(Pos2::new(*ratio, 0.0), Pos2::new(1.0, 1.0));
        painter.image(n.id(), right_rect, right_uv, Color32::WHITE);
    }

    // Full-height crisp indigo divider line + clean 32px circular knob with vector arrows
    painter.line_segment([Pos2::new(split_x, stage.min.y), Pos2::new(split_x, stage.max.y)], Stroke::new(2.0, Color32::from_rgb(0x6C, 0x8C, 0xFF)));
    let knob = Pos2::new(split_x, stage.center().y);
    painter.circle_filled(knob, 16.0, palette.accent);
    painter.circle_stroke(knob, 16.0, Stroke::new(1.8, Color32::WHITE));
    painter.add(egui::Shape::convex_polygon(
        vec![Pos2::new(knob.x - 8.0, knob.y), Pos2::new(knob.x - 2.5, knob.y - 4.2), Pos2::new(knob.x - 2.5, knob.y + 4.2)],
        Color32::WHITE,
        Stroke::NONE,
    ));
    painter.add(egui::Shape::convex_polygon(
        vec![Pos2::new(knob.x + 8.0, knob.y), Pos2::new(knob.x + 2.5, knob.y - 4.2), Pos2::new(knob.x + 2.5, knob.y + 4.2)],
        Color32::WHITE,
        Stroke::NONE,
    ));

    // Minimal corner badges (`#N` top-left, `Working` top-right)
    let left_g = painter.layout_no_wrap(format!("#{rev_num}"), egui::FontId::monospace(11.5), Color32::WHITE);
    let left_badge = Rect::from_min_size(Pos2::new(stage.min.x + 14.0, stage.min.y + 12.0), Vec2::new((left_g.size().x + 18.0).max(36.0), 24.0));
    painter.rect_filled(left_badge, CornerRadius::same(6), Color32::from_rgba_unmultiplied(29, 30, 33, 222));
    painter.rect_stroke(left_badge, CornerRadius::same(6), Stroke::new(1.0, Color32::from_rgb(77, 80, 92)), egui::StrokeKind::Inside);
    painter.galley(Pos2::new(left_badge.center().x - left_g.size().x * 0.5, left_badge.center().y - left_g.size().y * 0.5), left_g, Color32::WHITE);

    let right_g = painter.layout_no_wrap(tr("Working").to_owned(), egui::FontId::proportional(11.5), Color32::WHITE);
    let rw = (right_g.size().x + 20.0).max(64.0);
    let right_badge = Rect::from_min_size(Pos2::new(stage.max.x - 14.0 - rw, stage.min.y + 12.0), Vec2::new(rw, 24.0));
    painter.rect_filled(right_badge, CornerRadius::same(6), Color32::from_rgba_unmultiplied(24, 24, 28, 222));
    painter.rect_stroke(right_badge, CornerRadius::same(6), Stroke::new(1.0, Color32::from_rgb(68, 70, 82)), egui::StrokeKind::Inside);
    painter.galley(
        Pos2::new(right_badge.center().x - right_g.size().x * 0.5, right_badge.center().y - right_g.size().y * 0.5),
        right_g,
        Color32::WHITE,
    );
}

fn compute_csv_column_summary(model: &CsvDiffModel) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (col_idx, hdr) in model.headers.iter().enumerate() {
        let mut old_sum = 0.0f64;
        let mut old_n = 0usize;
        let mut new_sum = 0.0f64;
        let mut new_n = 0usize;
        for row in &model.rows {
            let Some(cell) = row.cells.get(col_idx) else {
                continue;
            };
            if let Ok(v) = cell.new_val.trim().parse::<f64>()
                && cell.kind != CellDiffKind::Removed
            {
                new_sum += v;
                new_n += 1;
            }
            let old_src = cell.old_val.as_deref().unwrap_or(if cell.kind == CellDiffKind::Unchanged { cell.new_val.as_str() } else { "" });
            if let Ok(v) = old_src.trim().parse::<f64>() {
                old_sum += v;
                old_n += 1;
            }
        }
        if old_n > 0 && new_n > 0 {
            let om = old_sum / old_n as f64;
            let nm = new_sum / new_n as f64;
            let delta = nm - om;
            if delta.abs() > 1e-4 {
                parts.push(format!("{hdr}  {om:.2} → {nm:.2} ({delta:+.2})"));
            }
        }
        if parts.len() >= 3 {
            break;
        }
    }
    if parts.is_empty() {
        let cols_s = model.headers.len().to_string();
        let rows_s = model.total_rows.to_string();
        let changed_s = model.changed_cells.to_string();
        tr_fmt("{cols}×{rows} · {changed} changed", &[("cols", &cols_s), ("rows", &rows_s), ("changed", &changed_s)])
    } else {
        parts.join("      ")
    }
}

fn format_modified_cell(old_val: &str, new_val: &str) -> (String, bool) {
    if let (Ok(o), Ok(n)) = (old_val.trim().parse::<f64>(), new_val.trim().parse::<f64>()) {
        let d = n - o;
        (format!("{old_val} → {new_val} ({d:+.2})"), d >= 0.0)
    } else {
        (format!("{old_val} → {new_val}"), false)
    }
}

fn show_csv_diff(ui: &mut Ui, path: &str, model: &CsvDiffModel, state: &mut DiffPanelState, palette: &LorePalette) -> Option<DiffPanelAction> {
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut action = None;
    let changed_rows_count = model.rows.iter().filter(|r| r.cells.iter().any(|c| c.kind != CellDiffKind::Unchanged)).count();

    // Compact CSV Toolbar (`h = 42px`, aligned with top band)
    Frame::new().inner_margin(Margin::symmetric(14, 7)).show(ui, |ui| {
        let w = ui.available_width();
        ui.allocate_ui_with_layout(Vec2::new(w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            paint_file_icon_for_path(ui.painter(), ic_r, path);
            ui.label(RichText::new(path).size(13.0).strong().monospace().color(palette.text));
            let cols_s = model.headers.len().to_string();
            let rows_s = model.total_rows.to_string();
            let changed_s = changed_rows_count.to_string();
            ui.label(
                RichText::new(tr_fmt("{cols}×{rows} · {changed} changed", &[("cols", &cols_s), ("rows", &rows_s), ("changed", &changed_s)]))
                    .size(11.5)
                    .monospace()
                    .color(palette.text_muted),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if toolbar_icon_btn(ui, Icon::External, false, palette.text_sec, tr("Open externally"), palette).clicked() {
                    action = Some(DiffPanelAction::OpenExternal(path.to_owned()));
                }
                let filter_tip =
                    if state.csv_changed_only { tr("Show All").to_owned() } else { tr_fmt("Changed Only ({count})", &[("count", &changed_s)]) };
                if toolbar_icon_btn(ui, Icon::ListFilter, state.csv_changed_only, palette.text_sec, &filter_tip, palette).clicked() {
                    state.csv_changed_only = !state.csv_changed_only;
                }
            });
        });
    });
    let (div_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(div_r, 0.0, palette.border);

    // Full-width Rounded CSV Table Card (`V3-D04`)
    Frame::new().fill(palette.canvas_bg).inner_margin(Margin::symmetric(20, 16)).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        let card_w = ui.available_width();
        let col_count = model.headers.len().max(1);
        let status_w = 46.0;
        let col_w = ((card_w - status_w - 16.0) / col_count as f32).max(115.0);

        Frame::new().fill(palette.card_bg).stroke(Stroke::new(1.0, palette.border)).corner_radius(CornerRadius::same(10)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;

            // Header row (`h = 34px`, `card_header`)
            let (hdr_r, _) = ui.allocate_exact_size(Vec2::new(card_w, 34.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(hdr_r, CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 }, palette.card_header);
            p.line_segment([Pos2::new(hdr_r.min.x, hdr_r.max.y - 0.5), Pos2::new(hdr_r.max.x, hdr_r.max.y - 0.5)], Stroke::new(1.0, palette.border));
            p.text(
                Pos2::new(hdr_r.min.x + 14.0, hdr_r.center().y),
                egui::Align2::LEFT_CENTER,
                tr("St"),
                egui::FontId::proportional(11.0),
                palette.text_muted,
            );
            for (i, hdr) in model.headers.iter().enumerate() {
                let cx = hdr_r.min.x + status_w + i as f32 * col_w + 10.0;
                p.text(Pos2::new(cx, hdr_r.center().y), egui::Align2::LEFT_CENTER, hdr, egui::FontId::monospace(11.5), palette.text_sec);
            }

            // Scrollable table body
            let max_body_h = (ui.available_height() - 36.0).max(180.0);
            egui::ScrollArea::both().id_salt("csv_diff_scroll").max_height(max_body_h).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for row in &model.rows {
                    let any_added = row.cells.iter().any(|c| c.kind == CellDiffKind::Added);
                    let any_removed = row.cells.iter().any(|c| c.kind == CellDiffKind::Removed);
                    let any_mod = row.cells.iter().any(|c| c.kind == CellDiffKind::Modified);
                    let row_changed = any_added || any_removed || any_mod;
                    if state.csv_changed_only && !row_changed {
                        continue;
                    }

                    let (row_bg, badge_lbl, badge_col) = if any_mod {
                        (Color32::from_rgba_unmultiplied(palette.mod_bg.r(), palette.mod_bg.g(), palette.mod_bg.b(), 85), "M", palette.mod_fg)
                    } else if any_added && !any_removed {
                        (Color32::from_rgba_unmultiplied(palette.add_bg.r(), palette.add_bg.g(), palette.add_bg.b(), 105), "A", palette.add_fg)
                    } else if any_removed && !any_added {
                        (Color32::from_rgba_unmultiplied(palette.del_bg.r(), palette.del_bg.g(), palette.del_bg.b(), 105), "D", palette.del_fg)
                    } else {
                        (Color32::TRANSPARENT, "—", palette.text_muted)
                    };

                    let (rr, _) = ui.allocate_exact_size(Vec2::new(card_w.max(status_w + col_w * col_count as f32), 34.0), Sense::hover());
                    let p = ui.painter();
                    if row_bg != Color32::TRANSPARENT {
                        p.rect_filled(rr, 0.0, row_bg);
                    }
                    p.line_segment([Pos2::new(rr.min.x, rr.max.y - 0.5), Pos2::new(rr.max.x, rr.max.y - 0.5)], Stroke::new(1.0, palette.divider));
                    p.text(
                        Pos2::new(rr.min.x + 20.0, rr.center().y),
                        egui::Align2::CENTER_CENTER,
                        badge_lbl,
                        egui::FontId::monospace(11.0),
                        badge_col,
                    );

                    for (i, cell) in row.cells.iter().enumerate() {
                        let cx = rr.min.x + status_w + i as f32 * col_w + 10.0;
                        let cell_clip = Rect::from_min_size(Pos2::new(cx, rr.min.y), Vec2::new(col_w - 14.0, rr.height()));
                        let (txt, col) = match cell.kind {
                            CellDiffKind::Unchanged => (cell.new_val.clone(), palette.text_sec),
                            CellDiffKind::Added => (format!("{} (new)", cell.new_val), palette.add_fg),
                            CellDiffKind::Removed => (format!("{} (del)", cell.old_val.as_deref().unwrap_or("")), palette.del_fg),
                            CellDiffKind::Modified => {
                                let (s, improved) = format_modified_cell(cell.old_val.as_deref().unwrap_or(""), &cell.new_val);
                                (s, if improved { palette.add_fg } else { palette.mod_fg })
                            }
                        };
                        ui.painter_at(cell_clip).text(
                            Pos2::new(cell_clip.min.x, cell_clip.center().y),
                            egui::Align2::LEFT_CENTER,
                            txt,
                            egui::FontId::monospace(11.5),
                            col,
                        );
                    }
                }
            });

            // Compact `Mean` footer row (`h = 34px`, `card_header`)
            let (foot_r, _) = ui.allocate_exact_size(Vec2::new(card_w, 34.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(foot_r, CornerRadius { nw: 0, ne: 0, sw: 10, se: 10 }, palette.card_header);
            p.line_segment([Pos2::new(foot_r.min.x, foot_r.min.y), Pos2::new(foot_r.max.x, foot_r.min.y)], Stroke::new(1.0, palette.divider));
            p.text(
                Pos2::new(foot_r.min.x + 14.0, foot_r.center().y),
                egui::Align2::LEFT_CENTER,
                tr("Mean"),
                egui::FontId::proportional(11.0),
                palette.text_muted,
            );
            let sum_clip = Rect::from_min_max(Pos2::new(foot_r.min.x + status_w + 10.0, foot_r.min.y), Pos2::new(foot_r.max.x - 14.0, foot_r.max.y));
            ui.painter_at(sum_clip).text(
                Pos2::new(sum_clip.min.x, sum_clip.center().y),
                egui::Align2::LEFT_CENTER,
                compute_csv_column_summary(model),
                egui::FontId::monospace(11.5),
                palette.accent_text,
            );
        });
    });

    action
}

fn show_binary_inspector(ui: &mut Ui, engine: &LoreEngine, info: &BinaryInspection, palette: &LorePalette) -> Option<DiffPanelAction> {
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut action = None;
    let entry = engine.status_entries.iter().find(|e| e.path == info.path);

    // Lean 3-tile Binary Inspector Card (`V3-D04`)
    Frame::new().fill(palette.canvas_bg).inner_margin(Margin::symmetric(20, 18)).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        Frame::new().fill(palette.card_bg).stroke(Stroke::new(1.0, palette.border)).corner_radius(CornerRadius::same(10)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;

            // Card Header: path + status pill | History + Open
            Frame::new().fill(palette.card_header).inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                let w = ui.available_width();
                ui.allocate_ui_with_layout(Vec2::new(w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    paint_file_icon_for_path(ui.painter(), ic_r, &info.path);
                    ui.label(RichText::new(&info.path).size(13.0).strong().monospace().color(palette.text));
                    if let Some(e) = entry {
                        let (fg, bg) =
                            if e.conflict_unresolved { (palette.conflict_fg, palette.conflict_bg) } else { palette.action_colors(e.action) };
                        let status_lbl = match e.action {
                            ChangeAction::Add => tr("Added"),
                            ChangeAction::Modify => tr("Modified"),
                            ChangeAction::Delete => tr("Deleted"),
                            ChangeAction::Move => "Moved",
                            ChangeAction::Copy => tr("Copied"),
                            ChangeAction::Keep => "Conflict",
                            ChangeAction::Unknown => "Changed",
                        };
                        let g = ui.painter().layout_no_wrap(status_lbl.to_owned(), egui::FontId::proportional(11.0), fg);
                        let (sr, _) = ui.allocate_exact_size(Vec2::new(g.size().x + 16.0, 22.0), Sense::hover());
                        ui.painter().rect_filled(sr, CornerRadius::same(11), bg);
                        ui.painter().galley(Pos2::new(sr.center().x - g.size().x * 0.5, sr.center().y - g.size().y * 0.5), g, fg);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if toolbar_icon_btn(ui, Icon::External, false, palette.text_sec, tr("Open"), palette).clicked() {
                            action = Some(DiffPanelAction::OpenExternal(info.path.clone()));
                        }
                        if toolbar_icon_btn(ui, Icon::Clock, false, palette.text_sec, tr("File History"), palette).clicked() {
                            action = Some(DiffPanelAction::LoadFileHistory(info.path.clone()));
                        }
                        if info.new_size.is_some()
                            && toolbar_icon_btn(ui, Icon::FileCode, false, palette.accent_text, tr("View as Text"), palette).clicked()
                        {
                            action = Some(DiffPanelAction::ForceTextPreview(info.path.clone()));
                        }
                    });
                });
            });
            let (div_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(div_r, 0.0, palette.border);

            // Card Body: 3 crisp factual stat tiles (`Size`, `BLAKE3`, `Format`) + 1 quiet note
            Frame::new().inner_margin(Margin::symmetric(18, 16)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 14.0;
                let inner_w = ui.available_width();
                let gap = 14.0;
                let tile_w = ((inner_w - gap * 2.0) / 3.0).max(160.0);
                let tile_h = 74.0;

                let cur_bytes = info.new_size.or(info.old_size).unwrap_or(0);
                let size_val = format_bytes(cur_bytes);
                let (size_sub, size_sub_col) = match (info.old_size, info.new_size) {
                    (None, Some(_)) => (tr("New binary asset").to_owned(), palette.add_fg),
                    (Some(_), None) => (tr("Deleted").to_owned(), palette.del_fg),
                    (Some(old_b), Some(new_b)) => {
                        let d = new_b as i64 - old_b as i64;
                        let sign = if d >= 0 { "+" } else { "-" };
                        (format!("{sign}{} ({})", format_bytes(d.unsigned_abs()), format_bytes(old_b)), palette.text_muted)
                    }
                    (None, None) => (String::new(), palette.text_muted),
                };

                let raw_hash = info.lore_detail.as_ref().and_then(|d| {
                    if !d.local_hash.is_empty() && !d.local_hash.chars().all(|c| c == '0') {
                        Some(d.local_hash.as_str())
                    } else if !d.hash.is_empty() && !d.hash.chars().all(|c| c == '0') {
                        Some(d.hash.as_str())
                    } else {
                        None
                    }
                });
                let blake_display = match raw_hash {
                    Some(h) if h.len() > 20 => format!("{}...{}", &h[..12], &h[h.len() - 6..]),
                    Some(h) => h.to_owned(),
                    None => tr("Pending commit").to_owned(),
                };
                let blake_col = if raw_hash.is_some() { palette.text } else { palette.text_sec };

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;

                    // Tile 1: Size
                    let (r1, _) = ui.allocate_exact_size(Vec2::new(tile_w, tile_h), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(r1, CornerRadius::same(8), palette.input_bg);
                    p.rect_stroke(r1, CornerRadius::same(8), Stroke::new(1.0, palette.divider), egui::StrokeKind::Inside);
                    p.text(
                        Pos2::new(r1.min.x + 14.0, r1.min.y + 12.0),
                        egui::Align2::LEFT_TOP,
                        tr("Size"),
                        egui::FontId::proportional(11.0),
                        palette.text_muted,
                    );
                    let vg = p.layout_no_wrap(size_val, egui::FontId::monospace(16.0), palette.text);
                    let v_end_x = r1.min.x + 14.0 + vg.size().x;
                    p.galley(Pos2::new(r1.min.x + 14.0, r1.min.y + 34.0), vg, palette.text);
                    if !size_sub.is_empty() {
                        let sub_clip = Rect::from_min_max(Pos2::new(v_end_x + 10.0, r1.min.y + 34.0), Pos2::new(r1.max.x - 12.0, r1.max.y - 8.0));
                        if sub_clip.width() > 40.0 {
                            ui.painter_at(sub_clip).text(
                                Pos2::new(sub_clip.min.x, r1.min.y + 44.0),
                                egui::Align2::LEFT_CENTER,
                                size_sub,
                                egui::FontId::proportional(11.0),
                                size_sub_col,
                            );
                        }
                    }

                    // Tile 2: BLAKE3 (click to copy full hash)
                    let sense2 = if raw_hash.is_some() { Sense::click() } else { Sense::hover() };
                    let (r2, resp2) = ui.allocate_exact_size(Vec2::new(tile_w, tile_h), sense2);
                    let p = ui.painter();
                    let bg2 = if raw_hash.is_some() && resp2.hovered() { palette.hover_bg } else { palette.input_bg };
                    p.rect_filled(r2, CornerRadius::same(8), bg2);
                    p.rect_stroke(r2, CornerRadius::same(8), Stroke::new(1.0, palette.divider), egui::StrokeKind::Inside);
                    p.text(
                        Pos2::new(r2.min.x + 14.0, r2.min.y + 12.0),
                        egui::Align2::LEFT_TOP,
                        tr("BLAKE3"),
                        egui::FontId::proportional(11.0),
                        palette.text_muted,
                    );
                    let b_clip = Rect::from_min_max(Pos2::new(r2.min.x + 14.0, r2.min.y + 34.0), Pos2::new(r2.max.x - 14.0, r2.max.y - 10.0));
                    ui.painter_at(b_clip).text(
                        Pos2::new(b_clip.min.x, b_clip.center().y),
                        egui::Align2::LEFT_CENTER,
                        blake_display,
                        egui::FontId::monospace(13.0),
                        blake_col,
                    );
                    if let Some(full_h) = raw_hash
                        && resp2.on_hover_text(full_h).clicked()
                    {
                        action = Some(DiffPanelAction::CopyToClipboard(full_h.to_owned()));
                    }

                    // Tile 3: Format
                    let (r3, _) = ui.allocate_exact_size(Vec2::new(tile_w, tile_h), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(r3, CornerRadius::same(8), palette.input_bg);
                    p.rect_stroke(r3, CornerRadius::same(8), Stroke::new(1.0, palette.divider), egui::StrokeKind::Inside);
                    p.text(
                        Pos2::new(r3.min.x + 14.0, r3.min.y + 12.0),
                        egui::Align2::LEFT_TOP,
                        tr("Format"),
                        egui::FontId::proportional(11.0),
                        palette.text_muted,
                    );
                    let f_clip = Rect::from_min_max(Pos2::new(r3.min.x + 14.0, r3.min.y + 34.0), Pos2::new(r3.max.x - 14.0, r3.max.y - 10.0));
                    ui.painter_at(f_clip).text(
                        Pos2::new(f_clip.min.x, f_clip.center().y),
                        egui::Align2::LEFT_CENTER,
                        info.asset_kind,
                        egui::FontId::monospace(13.0),
                        palette.text,
                    );
                });
            });
        });
    });

    action
}

fn show_folder_header(ui: &mut Ui, group: &FolderGroup, palette: &LorePalette) -> Option<DiffPanelAction> {
    let mut action = None;
    let dir_label = if group.dir == "." { "./".to_owned() } else { format!("{}/", group.dir) };
    let all_staged = group.staged_files == group.total_files && group.total_files > 0;
    let count_str = group.total_files.to_string();
    let size_str = format_bytes(group.total_bytes);

    Frame::new().inner_margin(Margin::symmetric(18, 7)).show(ui, |ui| {
        let w = ui.available_width();
        ui.allocate_ui_with_layout(Vec2::new(w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(17.0), Sense::hover());
            paint_folder_icon_for_name(ui.painter(), ic_r, &group.dir, true);
            ui.label(RichText::new(dir_label).size(14.0).strong().monospace().color(palette.text));
            ui.label(
                RichText::new(tr_fmt("{count} files · {size}", &[("count", &count_str), ("size", &size_str)]))
                    .size(11.5)
                    .monospace()
                    .color(palette.text_muted),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if toolbar_icon_btn(ui, Icon::Trash2, false, palette.del_fg, tr("Discard"), palette).clicked() {
                    let paths: Vec<String> = group.entries.iter().map(|e| e.path.clone()).collect();
                    action = Some(DiffPanelAction::ResetFolderFiles(paths));
                }
                let cta_lbl =
                    if all_staged { format!("Unstage All ({})", group.total_files) } else { tr_fmt("Stage All ({count})", &[("count", &count_str)]) };
                let galley = ui.painter().layout_no_wrap(cta_lbl, egui::FontId::proportional(11.5), palette.on_accent);
                let (cta_r, cta_resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + 22.0, 28.0), Sense::click());
                ui.painter().rect_filled(cta_r, CornerRadius::same(7), palette.accent);
                ui.painter().galley(
                    Pos2::new(cta_r.center().x - galley.size().x * 0.5, cta_r.center().y - galley.size().y * 0.5),
                    galley,
                    palette.on_accent,
                );
                if cta_resp.clicked() {
                    let paths: Vec<String> = group.entries.iter().map(|e| e.path.clone()).collect();
                    action = Some(if all_staged { DiffPanelAction::UnstageFolderFiles(paths) } else { DiffPanelAction::StageFolderFiles(paths) });
                }
            });
        });
    });

    let (div_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(div_r, 0.0, palette.border);
    action
}

fn folder_type_summary(group: &FolderGroup) -> String {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for e in &group.entries {
        let ext = std::path::Path::new(&e.path).extension().and_then(|s| s.to_str()).unwrap_or("BIN").to_ascii_uppercase();
        *counts.entry(ext).or_insert(0) += 1;
    }
    let mut sorted: Vec<(String, usize)> = counts.into_iter().collect();
    sorted.sort_by_key(|a| std::cmp::Reverse(a.1));
    let total = group.entries.len().max(1);
    sorted.iter().take(3).map(|(ext, n)| format!("{ext} {:.0}%", *n as f64 / total as f64 * 100.0)).collect::<Vec<_>>().join(" · ")
}

fn show_folder_card(
    ui: &mut Ui,
    entry: &lorecraft_backend::StatusEntry,
    thumb_tex: Option<&TextureHandle>,
    orig_dims: Option<(u32, u32)>,
    card_w: f32,
    highlighted: bool,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    let mut action = None;
    let (r, resp) = ui.allocate_exact_size(Vec2::new(card_w, 204.0), Sense::click());
    let p = ui.painter();
    let stroke = if highlighted {
        Stroke::new(1.5, palette.accent)
    } else if resp.hovered() {
        Stroke::new(1.2, palette.accent_border)
    } else {
        Stroke::new(1.0, palette.border)
    };
    p.rect_filled(r, CornerRadius::same(10), palette.card_bg);
    p.rect_stroke(r, CornerRadius::same(10), stroke, egui::StrokeKind::Inside);

    // Dark rounded thumbnail viewport (`#0D0F14` / `palette.optical_bg`)
    let thumb_r = Rect::from_min_size(Pos2::new(r.min.x + 8.0, r.min.y + 8.0), Vec2::new(card_w - 16.0, 138.0));
    p.rect_filled(thumb_r, CornerRadius::same(7), palette.optical_bg);
    if let Some(tex) = thumb_tex {
        let draw_r = fit_image_rect_tight(thumb_r, tex.size_vec2(), 4.0);
        p.image(tex.id(), draw_r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    } else {
        paint_file_icon_for_path(p, Rect::from_center_size(thumb_r.center(), Vec2::splat(32.0)), &entry.path);
    }

    // Top-left interactive staged checkbox overlay (via `ui.interact` so horizontal cursor stays at `r.max.x`!)
    let cb_r = Rect::from_min_size(Pos2::new(thumb_r.min.x + 8.0, thumb_r.min.y + 8.0), Vec2::splat(16.0));
    let cb_resp = ui.interact(cb_r, ui.scope_id().with(("folder_card_cb", &entry.path)), Sense::click());
    let p = ui.painter();
    if entry.staged {
        p.rect_filled(cb_r, CornerRadius::same(4), palette.accent);
        paint_icon(p, cb_r.shrink(2.5), Icon::Check, Color32::WHITE);
    } else {
        p.rect_filled(cb_r, CornerRadius::same(4), palette.input_bg);
        p.rect_stroke(cb_r, CornerRadius::same(4), Stroke::new(1.2, palette.border), egui::StrokeKind::Inside);
    }

    // Top-right 18x18 status badge overlay
    let (fg, bg) = if entry.conflict_unresolved { (palette.conflict_fg, palette.conflict_bg) } else { palette.action_colors(entry.action) };
    let badge_r = Rect::from_min_size(Pos2::new(thumb_r.max.x - 24.0, thumb_r.min.y + 8.0), Vec2::splat(18.0));
    p.rect_filled(badge_r, CornerRadius::same(4), bg);
    p.text(badge_r.center(), egui::Align2::CENTER_CENTER, entry.action.badge(), egui::FontId::monospace(10.5), fg);

    // Clean 2-line footer: filename + dimensions/size (clicking card opens diff directly)
    let fname = entry.path.rsplit('/').next().unwrap_or(&entry.path);
    let clip = Rect::from_min_size(Pos2::new(r.min.x + 12.0, r.min.y + 154.0), Vec2::new(card_w - 24.0, 20.0));
    ui.painter_at(clip).text(Pos2::new(clip.min.x, clip.center().y), egui::Align2::LEFT_CENTER, fname, egui::FontId::monospace(12.0), palette.text);
    let meta = if entry.action == ChangeAction::Delete {
        tr("Deleted").to_owned()
    } else if let Some((w, h)) = orig_dims {
        format!("{w}×{h} · {}", format_bytes(entry.size))
    } else {
        format_bytes(entry.size)
    };
    p.text(Pos2::new(r.min.x + 12.0, r.min.y + 177.0), egui::Align2::LEFT_TOP, meta, egui::FontId::monospace(11.0), palette.text_muted);

    if cb_resp.clicked() {
        let paths = vec![entry.path.clone()];
        action = Some(if entry.staged { DiffPanelAction::UnstageFolderFiles(paths) } else { DiffPanelAction::StageFolderFiles(paths) });
    } else if resp.clicked() {
        action = Some(DiffPanelAction::SelectFileFromFolder(entry.path.clone()));
    }
    action
}

fn show_folder_gallery(
    ui: &mut Ui,
    group: &FolderGroup,
    thumbnails: &[(String, RgbaBitmap)],
    state: &mut DiffPanelState,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut action = show_folder_header(ui, group, palette);

    // Cache thumbnails + collect original image dimensions
    let mut dims_map: HashMap<&str, (u32, u32)> = HashMap::new();
    for (img_path, bmp) in thumbnails {
        dims_map.insert(img_path.as_str(), (bmp.orig_width, bmp.orig_height));
        state.folder_thumbs.entry(img_path.clone()).or_insert_with(|| upload_bitmap(ui.ctx(), &format!("thumb:{img_path}"), bmp));
    }

    let body_bg = if palette.is_dark { palette.canvas_bg } else { Color32::from_rgb(0xF7, 0xF9, 0xFC) };
    Frame::new().fill(body_bg).inner_margin(Margin::symmetric(20, 14)).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        egui::ScrollArea::vertical().id_salt("folder_wall").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 14.0;

            let filtered: Vec<&lorecraft_backend::StatusEntry> = group
                .entries
                .iter()
                .filter(|e| match state.folder_filter {
                    FolderFilter::All => true,
                    FolderFilter::Added => matches!(e.action, ChangeAction::Add | ChangeAction::Copy),
                    FolderFilter::Modified => matches!(e.action, ChangeAction::Modify | ChangeAction::Move | ChangeAction::Keep),
                    FolderFilter::Deleted => e.action == ChangeAction::Delete,
                })
                .collect();

            // Single unified filter-summary bar (`[All N] [+A Added] [~M Modified] [-D Deleted] | PNG 100%`)
            let bar_w = ui.available_width();
            let type_summary = folder_type_summary(group);
            ui.allocate_ui_with_layout(Vec2::new(bar_w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let total_s = group.total_files.to_string();
                let added_s = group.added.to_string();
                let mod_s = group.modified.to_string();
                let del_s = group.deleted.to_string();
                let chips = [
                    (FolderFilter::All, tr_fmt("All {count}", &[("count", &total_s)]), palette.text, palette.card_bg),
                    (FolderFilter::Added, tr_fmt("+{count} Added", &[("count", &added_s)]), palette.add_fg, palette.add_bg),
                    (FolderFilter::Modified, tr_fmt("~{count} Modified", &[("count", &mod_s)]), palette.mod_fg, palette.mod_bg),
                    (FolderFilter::Deleted, tr_fmt("-{count} Deleted", &[("count", &del_s)]), palette.del_fg, palette.del_bg),
                ];
                for (flt, lbl, fg, tint_bg) in chips {
                    let active = state.folder_filter == flt;
                    let (fill, text_col, stroke) = if active && flt == FolderFilter::All {
                        (palette.chrome_elev, palette.text, Stroke::new(1.0, palette.border))
                    } else if active {
                        (tint_bg, fg, Stroke::new(1.5, fg))
                    } else if flt == FolderFilter::All {
                        (palette.card_bg, palette.text_muted, Stroke::new(1.0, palette.divider))
                    } else {
                        (tint_bg, fg, Stroke::NONE)
                    };
                    let g = ui.painter().layout_no_wrap(lbl, egui::FontId::proportional(11.5), text_col);
                    let (cr, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 22.0, 26.0), Sense::click());
                    let p = ui.painter();
                    p.rect_filled(cr, CornerRadius::same(13), fill);
                    if stroke != Stroke::NONE {
                        p.rect_stroke(cr, CornerRadius::same(13), stroke, egui::StrokeKind::Inside);
                    }
                    p.galley(Pos2::new(cr.center().x - g.size().x * 0.5, cr.center().y - g.size().y * 0.5), g, text_col);
                    if resp.clicked() {
                        state.folder_filter = flt;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(type_summary).size(11.0).monospace().color(palette.text_muted));
                });
            });

            // 4-column Thumbnail Wall starts immediately below the filter bar (`V3-D03`/`V3-L03`)
            if filtered.is_empty() {
                ui.add_space(24.0);
                ui.label(RichText::new(tr("No files match this filter.")).size(12.5).color(palette.text_muted));
            }
            let gap = 14.0;
            let cols = 4usize;
            let avail_w = ui.available_width();
            let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(180.0);
            for (row_idx, chunk) in filtered.chunks(cols).enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (col_idx, entry) in chunk.iter().enumerate() {
                        let tex = state.folder_thumbs.get(&entry.path);
                        let dims = dims_map.get(entry.path.as_str()).copied();
                        let hl = row_idx == 0 && col_idx == 0;
                        if let Some(a) = show_folder_card(ui, entry, tex, dims, card_w, hl, palette) {
                            action = Some(a);
                        }
                    }
                });
            }
        });
    });

    action
}

/// Renders the redesigned per-file revision history modal (`lore file history`).
pub fn show_file_history_modal(
    ctx: &egui::Context,
    modal: &mut Option<(String, Vec<FileHistoryEntry>)>,
    palette: &LorePalette,
) -> Option<DiffPanelAction> {
    let (file_path, entries) = modal.as_ref()?;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        *modal = None;
        return None;
    }

    let mut action = None;
    let mut close_clicked = false;

    if modal_scrim(ctx, "lorecraft_file_history_scrim", palette) {
        *modal = None;
        return None;
    }

    egui::Window::new(tr("File History"))
        .id(egui::Id::NULL.with("lorecraft_file_history_modal"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(680.0, 448.0))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            Frame::new()
                .fill(palette.card_bg)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(0))
                .shadow(egui::epaint::Shadow { offset: [0, 14], blur: 32, spread: 0, color: Color32::from_black_alpha(88) }),
        )
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if modal_header(ui, Some(Icon::Clock), tr("File History"), Some(file_path), palette) {
                close_clicked = true;
            }

            Frame::new().inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("file_history_rows").max_height(322.0).auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    if entries.is_empty() {
                        ui.add_space(40.0);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new(tr("No revisions found for this file.")).size(12.5).color(palette.text_muted));
                        });
                        return;
                    }
                    let row_w = ui.available_width();
                    for item in entries {
                        if let Some(a) = show_file_history_row(ui, item, file_path, row_w, palette) {
                            action = Some(a);
                        }
                    }
                });
            });

            // Footer divider + revision count + centered Close button
            let (div_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(div_r, 0.0, palette.divider);
            Frame::new().inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                centered_row(ui, 28.0, |ui| {
                    let count_str = entries.len().to_string();
                    ui.label(RichText::new(tr_fmt("{count} revisions", &[("count", &count_str)])).size(11.5).color(palette.text_muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if secondary_button(ui, tr("Close"), Some(72.0), 28.0, true, palette).clicked() {
                            close_clicked = true;
                        }
                    });
                });
            });
        });

    if close_clicked || action.is_some() {
        *modal = None;
    }
    action
}

fn show_file_history_row(ui: &mut Ui, item: &FileHistoryEntry, file_path: &str, row_w: f32, palette: &LorePalette) -> Option<DiffPanelAction> {
    let mut action = None;
    let row_h = 56.0;
    let (rect, row_resp) = ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::hover());

    // Reserve fixed 74px on the right for two centered Lucide icon buttons (`Open` + `Restore`)
    let btn_w = 28.0;
    let btn_h = 28.0;
    let btn_gap = 6.0;
    let restore_rect = Rect::from_min_size(Pos2::new(rect.max.x - 12.0 - btn_w, rect.center().y - btn_h * 0.5), Vec2::new(btn_w, btn_h));
    let open_rect = Rect::from_min_size(Pos2::new(restore_rect.min.x - btn_gap - btn_w, rect.center().y - btn_h * 0.5), Vec2::new(btn_w, btn_h));

    let open_resp = ui.interact(open_rect, ui.scope_id().with(("fh_open", &item.revision)), Sense::click());
    let restore_resp = ui.interact(restore_rect, ui.scope_id().with(("fh_restore", &item.revision)), Sense::click());

    let p = ui.painter();
    let row_hovered = row_resp.hovered() || open_resp.hovered() || restore_resp.hovered();
    p.rect_filled(rect, CornerRadius::same(8), if row_hovered { palette.hover_bg } else { palette.sidebar_bg });
    p.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0, if row_hovered { palette.selected_border } else { palette.divider }),
        egui::StrokeKind::Inside,
    );

    // Status badge pill (replaces ugly `[!]` / `[A]` brackets)
    let (fg, bg) = palette.action_colors(item.action);
    let badge_r = Rect::from_min_size(Pos2::new(rect.min.x + 12.0, rect.min.y + 10.0), Vec2::new(22.0, 20.0));
    paint_badge_pill(p, badge_r, item.action.badge(), fg, bg, true);

    // Revision number pill
    let rev_lbl = format!("#{}", item.revision_number);
    let rev_g = p.layout_no_wrap(rev_lbl, egui::FontId::monospace(11.5), palette.accent_text);
    let rev_x = badge_r.max.x + 10.0;
    p.galley(Pos2::new(rev_x, badge_r.center().y - rev_g.size().y * 0.5), rev_g.clone(), palette.accent_text);

    // Strictly clipped commit message (NEVER overflows over `Open` / `Restore`!)
    let msg_x = rev_x + rev_g.size().x + 8.0;
    let msg_max_x = (open_rect.min.x - 12.0).max(msg_x + 40.0);
    let msg_clip = Rect::from_min_max(Pos2::new(msg_x, rect.min.y + 6.0), Pos2::new(msg_max_x, rect.min.y + 30.0));
    let summary = item.message.lines().next().unwrap_or(&item.message).trim();
    ui.painter_at(msg_clip).text(
        Pos2::new(msg_x, badge_r.center().y),
        egui::Align2::LEFT_CENTER,
        summary,
        egui::FontId::proportional(12.5),
        palette.text,
    );

    // Second line: quiet metadata (`author · time · size`), also clipped cleanly
    let ts = item.timestamp_ms.map(format_timestamp_ms).unwrap_or_default();
    let meta = if item.author.trim().is_empty() {
        format!("{ts} · {}", format_bytes(item.size))
    } else {
        format!("{} · {ts} · {}", item.author.trim(), format_bytes(item.size))
    };
    let meta_clip = Rect::from_min_max(Pos2::new(badge_r.min.x, rect.min.y + 32.0), Pos2::new(msg_max_x, rect.max.y - 4.0));
    ui.painter_at(meta_clip).text(
        Pos2::new(badge_r.min.x, meta_clip.center().y),
        egui::Align2::LEFT_CENTER,
        meta,
        egui::FontId::monospace(10.5),
        palette.text_muted,
    );

    // Paint mathematically centered Lucide icon buttons (`Eye` Open & `RotateCcw` Restore)
    for (r, resp, ic) in [(open_rect, &open_resp, Icon::Eye), (restore_rect, &restore_resp, Icon::RotateCcw)] {
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        p.rect_filled(r, CornerRadius::same(6), if resp.hovered() { palette.selected_bg } else { palette.card_bg });
        p.rect_stroke(
            r,
            CornerRadius::same(6),
            Stroke::new(1.0, if resp.hovered() { palette.accent_border } else { palette.border }),
            egui::StrokeKind::Inside,
        );
        paint_icon(p, Rect::from_center_size(r.center(), Vec2::splat(14.0)), ic, if resp.hovered() { palette.accent_text } else { palette.text_sec });
    }

    if !summary.is_empty() {
        row_resp.on_hover_text(&item.message);
    }

    if open_resp.on_hover_text(tr("Open")).clicked() {
        action = Some(DiffPanelAction::SelectHistoryFile { revision: item.revision.clone(), file_path: file_path.to_owned() });
    } else if restore_resp.on_hover_text(tr("Restore")).clicked() {
        action = Some(DiffPanelAction::RestoreHistoryFile { revision: item.revision.clone(), file_path: file_path.to_owned() });
    }
    action
}

fn upload_bitmap(ctx: &egui::Context, name: &str, bmp: &RgbaBitmap) -> TextureHandle {
    let img = ColorImage::from_rgba_unmultiplied([bmp.width as usize, bmp.height as usize], &bmp.rgba);
    ctx.load_texture(name, img, TextureOptions::LINEAR)
}
