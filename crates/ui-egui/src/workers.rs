//! Non-blocking background job runner with streaming NDJSON progress and Notification Center (`P03`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use chrono::Local;
use egui::{Align2, CornerRadius, Frame, Margin, RichText, Stroke, Vec2};
use lorecraft_backend::{CommitResult, LoreBackend, MaintenanceReport, TransferProgress};
use lorecraft_preview::format_bytes;

use crate::i18n::{tr, tr_fmt};
use crate::icons::Icon;
use crate::palette::LorePalette;
use crate::widgets::{centered_row, compact_button, modal_header};

/// Severity level for Notification Center entries and toasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeLevel {
    Info,
    Success,
    Error,
}

/// Single notification entry persisted in the Notification Center drawer.
#[derive(Clone, Debug)]
pub struct NoticeItem {
    pub timestamp: String,
    pub title: String,
    pub detail: String,
    pub level: NoticeLevel,
}

/// Event streamed from a background Lore worker back to the UI thread.
pub enum WorkerEvent {
    Progress(TransferProgress),
    CommitFinished(Result<CommitResult, String>),
    MaintenanceFinished(Result<MaintenanceReport, String>),
}

/// Manages active background Lore operations (commit, verify, gc) so the UI stays 60–120 FPS.
#[derive(Default)]
pub struct AsyncTaskRunner {
    active_label: Option<String>,
    latest_progress: Option<TransferProgress>,
    rx: Option<Receiver<WorkerEvent>>,
}

impl AsyncTaskRunner {
    /// Returns `true` while a background Lore command is running.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        self.rx.is_some()
    }

    /// Returns the active task label and latest streaming progress, if busy.
    #[must_use]
    pub fn active_progress(&self) -> Option<(&str, Option<&TransferProgress>)> {
        self.active_label.as_deref().map(|lbl| (lbl, self.latest_progress.as_ref()))
    }

    /// Spawns a non-blocking streaming commit on a background thread.
    pub fn spawn_commit(
        &mut self,
        backend: Arc<dyn LoreBackend>,
        repo_dir: PathBuf,
        message: String,
        metadata: BTreeMap<String, String>,
        amend: bool,
        ctx: egui::Context,
    ) {
        let (tx, rx) = mpsc::channel();
        self.active_label = Some(if amend { "Amending latest revision...".to_owned() } else { "Committing staged assets...".to_owned() });
        self.latest_progress = Some(TransferProgress { stage_label: "Preparing FastCDC chunks...".to_owned(), ..TransferProgress::default() });
        self.rx = Some(rx);

        thread::spawn(move || {
            let mut cb = |prog: TransferProgress| {
                let _ = tx.send(WorkerEvent::Progress(prog));
                ctx.request_repaint();
            };
            let res = backend.commit(&repo_dir, &message, &metadata, amend, Some(&mut cb)).map_err(|e| e.to_string());
            let _ = tx.send(WorkerEvent::CommitFinished(res));
            ctx.request_repaint();
        });
    }

    /// Spawns a non-blocking BLAKE3 verify or local GC pass.
    pub fn spawn_maintenance(&mut self, backend: Arc<dyn LoreBackend>, repo_dir: PathBuf, is_verify: bool, ctx: egui::Context) {
        let (tx, rx) = mpsc::channel();
        self.active_label =
            Some(if is_verify { "Running BLAKE3 repository verification...".to_owned() } else { "Running local store GC...".to_owned() });
        self.latest_progress = None;
        self.rx = Some(rx);

        thread::spawn(move || {
            let res = if is_verify { backend.verify(&repo_dir) } else { backend.gc(&repo_dir) }.map_err(|e| e.to_string());
            let _ = tx.send(WorkerEvent::MaintenanceFinished(res));
            ctx.request_repaint();
        });
    }

    /// Polls for streaming progress or completion events without blocking.
    pub fn poll(&mut self) -> Option<WorkerEvent> {
        let rx = self.rx.as_ref()?;
        let mut terminal = None;
        while let Ok(ev) = rx.try_recv() {
            match ev {
                WorkerEvent::Progress(p) => self.latest_progress = Some(p),
                other => {
                    terminal = Some(other);
                    break;
                }
            }
        }
        if terminal.is_some() {
            self.rx = None;
            self.active_label = None;
            self.latest_progress = None;
        }
        terminal
    }
}

/// Notification Center drawer state (`P03`).
#[derive(Default)]
pub struct NotificationCenter {
    pub open: bool,
    pub unread: usize,
    items: Vec<NoticeItem>,
}

