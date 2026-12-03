//! LoreCraft in-app updater adapter built on `craft-updater` and `craft-shell-ui::updater_ui`.
//!
//! Provides multi-threaded resumable HTTPS downloads, Pause/Resume/Cancel, optional HTTPS mirror
//! acceleration with automatic GitHub fallback, SHA-256 verification, and crash-safe transactional
//! Windows Portable ZIP / MSI self-updates with automatic rollback.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command as OsCommand;
use std::sync::Arc;

use craft_shell_ui::{
    ButtonTone, UpdateActionButton, UpdateBannerModel, UpdateBannerTone, UpdatePrefsDraft, UpdateProgressBar, UpdateSettingsCopy,
    UpdateSettingsOutcome, UpdateSettingsState, UpdateUiAction, show_update_settings_section, show_update_toast,
};
use craft_updater::{
    App, DownloadPhase, InstallKind, NotifyUi, Paths, UpdatePrefs, UpdaterEngine, UpdaterEvent, UpdaterSnapshot, detect_current_install,
    display_release_version, format_bytes, format_eta, update_log_path,
};
use egui::{Context, Ui};

use crate::i18n::{tr, tr_fmt};
use crate::palette::LorePalette;
use crate::workers::{NoticeLevel, NotificationCenter};

const RELEASES_PAGE_URL: &str = "https://github.com/tzhaos/lorecraft/releases";

/// Canonical `craft-update` application descriptor for LoreCraft.
pub const LORECRAFT_APP: App = App {
    id: "lorecraft",
    name: "LoreCraft",
    tagline: "Pure-Rust visual desktop client for Epic Lore VCS",
    repo: "tzhaos/lorecraft",
    former_ids: &[],
    former_names: &[],
    icon_png: Some(crate::app_icon::APP_ICON_PNG_256),
    accent: Some([0x2B, 0x45, 0x8F]),
    developer: "tzhaos",
    bundle_id_override: Some("io.github.tzhaos.lorecraft"),
};

/// Executes the detached post-exit self-update helper mode if invoked with `--finish-update-v2`.
pub fn try_finish_self_update(args: &[OsString]) -> Option<Result<(), String>> {
    craft_updater::try_finish_self_update(&LORECRAFT_APP, args)
}

#[derive(Clone, Debug)]
enum StartupNotice {
    Installed(String),
    Failed { reason: String, log_path: PathBuf },
}

/// High-level LoreCraft updater controller bridging [`UpdaterEngine`] with ArtCraft v5 UI widgets.
pub struct LoreUpdater {
    engine: UpdaterEngine,
    install_kind: Option<InstallKind>,
    startup_notice: Option<StartupNotice>,
    toast_dismissed: bool,
    last_release_url: Option<String>,
}

impl LoreUpdater {
    /// Creates a new LoreCraft updater controller.
    #[must_use]
    pub fn new(prefs: UpdatePrefs, disable_auto_check: bool) -> Self {
        let mut engine = UpdaterEngine::new(LORECRAFT_APP, env!("CARGO_PKG_VERSION"), disable_auto_check);
        engine.set_prefs(prefs);
        let install_kind = detect_current_install(&LORECRAFT_APP).map(|t| t.kind);
        Self { engine, install_kind, startup_notice: None, toast_dismissed: false, last_release_url: None }
    }

    /// Applies updated user preferences (thread count, prerelease channel, HTTPS mirror).
    pub fn set_prefs(&mut self, prefs: UpdatePrefs) {
        self.engine.set_prefs(prefs);
    }

    /// Returns `true` while an update check or download is actively running.
    #[must_use]
    pub fn is_active(&self) -> bool {
        matches!(self.engine.snapshot(), UpdaterSnapshot::Checking { .. } | UpdaterSnapshot::Downloading { .. })
    }

    /// Triggers an interactive update check immediately.
    pub fn check_now(&mut self, ctx: &Context) {
        self.startup_notice = None;
        self.toast_dismissed = false;
        self.engine.check_now_interactive(make_notify(ctx));
    }

    /// Polls background workers and records milestone events in the activity log.
    pub fn poll(&mut self, ctx: &Context, notifications: &mut NotificationCenter) {
        let events = self.engine.poll(make_notify(ctx));
        for ev in events {
            self.ingest_event(ev, notifications);
        }
    }

