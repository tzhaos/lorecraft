//! Runtime OS CJK font discovery for crisp Simplified Chinese rendering in both native and
//! offscreen snapshot (`capture_ui`) modes without embedding proprietary font files.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
use egui::{Context, FontData, FontFamily, Id};

#[cfg(windows)]
const CJK_CANDIDATES: &[&str] = &[
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\msyhl.ttc",
    r"C:\Windows\Fonts\Deng.ttf",
    r"C:\Windows\Fonts\simhei.ttf",
    r"C:\Windows\Fonts\simsun.ttc",
];

#[cfg(target_os = "macos")]
const CJK_CANDIDATES: &[&str] = &["/System/Library/Fonts/PingFang.ttc", "/System/Library/Fonts/STHeiti Medium.ttc"];

#[cfg(not(any(windows, target_os = "macos")))]
const CJK_CANDIDATES: &[&str] = &[
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
];

static CJK_FONT_DATA: OnceLock<Option<Arc<FontData>>> = OnceLock::new();
static CJK_WARMUP_STARTED: AtomicBool = AtomicBool::new(false);

fn load_os_cjk_font() -> Option<Arc<FontData>> {
    for path in CJK_CANDIDATES {
        if Path::new(path).exists()
            && let Ok(bytes) = std::fs::read(path)
        {
            return Some(Arc::new(FontData::from_owned(bytes)));
        }
    }
    None
}

/// Synchronously preloads the OS CJK font (used by offscreen screenshot harnesses).
pub fn preload_cjk_sync() {
    let _ = CJK_FONT_DATA.get_or_init(load_os_cjk_font);
}

/// Starts asynchronous OS CJK font warmup on a background thread (non-blocking startup).
pub fn start_cjk_warmup(ctx: Context) {
    if CJK_WARMUP_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(move || {
        let _ = CJK_FONT_DATA.get_or_init(load_os_cjk_font);
        ctx.request_repaint();
    });
}

/// Installs the OS CJK fallback font and bundled Lucide icon font into `ctx` (idempotent per `Context`).
pub fn ensure_cjk_installed(ctx: &Context) {
    craft_icons::ensure_lucide_font_installed(ctx);
    let installed_id = Id::NULL.with("lorecraft_cjk_font_installed");
    let already = ctx.data_mut(|d| d.get_temp::<bool>(installed_id).unwrap_or(false));
    if already {
        return;
    }
    let Some(maybe_font) = CJK_FONT_DATA.get() else {
        start_cjk_warmup(ctx.clone());
        return;
    };
    ctx.data_mut(|d| d.insert_temp(installed_id, true));
    if let Some(font_data) = maybe_font {
        ctx.add_font(FontInsert::new(
            "lorecraft_os_cjk",
            FontData::clone(font_data),
            vec![
                InsertFontFamily { family: FontFamily::Proportional, priority: FontPriority::Lowest },
                InsertFontFamily { family: FontFamily::Monospace, priority: FontPriority::Lowest },
            ],
        ));
    }
}
