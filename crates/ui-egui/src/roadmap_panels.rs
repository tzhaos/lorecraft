//! Unified Repository Sheet (`V3-P02` / `V3-P03`) and 5-Section Settings Workbench (`V3-P04`).

use std::collections::BTreeSet;
use std::path::PathBuf;

use craft_theme::{ContrastChoice, ModeChoice};
use egui::{Color32, CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use lorecraft_backend::SparseViewRule;
use lorecraft_engine::{IgnorePreset, LoreEngine};
use lorecraft_preview::format_bytes;

use crate::i18n::{LanguagePref, tr, tr_fmt};
use crate::icons::{CheckState, Icon, intent_checkbox, ui_icon};
use crate::palette::LorePalette;
use crate::storage::LoreCraftConfig;
use crate::widgets::{accent_subtle_button, centered_row, compact_button, danger_button, primary_button, secondary_button};

/// Active tab inside the unified Repository Sheet (`V3-P02` / `V3-P03`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RepoTab {
    #[default]
    IgnoreSparse,
    StorageHealth,
    ServerLocks,
}

impl RepoTab {
    fn label(self) -> &'static str {
        match self {
            Self::IgnoreSparse => tr("Ignore & Sparse"),
            Self::StorageHealth => tr("Storage & Health"),
            Self::ServerLocks => tr("Server & Locks"),
        }
    }
}

/// Section navigation inside the 5-section Settings Workbench (`V3-P04`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsSection {
    #[default]
    Appearance,
    LoreEngine,
    DiffPreview,
    AiMcp,
    About,
}

impl SettingsSection {
    fn label(self) -> &'static str {
        match self {
            Self::Appearance => tr("Appearance"),
            Self::LoreEngine => tr("Lore Engine"),
            Self::DiffPreview => tr("Diff & Preview"),
            Self::AiMcp => tr("AI & MCP"),
            Self::About => tr("About"),
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::Appearance => tr("Theme, language, and contrast."),
            Self::LoreEngine => tr("CLI path, identity, and file watcher."),
            Self::DiffPreview => tr("Diff layout, grouping, and shortcuts."),
            Self::AiMcp => tr("MCP server and allowed directory roots."),
            Self::About => tr("Local visual client for Lore"),
        }
    }
}

/// Mutable state for the unified Repository Sheet and Settings Workbench.
#[derive(Clone, Debug)]
pub struct PanelsState {
    pub repo_tab: RepoTab,
    pub settings_section: SettingsSection,
    pub loreignore_draft: String,
    pub loreignore_loaded_for: Option<PathBuf>,
    pub server_data_dir: String,
    pub sparse_excluded: BTreeSet<String>,
    pub sparse_custom_pattern: String,
    pub sparse_loaded_for: Option<PathBuf>,
    pub lock_path_input: String,
    pub mcp_write_sandbox: String,
}

impl Default for PanelsState {
    fn default() -> Self {
        let server_dir = dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("lorecraft").join("local-server").display().to_string();
        let sandbox_dir = std::env::temp_dir().join("lorecraft-agent-sandbox").display().to_string();
        Self {
            repo_tab: RepoTab::IgnoreSparse,
            settings_section: SettingsSection::Appearance,
            loreignore_draft: String::new(),
            loreignore_loaded_for: None,
            server_data_dir: server_dir,
            sparse_excluded: BTreeSet::new(),
            sparse_custom_pattern: String::new(),
            sparse_loaded_for: None,
            lock_path_input: String::new(),
            mcp_write_sandbox: sandbox_dir,
        }
    }
}

/// Actions emitted by the Repository Sheet and Settings Workbench.
pub enum PanelAction {
    BackToWorkbench,
    SelectRepoTab(RepoTab),
    RunVerify,
    RunGc,
    RefreshStorage,
    SaveLoreIgnore(String),
    StartLocalServer(PathBuf),
    StopLocalServer,
    RefreshTopology,
    SaveSparseView(Vec<SparseViewRule>),
    RefreshLocksAndLinks,
    AcquireLock(String),
    ReleaseLock(String),
    CopyToClipboard(String),
    SetMode(ModeChoice),
    SetContrast(ContrastChoice),
    SetLanguage(LanguagePref),
    SaveSettings,
    ReprobeEnvironment,
}

fn badge_pill(ui: &mut Ui, label: &str, fg: Color32, bg: Color32, border: Option<Color32>) {
    let mut f = Frame::new().fill(bg).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(10, 3));
    if let Some(b) = border {
        f = f.stroke(Stroke::new(1.0, b));
    }
    f.show(ui, |ui| {
        ui.label(RichText::new(label).size(11.0).strong().color(fg));
    });
}

fn kv_row(ui: &mut Ui, label: &str, value: &str, value_col: Color32, mono: bool, palette: &LorePalette) {
    Frame::new()
        .fill(palette.input_bg)
        .stroke(Stroke::new(1.0, palette.divider))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            centered_row(ui, 20.0, |ui| {
                ui.label(RichText::new(label).size(12.0).color(palette.text_sec));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut rt = RichText::new(value).size(12.0).color(value_col);
                    if mono {
                        rt = rt.monospace();
                    }
                    ui.label(rt);
                });
            });
        });
}

fn sheet_card(ui: &mut Ui, title: &str, right_hint: Option<&str>, palette: &LorePalette, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            centered_row(ui, 22.0, |ui| {
                ui.label(RichText::new(title).size(14.0).strong().color(palette.text));
                if let Some(hint) = right_hint {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(hint).size(11.5).monospace().color(palette.text_muted));
                    });
                }
            });
            ui.add_space(12.0);
            body(ui);
        });
}

