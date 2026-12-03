//! Left sidebar (`304px`) aligned 1:1 with `V3-D01 / V3-L01 / V3-D05 / V3-L04` in `LoreCraft_v3.figcraft`.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Local};
use craft_shell_ui::{CRAFT_FOOTER_H, ChipStyle, IslandFooterSpec, dropdown_frame, inverted_filter_chip, paint_hairline_chip, show_island_footer};
use egui::{Color32, CornerRadius, CursorIcon, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use lorecraft_backend::{ChangeAction, RevisionSummary, StatusEntry};
use lorecraft_engine::{ActiveSelection, DagRowLayout, LoreEngine, SidebarTab};

use crate::i18n::{tr, tr_fmt};
use crate::icons::{CheckState, Icon, intent_checkbox, paint_icon, ui_file_icon, ui_folder_icon, ui_icon};
use crate::palette::LorePalette;
use crate::widgets::centered_row;

/// Full multi-dimensional filter state controlled from the sidebar Filter Popover.
#[derive(Clone, Debug, Default)]
pub struct SidebarFilterSpec {
    pub popover_open: bool,
    pub popover_anchor: Pos2,
    pub actions: Vec<ChangeAction>,
    pub staged_only: bool,
    pub extensions: BTreeSet<String>,
}

impl SidebarFilterSpec {
    #[must_use]
    pub fn is_active(&self) -> bool {
        !self.actions.is_empty() || self.staged_only || !self.extensions.is_empty()
    }

    pub fn clear(&mut self) {
        self.actions.clear();
        self.staged_only = false;
        self.extensions.clear();
    }

    fn toggle_action(&mut self, action: ChangeAction) {
        if let Some(pos) = self.actions.iter().position(|&a| a == action) {
            self.actions.remove(pos);
        } else {
            self.actions.push(action);
        }
    }

    fn matches(&self, entry: &StatusEntry, query: &str) -> bool {
        if self.staged_only && !entry.staged {
            return false;
        }
        if !self.actions.is_empty() && !self.actions.contains(&entry.action) {
            return false;
        }
        if !self.extensions.is_empty() {
            let ext = file_ext_key(&entry.path);
            if !self.extensions.contains(&ext) {
                return false;
            }
        }
        query.is_empty() || entry.path.to_ascii_lowercase().contains(query)
    }
}

fn file_ext_key(path: &str) -> String {
    let fname = path.rsplit('/').next().unwrap_or(path);
    match fname.rsplit_once('.') {
        Some((_, ext)) if !ext.is_empty() => format!(".{}", ext.to_ascii_lowercase()),
        _ => "(no ext)".to_owned(),
    }
}

/// Mutable form state for the sidebar filters, folder collapse state, and commit/metadata composer.
#[derive(Clone, Debug)]
pub struct SidebarState {
    pub tab: SidebarTab,
    pub filter: SidebarFilterSpec,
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
            filter: SidebarFilterSpec::default(),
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

/// Renders the floating left sidebar island (`Changes` | `History`) with a tactile segmented switch header.
pub fn show_sidebar(
    ui: &mut Ui,
    engine: &LoreEngine,
    state: &mut SidebarState,
    _default_author: &str,
    palette: &LorePalette,
) -> Option<SidebarAction> {
    let mut action = None;
    ui.spacing_mut().item_spacing.y = 0.0;

    // 1. Tactile 38px Segmented Switch Header (`[更改 N | 历史]`, aligned flush with right island's 38px header)
    if show_sidebar_tab_switch(ui, engine.status_entries.len(), &mut state.tab, palette) {
        action = Some(SidebarAction::RefreshHistory);
    }
    paint_hairline(ui, palette.divider);

    match state.tab {
        SidebarTab::Changes => {
            if let Some(a) = show_changes_sidebar(ui, engine, state, palette) {
                action = Some(a);
            }
        }
        SidebarTab::History => {
            state.filter.popover_open = false;
            if let Some(a) = show_history_sidebar(ui, engine, state, palette) {
                action = Some(a);
            }
        }
    }

    action
}

fn show_sidebar_tab_switch(ui: &mut Ui, change_count: usize, active_tab: &mut SidebarTab, palette: &LorePalette) -> bool {
    let mut switched_to_history = false;
    Frame::new().inner_margin(Margin::symmetric(10, 5)).show(ui, |ui| {
        let track_w = ui.available_width().max(120.0);
        let (track_r, _) = ui.allocate_exact_size(Vec2::new(track_w, 27.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(track_r, CornerRadius::same(7), palette.suite.chip);
        p.rect_stroke(track_r, CornerRadius::same(7), Stroke::new(1.0, palette.suite.border), StrokeKind::Inside);

        let half_w = (track_w - 4.0) * 0.5;
        let c_rect = Rect::from_min_size(Pos2::new(track_r.min.x + 2.0, track_r.min.y + 2.0), Vec2::new(half_w, 23.0));
        let h_rect = Rect::from_min_size(Pos2::new(c_rect.max.x, track_r.min.y + 2.0), Vec2::new(half_w, 23.0));
        let mut c_resp = ui.interact(c_rect, ui.scope_id().with("sb_tab_changes"), Sense::click());
        let mut h_resp = ui.interact(h_rect, ui.scope_id().with("sb_tab_history"), Sense::click());
        if c_resp.hovered() {
            c_resp = c_resp.on_hover_cursor(CursorIcon::PointingHand);
        }
        if h_resp.hovered() {
            h_resp = h_resp.on_hover_cursor(CursorIcon::PointingHand);
        }

        let thumb_bg = if palette.is_dark { palette.suite.selected } else { palette.suite.panel };
        let c_active = *active_tab == SidebarTab::Changes;
        if c_active {
            p.rect_filled(c_rect, CornerRadius::same(5), thumb_bg);
            p.rect_stroke(c_rect, CornerRadius::same(5), Stroke::new(1.0, palette.suite.accent_border), StrokeKind::Inside);
        } else if c_resp.hovered() {
            p.rect_filled(c_rect, CornerRadius::same(5), palette.hover_bg);
        }
        let c_fg = if c_active { palette.accent_text } else { palette.text_sec };
        let c_lbl = p.layout_no_wrap(tr("Changes").to_owned(), egui::FontId::proportional(11.5), c_fg);
        let cnt_txt = change_count.to_string();
        let cnt_w = (cnt_txt.len() as f32 * 6.5 + 12.0).max(20.0);
        let c_group_w = c_lbl.size().x + 6.0 + cnt_w;
        let cx = (c_rect.center().x - c_group_w * 0.5).round();
        p.galley(Pos2::new(cx, (c_rect.center().y - c_lbl.size().y * 0.5).round()), c_lbl.clone(), c_fg);
        let pill_r = Rect::from_min_size(Pos2::new(cx + c_lbl.size().x + 6.0, (c_rect.center().y - 7.5).round()), Vec2::new(cnt_w, 15.0));
        paint_hairline_chip(
            p,
            pill_r,
            &cnt_txt,
            ChipStyle {
                fg: if c_active { palette.accent_text } else { palette.text_muted },
                bg: if c_active { palette.accent_soft } else { palette.suite.panel },
                border: if c_active { palette.accent_border } else { palette.divider },
                dot: None,
                mono: true,
                font_size: 9.5,
            },
        );
        if c_resp.clicked() && !c_active {
            *active_tab = SidebarTab::Changes;
        }

        let h_active = *active_tab == SidebarTab::History;
        if h_active {
            p.rect_filled(h_rect, CornerRadius::same(5), thumb_bg);
            p.rect_stroke(h_rect, CornerRadius::same(5), Stroke::new(1.0, palette.suite.accent_border), StrokeKind::Inside);
        } else if h_resp.hovered() {
            p.rect_filled(h_rect, CornerRadius::same(5), palette.hover_bg);
        }
        let h_fg = if h_active { palette.accent_text } else { palette.text_sec };
        let h_lbl = p.layout_no_wrap(tr("History").to_owned(), egui::FontId::proportional(11.5), h_fg);
        let h_group_w = 12.0 + 5.0 + h_lbl.size().x;
        let hx = (h_rect.center().x - h_group_w * 0.5).round();
        paint_icon(p, Rect::from_min_size(Pos2::new(hx, (h_rect.center().y - 6.0).round()), Vec2::splat(12.0)), Icon::Clock, h_fg);
        p.galley(Pos2::new(hx + 17.0, (h_rect.center().y - h_lbl.size().y * 0.5).round()), h_lbl, h_fg);
        if h_resp.clicked() && !h_active {
            *active_tab = SidebarTab::History;
            switched_to_history = true;
        }
    });
    switched_to_history
}

fn kv_add_open_id() -> egui::Id {
    egui::Id::NULL.with("lorecraft_kv_add_open")
}

fn show_changes_sidebar(ui: &mut Ui, engine: &LoreEngine, state: &mut SidebarState, palette: &LorePalette) -> Option<SidebarAction> {
    let mut action = None;
    let total = engine.status_entries.len();
    let staged = engine.staged_count();

    // 2. Single Lean Row: Search input + real Filter Icon Popover button + Refresh Icon button (ZERO hardcoded chip clutter!)
    Frame::new().inner_margin(Margin { left: 10, right: 10, top: 8, bottom: 6 }).show(ui, |ui| {
        centered_row(ui, 26.0, |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let search_w = (ui.available_width() - 26.0 * 2.0 - 10.0).max(100.0);
            Frame::new()
                .fill(palette.suite.chip)
                .stroke(Stroke::new(1.0, palette.suite.border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(8, 0))
                .show(ui, |ui| {
                    ui.set_width((search_w - 16.0).max(72.0));
                    ui.spacing_mut().interact_size.y = 18.0;
                    centered_row(ui, 26.0, |ui| {
                        ui_icon(ui, Icon::Search, 11.5, palette.text_muted);
                        ui.add(
                            egui::TextEdit::singleline(&mut state.filter_query)
                                .frame(Frame::NONE)
                                .margin(Margin::ZERO)
                                .align(egui::Align2::LEFT_CENTER)
                                .hint_text(tr("Filter files..."))
                                .font(egui::FontId::proportional(11.0))
                                .desired_width(ui.available_width()),
                        );
                    });
                });

            // Real Filter Icon button -> opens multi-dimensional Filter Popover (Status + Staged + Dynamic Extensions)
            let filter_active = state.filter.is_active() || state.filter.popover_open;
            let (flt_rect, mut flt_resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
            if flt_resp.hovered() {
                flt_resp = flt_resp.on_hover_cursor(CursorIcon::PointingHand);
            }
            let fp = ui.painter();
            if filter_active {
                fp.rect_filled(flt_rect, CornerRadius::same(6), palette.selected_bg);
                fp.rect_stroke(flt_rect, CornerRadius::same(6), Stroke::new(1.0, palette.accent_border), StrokeKind::Inside);
            } else if flt_resp.hovered() {
                fp.rect_filled(flt_rect, CornerRadius::same(6), palette.hover_bg);
                fp.rect_stroke(flt_rect, CornerRadius::same(6), Stroke::new(1.0, palette.border), StrokeKind::Inside);
            }
            paint_icon(
                fp,
                Rect::from_center_size(flt_rect.center(), Vec2::splat(13.0)),
                Icon::ListFilter,
                if filter_active { palette.accent_text } else { palette.text_sec },
            );
            if state.filter.is_active() {
                fp.circle_filled(Pos2::new(flt_rect.max.x - 4.5, flt_rect.min.y + 4.5), 2.5, palette.accent);
            }
            if flt_resp.on_hover_text(tr("Filter by status or file type")).clicked() {
                state.filter.popover_open = !state.filter.popover_open;
                state.filter.popover_anchor = Pos2::new(flt_rect.min.x, flt_rect.max.y + 4.0);
            }

            let (scan_rect, mut scan_resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
            if scan_resp.hovered() {
                scan_resp = scan_resp.on_hover_cursor(CursorIcon::PointingHand);
            }
            let sp = ui.painter();
            if scan_resp.hovered() {
                sp.rect_filled(scan_rect, CornerRadius::same(6), palette.hover_bg);
                sp.rect_stroke(scan_rect, CornerRadius::same(6), Stroke::new(1.0, palette.border), StrokeKind::Inside);
            }
            paint_icon(
                sp,
                Rect::from_center_size(scan_rect.center(), Vec2::splat(13.0)),
                Icon::Refresh,
                if scan_resp.hovered() { palette.text } else { palette.text_sec },
            );
            if scan_resp.on_hover_text(tr("Rescan working tree")).clicked() {
                action = Some(SidebarAction::FullScan);
            }
        });
    });

    if state.filter.popover_open {
        show_sidebar_filter_popover(ui.ctx(), engine, &mut state.filter, palette);
    }

    // 3. Scrollable File Tree / List occupying all space above pinned Composer + 26px Island Footer
    let kv_add_open = ui.ctx().data_mut(|d| d.get_temp::<bool>(kv_add_open_id()).unwrap_or(state.show_meta_input));
    let extra_meta_h = if kv_add_open { 58.0 + if state.metadata_pairs.is_empty() { 0.0 } else { 26.0 } } else { 0.0 };
    let composer_h = 176.0 + extra_meta_h;
    let list_h = (ui.available_height() - composer_h - CRAFT_FOOTER_H).max(96.0);
    let query = state.filter_query.trim().to_ascii_lowercase();

    egui::ScrollArea::vertical().id_salt("changes_tree_scroll").min_scrolled_height(list_h).max_height(list_h).show(ui, |ui| {
        ui.set_min_height(list_h);
        ui.set_width(ui.available_width());
        ui.add_space(2.0);

        if engine.status_entries.is_empty() {
            ui.add_space(32.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(tr("Working tree is clean")).size(12.5).strong().color(palette.text_sec));
                ui.label(RichText::new(tr("Edit or add assets, or click Rescan.")).size(11.0).color(palette.text_muted));
            });
        } else if state.group_by_folder {
            for group in engine.folder_groups.iter().filter(|g| is_root_dir(&g.dir)) {
                for entry in &group.entries {
                    if !state.filter.matches(entry, &query) {
                        continue;
                    }
                    if let Some(a) = render_status_row(ui, entry, &engine.selection, palette, RowIndent::TreeRoot) {
                        action = Some(a);
                    }
                }
            }

            for group in engine.folder_groups.iter().filter(|g| !is_root_dir(&g.dir)) {
                let matching: Vec<&StatusEntry> = group.entries.iter().filter(|e| state.filter.matches(e, &query)).collect();
                if matching.is_empty() && (state.filter.is_active() || !group.dir.to_ascii_lowercase().contains(&query)) {
                    continue;
                }
                let collapsed = state.collapsed_folders.contains(&group.dir);
                let is_folder_sel = matches!(&engine.selection, ActiveSelection::WorkingFolder(d) if d == &group.dir);
                if let Some(a) = render_folder_row(ui, group, collapsed, is_folder_sel, &mut state.collapsed_folders, palette) {
                    action = Some(a);
                }
                if !collapsed {
                    for entry in matching {
                        if let Some(a) = render_status_row(ui, entry, &engine.selection, palette, RowIndent::TreeChild) {
                            action = Some(a);
                        }
                    }
                }
            }
        } else {
            for entry in &engine.status_entries {
                if !state.filter.matches(entry, &query) {
                    continue;
                }
                if let Some(a) = render_status_row(ui, entry, &engine.selection, palette, RowIndent::Flat) {
                    action = Some(a);
                }
            }
        }
    });

    paint_hairline(ui, palette.divider);

    // 4. Flat hairline Commit Composer
    if let Some(a) = show_commit_composer(ui, engine, state, palette) {
        action = Some(a);
    }

    // 5. Embedded 26px Sidebar Island Footer (`13 项 · 已暂存 2` | clickable `树形` / `平铺` toggle)
    if show_changes_island_footer(ui, total, staged, state.group_by_folder, palette) {
        state.group_by_folder = !state.group_by_folder;
        action = Some(SidebarAction::ToggleGroupByFolder(state.group_by_folder));
    }

    action
}

fn show_sidebar_filter_popover(ctx: &egui::Context, engine: &LoreEngine, filter: &mut SidebarFilterSpec, palette: &LorePalette) {
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        filter.popover_open = false;
        return;
    }

    let mut exts: BTreeSet<String> = BTreeSet::new();
    for entry in &engine.status_entries {
        exts.insert(file_ext_key(&entry.path));
    }

    let popup_w = 248.0;
    let screen = ctx.content_rect();
    let x = (filter.popover_anchor.x - popup_w + 26.0).clamp(10.0, (screen.max.x - popup_w - 10.0).max(10.0));
    let y = filter.popover_anchor.y.max(80.0);

    let area_resp = egui::Area::new(egui::Id::NULL.with("lorecraft_sidebar_filter_popover"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .fixed_pos(Pos2::new(x, y))
        .show(ctx, |ui| {
            dropdown_frame(&palette.suite).show(ui, |ui| {
                ui.set_width(popup_w);
                ui.spacing_mut().item_spacing.y = 8.0;

                centered_row(ui, 20.0, |ui| {
                    ui.label(RichText::new(tr("Filter")).size(11.0).strong().color(palette.text));
                    if filter.is_active() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(egui::Label::new(RichText::new(tr("Reset")).size(10.5).color(palette.accent_text)).sense(Sense::click()))
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                filter.clear();
                            }
                        });
                    }
                });

                paint_hairline(ui, palette.divider);

                // Section 1: Change Status
                ui.label(RichText::new(tr("Change Status")).size(10.0).color(palette.text_muted));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                    for (act, lbl) in
                        [(ChangeAction::Add, tr("Added")), (ChangeAction::Modify, tr("Modified")), (ChangeAction::Delete, tr("Deleted"))]
                    {
                        let sel = filter.actions.contains(&act);
                        if inverted_filter_chip(ui, lbl, sel, &palette.suite).clicked() {
                            filter.toggle_action(act);
                        }
                    }
                    if inverted_filter_chip(ui, tr("Staged only"), filter.staged_only, &palette.suite).clicked() {
                        filter.staged_only = !filter.staged_only;
                    }
                });

                // Section 2: Dynamic File Extensions discovered in this working tree
                if !exts.is_empty() {
                    paint_hairline(ui, palette.divider);
                    ui.label(RichText::new(tr("File Types")).size(10.0).color(palette.text_muted));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                        for ext in &exts {
                            let sel = filter.extensions.contains(ext);
                            if inverted_filter_chip(ui, ext, sel, &palette.suite).clicked() {
                                if sel {
                                    filter.extensions.remove(ext);
                                } else {
                                    filter.extensions.insert(ext.clone());
                                }
                            }
                        }
                    });
                }
            });
        });

    let clicked_outside = ctx.input(|i| {
        if !i.pointer.primary_pressed() {
            return false;
        }
        let Some(pos) = i.pointer.interact_pos() else {
            return false;
        };
        let trigger_r = Rect::from_min_size(Pos2::new(filter.popover_anchor.x - 2.0, filter.popover_anchor.y - 32.0), Vec2::splat(30.0));
        !area_resp.response.rect.contains(pos) && !trigger_r.contains(pos)
    });
    if clicked_outside {
        filter.popover_open = false;
    }
}

