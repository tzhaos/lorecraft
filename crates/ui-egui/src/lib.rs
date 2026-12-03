//! ArtCraft-native dual-theme `egui` workbench for LoreCraft built on `craft-ui` and `craft-theme`.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod app_icon;
#[cfg(feature = "snapshot")]
pub mod automation;
pub mod diff_panel;
pub mod doc_preview;
pub mod fonts;
pub mod i18n;
pub mod icons;
pub mod overlays;
pub mod palette;
pub mod roadmap_panels;
pub mod sidebar;
pub mod storage;
pub mod welcome;
pub mod widgets;
pub mod workers;

use std::path::{Path, PathBuf};
use std::process::Command as OsCommand;
use std::sync::Arc;
use std::time::Duration;

use craft_behavior::placement::Defaults;
use craft_theme::{Mode, ModeChoice};
use craft_ui::contract::{BodyCx, Gap, MoveBandCursor, Pad, ShowContainer as _, ThemeScope};
use craft_ui::layout_components::Stack;
use craft_ui::runtime::env::{RootEnv, WindowKey};
use craft_ui::runtime::frame::{FrameInput, FrameOutput};
use craft_ui::shell::app::{AppSpec, ShellApp};
use craft_ui::shell::embed::CloseDecision;
use craft_ui::shell::{AppShell, TitleBar};
use egui::{CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, Ui, Vec2};
use lorecraft_backend::CliJsonBackend;
use lorecraft_engine::{EngineCommand, LoreEngine, RepoWatcher, WorkspaceSurface};
use lorecraft_preview::{PreviewPayload, format_bytes};
use web_time::Instant;

use crate::diff_panel::{DiffPanelAction, DiffPanelState, show_diff_panel, show_file_history_modal};
use crate::i18n::{LanguagePref, tr, tr_fmt};
use crate::icons::{Icon, paint_icon};
use crate::overlays::{
    BranchModalState, CommandPaletteState, OverlayAction, RepoSwitcherState, show_branch_modal, show_command_palette, show_repo_switcher,
};
use crate::palette::LorePalette;
use crate::roadmap_panels::{PanelAction, PanelsState, RepoTab, show_repository_sheet, show_settings_workbench};
use crate::sidebar::{SidebarAction, SidebarState, show_sidebar};
use crate::storage::{LoreCraftConfig, SuiteThemeBridge, default_config_path, load_config, save_config};
use crate::welcome::{CreateWizardState, WelcomeAction, show_create_wizard, show_welcome_hub};
use crate::workers::{AsyncTaskRunner, NoticeLevel, NotificationCenter, WorkerEvent};

/// Reverse-DNS bundle identifier for LoreCraft.
pub const APP_ID: &str = "io.github.tzhaos.lorecraft";
/// Window title.
pub const APP_TITLE: &str = "LoreCraft";
/// Initial desktop window dimensions.
pub const DEFAULT_WINDOW: [f32; 2] = [1380.0, 860.0];
/// Minimum desktop window dimensions.
pub const MIN_WINDOW: [f32; 2] = [900.0, 560.0];

const THEME_SYNC_INTERVAL: Duration = Duration::from_secs(2);
const WATCHER_POLL_INTERVAL: Duration = Duration::from_millis(700);

/// Startup launch options passed by `apps/lorecraft`.
#[derive(Clone, Debug, Default)]
pub struct LaunchOptions {
    pub initial_repo: Option<PathBuf>,
    pub isolated: bool,
}

/// Builds the `craft-ui` [`AppSpec`] with integrated ArtCraft title-bar chrome.
#[must_use]
pub fn app_spec() -> AppSpec {
    let frame = craft_window::policy::decide_for(
        craft_window::Prefix::new("LORECRAFT"),
        craft_window::policy::Backend::from_env(),
        craft_window::policy::TitleBarPref::Integrated,
    );
    AppSpec::new(APP_ID, APP_TITLE, Defaults::new(DEFAULT_WINDOW, MIN_WINDOW)).frame(frame)
}

struct NativeShellDriver<A> {
    app: A,
}

impl<A: ShellApp> eframe::App for NativeShellDriver<A> {
    fn raw_input_hook(&mut self, ctx: &egui::Context, _: &mut egui::RawInput) {
        craft_ui::shell::embed::before_input(ctx, |output| {
            self.app.output(output);
            self.app.frame_input()
        });
    }

    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.app.logic(ctx);
        let now = craft_ui::runtime::motion::now();
        if let Some(due) = self.app.tick(now) {
            craft_ui::runtime::frame::request_repaint_after(ctx, due.saturating_duration_since(now).as_secs_f64());
        }
        craft_ui::shell::embed::logic(ctx, || self.app.close_requested());
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        craft_ui::shell::embed::before_ui(ui.ctx(), frame);
        self.app.ui(ui);
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        let c = visuals.panel_fill;
        [f32::from(c.r()) / 255.0, f32::from(c.g()) / 255.0, f32::from(c.b()) / 255.0, 1.0]
    }
}

fn clamp_wgpu_limits(requested: eframe::wgpu::Limits, supported: &eframe::wgpu::Limits) -> eframe::wgpu::Limits {
    requested.or_worse_values_from(supported)
}

fn clamp_wgpu_setup_device_limits(wgpu_setup: &mut eframe::egui_wgpu::WgpuSetup) {
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(create_new) = wgpu_setup {
        let base_descriptor = Arc::clone(&create_new.device_descriptor);
        create_new.device_descriptor = Arc::new(move |adapter| {
            let mut desc = base_descriptor(adapter);
            let supported = adapter.limits();
            desc.required_limits = clamp_wgpu_limits(desc.required_limits, &supported);
            desc
        });
    }
}

/// Launches the native LoreCraft desktop window.
pub fn run_native_app(launch: LaunchOptions) -> Result<(), String> {
    let spec = app_spec();
    let mut native = craft_ui::shell::app::native_options(&spec);
    if native.viewport.position.is_none() {
        native.centered = true;
    }
    native.viewport = native.viewport.with_transparent(false);
    native.wgpu_options.surface = eframe::egui_wgpu::SurfaceConfig::HIGH_THROUGHPUT;
    clamp_wgpu_setup_device_limits(&mut native.wgpu_options.wgpu_setup);
    if let Some(icon) = app_icon::decode_embedded_icon().map(Arc::new) {
        native.viewport = native.viewport.with_icon(icon);
    }
    let title = spec.app_id.clone();
    eframe::run_native(
        &title,
        native,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            let system = craft_ui::runtime::env::SystemReader::start(move || ctx.request_repaint());
            let mut install =
                craft_ui::InstallSpec::new(spec.shell_info, spec.window_system).placement(spec.placement).system(system).app_id(spec.app_id.clone());
            if let Some(decision) = spec.frame {
                install = install.frame(decision);
            }
            let fonts = craft_ui::fonts::UiFonts::new(&craft_ui::fonts::I18nScripts)
                .interface_font(craft_theme::InterfaceFont::System)
                .cjk_rows(craft_ui::fonts::CjkRows::Grow);
            craft_ui::shell::embed::install(&cc.egui_ctx, install, &fonts).map_err(|err| format!("runtime install failed: {err}"))?;
            let app = LoreCraftApp::open(launch);
            Ok(Box::new(NativeShellDriver { app }))
        }),
    )
    .map_err(|err| err.to_string())
}