/// Renders the unified 3-tab Repository Sheet (`Ignore & Sparse` | `Storage & Health` | `Server & Locks`).
pub fn show_repository_sheet(ui: &mut Ui, engine: &LoreEngine, state: &mut PanelsState, is_busy: bool, palette: &LorePalette) -> Option<PanelAction> {
    if state.loreignore_loaded_for != engine.repo_dir {
        state.loreignore_draft = engine.loreignore_text.clone();
        state.loreignore_loaded_for = engine.repo_dir.clone();
    }
    if state.sparse_loaded_for != engine.repo_dir {
        state.sparse_excluded.clear();
        for rule in &engine.sparse_rules {
            if !rule.include {
                state.sparse_excluded.insert(rule.pattern.clone());
            }
        }
        state.sparse_loaded_for = engine.repo_dir.clone();
    }

    let mut action = None;

    // Top Sheet Header (`V3-P02` / `V3-P03`): `Repository` + 3 segmented tabs + `Done`
    Frame::new().fill(palette.chrome_bg).stroke(Stroke::new(1.0, palette.border)).inner_margin(Margin::symmetric(24, 10)).show(ui, |ui| {
        centered_row(ui, 30.0, |ui| {
            ui.label(RichText::new(tr("Repository")).size(16.0).strong().color(palette.text));
            ui.add_space(20.0);

            // 3-segment tab bar
            let tabs = [RepoTab::IgnoreSparse, RepoTab::StorageHealth, RepoTab::ServerLocks];
            let seg_w = 132.0;
            let total_seg_w = seg_w * 3.0 + 6.0;
            let (seg_rect, _) = ui.allocate_exact_size(Vec2::new(total_seg_w, 30.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(seg_rect, CornerRadius::same(8), palette.input_bg);
            p.rect_stroke(seg_rect, CornerRadius::same(8), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);

            for (i, tab) in tabs.into_iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(seg_rect.min.x + 3.0 + i as f32 * seg_w, seg_rect.min.y + 3.0), Vec2::new(seg_w, 24.0));
                let resp = ui.interact(r, ui.scope_id().with(("repo_tab", i)), Sense::click());
                let active = state.repo_tab == tab;
                if active {
                    p.rect_filled(r, CornerRadius::same(6), palette.chrome_elev);
                    p.rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
                } else if resp.hovered() {
                    p.rect_filled(r, CornerRadius::same(6), palette.hover_bg);
                }
                p.text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    tab.label(),
                    egui::FontId::proportional(12.0),
                    if active { palette.text } else { palette.text_muted },
                );
                if resp.clicked() && !active {
                    state.repo_tab = tab;
                    action = Some(PanelAction::SelectRepoTab(tab));
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if secondary_button(ui, tr("Done"), Some(68.0), 30.0, true, palette).clicked() {
                    action = Some(PanelAction::BackToWorkbench);
                }
            });
        });
    });

    egui::ScrollArea::vertical().id_salt("repo_sheet_scroll").auto_shrink([false, false]).show(ui, |ui| {
        Frame::new().inner_margin(Margin::symmetric(28, 24)).show(ui, |ui| match state.repo_tab {
            RepoTab::IgnoreSparse => {
                if let Some(a) = show_ignore_sparse_tab(ui, engine, state, palette) {
                    action = Some(a);
                }
            }
            RepoTab::StorageHealth => {
                if let Some(a) = show_storage_health_tab(ui, engine, is_busy, palette) {
                    action = Some(a);
                }
            }
            RepoTab::ServerLocks => {
                if let Some(a) = show_server_locks_tab(ui, engine, state, palette) {
                    action = Some(a);
                }
            }
        });
    });

    action
}

