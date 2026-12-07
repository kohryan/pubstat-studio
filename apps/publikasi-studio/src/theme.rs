//! Tema Pusaka Studio: antarmuka gelap-netral bergaya aplikasi tata letak modern, aksen biru BPS.

use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Visuals};

/// Skala antarmuka standar; zoom dokumen diatur secara terpisah.
pub const UI_SCALE: f32 = 1.0;

/// Pilihan Tampilan › Ukuran antarmuka (kali [`UI_SCALE`]).
pub const UI_SIZES: [(&str, f32); 4] = [("Kecil (90%)", 0.9), ("Standar (100%)", 1.0), ("Besar (115%)", 1.15), ("Sangat besar (130%)", 1.3)];

pub const ACCENT: Color32 = Color32::from_rgb(0x28, 0x69, 0xc7);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0x1d, 0x35, 0x57);
pub const BPS_CYAN: Color32 = Color32::from_rgb(0x00, 0xae, 0xef);

/// Lapisan latar (dari terdalam ke terluar).
pub const BG_APP: Color32 = Color32::from_rgb(0x14, 0x15, 0x18);
pub const BG_BAR: Color32 = Color32::from_rgb(0x1a, 0x1c, 0x20);
pub const BG_PANEL: Color32 = Color32::from_rgb(0x20, 0x22, 0x26);
pub const BG_CARD: Color32 = Color32::from_rgb(0x20, 0x22, 0x26);
pub const BG_BUTTON: Color32 = Color32::from_rgb(0x2b, 0x2e, 0x34);
pub const BG_FIELD: Color32 = Color32::from_rgb(0x15, 0x17, 0x1b);
pub const BG_HOVER: Color32 = Color32::from_rgb(0x34, 0x39, 0x41);
pub const PASTEBOARD: Color32 = Color32::from_rgb(0x0d, 0x0f, 0x12);
pub const LINE: Color32 = Color32::from_rgb(0x34, 0x38, 0x40);

pub const TEXT: Color32 = Color32::from_rgb(0xe4, 0xe7, 0xec);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0xa0, 0xa8, 0xb3);
pub const OK: Color32 = Color32::from_rgb(0x4c, 0xc3, 0x7a);
pub const WARN: Color32 = Color32::from_rgb(0xf2, 0xb0, 0x3d);
pub const ERR: Color32 = Color32::from_rgb(0xf0, 0x62, 0x5a);

/// Warna penanda di kanvas.
pub const FRAME_EDGE: Color32 = Color32::from_rgba_premultiplied(0x55, 0x8e, 0xd6, 0xb0);
pub const MARGIN_GUIDE: Color32 = Color32::from_rgb(0xd0, 0x5c, 0xe3);
/// Panduan cerdas (seperti hijau/magenta InDesign).
pub const SMART_GUIDE: Color32 = Color32::from_rgb(0xff, 0x2d, 0x92);
pub const SELECT: Color32 = Color32::from_rgb(0x2f, 0x8c, 0xff);

/// Bobot antarmuka dipisahkan dari font isi dokumen.
pub fn bold() -> FontFamily { FontFamily::Name("ps-bold".into()) }
pub fn medium() -> FontFamily { FontFamily::Name("ps-medium".into()) }

