//! Komponen antarmuka Publikasi Studio: kartu bagian, grid properti, kolom angka, tombol segmen,
//! tombol aksi, dan petunjuk — dipakai semua panel agar tampilannya seragam.

use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, Response, RichText, Sense, Ui, vec2};

use crate::icons::{self, Icon};
use crate::theme;

/// Bagian panel yang bisa dilipat: judul kecil bergaris pemisah tipis, isi tanpa kotak.
pub fn card(ui: &mut Ui, title: &str, icon: Option<Icon>, add: impl FnOnce(&mut Ui)) {
    let id = ui.make_persistent_id(("ps-card", title));
    let mut open = ui.data_mut(|d| *d.get_persisted_mut_or(id, true));
    let w = ui.available_width();
    let (sep, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
    ui.painter().rect_filled(sep, 0.0, theme::LINE);
    ui.add_space(8.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 22.0), Sense::click());
    let hovered = resp.hovered();
    let fg = if hovered { theme::TEXT } else { theme::TEXT_DIM };
    let mut x = r.left();
    if let Some(i) = icon {
        icons::paint(ui.painter(), egui::Rect::from_center_size(egui::pos2(x + 8.0, r.center().y), vec2(15.0, 15.0)), i, fg);
        x += 22.0;
    }
    ui.painter().text(egui::pos2(x, r.center().y), egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(12.5), theme::TEXT);
    icons::paint(ui.painter(), egui::Rect::from_center_size(egui::pos2(r.right() - 8.0, r.center().y), vec2(13.0, 13.0)), if open { Icon::CaretDown } else { Icon::CaretRight }, fg);
    if resp.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_persisted(id, open));
    }
    if open {
        ui.add_space(8.0);
        add(ui);
    }
    ui.add_space(14.0);
}

/// Grid dua kolom: label rata kiri, kontrol mengisi sisa lebar.
pub fn grid(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::Grid::new(id).num_columns(2).min_col_width(LABEL_W).spacing([GRID_GAP, 10.0]).show(ui, add);
}

/// Lebar kolom label di grid properti dan jarak ke kolom kontrol.
pub const LABEL_W: f32 = 100.0;
pub const GRID_GAP: f32 = 12.0;

/// Lebar kolom isian di grid properti: sisa lebar panel setelah kolom label, agar kolom teks
/// dan pilihan tidak terpotong atau menempel di tepi panel.
pub fn field_w(ui: &Ui) -> f32 {
    let panel = ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::new("ps-panel-content-w"))).unwrap_or(ui.available_width());
    // Sisakan ruang untuk padding kolom teks (egui menambahkannya di luar lebar yang diminta).
    (panel - LABEL_W - GRID_GAP - 16.0).clamp(110.0, 440.0)
}

pub fn label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(theme::TEXT_DIM));
}

/// Kolom angka dengan satuan; mengembalikan true saat nilainya berubah.
pub fn num(ui: &mut Ui, v: &mut f64, unit: &str, range: std::ops::RangeInclusive<f64>, speed: f64) -> bool {
    let step = (speed * 10.0).clamp(0.1, 10.0);
    number(ui, v, unit, range, step, 1, 88.0)
}

/// Kolom angka yang diketik seperti kolom teks biasa: klik memunculkan kursor dan memblok
/// angkanya, bisa memilih sebagian & mengedit di tengah angka. Enter/keluar kolom = terapkan,
/// Esc = batal, ↑/↓ = tambah/kurangi `step`. Desimal memakai koma.
pub fn number(ui: &mut Ui, v: &mut f64, unit: &str, range: std::ops::RangeInclusive<f64>, step: f64, decimals: usize, width: f32) -> bool {
    let fmt = |n: f64| -> String {
        let s = format!("{:.*}", decimals, n);
        let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
        s.replace('.', ",")
    };
    let parse = |t: &str| -> Option<f64> {
        let t = t.trim().trim_end_matches(|c: char| c.is_alphabetic() || c == '%' || c == '°' || c == ' ').trim();
        // "1.234,5" → 1234,5 (titik ribuan, koma desimal); "12.5" tanpa koma = titik desimal.
        let t = if t.contains(',') { t.replace('.', "").replace(',', ".") } else { t.to_string() };
        t.parse::<f64>().ok()
    };
    let id = ui.next_auto_id();
    let focused = ui.memory(|m| m.has_focus(id));
    let suffix = if unit.is_empty() { String::new() } else { format!(" {unit}") };
    let mut text = if focused { ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| fmt(*v)) } else { format!("{}{suffix}", fmt(*v)) };
    let resp = ui.add_sized(
        [width, 24.0],
        // Lebar total = `width`: padding kolom (2 × 6) termasuk di dalamnya, bukan ditambahkan.
        egui::TextEdit::singleline(&mut text).id(id).horizontal_align(Align::Center).margin(vec2(6.0, 4.0)).desired_width((width - 12.0).max(8.0)),
    );
    let mut changed = false;
    if resp.gained_focus() {
        // Mulai menyunting: angka tanpa satuan, seluruhnya terblok.
        text = fmt(*v);
        if let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), id) {
            let n = text.chars().count();
            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
            st.store(ui.ctx(), id);
        }
    }
    if resp.has_focus() {
        let (up, down) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
        if up || down {
            let base = parse(&text).unwrap_or(*v);
            let n = (base + if up { step } else { -step }).clamp(*range.start(), *range.end());
            text = fmt(n);
            *v = n;
            changed = true;
        }
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    let commit = resp.lost_focus() && !ui.input(|i| i.key_pressed(egui::Key::Escape));
    if commit {
        if let Some(n) = parse(&text) {
            let n = n.clamp(*range.start(), *range.end());
            if (n - *v).abs() > 1e-9 {
                *v = n;
                changed = true;
            }
        }
        ui.data_mut(|d| d.remove::<String>(id));
    } else if resp.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(id));
    }
    changed
}

