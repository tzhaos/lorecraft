//! Crisp pixel-aligned vector iconography and custom ArtCraft controls matching `LoreCraft.figcraft`.

use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};

/// Normalized vector icon identifiers matching the LoreCraft FigCraft design system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Repo,
    Branch,
    ChevronDown,
    ChevronRight,
    Search,
    Refresh,
    Folder,
    FileCode,
    FileImg,
    FileBin,
    Table,
    Check,
    Minus,
    Plus,
    Shield,
    Bell,
    Gear,
    Tag,
    Clock,
    Alert,
    Database,
    External,
    Commit,
    Tree,
    List,
    Lock,
    Link,
    Layers,
    Sun,
    Moon,
    Terminal,
}

/// Checkbox visual state supporting Lore Intent Staging partial selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    Unchecked,
    Checked,
    Indeterminate,
}

/// Paints a crisp 1.4px-stroke vector icon centered inside `rect`.
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height());
    let ox = rect.center().x - s * 0.5;
    let oy = rect.center().y - s * 0.5;
    let p = |nx: f32, ny: f32| Pos2::new(ox + nx * s, oy + ny * s);
    let st = Stroke::new((s * 0.105).clamp(1.25, 1.8), color);

    match icon {
        Icon::Repo => {
            // Isometric cube
            let top = p(0.5, 0.08);
            let tl = p(0.12, 0.28);
            let tr = p(0.88, 0.28);
            let mid = p(0.5, 0.48);
            let bl = p(0.12, 0.72);
            let br = p(0.88, 0.72);
            let bot = p(0.5, 0.92);
            painter.line_segment([top, tr], st);
            painter.line_segment([tr, br], st);
            painter.line_segment([br, bot], st);
            painter.line_segment([bot, bl], st);
            painter.line_segment([bl, tl], st);
            painter.line_segment([tl, top], st);
            painter.line_segment([tl, mid], st);
            painter.line_segment([tr, mid], st);
            painter.line_segment([mid, bot], st);
        }
        Icon::Branch => {
            let r = s * 0.13;
            let a = p(0.24, 0.20);
            let b = p(0.76, 0.24);
            let c = p(0.24, 0.80);
            painter.line_segment([Pos2::new(a.x, a.y + r), Pos2::new(c.x, c.y - r)], st);
            painter.line_segment([Pos2::new(b.x, b.y + r), p(0.76, 0.48)], st);
            painter.line_segment([p(0.76, 0.48), Pos2::new(c.x + r, c.y - r * 0.5)], st);
            painter.circle_stroke(a, r, st);
            painter.circle_stroke(b, r, st);
            painter.circle_stroke(c, r, st);
        }
        Icon::ChevronDown => {
            painter.line_segment([p(0.22, 0.36), p(0.50, 0.66)], st);
            painter.line_segment([p(0.50, 0.66), p(0.78, 0.36)], st);
        }
        Icon::ChevronRight => {
            painter.line_segment([p(0.36, 0.22), p(0.66, 0.50)], st);
            painter.line_segment([p(0.66, 0.50), p(0.36, 0.78)], st);
        }
        Icon::Search => {
            painter.circle_stroke(p(0.42, 0.42), s * 0.28, st);
            painter.line_segment([p(0.64, 0.64), p(0.88, 0.88)], st);
        }
        Icon::Refresh => {
            let pts: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let ang = -0.35 + (i as f32 / 14.0) * 5.05;
                    p(0.5 + 0.33 * ang.cos(), 0.5 + 0.33 * ang.sin())
                })
                .collect();
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment([p(0.82, 0.16), p(0.82, 0.38)], st);
            painter.line_segment([p(0.60, 0.38), p(0.82, 0.38)], st);
        }
        Icon::Folder => {
            let pts = vec![p(0.10, 0.22), p(0.42, 0.22), p(0.52, 0.34), p(0.90, 0.34), p(0.90, 0.82), p(0.10, 0.82), p(0.10, 0.22)];
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::FileCode => {
            let pts = vec![p(0.18, 0.10), p(0.62, 0.10), p(0.82, 0.30), p(0.82, 0.90), p(0.18, 0.90), p(0.18, 0.10)];
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment([p(0.40, 0.52), p(0.30, 0.62)], st);
            painter.line_segment([p(0.30, 0.62), p(0.40, 0.72)], st);
            painter.line_segment([p(0.60, 0.52), p(0.70, 0.62)], st);
            painter.line_segment([p(0.70, 0.62), p(0.60, 0.72)], st);
        }
        Icon::FileImg => {
            let box_r = Rect::from_min_max(p(0.10, 0.16), p(0.90, 0.84));
            painter.rect_stroke(box_r, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            painter.line_segment([p(0.18, 0.72), p(0.42, 0.48)], st);
            painter.line_segment([p(0.42, 0.48), p(0.62, 0.66)], st);
            painter.line_segment([p(0.62, 0.66), p(0.74, 0.54)], st);
            painter.line_segment([p(0.74, 0.54), p(0.84, 0.72)], st);
            painter.circle_filled(p(0.32, 0.34), s * 0.07, color);
        }
        Icon::FileBin => {
            let pts = vec![p(0.18, 0.10), p(0.62, 0.10), p(0.82, 0.30), p(0.82, 0.90), p(0.18, 0.90), p(0.18, 0.10)];
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment([p(0.32, 0.52), p(0.68, 0.52)], st);
            painter.line_segment([p(0.32, 0.70), p(0.58, 0.70)], st);
        }
        Icon::Table => {
            let box_r = Rect::from_min_max(p(0.10, 0.14), p(0.90, 0.86));
            painter.rect_stroke(box_r, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            painter.line_segment([p(0.10, 0.38), p(0.90, 0.38)], st);
            painter.line_segment([p(0.10, 0.62), p(0.90, 0.62)], st);
            painter.line_segment([p(0.42, 0.38), p(0.42, 0.86)], st);
            painter.line_segment([p(0.68, 0.38), p(0.68, 0.86)], st);
        }
        Icon::Check => {
            let bold = Stroke::new((s * 0.16).clamp(1.6, 2.2), color);
            painter.line_segment([p(0.18, 0.52), p(0.42, 0.76)], bold);
            painter.line_segment([p(0.42, 0.76), p(0.84, 0.26)], bold);
        }
        Icon::Minus => {
            let bold = Stroke::new((s * 0.16).clamp(1.6, 2.2), color);
            painter.line_segment([p(0.22, 0.50), p(0.78, 0.50)], bold);
        }
        Icon::Plus => {
            painter.line_segment([p(0.50, 0.16), p(0.50, 0.84)], st);
            painter.line_segment([p(0.16, 0.50), p(0.84, 0.50)], st);
        }
        Icon::Shield => {
            let pts = vec![p(0.50, 0.08), p(0.86, 0.24), p(0.86, 0.54), p(0.50, 0.92), p(0.14, 0.54), p(0.14, 0.24), p(0.50, 0.08)];
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment([p(0.34, 0.50), p(0.46, 0.62)], st);
            painter.line_segment([p(0.46, 0.62), p(0.68, 0.38)], st);
        }
        Icon::Bell => {
            let pts = vec![p(0.22, 0.72), p(0.22, 0.42), p(0.34, 0.18), p(0.66, 0.18), p(0.78, 0.42), p(0.78, 0.72)];
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment([p(0.12, 0.74), p(0.88, 0.74)], st);
            painter.circle_filled(p(0.50, 0.86), s * 0.08, color);
        }
        Icon::Gear => {
            painter.circle_stroke(p(0.50, 0.50), s * 0.22, st);
            for i in 0..8 {
                let ang = i as f32 * std::f32::consts::FRAC_PI_4;
                let a = p(0.50 + 0.30 * ang.cos(), 0.50 + 0.30 * ang.sin());
                let b = p(0.50 + 0.44 * ang.cos(), 0.50 + 0.44 * ang.sin());
                painter.line_segment([a, b], st);
            }
        }
        Icon::Tag => {
            let pts = vec![p(0.14, 0.50), p(0.14, 0.14), p(0.50, 0.14), p(0.88, 0.52), p(0.52, 0.88), p(0.14, 0.50)];
            painter.add(egui::Shape::line(pts, st));
            painter.circle_filled(p(0.34, 0.34), s * 0.07, color);
        }
        Icon::Clock => {
            painter.circle_stroke(p(0.50, 0.50), s * 0.38, st);
            painter.line_segment([p(0.50, 0.28), p(0.50, 0.52)], st);
            painter.line_segment([p(0.50, 0.52), p(0.68, 0.62)], st);
        }
        Icon::Alert => {
            let pts = vec![p(0.50, 0.12), p(0.90, 0.86), p(0.10, 0.86), p(0.50, 0.12)];
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment([p(0.50, 0.38), p(0.50, 0.62)], st);
            painter.circle_filled(p(0.50, 0.74), s * 0.06, color);
        }
        Icon::Database => {
            let top_r = Rect::from_center_size(p(0.50, 0.24), Vec2::new(s * 0.68, s * 0.24));
            painter.rect_stroke(top_r, CornerRadius::same((s * 0.12) as u8), st, egui::StrokeKind::Middle);
            painter.line_segment([p(0.16, 0.24), p(0.16, 0.76)], st);
            painter.line_segment([p(0.84, 0.24), p(0.84, 0.76)], st);
            painter.line_segment([p(0.16, 0.52), p(0.84, 0.52)], st);
            painter.line_segment([p(0.16, 0.76), p(0.84, 0.76)], st);
        }
        Icon::External => {
            painter.line_segment([p(0.56, 0.14), p(0.86, 0.14)], st);
            painter.line_segment([p(0.86, 0.14), p(0.86, 0.44)], st);
            painter.line_segment([p(0.46, 0.54), p(0.86, 0.14)], st);
            let pts = vec![p(0.42, 0.24), p(0.16, 0.24), p(0.16, 0.84), p(0.76, 0.84), p(0.76, 0.58)];
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::Commit => {
            painter.line_segment([p(0.08, 0.50), p(0.32, 0.50)], st);
            painter.circle_stroke(p(0.50, 0.50), s * 0.18, st);
            painter.line_segment([p(0.68, 0.50), p(0.92, 0.50)], st);
        }
        Icon::Tree => {
            painter.line_segment([p(0.22, 0.14), p(0.22, 0.78)], st);
            painter.line_segment([p(0.22, 0.34), p(0.50, 0.34)], st);
            painter.line_segment([p(0.22, 0.74), p(0.50, 0.74)], st);
            painter.rect_stroke(Rect::from_min_max(p(0.50, 0.22), p(0.86, 0.46)), CornerRadius::same(2), st, egui::StrokeKind::Middle);
            painter.rect_stroke(Rect::from_min_max(p(0.50, 0.62), p(0.86, 0.86)), CornerRadius::same(2), st, egui::StrokeKind::Middle);
        }
        Icon::List => {
            painter.line_segment([p(0.14, 0.24), p(0.86, 0.24)], st);
            painter.line_segment([p(0.14, 0.50), p(0.86, 0.50)], st);
            painter.line_segment([p(0.14, 0.76), p(0.86, 0.76)], st);
        }
        Icon::Lock => {
            let body = Rect::from_min_max(p(0.20, 0.46), p(0.80, 0.88));
            painter.rect_stroke(body, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            let shackle = vec![p(0.32, 0.46), p(0.32, 0.26), p(0.50, 0.14), p(0.68, 0.26), p(0.68, 0.46)];
            painter.add(egui::Shape::line(shackle, st));
        }
        Icon::Link => {
            painter.line_segment([p(0.36, 0.64), p(0.64, 0.36)], st);
            painter.rect_stroke(Rect::from_min_max(p(0.14, 0.50), p(0.52, 0.86)), CornerRadius::same(4), st, egui::StrokeKind::Middle);
            painter.rect_stroke(Rect::from_min_max(p(0.48, 0.14), p(0.86, 0.50)), CornerRadius::same(4), st, egui::StrokeKind::Middle);
        }
        Icon::Layers => {
            let top = vec![p(0.50, 0.12), p(0.88, 0.34), p(0.50, 0.56), p(0.12, 0.34), p(0.50, 0.12)];
            painter.add(egui::Shape::line(top, st));
            painter.line_segment([p(0.12, 0.56), p(0.50, 0.78)], st);
            painter.line_segment([p(0.50, 0.78), p(0.88, 0.56)], st);
            painter.line_segment([p(0.12, 0.74), p(0.50, 0.94)], st);
            painter.line_segment([p(0.50, 0.94), p(0.88, 0.74)], st);
        }
        Icon::Sun => {
            painter.circle_stroke(p(0.50, 0.50), s * 0.20, st);
            for i in 0..8 {
                let ang = i as f32 * std::f32::consts::FRAC_PI_4;
                painter.line_segment([p(0.50 + 0.32 * ang.cos(), 0.50 + 0.32 * ang.sin()), p(0.50 + 0.45 * ang.cos(), 0.50 + 0.45 * ang.sin())], st);
            }
        }
        Icon::Moon => {
            let pts: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let ang = 0.7 + (i as f32 / 12.0) * 4.4;
                    p(0.52 + 0.34 * ang.cos(), 0.50 + 0.34 * ang.sin())
                })
                .collect();
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::Terminal => {
            painter.rect_stroke(Rect::from_min_max(p(0.10, 0.16), p(0.90, 0.84)), CornerRadius::same(2), st, egui::StrokeKind::Middle);
            painter.line_segment([p(0.26, 0.38), p(0.44, 0.52)], st);
            painter.line_segment([p(0.44, 0.52), p(0.26, 0.66)], st);
            painter.line_segment([p(0.52, 0.66), p(0.74, 0.66)], st);
        }
    }
}

/// Allocates a compact square icon space and paints `icon`.
pub fn ui_icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(ui.painter(), rect, icon, color);
}

/// Renders a crisp 15×15 rounded ArtCraft Indigo checkbox matching `D01` / `L01`.
pub fn intent_checkbox(ui: &mut Ui, state: CheckState, accent: Color32, input_bg: Color32, border: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::click());
    let painter = ui.painter();
    match state {
        CheckState::Checked | CheckState::Indeterminate => {
            painter.rect_filled(rect, CornerRadius::same(4), accent);
            let sym = if state == CheckState::Checked { Icon::Check } else { Icon::Minus };
            paint_icon(painter, rect.shrink(2.0), sym, Color32::WHITE);
        }
        CheckState::Unchecked => {
            painter.rect_filled(rect, CornerRadius::same(4), input_bg);
            let stroke_col = if resp.hovered() { accent } else { border };
            painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.2, stroke_col), egui::StrokeKind::Inside);
        }
    }
    resp
}
