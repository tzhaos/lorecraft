//! Thin LoreCraft iconography adapter over shared [`craft_icons`].
//!
//! - UI action icons come directly from the official `lucide-icons` font (`craft_icons::paint_lucide`).
//! - File & folder icons come directly from curated MIT-licensed VS Code Material Icon Theme SVGs
//!   (`craft_icons::paint_file_icon`), rendered in crisp full color at physical pixel resolution.

use craft_icons::{LucideIcon, file_icon_for_path, folder_icon_for_name, paint_file_icon, paint_lucide};
use egui::{Color32, CornerRadius, Painter, Rect, Response, Sense, Stroke, Ui, Vec2};

/// Semantic UI icon identifiers mapped 1:1 onto official [`LucideIcon`] glyphs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Repo,
    Branch,
    ChevronLeft,
    ChevronDown,
    ChevronRight,
    Search,
    Refresh,
    RotateCcw,
    Folder,
    FileCode,
    FileImg,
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
    GitMerge,
    Tree,
    List,
    ListFilter,
    Lock,
    Link,
    Layers,
    Sun,
    Moon,
    Terminal,
    Copy,
    Info,
    Maximize2,
    Columns2,
    AlignJustify,
    SlidersHorizontal,
    Grid2x2,
    BookOpen,
    CodeXml,
    Trash2,
    Eye,
}

impl Icon {
    #[must_use]
    pub const fn to_lucide(self) -> LucideIcon {
        match self {
            Self::Repo => LucideIcon::Box,
            Self::Branch => LucideIcon::GitBranch,
            Self::ChevronLeft => LucideIcon::ChevronLeft,
            Self::ChevronDown => LucideIcon::ChevronDown,
            Self::ChevronRight => LucideIcon::ChevronRight,
            Self::Search => LucideIcon::Search,
            Self::Refresh => LucideIcon::RefreshCw,
            Self::RotateCcw => LucideIcon::RotateCcw,
            Self::Folder => LucideIcon::Folder,
            Self::FileCode => LucideIcon::FileCode,
            Self::FileImg => LucideIcon::Image,
            Self::Table => LucideIcon::Table2,
            Self::Check => LucideIcon::Check,
            Self::Minus => LucideIcon::Minus,
            Self::Plus => LucideIcon::Plus,
            Self::Shield => LucideIcon::ShieldCheck,
            Self::Bell => LucideIcon::Bell,
            Self::Gear => LucideIcon::Settings,
            Self::Tag => LucideIcon::Tag,
            Self::Clock => LucideIcon::Clock,
            Self::Alert => LucideIcon::TriangleAlert,
            Self::Database => LucideIcon::Database,
            Self::External => LucideIcon::ExternalLink,
            Self::Commit => LucideIcon::GitCommitHorizontal,
            Self::GitMerge => LucideIcon::GitMerge,
            Self::Tree => LucideIcon::FolderTree,
            Self::List => LucideIcon::List,
            Self::ListFilter => LucideIcon::ListFilter,
            Self::Lock => LucideIcon::Lock,
            Self::Link => LucideIcon::Link2,
            Self::Layers => LucideIcon::Layers,
            Self::Sun => LucideIcon::Sun,
            Self::Moon => LucideIcon::Moon,
            Self::Terminal => LucideIcon::Terminal,
            Self::Copy => LucideIcon::Copy,
            Self::Info => LucideIcon::Info,
            Self::Maximize2 => LucideIcon::Maximize2,
            Self::Columns2 => LucideIcon::Columns2,
            Self::AlignJustify => LucideIcon::AlignJustify,
            Self::SlidersHorizontal => LucideIcon::SlidersHorizontal,
            Self::Grid2x2 => LucideIcon::Grid2x2,
            Self::BookOpen => LucideIcon::BookOpen,
            Self::CodeXml => LucideIcon::CodeXml,
            Self::Trash2 => LucideIcon::Trash2,
            Self::Eye => LucideIcon::Eye,
        }
    }
}

/// Checkbox visual state supporting Lore Intent Staging partial selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    Unchecked,
    Checked,
    Indeterminate,
}

/// Paints an official Lucide UI icon centered inside `rect` in semantic `color`.
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    paint_lucide(painter, rect, icon.to_lucide(), color);
}

/// Paints the full-color VS Code Material icon matching `path` centered inside `rect`.
pub fn paint_file_icon_for_path(painter: &Painter, rect: Rect, path: &str) {
    paint_file_icon(painter, rect, file_icon_for_path(path));
}

/// Paints the full-color VS Code Material folder icon matching `dir_name` and `open` state.
pub fn paint_folder_icon_for_name(painter: &Painter, rect: Rect, dir_name: &str, open: bool) {
    paint_file_icon(painter, rect, folder_icon_for_name(dir_name, open));
}

/// Allocates a compact square icon space and paints a Lucide UI `icon`.
pub fn ui_icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(ui.painter(), rect, icon, color);
}

/// Allocates a compact square icon space and paints the colorful Material file icon for `path`.
pub fn ui_file_icon(ui: &mut Ui, path: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_file_icon_for_path(ui.painter(), rect, path);
}

/// Allocates a compact square icon space and paints the colorful Material folder icon.
pub fn ui_folder_icon(ui: &mut Ui, dir_name: &str, open: bool, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_folder_icon_for_name(ui.painter(), rect, dir_name, open);
}

/// Renders a crisp 15×15 rounded ArtCraft Indigo checkbox matching `D01` / `L01`.
pub fn intent_checkbox(ui: &mut Ui, state: CheckState, accent: Color32, input_bg: Color32, border: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::click());
    let painter = ui.painter();
    match state {
        CheckState::Checked | CheckState::Indeterminate => {
            painter.rect_filled(rect, CornerRadius::same(4), accent);
            let sym = if state == CheckState::Checked { Icon::Check } else { Icon::Minus };
            paint_icon(painter, rect.shrink(1.5), sym, Color32::WHITE);
        }
        CheckState::Unchecked => {
            painter.rect_filled(rect, CornerRadius::same(4), input_bg);
            let stroke_col = if resp.hovered() { accent } else { border };
            painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.2, stroke_col), egui::StrokeKind::Inside);
        }
    }
    resp
}