    /// Spawns any staged post-exit installer helper when LoreCraft exits.
    pub fn on_exit(&mut self) {
        self.engine.on_exit();
    }

    /// Executes an [`UpdateUiAction`] emitted by either the floating toast or Settings -> Updates.
    ///
    /// Returns `true` when the caller should close the application window to finish installing.
    pub fn handle_action(&mut self, ctx: &Context, action: UpdateUiAction) -> bool {
        match action {
            UpdateUiAction::CheckNow => {
                self.check_now(ctx);
                false
            }
            UpdateUiAction::StartDownload | UpdateUiAction::ResumeDownload => {
                self.startup_notice = None;
                self.toast_dismissed = false;
                self.engine.start_download(make_notify(ctx));
                false
            }
            UpdateUiAction::PauseDownload => {
                self.engine.pause_download();
                false
            }
            UpdateUiAction::CancelDownload => {
                self.engine.cancel_download();
                false
            }
            UpdateUiAction::RestartToUpdate => self.engine.is_ready_to_install(),
            UpdateUiAction::OpenReleases => {
                let url = self.last_release_url.as_deref().unwrap_or(RELEASES_PAGE_URL);
                open_url(url);
                false
            }
            UpdateUiAction::OpenLog => {
                if let Some(path) = self.resolve_log_path() {
                    open_path(&path);
                }
                false
            }
            UpdateUiAction::Dismiss => {
                self.toast_dismissed = true;
                self.startup_notice = None;
                false
            }
        }
    }

    /// Renders the floating bottom-right update toast when an actionable update state is active.
    pub fn show_toast(&mut self, ctx: &Context, bottom_inset: f32, palette: &LorePalette) -> Option<UpdateUiAction> {
        if self.toast_dismissed {
            return None;
        }
        let view = self.build_toast_view()?;
        let actions = build_action_buttons(&view.actions);
        let model = UpdateBannerModel {
            tone: view.tone,
            title: &view.headline,
            detail: &view.detail,
            progress: view.progress,
            actions: &actions,
            dismissible: view.dismissible,
        };
        show_update_toast(ctx, "lorecraft_updater_toast", bottom_inset, &model, &palette.suite)
    }

    /// Renders the Settings -> Updates workbench section.
    pub fn show_settings(&mut self, ui: &mut Ui, prefs: &mut UpdatePrefs, palette: &LorePalette) -> UpdateSettingsOutcome {
        let mut draft = UpdatePrefsDraft {
            max_threads: prefs.max_threads.clamp(1, 8) as u8,
            include_prereleases: prefs.include_prereleases,
            mirror_prefix: prefs.mirror_prefix.clone(),
        };

        let view = self.build_settings_view();
        let actions = build_action_buttons(&view.actions);
        let current_ver = format!("v{}", self.engine.current_version());
        let install_badge = install_kind_label(self.install_kind);

        let state = UpdateSettingsState {
            current_version: &current_ver,
            install_kind_badge: install_badge,
            tone: view.tone,
            headline: &view.headline,
            detail: &view.detail,
            progress: view.progress,
            actions: &actions,
        };
        let copy = UpdateSettingsCopy {
            section_title: tr("Software Updates"),
            section_subtitle: tr("Multi-threaded resumable downloads with SHA-256 verification and automatic rollback."),
            threads_label: tr("Download Concurrency"),
            threads_hint: tr("Parallel HTTP Range connections used when downloading release packages."),
            prerelease_label: tr("Include Pre-releases"),
            prerelease_hint: tr("Offer beta and release-candidate builds when checking GitHub Releases."),
            mirror_label: tr("HTTPS Download Mirror (Optional)"),
            mirror_hint: tr("Optional HTTPS proxy prefix for GitHub release assets. Checksums always verify against GitHub."),
            mirror_placeholder: "https://gh-proxy.com/",
            mirror_clear_label: tr("Clear"),
        };

        let outcome = show_update_settings_section(ui, &mut draft, &state, &copy, &palette.suite);
        if outcome.prefs_changed {
            prefs.max_threads = usize::from(draft.max_threads.clamp(1, 8));
            prefs.include_prereleases = draft.include_prereleases;
            prefs.mirror_prefix = draft.mirror_prefix;
            self.engine.set_prefs(prefs.clone());
        }
        outcome
    }