/// Root desktop application state coordinating the headless [`LoreEngine`], background streaming tasks,
/// file watcher, Notification Center, and all LoreCraft v3 surfaces.
pub struct LoreCraftApp {
    pub env: RootEnv,
    suite_theme: SuiteThemeBridge,
    config: LoreCraftConfig,
    config_path: Option<PathBuf>,
    pub engine: LoreEngine,
    pub surface: WorkspaceSurface,
    watcher: Option<RepoWatcher>,
    runner: AsyncTaskRunner,
    notifications: NotificationCenter,
    sidebar: SidebarState,
    sidebar_width: f32,
    diff_panel: DiffPanelState,
    panels: PanelsState,
    wizard: CreateWizardState,
    repo_switcher: RepoSwitcherState,
    branch_modal: BranchModalState,
    command_palette: CommandPaletteState,
    small_logo: Option<TextureHandle>,
    hero_logo: Option<TextureHandle>,
    bootstrapped: bool,
    last_applied_dark: Option<bool>,
    #[cfg(feature = "snapshot")]
    pub preview_integrated_frame: bool,
    status_message: String,
    status_is_error: bool,
    last_theme_sync: Instant,
    last_watcher_poll: Instant,
}

impl LoreCraftApp {
    /// Constructs a new [`LoreCraftApp`] instance from launch options.
    #[must_use]
    pub fn open(launch: LaunchOptions) -> Self {
        let config_path = (!launch.isolated).then(default_config_path).flatten();
        let config = config_path.as_deref().map_or_else(LoreCraftConfig::default, load_config);
        i18n::set_language_pref(LanguagePref::from_code(&config.language));
        let suite_theme = SuiteThemeBridge::open(launch.isolated);
        let mut env = RootEnv::default();
        env.values.set(MoveBandCursor::Arrow);
        suite_theme.apply_to_env(&mut env);
        if (launch.isolated || env.mode == ModeChoice::System) && config.prefer_light_mode {
            env.mode = ModeChoice::Light;
        }

        let backend = Arc::new(CliJsonBackend::new(config.explicit_lore_path(), Some(config.default_identity.clone())));
        let engine = LoreEngine::new(backend);
        let wizard = CreateWizardState::with_identity(&config.default_identity);
        let sidebar = SidebarState { group_by_folder: config.group_by_folder, ..SidebarState::default() };
        let mut diff_panel = DiffPanelState::default();
        diff_panel.split_text_diff = config.split_text_diff;
        let now = Instant::now();

        let mut app = Self {
            env,
            suite_theme,
            config,
            config_path,
            engine,
            surface: WorkspaceSurface::Workbench,
            watcher: None,
            runner: AsyncTaskRunner::default(),
            notifications: NotificationCenter::default(),
            sidebar,
            sidebar_width: 304.0,
            diff_panel,
            panels: PanelsState::default(),
            wizard,
            repo_switcher: RepoSwitcherState::default(),
            branch_modal: BranchModalState::default(),
            command_palette: CommandPaletteState::default(),
            small_logo: None,
            hero_logo: None,
            bootstrapped: false,
            last_applied_dark: None,
            #[cfg(feature = "snapshot")]
            preview_integrated_frame: false,
            status_message: tr("Ready").to_owned(),
            status_is_error: false,
            last_theme_sync: now,
            last_watcher_poll: now,
        };

        if let Some(repo) = launch.initial_repo {
            app.run_engine(EngineCommand::OpenRepo(repo));
        }
        app
    }

    const fn is_repo_sheet_open(&self) -> bool {
        matches!(self.surface, WorkspaceSurface::StorageAndServer | WorkspaceSurface::WorkspacesAndSparse | WorkspaceSurface::LocksLinksMcp)
    }

    /// Executes an [`EngineCommand`] and updates notifications, recent repos, and file watcher.
    pub fn run_engine(&mut self, cmd: EngineCommand) {
        let opens_repo = matches!(cmd, EngineCommand::OpenRepo(_) | EngineCommand::CreateOfflineRepo { .. });
        let closes_repo = matches!(cmd, EngineCommand::CloseRepo);
        let is_noteworthy = matches!(
            cmd,
            EngineCommand::CreateOfflineRepo { .. }
                | EngineCommand::Commit { .. }
                | EngineCommand::MergeBranch { .. }
                | EngineCommand::ResolveConflict { .. }
                | EngineCommand::AbortMerge
                | EngineCommand::RestoreFileFromRevision { .. }
                | EngineCommand::SaveLoreIgnore(_)
                | EngineCommand::SaveSparseView(_)
                | EngineCommand::StartLocalServer { .. }
                | EngineCommand::StopLocalServer
        );

        match self.engine.execute(cmd) {
            Ok(outcome) => {
                self.status_message = outcome.summary.clone();
                self.status_is_error = false;
                if is_noteworthy {
                    self.notifications.push(NoticeLevel::Success, tr("Operation Completed"), &outcome.summary);
                }
                if opens_repo && let Some(root) = self.engine.repo_dir.clone() {
                    self.surface = WorkspaceSurface::Workbench;
                    self.config.record_recent_repo(&root);
                    self.persist_config();
                    self.restart_watcher(&root);
                }
                if closes_repo {
                    self.watcher = None;
                    self.surface = WorkspaceSurface::Workbench;
                }
            }
            Err(err) => {
                let msg = err.to_string();
                self.status_message = msg.clone();
                self.status_is_error = true;
                self.notifications.push(NoticeLevel::Error, tr("Operation Failed"), msg);
            }
        }
    }

    fn open_repo_sheet_tab(&mut self, tab: RepoTab) {
        self.panels.repo_tab = tab;
        self.surface = match tab {
            RepoTab::IgnoreSparse => WorkspaceSurface::WorkspacesAndSparse,
            RepoTab::StorageHealth => WorkspaceSurface::StorageAndServer,
            RepoTab::ServerLocks => WorkspaceSurface::LocksLinksMcp,
        };
        if self.engine.repo_dir.is_some() {
            self.run_engine(EngineCommand::RefreshStorageAndIgnore);
            self.run_engine(EngineCommand::RefreshTopologyAndSparse);
            self.run_engine(EngineCommand::RefreshLocksAndLinks);
        }
    }

    fn switch_surface(&mut self, target: WorkspaceSurface) {
        self.repo_switcher.open = false;
        match target {
            WorkspaceSurface::WorkspacesAndSparse => self.open_repo_sheet_tab(RepoTab::IgnoreSparse),
            WorkspaceSurface::StorageAndServer => self.open_repo_sheet_tab(RepoTab::StorageHealth),
            WorkspaceSurface::LocksLinksMcp => self.open_repo_sheet_tab(RepoTab::ServerLocks),
            WorkspaceSurface::Workbench | WorkspaceSurface::Settings => {
                self.surface = target;
            }
        }
    }

    /// Automation hook for switching top-level surfaces in offscreen visual QA.
    #[cfg(feature = "snapshot")]
    pub fn set_surface_for_automation(&mut self, target: WorkspaceSurface) {
        self.switch_surface(target);
    }

    /// Automation hook for selecting a specific unified Repository Sheet tab in offscreen visual QA.
    #[cfg(feature = "snapshot")]
    pub fn set_repo_tab_for_automation(&mut self, tab: RepoTab) {
        self.open_repo_sheet_tab(tab);
    }

    /// Automation hook for selecting a Settings section in offscreen visual QA.
    #[cfg(feature = "snapshot")]
    pub fn set_settings_section_for_automation(&mut self, section: crate::roadmap_panels::SettingsSection) {
        self.panels.settings_section = section;
        self.surface = WorkspaceSurface::Settings;
    }

