//! Suite-shared modal & dropdown overlays (`V5-L03` / `V5-P01`):
//! - Anchored Repository Switcher dropdown (`craft_shell_ui::dropdown_frame`)
//! - Anchored Branch Switcher / Create / Merge dropdown (`craft_shell_ui::dropdown_frame`)
//! - Compact auto-height `Ctrl+K` Command Palette (`craft_shell_ui::show_command_palette_card`, ZERO bottom bloat)

use std::path::{Path, PathBuf};

use craft_shell_ui::{CRAFT_TITLE_H, CommandPaletteItem, dismiss_dropdown_on_outside_click, dropdown_frame, show_command_palette_card};
use egui::{CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use lorecraft_backend::BranchInfo;
use lorecraft_engine::WorkspaceSurface;

use crate::i18n::tr;
use crate::icons::{Icon, paint_icon, ui_icon};
use crate::palette::LorePalette;
use crate::widgets::{accent_subtle_button, centered_row, primary_button};

/// State for the top-left Repository Switcher dropdown.
#[derive(Clone, Debug, Default)]
pub struct RepoSwitcherState {
    pub open: bool,
    pub anchor_x: f32,
}

/// State for the Branch Switcher / Create / Merge dropdown popover.
#[derive(Clone, Debug, Default)]
pub struct BranchModalState {
    pub open: bool,
    pub anchor_x: f32,
    pub new_branch_name: String,
    pub merge_message: String,
}

/// State for the `Ctrl+K` / `Ctrl+Shift+P` Command Palette (`V5-P01`).
#[derive(Clone, Debug, Default)]
pub struct CommandPaletteState {
    pub open: bool,
    pub query: String,
}

/// Actions emitted by overlay dialogs.
pub enum OverlayAction {
    OpenRepo(PathBuf),
    ReturnToWorkbench,
    SwitchBranch(String),
    CreateBranch(String),
    MergeBranch { source: String, message: Option<String> },
    RunVerify,
    RunGc,
    FullScan,
    OpenRepoDialog,
    OpenCreateWizard,
    OpenRepoSheet,
    OpenSurface(WorkspaceSurface),
    OpenBranches,
    ToggleTheme,
    ToggleLanguage,
    ToggleNotifications,
    CheckForUpdates,
}

/// Renders the anchored Repository Switcher dropdown directly beneath the titlebar repo breadcrumb.
pub fn show_repo_switcher(
    ctx: &egui::Context,
    state: &mut RepoSwitcherState,
    current_repo: Option<&Path>,
    current_rev: u64,
    recent_repos: &[PathBuf],
    palette: &LorePalette,
) -> Option<OverlayAction> {
    if !state.open {
        return None;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.open = false;
        return None;
    }

    let mut action = None;
    let mut repos: Vec<PathBuf> = Vec::new();
    if let Some(cur) = current_repo {
        repos.push(cur.to_path_buf());
    }
    for r in recent_repos {
        if !repos.iter().any(|existing| existing == r) {
            repos.push(r.clone());
        }
    }

    let anchor_x = if state.anchor_x > 8.0 { state.anchor_x } else { 34.0 };
    let area_resp = egui::Area::new(egui::Id::NULL.with("lorecraft_repo_switcher"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .fixed_pos(Pos2::new(anchor_x, CRAFT_TITLE_H + 4.0))
        .show(ctx, |ui| {
            dropdown_frame(&palette.suite).show(ui, |ui| {
                ui.set_width(268.0);
                ui.spacing_mut().item_spacing.y = 3.0;

                Frame::new().inner_margin(Margin::symmetric(8, 3)).show(ui, |ui| {
                    ui.label(RichText::new(tr("RECENT")).size(10.0).strong().color(palette.text_muted));
                });

                if repos.is_empty() {
                    Frame::new().inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
                        ui.label(RichText::new(tr("No recent repositories")).size(12.0).color(palette.text_muted));
                    });
                } else {
                    for repo in repos.iter().take(6) {
                        let is_current = current_repo.is_some_and(|c| c == repo.as_path());
                        let name = repo.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| repo.display().to_string());
                        let (r, mut resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
                        if resp.hovered() {
                            resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        }
                        let p = ui.painter();
                        if is_current {
                            p.rect_filled(r, CornerRadius::same(6), palette.selected_bg);
                            p.rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0, palette.selected_border), egui::StrokeKind::Inside);
                        } else if resp.hovered() {
                            p.rect_filled(r, CornerRadius::same(6), palette.hover_bg);
                        }
                        if is_current {
                            paint_icon(
                                p,
                                Rect::from_min_size(Pos2::new(r.min.x + 10.0, r.center().y - 5.5), Vec2::splat(11.0)),
                                Icon::Check,
                                palette.accent_text,
                            );
                        }
                        let clip = Rect::from_min_max(Pos2::new(r.min.x + 28.0, r.min.y), Pos2::new(r.max.x - 42.0, r.max.y));
                        ui.painter_at(clip).text(
                            Pos2::new(clip.min.x, clip.center().y),
                            egui::Align2::LEFT_CENTER,
                            name,
                            egui::FontId::proportional(12.0),
                            if is_current { palette.text } else { palette.text_sec },
                        );
                        if is_current {
                            p.text(
                                Pos2::new(r.max.x - 10.0, r.center().y),
                                egui::Align2::RIGHT_CENTER,
                                format!("#{current_rev}"),
                                egui::FontId::monospace(10.0),
                                palette.text_muted,
                            );
                        }
                        if resp.clicked() {
                            state.open = false;
                            action = Some(if is_current { OverlayAction::ReturnToWorkbench } else { OverlayAction::OpenRepo(repo.clone()) });
                        }
                    }
                }

                ui.add_space(4.0);
                let (div_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(div_r, 0.0, palette.divider);
                ui.add_space(4.0);

                if show_switcher_action_row(ui, Icon::Plus, tr("New Repository..."), "Ctrl+N", palette) {
                    state.open = false;
                    action = Some(OverlayAction::OpenCreateWizard);
                }
                if show_switcher_action_row(ui, Icon::Folder, tr("Open Folder..."), "Ctrl+O", palette) {
                    state.open = false;
                    action = Some(OverlayAction::OpenRepoDialog);
                }
            });
        });

    if dismiss_dropdown_on_outside_click(ctx, area_resp.response.rect, CRAFT_TITLE_H) {
        state.open = false;
    }
    action
}