    fn ingest_event(&mut self, ev: UpdaterEvent, notifications: &mut NotificationCenter) {
        match ev {
            UpdaterEvent::StartupInstalled { version } => {
                self.startup_notice = Some(StartupNotice::Installed(version.clone()));
                self.toast_dismissed = false;
                let msg = tr_fmt("LoreCraft has been updated to {version}.", &[("version", &version)]);
                notifications.push(NoticeLevel::Success, tr("Update Complete"), msg);
            }
            UpdaterEvent::StartupFailed { reason, log_path } => {
                self.startup_notice = Some(StartupNotice::Failed { reason: reason.clone(), log_path });
                self.toast_dismissed = false;
                notifications.push(NoticeLevel::Error, tr("Update Rolled Back"), reason);
            }
            UpdaterEvent::UpdateAvailable { release, .. } => {
                self.last_release_url = Some(release.html_url.clone());
                self.toast_dismissed = false;
                let ver = display_release_version(&release);
                let msg = tr_fmt("LoreCraft {version} is available to download.", &[("version", &ver)]);
                notifications.push(NoticeLevel::Info, tr("Update Available"), msg);
            }
            UpdaterEvent::ReadyToInstall { release } => {
                self.last_release_url = Some(release.html_url.clone());
                self.toast_dismissed = false;
                let ver = display_release_version(&release);
                let msg = tr_fmt("LoreCraft {version} is verified and ready to install on restart.", &[("version", &ver)]);
                notifications.push(NoticeLevel::Success, tr("Update Ready"), msg);
            }
            UpdaterEvent::DownloadFailed { release, error } => {
                self.last_release_url = Some(release.html_url.clone());
                self.toast_dismissed = false;
                notifications.push(NoticeLevel::Error, tr("Update Download Failed"), error);
            }
            UpdaterEvent::CheckFailed { error, interactive } => {
                if interactive {
                    self.toast_dismissed = false;
                    notifications.push(NoticeLevel::Error, tr("Update Check Failed"), error);
                }
            }
            UpdaterEvent::RateLimited { interactive } => {
                if interactive {
                    self.toast_dismissed = false;
                    notifications.push(NoticeLevel::Info, tr("GitHub Rate Limited"), tr("Try again in a few minutes."));
                }
            }
            UpdaterEvent::ManualDownloadRequired { release } => {
                self.last_release_url = Some(release.html_url.clone());
                open_url(&release.html_url);
            }
            UpdaterEvent::CheckStarted { .. }
            | UpdaterEvent::Managed { .. }
            | UpdaterEvent::UpToDate { .. }
            | UpdaterEvent::DownloadStarted { .. }
            | UpdaterEvent::DownloadProgress { .. }
            | UpdaterEvent::DownloadPaused { .. }
            | UpdaterEvent::DownloadCancelled { .. } => {}
        }
    }

    fn resolve_log_path(&self) -> Option<PathBuf> {
        if let Some(StartupNotice::Failed { log_path, .. }) = &self.startup_notice {
            return Some(log_path.clone());
        }
        let paths = Paths::for_app(&LORECRAFT_APP).ok()?;
        let log = update_log_path(&paths);
        if log.exists() { Some(log) } else { log.parent().map(Path::to_path_buf) }
    }

    fn build_toast_view(&self) -> Option<RenderedUpdateView> {
        if let Some(notice) = &self.startup_notice {
            return Some(render_startup_notice(notice));
        }
        let snap = self.engine.snapshot();
        match snap {
            UpdaterSnapshot::Idle | UpdaterSnapshot::Checking { .. } | UpdaterSnapshot::UpToDate { .. } | UpdaterSnapshot::Managed { .. } => None,
            UpdaterSnapshot::RateLimited { interactive } if !interactive => None,
            UpdaterSnapshot::Failed { interactive, release: None, .. } if !interactive => None,
            other => Some(render_snapshot_view(&other, true)),
        }
    }

    fn build_settings_view(&self) -> RenderedUpdateView {
        if let Some(notice) = &self.startup_notice {
            return render_startup_notice(notice);
        }
        let snap = self.engine.snapshot();
        render_snapshot_view(&snap, false)
    }
}

struct OwnedAction {
    label: &'static str,
    action: UpdateUiAction,
    tone: ButtonTone,
    enabled: bool,
}

struct RenderedUpdateView {
    tone: UpdateBannerTone,
    headline: String,
    detail: String,
    progress: UpdateProgressBar,
    actions: Vec<OwnedAction>,
    dismissible: bool,
}

