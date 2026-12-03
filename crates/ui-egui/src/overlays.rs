//! Modal overlays (`V3-P05`): Repo Switcher popover, Branch Switcher / Merge dialog, and Command Palette (`Ctrl+K`).

use std::path::{Path, PathBuf};

use egui::{CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use lorecraft_backend::BranchInfo;
use lorecraft_engine::WorkspaceSurface;

use crate::i18n::tr;
use crate::icons::{Icon, paint_icon, ui_icon};
use crate::palette::LorePalette;
use crate::widgets::{accent_subtle_button, centered_row, compact_button, modal_header, modal_scrim, primary_button};

/// State for the top-left Repository Switcher dropdown (`V3-P05`).
#[derive(Clone, Debug, Default)]
pub struct RepoSwitcherState {
    pub open: bool,
}

/// State for the Branch Switcher / Create / Merge modal.
#[derive(Clone, Debug, Default)]
pub struct BranchModalState {
    pub open: bool,
    pub new_branch_name: String,
    pub merge_message: String,
}

/// State for the `Ctrl+K` / `Ctrl+Shift+P` Command Palette (`V3-P05`).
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
}

/// Renders the `V3-P05` Repository Switcher dropdown anchored under the titlebar repo breadcrumb.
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

    egui::Area::new(egui::Id::NULL.with("lorecraft_repo_switcher"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .fixed_pos(Pos2::new(34.0, 42.0))
        .show(ctx, |ui| {
            Frame::new()
                .fill(palette.card_bg)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(8))
                .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 20, spread: 0, color: egui::Color32::from_black_alpha(64) })
                .show(ui, |ui| {
                    ui.set_width(268.0);
                    ui.spacing_mut().item_spacing.y = 3.0;

                    Frame::new().inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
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
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
                            let p = ui.painter();
                            if is_current {
                                p.rect_filled(r, CornerRadius::same(7), palette.selected_bg);
                                p.rect_stroke(r, CornerRadius::same(7), Stroke::new(1.0, palette.selected_border), egui::StrokeKind::Inside);
                            } else if resp.hovered() {
                                p.rect_filled(r, CornerRadius::same(7), palette.hover_bg);
                            }
                            if is_current {
                                paint_icon(
                                    p,
                                    Rect::from_min_size(Pos2::new(r.min.x + 10.0, r.center().y - 6.0), Vec2::splat(12.0)),
                                    Icon::Check,
                                    palette.accent_text,
                                );
                            }
                            let clip = Rect::from_min_max(Pos2::new(r.min.x + 28.0, r.min.y), Pos2::new(r.max.x - 42.0, r.max.y));
                            ui.painter_at(clip).text(
                                Pos2::new(clip.min.x, clip.center().y),
                                egui::Align2::LEFT_CENTER,
                                name,
                                egui::FontId::proportional(12.5),
                                if is_current { palette.text } else { palette.text_sec },
                            );
                            if is_current {
                                p.text(
                                    Pos2::new(r.max.x - 10.0, r.center().y),
                                    egui::Align2::RIGHT_CENTER,
                                    format!("#{current_rev}"),
                                    egui::FontId::monospace(10.5),
                                    palette.text_muted,
                                );
                            }
                            if resp.clicked() {
                                state.open = false;
                                if is_current {
                                    action = Some(OverlayAction::ReturnToWorkbench);
                                } else {
                                    action = Some(OverlayAction::OpenRepo(repo.clone()));
                                }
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

    action
}

fn show_switcher_action_row(ui: &mut Ui, icon: Icon, label: &str, shortcut: &str, palette: &LorePalette) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, CornerRadius::same(7), palette.hover_bg);
    }
    paint_icon(p, Rect::from_min_size(Pos2::new(r.min.x + 10.0, r.center().y - 6.5), Vec2::splat(13.0)), icon, palette.text_sec);
    p.text(Pos2::new(r.min.x + 30.0, r.center().y), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(12.5), palette.text);
    p.text(Pos2::new(r.max.x - 10.0, r.center().y), egui::Align2::RIGHT_CENTER, shortcut, egui::FontId::monospace(10.5), palette.text_muted);
    resp.clicked()
}