    /// Automation hook for toggling the Repo Switcher and Command Palette overlays in offscreen visual QA.
    #[cfg(feature = "snapshot")]
    pub fn set_overlays_for_automation(&mut self, repo_switcher: bool, command_palette: bool) {
        self.repo_switcher.open = repo_switcher;
        self.command_palette.open = command_palette;
    }

    /// Automation hook for toggling the anchored Branch Dropdown popover in offscreen visual QA.
    #[cfg(feature = "snapshot")]
    pub fn set_branch_dropdown_for_automation(&mut self, open: bool) {
        if open {
            self.run_engine(EngineCommand::RefreshBranches);
        }
        self.branch_modal.open = open;
    }

    /// Automation hook for seeding recent repositories in Welcome / Repo Switcher QA captures.
    #[cfg(feature = "snapshot")]
    pub fn set_recent_repos_for_automation(&mut self, repos: Vec<PathBuf>) {
        self.config.recent_repos = repos;
    }

    /// Automation hook for switching light/dark mode in offscreen visual QA.
    #[cfg(feature = "snapshot")]
    pub fn set_mode_for_automation(&mut self, mode: ModeChoice) {
        self.suite_theme.set_mode(mode, &mut self.env);
        self.config.prefer_light_mode = mode == ModeChoice::Light;
    }

    /// Automation hook for switching sidebar tab (`Changes` vs `History`) in offscreen visual QA.
    #[cfg(feature = "snapshot")]
    pub fn set_sidebar_tab_for_automation(&mut self, tab: lorecraft_engine::SidebarTab) {
        self.sidebar.tab = tab;
    }

    /// Automation hook for selecting image diff mode in offscreen visual QA.
    #[cfg(feature = "snapshot")]
    pub fn set_image_mode_for_automation(&mut self, mode: lorecraft_preview::ImageDiffMode) {
        self.diff_panel.image_mode = mode;
    }

    /// Automation hook for populating sample commit summary & Lore KV metadata in offscreen visual QA.
    #[cfg(feature = "snapshot")]
    pub fn set_composer_draft_for_automation(&mut self, summary: &str, description: &str, metadata: Vec<(String, String)>) {
        self.sidebar.commit_summary = summary.to_owned();
        self.sidebar.commit_description = description.to_owned();
        self.sidebar.metadata_pairs = metadata;
    }

    fn poll_async_workers(&mut self) {
        let Some(ev) = self.runner.poll() else {
            return;
        };
        match ev {
            WorkerEvent::Progress(_) => {}
            WorkerEvent::CommitFinished(Ok(res)) => {
                self.sidebar.commit_summary.clear();
                self.sidebar.commit_description.clear();
                self.sidebar.metadata_pairs.clear();
                self.sidebar.amend_latest = false;
                let msg = format!("Committed revision #{} ({} files)", res.revision_number, res.files_committed);
                self.status_message = msg.clone();
                self.status_is_error = false;
                self.notifications.push(NoticeLevel::Success, tr("Commit Succeeded"), msg);
                self.run_engine(EngineCommand::RefreshStatus { full_scan: false });
                self.run_engine(EngineCommand::RefreshHistory { limit: Some(100) });
                self.run_engine(EngineCommand::RefreshBranches);
            }
            WorkerEvent::CommitFinished(Err(err)) => {
                self.status_message = err.clone();
                self.status_is_error = true;
                self.notifications.push(NoticeLevel::Error, tr("Commit Failed"), err);
            }
            WorkerEvent::MaintenanceFinished(Ok(report)) => {
                let level = if report.succeeded { NoticeLevel::Success } else { NoticeLevel::Error };
                self.status_message = report.summary.clone();
                self.status_is_error = !report.succeeded;
                self.notifications.push(level, format!("Lore {}", report.operation.to_uppercase()), &report.summary);
                self.engine.last_maintenance = Some(report);
                if self.engine.repo_dir.is_some() {
                    let _ = self.engine.execute(EngineCommand::RefreshStorageAndIgnore);
                }
            }
            WorkerEvent::MaintenanceFinished(Err(err)) => {
                self.status_message = err.clone();
                self.status_is_error = true;
                self.notifications.push(NoticeLevel::Error, tr("Maintenance Failed"), err);
            }
        }
    }

    fn restart_watcher(&mut self, repo_root: &Path) {
        self.watcher = if self.config.auto_watch_dirty { RepoWatcher::start(repo_root).ok() } else { None };
    }

    fn poll_watcher(&mut self) {
        if !self.config.auto_watch_dirty || self.runner.is_busy() {
            return;
        }
        let Some(watcher) = &self.watcher else {
            return;
        };
        let dirty_paths = watcher.drain_dirty_paths();
        if !dirty_paths.is_empty() {
            let _ = self.engine.execute(EngineCommand::MarkDirty(dirty_paths));
        }
    }

    fn persist_config(&self) {
        if let Some(path) = &self.config_path {
            let _ = save_config(path, &self.config);
        }
    }

    fn toggle_light_dark(&mut self) {
        let next = match self.env.mode {
            ModeChoice::Light => ModeChoice::Dark,
            ModeChoice::Dark | ModeChoice::System => ModeChoice::Light,
        };
        self.suite_theme.set_mode(next, &mut self.env);
        self.config.prefer_light_mode = next == ModeChoice::Light;
        self.persist_config();
    }

