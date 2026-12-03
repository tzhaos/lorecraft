//! Thin LoreCraft adapter over shared [`craft_shell_ui`] buttons, chips, centered rows, and modal chrome.

use craft_shell_ui::{
    ButtonSpec as SuiteButtonSpec, ButtonTone as SuiteButtonTone, ChipStyle, centered_row as suite_centered_row, craft_button,
    modal_scrim as suite_modal_scrim, paint_hairline_chip,
};
use egui::{Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::icons::{Icon, paint_icon};
use crate::palette::LorePalette;

/// Visual emphasis variant for [`centered_button`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonTone {
    Primary,
    Secondary,
    AccentSubtle,
    Danger,
    Ghost,
}

/// Configuration for a custom-painted mathematically centered button.
pub struct ButtonSpec<'a> {
    pub label: &'a str,
    pub icon: Option<Icon>,
    pub tone: ButtonTone,
    pub min_width: Option<f32>,
    pub height: f32,
    pub font_size: f32,
    pub enabled: bool,
}

/// Paints a mathematically centered button backed by [`craft_shell_ui::craft_button`].
pub fn centered_button(ui: &mut Ui, spec: &ButtonSpec<'_>, palette: &LorePalette) -> Response {
    let tone = match spec.tone {
        ButtonTone::Primary => SuiteButtonTone::Primary,
        ButtonTone::Secondary => SuiteButtonTone::Secondary,
        ButtonTone::AccentSubtle => SuiteButtonTone::AccentSubtle,
        ButtonTone::Danger => SuiteButtonTone::Danger,
        ButtonTone::Ghost => SuiteButtonTone::Ghost,
    };
    if spec.icon.is_none() {
        return craft_button(
            ui,
            SuiteButtonSpec {
                label: spec.label,
                tone,
                min_width: spec.min_width,
                height: spec.height,
                font_size: spec.font_size,
                enabled: spec.enabled,
            },
            &palette.suite,
        );
    }

    let (fill, hover_fill, stroke_col, hover_stroke, fg, icon_col) = match spec.tone {
        ButtonTone::Primary => (
            if spec.enabled { palette.accent } else { palette.control_fill },
            palette.accent,
            Color32::TRANSPARENT,
            Color32::TRANSPARENT,
            if spec.enabled { palette.on_accent } else { palette.text_muted },
            if spec.enabled { palette.on_accent } else { palette.text_muted },
        ),
        ButtonTone::Secondary => (
            palette.card_bg,
            palette.hover_bg,
            palette.border,
            palette.selected_border,
            if spec.enabled { palette.text } else { palette.text_muted },
            if spec.enabled { palette.text_sec } else { palette.text_muted },
        ),
        ButtonTone::AccentSubtle => (
            palette.accent_soft,
            palette.selected_bg,
            palette.accent_border,
            palette.accent,
            if spec.enabled { palette.accent_text } else { palette.text_muted },
            if spec.enabled { palette.accent_text } else { palette.text_muted },
        ),
        ButtonTone::Danger => (
            palette.del_bg,
            palette.del_bg,
            palette.suite.err_border,
            palette.del_fg,
            if spec.enabled { palette.del_fg } else { palette.text_muted },
            if spec.enabled { palette.del_fg } else { palette.text_muted },
        ),
        ButtonTone::Ghost => (
            Color32::TRANSPARENT,
            palette.hover_bg,
            Color32::TRANSPARENT,
            palette.border,
            if spec.enabled { palette.text_sec } else { palette.text_muted },
            if spec.enabled { palette.text_sec } else { palette.text_muted },
        ),
    };

    let galley = ui.painter().layout_no_wrap(spec.label.to_owned(), FontId::proportional(spec.font_size), fg);
    let icon_sz = if spec.height <= 26.0 { 12.0 } else { 13.5 };
    let content_w = galley.size().x + icon_sz + 6.0;
    let h_pad = if spec.height <= 26.0 { 10.0 } else { 14.0 };
    let natural_w = (content_w + h_pad * 2.0).ceil();
    let final_w = spec.min_width.map_or(natural_w, |m| m.max(natural_w));

    let sense = if spec.enabled { Sense::click() } else { Sense::hover() };
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(final_w, spec.height), sense);
    if spec.enabled && resp.hovered() {
        resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    }

    let p = ui.painter();
    let bg = if spec.enabled && resp.hovered() { hover_fill } else { fill };
    let st = if spec.enabled && resp.hovered() { hover_stroke } else { stroke_col };
    if bg != Color32::TRANSPARENT {
        p.rect_filled(rect, CornerRadius::same(6), bg);
    }
    if st != Color32::TRANSPARENT {
        p.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, st), StrokeKind::Inside);
    }
    let start_x = (rect.center().x - content_w * 0.5).round();
    if let Some(ic) = spec.icon {
        let icon_rect = Rect::from_min_size(Pos2::new(start_x, (rect.center().y - icon_sz * 0.5).round()), Vec2::splat(icon_sz));
        paint_icon(p, icon_rect, ic, icon_col);
    }
    p.galley(Pos2::new(start_x + icon_sz + 6.0, (rect.center().y - galley.size().y * 0.5).round()), galley, fg);
    resp
}

/// Primary accent CTA button, centered horizontally and vertically.
pub fn primary_button(ui: &mut Ui, label: &str, min_width: Option<f32>, height: f32, enabled: bool, palette: &LorePalette) -> Response {
    centered_button(ui, &ButtonSpec { label, icon: None, tone: ButtonTone::Primary, min_width, height, font_size: 11.5, enabled }, palette)
}

