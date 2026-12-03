//! Offscreen PNG screenshot harness built on `craft_ui::testing::Frames` and `snapshot::Renderer`.

use std::path::{Path, PathBuf};

use craft_theme::ModeChoice;
use craft_ui::shell::app::ShellApp;
use craft_ui::testing::Frames;
use craft_ui::testing::snapshot::Renderer;
use egui::{Event, Vec2};
use lorecraft_engine::EngineCommand;

use crate::roadmap_panels::{RepoTab, SettingsSection};
use crate::{LaunchOptions, LoreCraftApp};

/// Headless GUI visual-QA driver operating a real [`LoreCraftApp`].
pub struct UiDriver {
    frames: Frames,
    renderer: Renderer,
    app: LoreCraftApp,
}

impl UiDriver {
    /// Creates an isolated offscreen driver at `width x height`.
    #[must_use]
    pub fn new(initial_repo: Option<PathBuf>, width: f32, height: f32) -> Self {
        crate::fonts::preload_cjk_sync();
        let mut frames = Frames::new();
        frames.screen(Vec2::new(width, height));
        frames.record_paint();
        let mut app = LoreCraftApp::open(LaunchOptions { initial_repo, isolated: true });
        app.preview_integrated_frame = true;
        let mut driver = Self { frames, renderer: Renderer::new(), app };
        driver.settle(3);
        driver
    }

    /// Mutable access to [`LoreCraftApp`].
    pub fn app_mut(&mut self) -> &mut LoreCraftApp {
        &mut self.app
    }

    /// Runs `count` idle frames to settle layouts and uploaded textures.
    pub fn settle(&mut self, count: usize) {
        for _ in 0..count {
            self.step(Vec::new());
        }
    }

    /// Steps a single frame with injected `egui::Event`s.
    pub fn step(&mut self, events: Vec<Event>) {
        self.frames.root(self.app.env.clone());
        let _ = self.frames.frame(events, |ui| self.app.ui(ui));
    }

    /// Executes an [`EngineCommand`] through the app and settles 2 frames.
    pub fn run_engine(&mut self, cmd: EngineCommand) {
        self.app.run_engine(cmd);
        self.settle(2);
    }

    /// Switches Light / Dark mode and settles 2 frames.
    pub fn set_mode(&mut self, mode: ModeChoice) {
        self.app.set_mode_for_automation(mode);
        self.settle(2);
    }

    /// Switches the active interface language and settles 2 frames.
    pub fn set_language(&mut self, pref: crate::i18n::LanguagePref) {
        crate::i18n::set_language_pref(pref);
        self.settle(2);
    }

    /// Opens the unified Repository Sheet on a specific tab and settles 2 frames.
    pub fn set_repo_tab(&mut self, tab: RepoTab) {
        self.app.set_repo_tab_for_automation(tab);
        self.settle(2);
    }

    /// Opens Settings on a specific section and settles 2 frames.
    pub fn set_settings_section(&mut self, section: SettingsSection) {
        self.app.set_settings_section_for_automation(section);
        self.settle(2);
    }

    /// Toggles the Repo Switcher and Command Palette overlays and settles 2 frames.
    pub fn set_overlays(&mut self, repo_switcher: bool, command_palette: bool) {
        self.app.set_overlays_for_automation(repo_switcher, command_palette);
        self.settle(2);
    }

    /// Renders the current UI frame offscreen to `path`.
    pub fn capture_png(&mut self, path: &Path) -> Result<(), String> {
        self.settle(2);
        let paint = self.frames.take_paint().ok_or_else(|| "no recorded paint frame".to_owned())?;
        let image = self.renderer.render(&self.frames.ctx, paint)?;
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| format!("create dir failed: {e}"))?;
        }
        image.save(path).map_err(|e| format!("save PNG failed: {e}"))?;
        Ok(())
    }
}
