//! Shared mathematically centered button, badge, and modal chrome primitives.
//!
//! Avoids `egui::Button`'s layout-dependent text alignment so every CTA, toolbar pill,
//! and dialog action button renders crisply centered regardless of parent layout.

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

/// Paints a mathematically centered button with consistent corner radius, hover state, and icon spacing.
pub fn centered_button(ui: &mut Ui, spec: &ButtonSpec<'_>, palette: &LorePalette) -> Response {
    let font = FontId::proportional(spec.font_size);
    let (fill, hover_fill, stroke_col, hover_stroke, fg, icon_col) = match spec.tone {
        ButtonTone::Primary => {
            if spec.enabled {
                let hover = if palette.is_dark { Color32::from_rgb(0x58, 0x72, 0xCC) } else { Color32::from_rgb(0x23, 0x3A, 0x7A) };
                (palette.accent, hover, Color32::TRANSPARENT, Color32::TRANSPARENT, palette.on_accent, palette.on_accent)
            } else {
                let disabled_bg = if palette.is_dark { Color32::from_rgb(0x2A, 0x2B, 0x33) } else { Color32::from_rgb(0xC5, 0xCC, 0xD8) };
                (disabled_bg, disabled_bg, Color32::TRANSPARENT, Color32::TRANSPARENT, palette.text_muted, palette.text_muted)
            }
        }
        ButtonTone::Secondary => (
            palette.chrome_elev,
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
            palette.del_fg,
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

    let galley = ui.painter().layout_no_wrap(spec.label.to_owned(), font, fg);
    let icon_sz = if spec.height <= 26.0 { 12.0 } else { 13.5 };
    let icon_gap = if spec.icon.is_some() { 6.0 } else { 0.0 };
    let content_w = galley.size().x + if spec.icon.is_some() { icon_sz + icon_gap } else { 0.0 };
    let h_pad = if spec.height <= 26.0 { 10.0 } else { 14.0 };
    let natural_w = (content_w + h_pad * 2.0).ceil();
    let final_w = spec.min_width.map_or(natural_w, |min_w| min_w.max(natural_w));

    let sense = if spec.enabled { Sense::click() } else { Sense::hover() };
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(final_w, spec.height), sense);
    if spec.enabled && resp.hovered() {
        resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    }

    let p = ui.painter();
    let radius = CornerRadius::same(if spec.height <= 26.0 { 6 } else { 7 });
    let bg = if spec.enabled && resp.hovered() { hover_fill } else { fill };
    let st = if spec.enabled && resp.hovered() { hover_stroke } else { stroke_col };
    if bg != Color32::TRANSPARENT {
        p.rect_filled(rect, radius, bg);
    }
    if st != Color32::TRANSPARENT {
        p.rect_stroke(rect, radius, Stroke::new(1.0, st), StrokeKind::Inside);
    }

    let start_x = (rect.center().x - content_w * 0.5).round();
    let mut text_x = start_x;
    if let Some(ic) = spec.icon {
        let icon_rect = Rect::from_min_size(Pos2::new(start_x, (rect.center().y - icon_sz * 0.5).round()), Vec2::splat(icon_sz));
        paint_icon(p, icon_rect, ic, icon_col);
        text_x += icon_sz + icon_gap;
    }
    let text_y = (rect.center().y - galley.size().y * 0.5).round();
    p.galley(Pos2::new(text_x, text_y), galley, fg);

    resp
}

/// Primary accent CTA button, centered horizontally and vertically.
pub fn primary_button(ui: &mut Ui, label: &str, min_width: Option<f32>, height: f32, enabled: bool, palette: &LorePalette) -> Response {
    centered_button(ui, &ButtonSpec { label, icon: None, tone: ButtonTone::Primary, min_width, height, font_size: 12.0, enabled }, palette)
}

/// Secondary outlined button, centered horizontally and vertically.
pub fn secondary_button(ui: &mut Ui, label: &str, min_width: Option<f32>, height: f32, enabled: bool, palette: &LorePalette) -> Response {
    centered_button(ui, &ButtonSpec { label, icon: None, tone: ButtonTone::Secondary, min_width, height, font_size: 12.0, enabled }, palette)
}

/// Compact secondary button (replaces `ui.small_button`), centered and outlined.
pub fn compact_button(ui: &mut Ui, label: &str, min_width: Option<f32>, palette: &LorePalette) -> Response {
    centered_button(
        ui,
        &ButtonSpec { label, icon: None, tone: ButtonTone::Secondary, min_width, height: 24.0, font_size: 11.5, enabled: true },
        palette,
    )
}

/// Compact subtle-accent button (e.g. Merge / preset chips), centered and outlined.
pub fn accent_subtle_button(ui: &mut Ui, label: &str, min_width: Option<f32>, height: f32, palette: &LorePalette) -> Response {
    centered_button(ui, &ButtonSpec { label, icon: None, tone: ButtonTone::AccentSubtle, min_width, height, font_size: 11.5, enabled: true }, palette)
}

/// Destructive / Stop action button, centered and outlined.
pub fn danger_button(ui: &mut Ui, label: &str, min_width: Option<f32>, height: f32, enabled: bool, palette: &LorePalette) -> Response {
    centered_button(ui, &ButtonSpec { label, icon: None, tone: ButtonTone::Danger, min_width, height, font_size: 12.0, enabled }, palette)
}

/// Renders a full-viewport dim modal scrim at `Order::Middle`. Returns `true` if clicked.
pub fn modal_scrim(ctx: &egui::Context, id_salt: &str, palette: &LorePalette) -> bool {
    let mut dismissed = false;
    let screen_rect = ctx.input(|i| i.viewport_rect());
    egui::Area::new(egui::Id::NULL.with(id_salt)).order(egui::Order::Middle).fade_in(false).fixed_pos(screen_rect.min).show(ctx, |ui| {
        let (r, resp) = ui.allocate_exact_size(screen_rect.size(), Sense::click());
        let scrim = if palette.is_dark { Color32::from_black_alpha(132) } else { Color32::from_black_alpha(64) };
        ui.painter().rect_filled(r, 0.0, scrim);
        if resp.clicked() {
            dismissed = true;
        }
    });
    dismissed
}

/// Renders a clean custom modal header bar with optional icon, title, clipped subtitle, and vector `×` close button.
/// Returns `true` if the user clicked the close button.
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
        ui.painter_at(title_clip).text(Pos2::new(left_x, rect.min.y + 8.0), egui::Align2::LEFT_TOP, title, FontId::proportional(13.5), palette.text);
        ui.painter_at(title_clip).text(
            Pos2::new(left_x, rect.min.y + 27.0),
            egui::Align2::LEFT_TOP,
            sub,
            FontId::monospace(11.0),
            palette.text_muted,
        );
    } else {
        ui.painter_at(title_clip).text(
            Pos2::new(left_x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            title,
            FontId::proportional(14.0),
            palette.text,
        );
    }

    if close_resp.hovered() {
        p.rect_filled(close_r, CornerRadius::same(6), palette.hover_bg);
    }
    let c = close_r.center();
    let x_col = if close_resp.hovered() { palette.text } else { palette.text_muted };
    let x_stroke = Stroke::new(1.4, x_col);
    p.line_segment([Pos2::new(c.x - 4.0, c.y - 4.0), Pos2::new(c.x + 4.0, c.y + 4.0)], x_stroke);
    p.line_segment([Pos2::new(c.x + 4.0, c.y - 4.0), Pos2::new(c.x - 4.0, c.y + 4.0)], x_stroke);

    // 1px divider below header
    p.line_segment([Pos2::new(rect.min.x, rect.max.y - 0.5), Pos2::new(rect.max.x, rect.max.y - 0.5)], Stroke::new(1.0, palette.divider));
    close_clicked
}

/// Allocates a full-width horizontal row of fixed `height` where every child (checkbox, icon, label, input,
/// pill, or right-aligned CTA button) shares the exact same mathematical vertical centerline (`height / 2`).
pub fn centered_row<R>(ui: &mut Ui, height: f32, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let w = ui.available_width();
    ui.allocate_ui_with_layout(Vec2::new(w, height), egui::Layout::left_to_right(egui::Align::Center), add_contents).inner
}

/// Paints a crisp centered status badge pill with a restrained tinted hairline border (e.g. `A`, `M`, `D`, `DOCX`).
pub fn paint_badge_pill(painter: &egui::Painter, rect: Rect, text: &str, fg: Color32, bg: Color32, mono: bool) {
    let font = if mono { FontId::monospace(10.0) } else { FontId::proportional(10.0) };
    let g = painter.layout_no_wrap(text.to_owned(), font, fg);
    let border = Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 52);
    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0, border), StrokeKind::Inside);
    painter.galley(Pos2::new((rect.center().x - g.size().x * 0.5).round(), (rect.center().y - g.size().y * 0.5).round()), g, fg);
}