fn show_ignore_sparse_tab(ui: &mut Ui, engine: &LoreEngine, state: &mut PanelsState, palette: &LorePalette) -> Option<PanelAction> {
    let mut action = None;

    ui.columns(2, |cols| {
        cols[0].spacing_mut().item_spacing.y = 0.0;
        cols[1].spacing_mut().item_spacing.y = 0.0;

        // Left Card: `.loreignore` editor + 3 concise preset chips + `Save & Rescan` (`V3-P02`)
        sheet_card(&mut cols[0], tr("Ignore Rules (.loreignore)"), None, palette, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                for (preset, chip_lbl) in [
                    (IgnorePreset::AcademicDataset, tr("+ ML Dataset")),
                    (IgnorePreset::GameUnreal, tr("+ Game / UE5")),
                    (IgnorePreset::General, tr("+ General")),
                ] {
                    if accent_subtle_button(ui, chip_lbl, None, 26.0, palette).clicked()
                        && let Some(snippet) = preset.content()
                    {
                        if !state.loreignore_draft.ends_with('\n') && !state.loreignore_draft.is_empty() {
                            state.loreignore_draft.push('\n');
                        }
                        state.loreignore_draft.push_str(snippet);
                    }
                }
            });

            ui.add_space(12.0);
            Frame::new()
                .fill(palette.input_bg)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut state.loreignore_draft)
                            .frame(Frame::NONE)
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(19)
                            .desired_width(f32::INFINITY),
                    );
                });

            ui.add_space(14.0);
            centered_row(ui, 32.0, |ui| {
                let has_bad_glob = state.loreignore_draft.lines().any(|l| l.trim_start().starts_with("**/"));
                if has_bad_glob {
                    ui.label(RichText::new(tr("Leading `**/` is not supported by Lore ignore syntax.")).size(11.5).color(palette.mod_fg));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_button(ui, tr("Save & Rescan"), Some(124.0), 32.0, engine.repo_dir.is_some(), palette).clicked() {
                        action = Some(PanelAction::SaveLoreIgnore(state.loreignore_draft.clone()));
                    }
                });
            });
        });

        // Right Card: `.lore/view` folder checkboxes + exclude glob + preview + `Apply Rules` (`V3-P02`)
        let total_dirs = engine.repo_subdirectories.len();
        let included_dirs = engine.repo_subdirectories.iter().filter(|d| !state.sparse_excluded.contains(*d)).count();
        let shown_s = included_dirs.to_string();
        let total_s = total_dirs.to_string();
        let dir_hint = tr_fmt("{shown} / {total} directories materialized", &[("shown", &shown_s), ("total", &total_s)]);

        sheet_card(&mut cols[1], tr("Sparse View (.lore/view)"), Some(&dir_hint), palette, |ui| {
            Frame::new()
                .fill(palette.input_bg)
                .stroke(Stroke::new(1.0, palette.divider))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if engine.repo_subdirectories.is_empty() {
                        ui.label(RichText::new(tr("No subdirectories detected in this repository.")).size(12.0).color(palette.text_muted));
                    } else {
                        egui::ScrollArea::vertical().id_salt("sparse_tree_scroll").max_height(156.0).show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            for dir in &engine.repo_subdirectories {
                                let included = !state.sparse_excluded.contains(dir);
                                centered_row(ui, 22.0, |ui| {
                                    let st = if included { CheckState::Checked } else { CheckState::Unchecked };
                                    if intent_checkbox(ui, st, palette.accent, palette.card_bg, palette.border).clicked() {
                                        if included {
                                            state.sparse_excluded.insert(dir.clone());
                                        } else {
                                            state.sparse_excluded.remove(dir);
                                        }
                                    }
                                    ui_icon(ui, Icon::Folder, 14.0, if included { palette.accent_text } else { palette.text_muted });
                                    let clean_dir = format!("{}/", dir.trim_end_matches('/'));
                                    ui.label(RichText::new(clean_dir).size(12.5).monospace().color(if included {
                                        palette.text
                                    } else {
                                        palette.text_muted
                                    }));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let (tag, col) =
                                            if included { (tr("Materialized"), palette.add_fg) } else { (tr("Excluded"), palette.text_muted) };
                                        ui.label(RichText::new(tag).size(11.5).color(col));
                                    });
                                });
                            }
                        });
                    }
                });

            ui.add_space(12.0);
            centered_row(ui, 30.0, |ui| {
                Frame::new()
                    .fill(palette.input_bg)
                    .stroke(Stroke::new(1.0, palette.border))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.sparse_custom_pattern)
                                .frame(Frame::NONE)
                                .hint_text(tr("Exclude glob pattern (e.g. raw_4k/**)"))
                                .desired_width((ui.available_width() - 104.0).max(160.0)),
                        );
                    });
                if secondary_button(ui, tr("+ Exclude"), Some(88.0), 30.0, true, palette).clicked() && !state.sparse_custom_pattern.trim().is_empty()
                {
                    state.sparse_excluded.insert(state.sparse_custom_pattern.trim().to_owned());
                    state.sparse_custom_pattern.clear();
                }
            });

            ui.add_space(14.0);
            ui.label(RichText::new(tr("Generated rules")).size(11.5).color(palette.text_muted));
            ui.add_space(6.0);

            let mut preview_lines = vec!["# Track all directories except unchecked subtrees".to_owned(), "**".to_owned()];
            for ex in &state.sparse_excluded {
                preview_lines.push(format!("-{ex}"));
            }
            Frame::new()
                .fill(palette.input_bg)
                .stroke(Stroke::new(1.0, palette.divider))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(152.0);
                    for line in preview_lines.iter().take(10) {
                        ui.label(RichText::new(line).size(11.5).monospace().color(palette.text_sec));
                    }
                });

            ui.add_space(14.0);
            centered_row(ui, 32.0, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_button(ui, tr("Apply Rules"), Some(112.0), 32.0, engine.repo_dir.is_some(), palette).clicked() {
                        let mut rules = vec![SparseViewRule { include: true, pattern: "**".to_owned() }];
                        for pat in &state.sparse_excluded {
                            rules.push(SparseViewRule { include: false, pattern: pat.clone() });
                        }
                        action = Some(PanelAction::SaveSparseView(rules));
                    }
                });
            });
        });
    });

    action
}

