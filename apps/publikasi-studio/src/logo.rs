//! Ikon Pubstat Studio: ikon jendela/Dock dan logo di bilah menu & Beranda.
//! Sumber: `packaging/icon/pubstat-studio.svg`, disimpan sebagai piksel RGBA mentah agar tidak
//! perlu pustaka PNG.

use egui::{Color32, ColorImage, Rect, TextureHandle, TextureOptions, pos2};

/// Ikon aplikasi utuh 256 × 256 (dengan bayangan), untuk jendela dan Dock.
const ICON_RGBA: &[u8] = include_bytes!("../../../packaging/icon/pubstat-studio-256.rgba");
/// Kotak membulat saja 128 × 128, untuk logo di dalam aplikasi.
const LOGO_RGBA: &[u8] = include_bytes!("../../../packaging/icon/pubstat-logo-128.rgba");

pub fn window_icon() -> egui::IconData {
    egui::IconData { rgba: ICON_RGBA.to_vec(), width: 256, height: 256 }
}

fn texture(ctx: &egui::Context) -> TextureHandle {
    let id = egui::Id::new("ps-logo-texture");
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return t;
    }
    let t = ctx.load_texture("ps-logo", ColorImage::from_rgba_unmultiplied([128, 128], LOGO_RGBA), TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// Gambar logo di `rect`.
pub fn paint(ui: &egui::Ui, rect: Rect) {
    let t = texture(ui.ctx());
    ui.painter().image(t.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}