fn show_changes_island_footer(ui: &mut Ui, total: usize, staged: usize, group_by_folder: bool, palette: &LorePalette) -> bool {
    let mut toggled = false;
    paint_hairline(ui, palette.divider);
    Frame::new().inner_margin(Margin::symmetric(12, 0)).show(ui, |ui| {
        ui.set_min_height(CRAFT_FOOTER_H - 1.0);
        ui.set_max_height(CRAFT_FOOTER_H - 1.0);
        ui.horizontal_centered(|ui| {
            let total_s = total.to_string();
            let staged_s = staged.to_string();
            let left = tr_fmt("{count} items · {staged} staged", &[("count", &total_s), ("staged", &staged_s)]);
            ui.label(RichText::new(left).size(10.5).monospace().color(palette.text_muted));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mode_lbl = if group_by_folder { tr("Tree") } else { tr("Flat") };
                let resp = ui
                    .add(egui::Label::new(RichText::new(mode_lbl).size(10.5).color(palette.text_muted)).sense(Sense::click()))
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(if group_by_folder { tr("Flat list") } else { tr("Tree view") });
                if resp.clicked() {
                    toggled = true;
                }
            });
        });
    });
    toggled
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

            ui_folder_icon(ui, &group.dir, !collapsed, 15.0);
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

                ui_file_icon(ui, &entry.path, 15.0);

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