fn show_storage_health_tab(ui: &mut Ui, engine: &LoreEngine, is_busy: bool, palette: &LorePalette) -> Option<PanelAction> {
    let mut action = None;

    let stats = &engine.storage_stats;
    let work_sz = format_bytes(stats.working_tree_bytes);
    let work_cnt = stats.working_file_count.to_string();
    let work_val = tr_fmt("{size} · {count} files", &[("size", &work_sz), ("count", &work_cnt)]);
    let store_sz = format_bytes(stats.lore_store_bytes);
    let store_cnt = stats.store_object_count.to_string();
    let store_val = tr_fmt("{size} · {count} chunks", &[("size", &store_sz), ("count", &store_cnt)]);
    let (integrity_txt, integrity_col) = match &engine.last_maintenance {
        Some(r) => (format!("{} — {}", r.operation.to_uppercase(), r.summary), if r.succeeded { palette.add_fg } else { palette.del_fg }),
        None => (tr("Not yet verified this session").to_owned(), palette.text_muted),
    };

    ui.columns(2, |cols| {
        sheet_card(&mut cols[0], tr("Local Store & Integrity"), None, palette, |ui| {
            kv_row(ui, tr("Working Directory"), &work_val, palette.text, true, palette);
            ui.add_space(8.0);
            kv_row(ui, tr(".lore/ Store"), &store_val, palette.text, true, palette);
            ui.add_space(8.0);
            kv_row(ui, tr("Integrity"), &integrity_txt, integrity_col, false, palette);

            ui.add_space(16.0);
            centered_row(ui, 32.0, |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if primary_button(ui, tr("Verify Integrity"), Some(122.0), 32.0, !is_busy && engine.repo_dir.is_some(), palette).clicked() {
                    action = Some(PanelAction::RunVerify);
                }

                if secondary_button(ui, tr("Garbage Collect"), Some(122.0), 32.0, !is_busy && engine.repo_dir.is_some(), palette).clicked() {
                    action = Some(PanelAction::RunGc);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, tr("Refresh"), Some(76.0), 32.0, true, palette).clicked() {
                        action = Some(PanelAction::RefreshStorage);
                    }
                });
            });
        });

        sheet_card(&mut cols[1], tr("Repository Information"), None, palette, |ui| {
            let repo_path = engine.repo_dir.as_ref().map_or_else(|| "—".to_owned(), |p| p.display().to_string());
            let branch = if engine.head.branch_name.is_empty() { "main".to_owned() } else { engine.head.branch_name.clone() };
            let short_rev: String = engine.head.revision.chars().take(8).collect();
            let head_rev = format!("#{} · {}", engine.head.revision_number, short_rev);
            let rev_count = engine.history.len().to_string();

            kv_row(ui, tr("Directory"), &repo_path, palette.text_sec, true, palette);
            ui.add_space(8.0);
            kv_row(ui, tr("Active Branch"), &branch, palette.text, true, palette);
            ui.add_space(8.0);
            kv_row(ui, tr("HEAD Revision"), &head_rev, palette.text, true, palette);
            ui.add_space(8.0);
            kv_row(ui, tr("Total Revisions"), &rev_count, palette.text, true, palette);
        });
    });

    action
}

