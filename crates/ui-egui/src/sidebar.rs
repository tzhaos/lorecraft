//! Left sidebar (`304px`) aligned 1:1 with `V3-D01 / V3-L01 / V3-D05 / V3-L04` in `LoreCraft_v3.figcraft`.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Local};
use egui::{Color32, CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use lorecraft_backend::{ChangeAction, RevisionSummary, StatusEntry};
use lorecraft_engine::{ActiveSelection, DagRowLayout, LoreEngine, SidebarTab};
use lorecraft_preview::{is_image_path, is_tabular_path};

use crate::i18n::{tr, tr_fmt};
use crate::icons::{CheckState, Icon, intent_checkbox, paint_icon, ui_icon};
use crate::palette::LorePalette;
use crate::widgets::centered_row;

/// Mutable form state for the sidebar filters, folder collapse state, and commit/metadata composer.
#[derive(Clone, Debug)]
pub struct SidebarState {
    pub tab: SidebarTab,
    pub filter_query: String,
    pub group_by_folder: bool,
    pub collapsed_folders: BTreeSet<String>,
    pub commit_summary: String,
    pub commit_description: String,
    pub amend_latest: bool,
    pub show_meta_input: bool,
    pub metadata_pairs: Vec<(String, String)>,
    pub new_meta_key: String,
    pub new_meta_val: String,
    pub history_query: String,
}

impl Default for SidebarState {
    fn default() -> Self {
        Self {
            tab: SidebarTab::Changes,
            filter_query: String::new(),
            group_by_folder: true,
            collapsed_folders: BTreeSet::new(),
            commit_summary: String::new(),
            commit_description: String::new(),
            amend_latest: false,
            show_meta_input: false,
            metadata_pairs: Vec::new(),
            new_meta_key: String::new(),
            new_meta_val: String::new(),
            history_query: String::new(),
        }
    }
}

/// Actions emitted by the left sidebar.
pub enum SidebarAction {
    ToggleGroupByFolder(bool),
    FullScan,
    StagePaths(Vec<String>),
    UnstagePaths(Vec<String>),
    ResetPaths { paths: Vec<String>, purge: bool },
    SelectFile(String),
    SelectFolder(String),
    RevealInExplorer(String),
    LoadFileHistory(String),
    Commit { message: String, metadata: BTreeMap<String, String>, amend: bool },
    InspectRevision(String),
    RefreshHistory,
}

/// Renders the complete `304px` left sidebar (`Changes` | `History`) matching `V3-D01 / V3-L01 / V3-D05 / V3-L04`.
pub fn show_sidebar(
    ui: &mut Ui,
    engine: &LoreEngine,
    state: &mut SidebarState,
    _default_author: &str,
    palette: &LorePalette,
) -> Option<SidebarAction> {
    let mut action = None;

    // 1. Top Tab Bar (`h = 42px`, aligned flush with right-hand file toolbar)
    Frame::new().inner_margin(Margin::symmetric(10, 7)).show(ui, |ui| {
        ui.columns(2, |cols| {
            let c_active = state.tab == SidebarTab::Changes;
            let (c_rect, c_resp) = cols[0].allocate_exact_size(Vec2::new(cols[0].available_width(), 28.0), Sense::click());
            let cp = cols[0].painter();
            if c_active {
                cp.rect_filled(c_rect, CornerRadius::same(7), palette.chrome_elev);
                cp.rect_stroke(c_rect, CornerRadius::same(7), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
            } else if c_resp.hovered() {
                cp.rect_filled(c_rect, CornerRadius::same(7), palette.hover_bg);
            }
            let c_lbl_col = if c_active { palette.text } else { palette.text_sec };
            let c_lbl = cp.layout_no_wrap(tr("Changes").to_owned(), egui::FontId::proportional(12.5), c_lbl_col);
            let c_lbl_size = c_lbl.size();
            let count_txt = engine.status_entries.len().to_string();
            let count_w = (count_txt.len() as f32 * 7.5 + 14.0).max(24.0);
            let gap = 6.0;
            let group_w = c_lbl_size.x + gap + count_w;
            let gx = c_rect.center().x - group_w * 0.5;
            cp.galley(Pos2::new(gx, c_rect.center().y - c_lbl_size.y * 0.5), c_lbl, c_lbl_col);
            let pill_r = Rect::from_min_size(Pos2::new(gx + c_lbl_size.x + gap, c_rect.center().y - 8.5), Vec2::new(count_w, 17.0));
            cp.rect_filled(pill_r, CornerRadius::same(8), palette.accent_soft);
            cp.text(pill_r.center(), egui::Align2::CENTER_CENTER, count_txt, egui::FontId::monospace(10.5), palette.accent_text);
            if c_resp.clicked() {
                state.tab = SidebarTab::Changes;
            }

            let h_active = state.tab == SidebarTab::History;
            let (h_rect, h_resp) = cols[1].allocate_exact_size(Vec2::new(cols[1].available_width(), 28.0), Sense::click());
            let hp = cols[1].painter();
            if h_active {
                hp.rect_filled(h_rect, CornerRadius::same(7), palette.chrome_elev);
                hp.rect_stroke(h_rect, CornerRadius::same(7), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
            } else if h_resp.hovered() {
                hp.rect_filled(h_rect, CornerRadius::same(7), palette.hover_bg);
            }
            let h_lbl_col = if h_active { palette.text } else { palette.text_sec };
            let h_lbl = hp.layout_no_wrap(tr("History").to_owned(), egui::FontId::proportional(12.5), h_lbl_col);
            let h_lbl_size = h_lbl.size();
            let h_group_w = 13.0 + 6.0 + h_lbl_size.x;
            let hx = h_rect.center().x - h_group_w * 0.5;
            let h_icon_r = Rect::from_min_size(Pos2::new(hx, h_rect.center().y - 6.5), Vec2::splat(13.0));
            paint_icon(hp, h_icon_r, Icon::Clock, if h_active { palette.accent_text } else { palette.text_sec });
            hp.galley(Pos2::new(h_icon_r.max.x + 6.0, h_rect.center().y - h_lbl_size.y * 0.5), h_lbl, h_lbl_col);
            if h_resp.clicked() {
                state.tab = SidebarTab::History;
                action = Some(SidebarAction::RefreshHistory);
            }
        });
    });

    paint_hairline(ui, palette.border);

    match state.tab {
        SidebarTab::Changes => {
            if let Some(a) = show_changes_sidebar(ui, engine, state, palette) {
                action = Some(a);
            }
        }
        SidebarTab::History => {
            if let Some(a) = show_history_sidebar(ui, engine, state, palette) {
                action = Some(a);
            }
        }
    }

    action
}

fn kv_add_open_id() -> egui::Id {
    egui::Id::NULL.with("lorecraft_kv_add_open")
}

fn show_changes_sidebar(ui: &mut Ui, engine: &LoreEngine, state: &mut SidebarState, palette: &LorePalette) -> Option<SidebarAction> {
    let mut action = None;
    let total = engine.status_entries.len();
    let staged = engine.staged_count();

    // 2. Lean Filter Row (`V3-D01` / `V3-L01`): Search input + compact icon-only Refresh button
    Frame::new().fill(palette.sidebar_bg).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
        centered_row(ui, 28.0, |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let refresh_w = 28.0;
            let search_w = (ui.available_width() - refresh_w - 6.0).max(120.0);
            Frame::new()
                .fill(palette.input_bg)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.set_width((search_w - 16.0).max(80.0));
                    centered_row(ui, 20.0, |ui| {
                        ui_icon(ui, Icon::Search, 13.0, palette.text_muted);
                        ui.add(
                            egui::TextEdit::singleline(&mut state.filter_query)
                                .frame(Frame::NONE)
                                .hint_text(tr("Filter files..."))
                                .desired_width(ui.available_width()),
                        );
                    });
                });

            let (scan_rect, scan_resp) = ui.allocate_exact_size(Vec2::splat(refresh_w), Sense::click());
            let sp = ui.painter();
            if scan_resp.hovered() {
                sp.rect_filled(scan_rect, CornerRadius::same(7), palette.hover_bg);
                sp.rect_stroke(scan_rect, CornerRadius::same(7), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
            }
            paint_icon(
                sp,
                Rect::from_center_size(scan_rect.center(), Vec2::splat(14.0)),
                Icon::Refresh,
                if scan_resp.hovered() { palette.text } else { palette.text_sec },
            );
            if scan_resp.on_hover_text(tr("Rescan working tree")).clicked() {
                action = Some(SidebarAction::FullScan);
            }
        });
    });

    // 3. Clean Selection Bar (`V3-D01` / `V3-L01`): Custom Indigo Checkbox + "N / M staged" + [Tree | List] toggle
    Frame::new().fill(palette.sidebar_bg).inner_margin(Margin::symmetric(12, 4)).show(ui, |ui| {
        centered_row(ui, 24.0, |ui| {
            let chk_state = if total > 0 && staged == total {
                CheckState::Checked
            } else if staged > 0 {
                CheckState::Indeterminate
            } else {
                CheckState::Unchecked
            };
            if intent_checkbox(ui, chk_state, palette.accent, palette.input_bg, palette.border).clicked() {
                let all_paths: Vec<String> = engine.status_entries.iter().map(|e| e.path.clone()).collect();
                action = Some(if chk_state == CheckState::Checked {
                    SidebarAction::UnstagePaths(all_paths)
                } else {
                    SidebarAction::StagePaths(all_paths)
                });
            }
            ui.add_space(4.0);
            let staged_s = staged.to_string();
            let total_s = total.to_string();
            ui.label(
                RichText::new(tr_fmt("{staged} / {total} staged", &[("staged", &staged_s), ("total", &total_s)])).size(11.5).color(palette.text_sec),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Compact [Tree | List] view toggle icons neatly aligned on the right
                let (tog_rect, _) = ui.allocate_exact_size(Vec2::new(50.0, 22.0), Sense::hover());
                ui.painter().rect_filled(tog_rect, CornerRadius::same(5), palette.input_bg);
                ui.painter().rect_stroke(tog_rect, CornerRadius::same(5), Stroke::new(1.0, palette.divider), egui::StrokeKind::Inside);

                let left_r = Rect::from_min_size(Pos2::new(tog_rect.min.x + 2.0, tog_rect.min.y + 2.0), Vec2::new(22.0, 18.0));
                let right_r = Rect::from_min_size(Pos2::new(tog_rect.min.x + 26.0, tog_rect.min.y + 2.0), Vec2::new(22.0, 18.0));
                let l_resp = ui.interact(left_r, ui.scope_id().with("view_tree"), Sense::click()).on_hover_text(tr("Tree view"));
                let r_resp = ui.interact(right_r, ui.scope_id().with("view_flat"), Sense::click()).on_hover_text(tr("Flat list"));

                if state.group_by_folder {
                    ui.painter().rect_filled(left_r, CornerRadius::same(4), palette.accent_soft);
                    ui.painter().rect_stroke(left_r, CornerRadius::same(4), Stroke::new(1.0, palette.accent_border), egui::StrokeKind::Inside);
                } else {
                    ui.painter().rect_filled(right_r, CornerRadius::same(4), palette.accent_soft);
                    ui.painter().rect_stroke(right_r, CornerRadius::same(4), Stroke::new(1.0, palette.accent_border), egui::StrokeKind::Inside);
                }
                paint_icon(
                    ui.painter(),
                    left_r.shrink(3.0),
                    Icon::Tree,
                    if state.group_by_folder { palette.accent_text } else { palette.text_muted },
                );
                paint_icon(
                    ui.painter(),
                    right_r.shrink(3.0),
                    Icon::List,
                    if !state.group_by_folder { palette.accent_text } else { palette.text_muted },
                );

                if l_resp.clicked() && !state.group_by_folder {
                    state.group_by_folder = true;
                    action = Some(SidebarAction::ToggleGroupByFolder(true));
                }
                if r_resp.clicked() && state.group_by_folder {
                    state.group_by_folder = false;
                    action = Some(SidebarAction::ToggleGroupByFolder(false));
                }
            });
        });
    });
    paint_hairline(ui, palette.divider);

    // 4. Scrollable File Tree / List occupying all remaining space above pinned Commit Composer
    let kv_add_open = ui.ctx().data_mut(|d| d.get_temp::<bool>(kv_add_open_id()).unwrap_or(state.show_meta_input));
    let extra_meta_h = if kv_add_open { 58.0 + if state.metadata_pairs.is_empty() { 0.0 } else { 26.0 } } else { 0.0 };
    let composer_h = 158.0 + extra_meta_h;
    let list_h = (ui.available_height() - composer_h).max(110.0);
    let query = state.filter_query.trim().to_ascii_lowercase();

    egui::ScrollArea::vertical().id_salt("changes_tree_scroll").min_scrolled_height(list_h).max_height(list_h).show(ui, |ui| {
        ui.set_min_height(list_h);
        ui.set_width(ui.available_width());
        ui.add_space(4.0);

        if engine.status_entries.is_empty() {
            ui.add_space(32.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(tr("Working tree is clean")).size(13.0).strong().color(palette.text_sec));
                ui.label(RichText::new(tr("Edit or add assets, or click Rescan.")).size(11.5).color(palette.text_muted));
            });
        } else if state.group_by_folder {
            // Render root-level files directly at the top WITHOUT any synthetic `./` folder header
            for group in engine.folder_groups.iter().filter(|g| is_root_dir(&g.dir)) {
                for entry in &group.entries {
                    if !query.is_empty() && !entry.path.to_ascii_lowercase().contains(&query) {
                        continue;
                    }
                    if let Some(a) = render_status_row(ui, entry, &engine.selection, palette, RowIndent::TreeRoot) {
                        action = Some(a);
                    }
                }
            }

            // Render real subdirectories with clean folder rows (icon + name + file count only)
            for group in engine.folder_groups.iter().filter(|g| !is_root_dir(&g.dir)) {
                if !query.is_empty()
                    && !group.dir.to_ascii_lowercase().contains(&query)
                    && !group.entries.iter().any(|e| e.path.to_ascii_lowercase().contains(&query))
                {
                    continue;
                }
                let collapsed = state.collapsed_folders.contains(&group.dir);
                let is_folder_sel = matches!(&engine.selection, ActiveSelection::WorkingFolder(d) if d == &group.dir);
                if let Some(a) = render_folder_row(ui, group, collapsed, is_folder_sel, &mut state.collapsed_folders, palette) {
                    action = Some(a);
                }
                if !collapsed {
                    for entry in &group.entries {
                        if !query.is_empty() && !entry.path.to_ascii_lowercase().contains(&query) {
                            continue;
                        }
                        if let Some(a) = render_status_row(ui, entry, &engine.selection, palette, RowIndent::TreeChild) {
                            action = Some(a);
                        }
                    }
                }
            }
        } else {
            for entry in &engine.status_entries {
                if !query.is_empty() && !entry.path.to_ascii_lowercase().contains(&query) {
                    continue;
                }
                if let Some(a) = render_status_row(ui, entry, &engine.selection, palette, RowIndent::Flat) {
                    action = Some(a);
                }
            }
        }
    });

    paint_hairline(ui, palette.border);

    // 5. Pinned Bottom Lean Commit Composer & Collapsible 1-Line Metadata Strip (`V3-D01` / `V3-L01`)
    if let Some(a) = show_commit_composer(ui, engine, state, palette) {
        action = Some(a);
    }

    action
}

