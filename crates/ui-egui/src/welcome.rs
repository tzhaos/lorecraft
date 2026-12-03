//! Onboarding Welcome Hub (`V3-P01`) and Create Local Offline Repository Wizard.

use std::path::PathBuf;

use egui::{Color32, CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, Ui, Vec2};
use lorecraft_backend::LoreEnvStatus;
use lorecraft_engine::IgnorePreset;

use crate::i18n::{tr, tr_fmt};
use crate::icons::{Icon, paint_icon, ui_icon};
use crate::palette::LorePalette;
use crate::widgets::{centered_row, modal_header, modal_scrim, primary_button, secondary_button};

/// Wizard form state for creating a new local offline Lore repository.
#[derive(Clone, Debug)]
pub struct CreateWizardState {
    pub open: bool,
    pub parent_dir: String,
    pub repo_name: String,
    pub identity: String,
    pub preset: IgnorePreset,
}

impl CreateWizardState {
    /// Initializes wizard fields using the user's configured default commit identity.
    #[must_use]
    pub fn with_identity(identity: &str) -> Self {
        let base_dir = dirs::document_dir().or_else(dirs::home_dir).map(|p| p.display().to_string()).unwrap_or_default();
        Self {
            open: false,
            parent_dir: base_dir,
            repo_name: "retina-seg-dataset".to_owned(),
            identity: identity.to_owned(),
            preset: IgnorePreset::AcademicDataset,
        }
    }
}

/// User actions emitted by the Welcome Hub or Create Wizard.
pub enum WelcomeAction {
    OpenFolderDialog,
    OpenRecent(PathBuf),
    OpenCreateWizard,
    PickWizardParentDir,
    ReprobeEnvironment,
    SubmitCreate { target_dir: PathBuf, repo_name: String, identity: String, preset: IgnorePreset },
}

fn clean_version_number(raw: Option<&str>) -> String {
    let Some(v) = raw else {
        return String::new();
    };
    let trimmed = v.trim();
    let main_part = trimmed.split('+').next().unwrap_or(trimmed).trim();
    main_part.strip_prefix("lore").unwrap_or(main_part).trim().to_owned()
}

fn welcome_action_button(ui: &mut Ui, icon: Icon, label: &str, primary: bool, enabled: bool, width: f32, palette: &LorePalette) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 38.0), sense);
    let p = ui.painter();

    let (fill, stroke, fg) = if primary {
        let base = if enabled { palette.accent } else { Color32::from_gray(95) };
        (base, Stroke::NONE, palette.on_accent)
    } else {
        let bg = if resp.hovered() && enabled { palette.hover_bg } else { palette.card_bg };
        let st_col = if resp.hovered() && enabled { palette.accent_border } else { palette.border };
        (bg, Stroke::new(1.0, st_col), palette.text)
    };

    p.rect_filled(r, CornerRadius::same(8), fill);
    if stroke != Stroke::NONE {
        p.rect_stroke(r, CornerRadius::same(8), stroke, egui::StrokeKind::Inside);
    }

    let font = egui::FontId::proportional(13.0);
    let galley = p.layout_no_wrap(label.to_owned(), font, fg);
    let total_w = 14.0 + 8.0 + galley.size().x;
    let start_x = r.center().x - total_w * 0.5;
    paint_icon(
        p,
        Rect::from_min_size(Pos2::new(start_x, r.center().y - 7.0), Vec2::splat(14.0)),
        icon,
        if primary { palette.on_accent } else { palette.text_sec },
    );
    p.galley(Pos2::new(start_x + 22.0, r.center().y - galley.size().y * 0.5), galley, fg);

    enabled && resp.clicked()
}