    fn open_folder_picker(&mut self) {
        if let Some(folder) = rfd::FileDialog::new().set_title(tr("Open Lore Repository")).pick_folder() {
            self.run_engine(EngineCommand::OpenRepo(folder));
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (cmd_k, cmd_p, refresh, open_repo, create_repo, branches, settings, toggle_theme) = ctx.input(|i| {
            let m = i.modifiers;
            (
                m.command && i.key_pressed(egui::Key::K),
                m.command && m.shift && i.key_pressed(egui::Key::P),
                m.command && i.key_pressed(egui::Key::R),
                m.command && i.key_pressed(egui::Key::O),
                m.command && i.key_pressed(egui::Key::N),
                m.command && i.key_pressed(egui::Key::B),
                m.command && i.key_pressed(egui::Key::Comma),
                m.command && m.shift && i.key_pressed(egui::Key::T),
            )
        });
        if cmd_k || cmd_p {
            self.command_palette.open = !self.command_palette.open;
        } else if refresh && self.engine.repo_dir.is_some() {
            self.run_engine(EngineCommand::RefreshStatus { full_scan: true });
        } else if open_repo {
            self.open_folder_picker();
        } else if create_repo {
            self.wizard.identity = self.config.default_identity.clone();
            self.wizard.open = true;
        } else if branches && self.engine.repo_dir.is_some() {
            self.run_engine(EngineCommand::RefreshBranches);
            self.branch_modal.open = true;
        } else if settings {
            if self.surface == WorkspaceSurface::Settings {
                self.surface = WorkspaceSurface::Workbench;
            } else {
                self.switch_surface(WorkspaceSurface::Settings);
            }
        } else if toggle_theme {
            self.toggle_light_dark();
        }
    }

    fn handle_welcome_action(&mut self, action: WelcomeAction) {
        match action {
            WelcomeAction::OpenFolderDialog => self.open_folder_picker(),
            WelcomeAction::OpenRecent(path) => self.run_engine(EngineCommand::OpenRepo(path)),
            WelcomeAction::OpenCreateWizard => {
                self.wizard.identity = self.config.default_identity.clone();
                self.wizard.open = true;
            }
            WelcomeAction::PickWizardParentDir => {
                if let Some(dir) = rfd::FileDialog::new().set_title(tr("Select Parent Directory")).pick_folder() {
                    self.wizard.parent_dir = dir.display().to_string();
                }
            }
            WelcomeAction::ReprobeEnvironment => self.run_engine(EngineCommand::ProbeEnvironment),
            WelcomeAction::SubmitCreate { target_dir, repo_name, identity, preset } => {
                self.config.default_identity = identity.clone();
                self.persist_config();
                self.run_engine(EngineCommand::CreateOfflineRepo { target_dir, repo_name, identity, preset });
            }
        }
    }

    fn handle_sidebar_action(&mut self, ctx: &egui::Context, action: SidebarAction) {
        match action {
            SidebarAction::ToggleGroupByFolder(v) => {
                self.config.group_by_folder = v;
                self.persist_config();
            }
            SidebarAction::FullScan => self.run_engine(EngineCommand::RefreshStatus { full_scan: true }),
            SidebarAction::StagePaths(paths) => self.run_engine(EngineCommand::StageFiles(paths)),
            SidebarAction::UnstagePaths(paths) => self.run_engine(EngineCommand::UnstageFiles(paths)),
            SidebarAction::ResetPaths { paths, purge } => self.run_engine(EngineCommand::ResetFiles { paths, purge_untracked: purge }),
            SidebarAction::SelectFile(path) => self.run_engine(EngineCommand::SelectWorkingFile(path)),
            SidebarAction::SelectFolder(dir) => self.run_engine(EngineCommand::SelectWorkingFolder(dir)),
            SidebarAction::RevealInExplorer(rel) => {
                if let Some(repo) = &self.engine.repo_dir {
                    reveal_path(&repo.join(rel));
                }
            }
            SidebarAction::LoadFileHistory(path) => self.run_engine(EngineCommand::LoadFileHistory(path)),
            SidebarAction::Commit { message, metadata, amend } => {
                if let Some(repo_dir) = self.engine.repo_dir.clone()
                    && !self.runner.is_busy()
                {
                    self.runner.spawn_commit(self.engine.backend(), repo_dir, message, metadata, amend, ctx.clone());
                }
            }
            SidebarAction::InspectRevision(rev) => self.run_engine(EngineCommand::InspectRevision(rev)),
            SidebarAction::RefreshHistory => self.run_engine(EngineCommand::RefreshHistory { limit: Some(100) }),
        }
    }

    fn handle_diff_action(&mut self, ctx: &egui::Context, action: DiffPanelAction) {
        match action {
            DiffPanelAction::ToggleSplitMode(split) => {
                self.config.split_text_diff = split;
                self.persist_config();
            }
            DiffPanelAction::SelectFileFromFolder(path) => self.run_engine(EngineCommand::SelectWorkingFile(path)),
            DiffPanelAction::StageFolderFiles(paths) => self.run_engine(EngineCommand::StageFiles(paths)),
            DiffPanelAction::UnstageFolderFiles(paths) => self.run_engine(EngineCommand::UnstageFiles(paths)),
            DiffPanelAction::ResetFolderFiles(paths) => self.run_engine(EngineCommand::ResetFiles { paths, purge_untracked: false }),
            DiffPanelAction::SelectHistoryFile { revision, file_path } => {
                self.run_engine(EngineCommand::SelectHistoryFile { revision, file_path });
            }
            DiffPanelAction::RestoreHistoryFile { revision, file_path } => {
                self.run_engine(EngineCommand::RestoreFileFromRevision { revision, file_path });
            }
            DiffPanelAction::RevertRevision(rev) => self.run_engine(EngineCommand::RevertRevision(rev)),
            DiffPanelAction::CherryPickRevision(rev) => self.run_engine(EngineCommand::CherryPickRevision(rev)),
            DiffPanelAction::OpenBranchModal => {
                self.run_engine(EngineCommand::RefreshBranches);
                self.branch_modal.open = true;
            }
            DiffPanelAction::LoadFileHistory(path) => self.run_engine(EngineCommand::LoadFileHistory(path)),
            DiffPanelAction::OpenExternal(rel) => {
                if let Some(repo) = &self.engine.repo_dir {
                    open_in_textcraft_or_default(&repo.join(rel));
                }
            }
            DiffPanelAction::AcquireLock(path) => self.run_engine(EngineCommand::AcquireLock(path)),
            DiffPanelAction::ResolveConflict { path, resolution } => {
                self.run_engine(EngineCommand::ResolveConflict { path, resolution });
            }
            DiffPanelAction::AbortMerge => self.run_engine(EngineCommand::AbortMerge),
            DiffPanelAction::CopyToClipboard(text) => {
                ctx.copy_text(text);
                self.status_message = tr("Copied").to_owned();
                self.status_is_error = false;
            }
            DiffPanelAction::ForceTextPreview(path) => self.run_engine(EngineCommand::ForceTextPreview(path)),
        }
    }

    fn handle_panel_action(&mut self, ctx: &egui::Context, action: PanelAction) {
        match action {
            PanelAction::BackToWorkbench => self.surface = WorkspaceSurface::Workbench,
            PanelAction::SelectRepoTab(tab) => self.open_repo_sheet_tab(tab),
            PanelAction::RunVerify => {
                if let Some(repo) = self.engine.repo_dir.clone()
                    && !self.runner.is_busy()
                {
                    self.runner.spawn_maintenance(self.engine.backend(), repo, true, ctx.clone());
                }
            }
            PanelAction::RunGc => {
                if let Some(repo) = self.engine.repo_dir.clone()
                    && !self.runner.is_busy()
                {
                    self.runner.spawn_maintenance(self.engine.backend(), repo, false, ctx.clone());
                }
            }
            PanelAction::RefreshStorage => self.run_engine(EngineCommand::RefreshStorageAndIgnore),
            PanelAction::SaveLoreIgnore(content) => self.run_engine(EngineCommand::SaveLoreIgnore(content)),
            PanelAction::StartLocalServer(data_dir) => self.run_engine(EngineCommand::StartLocalServer { data_dir }),
            PanelAction::StopLocalServer => self.run_engine(EngineCommand::StopLocalServer),
            PanelAction::RefreshTopology => self.run_engine(EngineCommand::RefreshTopologyAndSparse),
            PanelAction::SaveSparseView(rules) => self.run_engine(EngineCommand::SaveSparseView(rules)),
            PanelAction::RefreshLocksAndLinks => self.run_engine(EngineCommand::RefreshLocksAndLinks),
            PanelAction::AcquireLock(path) => self.run_engine(EngineCommand::AcquireLock(path)),
            PanelAction::ReleaseLock(path) => self.run_engine(EngineCommand::ReleaseLock(path)),
            PanelAction::CopyToClipboard(text) => {
                ctx.copy_text(text);
                self.notifications.push(NoticeLevel::Info, tr("Copied"), tr("MCP command copied to clipboard"));
            }
            PanelAction::SetMode(mode) => {
                self.suite_theme.set_mode(mode, &mut self.env);
                self.config.prefer_light_mode = mode == ModeChoice::Light;
                self.persist_config();
            }
            PanelAction::SetContrast(contrast) => self.suite_theme.set_contrast(contrast, &mut self.env),
            PanelAction::SetLanguage(pref) => {
                self.config.language = pref.as_code().to_owned();
                i18n::set_language_pref(pref);
                self.persist_config();
            }
            PanelAction::SaveSettings => {
                self.persist_config();
                let backend = Arc::new(CliJsonBackend::new(self.config.explicit_lore_path(), Some(self.config.default_identity.clone())));
                self.engine.set_backend(backend);
                self.sidebar.group_by_folder = self.config.group_by_folder;
                self.diff_panel.split_text_diff = self.config.split_text_diff;
                if let Some(repo) = self.engine.repo_dir.clone() {
                    self.restart_watcher(&repo);
                }
                self.status_message = tr("Settings Saved").to_owned();
                self.status_is_error = false;
                self.notifications.push(NoticeLevel::Success, tr("Settings Saved"), tr("Applied LoreCraft preferences"));
            }
            PanelAction::ReprobeEnvironment => self.run_engine(EngineCommand::ProbeEnvironment),
        }
    }

    fn handle_overlay_action(&mut self, ctx: &egui::Context, action: OverlayAction) {
        match action {
            OverlayAction::OpenRepo(path) => self.run_engine(EngineCommand::OpenRepo(path)),
            OverlayAction::ReturnToWorkbench => self.surface = WorkspaceSurface::Workbench,
            OverlayAction::SwitchBranch(name) => self.run_engine(EngineCommand::SwitchBranch(name)),
            OverlayAction::CreateBranch(name) => self.run_engine(EngineCommand::CreateBranch(name)),
            OverlayAction::MergeBranch { source, message } => self.run_engine(EngineCommand::MergeBranch { source, message }),
            OverlayAction::RunVerify => self.handle_panel_action(ctx, PanelAction::RunVerify),
            OverlayAction::RunGc => self.handle_panel_action(ctx, PanelAction::RunGc),
            OverlayAction::FullScan => self.run_engine(EngineCommand::RefreshStatus { full_scan: true }),
            OverlayAction::OpenRepoDialog => self.open_folder_picker(),
            OverlayAction::OpenCreateWizard => {
                self.wizard.identity = self.config.default_identity.clone();
                self.wizard.open = true;
            }
            OverlayAction::OpenRepoSheet => {
                if self.engine.repo_dir.is_some() {
                    self.open_repo_sheet_tab(self.panels.repo_tab);
                }
            }
            OverlayAction::OpenSurface(s) => self.switch_surface(s),
            OverlayAction::OpenBranches => {
                if self.engine.repo_dir.is_some() {
                    self.run_engine(EngineCommand::RefreshBranches);
                    self.branch_modal.open = true;
                }
            }
            OverlayAction::ToggleTheme => self.toggle_light_dark(),
            OverlayAction::ToggleLanguage => {
                let next = if i18n::active_code() == "zh" { LanguagePref::En } else { LanguagePref::Zh };
                self.config.language = next.as_code().to_owned();
                i18n::set_language_pref(next);
                self.persist_config();
            }
            OverlayAction::ToggleNotifications => self.notifications.open = !self.notifications.open,
        }
    }
}

impl ShellApp for LoreCraftApp {
    fn frame_input(&mut self) -> FrameInput {
        FrameInput::new(self.env.clone())
    }