fn show_commit_composer(ui: &mut Ui, engine: &LoreEngine, state: &mut SidebarState, palette: &LorePalette) -> Option<SidebarAction> {
    let mut action = None;
    let staged = engine.staged_count();

    Frame::new().inner_margin(Margin::symmetric(10, 10)).show(ui, |ui| {
        // Input 1: Crisp 28px single-line Commit Summary with dead-center vertical alignment
        Frame::new()
            .fill(palette.input_bg)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(9, 0))
            .show(ui, |ui| {
                ui.spacing_mut().interact_size.y = 18.0;
                centered_row(ui, 26.0, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.commit_summary)
                            .frame(Frame::NONE)
                            .margin(Margin::ZERO)
                            .align(egui::Align2::LEFT_CENTER)
                            .hint_text(tr("Summary (required)"))
                            .font(egui::FontId::proportional(11.5))
                            .desired_width(ui.available_width()),
                    );
                });
            });

        ui.add_space(6.0);

        // Input 2: Generous 4-row Description box with comfortable breathing room
        Frame::new()
            .fill(palette.input_bg)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(9, 7))
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut state.commit_description)
                        .frame(Frame::NONE)
                        .margin(Margin::ZERO)
                        .hint_text(tr("Description (optional)"))
                        .font(egui::FontId::proportional(11.0))
                        .desired_rows(4)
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
                let add_btn_w = 24.0;
                let inputs_w = (ui.available_width() - add_btn_w - 10.0).max(120.0);
                let key_w = (inputs_w * 0.44).max(56.0);
                let val_w = (inputs_w - key_w).max(64.0);

                let key_resp = ui.add(egui::TextEdit::singleline(&mut state.new_meta_key).hint_text(tr("key")).desired_width(key_w));
                let val_resp = ui.add(egui::TextEdit::singleline(&mut state.new_meta_val).hint_text(tr("value")).desired_width(val_w));
                let enter_submit = (key_resp.lost_focus() || val_resp.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let (add_r, mut add_resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                if add_resp.hovered() {
                    add_resp = add_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(add_r, CornerRadius::same(5), if add_resp.hovered() { palette.hover_bg } else { palette.chrome_elev });
                ui.painter().rect_stroke(add_r, CornerRadius::same(5), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
                paint_icon(ui.painter(), Rect::from_center_size(add_r.center(), Vec2::splat(13.0)), Icon::Plus, palette.text);

                if (add_resp.on_hover_text(tr("Add")).clicked() || enter_submit) && !state.new_meta_key.trim().is_empty() {
                    state.metadata_pairs.push((state.new_meta_key.trim().to_owned(), state.new_meta_val.trim().to_owned()));
                    state.new_meta_key.clear();
                    state.new_meta_val.clear();
                }
            });
        }

        ui.add_space(8.0);

        // Single clean action bar: Left = Amend + Lucide Tag icon button; Right = centered Commit CTA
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

            // Quiet optional Lore `--metadata` Lucide Tag icon button (collapsed by default)
            ui.add_space(2.0);
            let meta_active = kv_add_open || !state.metadata_pairs.is_empty();
            let meta_w = if state.metadata_pairs.is_empty() { 26.0 } else { 38.0 };
            let (mr, mut mresp) = ui.allocate_exact_size(Vec2::new(meta_w, 26.0), Sense::click());
            if mresp.hovered() {
                mresp = mresp.on_hover_cursor(egui::CursorIcon::PointingHand);
            }
            if meta_active {
                ui.painter().rect_filled(mr, CornerRadius::same(6), palette.selected_bg);
                ui.painter().rect_stroke(mr, CornerRadius::same(6), Stroke::new(1.0, palette.selected_border), egui::StrokeKind::Inside);
            } else if mresp.hovered() {
                ui.painter().rect_filled(mr, CornerRadius::same(6), palette.hover_bg);
            }
            let icon_col = if meta_active { palette.accent_text } else { palette.text_muted };
            if state.metadata_pairs.is_empty() {
                paint_icon(ui.painter(), Rect::from_center_size(mr.center(), Vec2::splat(14.0)), Icon::Tag, icon_col);
            } else {
                paint_icon(ui.painter(), Rect::from_center_size(Pos2::new(mr.min.x + 12.0, mr.center().y), Vec2::splat(13.0)), Icon::Tag, icon_col);
                ui.painter().text(
                    Pos2::new(mr.max.x - 10.0, mr.center().y),
                    egui::Align2::CENTER_CENTER,
                    state.metadata_pairs.len().to_string(),
                    egui::FontId::monospace(10.5),
                    icon_col,
                );
            }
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
    let list_h = (ui.available_height() - CRAFT_FOOTER_H).max(100.0);
    egui::ScrollArea::vertical().id_salt("history_list").min_scrolled_height(list_h).max_height(list_h).show(ui, |ui| {
        ui.set_min_height(list_h);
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
            let branch_tag = if is_head && !engine.head.branch_name.is_empty() { Some(engine.head.branch_name.as_str()) } else { None };
            if render_history_row(ui, rev, dag, branch_tag, is_selected, is_head, palette) {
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

    // Embedded 26px History Island Footer (`V5-L04`: `3 条提交 · 2 个分支`)
    let commits_s = engine.history.len().to_string();
    let branches_s = engine.branches.iter().filter(|b| !b.archived).count().max(1).to_string();
    let footer_left = tr_fmt("{commits} commits · {branches} branches", &[("commits", &commits_s), ("branches", &branches_s)]);
    show_island_footer(ui, IslandFooterSpec { left: &footer_left, right: "", left_is_error: false, left_accent: None }, &palette.suite);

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
    branch_tag: Option<&str>,
    is_selected: bool,
    is_head: bool,
    palette: &LorePalette,
) -> bool {
    let row_h = if rev.custom_metadata.is_empty() { 68.0 } else { 88.0 };
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());
    if resp.hovered() {
        resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    }
    let painter = ui.painter_at(rect);

    // Flat selection highlight spanning the full row (ZERO nested card-in-card!)
    let bg_r = Rect::from_min_max(Pos2::new(rect.min.x + 6.0, rect.min.y + 2.0), Pos2::new(rect.max.x - 6.0, rect.max.y - 2.0));
    if is_selected {
        painter.rect_filled(bg_r, CornerRadius::same(6), palette.selected_bg);
    } else if resp.hovered() {
        painter.rect_filled(bg_r, CornerRadius::same(6), palette.hover_bg);
    }

    let graph_w = 34.0;
    if let Some(layout) = dag {
        paint_dag_gutter(&painter, rect, layout, is_head, is_selected, palette);
    }

    let content_x = rect.min.x + graph_w + 8.0;
    let content_right = rect.max.x - 12.0;

    // Row 1: `#N` + neutral hairline branch/hash chip + right timestamp
    let num_txt = format!("#{}", rev.revision_number);
    let num_col = if is_selected { palette.accent_text } else { palette.text_muted };
    let ng = painter.layout_no_wrap(num_txt, egui::FontId::monospace(10.5), num_col);
    let chip_x = content_x + ng.size().x + 8.0;
    painter.galley(Pos2::new(content_x, rect.min.y + 11.0), ng, num_col);

    let tag_lbl = branch_tag.unwrap_or_else(|| rev.short_hash());
    let tg = painter.layout_no_wrap(tag_lbl.to_owned(), egui::FontId::monospace(9.5), palette.text_sec);
    let tag_w = (tg.size().x + 12.0).clamp(38.0, 96.0);
    let tag_r = Rect::from_min_size(Pos2::new(chip_x, rect.min.y + 9.0), Vec2::new(tag_w, 18.0));
    paint_hairline_chip(
        &painter,
        tag_r,
        tag_lbl,
        ChipStyle { fg: palette.text_sec, bg: palette.suite.chip, border: palette.border, dot: None, mono: true, font_size: 9.5 },
    );

    // Row 2: Commit summary
    let sum_clip = Rect::from_min_size(Pos2::new(content_x, rect.min.y + 30.0), Vec2::new((content_right - content_x).max(60.0), 18.0));
    ui.painter_at(sum_clip).text(
        Pos2::new(sum_clip.min.x, sum_clip.center().y),
        egui::Align2::LEFT_CENTER,
        rev.summary_line(),
        egui::FontId::proportional(11.5),
        palette.text,
    );

    // Row 3: author · time
    let time_str = rev.timestamp_ms.map(format_timestamp_ms).unwrap_or_default();
    let meta_s = if rev.author.is_empty() { time_str } else { format!("{} · {time_str}", rev.author) };
    painter.text(Pos2::new(content_x, rect.min.y + 54.0), egui::Align2::LEFT_CENTER, meta_s, egui::FontId::monospace(10.0), palette.text_muted);

    // Optional Row 4: Neutral hairline Lore KV metadata chips
    if !rev.custom_metadata.is_empty() {
        let mut cx = content_x;
        let cy = rect.min.y + 66.0;
        for (k, v) in rev.custom_metadata.iter().take(2) {
            let chip_txt = format!("{k}: {v}");
            let g = painter.layout_no_wrap(chip_txt.clone(), egui::FontId::monospace(9.5), palette.meta_fg);
            let cw = g.size().x + 12.0;
            if cx + cw > content_right {
                break;
            }
            let cr = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(cw, 17.0));
            paint_hairline_chip(
                &painter,
                cr,
                &chip_txt,
                ChipStyle { fg: palette.meta_fg, bg: palette.meta_bg, border: palette.meta_border, dot: None, mono: true, font_size: 9.5 },
            );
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