fn show_switcher_action_row(ui: &mut Ui, icon: Icon, label: &str, shortcut: &str, palette: &LorePalette) -> bool {
    let (r, mut resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    if resp.hovered() {
        resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, CornerRadius::same(6), palette.hover_bg);
    }
    paint_icon(p, Rect::from_min_size(Pos2::new(r.min.x + 10.0, r.center().y - 6.0), Vec2::splat(12.0)), icon, palette.text_sec);
    p.text(Pos2::new(r.min.x + 28.0, r.center().y), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(12.0), palette.text);
    p.text(Pos2::new(r.max.x - 10.0, r.center().y), egui::Align2::RIGHT_CENTER, shortcut, egui::FontId::monospace(10.0), palette.text_muted);
    resp.clicked()
}

/// Renders the anchored Branch Switcher / Create / Merge dropdown (`V5-L03`).
pub fn show_branch_modal(ctx: &egui::Context, state: &mut BranchModalState, branches: &[BranchInfo], palette: &LorePalette) -> Option<OverlayAction> {
    if !state.open {
        return None;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.open = false;
        return None;
    }
    let mut action = None;
    let screen = ctx.content_rect();
    let popup_w = 276.0;
    let anchor_x = (if state.anchor_x > 8.0 { state.anchor_x } else { 190.0 }).min((screen.max.x - popup_w - 12.0).max(12.0));

    let area_resp = egui::Area::new(egui::Id::NULL.with("lorecraft_branch_dropdown"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .fixed_pos(Pos2::new(anchor_x, CRAFT_TITLE_H + 4.0))
        .show(ctx, |ui| {
            dropdown_frame(&palette.suite).show(ui, |ui| {
                ui.set_width(popup_w);
                ui.spacing_mut().item_spacing.y = 4.0;

                Frame::new().inner_margin(Margin::symmetric(6, 2)).show(ui, |ui| {
                    ui.label(RichText::new(tr("Branches")).size(10.0).strong().color(palette.text_muted));
                });

                centered_row(ui, 28.0, |ui| {
                    Frame::new()
                        .fill(palette.input_bg)
                        .stroke(Stroke::new(1.0, palette.border))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.set_width((popup_w - 58.0).max(140.0));
                            centered_row(ui, 20.0, |ui| {
                                ui_icon(ui, Icon::Search, 11.5, palette.text_muted);
                                let edit_resp = ui.add(
                                    egui::TextEdit::singleline(&mut state.new_branch_name)
                                        .frame(Frame::NONE)
                                        .hint_text(tr("Filter or type new branch name..."))
                                        .font(egui::FontId::proportional(11.0))
                                        .desired_width(ui.available_width()),
                                );
                                if edit_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !state.new_branch_name.trim().is_empty()
                                {
                                    action = Some(OverlayAction::CreateBranch(state.new_branch_name.trim().to_owned()));
                                    state.new_branch_name.clear();
                                    state.open = false;
                                }
                            });
                        });

                    let can_create = !state.new_branch_name.trim().is_empty();
                    if primary_button(ui, "+", Some(28.0), 28.0, can_create, palette).on_hover_text(tr("+ New Branch")).clicked() {
                        action = Some(OverlayAction::CreateBranch(state.new_branch_name.trim().to_owned()));
                        state.new_branch_name.clear();
                        state.open = false;
                    }
                });

                ui.add_space(2.0);
                let (div_r, _) = ui.allocate_exact_size(Vec2::new(popup_w, 1.0), Sense::hover());
                ui.painter().rect_filled(div_r, 0.0, palette.divider);
                ui.add_space(2.0);

                let q = state.new_branch_name.trim().to_ascii_lowercase();
                egui::ScrollArea::vertical().id_salt("lorecraft_branch_list").max_height(240.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    for b in branches {
                        if b.archived || (!q.is_empty() && !b.name.to_ascii_lowercase().contains(&q)) {
                            continue;
                        }
                        if let Some(a) = show_branch_dropdown_row(ui, b, &state.merge_message, popup_w, palette) {
                            action = Some(a);
                            state.open = false;
                        }
                    }
                });
            });
        });

    if dismiss_dropdown_on_outside_click(ctx, area_resp.response.rect, CRAFT_TITLE_H) {
        state.open = false;
    }
    action
}