fn is_root_dir(dir: &str) -> bool {
    dir.is_empty() || dir == "."
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowIndent {
    Flat,
    TreeRoot,
    TreeChild,
}

fn render_folder_row(
    ui: &mut Ui,
    group: &lorecraft_preview::FolderGroup,
    collapsed: bool,
    is_selected: bool,
    collapsed_set: &mut BTreeSet<String>,
    palette: &LorePalette,
) -> Option<SidebarAction> {
    let mut action = None;
    let row_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), 28.0));
    let bg_rect = row_rect.shrink2(Vec2::new(6.0, 1.0));
    if is_selected {
        ui.painter().rect_filled(bg_rect, CornerRadius::same(6), palette.selected_bg);
        ui.painter().rect_stroke(bg_rect, CornerRadius::same(6), Stroke::new(1.0, palette.selected_border), egui::StrokeKind::Inside);
    }

    Frame::new().inner_margin(Margin { left: 8, right: 12, top: 4, bottom: 4 }).show(ui, |ui| {
        ui.set_height(20.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let (chev_r, chev_resp) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::click());
            paint_icon(ui.painter(), chev_r, if collapsed { Icon::ChevronRight } else { Icon::ChevronDown }, palette.text_muted);
            if chev_resp.clicked() {
                if collapsed {
                    collapsed_set.remove(&group.dir);
                } else {
                    collapsed_set.insert(group.dir.clone());
                }
            }

            let chk = if group.staged_files == group.total_files && group.total_files > 0 {
                CheckState::Checked
            } else if group.staged_files > 0 {
                CheckState::Indeterminate
            } else {
                CheckState::Unchecked
            };
            if intent_checkbox(ui, chk, palette.accent, palette.input_bg, palette.border).clicked() {
                let paths: Vec<String> = group.entries.iter().map(|e| e.path.clone()).collect();
                action = Some(if chk == CheckState::Checked { SidebarAction::UnstagePaths(paths) } else { SidebarAction::StagePaths(paths) });
            }

            ui_icon(ui, Icon::Folder, 14.0, palette.text_sec);
            let dir_lbl = format!("{}/", group.dir);
            let max_dir_w = (ui.available_width() - 28.0).max(40.0);
            let dir_resp = ui.allocate_ui_with_layout(Vec2::new(max_dir_w, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(dir_lbl).size(12.0).strong().monospace().color(palette.text)).truncate().sense(Sense::click()))
            });
            if dir_resp.inner.clicked() {
                action = Some(SidebarAction::SelectFolder(group.dir.clone()));
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(group.total_files.to_string()).size(11.0).monospace().color(palette.text_muted));
            });
        });
    });

    action
}