    fn output(&mut self, _output: FrameOutput) {}

    fn tick(&mut self, now: Instant) -> Option<Instant> {
        if now.saturating_duration_since(self.last_theme_sync) >= THEME_SYNC_INTERVAL {
            self.last_theme_sync = now;
            let _ = self.suite_theme.sync_from_suite(&mut self.env);
            let _ = self.engine.execute(EngineCommand::PollLocalServer);
        }
        if now.saturating_duration_since(self.last_watcher_poll) >= WATCHER_POLL_INTERVAL {
            self.last_watcher_poll = now;
            self.poll_watcher();
        }
        let interval = if self.runner.is_busy() { Duration::from_millis(120) } else { WATCHER_POLL_INTERVAL };
        Some(now + interval)
    }

    fn close_requested(&mut self) -> CloseDecision {
        self.persist_config();
        CloseDecision::Close
    }

    fn ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        crate::fonts::ensure_cjk_installed(&ctx);
        if !self.bootstrapped {
            app_icon::ensure_window_icon_installed(&ctx);
            self.small_logo = app_icon::load_small_logo_texture(&ctx);
            self.hero_logo = app_icon::load_hero_logo_texture(&ctx);
            craft_syntax::warm_up_background({
                let c = ctx.clone();
                move || c.request_repaint()
            });
            self.bootstrapped = true;
        }

        self.poll_async_workers();

        let palette = LorePalette::resolve_from_ui(ui);
        if self.last_applied_dark != Some(palette.is_dark) {
            palette.apply_visuals(&ctx);
            self.last_applied_dark = Some(palette.is_dark);
        }
        self.handle_shortcuts(&ctx);

        let window_title = match self.engine.repo_name() {
            Some(name) => format!("{name} — LoreCraft"),
            None => APP_TITLE.to_owned(),
        };

        let _ = AppShell::new(WindowKey::main())
            .window_title(window_title)
            .title_bar(|_| None, show_title_bar)
            .body_label("LoreCraft Workbench")
            .body(show_workbench_body)
            .show(ui, self);

        if let Some(act) = show_repo_switcher(
            &ctx,
            &mut self.repo_switcher,
            self.engine.repo_dir.as_deref(),
            self.engine.head.revision_number,
            &self.config.recent_repos,
            &palette,
        ) {
            self.handle_overlay_action(&ctx, act);
        }
        if let Some(act) = show_create_wizard(&ctx, &mut self.wizard, &palette) {
            self.handle_welcome_action(act);
        }
        if let Some(act) = show_branch_modal(&ctx, &mut self.branch_modal, &self.engine.branches, &palette) {
            self.handle_overlay_action(&ctx, act);
        }
        if let Some(act) = show_command_palette(&ctx, &mut self.command_palette, &palette) {
            self.handle_overlay_action(&ctx, act);
        }
        if let Some(act) = show_file_history_modal(&ctx, &mut self.engine.file_history_modal, &palette) {
            self.handle_diff_action(&ctx, act);
        }

        NotificationCenter::show_progress_toast(&ctx, &self.runner, &palette);
        self.notifications.show_drawer(&ctx, &palette);
    }
}

fn titlebar_breadcrumb_btn(ui: &mut Ui, leading_icon: Option<Icon>, label: &str, active: bool, bar_h: f32, palette: &LorePalette) -> egui::Response {
    let font = egui::FontId::proportional(12.5);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, palette.text);
    let icon_pad = if leading_icon.is_some() { 18.0 } else { 0.0 };
    let w = (galley.size().x + icon_pad + 30.0).ceil().clamp(64.0, 240.0);
    let (slot, mut resp) = ui.allocate_exact_size(Vec2::new(w, bar_h), Sense::click());
    if resp.hovered() {
        resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    let rect = Rect::from_center_size(slot.center(), Vec2::new(w, 26.0));
    let p = ui.painter();
    if active {
        p.rect_filled(rect, CornerRadius::same(6), palette.selected_bg);
        p.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, palette.selected_border), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(6), palette.hover_bg);
    }

    let mut text_x = rect.min.x + 8.0;
    if let Some(ic) = leading_icon {
        paint_icon(p, Rect::from_min_size(Pos2::new(text_x, rect.center().y - 6.0), Vec2::splat(12.5)), ic, palette.accent_text);
        text_x += 17.0;
    }

    let text_clip = Rect::from_min_max(Pos2::new(text_x, rect.min.y), Pos2::new(rect.max.x - 19.0, rect.max.y));
    ui.painter_at(text_clip).galley(Pos2::new(text_x, rect.center().y - galley.size().y * 0.5), galley, palette.text);

    paint_icon(p, Rect::from_min_size(Pos2::new(rect.max.x - 16.0, rect.center().y - 5.0), Vec2::splat(10.0)), Icon::ChevronDown, palette.text_muted);
    resp
}