/// Renders the calm v3 Welcome Hub (`V3-P01`) when no repository is open.
pub fn show_welcome_hub(
    ui: &mut Ui,
    env: &LoreEnvStatus,
    recent_repos: &[PathBuf],
    hero_logo: Option<&TextureHandle>,
    palette: &LorePalette,
) -> Option<WelcomeAction> {
    let mut action = None;

    egui::ScrollArea::vertical().id_salt("p01_welcome").auto_shrink([false, false]).show(ui, |ui| {
        let total_w = ui.available_width();
        let card_w = (total_w - 80.0).clamp(420.0, 720.0);
        let side_pad = ((total_w - card_w) * 0.5).max(20.0);

        ui.add_space(76.0);

        // Compact centered Brand Lockup (`V3-P01`)
        ui.vertical_centered(|ui| {
            if let Some(tex) = hero_logo {
                ui.add(egui::Image::new(tex).fit_to_exact_size(Vec2::splat(64.0)).corner_radius(CornerRadius::same(15)));
                ui.add_space(14.0);
            }
            ui.label(RichText::new("LoreCraft").size(24.0).strong().color(palette.text));
            ui.add_space(4.0);
            ui.label(RichText::new(tr("Local visual client for Lore")).size(13.0).color(palette.text_sec));
        });

        ui.add_space(26.0);

        // 3 crisp horizontal action buttons (`V3-P01`)
        let btn_w1 = 164.0;
        let btn_w2 = 148.0;
        let btn_w3 = 160.0;
        let gap = 12.0;
        let row_w = btn_w1 + btn_w2 + btn_w3 + gap * 2.0;
        let btn_pad = ((total_w - row_w) * 0.5).max(20.0);
        ui.horizontal(|ui| {
            ui.add_space(btn_pad);
            ui.spacing_mut().item_spacing.x = gap;
            if welcome_action_button(ui, Icon::Plus, tr("New Repository"), true, env.is_ready(), btn_w1, palette) {
                action = Some(WelcomeAction::OpenCreateWizard);
            }
            if welcome_action_button(ui, Icon::Folder, tr("Open Folder"), false, true, btn_w2, palette) {
                action = Some(WelcomeAction::OpenFolderDialog);
            }
            if welcome_action_button(ui, Icon::Database, tr("Connect Server"), false, true, btn_w3, palette) {
                action = Some(WelcomeAction::OpenFolderDialog);
            }
        });

        ui.add_space(32.0);

        // Prominent centered Recent Repositories card (up to 720px wide)
        ui.horizontal(|ui| {
            ui.add_space(side_pad);
            ui.vertical(|ui| {
                ui.set_width(card_w);

                Frame::new()
                    .fill(palette.card_bg)
                    .stroke(Stroke::new(1.0, palette.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(0))
                    .show(ui, |ui| {
                        ui.set_width(card_w);

                        // Header row
                        Frame::new().inner_margin(Margin::symmetric(18, 12)).show(ui, |ui| {
                            centered_row(ui, 22.0, |ui| {
                                ui.label(RichText::new(tr("Recent Repositories")).size(13.0).strong().color(palette.text));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(RichText::new(recent_repos.len().to_string()).size(11.5).monospace().color(palette.text_muted));
                                });
                            });
                        });

                        let (div_r, _) = ui.allocate_exact_size(Vec2::new(card_w, 1.0), Sense::hover());
                        ui.painter().rect_filled(div_r, 0.0, palette.divider);

                        Frame::new().inner_margin(Margin::same(10)).show(ui, |ui| {
                            ui.set_width(card_w - 20.0);
                            if recent_repos.is_empty() {
                                let (er, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 96.0), Sense::hover());
                                ui.painter().text(
                                    er.center(),
                                    egui::Align2::CENTER_CENTER,
                                    tr("No recent repositories"),
                                    egui::FontId::proportional(13.0),
                                    palette.text_muted,
                                );
                            } else {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                for (idx, repo) in recent_repos.iter().take(6).enumerate() {
                                    let name =
                                        repo.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| repo.display().to_string());
                                    let w = ui.available_width();
                                    let (rr, resp) = ui.allocate_exact_size(Vec2::new(w, 56.0), Sense::click());
                                    let p = ui.painter();
                                    if resp.hovered() {
                                        p.rect_filled(rr, CornerRadius::same(8), palette.selected_bg);
                                    } else if idx == 0 {
                                        p.rect_filled(rr, CornerRadius::same(8), palette.sidebar_bg);
                                    }
                                    paint_icon(
                                        p,
                                        Rect::from_min_size(Pos2::new(rr.min.x + 14.0, rr.center().y - 8.0), Vec2::splat(16.0)),
                                        Icon::Repo,
                                        if resp.hovered() || idx == 0 { palette.accent_text } else { palette.text_muted },
                                    );
                                    let clip =
                                        Rect::from_min_max(Pos2::new(rr.min.x + 42.0, rr.min.y + 8.0), Pos2::new(rr.max.x - 86.0, rr.max.y - 8.0));
                                    ui.painter_at(clip).text(
                                        Pos2::new(clip.min.x, rr.min.y + 11.0),
                                        egui::Align2::LEFT_TOP,
                                        name,
                                        egui::FontId::proportional(13.0),
                                        palette.text,
                                    );
                                    ui.painter_at(clip).text(
                                        Pos2::new(clip.min.x, rr.min.y + 31.0),
                                        egui::Align2::LEFT_TOP,
                                        repo.display().to_string(),
                                        egui::FontId::monospace(10.5),
                                        palette.text_muted,
                                    );
                                    let pill_r = Rect::from_min_size(Pos2::new(rr.max.x - 68.0, rr.center().y - 10.0), Vec2::new(54.0, 20.0));
                                    p.rect_filled(pill_r, CornerRadius::same(5), palette.chrome_bg);
                                    p.text(
                                        pill_r.center(),
                                        egui::Align2::CENTER_CENTER,
                                        tr("Local"),
                                        egui::FontId::proportional(10.5),
                                        palette.text_sec,
                                    );
                                    if resp.clicked() {
                                        action = Some(WelcomeAction::OpenRecent(repo.clone()));
                                    }
                                }
                            }
                        });
                    });

                ui.add_space(26.0);

                // Quiet 1-line bottom health whisper; expand to warning banner ONLY when lore.exe is missing
                if env.is_ready() {
                    let ver_num = clean_version_number(env.lore_version.as_deref());
                    let ver_txt = tr_fmt("lore {version} ready", &[("version", &ver_num)]);
                    let font = egui::FontId::monospace(11.5);
                    let galley = ui.painter().layout_no_wrap(ver_txt, font, palette.text_muted);
                    let pill_w = galley.size().x + 24.0;
                    let pad_x = ((card_w - pill_w) * 0.5).max(0.0);
                    ui.horizontal(|ui| {
                        ui.add_space(pad_x);
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(pill_w, 22.0), Sense::click());
                        let p = ui.painter();
                        if resp.hovered() {
                            p.rect_filled(r, CornerRadius::same(6), palette.hover_bg);
                        }
                        p.circle_filled(Pos2::new(r.min.x + 8.0, r.center().y), 3.5, palette.add_fg);
                        p.galley(Pos2::new(r.min.x + 18.0, r.center().y - galley.size().y * 0.5), galley, palette.text_muted);
                        if resp.on_hover_text(tr("Click to re-check Lore CLI")).clicked() {
                            action = Some(WelcomeAction::ReprobeEnvironment);
                        }
                    });
                } else {
                    Frame::new()
                        .fill(palette.conflict_bg)
                        .stroke(Stroke::new(1.0, palette.conflict_border))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(16, 11))
                        .show(ui, |ui| {
                            ui.set_width(card_w - 32.0);
                            centered_row(ui, 28.0, |ui| {
                                ui_icon(ui, Icon::Alert, 15.0, palette.conflict_fg);
                                ui.label(RichText::new(tr("lore CLI not found — configure path in Settings")).size(12.0).color(palette.conflict_fg));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if secondary_button(ui, tr("Re-check"), Some(82.0), 26.0, true, palette).clicked() {
                                        action = Some(WelcomeAction::ReprobeEnvironment);
                                    }
                                });
                            });
                        });
                }
            });
        });

        ui.add_space(32.0);
    });

    action
}