/// Secondary outlined button, centered horizontally and vertically.
pub fn secondary_button(ui: &mut Ui, label: &str, min_width: Option<f32>, height: f32, enabled: bool, palette: &LorePalette) -> Response {
    centered_button(ui, &ButtonSpec { label, icon: None, tone: ButtonTone::Secondary, min_width, height, font_size: 11.5, enabled }, palette)
}

/// Compact secondary button, centered and outlined.
pub fn compact_button(ui: &mut Ui, label: &str, min_width: Option<f32>, palette: &LorePalette) -> Response {
    centered_button(
        ui,
        &ButtonSpec { label, icon: None, tone: ButtonTone::Secondary, min_width, height: 24.0, font_size: 11.0, enabled: true },
        palette,
    )
}

/// Compact subtle-accent button (e.g. Merge / Restore / preset chips), centered and outlined.
pub fn accent_subtle_button(ui: &mut Ui, label: &str, min_width: Option<f32>, height: f32, palette: &LorePalette) -> Response {
    centered_button(ui, &ButtonSpec { label, icon: None, tone: ButtonTone::AccentSubtle, min_width, height, font_size: 11.0, enabled: true }, palette)
}

/// Destructive / Stop action button, centered and outlined.
pub fn danger_button(ui: &mut Ui, label: &str, min_width: Option<f32>, height: f32, enabled: bool, palette: &LorePalette) -> Response {
    centered_button(ui, &ButtonSpec { label, icon: None, tone: ButtonTone::Danger, min_width, height, font_size: 11.5, enabled }, palette)
}

/// Renders a full-viewport dim modal scrim at `Order::Middle` via [`craft_shell_ui::modal_scrim`].
pub fn modal_scrim(ctx: &egui::Context, id_salt: &str, palette: &LorePalette) -> bool {
    suite_modal_scrim(ctx, id_salt, &palette.suite)
}

/// Renders a clean custom modal header bar with optional icon, title, clipped subtitle, and vector `×` close button.
pub fn modal_header(ui: &mut Ui, icon: Option<Icon>, title: &str, subtitle: Option<&str>, palette: &LorePalette) -> bool {
    let mut close_clicked = false;
    let total_w = ui.available_width();
    let header_h = if subtitle.is_some() { 48.0 } else { 42.0 };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, header_h), Sense::hover());

    let close_r = Rect::from_min_size(Pos2::new(rect.max.x - 32.0, rect.center().y - 13.0), Vec2::splat(26.0));
    let close_resp = ui.interact(close_r, ui.scope_id().with("modal_close_x"), Sense::click());
    if close_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if close_resp.clicked() {
        close_clicked = true;
    }

    let p = ui.painter();
    let mut left_x = rect.min.x + 16.0;
    if let Some(ic) = icon {
        paint_icon(p, Rect::from_min_size(Pos2::new(left_x, rect.center().y - 7.5), Vec2::splat(15.0)), ic, palette.accent_text);
        left_x += 23.0;
    }

    let text_max_x = (close_r.min.x - 10.0).max(left_x + 40.0);
    let title_clip = Rect::from_min_max(Pos2::new(left_x, rect.min.y), Pos2::new(text_max_x, rect.max.y));
    if let Some(sub) = subtitle {
        ui.painter_at(title_clip).text(Pos2::new(left_x, rect.min.y + 8.0), egui::Align2::LEFT_TOP, title, FontId::proportional(13.0), palette.text);
        ui.painter_at(title_clip).text(
            Pos2::new(left_x, rect.min.y + 27.0),
            egui::Align2::LEFT_TOP,
            sub,
            FontId::monospace(10.5),
            palette.text_muted,
        );
    } else {
        ui.painter_at(title_clip).text(
            Pos2::new(left_x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            title,
            FontId::proportional(13.0),
            palette.text,
        );
    }

    if close_resp.hovered() {
        p.rect_filled(close_r, CornerRadius::same(6), palette.hover_bg);
    }
    let c = close_r.center();
    let x_stroke = Stroke::new(1.4, if close_resp.hovered() { palette.text } else { palette.text_muted });
    p.line_segment([Pos2::new(c.x - 4.0, c.y - 4.0), Pos2::new(c.x + 4.0, c.y + 4.0)], x_stroke);
    p.line_segment([Pos2::new(c.x + 4.0, c.y - 4.0), Pos2::new(c.x - 4.0, c.y + 4.0)], x_stroke);

    p.line_segment([Pos2::new(rect.min.x, rect.max.y - 0.5), Pos2::new(rect.max.x, rect.max.y - 0.5)], Stroke::new(1.0, palette.divider));
    close_clicked
}

/// Allocates a full-width horizontal row of fixed `height` via [`craft_shell_ui::centered_row`].
pub fn centered_row<R>(ui: &mut Ui, height: f32, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    suite_centered_row(ui, height, add_contents)
}

/// Paints a crisp centered hairline chip via [`craft_shell_ui::paint_hairline_chip`].
pub fn paint_badge_pill(painter: &egui::Painter, rect: Rect, text: &str, fg: Color32, bg: Color32, mono: bool) {
    let border = Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 52);
    paint_hairline_chip(painter, rect, text, ChipStyle { fg, bg, border, dot: None, mono, font_size: 9.5 });
}