fn build_action_buttons(actions: &[OwnedAction]) -> Vec<UpdateActionButton<'static>> {
    actions.iter().map(|a| UpdateActionButton { label: a.label, action: a.action, tone: a.tone, enabled: a.enabled }).collect()
}

fn render_startup_notice(notice: &StartupNotice) -> RenderedUpdateView {
    match notice {
        StartupNotice::Installed(ver) => RenderedUpdateView {
            tone: UpdateBannerTone::Success,
            headline: tr("Update Complete").to_owned(),
            detail: tr_fmt("LoreCraft is now running {version}.", &[("version", ver)]),
            progress: UpdateProgressBar::None,
            actions: vec![OwnedAction {
                label: tr("Check for Updates"),
                action: UpdateUiAction::CheckNow,
                tone: ButtonTone::Secondary,
                enabled: true,
            }],
            dismissible: true,
        },
        StartupNotice::Failed { reason, .. } => RenderedUpdateView {
            tone: UpdateBannerTone::Error,
            headline: tr("Update Rolled Back").to_owned(),
            detail: reason.clone(),
            progress: UpdateProgressBar::None,
            actions: vec![
                OwnedAction { label: tr("Open Log"), action: UpdateUiAction::OpenLog, tone: ButtonTone::Secondary, enabled: true },
                OwnedAction { label: tr("Open Releases"), action: UpdateUiAction::OpenReleases, tone: ButtonTone::Ghost, enabled: true },
            ],
            dismissible: true,
        },
    }
}