/// Renders the Create Local Offline Repository & `.loreignore` Preset Wizard modal.
pub fn show_create_wizard(ctx: &egui::Context, state: &mut CreateWizardState, palette: &LorePalette) -> Option<WelcomeAction> {
    if !state.open {
        return None;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.open = false;
        return None;
    }

    let mut action = None;
    let mut keep_open = true;

    if modal_scrim(ctx, "lorecraft_create_wizard_scrim", palette) {
        state.open = false;
        return None;
    }

    egui::Window::new(tr("Create New Local Repository"))
        .id(egui::Id::NULL.with("lorecraft_create_wizard"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(620.0, 496.0))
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
            if modal_header(ui, Some(Icon::Repo), tr("Create New Local Repository"), None, palette) {
                keep_open = false;
            }
            Frame::new().inner_margin(Margin::same(20)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;

                // Local Directory Path + Browse
                ui.label(RichText::new(tr("Repository Folder")).size(12.0).strong().color(palette.text_sec));
                centered_row(ui, 30.0, |ui| {
                    Frame::new()
                        .fill(palette.input_bg)
                        .stroke(Stroke::new(1.0, palette.border))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(10, 5))
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut state.parent_dir)
                                    .frame(Frame::NONE)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width((ui.available_width() - 108.0).max(200.0)),
                            );
                        });
                    if secondary_button(ui, tr("Browse…"), Some(88.0), 30.0, true, palette).clicked() {
                        action = Some(WelcomeAction::PickWizardParentDir);
                    }
                });
                ui.add_space(6.0);

                // 2-Column Repository Name + Commit Identity
                ui.columns(2, |cols| {
                    cols[0].label(RichText::new(tr("Repository Name")).size(12.0).strong().color(palette.text_sec));
                    cols[0].add_space(4.0);
                    Frame::new()
                        .fill(palette.input_bg)
                        .stroke(Stroke::new(1.0, palette.border))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(&mut cols[0], |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut state.repo_name)
                                    .frame(Frame::NONE)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(f32::INFINITY),
                            );
                        });

                    cols[1].label(RichText::new(tr("Author Identity")).size(12.0).strong().color(palette.text_sec));
                    cols[1].add_space(4.0);
                    Frame::new()
                        .fill(palette.input_bg)
                        .stroke(Stroke::new(1.0, palette.border))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(&mut cols[1], |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut state.identity)
                                    .frame(Frame::NONE)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(f32::INFINITY),
                            );
                        });
                });

                ui.add_space(8.0);
                ui.label(RichText::new(tr("Ignore Preset")).size(12.0).strong().color(palette.text_sec));

                // 2x2 Interactive Preset Radio Cards
                let presets = [
                    (IgnorePreset::AcademicDataset, tr("ML / Research Dataset"), tr("Excludes temp logs, caches & notebooks")),
                    (IgnorePreset::GameUnreal, tr("Game Dev / Unreal Engine"), tr("Excludes Binaries/, Intermediate/ & caches")),
                    (IgnorePreset::General, tr("General Project"), tr("Excludes OS thumbnails, swap & build files")),
                    (IgnorePreset::Empty, tr("Blank Template"), tr("No preset rules — edit `.loreignore` later")),
                ];
                let gap = 10.0;
                let card_w = (ui.available_width() - gap) * 0.5;
                for pair in presets.chunks(2) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for &(preset, title, sub) in pair {
                            let active = state.preset == preset;
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(card_w, 56.0), Sense::click());
                            let p = ui.painter();
                            p.rect_filled(r, CornerRadius::same(8), if active { palette.selected_bg } else { palette.sidebar_bg });
                            p.rect_stroke(
                                r,
                                CornerRadius::same(8),
                                Stroke::new(if active { 1.5 } else { 1.0 }, if active { palette.accent } else { palette.border }),
                                egui::StrokeKind::Inside,
                            );
                            let radio_c = Pos2::new(r.min.x + 18.0, r.center().y);
                            p.circle_stroke(radio_c, 7.0, Stroke::new(1.5, if active { palette.accent } else { palette.text_muted }));
                            if active {
                                p.circle_filled(radio_c, 3.8, palette.accent);
                            }
                            let text_clip = Rect::from_min_max(Pos2::new(r.min.x + 34.0, r.min.y), Pos2::new(r.max.x - 8.0, r.max.y));
                            ui.painter_at(text_clip).text(
                                Pos2::new(r.min.x + 34.0, r.min.y + 11.0),
                                egui::Align2::LEFT_TOP,
                                title,
                                egui::FontId::proportional(12.5),
                                palette.text,
                            );
                            ui.painter_at(text_clip).text(
                                Pos2::new(r.min.x + 34.0, r.min.y + 31.0),
                                egui::Align2::LEFT_TOP,
                                sub,
                                egui::FontId::proportional(10.5),
                                palette.text_muted,
                            );
                            if resp.clicked() {
                                state.preset = preset;
                            }
                        }
                    });
                }

                ui.add_space(4.0);
                // Live `.loreignore` Preview Box
                let preview_rules = state.preset.content().map_or_else(
                    || tr("(Blank — no ignore patterns written initially)").to_owned(),
                    |c| c.lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')).take(6).collect::<Vec<_>>().join("  ·  "),
                );
                Frame::new()
                    .fill(palette.input_bg)
                    .stroke(Stroke::new(1.0, palette.divider))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(tr("Will write to root `.loreignore`:")).size(10.5).color(palette.text_muted));
                        ui.label(RichText::new(preview_rules).size(11.0).monospace().color(palette.text_sec));
                    });

                ui.add_space(10.0);
                let can_submit = !state.parent_dir.trim().is_empty() && !state.repo_name.trim().is_empty() && !state.identity.trim().is_empty();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if primary_button(ui, tr("Create Repository"), Some(144.0), 34.0, can_submit, palette).clicked() {
                        let target_dir = PathBuf::from(state.parent_dir.trim()).join(state.repo_name.trim());
                        action = Some(WelcomeAction::SubmitCreate {
                            target_dir,
                            repo_name: state.repo_name.trim().to_owned(),
                            identity: state.identity.trim().to_owned(),
                            preset: state.preset,
                        });
                        state.open = false;
                    }
                    if secondary_button(ui, tr("Cancel"), Some(82.0), 34.0, true, palette).clicked() {
                        state.open = false;
                    }
                });
            });
        });

    if !keep_open {
        state.open = false;
    }
    action
}
