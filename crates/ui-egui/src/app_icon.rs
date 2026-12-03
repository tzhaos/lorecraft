//! Embedded LoreCraft Scheme B (Soft Mist Periwinkle) runtime window icon and simplified 32px title-bar icon.

use std::sync::Arc;

use egui::{ColorImage, Context, IconData, TextureHandle, TextureOptions, ViewportCommand};

/// Embedded 256×256 PNG application icon (Scheme B) for OS window / taskbar (`ICON_BIG`).
pub const APP_ICON_PNG_256: &[u8] = include_bytes!("../../../assets/app-icon/lorecraft-256.png");
/// Embedded 32×32 simplified Scheme B PNG icon for crisp small title-bar & tray rendering.
pub const APP_ICON_PNG_32: &[u8] = include_bytes!("../../../assets/app-icon/lorecraft-32.png");

const ICON_INSTALLED_KEY: &str = "lorecraft_window_icon_installed";

/// Installs the 256×256 RGBA window icon once on the active viewport.
pub fn ensure_window_icon_installed(ctx: &Context) {
    let id = egui::Id::NULL.with(ICON_INSTALLED_KEY);
    if ctx.data(|d| d.get_temp::<bool>(id).unwrap_or(false)) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(id, true));
    if let Some(icon) = decode_embedded_icon() {
        ctx.send_viewport_cmd(ViewportCommand::Icon(Some(Arc::new(icon))));
    }
}

/// Decodes the embedded 256×256 PNG into `egui::IconData`.
#[must_use]
pub fn decode_embedded_icon() -> Option<IconData> {
    decode_png_rgba(APP_ICON_PNG_256).map(|(rgba, width, height)| IconData { rgba, width, height })
}

/// Uploads the simplified 32×32 Scheme B icon as an `egui::TextureHandle` for the integrated title bar.
#[must_use]
pub fn load_small_logo_texture(ctx: &Context) -> Option<TextureHandle> {
    let (rgba, w, h) = decode_png_rgba(APP_ICON_PNG_32)?;
    let image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
    Some(ctx.load_texture("lorecraft_small_logo", image, TextureOptions::LINEAR))
}

/// Uploads the 256×256 Scheme B hero icon as an `egui::TextureHandle` for the onboarding welcome hub.
#[must_use]
pub fn load_hero_logo_texture(ctx: &Context) -> Option<TextureHandle> {
    let (rgba, w, h) = decode_png_rgba(APP_ICON_PNG_256)?;
    let image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
    Some(ctx.load_texture("lorecraft_hero_logo", image, TextureOptions::LINEAR))
}

fn decode_png_rgba(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let buf_size = reader.output_buffer_size()?;
    let mut buf = vec![0u8; buf_size];
    let info = reader.next_frame(&mut buf).ok()?;
    let raw = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in raw.as_chunks::<3>().0 {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        _ => return None,
    };
    Some((rgba, info.width, info.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_icons_decode_cleanly() {
        let big = decode_embedded_icon().expect("256px icon");
        assert_eq!(big.width, 256);
        assert_eq!(big.height, 256);
        let (_, sw, sh) = decode_png_rgba(APP_ICON_PNG_32).expect("32px small icon");
        assert_eq!(sw, 32);
        assert_eq!(sh, 32);
    }
}