/// Kolom bilangan bulat (warna RGB, jumlah, dsb.).
pub fn int(ui: &mut Ui, v: &mut f64, unit: &str, range: std::ops::RangeInclusive<f64>, width: f32) -> bool {
    number(ui, v, unit, range, 1.0, 0, width)
}

/// Kelompok tombol bersambung; mengembalikan indeks yang diklik.
pub fn segmented(ui: &mut Ui, items: &[(Seg, &str, bool)]) -> Option<usize> {
    let mut clicked = None;
    Frame::new().fill(theme::BG_FIELD).corner_radius(CornerRadius::same(7)).inner_margin(Margin::same(2)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.horizontal(|ui| {
            for (i, (seg, tip, on)) in items.iter().enumerate() {
                let w = match seg {
                    Seg::Icon(_) => 28.0,
                    Seg::Text(t) => 10.0 + t.chars().count() as f32 * 7.0,
                };
                let (r, resp) = ui.allocate_exact_size(vec2(w, 22.0), Sense::click());
                let bg = if *on {
                    theme::ACCENT
                } else if resp.hovered() {
                    theme::BG_HOVER
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(r, 5.0, bg);
                let fg = if *on { Color32::WHITE } else { theme::TEXT };
                match seg {
                    Seg::Icon(icon) => icons::paint_with(ui.painter(), egui::Rect::from_center_size(r.center(), vec2(16.0, 16.0)), *icon, fg, *on),
                    Seg::Text(t) => {
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *t, egui::FontId::proportional(12.0), fg);
                    }
                }
                if resp.on_hover_text(*tip).clicked() {
                    clicked = Some(i);
                }
            }
        });
    });
    clicked
}

#[derive(Clone, Copy)]
pub enum Seg {
    Icon(Icon),
    Text(&'static str),
}

/// Tombol aksi selebar panel dengan ikon di kiri.
pub fn action(ui: &mut Ui, icon: Icon, text: &str, tip: &str, enabled: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), if enabled { Sense::click() } else { Sense::hover() });
    let bg = if !enabled {
        theme::BG_FIELD
    } else if resp.hovered() {
        theme::BG_HOVER
    } else {
        theme::BG_BUTTON
    };
    ui.painter().rect_filled(r, 7.0, bg);
    let fg = if enabled { theme::TEXT } else { theme::TEXT_DIM.gamma_multiply(0.6) };
    icons::paint(ui.painter(), egui::Rect::from_center_size(r.left_center() + vec2(18.0, 0.0), vec2(16.0, 16.0)), icon, fg);
    ui.painter().text(r.left_center() + vec2(34.0, 0.0), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(12.5), fg);
    resp.on_hover_text(tip)
}

/// Tombol kecil sekunder.
pub fn button(ui: &mut Ui, text: &str, tip: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(text).size(12.0)).fill(theme::BG_BUTTON).min_size(vec2(0.0, 24.0))).on_hover_text(tip).clicked()
}

/// Teks petunjuk redup dengan ikon info.
pub fn hint(ui: &mut Ui, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        icons::small(ui, Icon::Info, theme::TEXT_DIM);
        ui.label(RichText::new(text).size(11.5).color(theme::TEXT_DIM));
    });
}

/// Pilihan dari daftar teks; mengembalikan pilihan baru bila berubah.
pub fn combo(ui: &mut Ui, id: &str, current: &str, items: &[String], width: f32) -> Option<String> {
    let mut out = None;
    egui::ComboBox::from_id_salt(id).selected_text(current).width(width).height(380.0).show_ui(ui, |ui| {
        for it in items {
            if ui.selectable_label(it == current, it).clicked() {
                out = Some(it.clone());
            }
        }
    });
    out
}

/// Baris tombol kanan.
pub fn right(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), add);
}
