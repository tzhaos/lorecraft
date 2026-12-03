//! Exact dual-theme semantic palette aligned 1:1 with `LoreCraft.figcraft` (`DARK` & `LIGHT` tokens).

use craft_theme::{Rgba, Tokens};
use craft_ui::runtime::env::Env;
use egui::{Color32, CornerRadius, Stroke, Visuals};
use lorecraft_backend::ChangeAction;

/// Converts a `craft-theme` [`Rgba`] value to `egui::Color32`.
#[must_use]
pub fn to_color32(c: Rgba) -> Color32 {
    let [r, g, b, a] = c.0;
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// Complete resolved semantic palette matching `B02 / D01 / L01` tokens verbatim.
#[derive(Clone, Copy, Debug)]
pub struct LorePalette {
    pub is_dark: bool,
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
    /// Dedicated Lore Native Metadata KV chip palette (soft violet).
    pub meta_fg: Color32,
    pub meta_bg: Color32,
    pub meta_border: Color32,
    /// Lightweight syntax-highlight colors for code diff readability (`D01`/`L01`).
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

    /// Signature dark graphite chrome palette (`#1A1A1E`) matching Dark mode, used for the top
    /// titlebar across both Light and Dark themes.
    #[must_use]
    pub fn chrome_dark(ui: &egui::Ui) -> Self {
        let env = Env::of(ui);
        Self::from_tokens(env.tokens.tokens(), true)
    }

    /// Resolves refined Neutral Graphite Dark / Studio Light tokens.
    #[must_use]
    pub fn from_tokens(_tokens: &Tokens, is_dark: bool) -> Self {
        if is_dark {
            Self {
                is_dark: true,
                canvas_bg: Color32::from_rgb(0x13, 0x13, 0x16),
                sidebar_bg: Color32::from_rgb(0x18, 0x18, 0x1C),
                chrome_bg: Color32::from_rgb(0x1A, 0x1A, 0x1E),
                chrome_elev: Color32::from_rgb(0x24, 0x24, 0x2A),
                card_bg: Color32::from_rgb(0x1B, 0x1B, 0x20),
                card_header: Color32::from_rgb(0x21, 0x21, 0x27),
                input_bg: Color32::from_rgb(0x14, 0x14, 0x18),
                control_fill: Color32::from_rgb(0x23, 0x23, 0x29),
                hover_bg: Color32::from_rgb(0x27, 0x27, 0x2F),
                selected_bg: Color32::from_rgb(0x22, 0x23, 0x2B),
                selected_border: Color32::from_rgb(0x34, 0x36, 0x42),
                border: Color32::from_rgb(0x2A, 0x2A, 0x32),
                divider: Color32::from_rgb(0x22, 0x22, 0x28),
                text: Color32::from_rgb(0xEC, 0xEC, 0xF0),
                text_sec: Color32::from_rgb(0x9A, 0x9A, 0xA6),
                text_muted: Color32::from_rgb(0x66, 0x66, 0x72),
                accent: Color32::from_rgb(0x4B, 0x63, 0xB8),
                accent_text: Color32::from_rgb(0x8C, 0xA3, 0xE8),
                accent_soft: Color32::from_rgba_unmultiplied(0x4B, 0x63, 0xB8, 0x28),
                accent_border: Color32::from_rgb(0x3E, 0x52, 0x96),
                on_accent: Color32::WHITE,
                optical_bg: Color32::from_rgb(0x0C, 0x0C, 0x0E),
                add_fg: Color32::from_rgb(0x62, 0xBD, 0x8E),
                add_bg: Color32::from_rgb(0x16, 0x26, 0x1E),
                mod_fg: Color32::from_rgb(0xCF, 0xA0, 0x5E),
                mod_bg: Color32::from_rgb(0x26, 0x20, 0x16),
                del_fg: Color32::from_rgb(0xDF, 0x77, 0x7A),
                del_bg: Color32::from_rgb(0x2B, 0x18, 0x1A),
                ren_fg: Color32::from_rgb(0x7D, 0xAA, 0xD8),
                ren_bg: Color32::from_rgb(0x18, 0x23, 0x30),
                conflict_fg: Color32::from_rgb(0xD9, 0x8E, 0x5F),
                conflict_bg: Color32::from_rgb(0x2B, 0x1D, 0x15),
                conflict_border: Color32::from_rgb(0x5E, 0x3C, 0x28),
                meta_fg: Color32::from_rgb(0x9E, 0xA2, 0xAE),
                meta_bg: Color32::from_rgb(0x22, 0x23, 0x29),
                meta_border: Color32::from_rgb(0x32, 0x34, 0x3D),
                syn_kw: Color32::from_rgb(0x7C, 0xB4, 0xF5),
                syn_str: Color32::from_rgb(0x7E, 0xDF, 0x97),
                syn_num: Color32::from_rgb(0xEE, 0xBF, 0x5B),
                syn_fn: Color32::from_rgb(0xB4, 0x9B, 0xEA),
                syn_cmt: Color32::from_rgb(0x66, 0x66, 0x74),
            }
        } else {
            Self {
                is_dark: false,
                canvas_bg: Color32::WHITE,
                sidebar_bg: Color32::from_rgb(0xF5, 0xF7, 0xFA),
                chrome_bg: Color32::from_rgb(0xEC, 0xEF, 0xF5),
                chrome_elev: Color32::WHITE,
                card_bg: Color32::WHITE,
                card_header: Color32::from_rgb(0xF7, 0xF9, 0xFC),
                input_bg: Color32::from_rgb(0xF1, 0xF4, 0xF9),
                control_fill: Color32::WHITE,
                hover_bg: Color32::from_rgb(0xE7, 0xEC, 0xF4),
                selected_bg: Color32::from_rgb(0xE9, 0xEF, 0xFC),
                selected_border: Color32::from_rgb(0x9B, 0xB2, 0xE8),
                border: Color32::from_rgb(0xD5, 0xDC, 0xE8),
                divider: Color32::from_rgb(0xE5, 0xEA, 0xF2),
                text: Color32::from_rgb(0x18, 0x1C, 0x24),
                text_sec: Color32::from_rgb(0x4E, 0x57, 0x68),
                text_muted: Color32::from_rgb(0x7A, 0x84, 0x99),
                accent: Color32::from_rgb(0x2B, 0x45, 0x8F),
                accent_text: Color32::from_rgb(0x2B, 0x45, 0x8F),
                accent_soft: Color32::from_rgba_unmultiplied(0x2B, 0x45, 0x8F, 0x1A),
                accent_border: Color32::from_rgb(0x9B, 0xB2, 0xE8),
                on_accent: Color32::WHITE,
                optical_bg: Color32::from_rgb(0x16, 0x18, 0x1D),
                add_fg: Color32::from_rgb(0x1D, 0x6B, 0x48),
                add_bg: Color32::from_rgb(0xEA, 0xF4, 0xEF),
                mod_fg: Color32::from_rgb(0x8A, 0x5A, 0x1C),
                mod_bg: Color32::from_rgb(0xF6, 0xF0, 0xE4),
                del_fg: Color32::from_rgb(0xA6, 0x34, 0x37),
                del_bg: Color32::from_rgb(0xF8, 0xEC, 0xEC),
                ren_fg: Color32::from_rgb(0x2E, 0x5A, 0x88),
                ren_bg: Color32::from_rgb(0xED, 0xF3, 0xF9),
                conflict_fg: Color32::from_rgb(0x9E, 0x4E, 0x1F),
                conflict_bg: Color32::from_rgb(0xFA, 0xF0, 0xE8),
                conflict_border: Color32::from_rgb(0xDF, 0xBC, 0xA4),
                meta_fg: Color32::from_rgb(0x52, 0x58, 0x66),
                meta_bg: Color32::from_rgb(0xF2, 0xF4, 0xF8),
                meta_border: Color32::from_rgb(0xD8, 0xDD, 0xE6),
                syn_kw: Color32::from_rgb(0x1A, 0x56, 0xB0),
                syn_str: Color32::from_rgb(0x18, 0x79, 0x4E),
                syn_num: Color32::from_rgb(0xA1, 0x5C, 0x00),
                syn_fn: Color32::from_rgb(0x6E, 0x3E, 0xC4),
                syn_cmt: Color32::from_rgb(0x7A, 0x84, 0x99),
            }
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

    /// Synchronizes `egui::Visuals` with the active LoreCraft palette.
    pub fn apply_visuals(&self, ctx: &egui::Context) {
        let mut v = if self.is_dark { Visuals::dark() } else { Visuals::light() };
        v.panel_fill = self.canvas_bg;
        v.window_fill = self.card_bg;
        v.window_stroke = Stroke::new(1.0, self.border);
        v.window_corner_radius = CornerRadius::same(10);
        v.extreme_bg_color = self.input_bg;
        v.faint_bg_color = self.sidebar_bg;
        v.selection.bg_fill = self.selected_bg;
        v.selection.stroke = Stroke::new(1.0, self.selected_border);
        v.widgets.noninteractive.bg_fill = self.card_bg;
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.divider);
        v.widgets.inactive.bg_fill = self.chrome_elev;
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, self.border);
        v.widgets.hovered.bg_fill = self.hover_bg;
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, self.text);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, self.selected_border);
        v.widgets.active.bg_fill = self.selected_bg;
        v.widgets.active.fg_stroke = Stroke::new(1.0, self.text);
        v.widgets.active.bg_stroke = Stroke::new(1.0, self.accent);
        ctx.set_visuals(v);
        let theme = if self.is_dark { egui::Theme::Dark } else { egui::Theme::Light };
        ctx.style_mut_of(theme, |s| {
            s.interaction.selectable_labels = true;
        });
    }
}