fn show_server_locks_tab(ui: &mut Ui, engine: &LoreEngine, state: &mut PanelsState, palette: &LorePalette) -> Option<PanelAction> {
    let mut action = None;

    ui.columns(2, |cols| {
        // Left Column: Local Server + Binary File Locks
        Frame::new()
            .fill(palette.card_bg)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(20))
            .show(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                let srv = &engine.local_server_status;
                centered_row(ui, 24.0, |ui| {
                    ui.label(RichText::new(tr("Local Server")).size(14.0).strong().color(palette.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (lbl, fg, bg) = if srv.running {
                            (tr("Running"), palette.add_fg, palette.add_bg)
                        } else {
                            (tr("Offline"), palette.text_muted, palette.input_bg)
                        };
                        badge_pill(ui, lbl, fg, bg, Some(palette.border));
                    });
                });

                ui.add_space(12.0);
                ui.label(RichText::new(tr("Local loreserver Data Directory")).size(11.5).color(palette.text_muted));
                ui.add_space(6.0);
                let has_bin = engine.env_status.loreserver_path.is_some();
                centered_row(ui, 32.0, |ui| {
                    Frame::new()
                        .fill(palette.input_bg)
                        .stroke(Stroke::new(1.0, palette.border))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut state.server_data_dir)
                                    .frame(Frame::NONE)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width((ui.available_width() - 122.0).max(140.0)),
                            );
                        });
                    if !srv.running {
                        if primary_button(ui, tr("Start Server"), Some(108.0), 32.0, has_bin, palette).clicked() {
                            action = Some(PanelAction::StartLocalServer(PathBuf::from(state.server_data_dir.trim())));
                        }
                    } else if danger_button(ui, tr("Stop Server"), Some(108.0), 32.0, true, palette).clicked() {
                        action = Some(PanelAction::StopLocalServer);
                    }
                });
                if !has_bin && !srv.running {
                    ui.add_space(6.0);
                    ui.label(RichText::new(tr("loreserver.exe not detected in PATH.")).size(11.0).color(palette.text_muted));
                }

                ui.add_space(20.0);
                ui.label(RichText::new(tr("Binary File Locks")).size(13.5).strong().color(palette.text));
                ui.add_space(8.0);
                if !engine.head.remote_available && !srv.running {
                    Frame::new()
                        .fill(palette.input_bg)
                        .stroke(Stroke::new(1.0, palette.divider))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(tr("Requires a connected remote or running local server.")).size(12.0).color(palette.text_muted));
                        });
                } else {
                    centered_row(ui, 30.0, |ui| {
                        Frame::new()
                            .fill(palette.input_bg)
                            .stroke(Stroke::new(1.0, palette.border))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(Margin::symmetric(10, 5))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.lock_path_input)
                                        .frame(Frame::NONE)
                                        .hint_text(tr("Asset path to lock (e.g. Content/Hero.uasset)"))
                                        .desired_width((ui.available_width() - 148.0).max(120.0)),
                                );
                            });
                        if primary_button(ui, tr("Lock"), Some(62.0), 29.0, true, palette).clicked() && !state.lock_path_input.trim().is_empty() {
                            action = Some(PanelAction::AcquireLock(state.lock_path_input.trim().to_owned()));
                        }
                        if secondary_button(ui, tr("Unlock"), Some(66.0), 29.0, true, palette).clicked() && !state.lock_path_input.trim().is_empty() {
                            action = Some(PanelAction::ReleaseLock(state.lock_path_input.trim().to_owned()));
                        }
                    });
                    ui.add_space(8.0);
                    if engine.locks.is_empty() {
                        Frame::new()
                            .fill(palette.input_bg)
                            .stroke(Stroke::new(1.0, palette.divider))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(RichText::new(tr("No active locks.")).size(12.0).color(palette.text_muted));
                            });
                    } else {
                        for lock in &engine.locks {
                            Frame::new()
                                .fill(palette.input_bg)
                                .stroke(Stroke::new(1.0, palette.divider))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    centered_row(ui, 26.0, |ui| {
                                        ui_icon(ui, Icon::Lock, 13.0, palette.accent_text);
                                        ui.label(RichText::new(&lock.path).size(12.0).monospace().color(palette.text));
                                        ui.label(RichText::new(&lock.owner).size(11.0).color(palette.text_muted));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if compact_button(ui, tr("Release"), Some(60.0), palette).clicked() {
                                                action = Some(PanelAction::ReleaseLock(lock.path.clone()));
                                            }
                                        });
                                    });
                                });
                            ui.add_space(6.0);
                        }
                    }
                }
            });

        // Right Column: Sub-Repo Links & Local Layers + Shared Store Workspaces
        Frame::new()
            .fill(palette.card_bg)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(20))
            .show(&mut cols[1], |ui| {
                ui.set_width(ui.available_width());
                centered_row(ui, 28.0, |ui| {
                    ui.label(RichText::new(tr("Sub-Repo Links & Local Layers")).size(14.0).strong().color(palette.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if secondary_button(ui, tr("Refresh"), Some(68.0), 26.0, true, palette).clicked() {
                            action = Some(PanelAction::RefreshLocksAndLinks);
                        }
                    });
                });
                ui.add_space(10.0);

                if engine.links.is_empty() && engine.layers.is_empty() {
                    Frame::new()
                        .fill(palette.input_bg)
                        .stroke(Stroke::new(1.0, palette.divider))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(tr("No sub-repo links or overlay layers configured.")).size(12.0).color(palette.text_muted));
                        });
                } else {
                    for l in &engine.links {
                        kv_row(ui, &l.mount_path, &format!("{} @ {}", l.target, l.pinned_revision), palette.text_sec, true, palette);
                        ui.add_space(6.0);
                    }
                    for l in &engine.layers {
                        kv_row(ui, &l.mount_path, &l.target, palette.accent_text, true, palette);
                        ui.add_space(6.0);
                    }
                }

                ui.add_space(20.0);
                ui.label(RichText::new(tr("Shared Store Workspaces")).size(13.5).strong().color(palette.text));
                ui.add_space(8.0);

                let topo = &engine.topology;
                if topo.instances.is_empty() {
                    let repo_name = engine.repo_name().unwrap_or_else(|| "repository".to_owned());
                    let mode_tag = if topo.shared_store_path.is_some() { tr("Shared") } else { tr("Standalone") };
                    let branch = if engine.head.branch_name.is_empty() { "main" } else { engine.head.branch_name.as_str() };
                    Frame::new()
                        .fill(palette.input_bg)
                        .stroke(Stroke::new(1.0, palette.divider))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            centered_row(ui, 22.0, |ui| {
                                ui_icon(ui, Icon::Folder, 14.0, palette.accent_text);
                                ui.label(RichText::new(format!("{repo_name} ({mode_tag})")).size(12.0).monospace().color(palette.text));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(RichText::new(branch).size(11.5).monospace().color(palette.text_muted));
                                });
                            });
                        });
                } else {
                    for inst in &topo.instances {
                        let label = if inst.is_current {
                            let name = engine.repo_name().unwrap_or_else(|| inst.path.clone());
                            let suffix = if topo.shared_store_path.is_some() { tr("Shared") } else { tr("Standalone") };
                            format!("{name} ({suffix})")
                        } else {
                            inst.path.clone()
                        };
                        Frame::new()
                            .fill(palette.input_bg)
                            .stroke(Stroke::new(1.0, if inst.is_current { palette.selected_border } else { palette.divider }))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                centered_row(ui, 22.0, |ui| {
                                    ui_icon(ui, Icon::Folder, 14.0, palette.accent_text);
                                    ui.label(RichText::new(label).size(12.0).monospace().color(palette.text));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(RichText::new(&inst.branch).size(11.5).monospace().color(palette.text_muted));
                                    });
                                });
                            });
                        ui.add_space(6.0);
                    }
                }
            });
    });

    action
}

fn pill_toggle_switch(ui: &mut Ui, on: &mut bool, palette: &LorePalette) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    let p = ui.painter();
    let track = if *on { palette.accent } else { palette.border };
    p.rect_filled(r, CornerRadius::same(11), track);
    let kx = if *on { r.max.x - 11.0 } else { r.min.x + 11.0 };
    p.circle_filled(Pos2::new(kx, r.center().y), 8.5, Color32::WHITE);
    resp.clicked()
}

