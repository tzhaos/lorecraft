//! Dual-theme semantic palette backed directly by the shared ArtCraft Suite [`CraftPalette`].

use craft_shell_ui::CraftPalette;
use craft_theme::{Rgba, Tokens};
use craft_ui::runtime::env::Env;
use egui::Color32;
use lorecraft_backend::ChangeAction;

/// Converts a `craft-theme` [`Rgba`] value to `egui::Color32`.
#[must_use]
pub fn to_color32(c: Rgba) -> Color32 {
    let [r, g, b, a] = c.0;
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// Complete resolved semantic palette wrapping the canonical suite [`CraftPalette`] (`S01`).
#[derive(Clone, Copy, Debug)]
pub struct LorePalette {
    /// Underlying ArtCraft Suite shared palette (`floor`, `panel`, `panel_hdr`, `chip`, `active_bg`, ...).
    pub suite: CraftPalette,
    pub is_dark: bool,
    pub floor_bg: Color32,
    pub canvas_bg: Color32,
    pub sidebar_bg: Color32,
    pub chrome_bg: Color32,
    pub chrome_elev: Color32,
    pub card_bg: Color32,
    pub card_header: Color32,
    pub input_bg: Color32,
    pub control_fill: Color32,
    pub hover_bg: Color32,
    pub selected_bg: Color32,
    pub selected_border: Color32,
    pub border: Color32,
    pub divider: Color32,
    pub text: Color32,
    pub text_sec: Color32,
    pub text_muted: Color32,
    pub active_bg: Color32,
    pub active_fg: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub accent_soft: Color32,
    pub accent_border: Color32,
    pub on_accent: Color32,
    /// Calibrated dark optical stage used for image diffing in both Dark and Light themes.
    pub optical_bg: Color32,
    pub add_fg: Color32,
    pub add_bg: Color32,
    pub mod_fg: Color32,
    pub mod_bg: Color32,
    pub del_fg: Color32,
    pub del_bg: Color32,
    pub ren_fg: Color32,
    pub ren_bg: Color32,
    pub conflict_fg: Color32,
    pub conflict_bg: Color32,
    pub conflict_border: Color32,
    /// Neutral monochrome metadata chip palette.
    pub meta_fg: Color32,
    pub meta_bg: Color32,
    pub meta_border: Color32,
    pub syn_kw: Color32,
    pub syn_str: Color32,
    pub syn_num: Color32,
    pub syn_fn: Color32,
    pub syn_cmt: Color32,
}

impl LorePalette {
    /// Resolves the active frame palette from `craft-ui` [`Env`].
    #[must_use]
    pub fn resolve_from_ui(ui: &egui::Ui) -> Self {
        let env = Env::of(ui);
        let tokens = env.tokens.tokens();
        let [r, g, b, _] = tokens.color.surface.sunken.0;
        let is_dark = (u16::from(r) + u16::from(g) + u16::from(b)) < 384;
        Self::from_tokens(tokens, is_dark)
    }

    /// Resolves canonical Studio Light / Neutral Graphite Dark tokens from [`CraftPalette`].
    #[must_use]
    pub fn from_tokens(_tokens: &Tokens, is_dark: bool) -> Self {
        let s = CraftPalette::new(is_dark);
        Self {
            suite: s,
            is_dark: s.is_dark,
            floor_bg: s.floor,
            canvas_bg: s.panel,
            sidebar_bg: s.panel,
            chrome_bg: s.panel_hdr,
            chrome_elev: s.panel,
            card_bg: s.panel,
            card_header: s.panel_hdr,
            input_bg: s.chip,
            control_fill: s.chip,
            hover_bg: s.hover,
            selected_bg: s.selected,
            selected_border: s.selected_border,
            border: s.border,
            divider: s.divider,
            text: s.text,
            text_sec: s.text_sec,
            text_muted: s.text_muted,
            active_bg: s.active_bg,
            active_fg: s.active_fg,
            accent: s.accent,
            accent_text: s.accent_text,
            accent_soft: s.accent_soft,
            accent_border: s.accent_border,
            on_accent: s.on_accent,
            optical_bg: s.optical_bg,
            add_fg: s.ok,
            add_bg: s.ok_bg,
            mod_fg: s.warn,
            mod_bg: s.warn_bg,
            del_fg: s.err,
            del_bg: s.err_bg,
            ren_fg: s.info,
            ren_bg: s.info_bg,
            conflict_fg: s.conflict_fg,
            conflict_bg: s.conflict_bg,
            conflict_border: s.conflict_border,
            meta_fg: s.text_sec,
            meta_bg: s.chip,
            meta_border: s.border,
            syn_kw: s.syn_kw,
            syn_str: s.syn_str,
            syn_num: s.syn_num,
            syn_fn: s.syn_fn,
            syn_cmt: s.syn_cmt,
        }
    }

    /// Returns `(foreground, background)` badge colors for a Lore [`ChangeAction`].
    #[must_use]
    pub fn action_colors(&self, action: ChangeAction) -> (Color32, Color32) {
        match action {
            ChangeAction::Add | ChangeAction::Copy => (self.add_fg, self.add_bg),
            ChangeAction::Modify => (self.mod_fg, self.mod_bg),
            ChangeAction::Move => (self.ren_fg, self.ren_bg),
            ChangeAction::Delete => (self.del_fg, self.del_bg),
            ChangeAction::Keep => (self.conflict_fg, self.conflict_bg),
            ChangeAction::Unknown => (self.text_muted, self.control_fill),
        }
    }

    /// Synchronizes `egui::Visuals` with the shared [`CraftPalette`].
    pub fn apply_visuals(&self, ctx: &egui::Context) {
        self.suite.apply_visuals(ctx);
    }
}