/// Renders the Branch Switcher / Create / Merge dialog.
pub fn show_branch_modal(ctx: &egui::Context, state: &mut BranchModalState, branches: &[BranchInfo], palette: &LorePalette) -> Option<OverlayAction> {
    if !state.open {
        return None;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.open = false;
        return None;
    }
    let mut action = None;
    let mut keep_open = true;

    if modal_scrim(ctx, "lorecraft_branch_scrim", palette) {
        state.open = false;
        return None;
    }

    egui::Window::new(tr("Branches"))
        .id(egui::Id::NULL.with("lorecraft_branch_modal"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(490.0, 420.0))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            Frame::new()
                .fill(palette.card_bg)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(0))
                .shadow(egui::epaint::Shadow { offset: [0, 14], blur: 32, spread: 0, color: egui::Color32::from_black_alpha(88) }),
        )
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if modal_header(ui, Some(Icon::Branch), tr("Branches"), None, palette) {
                keep_open = false;
            }
            Frame::new().inner_margin(Margin::same(16)).show(ui, |ui| {
                centered_row(ui, 30.0, |ui| {
                    Frame::new()
                        .fill(palette.input_bg)
                        .stroke(Stroke::new(1.0, palette.border))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.set_width((ui.available_width() - 122.0).max(160.0));
                            centered_row(ui, 20.0, |ui| {
                                ui_icon(ui, Icon::Search, 13.0, palette.text_muted);
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.new_branch_name)
                                        .frame(Frame::NONE)
                                        .hint_text(tr("Filter or type new branch name..."))
                                        .desired_width(ui.available_width()),
                                );
                            });
                        });

                    let can_create = !state.new_branch_name.trim().is_empty();
                    if primary_button(ui, tr("+ New Branch"), Some(108.0), 30.0, can_create, palette).clicked() {
                        action = Some(OverlayAction::CreateBranch(state.new_branch_name.trim().to_owned()));
                        state.new_branch_name.clear();
                        state.open = false;
                    }
                });

                ui.add_space(10.0);
                let q = state.new_branch_name.trim().to_ascii_lowercase();
                egui::ScrollArea::vertical().max_height(308.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    for b in branches {
                        if b.archived {
                            continue;
                        }
                        if !q.is_empty() && !b.name.to_ascii_lowercase().contains(&q) {
                            continue;
                        }
                        Frame::new()
                            .fill(if b.is_current { palette.selected_bg } else { palette.sidebar_bg })
                            .stroke(Stroke::new(1.0, if b.is_current { palette.selected_border } else { palette.divider }))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                centered_row(ui, 26.0, |ui| {
                                    ui_icon(
                                        ui,
                                        if b.is_current { Icon::Check } else { Icon::Branch },
                                        13.0,
                                        if b.is_current { palette.accent_text } else { palette.text_muted },
                                    );
                                    ui.label(RichText::new(&b.name).size(12.5).strong().monospace().color(palette.text));
                                    if b.is_current {
                                        Frame::new()
                                            .fill(palette.accent_soft)
                                            .corner_radius(CornerRadius::same(4))
                                            .inner_margin(Margin::symmetric(6, 1))
                                            .show(ui, |ui| {
                                                ui.label(RichText::new(tr("Current")).size(10.0).color(palette.accent_text));
                                            });
                                    }
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        if !b.is_current {
                                            if accent_subtle_button(ui, tr("Merge"), Some(58.0), 24.0, palette).clicked() {
                                                let msg = (!state.merge_message.trim().is_empty()).then(|| state.merge_message.trim().to_owned());
                                                action = Some(OverlayAction::MergeBranch { source: b.name.clone(), message: msg });
                                                state.open = false;
                                            }
                                            if compact_button(ui, tr("Switch"), Some(58.0), palette).clicked() {
                                                action = Some(OverlayAction::SwitchBranch(b.name.clone()));
                                                state.open = false;
                                            }
                                        }
                                    });
                                });
                            });
                    }
                });
            });
        });

    if !keep_open {
        state.open = false;
    }
    action
}