fn render_status_row(
    ui: &mut Ui,
    entry: &StatusEntry,
    selection: &ActiveSelection,
    palette: &LorePalette,
    indent: RowIndent,
) -> Option<SidebarAction> {
    let mut action = None;
    let is_selected = matches!(selection, ActiveSelection::WorkingFile(p) if p == &entry.path);
    let left_pad = match indent {
        RowIndent::Flat => 12,
        RowIndent::TreeRoot => 25,
        RowIndent::TreeChild => 34,
    };

    let resp = Frame::new()
        .fill(if is_selected { palette.selected_bg } else { Color32::TRANSPARENT })
        .stroke(if is_selected { Stroke::new(1.0, palette.selected_border) } else { Stroke::NONE })
        .corner_radius(CornerRadius::same(6))
        .outer_margin(Margin::symmetric(6, 1))
        .inner_margin(Margin { left: left_pad - 6, right: 6, top: 4, bottom: 4 })
        .show(ui, |ui| {
            ui.set_height(20.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let chk = if entry.staged { CheckState::Checked } else { CheckState::Unchecked };
                if intent_checkbox(ui, chk, palette.accent, palette.input_bg, palette.border).clicked() {
                    let paths = vec![entry.path.clone()];
                    action = Some(if entry.staged { SidebarAction::UnstagePaths(paths) } else { SidebarAction::StagePaths(paths) });
                }

                let (f_icon, f_col) = file_icon_for_path(&entry.path, palette);
                ui_icon(ui, f_icon, 13.5, f_col);

                let display_name = match indent {
                    RowIndent::TreeChild => entry.path.rsplit_once('/').map_or(entry.path.as_str(), |(_, f)| f),
                    RowIndent::TreeRoot | RowIndent::Flat => entry.path.as_str(),
                };
                let text_col = if entry.staged || is_selected { palette.text } else { palette.text_sec };
                let max_name_w = (ui.available_width() - 22.0).max(40.0);
                let label_resp = ui.allocate_ui_with_layout(Vec2::new(max_name_w, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(display_name).size(11.8).monospace().color(text_col)).truncate().sense(Sense::click()))
                });
                if label_resp.inner.clicked() {
                    action = Some(SidebarAction::SelectFile(entry.path.clone()));
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (fg, _) =
                        if entry.conflict_unresolved { (palette.conflict_fg, palette.conflict_bg) } else { palette.action_colors(entry.action) };
                    let badge = if entry.conflict_unresolved { "!" } else { entry.action.badge() };
                    ui.label(RichText::new(badge).size(11.0).monospace().strong().color(fg));
                });
            });
        })
        .response;

    resp.context_menu(|ui| {
        if entry.staged {
            if ui.button(tr("Unstage file")).clicked() {
                action = Some(SidebarAction::UnstagePaths(vec![entry.path.clone()]));
                ui.close();
            }
        } else if ui.button(tr("Stage file")).clicked() {
            action = Some(SidebarAction::StagePaths(vec![entry.path.clone()]));
            ui.close();
        }
        if ui.button(tr("File History")).clicked() {
            action = Some(SidebarAction::LoadFileHistory(entry.path.clone()));
            ui.close();
        }
        if ui.button(tr("Reveal in File Explorer")).clicked() {
            action = Some(SidebarAction::RevealInExplorer(entry.path.clone()));
            ui.close();
        }
        ui.separator();
        let is_added = entry.action == ChangeAction::Add;
        if ui.button(if is_added { tr("Discard (Delete Untracked)") } else { tr("Discard Changes (Reset)") }).clicked() {
            action = Some(SidebarAction::ResetPaths { paths: vec![entry.path.clone()], purge: is_added });
            ui.close();
        }
    });

    action
}