fn render_snapshot_view(snap: &UpdaterSnapshot, is_toast: bool) -> RenderedUpdateView {
    match snap {
        UpdaterSnapshot::Idle => RenderedUpdateView {
            tone: UpdateBannerTone::Info,
            headline: tr("Automatic Updates Ready").to_owned(),
            detail: tr("Check GitHub Releases for newer LoreCraft builds.").to_owned(),
            progress: UpdateProgressBar::None,
            actions: vec![
                OwnedAction { label: tr("Check for Updates"), action: UpdateUiAction::CheckNow, tone: ButtonTone::Primary, enabled: true },
                OwnedAction { label: tr("Releases"), action: UpdateUiAction::OpenReleases, tone: ButtonTone::Secondary, enabled: true },
            ],
            dismissible: true,
        },
        UpdaterSnapshot::Checking { .. } => RenderedUpdateView {
            tone: UpdateBannerTone::Progress,
            headline: tr("Checking for Updates...").to_owned(),
            detail: tr("Querying GitHub Releases metadata.").to_owned(),
            progress: UpdateProgressBar::Indeterminate,
            actions: vec![OwnedAction { label: tr("Checking..."), action: UpdateUiAction::CheckNow, tone: ButtonTone::Secondary, enabled: false }],
            dismissible: false,
        },
        UpdaterSnapshot::UpToDate { .. } => RenderedUpdateView {
            tone: UpdateBannerTone::Success,
            headline: tr("You're Up to Date").to_owned(),
            detail: tr("You are running the latest available LoreCraft release.").to_owned(),
            progress: UpdateProgressBar::None,
            actions: vec![
                OwnedAction { label: tr("Check Again"), action: UpdateUiAction::CheckNow, tone: ButtonTone::Secondary, enabled: true },
                OwnedAction { label: tr("Releases"), action: UpdateUiAction::OpenReleases, tone: ButtonTone::Ghost, enabled: true },
            ],
            dismissible: true,
        },
        UpdaterSnapshot::Managed { choice, .. } => RenderedUpdateView {
            tone: UpdateBannerTone::Info,
            headline: tr("Managed by ArtCraft Launcher").to_owned(),
            detail: tr_fmt("Updates are pinned to channel: {channel}.", &[("channel", &format!("{choice:?}"))]),
            progress: UpdateProgressBar::None,
            actions: vec![OwnedAction { label: tr("Releases"), action: UpdateUiAction::OpenReleases, tone: ButtonTone::Secondary, enabled: true }],
            dismissible: true,
        },
        UpdaterSnapshot::Available { release, can_self_update } => {
            let ver = display_release_version(release);
            let mut actions = Vec::new();
            if *can_self_update {
                actions.push(OwnedAction {
                    label: tr("Download Update"),
                    action: UpdateUiAction::StartDownload,
                    tone: ButtonTone::Primary,
                    enabled: true,
                });
            } else {
                actions.push(OwnedAction {
                    label: tr("Open Releases"),
                    action: UpdateUiAction::OpenReleases,
                    tone: ButtonTone::Primary,
                    enabled: true,
                });
            }
            if *can_self_update {
                actions.push(OwnedAction {
                    label: tr("Release Notes"),
                    action: UpdateUiAction::OpenReleases,
                    tone: ButtonTone::Secondary,
                    enabled: true,
                });
            }
            RenderedUpdateView {
                tone: UpdateBannerTone::Info,
                headline: tr_fmt("LoreCraft {version} Available", &[("version", &ver)]),
                detail: if *can_self_update {
                    tr("Download in background with multi-threaded resume and SHA-256 verification.").to_owned()
                } else {
                    tr("Download the installer manually from GitHub Releases.").to_owned()
                },
                progress: UpdateProgressBar::None,
                actions,
                dismissible: true,
            }
        }
        UpdaterSnapshot::Downloading { release, phase } => render_downloading_view(release, *phase),
        UpdaterSnapshot::Paused { release, done, total } => {
            let ver = display_release_version(release);
            let frac = if *total > 0 { (*done as f32 / *total as f32).clamp(0.0, 1.0) } else { 0.0 };
            let detail = format!("{} / {}", format_bytes(*done), format_bytes(*total));
            RenderedUpdateView {
                tone: UpdateBannerTone::Warning,
                headline: tr_fmt("Download Paused · {version}", &[("version", &ver)]),
                detail,
                progress: UpdateProgressBar::Determinate(frac),
                actions: vec![
                    OwnedAction { label: tr("Resume"), action: UpdateUiAction::ResumeDownload, tone: ButtonTone::Primary, enabled: true },
                    OwnedAction { label: tr("Cancel"), action: UpdateUiAction::CancelDownload, tone: ButtonTone::Secondary, enabled: true },
                ],
                dismissible: false,
            }
        }
        UpdaterSnapshot::Ready { release } => {
            let ver = display_release_version(release);
            RenderedUpdateView {
                tone: UpdateBannerTone::Success,
                headline: tr_fmt("LoreCraft {version} Ready to Install", &[("version", &ver)]),
                detail: tr("SHA-256 verified. Restart LoreCraft to swap in the new version safely.").to_owned(),
                progress: UpdateProgressBar::Determinate(1.0),
                actions: vec![OwnedAction {
                    label: tr("Restart to Update"),
                    action: UpdateUiAction::RestartToUpdate,
                    tone: ButtonTone::Primary,
                    enabled: true,
                }],
                dismissible: true,
            }
        }
        UpdaterSnapshot::RateLimited { .. } => RenderedUpdateView {
            tone: UpdateBannerTone::Warning,
            headline: tr("GitHub Rate Limited").to_owned(),
            detail: tr("GitHub API rate limit reached. Try again later or open Releases directly.").to_owned(),
            progress: UpdateProgressBar::None,
            actions: vec![
                OwnedAction { label: tr("Open Releases"), action: UpdateUiAction::OpenReleases, tone: ButtonTone::Secondary, enabled: true },
                OwnedAction { label: tr("Retry"), action: UpdateUiAction::CheckNow, tone: ButtonTone::Ghost, enabled: true },
            ],
            dismissible: true,
        },
        UpdaterSnapshot::Failed { error, can_retry_download, .. } => {
            let primary_act = if *can_retry_download {
                OwnedAction { label: tr("Retry Download"), action: UpdateUiAction::StartDownload, tone: ButtonTone::Primary, enabled: true }
            } else {
                OwnedAction { label: tr("Retry Check"), action: UpdateUiAction::CheckNow, tone: ButtonTone::Primary, enabled: true }
            };
            let mut actions = vec![primary_act];
            if !is_toast {
                actions.push(OwnedAction { label: tr("Open Log"), action: UpdateUiAction::OpenLog, tone: ButtonTone::Secondary, enabled: true });
            }
            actions.push(OwnedAction { label: tr("Releases"), action: UpdateUiAction::OpenReleases, tone: ButtonTone::Ghost, enabled: true });
            RenderedUpdateView {
                tone: UpdateBannerTone::Error,
                headline: tr("Update Failed").to_owned(),
                detail: error.clone(),
                progress: UpdateProgressBar::None,
                actions,
                dismissible: true,
            }
        }
    }
}