/// Renders the `V3-P05` fuzzy Command Palette (`Ctrl+K` / `Ctrl+Shift+P`).
pub fn show_command_palette(ctx: &egui::Context, state: &mut CommandPaletteState, palette: &LorePalette) -> Option<OverlayAction> {
    if !state.open {
        return None;
    }
    let mut action = None;
    let mut keep_open = true;

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.open = false;
        return None;
    }
    let enter_pressed = ctx.input(|i| i.key_pressed(egui::Key::Enter));

    type PaletteCommand = (&'static str, &'static str, fn() -> OverlayAction);
    let commands: &[PaletteCommand] = &[
        ("Switch Branch...", "Ctrl+B", || OverlayAction::OpenBranches),
        ("Create New Repository...", "Ctrl+N", || OverlayAction::OpenCreateWizard),
        ("Open Folder...", "Ctrl+O", || OverlayAction::OpenRepoDialog),
        ("Open Repository Settings", "", || OverlayAction::OpenRepoSheet),
        ("Toggle Light / Dark Theme", "Ctrl+Shift+T", || OverlayAction::ToggleTheme),
        ("Switch Language (English / 简体中文)", "", || OverlayAction::ToggleLanguage),
        ("Rescan Working Tree", "Ctrl+R", || OverlayAction::FullScan),
        ("Verify Integrity", "", || OverlayAction::RunVerify),
        ("Run Garbage Collection", "", || OverlayAction::RunGc),
        ("Open Settings", "Ctrl+,", || OverlayAction::OpenSurface(WorkspaceSurface::Settings)),
        ("Show Activity Log", "", || OverlayAction::ToggleNotifications),
    ];

    let screen_rect = ctx.input(|i| i.viewport_rect());
    egui::Area::new(egui::Id::NULL.with("lorecraft_cmd_scrim")).order(egui::Order::Middle).fade_in(false).fixed_pos(screen_rect.min).show(
        ctx,
        |ui| {
            let (r, resp) = ui.allocate_exact_size(screen_rect.size(), Sense::click());
            let scrim = if palette.is_dark { egui::Color32::from_black_alpha(128) } else { egui::Color32::from_black_alpha(72) };
            ui.painter().rect_filled(r, 0.0, scrim);
            if resp.clicked() {
                state.open = false;
            }
        },
    );

    egui::Window::new("Command Palette")
        .id(egui::Id::NULL.with("lorecraft_command_palette"))
        .open(&mut keep_open)
        .order(egui::Order::Foreground)
        .fade_in(false)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(540.0, 340.0))
        .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 110.0))
        .frame(
            Frame::new()
                .fill(palette.chrome_elev)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(12))
                .shadow(egui::epaint::Shadow { offset: [0, 12], blur: 28, spread: 0, color: egui::Color32::from_black_alpha(96) }),
        )
        .show(ctx, |ui| {
            Frame::new()
                .fill(palette.input_bg)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    centered_row(ui, 22.0, |ui| {
                        ui_icon(ui, Icon::Search, 14.0, palette.accent_text);
                        let edit = ui.add(
                            egui::TextEdit::singleline(&mut state.query)
                                .frame(Frame::NONE)
                                .hint_text(tr("Type a command..."))
                                .desired_width((ui.available_width() - 42.0).max(200.0)),
                        );
                        edit.request_focus();
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            Frame::new().fill(palette.chrome_elev).corner_radius(CornerRadius::same(4)).inner_margin(Margin::symmetric(6, 2)).show(
                                ui,
                                |ui| {
                                    ui.label(RichText::new("ESC").size(9.5).monospace().color(palette.text_muted));
                                },
                            );
                        });
                    });
                });

            ui.add_space(10.0);
            let q = state.query.trim();
            type MatchedCommand = (u32, &'static str, &'static str, fn() -> OverlayAction);
            let mut matched: Vec<MatchedCommand> = if q.is_empty() {
                commands.iter().map(|&(src, sc, act)| (0, tr(src), sc, act)).collect()
            } else {
                let mut matcher = nucleo_matcher::Matcher::new(nucleo_matcher::Config::DEFAULT);
                let pat = nucleo_matcher::pattern::Pattern::parse(
                    q,
                    nucleo_matcher::pattern::CaseMatching::Ignore,
                    nucleo_matcher::pattern::Normalization::Smart,
                );
                let mut buf = Vec::new();
                let mut rows: Vec<MatchedCommand> = commands
                    .iter()
                    .filter_map(|&(src, sc, act)| {
                        let localized = tr(src);
                        let s1 = pat.score(nucleo_matcher::Utf32Str::new(localized, &mut buf), &mut matcher);
                        let s2 = pat.score(nucleo_matcher::Utf32Str::new(src, &mut buf), &mut matcher);
                        s1.max(s2).map(|score| (score, localized, sc, act))
                    })
                    .collect();
                rows.sort_by_key(|r| std::cmp::Reverse(r.0));
                rows
            };
            egui::ScrollArea::vertical().max_height(274.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                for (visible_idx, (_, localized, shortcut, make_act)) in matched.drain(..).enumerate() {
                    let highlighted = visible_idx == 0;
                    let clicked = show_palette_row(ui, localized, shortcut, highlighted, palette);
                    if clicked || (highlighted && enter_pressed) {
                        action = Some(make_act());
                        state.open = false;
                        state.query.clear();
                    }
                }
            });
        });

    if !keep_open {
        state.open = false;
    }
    action
}

fn show_palette_row(ui: &mut Ui, title: &str, shortcut: &str, highlighted: bool, palette: &LorePalette) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::click());
    let p = ui.painter();
    let active = highlighted || resp.hovered();
    if active {
        p.rect_filled(r, CornerRadius::same(7), palette.selected_bg);
        p.rect_stroke(r, CornerRadius::same(7), Stroke::new(1.0, palette.selected_border), egui::StrokeKind::Inside);
    }
    let title_clip = Rect::from_min_max(Pos2::new(r.min.x + 14.0, r.min.y), Pos2::new(r.max.x - 104.0, r.max.y));
    ui.painter_at(title_clip).text(
        Pos2::new(title_clip.min.x, title_clip.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(12.5),
        if active { palette.text } else { palette.text_sec },
    );
    if !shortcut.is_empty() {
        p.text(Pos2::new(r.max.x - 12.0, r.center().y), egui::Align2::RIGHT_CENTER, shortcut, egui::FontId::monospace(10.5), palette.text_muted);
    }
    resp.clicked()
}