fn file_icon_for_path(path: &str, palette: &LorePalette) -> (Icon, Color32) {
    if is_image_path(path) {
        (Icon::FileImg, palette.accent_text)
    } else if is_tabular_path(path) {
        (Icon::Table, palette.accent_text)
    } else {
        let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if matches!(ext.as_str(), "safetensors" | "pt" | "pth" | "uasset" | "umap" | "fbx" | "glb" | "parquet" | "h5" | "bin") {
            (Icon::FileBin, palette.meta_fg)
        } else {
            (Icon::FileCode, palette.text_sec)
        }
    }
}

fn show_commit_composer(ui: &mut Ui, engine: &LoreEngine, state: &mut SidebarState, palette: &LorePalette) -> Option<SidebarAction> {
    let mut action = None;
    let staged = engine.staged_count();

    Frame::new().fill(palette.sidebar_bg).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
        // Unified clean commit message card (Summary + hairline + Description)
        Frame::new()
            .fill(palette.input_bg)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.commit_summary)
                        .frame(Frame::NONE)
                        .hint_text(tr("Summary (required)"))
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(4.0);
                paint_hairline(ui, palette.divider);
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::multiline(&mut state.commit_description)
                        .frame(Frame::NONE)
                        .hint_text(tr("Description (optional)"))
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                );
            });

        // Optional Lore `--metadata key=value` drawer (hidden by default; zero clutter on normal commits)
        let kv_id = kv_add_open_id();
        let mut kv_add_open = ui.ctx().data_mut(|d| d.get_temp::<bool>(kv_id).unwrap_or(state.show_meta_input));
        if kv_add_open {
            ui.add_space(6.0);
            if !state.metadata_pairs.is_empty() {
                let mut remove_idx = None;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                    for (idx, (k, v)) in state.metadata_pairs.iter().enumerate() {
                        Frame::new()
                            .fill(palette.meta_bg)
                            .stroke(Stroke::new(1.0, palette.meta_border))
                            .corner_radius(CornerRadius::same(5))
                            .inner_margin(Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    ui.label(RichText::new(format!("{k}={v}")).size(10.5).monospace().color(palette.meta_fg));
                                    if ui
                                        .add(egui::Label::new(RichText::new("×").size(10.5).color(palette.text_muted)).sense(Sense::click()))
                                        .clicked()
                                    {
                                        remove_idx = Some(idx);
                                    }
                                });
                            });
                    }
                });
                if let Some(i) = remove_idx {
                    state.metadata_pairs.remove(i);
                }
                ui.add_space(4.0);
            }
            centered_row(ui, 24.0, |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let add_btn_w = 44.0;
                let inputs_w = (ui.available_width() - add_btn_w - 10.0).max(120.0);
                let key_w = (inputs_w * 0.44).max(56.0);
                let val_w = (inputs_w - key_w).max(64.0);

                let key_resp = ui.add(egui::TextEdit::singleline(&mut state.new_meta_key).hint_text(tr("key")).desired_width(key_w));
                let val_resp = ui.add(egui::TextEdit::singleline(&mut state.new_meta_val).hint_text(tr("value")).desired_width(val_w));
                let enter_submit = (key_resp.lost_focus() || val_resp.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let add_g = ui.painter().layout_no_wrap(tr("Add").to_owned(), egui::FontId::proportional(11.0), palette.text);
                let (add_r, add_resp) = ui.allocate_exact_size(Vec2::new(add_btn_w, 22.0), Sense::click());
                ui.painter().rect_filled(add_r, CornerRadius::same(5), if add_resp.hovered() { palette.hover_bg } else { palette.chrome_elev });
                ui.painter().rect_stroke(add_r, CornerRadius::same(5), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
                ui.painter().galley(Pos2::new(add_r.center().x - add_g.size().x * 0.5, add_r.center().y - add_g.size().y * 0.5), add_g, palette.text);

                if (add_resp.clicked() || enter_submit) && !state.new_meta_key.trim().is_empty() {
                    state.metadata_pairs.push((state.new_meta_key.trim().to_owned(), state.new_meta_val.trim().to_owned()));
                    state.new_meta_key.clear();
                    state.new_meta_val.clear();
                }
            });
        }

        ui.add_space(8.0);

        // Single clean action bar: Left = Amend + subtle Metadata toggle; Right = centered Commit CTA
        let can_commit = !state.commit_summary.trim().is_empty() && (state.amend_latest || staged > 0);
        let staged_s = staged.to_string();
        let btn_text = if state.amend_latest {
            if staged > 0 { tr_fmt("Amend ({count})", &[("count", &staged_s)]) } else { tr("Amend").to_owned() }
        } else if staged > 0 {
            tr_fmt("Commit ({count})", &[("count", &staged_s)])
        } else {
            tr("Commit").to_owned()
        };

        centered_row(ui, 30.0, |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            // Compact Amend toggle — checkbox + text mathematically centered on the exact 30px row axis
            let chk = if state.amend_latest { CheckState::Checked } else { CheckState::Unchecked };
            let box_clicked = intent_checkbox(ui, chk, palette.accent, palette.input_bg, palette.border).clicked();
            let lbl_col = if state.amend_latest { palette.text } else { palette.text_muted };
            let amend_g = ui.painter().layout_no_wrap(tr("Amend").to_owned(), egui::FontId::proportional(11.5), lbl_col);
            let (amend_r, amend_resp) = ui.allocate_exact_size(Vec2::new(amend_g.size().x + 2.0, 24.0), Sense::click());
            ui.painter().galley(Pos2::new(amend_r.min.x, (amend_r.center().y - amend_g.size().y * 0.5).round()), amend_g, lbl_col);
            if box_clicked || amend_resp.clicked() {
                state.amend_latest = !state.amend_latest;
            }

            // Quiet optional Lore `--metadata` toggle (collapsed by default)
            ui.add_space(4.0);
            let meta_lbl = if state.metadata_pairs.is_empty() {
                tr("Metadata").to_owned()
            } else {
                format!("{} ({})", tr("Metadata"), state.metadata_pairs.len())
            };
            let meta_fg = if kv_add_open || !state.metadata_pairs.is_empty() { palette.text_sec } else { palette.text_muted };
            let mg = ui.painter().layout_no_wrap(meta_lbl, egui::FontId::proportional(11.5), meta_fg);
            let (mr, mresp) = ui.allocate_exact_size(Vec2::new(mg.size().x + 10.0, 24.0), Sense::click());
            if mresp.hovered() || kv_add_open {
                ui.painter().rect_filled(mr, CornerRadius::same(5), palette.hover_bg);
            }
            ui.painter().galley(Pos2::new((mr.center().x - mg.size().x * 0.5).round(), (mr.center().y - mg.size().y * 0.5).round()), mg, meta_fg);
            if mresp.on_hover_text(tr("Optional Lore revision metadata (--metadata key=value)")).clicked() {
                kv_add_open = !kv_add_open;
            }

            // Right-aligned, mathematically centered primary Commit button
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let text_col = if can_commit { palette.on_accent } else { palette.text_muted };
                let cg = ui.painter().layout_no_wrap(btn_text, egui::FontId::proportional(12.0), text_col);
                let btn_w = (cg.size().x + 26.0).max(88.0);
                let sense = if can_commit { Sense::click() } else { Sense::hover() };
                let (cr, cresp) = ui.allocate_exact_size(Vec2::new(btn_w, 30.0), sense);
                let fill = if !can_commit {
                    palette.chrome_elev
                } else if cresp.hovered() {
                    egui::Color32::from_rgb(
                        palette.accent.r().saturating_add(14),
                        palette.accent.g().saturating_add(14),
                        palette.accent.b().saturating_add(14),
                    )
                } else {
                    palette.accent
                };
                let stroke = if can_commit { Stroke::new(1.0, palette.accent_border) } else { Stroke::new(1.0, palette.border) };
                ui.painter().rect_filled(cr, CornerRadius::same(7), fill);
                ui.painter().rect_stroke(cr, CornerRadius::same(7), stroke, egui::StrokeKind::Inside);
                ui.painter().galley(
                    Pos2::new((cr.center().x - cg.size().x * 0.5).round(), (cr.center().y - cg.size().y * 0.5).round()),
                    cg,
                    text_col,
                );

                if can_commit && cresp.clicked() {
                    let full_message = if state.commit_description.trim().is_empty() {
                        state.commit_summary.trim().to_owned()
                    } else {
                        format!("{}\n\n{}", state.commit_summary.trim(), state.commit_description.trim())
                    };
                    let mut metadata = BTreeMap::new();
                    for (k, v) in &state.metadata_pairs {
                        if !k.trim().is_empty() {
                            metadata.insert(k.trim().to_owned(), v.trim().to_owned());
                        }
                    }
                    action = Some(SidebarAction::Commit { message: full_message, metadata, amend: state.amend_latest });
                }
            });
        });

        state.show_meta_input = kv_add_open;
        ui.ctx().data_mut(|d| d.insert_temp(kv_id, kv_add_open));
    });

    action
}