impl NotificationCenter {
    /// Pushes a new notification entry (retaining the latest 40 items).
    pub fn push(&mut self, level: NoticeLevel, title: impl Into<String>, detail: impl Into<String>) {
        let timestamp = Local::now().format("%H:%M:%S").to_string();
        self.items.insert(0, NoticeItem { timestamp, title: title.into(), detail: detail.into(), level });
        self.items.truncate(40);
        if !self.open {
            self.unread = self.unread.saturating_add(1);
        }
    }

    /// Renders the floating streaming NDJSON progress Toast in the bottom-right corner (`P03`).
    pub fn show_progress_toast(ctx: &egui::Context, runner: &AsyncTaskRunner, palette: &LorePalette) {
        let Some((title, maybe_prog)) = runner.active_progress() else {
            return;
        };
        egui::Area::new(egui::Id::NULL.with("lorecraft_progress_toast")).anchor(Align2::RIGHT_BOTTOM, Vec2::new(-16.0, -40.0)).show(ctx, |ui| {
            Frame::new()
                .fill(palette.card_bg)
                .stroke(Stroke::new(1.0, palette.accent_border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(300.0);
                    centered_row(ui, 20.0, |ui| {
                        ui.spinner();
                        ui.label(RichText::new(title).size(12.5).strong().color(palette.text));
                    });
                    if let Some(prog) = maybe_prog {
                        ui.add_space(4.0);
                        let frac = if prog.bytes_total > 0 {
                            (prog.bytes_transferred as f32 / prog.bytes_total as f32).clamp(0.0, 1.0)
                        } else if prog.files_total > 0 {
                            (prog.files_done as f32 / prog.files_total as f32).clamp(0.0, 1.0)
                        } else {
                            0.25
                        };
                        ui.add(egui::ProgressBar::new(frac).fill(palette.accent).desired_height(6.0));
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new(format!(
                                "{} · {}/{} files · {} / {}",
                                prog.stage_label,
                                prog.files_done,
                                prog.files_total,
                                format_bytes(prog.bytes_transferred),
                                format_bytes(prog.bytes_total)
                            ))
                            .size(11.0)
                            .monospace()
                            .color(palette.text_sec),
                        );
                    }
                });
        });
    }

    /// Renders the toggleable Notification Center drawer (`P03`).
    pub fn show_drawer(&mut self, ctx: &egui::Context, palette: &LorePalette) {
        if !self.open {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.open = false;
            return;
        }
        self.unread = 0;
        let mut keep_open = true;
        egui::Window::new(tr("Activity"))
            .id(egui::Id::NULL.with("lorecraft_activity_drawer"))
            .order(egui::Order::Foreground)
            .fade_in(false)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .fixed_size(Vec2::new(380.0, 360.0))
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-14.0, -34.0))
            .frame(
                Frame::new()
                    .fill(palette.card_bg)
                    .stroke(Stroke::new(1.0, palette.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(0))
                    .shadow(egui::epaint::Shadow { offset: [0, 10], blur: 24, spread: 0, color: egui::Color32::from_black_alpha(72) }),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if modal_header(ui, Some(Icon::Clock), tr("Activity"), None, palette) {
                    keep_open = false;
                }
                Frame::new().inner_margin(Margin::same(12)).show(ui, |ui| {
                    let count_str = self.items.len().to_string();
                    centered_row(ui, 26.0, |ui| {
                        ui.label(RichText::new(tr_fmt("{count} events", &[("count", &count_str)])).size(11.5).color(palette.text_muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if compact_button(ui, tr("Clear All"), Some(68.0), palette).clicked() {
                                self.items.clear();
                            }
                        });
                    });
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical().max_height(264.0).show(ui, |ui| {
                        if self.items.is_empty() {
                            ui.add_space(28.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new(tr("No recent activity")).size(12.5).color(palette.text_muted));
                            });
                            return;
                        }
                        for item in &self.items {
                            let col = match item.level {
                                NoticeLevel::Info => palette.accent_text,
                                NoticeLevel::Success => palette.add_fg,
                                NoticeLevel::Error => palette.del_fg,
                            };
                            Frame::new()
                                .fill(palette.sidebar_bg)
                                .stroke(Stroke::new(1.0, palette.divider))
                                .corner_radius(CornerRadius::same(7))
                                .inner_margin(Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    centered_row(ui, 18.0, |ui| {
                                        ui.label(RichText::new(&item.title).size(12.0).strong().color(col));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(RichText::new(&item.timestamp).size(10.5).monospace().color(palette.text_muted));
                                        });
                                    });
                                    if !item.detail.is_empty() {
                                        ui.label(RichText::new(&item.detail).size(11.5).color(palette.text_sec));
                                    }
                                });
                            ui.add_space(5.0);
                        }
                    });
                });
            });
        if !keep_open {
            self.open = false;
        }
    }
}