struct HeaderPillSpec<'a> {
    label: &'a str,
    icon: Icon,
    icon_color: egui::Color32,
    fill: egui::Color32,
    stroke: egui::Color32,
    fg: egui::Color32,
    monospace: bool,
}

fn header_pill(ui: &mut Ui, spec: &HeaderPillSpec<'_>, bar_h: f32, palette: &LorePalette) -> egui::Response {
    let font = if spec.monospace { egui::FontId::monospace(10.5) } else { egui::FontId::proportional(11.5) };
    let galley = ui.painter().layout_no_wrap(spec.label.to_owned(), font, spec.fg);
    let w = (galley.size().x + 32.0).ceil();
    let (slot, mut resp) = ui.allocate_exact_size(Vec2::new(w, bar_h), Sense::click());
    if resp.hovered() {
        resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    let rect = Rect::from_center_size(slot.center(), Vec2::new(w, 26.0));
    let p = ui.painter();
    let fill = if resp.hovered() { palette.hover_bg } else { spec.fill };
    p.rect_filled(rect, CornerRadius::same(6), fill);
    p.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, spec.stroke), egui::StrokeKind::Inside);
    paint_icon(p, Rect::from_min_size(Pos2::new(rect.min.x + 8.0, rect.center().y - 6.0), Vec2::splat(12.0)), spec.icon, spec.icon_color);
    p.galley(Pos2::new(rect.min.x + 24.0, rect.center().y - galley.size().y * 0.5), galley, spec.fg);
    resp
}

fn header_icon_btn(ui: &mut Ui, icon: Icon, active: bool, bar_h: f32, palette: &LorePalette) -> egui::Response {
    let (slot, mut resp) = ui.allocate_exact_size(Vec2::new(26.0, bar_h), Sense::click());
    if resp.hovered() {
        resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    let rect = Rect::from_center_size(slot.center(), Vec2::splat(26.0));
    let p = ui.painter();
    if active {
        p.rect_filled(rect, CornerRadius::same(6), palette.selected_bg);
        p.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, palette.accent), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(6), palette.hover_bg);
    }
    let icon_col = if active { palette.accent_text } else { palette.text_sec };
    paint_icon(p, Rect::from_center_size(rect.center(), Vec2::splat(13.5)), icon, icon_col);
    resp
}

fn short_lore_version(raw: Option<&str>) -> String {
    let Some(v) = raw else {
        return tr("lore: missing").to_owned();
    };
    let trimmed = v.trim();
    let main_part = trimmed.split('+').next().unwrap_or(trimmed).trim();
    if main_part.starts_with("lore") { main_part.to_owned() } else { format!("lore {main_part}") }
}

enum TitleBarAction {
    GoWelcome,
    ToggleRepoSwitcher,
    OpenBranches,
    OpenCommandPalette,
    ToggleRepoSheet,
    ToggleSettings,
    JumpToFirstConflict,
}