fn show_branch_dropdown_row(ui: &mut Ui, b: &BranchInfo, merge_message: &str, row_w: f32, palette: &LorePalette) -> Option<OverlayAction> {
    let mut action = None;
    let merge_w = if b.is_current { 0.0 } else { 48.0 };
    let main_w = (row_w - merge_w - if b.is_current { 0.0 } else { 6.0 }).max(120.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (r, mut resp) = ui.allocate_exact_size(Vec2::new(main_w, 30.0), Sense::click());
        if resp.hovered() {
            resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        let p = ui.painter();
        if b.is_current {
            p.rect_filled(r, CornerRadius::same(6), palette.selected_bg);
            p.rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0, palette.selected_border), egui::StrokeKind::Inside);
        } else if resp.hovered() {
            p.rect_filled(r, CornerRadius::same(6), palette.hover_bg);
        }

        paint_icon(
            p,
            Rect::from_min_size(Pos2::new(r.min.x + 10.0, r.center().y - 5.5), Vec2::splat(11.0)),
            if b.is_current { Icon::Check } else { Icon::Branch },
            if b.is_current { palette.accent_text } else { palette.text_muted },
        );
        let clip = Rect::from_min_max(Pos2::new(r.min.x + 28.0, r.min.y), Pos2::new(r.max.x - 8.0, r.max.y));
        ui.painter_at(clip).text(
            Pos2::new(clip.min.x, clip.center().y),
            egui::Align2::LEFT_CENTER,
            &b.name,
            egui::FontId::monospace(11.5),
            if b.is_current { palette.text } else { palette.text_sec },
        );
        if resp.clicked() && !b.is_current {
            action = Some(OverlayAction::SwitchBranch(b.name.clone()));
        }

        if !b.is_current && accent_subtle_button(ui, tr("Merge"), Some(merge_w), 22.0, palette).clicked() {
            let msg = (!merge_message.trim().is_empty()).then(|| merge_message.trim().to_owned());
            action = Some(OverlayAction::MergeBranch { source: b.name.clone(), message: msg });
        }
    });

    action
}

/// Renders the compact auto-height `Ctrl+K` Command Palette (`V5-P01`) via [`craft_shell_ui::show_command_palette_card`].
pub fn show_command_palette(ctx: &egui::Context, state: &mut CommandPaletteState, palette: &LorePalette) -> Option<OverlayAction> {
    if !state.open {
        return None;
    }

    type PaletteCommand = (&'static str, &'static str, fn() -> OverlayAction);
    let commands: &[PaletteCommand] = &[
        ("Switch Branch...", "Ctrl+B", || OverlayAction::OpenBranches),
        ("Create New Repository...", "Ctrl+N", || OverlayAction::OpenCreateWizard),
        ("Open Folder...", "Ctrl+O", || OverlayAction::OpenRepoDialog),
        ("Open Repository Settings", "", || OverlayAction::OpenRepoSheet),
        ("Rescan Working Tree", "Ctrl+R", || OverlayAction::FullScan),
        ("Toggle Light / Dark Theme", "Ctrl+Shift+T", || OverlayAction::ToggleTheme),
        ("Switch Language (English / 简体中文)", "", || OverlayAction::ToggleLanguage),
        ("Check for Updates...", "", || OverlayAction::CheckForUpdates),
        ("Open Settings", "Ctrl+,", || OverlayAction::OpenSurface(WorkspaceSurface::Settings)),
    ];

    let items: Vec<CommandPaletteItem<'_>> = commands.iter().map(|&(src, sc, _)| CommandPaletteItem { label: tr(src), shortcut: sc }).collect();
    let (picked, close) =
        show_command_palette_card(ctx, "lorecraft_command_palette", &mut state.query, tr("Type a command..."), &items, &palette.suite);
    if close {
        state.open = false;
        state.query.clear();
    }
    picked.map(|idx| (commands[idx].2)())
}