fn show_history_sidebar(ui: &mut Ui, engine: &LoreEngine, state: &mut SidebarState, palette: &LorePalette) -> Option<SidebarAction> {
    let mut action = None;

    // Search box + quick metadata filter chips (`V3-D05` / `V3-L04`)
    Frame::new().fill(palette.sidebar_bg).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
        Frame::new()
            .fill(palette.input_bg)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(Margin::symmetric(8, 3))
            .show(ui, |ui| {
                centered_row(ui, 20.0, |ui| {
                    ui_icon(ui, Icon::Search, 13.0, palette.text_muted);
                    ui.add(
                        egui::TextEdit::singleline(&mut state.history_query)
                            .frame(Frame::NONE)
                            .hint_text(tr("Search commits..."))
                            .desired_width(f32::INFINITY),
                    );
                });
            });

        // Quick metadata filter pills — ONLY shown when commits actually carry Lore `--metadata` keys
        let mut meta_keys: Vec<String> = Vec::new();
        for rev in &engine.history {
            for k in rev.custom_metadata.keys() {
                if !meta_keys.contains(k) {
                    meta_keys.push(k.clone());
                }
            }
        }
        if !meta_keys.is_empty() {
            ui.add_space(7.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                let all_active = state.history_query.trim().is_empty();
                let history_count = engine.history.len().to_string();
                let all_lbl = tr_fmt("All ({count})", &[("count", &history_count)]);
                let all_fg = if all_active { palette.text } else { palette.text_muted };
                let g = ui.painter().layout_no_wrap(all_lbl, egui::FontId::proportional(11.0), all_fg);
                let (ar, a_resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 16.0, 22.0), Sense::click());
                ui.painter().rect_filled(ar, CornerRadius::same(6), if all_active { palette.chrome_elev } else { palette.input_bg });
                ui.painter().rect_stroke(
                    ar,
                    CornerRadius::same(6),
                    Stroke::new(1.0, if all_active { palette.border } else { palette.divider }),
                    egui::StrokeKind::Inside,
                );
                ui.painter().galley(Pos2::new(ar.center().x - g.size().x * 0.5, ar.center().y - g.size().y * 0.5), g, all_fg);
                if a_resp.clicked() {
                    state.history_query.clear();
                }

                for k in meta_keys.iter().take(2) {
                    let active = state.history_query.trim().eq_ignore_ascii_case(k);
                    let lbl = format!("{k}:*");
                    let fg = if active { palette.text } else { palette.text_muted };
                    let g = ui.painter().layout_no_wrap(lbl, egui::FontId::monospace(10.5), fg);
                    let (kr, k_resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 16.0, 22.0), Sense::click());
                    ui.painter().rect_filled(kr, CornerRadius::same(6), if active { palette.chrome_elev } else { palette.input_bg });
                    ui.painter().rect_stroke(
                        kr,
                        CornerRadius::same(6),
                        Stroke::new(1.0, if active { palette.border } else { palette.divider }),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().galley(Pos2::new(kr.center().x - g.size().x * 0.5, kr.center().y - g.size().y * 0.5), g, fg);
                    if k_resp.clicked() {
                        if active {
                            state.history_query.clear();
                        } else {
                            state.history_query = k.clone();
                        }
                    }
                }
            });
        }
    });
    paint_hairline(ui, palette.divider);

    let q = state.history_query.trim().to_ascii_lowercase();
    egui::ScrollArea::vertical().id_salt("history_list").show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(4.0);
        let mut shown = 0usize;
        for (idx, rev) in engine.history.iter().enumerate() {
            if !q.is_empty() && !revision_matches_query(rev, &q) {
                continue;
            }
            shown += 1;
            let dag = engine.dag_layout.get(idx);
            let rev_num_str = rev.revision_number.to_string();
            let is_selected = matches!(
                &engine.selection,
                ActiveSelection::HistoryRevision { revision, .. } if revision == &rev.revision || revision == &rev_num_str
            );
            let is_head = idx == 0;
            if render_history_row(ui, rev, dag, is_selected, is_head, palette) {
                action = Some(SidebarAction::InspectRevision(rev.revision.clone()));
            }
        }
        if shown == 0 {
            ui.add_space(28.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(tr("No matching revisions")).size(12.5).color(palette.text_muted));
            });
        }
    });

    action
}