fn render_downloading_view(release: &craft_updater::Release, phase: DownloadPhase) -> RenderedUpdateView {
    let ver = display_release_version(release);
    match phase {
        DownloadPhase::Probing => RenderedUpdateView {
            tone: UpdateBannerTone::Progress,
            headline: tr_fmt("Preparing {version}...", &[("version", &ver)]),
            detail: tr("Resolving download server and SHA-256 checksums.").to_owned(),
            progress: UpdateProgressBar::Indeterminate,
            actions: vec![OwnedAction { label: tr("Cancel"), action: UpdateUiAction::CancelDownload, tone: ButtonTone::Secondary, enabled: true }],
            dismissible: false,
        },
        DownloadPhase::Downloading { done, total, speed_bps, eta_secs, threads } => {
            let (progress, size_txt) = if total > 0 {
                let frac = (done as f32 / total as f32).clamp(0.0, 1.0);
                (UpdateProgressBar::Determinate(frac), format!("{} / {}", format_bytes(done), format_bytes(total)))
            } else {
                (UpdateProgressBar::Indeterminate, format_bytes(done))
            };
            let mut parts = vec![size_txt];
            if speed_bps > 0 {
                parts.push(format!("{}/s", format_bytes(speed_bps)));
            }
            if let Some(eta) = eta_secs {
                parts.push(format_eta(eta));
            }
            if threads > 1 {
                parts.push(format!("{threads}T"));
            }
            RenderedUpdateView {
                tone: UpdateBannerTone::Progress,
                headline: tr_fmt("Downloading LoreCraft {version}", &[("version", &ver)]),
                detail: parts.join(" · "),
                progress,
                actions: vec![
                    OwnedAction { label: tr("Pause"), action: UpdateUiAction::PauseDownload, tone: ButtonTone::Secondary, enabled: true },
                    OwnedAction { label: tr("Cancel"), action: UpdateUiAction::CancelDownload, tone: ButtonTone::Ghost, enabled: true },
                ],
                dismissible: false,
            }
        }
        DownloadPhase::Reconnecting { done, total } => {
            let progress = if total > 0 {
                UpdateProgressBar::Determinate((done as f32 / total as f32).clamp(0.0, 1.0))
            } else {
                UpdateProgressBar::Indeterminate
            };
            RenderedUpdateView {
                tone: UpdateBannerTone::Warning,
                headline: tr_fmt("Reconnecting · {version}", &[("version", &ver)]),
                detail: format!("{} / {}", format_bytes(done), format_bytes(total)),
                progress,
                actions: vec![
                    OwnedAction { label: tr("Pause"), action: UpdateUiAction::PauseDownload, tone: ButtonTone::Secondary, enabled: true },
                    OwnedAction { label: tr("Cancel"), action: UpdateUiAction::CancelDownload, tone: ButtonTone::Ghost, enabled: true },
                ],
                dismissible: false,
            }
        }
        DownloadPhase::Verifying => RenderedUpdateView {
            tone: UpdateBannerTone::Progress,
            headline: tr_fmt("Verifying {version}...", &[("version", &ver)]),
            detail: tr("Validating SHA-256 checksum against official GitHub metadata.").to_owned(),
            progress: UpdateProgressBar::Indeterminate,
            actions: Vec::new(),
            dismissible: false,
        },
    }
}

fn install_kind_label(kind: Option<InstallKind>) -> &'static str {
    match kind {
        Some(InstallKind::PortableZip) => tr("Portable ZIP"),
        Some(InstallKind::StandaloneZip) => tr("Standalone"),
        Some(InstallKind::Msi { .. }) => tr("Windows MSI"),
        None => tr("Dev / External"),
    }
}

fn make_notify(ctx: &Context) -> NotifyUi {
    let ctx = ctx.clone();
    Arc::new(move || ctx.request_repaint())
}

fn open_url(url: &str) {
    #[cfg(windows)]
    {
        let _ = OsCommand::new("cmd").args(["/C", "start", "", url]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = OsCommand::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = OsCommand::new("xdg-open").arg(url).spawn();
    }
}

fn open_path(path: &Path) {
    #[cfg(windows)]
    {
        let _ = OsCommand::new("cmd").args(["/C", "start", "", &path.display().to_string()]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = OsCommand::new("open").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = OsCommand::new("xdg-open").arg(path).spawn();
    }
}
