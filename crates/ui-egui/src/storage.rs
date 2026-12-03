//! Persistent user preferences (`config.json` via `craft-atomic`) and ArtCraft suite theme bridge (`craft-theme-store`).

use std::path::{Path, PathBuf};

use craft_theme::{AppDefaults, ComponentSet, ContrastChoice, ModeChoice, Size, ThemeId, ThemePair};
use craft_theme_store::{SelectionChange, Store, StoreOptions, SuiteDir};
use craft_ui::runtime::env::RootEnv;
use craft_updater::UpdatePrefs;
use serde::{Deserialize, Serialize};

const MAX_RECENT_REPOS: usize = 12;

/// User preferences persisted across sessions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LoreCraftConfig {
    pub recent_repos: Vec<PathBuf>,
    pub default_identity: String,
    pub lore_binary_path: String,
    pub auto_watch_dirty: bool,
    pub group_by_folder: bool,
    pub split_text_diff: bool,
    pub prefer_light_mode: bool,
    pub language: String,
    pub update_prefs: UpdatePrefs,
}

impl Default for LoreCraftConfig {
    fn default() -> Self {
        let user = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "researcher".to_owned());
        Self {
            recent_repos: Vec::new(),
            default_identity: format!("{user}@local"),
            lore_binary_path: String::new(),
            auto_watch_dirty: true,
            group_by_folder: true,
            split_text_diff: true,
            prefer_light_mode: true,
            language: "system".to_owned(),
            update_prefs: UpdatePrefs::default(),
        }
    }
}

impl LoreCraftConfig {
    /// Adds `repo_dir` to the top of `recent_repos`, deduplicating and capping length.
    pub fn record_recent_repo(&mut self, repo_dir: &Path) {
        self.recent_repos.retain(|p| p != repo_dir);
        self.recent_repos.insert(0, repo_dir.to_path_buf());
        self.recent_repos.truncate(MAX_RECENT_REPOS);
    }

    /// Returns the configured explicit `lore` path if non-empty.
    #[must_use]
    pub fn explicit_lore_path(&self) -> Option<PathBuf> {
        let trimmed = self.lore_binary_path.trim();
        (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
    }
}

/// Default config file path inside the OS user config directory.
#[must_use]
pub fn default_config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("lorecraft").join("config.json"))
}

/// Loads persisted config or returns defaults when absent/invalid.
#[must_use]
pub fn load_config(path: &Path) -> LoreCraftConfig {
    std::fs::read_to_string(path).ok().and_then(|raw| serde_json::from_str::<LoreCraftConfig>(&raw).ok()).unwrap_or_default()
}

/// Saves config atomically via `craft-atomic`.
pub fn save_config(path: &Path, cfg: &LoreCraftConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("failed to create config dir: {e}"))?;
    }
    let json = serde_json::to_string_pretty(cfg).map_err(|e| format!("serialize config error: {e}"))?;
    craft_atomic::atomic_write(path, json.as_bytes()).map_err(|e| format!("write config error: {e}"))
}

/// Bridges LoreCraft with the shared ArtCraft suite theme store (`craft-theme-store`) so
/// Dark / Light / Contrast changes synchronize cleanly with TextCraft.
pub struct SuiteThemeBridge {
    store: Store,
    defaults: AppDefaults,
    last_revision: u64,
}

impl SuiteThemeBridge {
    /// Opens the shared ArtCraft suite theme store (or an in-memory store for isolated tests).
    #[must_use]
    pub fn open(isolated: bool) -> Self {
        let dir = if isolated { SuiteDir::memory() } else { SuiteDir::resolve(false) };
        let mut store = Store::open(&dir, StoreOptions::new(format!("lorecraft {}", env!("CARGO_PKG_VERSION"))));
        let _ = store.load_selection();
        let default_theme = ThemeId::parse("craft.studio").unwrap_or_else(|_| ThemeId::suite_default());
        let defaults = AppDefaults {
            theme: ThemePair::same(default_theme),
            mode: ModeChoice::Light,
            size: Size::Compact,
            sizes: Default::default(),
            set: ComponentSet::Productivity,
        };
        let last_revision = store.accepted().revision;
        Self { store, defaults, last_revision }
    }

    /// Applies the active suite theme selection onto `env`.
    pub fn apply_to_env(&self, env: &mut RootEnv) {
        let shown = self.store.accepted().suite.with_defaults(&self.defaults);
        env.mode = shown.mode;
        env.contrast = shown.contrast;
        env.density = shown.size;
        let theme_id = match shown.mode {
            ModeChoice::Light | ModeChoice::System => shown.theme.light,
            ModeChoice::Dark => shown.theme.dark,
        };
        env.set_theme(theme_id);
    }

    /// Polls `selection.json` for external updates from sibling ArtCraft apps.
    pub fn sync_from_suite(&mut self, env: &mut RootEnv) -> bool {
        let _ = self.store.load_selection();
        let rev = self.store.accepted().revision;
        if rev != self.last_revision {
            self.last_revision = rev;
            self.apply_to_env(env);
            true
        } else {
            false
        }
    }

    /// Persists a Light / Dark / System mode choice to the suite store.
    pub fn set_mode(&mut self, mode: ModeChoice, env: &mut RootEnv) {
        env.mode = mode;
        let base = self.store.accepted().clone();
        if let Ok(accepted) = self.store.update(&base, SelectionChange::mode(mode)) {
            self.last_revision = accepted.revision;
        }
    }

    /// Persists a Standard / High contrast choice to the suite store.
    pub fn set_contrast(&mut self, contrast: ContrastChoice, env: &mut RootEnv) {
        env.contrast = contrast;
        let base = self.store.accepted().clone();
        if let Ok(accepted) = self.store.update(&base, SelectionChange::contrast(contrast)) {
            self.last_revision = accepted.revision;
        }
    }
}