fn revision_matches_query(rev: &RevisionSummary, q: &str) -> bool {
    if rev.message.to_ascii_lowercase().contains(q)
        || rev.author.to_ascii_lowercase().contains(q)
        || rev.revision.to_ascii_lowercase().contains(q)
        || format!("#{}", rev.revision_number).contains(q)
    {
        return true;
    }
    rev.custom_metadata
        .iter()
        .any(|(k, v)| format!("{k}={v}").to_ascii_lowercase().contains(q) || k.to_ascii_lowercase().contains(q) || v.to_ascii_lowercase().contains(q))
}

fn render_history_row(
    ui: &mut Ui,
    rev: &RevisionSummary,
    dag: Option<&DagRowLayout>,
    is_selected: bool,
    is_head: bool,
    palette: &LorePalette,
) -> bool {
    let row_h = if rev.custom_metadata.is_empty() { 68.0 } else { 88.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());
    let painter = ui.painter_at(rect);

    let graph_w = 32.0;
    if let Some(layout) = dag {
        paint_dag_gutter(&painter, rect, layout, is_head, is_selected, palette);
    }

    // Rounded revision card to the right of the 2-lane DAG gutter (`V3-D05` / `V3-L04`)
    let card_r = Rect::from_min_max(Pos2::new(rect.min.x + graph_w, rect.min.y + 4.0), Pos2::new(rect.max.x - 8.0, rect.max.y - 4.0));
    let (fill, stroke) = if is_selected {
        (palette.selected_bg, Stroke::new(1.0, palette.selected_border))
    } else if resp.hovered() {
        (palette.hover_bg, Stroke::new(1.0, palette.border))
    } else {
        (palette.card_bg, Stroke::new(1.0, palette.divider))
    };
    painter.rect_filled(card_r, CornerRadius::same(8), fill);
    painter.rect_stroke(card_r, CornerRadius::same(8), stroke, egui::StrokeKind::Inside);

    // Row 1: `#N` badge + short hash + right-aligned timestamp
    let num_txt = format!("#{}", rev.revision_number);
    let mut hx = card_r.min.x + 9.0;
    if is_selected {
        let ng = painter.layout_no_wrap(num_txt, egui::FontId::monospace(10.5), palette.on_accent);
        let nr = Rect::from_min_size(Pos2::new(hx, card_r.min.y + 8.0), Vec2::new((ng.size().x + 10.0).max(26.0), 18.0));
        painter.rect_filled(nr, CornerRadius::same(5), palette.accent);
        painter.galley(Pos2::new(nr.center().x - ng.size().x * 0.5, nr.center().y - ng.size().y * 0.5), ng, palette.on_accent);
        hx = nr.max.x + 7.0;
    } else {
        let ng = painter.layout_no_wrap(num_txt, egui::FontId::monospace(11.0), palette.text_sec);
        let w = ng.size().x;
        painter.galley(Pos2::new(hx, card_r.min.y + 10.0), ng, palette.text_sec);
        hx += w + 7.0;
    }
    painter.text(Pos2::new(hx, card_r.min.y + 17.0), egui::Align2::LEFT_CENTER, rev.short_hash(), egui::FontId::monospace(10.5), palette.text_muted);

    let time_str = rev.timestamp_ms.map(format_timestamp_ms).unwrap_or_default();
    painter.text(
        Pos2::new(card_r.max.x - 9.0, card_r.min.y + 17.0),
        egui::Align2::RIGHT_CENTER,
        time_str,
        egui::FontId::monospace(10.0),
        palette.text_muted,
    );

    // Row 2: Commit summary
    let sum_clip = Rect::from_min_size(Pos2::new(card_r.min.x + 9.0, card_r.min.y + 30.0), Vec2::new((card_r.width() - 18.0).max(60.0), 18.0));
    ui.painter_at(sum_clip).text(
        Pos2::new(sum_clip.min.x, sum_clip.center().y),
        egui::Align2::LEFT_CENTER,
        rev.summary_line(),
        egui::FontId::proportional(11.8),
        palette.text,
    );

    // Row 3: Purple Lore KV metadata chips
    if !rev.custom_metadata.is_empty() {
        let mut cx = card_r.min.x + 9.0;
        let cy = card_r.min.y + 53.0;
        for (k, v) in rev.custom_metadata.iter().take(2) {
            let chip_txt = format!("{k}: {v}");
            let g = painter.layout_no_wrap(chip_txt, egui::FontId::monospace(10.0), palette.meta_fg);
            let cw = g.size().x + 12.0;
            if cx + cw > card_r.max.x - 8.0 {
                break;
            }
            let cr = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(cw, 19.0));
            painter.rect_filled(cr, CornerRadius::same(4), palette.meta_bg);
            painter.rect_stroke(cr, CornerRadius::same(4), Stroke::new(1.0, palette.meta_border), egui::StrokeKind::Inside);
            painter.galley(Pos2::new(cr.min.x + 6.0, cr.center().y - g.size().y * 0.5), g, palette.meta_fg);
            cx += cw + 5.0;
        }
    }

    resp.clicked()
}

