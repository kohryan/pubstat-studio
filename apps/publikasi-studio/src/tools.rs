//! Kotak alat di sisi kiri.

use egui::Ui;


use crate::app::Studio;
use crate::icons::{self, Icon};
use crate::theme;

/// (id alat mesin, ikon, nama, pintasan)
pub const TOOLS: &[(&str, Icon, &str, &str)] = &[
    ("selection", Icon::Select, "Pilih", "V"),
    ("directSelection", Icon::Direct, "Pilih Langsung", "A"),
    ("page", Icon::Page, "Halaman", "⇧P"),
    ("type", Icon::Type, "Teks", "T"),
    ("line", Icon::Line, "Garis", "\\"),
    ("pen", Icon::Pen, "Pena", "P"),
    ("rectangleFrame", Icon::FrameRect, "Bingkai Gambar", "F"),
    ("rectangle", Icon::Rect, "Persegi", "M"),
    ("ellipse", Icon::Ellipse, "Elips", "L"),
    ("eyedropper", Icon::Eyedropper, "Pipet: salin warna/atribut dari objek lain ke objek terpilih", "I"),
    ("hand", Icon::Hand, "Geser Tampilan", "H / Spasi"),
    ("zoom", Icon::Zoom, "Perbesar", "Z"),
];

pub fn show(app: &mut Studio, ui: &mut Ui) {
    egui::Frame::new().fill(theme::BG_PANEL).corner_radius(egui::CornerRadius::same(12)).inner_margin(egui::Margin::symmetric(4, 6)).stroke(egui::Stroke::new(1.0, theme::LINE)).show(ui, |ui| {
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        let current = app.session.tool_id();
        for (i, (id, icon, name, key)) in TOOLS.iter().enumerate() {
            if matches!(i, 3 | 6 | 10) {
                ui.add_space(4.0);
                let r = ui.allocate_space(egui::vec2(28.0, 1.0)).1;
                ui.painter().rect_filled(r, 0.0, theme::LINE);
                ui.add_space(4.0);
            }
            let on = current == *id && !app.canvas.textbox;
            if icons::button(ui, *icon, 36.0, on, &format!("{name} ({key})")).clicked() {
                app.canvas.textbox = false;
                app.session.set_tool(id);
            }
            if *id == "type" && icons::button(ui, Icon::TextBox, 36.0, app.canvas.textbox, "Kotak teks: seret di mana saja untuk membuat textbox baru (⇧T)").clicked() {
                app.canvas.textbox = true;
                app.session.set_tool("selection");
            }
        }
        ui.add_space(8.0);
        let r = ui.allocate_space(egui::vec2(28.0, 1.0)).1;
        ui.painter().rect_filled(r, 0.0, theme::LINE);
        ui.add_space(8.0);
        if icons::button(ui, Icon::Table, 36.0, false, "Sisipkan tabel BPS (atur di panel Tabel)").clicked() {
            let spec = crate::panels::current_table_spec();
            crate::bpstable::insert(app, &spec);
            app.panel = crate::panels::Panel::Table;
        }
        if icons::button(ui, Icon::Image, 36.0, false, "Sisipkan gambar konten: nomor, judul & sumber otomatis (⌘D)").clicked() {
            app.panel = crate::panels::Panel::Image;
            app.place_image();
        }
    });
    });
}