fn show_title_bar(ui: &mut Ui, _: &mut BodyCx<'_>, app: &mut LoreCraftApp) {
    let ctx = ui.ctx().clone();
    // Always render the window titlebar in our Dark mode graphite chrome (`#1A1A1E`) even in Light mode
    // and scope `craft-ui` to `Mode::Dark` so native Windows 11 `— □ ×` captions stay bright & crisp.
    let palette = LorePalette::chrome_dark(ui);
    let title_slot_rect = ui.available_rect_before_wrap();
    let bar_h = title_slot_rect.height().max(32.0);
    let screen = ctx.content_rect();
    let full_bar = Rect::from_min_max(Pos2::new(screen.min.x, title_slot_rect.min.y - 2.0), Pos2::new(screen.max.x, title_slot_rect.max.y + 2.0));
    let title_inner =
        Rect::from_min_max(Pos2::new(screen.min.x, title_slot_rect.min.y), Pos2::new(screen.max.x.max(screen.min.x), title_slot_rect.max.y));
    let mut lead_act: Option<TitleBarAction> = None;
    let mut trail_act: Option<TitleBarAction> = None;
    let mut close_requested = false;
    let mut repo_anchor_x = app.repo_switcher.anchor_x;
    let mut branch_anchor_x = app.branch_modal.anchor_x;

    ui.scope_builder(egui::UiBuilder::new().max_rect(title_inner).id_salt("lorecraft_integrated_titlebar"), |ui| {
        let _ = Stack::new().fill_width().pad(Pad::None).gap(Gap::None).theme(ThemeScope::new().mode(Mode::Dark)).show(ui, |ui, _| {
            #[cfg(feature = "snapshot")]
            let bar = if app.preview_integrated_frame {
                let dec = craft_window::policy::decide_for(
                    craft_window::Prefix::new("LORECRAFT"),
                    craft_window::policy::Backend::from_env(),
                    craft_window::policy::TitleBarPref::Integrated,
                );
                TitleBar::new().frame(dec.frame)
            } else {
                TitleBar::new()
            };
            #[cfg(not(feature = "snapshot"))]
            let bar = TitleBar::new();
            let out = bar.show_fitted(
                ui,
                |ui, _| {
                    if !ui.is_sizing_pass() {
                        let bg = ui.ctx().layer_painter(ui.layer_id());
                        bg.rect_filled(full_bar, 0.0, palette.chrome_bg);
                        bg.line_segment(
                            [Pos2::new(full_bar.min.x, title_slot_rect.max.y - 0.5), Pos2::new(full_bar.max.x, title_slot_rect.max.y - 0.5)],
                            Stroke::new(1.0, palette.border),
                        );
                    }
                    lead_act = show_title_bar_leading(ui, app, bar_h, &mut repo_anchor_x, &mut branch_anchor_x, &palette);
                },
                |ui, _| {
                    trail_act = show_title_bar_trailing(ui, app, bar_h, &palette);
                },
            );
            close_requested = out.close_requested;
        });
    });

    app.repo_switcher.anchor_x = repo_anchor_x;
    app.branch_modal.anchor_x = branch_anchor_x;

    if let Some(a) = lead_act.or(trail_act) {
        match a {
            TitleBarAction::GoWelcome => {
                app.repo_switcher.open = false;
                app.branch_modal.open = false;
                if app.engine.repo_dir.is_some() {
                    app.run_engine(EngineCommand::CloseRepo);
                } else {
                    app.surface = WorkspaceSurface::Workbench;
                }
            }
            TitleBarAction::ToggleRepoSwitcher => {
                app.branch_modal.open = false;
                app.repo_switcher.open = !app.repo_switcher.open;
            }
            TitleBarAction::OpenBranches => {
                app.repo_switcher.open = false;
                let opening = !app.branch_modal.open;
                if opening {
                    app.run_engine(EngineCommand::RefreshBranches);
                }
                app.branch_modal.open = opening;
            }
            TitleBarAction::OpenCommandPalette => {
                app.repo_switcher.open = false;
                app.branch_modal.open = false;
                app.command_palette.open = !app.command_palette.open;
            }
            TitleBarAction::ToggleRepoSheet => {
                app.repo_switcher.open = false;
                app.branch_modal.open = false;
                if app.is_repo_sheet_open() {
                    app.surface = WorkspaceSurface::Workbench;
                } else {
                    app.open_repo_sheet_tab(app.panels.repo_tab);
                }
            }
            TitleBarAction::ToggleSettings => {
                app.repo_switcher.open = false;
                app.branch_modal.open = false;
                if app.surface == WorkspaceSurface::Settings {
                    app.surface = WorkspaceSurface::Workbench;
                } else {
                    app.switch_surface(WorkspaceSurface::Settings);
                }
            }
            TitleBarAction::JumpToFirstConflict => {
                app.repo_switcher.open = false;
                app.branch_modal.open = false;
                app.surface = WorkspaceSurface::Workbench;
                if let Some(first_c) = app.engine.status_entries.iter().find(|e| e.conflict_unresolved).map(|e| e.path.clone()) {
                    app.run_engine(EngineCommand::SelectWorkingFile(first_c));
                }
            }
        }
    }

    if close_requested {
        app.persist_config();
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

fn show_title_bar_leading(
    ui: &mut Ui,
    app: &LoreCraftApp,
    bar_h: f32,
    repo_anchor_x: &mut f32,
    branch_anchor_x: &mut f32,
    palette: &LorePalette,
) -> Option<TitleBarAction> {
    let mut act = None;
    ui.spacing_mut().item_spacing.x = 4.0;
    ui.add_space(6.0);

    // Brand Icon (20px, centered vertically inside full bar height, clickable -> Welcome)
    let (logo_slot, mut logo_resp) = ui.allocate_exact_size(Vec2::new(26.0, bar_h), Sense::click());
    if logo_resp.hovered() {
        logo_resp = logo_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    let logo_r = Rect::from_center_size(logo_slot.center(), Vec2::splat(24.0));
    if logo_resp.hovered() {
        ui.painter().rect_filled(logo_r, CornerRadius::same(6), palette.hover_bg);
    }
    if let Some(tex) = &app.small_logo {
        let img_r = Rect::from_center_size(logo_slot.center(), Vec2::splat(20.0));
        ui.painter().image(tex.id(), img_r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), egui::Color32::WHITE);
    }
    if logo_resp.on_hover_text(tr("Back to Welcome")).clicked() {
        act = Some(TitleBarAction::GoWelcome);
    }

    if let Some(repo_name) = app.engine.repo_name() {
        ui.add_space(2.0);
        let repo_resp = titlebar_breadcrumb_btn(ui, None, &repo_name, app.repo_switcher.open, bar_h, palette);
        *repo_anchor_x = repo_resp.rect.min.x;
        if repo_resp.on_hover_text(tr("Switch Repository")).clicked() {
            act = Some(TitleBarAction::ToggleRepoSwitcher);
        }

        let (slash_r, _) = ui.allocate_exact_size(Vec2::new(10.0, bar_h), Sense::hover());
        ui.painter().text(slash_r.center(), egui::Align2::CENTER_CENTER, "/", egui::FontId::proportional(12.5), palette.text_muted);

        let branch_name = if app.engine.head.branch_name.is_empty() { "main" } else { app.engine.head.branch_name.as_str() };
        let br_resp = titlebar_breadcrumb_btn(ui, Some(Icon::Branch), branch_name, app.branch_modal.open, bar_h, palette);
        *branch_anchor_x = br_resp.rect.min.x;
        if br_resp.on_hover_text(tr("Switch or Manage Branches")).clicked() {
            act = Some(TitleBarAction::OpenBranches);
        }
    } else {
        ui.add_space(4.0);
        let g = ui.painter().layout_no_wrap("LoreCraft".to_owned(), egui::FontId::proportional(13.0), palette.text);
        let (title_r, _) = ui.allocate_exact_size(Vec2::new(g.size().x + 4.0, bar_h), Sense::hover());
        ui.painter().galley(Pos2::new(title_r.min.x, title_r.center().y - g.size().y * 0.5), g, palette.text);
    }

    act
}

fn show_title_bar_trailing(ui: &mut Ui, app: &LoreCraftApp, bar_h: f32, palette: &LorePalette) -> Option<TitleBarAction> {
    let mut act = None;
    ui.spacing_mut().item_spacing.x = 6.0;

    if app.engine.repo_dir.is_some() {
        let conflicts = app.engine.unresolved_conflict_count();
        if conflicts > 0 {
            let count_s = conflicts.to_string();
            let c_lbl =
                if conflicts == 1 { tr_fmt("{count} Conflict", &[("count", &count_s)]) } else { tr_fmt("{count} Conflicts", &[("count", &count_s)]) };
            let c_spec = HeaderPillSpec {
                label: &c_lbl,
                icon: Icon::Alert,
                icon_color: palette.conflict_fg,
                fill: palette.conflict_bg,
                stroke: palette.conflict_border,
                fg: palette.conflict_fg,
                monospace: false,
            };
            if header_pill(ui, &c_spec, bar_h, palette).clicked() {
                act = Some(TitleBarAction::JumpToFirstConflict);
            }
        }
    }

    if header_icon_btn(ui, Icon::Search, app.command_palette.open, bar_h, palette).on_hover_text(tr("Command Palette (Ctrl+K)")).clicked() {
        act = Some(TitleBarAction::OpenCommandPalette);
    }

    if app.engine.repo_dir.is_some() {
        let repo_active = app.is_repo_sheet_open();
        if header_icon_btn(ui, Icon::Layers, repo_active, bar_h, palette)
            .on_hover_text(tr("Repository Settings (Ignore, Sparse, Storage, Server)"))
            .clicked()
        {
            act = Some(TitleBarAction::ToggleRepoSheet);
        }
    }

    let settings_active = app.surface == WorkspaceSurface::Settings;
    if header_icon_btn(ui, Icon::Gear, settings_active, bar_h, palette).on_hover_text(format!("{} (Ctrl+,)", tr("Settings"))).clicked() {
        act = Some(TitleBarAction::ToggleSettings);
    }

    ui.add_space(4.0);
    act
}

fn footer_context_metadata(app: &LoreCraftApp) -> String {
    if app.surface == WorkspaceSurface::Settings {
        return short_lore_version(app.engine.env_status.lore_version.as_deref());
    }
    if app.engine.repo_dir.is_none() {
        return format!("LoreCraft {}", env!("CARGO_PKG_VERSION"));
    }
    if app.is_repo_sheet_open() {
        return String::new();
    }

    match &app.engine.preview {
        PreviewPayload::Text { model, .. } => {
            if model.language == "Plain Text" {
                format!("{} · {} · {}", model.encoding_label, model.line_ending, format_bytes(model.byte_len as u64))
            } else {
                format!("{} · {} · {} · {}", model.language, model.encoding_label, model.line_ending, format_bytes(model.byte_len as u64))
            }
        }
        PreviewPayload::Image { path, model } => {
            let ext = Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("IMG").to_ascii_uppercase();
            if let Some(img) = model.new_image.as_ref().or(model.old_image.as_ref()) {
                format!("{}×{} · {ext} · {}", img.orig_width, img.orig_height, format_bytes(img.byte_size))
            } else {
                ext
            }
        }
        PreviewPayload::Folder { group, .. } => {
            let count_s = group.total_files.to_string();
            let size_s = format_bytes(group.total_bytes);
            tr_fmt("{count} files · {size}", &[("count", &count_s), ("size", &size_s)])
        }
        PreviewPayload::Csv { model, .. } => {
            let cols_s = model.headers.len().to_string();
            let rows_s = model.total_rows.to_string();
            tr_fmt("{cols} cols × {rows} rows", &[("cols", &cols_s), ("rows", &rows_s)])
        }
        PreviewPayload::Document { model, .. } => {
            let sz = model.new_size.or(model.old_size).unwrap_or(0);
            if model.encoding_label.is_empty() {
                format!("{} · {}", model.format_badge, format_bytes(sz))
            } else {
                format!("{} · {} · {}", model.format_badge, model.encoding_label, format_bytes(sz))
            }
        }
        PreviewPayload::Binary(bin) => {
            let ext = if bin.extension.is_empty() { "BIN".to_owned() } else { bin.extension.to_ascii_uppercase() };
            let sz = bin.new_size.or(bin.old_size).unwrap_or(0);
            format!("{ext} · {}", format_bytes(sz))
        }
        PreviewPayload::Conflict { .. } => {
            let n = app.engine.unresolved_conflict_count();
            let count_s = n.to_string();
            if n == 1 { tr_fmt("{count} conflict", &[("count", &count_s)]) } else { tr_fmt("{count} conflicts", &[("count", &count_s)]) }
        }
        PreviewPayload::Empty | PreviewPayload::Error { .. } => String::new(),
    }
}

fn show_status_bar(ui: &mut Ui, app: &LoreCraftApp, palette: &LorePalette) {
    egui::Panel::bottom("lorecraft_status_bar")
        .exact_size(24.0)
        .frame(Frame::new().fill(palette.chrome_bg).stroke(Stroke::new(1.0, palette.border)).inner_margin(Margin::symmetric(12, 0)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                if app.engine.repo_dir.is_some() {
                    let short_h: String = app.engine.head.revision.chars().take(8).collect();
                    let rev_lbl = if short_h.is_empty() {
                        format!("Rev #{}", app.engine.head.revision_number)
                    } else {
                        format!("Rev #{} · {short_h}", app.engine.head.revision_number)
                    };
                    ui.label(RichText::new(rev_lbl).size(10.5).monospace().color(palette.text_muted));

                    if let Some((busy_lbl, _)) = app.runner.active_progress() {
                        ui.label(RichText::new("·").size(10.5).color(palette.text_muted));
                        ui.label(RichText::new(busy_lbl).size(10.5).color(palette.accent_text));
                    } else if app.status_is_error {
                        ui.label(RichText::new("·").size(10.5).color(palette.text_muted));
                        ui.label(RichText::new(&app.status_message).size(10.5).color(palette.del_fg));
                    }
                }

                let right_meta = footer_context_metadata(app);
                if !right_meta.is_empty() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(right_meta).size(10.5).monospace().color(palette.text_muted));
                    });
                }
            });
        });
}