fn settings_row(ui: &mut Ui, title: &str, desc: &str, divider_above: bool, palette: &LorePalette, right_ui: impl FnOnce(&mut Ui)) {
    if divider_above {
        let (dr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(dr, 0.0, palette.divider);
        ui.add_space(12.0);
    }
    centered_row(ui, 38.0, |ui| {
        ui.vertical(|ui| {
            ui.set_max_width((ui.available_width() - 260.0).max(240.0));
            ui.label(RichText::new(title).size(13.0).strong().color(palette.text));
            ui.add_space(2.0);
            ui.label(RichText::new(desc).size(11.5).color(palette.text_muted));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            right_ui(ui);
        });
    });
    ui.add_space(12.0);
}

fn settings_nav_item(ui: &mut Ui, sec: SettingsSection, active: bool, palette: &LorePalette) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
    let p = ui.painter();
    if active {
        p.rect_filled(r, CornerRadius::same(7), palette.selected_bg);
        p.rect_stroke(r, CornerRadius::same(7), Stroke::new(1.0, palette.selected_border), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(r, CornerRadius::same(7), palette.hover_bg);
    }
    p.text(
        Pos2::new(r.min.x + 12.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        sec.label(),
        egui::FontId::proportional(12.5),
        if active { palette.accent_text } else { palette.text_sec },
    );
    resp.clicked()
}

/// Renders the clean 5-section Settings Workbench (`V3-P04`) with consolidated `AI & MCP`.
pub fn show_settings_workbench(
    ui: &mut Ui,
    state: &mut PanelsState,
    config: &mut LoreCraftConfig,
    engine: &LoreEngine,
    active_mode: ModeChoice,
    active_contrast: ContrastChoice,
    palette: &LorePalette,
) -> Option<PanelAction> {
    let mut action = None;

    egui::Panel::left("settings_nav_rail")
        .exact_size(240.0)
        .frame(Frame::new().fill(palette.sidebar_bg).stroke(Stroke::new(1.0, palette.border)).inner_margin(Margin::symmetric(16, 20)))
        .show(ui, |ui| {
            ui.label(RichText::new(tr("Settings")).size(17.0).strong().color(palette.text));
            ui.add_space(16.0);

            for sec in [
                SettingsSection::Appearance,
                SettingsSection::LoreEngine,
                SettingsSection::DiffPreview,
                SettingsSection::AiMcp,
                SettingsSection::About,
            ] {
                if settings_nav_item(ui, sec, state.settings_section == sec, palette) {
                    state.settings_section = sec;
                }
                ui.add_space(3.0);
            }

            ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                let w = ui.available_width();
                if secondary_button(ui, tr("← Back"), Some(w), 32.0, true, palette).clicked() {
                    action = Some(PanelAction::BackToWorkbench);
                }
            });
        });

    egui::CentralPanel::default().frame(Frame::new().fill(palette.canvas_bg)).show(ui, |ui| {
        egui::ScrollArea::vertical().id_salt("p04_settings_body").auto_shrink([false, false]).show(ui, |ui| {
            Frame::new().inner_margin(Margin::symmetric(48, 32)).show(ui, |ui| {
                ui.set_max_width(780.0);
                ui.label(RichText::new(state.settings_section.label()).size(21.0).strong().color(palette.text));
                ui.add_space(4.0);
                ui.label(RichText::new(state.settings_section.subtitle()).size(12.5).color(palette.text_sec));
                ui.add_space(20.0);

                match state.settings_section {
                    SettingsSection::Appearance => {
                        sheet_card(ui, tr("Theme & Language"), None, palette, |ui| {
                            settings_row(ui, tr("Color Mode"), tr("Choose Light, Dark, or follow system appearance."), false, palette, |ui| {
                                let (seg_r, _) = ui.allocate_exact_size(Vec2::new(222.0, 30.0), Sense::hover());
                                let p = ui.painter();
                                p.rect_filled(seg_r, CornerRadius::same(7), palette.sidebar_bg);
                                p.rect_stroke(seg_r, CornerRadius::same(7), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
                                let modes = [(ModeChoice::System, tr("System")), (ModeChoice::Light, tr("Light")), (ModeChoice::Dark, tr("Dark"))];
                                let sw = (seg_r.width() - 6.0) / 3.0;
                                for (i, (m, lbl)) in modes.iter().enumerate() {
                                    let r = Rect::from_min_size(Pos2::new(seg_r.min.x + 3.0 + i as f32 * sw, seg_r.min.y + 3.0), Vec2::new(sw, 24.0));
                                    let resp = ui.interact(r, ui.scope_id().with(("set_mode", i)), Sense::click());
                                    let sel = active_mode == *m;
                                    if sel {
                                        p.rect_filled(r, CornerRadius::same(5), palette.card_bg);
                                        p.rect_stroke(r, CornerRadius::same(5), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
                                    }
                                    p.text(
                                        r.center(),
                                        egui::Align2::CENTER_CENTER,
                                        *lbl,
                                        egui::FontId::proportional(11.5),
                                        if sel { palette.text } else { palette.text_sec },
                                    );
                                    if resp.clicked() {
                                        action = Some(PanelAction::SetMode(*m));
                                    }
                                }
                            });

                            settings_row(ui, tr("Language"), tr("Switch interface language immediately."), true, palette, |ui| {
                                let active_lang = crate::i18n::language_pref();
                                let (seg_r, _) = ui.allocate_exact_size(Vec2::new(240.0, 30.0), Sense::hover());
                                let p = ui.painter();
                                p.rect_filled(seg_r, CornerRadius::same(7), palette.sidebar_bg);
                                p.rect_stroke(seg_r, CornerRadius::same(7), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
                                let langs = [(LanguagePref::System, tr("System")), (LanguagePref::En, "English"), (LanguagePref::Zh, "简体中文")];
                                let sw = (seg_r.width() - 6.0) / 3.0;
                                for (i, (pref, lbl)) in langs.iter().enumerate() {
                                    let r = Rect::from_min_size(Pos2::new(seg_r.min.x + 3.0 + i as f32 * sw, seg_r.min.y + 3.0), Vec2::new(sw, 24.0));
                                    let resp = ui.interact(r, ui.scope_id().with(("set_lang", i)), Sense::click());
                                    let sel = active_lang == *pref;
                                    if sel {
                                        p.rect_filled(r, CornerRadius::same(5), palette.card_bg);
                                        p.rect_stroke(r, CornerRadius::same(5), Stroke::new(1.0, palette.border), egui::StrokeKind::Inside);
                                    }
                                    p.text(
                                        r.center(),
                                        egui::Align2::CENTER_CENTER,
                                        *lbl,
                                        egui::FontId::proportional(11.5),
                                        if sel { palette.text } else { palette.text_sec },
                                    );
                                    if resp.clicked() {
                                        action = Some(PanelAction::SetLanguage(*pref));
                                    }
                                }
                            });

                            settings_row(ui, tr("High Contrast"), tr("Increase border and text contrast for accessibility."), true, palette, |ui| {
                                let mut hc = active_contrast == ContrastChoice::High;
                                if pill_toggle_switch(ui, &mut hc, palette) {
                                    action = Some(PanelAction::SetContrast(if hc { ContrastChoice::High } else { ContrastChoice::Standard }));
                                }
                            });

                            settings_row(
                                ui,
                                tr("ArtCraft Suite Theme"),
                                tr("Synced with TextCraft and FigCraft via craft-theme-store."),
                                true,
                                palette,
                                |ui| {
                                    let suite_lbl = if palette.is_dark { "ArtCraft Graphite Dark" } else { "ArtCraft Studio Light" };
                                    ui.label(RichText::new(suite_lbl).size(12.0).monospace().color(palette.text_sec));
                                },
                            );
                        });
                    }
                    SettingsSection::LoreEngine => {
                        sheet_card(ui, tr("Lore CLI & Identity"), None, palette, |ui| {
                            let lore_desc = match (&engine.env_status.lore_path, &engine.env_status.lore_version) {
                                (Some(p), Some(v)) => format!("{} ({})", p.display(), v.split('+').next().unwrap_or(v).trim()),
                                _ => tr("Not detected in PATH — set executable path below.").to_owned(),
                            };
                            settings_row(ui, tr("Lore CLI"), &lore_desc, false, palette, |ui| {
                                if secondary_button(ui, tr("Re-probe CLI"), Some(96.0), 28.0, true, palette).clicked() {
                                    action = Some(PanelAction::ReprobeEnvironment);
                                }
                            });

                            settings_row(
                                ui,
                                tr("Working Tree Watcher"),
                                tr("Automatically notify Lore when files change on disk."),
                                true,
                                palette,
                                |ui| {
                                    if pill_toggle_switch(ui, &mut config.auto_watch_dirty, palette) {
                                        action = Some(PanelAction::SaveSettings);
                                    }
                                },
                            );

                            let (dr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                            ui.painter().rect_filled(dr, 0.0, palette.divider);
                            ui.add_space(12.0);

                            ui.label(RichText::new(tr("Default Author Identity")).size(12.0).strong().color(palette.text));
                            ui.label(RichText::new(tr("Used as the default identity for new commits.")).size(11.0).color(palette.text_muted));
                            ui.add_space(4.0);
                            Frame::new()
                                .fill(palette.input_bg)
                                .stroke(Stroke::new(1.0, palette.border))
                                .corner_radius(CornerRadius::same(7))
                                .inner_margin(Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut config.default_identity)
                                            .frame(Frame::NONE)
                                            .font(egui::TextStyle::Monospace)
                                            .desired_width(f32::INFINITY),
                                    );
                                });

                            ui.add_space(12.0);
                            ui.label(RichText::new(tr("Lore Executable Path")).size(12.0).strong().color(palette.text));
                            ui.label(RichText::new(tr("Leave blank to auto-detect `lore` from PATH.")).size(11.0).color(palette.text_muted));
                            ui.add_space(4.0);
                            Frame::new()
                                .fill(palette.input_bg)
                                .stroke(Stroke::new(1.0, palette.border))
                                .corner_radius(CornerRadius::same(7))
                                .inner_margin(Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut config.lore_binary_path)
                                            .frame(Frame::NONE)
                                            .font(egui::TextStyle::Monospace)
                                            .desired_width(f32::INFINITY),
                                    );
                                });

                            ui.add_space(14.0);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if primary_button(ui, tr("Save Changes"), Some(116.0), 32.0, true, palette).clicked() {
                                    action = Some(PanelAction::SaveSettings);
                                }
                            });
                        });
                    }
                    SettingsSection::DiffPreview => {
                        sheet_card(ui, tr("Diff & Preview Defaults"), None, palette, |ui| {
                            settings_row(
                                ui,
                                tr("Side-by-Side Text Diff by Default"),
                                tr("Show baseline and working tree side-by-side instead of unified."),
                                false,
                                palette,
                                |ui| {
                                    if pill_toggle_switch(ui, &mut config.split_text_diff, palette) {
                                        action = Some(PanelAction::SaveSettings);
                                    }
                                },
                            );
                            settings_row(
                                ui,
                                tr("Group Changed Files by Directory"),
                                tr("Collapse bulk datasets into directory groups with thumbnail walls."),
                                true,
                                palette,
                                |ui| {
                                    if pill_toggle_switch(ui, &mut config.group_by_folder, palette) {
                                        action = Some(PanelAction::SaveSettings);
                                    }
                                },
                            );
                        });

                        ui.add_space(16.0);
                        sheet_card(ui, tr("Keyboard Shortcuts"), None, palette, |ui| {
                            egui::Grid::new("shortcuts_grid").num_columns(2).spacing(Vec2::new(32.0, 8.0)).show(ui, |ui| {
                                for (keys, desc) in [
                                    ("Ctrl + K", tr("Command Palette")),
                                    ("Ctrl + B", tr("Switch / Create Branch")),
                                    ("Ctrl + N", tr("New Repository")),
                                    ("Ctrl + O", tr("Open Folder")),
                                    ("Ctrl + R", tr("Rescan Working Tree")),
                                    ("Ctrl + Shift + T", tr("Toggle Light / Dark Theme")),
                                    ("Ctrl + ,", tr("Settings")),
                                ] {
                                    ui.label(RichText::new(keys).size(12.0).monospace().strong().color(palette.accent_text));
                                    ui.label(RichText::new(desc).size(12.0).color(palette.text));
                                    ui.end_row();
                                }
                            });
                        });
                    }
                    SettingsSection::AiMcp => {
                        let read_root = engine.repo_dir.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "<open-a-repository>".to_owned());

                        // Card 1: Allowed Roots (`V3-P04`)
                        sheet_card(ui, tr("Allowed Roots"), None, palette, |ui| {
                            centered_row(ui, 24.0, |ui| {
                                ui.allocate_ui_with_layout(Vec2::new(88.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    ui.set_min_width(88.0);
                                    ui.label(RichText::new(tr("Read root")).size(12.0).color(palette.text_muted));
                                });
                                ui.label(RichText::new(&read_root).size(12.0).monospace().color(palette.text));
                            });
                            ui.add_space(8.0);
                            centered_row(ui, 30.0, |ui| {
                                ui.allocate_ui_with_layout(Vec2::new(88.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    ui.set_min_width(88.0);
                                    ui.label(RichText::new(tr("Write root")).size(12.0).color(palette.text_muted));
                                });
                                Frame::new()
                                    .fill(palette.input_bg)
                                    .stroke(Stroke::new(1.0, palette.border))
                                    .corner_radius(CornerRadius::same(7))
                                    .inner_margin(Margin::symmetric(10, 5))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut state.mcp_write_sandbox)
                                                .frame(Frame::NONE)
                                                .font(egui::TextStyle::Monospace)
                                                .desired_width(f32::INFINITY),
                                        );
                                    });
                            });
                        });

                        ui.add_space(16.0);

                        // Card 2: Registered MCP Tools (`V3-P04`)
                        Frame::new()
                            .fill(palette.card_bg)
                            .stroke(Stroke::new(1.0, palette.border))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(20, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let tools = [
                                    ("lore_status", "Working-tree changes & head", false),
                                    ("lore_history", "Commit history & metadata", false),
                                    ("lore_revision_info", "Per-revision file deltas", false),
                                    ("lore_branches", "Local branches & active head", false),
                                    ("lore_storage_stats", "Local store size & stats", false),
                                    ("lore_verify", "BLAKE3 store verification", false),
                                    ("lore_create_repo", "Create repo in write root", true),
                                    ("lore_commit", "Commit staged files in write root", true),
                                ];
                                for (i, (name, desc, is_write)) in tools.into_iter().enumerate() {
                                    if i > 0 {
                                        let (dr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                                        ui.painter().rect_filled(dr, 0.0, palette.divider);
                                    }
                                    Frame::new().inner_margin(Margin::symmetric(0, 8)).show(ui, |ui| {
                                        centered_row(ui, 24.0, |ui| {
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(176.0, 20.0),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.set_min_width(176.0);
                                                    ui.label(RichText::new(name).size(12.0).strong().monospace().color(palette.accent_text));
                                                },
                                            );
                                            ui.label(RichText::new(tr(desc)).size(12.0).color(palette.text_sec));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if is_write {
                                                    badge_pill(ui, tr("Write"), palette.mod_fg, palette.mod_bg, None);
                                                } else {
                                                    badge_pill(ui, tr("Read"), palette.add_fg, palette.add_bg, None);
                                                }
                                            });
                                        });
                                    });
                                }
                            });

                        ui.add_space(16.0);

                        // Card 3: Launch Command (`V3-P04`)
                        let launch_cmd = format!(
                            "lorecraft-cli mcp --automation-read-root \"{read_root}\" --automation-write-root \"{}\"",
                            state.mcp_write_sandbox.trim()
                        );
                        sheet_card(ui, tr("Launch Command"), None, palette, |ui| {
                            centered_row(ui, 34.0, |ui| {
                                let cmd_w = (ui.available_width() - 96.0).max(240.0);
                                Frame::new()
                                    .fill(palette.input_bg)
                                    .stroke(Stroke::new(1.0, palette.border))
                                    .corner_radius(CornerRadius::same(7))
                                    .inner_margin(Margin::symmetric(12, 7))
                                    .show(ui, |ui| {
                                        ui.set_width(cmd_w);
                                        ui.add(egui::Label::new(RichText::new(&launch_cmd).size(11.5).monospace().color(palette.text)).truncate());
                                    });

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if primary_button(ui, tr("Copy"), Some(78.0), 34.0, true, palette).clicked() {
                                        action = Some(PanelAction::CopyToClipboard(launch_cmd.clone()));
                                    }
                                });
                            });
                        });
                    }
                    SettingsSection::About => {
                        let cli_ver = engine
                            .env_status
                            .lore_version
                            .as_deref()
                            .map(|v| v.split('+').next().unwrap_or(v).trim().to_owned())
                            .unwrap_or_else(|| tr("Not detected").to_owned());
                        sheet_card(ui, tr("About LoreCraft"), None, palette, |ui| {
                            kv_row(ui, tr("Version"), env!("CARGO_PKG_VERSION"), palette.text, true, palette);
                            ui.add_space(8.0);
                            kv_row(ui, tr("Lore CLI"), &cli_ver, palette.text, true, palette);
                            ui.add_space(8.0);
                            kv_row(ui, tr("License"), "MIT / Apache-2.0", palette.text, false, palette);
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new(tr("Open-source pure-Rust desktop visual client for Epic Lore VCS (MIT / Apache-2.0)."))
                                    .size(12.5)
                                    .color(palette.text_sec),
                            );
                        });
                    }
                }
            });
        });
    });

    action
}
