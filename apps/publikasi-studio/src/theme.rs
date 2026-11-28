//! Tema Publikasi Studio: antarmuka gelap-netral bergaya aplikasi tata letak modern, aksen biru BPS.

use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Visuals};

pub const ACCENT: Color32 = Color32::from_rgb(0x3b, 0x82, 0xf6);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0x1e, 0x33, 0x57);
pub const BPS_CYAN: Color32 = Color32::from_rgb(0x00, 0xae, 0xef);

/// Lapisan latar (dari terdalam ke terluar).
pub const BG_APP: Color32 = Color32::from_rgb(0x16, 0x17, 0x1a);
pub const BG_BAR: Color32 = Color32::from_rgb(0x1c, 0x1d, 0x21);
pub const BG_PANEL: Color32 = Color32::from_rgb(0x1f, 0x21, 0x25);
pub const BG_CARD: Color32 = Color32::from_rgb(0x1f, 0x21, 0x25);
pub const BG_BUTTON: Color32 = Color32::from_rgb(0x2a, 0x2c, 0x31);
pub const BG_FIELD: Color32 = Color32::from_rgb(0x2a, 0x2c, 0x31);
pub const BG_HOVER: Color32 = Color32::from_rgb(0x34, 0x37, 0x3d);
pub const PASTEBOARD: Color32 = Color32::from_rgb(0x2b, 0x2d, 0x31);
pub const LINE: Color32 = Color32::from_rgb(0x2e, 0x31, 0x36);

pub const TEXT: Color32 = Color32::from_rgb(0xec, 0xed, 0xf0);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x8f, 0x95, 0x9e);
pub const OK: Color32 = Color32::from_rgb(0x4c, 0xc3, 0x7a);
pub const WARN: Color32 = Color32::from_rgb(0xf2, 0xb0, 0x3d);
pub const ERR: Color32 = Color32::from_rgb(0xf0, 0x62, 0x5a);

/// Warna penanda di kanvas.
pub const FRAME_EDGE: Color32 = Color32::from_rgba_premultiplied(0x55, 0x8e, 0xd6, 0xb0);
pub const MARGIN_GUIDE: Color32 = Color32::from_rgb(0xd0, 0x5c, 0xe3);
/// Panduan cerdas (seperti hijau/magenta InDesign).
pub const SMART_GUIDE: Color32 = Color32::from_rgb(0xff, 0x2d, 0x92);
pub const SELECT: Color32 = Color32::from_rgb(0x2f, 0x8c, 0xff);

/// Font antarmuka dari sistem (SF Pro di macOS, Segoe UI di Windows, Noto/DejaVu di Linux);
/// font bawaan egui tetap menjadi cadangan glyph.
fn system_fonts(ctx: &egui::Context) {
    let candidates: &[(&str, u32)] = &[
        ("/System/Library/Fonts/SFNS.ttf", 0),
        ("/System/Library/Fonts/HelveticaNeue.ttc", 0),
        ("C:\\Windows\\Fonts\\segoeui.ttf", 0),
        ("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", 0),
        ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
    ];
    let mut fonts = egui::FontDefinitions::default();
    if let Some((bytes, index)) = candidates.iter().find_map(|(p, i)| std::fs::read(p).ok().map(|b| (b, *i))) {
        let mut data = egui::FontData::from_owned(bytes);
        data.index = index;
        fonts.font_data.insert("ps-ui".into(), std::sync::Arc::new(data));
        if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
            list.insert(0, "ps-ui".into());
        }
    }
    // Ikon Phosphor: garis untuk keadaan biasa, isi untuk keadaan aktif.
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    egui_phosphor::add_font_bytes_as_family(&mut fonts, "phosphor-fill", egui_phosphor::Variant::Fill.font_bytes());
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context) {
    system_fonts(ctx);
    let mut style = (*ctx.global_style()).clone();
    let mut v = Visuals::dark();
    v.panel_fill = BG_PANEL;
    v.window_fill = BG_PANEL;
    v.extreme_bg_color = BG_FIELD;
    v.faint_bg_color = BG_BAR;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = ACCENT;
    // Blok teks kontras dan kursor teks tebal agar terlihat di kolom isian (termasuk angka).
    v.selection.bg_fill = ACCENT.gamma_multiply(0.6);
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.text_cursor.stroke = Stroke::new(2.0, Color32::WHITE);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_stroke = Stroke::new(1.0, LINE);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
        w.corner_radius = CornerRadius::same(7);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
    v.widgets.inactive.weak_bg_fill = BG_FIELD;
    v.widgets.inactive.bg_fill = BG_FIELD;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.hovered.weak_bg_fill = BG_HOVER;
    v.widgets.hovered.bg_fill = BG_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x46, 0x4a, 0x52));
    v.widgets.active.weak_bg_fill = ACCENT_SOFT;
    v.widgets.active.bg_fill = ACCENT_SOFT;
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    style.visuals = v;
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.interact_size.y = 28.0;
    style.spacing.combo_height = 360.0;
    style.spacing.menu_margin = Margin::same(8);
    style.spacing.combo_width = 160.0;
    style.spacing.text_edit_width = 180.0;
    style.spacing.icon_spacing = 6.0;
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.floating = true;
    style.text_styles = [
        (TextStyle::Small, FontId::new(10.5, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(13.0, FontFamily::Proportional)),
        (TextStyle::Heading, FontId::new(17.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(11.5, FontFamily::Monospace)),
    ]
    .into();
    // Antarmuka selalu gelap, apa pun mode terang/gelap sistem.
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
}