fn show_workbench_body(ui: &mut Ui, _: &mut BodyCx<'_>, app: &mut LoreCraftApp) {
    let ctx = ui.ctx().clone();
    let palette = LorePalette::resolve_from_ui(ui);

    show_status_bar(ui, app, &palette);

    if app.surface == WorkspaceSurface::Settings {
        let act = show_settings_workbench(ui, &mut app.panels, &mut app.config, &app.engine, app.env.mode, app.env.contrast, &palette);
        if let Some(a) = act {
            app.handle_panel_action(&ctx, a);
        }
        return;
    }

    if app.engine.repo_dir.is_none() {
        let mut act = None;
        egui::CentralPanel::default().frame(Frame::new().fill(palette.sidebar_bg)).show(ui, |ui| {
            act = show_welcome_hub(ui, &app.engine.env_status, &app.config.recent_repos, app.hero_logo.as_ref(), &palette);
        });
        if let Some(a) = act {
            app.handle_welcome_action(a);
        }
        return;
    }

    if app.is_repo_sheet_open() {
        let mut act = None;
        egui::CentralPanel::default().frame(Frame::new().fill(palette.canvas_bg)).show(ui, |ui| {
            act = show_repository_sheet(ui, &app.engine, &mut app.panels, app.runner.is_busy(), &palette);
        });
        if let Some(a) = act {
            app.handle_panel_action(&ctx, a);
        }
        return;
    }

    // Core 2-pane Workbench: Draggable Left Sidebar + Explicit Splitter Handle + Right Main Inspector
    let max_sb = (ui.available_width() - 360.0).clamp(260.0, 520.0);
    app.sidebar_width = app.sidebar_width.clamp(220.0, max_sb);
    let body_left = ui.available_rect_before_wrap().min.x;

    let mut sidebar_action = None;
    egui::Panel::left("lorecraft_sidebar")
        .resizable(false)
        .show_separator_line(false)
        .exact_size(app.sidebar_width)
        .frame(Frame::new().fill(palette.sidebar_bg))
        .show(ui, |ui| {
            sidebar_action = show_sidebar(ui, &app.engine, &mut app.sidebar, &app.config.default_identity, &palette);
        });
    if let Some(a) = sidebar_action {
        app.handle_sidebar_action(&ctx, a);
    }

    // Dedicated 5px interactive resize splitter (paints crisp 1px border, highlights Cobalt on hover/drag, double-click resets)
    egui::Panel::left("lorecraft_sidebar_splitter").resizable(false).show_separator_line(false).exact_size(5.0).frame(Frame::NONE).show(ui, |ui| {
        let avail = ui.available_size();
        let (r, mut resp) = ui.allocate_exact_size(avail, Sense::click_and_drag());
        let active = resp.hovered() || resp.dragged();
        if active {
            resp = resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        }
        let p = ui.painter();
        let cx = r.center().x.round();
        p.rect_filled(Rect::from_min_max(r.min, Pos2::new(cx, r.max.y)), 0.0, palette.sidebar_bg);
        p.rect_filled(Rect::from_min_max(Pos2::new(cx, r.min.y), r.max), 0.0, palette.canvas_bg);
        let stroke = if active { Stroke::new(2.0, palette.accent) } else { Stroke::new(1.0, palette.border) };
        p.line_segment([Pos2::new(cx, r.min.y), Pos2::new(cx, r.max.y)], stroke);

        if resp.double_clicked() {
            app.sidebar_width = 304.0;
        } else if resp.dragged()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            app.sidebar_width = (pos.x - body_left).clamp(220.0, max_sb);
        }
    });

    let mut diff_action = None;
    egui::CentralPanel::default().frame(Frame::new().fill(palette.canvas_bg)).show(ui, |ui| {
        diff_action = show_diff_panel(ui, &app.engine, &mut app.diff_panel, &palette);
    });
    if let Some(a) = diff_action {
        let ctx = ui.ctx().clone();
        app.handle_diff_action(&ctx, a);
    }
}

fn reveal_path(path: &Path) {
    #[cfg(windows)]
    {
        let _ = OsCommand::new("explorer.exe").arg(format!("/select,{}", path.display())).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = OsCommand::new("open").args(["-R", &path.display().to_string()]).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(parent) = path.parent() {
            let _ = OsCommand::new("xdg-open").arg(parent).spawn();
        }
    }
}

/// Launches sibling TextCraft if installed on PATH, else OS default.
fn open_in_textcraft_or_default(path: &Path) {
    let exe_name = if cfg!(windows) { "textcraft.exe" } else { "textcraft" };
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let cand = dir.join(exe_name);
            if cand.is_file() && OsCommand::new(cand).arg(path).spawn().is_ok() {
                return;
            }
        }
    }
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

#[cfg(test)]
mod tests {
    use craft_theme::{Appearance, Contrast, Mode, Size, TextSize, builtins, resolve};

    use super::*;

    #[test]
    fn palette_resolves_for_both_light_and_dark_themes() {
        let theme = &builtins()[0];
        for mode in [Mode::Light, Mode::Dark] {
            let appearance =
                Appearance { mode, contrast: Contrast::Standard, size: Size::Compact, text_size: TextSize::default(), reduced_motion: false };
            let resolved = resolve(theme, appearance, None);
            let pal = LorePalette::from_tokens(&resolved.tokens, mode == Mode::Dark);
            assert_eq!(pal.is_dark, mode == Mode::Dark);
            assert_ne!(pal.canvas_bg, pal.text);
        }
    }
}