fn paint_dag_gutter(painter: &egui::Painter, rect: Rect, layout: &DagRowLayout, is_head: bool, is_selected: bool, palette: &LorePalette) {
    let lane_x = |l: usize| rect.min.x + 11.0 + (l.min(2) as f32) * 8.0;
    let cy = rect.min.y + 21.0;
    let rail_col = |l: usize| match l {
        0 => palette.accent_text,
        1 => palette.meta_fg,
        _ => palette.add_fg,
    };

    for &l in &layout.passthrough_lanes {
        let x = lane_x(l);
        painter.line_segment([Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)], Stroke::new(1.8, rail_col(l)));
    }
    if layout.incoming_lanes.contains(&layout.lane) {
        let x = lane_x(layout.lane);
        painter.line_segment([Pos2::new(x, rect.min.y), Pos2::new(x, cy)], Stroke::new(1.8, rail_col(layout.lane)));
    }
    for &(target_lane, is_merge) in &layout.outgoing_edges {
        let x0 = lane_x(layout.lane);
        let x1 = lane_x(target_lane);
        let col = if is_merge { palette.meta_fg } else { rail_col(target_lane) };
        if (x0 - x1).abs() < 0.5 {
            painter.line_segment([Pos2::new(x0, cy), Pos2::new(x1, rect.max.y)], Stroke::new(1.8, col));
        } else {
            let mid_y = (cy + rect.max.y) * 0.5;
            painter.line_segment([Pos2::new(x0, cy), Pos2::new(x1, mid_y)], Stroke::new(1.8, col));
            painter.line_segment([Pos2::new(x1, mid_y), Pos2::new(x1, rect.max.y)], Stroke::new(1.8, col));
        }
    }

    let cx = lane_x(layout.lane);
    let node_col = if is_selected { palette.accent } else { rail_col(layout.lane) };
    painter.circle_filled(Pos2::new(cx, cy), if is_head || is_selected { 4.8 } else { 3.8 }, node_col);
    if is_selected {
        painter.circle_stroke(Pos2::new(cx, cy), 6.8, Stroke::new(1.5, palette.selected_border));
    }
}

fn paint_hairline(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, color);
}

/// Formats a millisecond Unix timestamp using `chrono::DateTime` (ArtCraft Rule 12).
#[must_use]
pub fn format_timestamp_ms(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms).map(|utc| utc.with_timezone(&Local).format("%m-%d %H:%M").to_string()).unwrap_or_default()
}