/// Helvetica Neue di macOS, Segoe UI di Windows; Lato tertanam menjadi cadangan portabel.
fn ui_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let regular = include_bytes!("../assets/fonts/lato/Lato-Regular.ttf");
    let bold_bytes = include_bytes!("../assets/fonts/lato/Lato-Bold.ttf");
    for (name, bytes) in [("ui-regular", regular.as_slice()), ("ui-medium", bold_bytes.as_slice()), ("ui-bold", bold_bytes.as_slice())] {
        fonts.font_data.insert(name.into(), std::sync::Arc::new(egui::FontData::from_static(bytes)));
    }
    let system = if cfg!(target_os = "macos") {
        std::fs::read("/System/Library/Fonts/HelveticaNeue.ttc").ok().map(|data| (data, [0, 10, 1]))
    } else if cfg!(target_os = "windows") {
        None
    } else {
        std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf").ok().map(|data| (data, [0, 0, 0]))
    };
    for (i, name) in ["ui-regular", "ui-medium", "ui-bold"].iter().enumerate() {
        let face = if let Some((data, indices)) = &system {
            let mut face = egui::FontData::from_owned(data.clone());
            face.index = indices[i];
            Some(face)
        } else if cfg!(target_os = "windows") {
            let file = if i == 0 { r"C:\Windows\Fonts\segoeui.ttf" } else { r"C:\Windows\Fonts\segoeuib.ttf" };
            std::fs::read(file).ok().map(egui::FontData::from_owned)
        } else { None };
        if let Some(face) = face { fonts.font_data.insert((*name).into(), std::sync::Arc::new(face)); }
    }
    let base = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (family, primary) in [(FontFamily::Proportional, "ui-regular"), (medium(), "ui-medium"), (bold(), "ui-bold")] {
        let mut list = vec![primary.to_string()];
        list.extend(base.iter().cloned());
        fonts.families.insert(family, list);
    }
    // Ikon Phosphor: garis untuk keadaan biasa, isi untuk keadaan aktif.
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    egui_phosphor::add_font_bytes_as_family(&mut fonts, "phosphor-fill", egui_phosphor::Variant::Fill.font_bytes());
    // Ikon juga tersedia di keluarga tebal/medium (RichText tegas yang memuat ikon).
    for fam in [medium(), bold()] {
        if let Some(list) = fonts.families.get_mut(&fam) {
            list.push("phosphor".into());
        }
    }
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context) {
    ui_fonts(ctx);
    // ⌘+/⌘−/⌘0 untuk zoom dokumen (seperti InDesign), bukan zoom antarmuka.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.set_zoom_factor(UI_SCALE);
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
    v.window_corner_radius = CornerRadius::same(3);
    v.menu_corner_radius = CornerRadius::same(2);
    v.window_stroke = Stroke::new(1.0, LINE);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
        w.corner_radius = CornerRadius::same(2);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
    v.widgets.inactive.weak_bg_fill = BG_BUTTON;
    v.widgets.inactive.bg_fill = BG_FIELD;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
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
    style.animation_time = 0.12;
    style.interaction.tooltip_delay = 0.65;
    // Ringkas seperti panel InDesign: kontrol 22 pt, jarak rapat tetapi tidak berdesakan.
    style.spacing.item_spacing = egui::vec2(6.0, 6.0);
    style.spacing.button_padding = egui::vec2(7.0, 3.0);
    style.spacing.interact_size = egui::vec2(36.0, 22.0);
    style.spacing.combo_height = 360.0;
    style.spacing.menu_margin = Margin::same(5);
    style.spacing.combo_width = 130.0;
    style.spacing.text_edit_width = 140.0;
    style.spacing.icon_width = 13.0;
    style.spacing.icon_width_inner = 7.0;
    style.spacing.icon_spacing = 4.0;
    style.spacing.window_margin = Margin::same(10);
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.floating = true;
    style.text_styles = [
        (TextStyle::Small, FontId::new(10.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(11.5, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(11.5, FontFamily::Proportional)),
        (TextStyle::Heading, FontId::new(14.0, medium())),
        (TextStyle::Monospace, FontId::new(10.5, FontFamily::Monospace)),
    ]
    .into();
    // Antarmuka selalu gelap, apa pun mode terang/gelap sistem.
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
}


/// Feedback memakai warna saja: hover tidak mengubah ukuran maupun posisi kontrol.
pub fn hover_fill(ui: &egui::Ui, response: &egui::Response, base: Color32) -> Color32 {
    if response.hovered() && response.enabled() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let hot = response.enabled() && (response.hovered() || response.has_focus());
    let t = ui.ctx().animate_bool_with_time(response.id.with("surface-hover"), hot, 0.12);
    let target = if base == ACCENT { Color32::from_rgb(0x32,0x76,0xd1) } else { BG_HOVER };
    if response.has_focus() {
        ui.painter().rect_stroke(response.rect.expand(1.0), 2.0, Stroke::new(1.0, ACCENT), egui::StrokeKind::Inside);
    }
    if response.is_pointer_button_down_on() { return ACCENT_SOFT; }
    egui::lerp(egui::Rgba::from(base)..=egui::Rgba::from(target), t).into()
}
