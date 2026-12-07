//! Komponen antarmuka Pusaka Studio: kartu bagian, grid properti, kolom angka, tombol segmen,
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
    ui.add_space(5.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), open, title));
    let hovered = resp.hovered();
    let fg = if hovered { theme::TEXT } else { theme::TEXT_DIM };
    ui.painter().rect_filled(r, 1.0, theme::hover_fill(ui, &resp, theme::BG_BAR));
    let mut x = r.left() + 7.0;
    if let Some(i) = icon {
        icons::paint(ui.painter(), egui::Rect::from_center_size(egui::pos2(x + 7.0, r.center().y), vec2(13.0, 13.0)), i, fg);
        x += 19.0;
    }
    ui.painter().text(egui::pos2(x, r.center().y), egui::Align2::LEFT_CENTER, title, egui::FontId::new(11.5, theme::medium()), theme::TEXT);
    icons::paint(ui.painter(), egui::Rect::from_center_size(egui::pos2(r.right() - 10.0, r.center().y), vec2(11.0, 11.0)), if open { Icon::CaretDown } else { Icon::CaretRight }, fg);
    if resp.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_persisted(id, open));
    }
    if open {
        ui.add_space(5.0);
        add(ui);
    }
    ui.add_space(9.0);
}

/// Baris properti dua kolom seperti panel InDesign: label di kolom tetap selebar [`LABEL_W`]
/// (label panjang dibungkus, tidak mendorong kolom), kontrol mengisi sisa lebar baris sehingga
/// tepi kanan semua kolom isian sejajar. Setiap baris diakhiri `ui.end_row()`.
pub fn grid(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    let key = egui::Id::unique("ps-property-grid-width");
    let previous = ui.ctx().data(|d| d.get_temp::<f32>(key));
    let width = (ui.available_width() - LABEL_W - GRID_GAP - 4.0).max(72.0);
    ui.ctx().data_mut(|d| d.insert_temp(key, width));
    egui::Grid::new(id).num_columns(2).max_col_width(width).spacing(vec2(GRID_GAP, 7.0)).show(ui, add);
    ui.ctx().data_mut(|d| {
        if let Some(w) = previous { d.insert_temp(key, w); } else { d.remove::<f32>(key); }
    });
}

/// Lebar kolom label di baris properti dan jarak ke kolom kontrol.
pub const LABEL_W: f32 = 78.0;
pub const GRID_GAP: f32 = 8.0;

/// Lebar kolom isian: di dalam baris [`grid`], sisa lebar baris setelah label (padding kolom
/// teks egui ditambahkan di luar lebar yang diminta, jadi dikurangkan di sini).
pub fn field_w(ui: &Ui) -> f32 {
    ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::unique("ps-property-grid-width")))
        .unwrap_or_else(|| (ui.available_width() - LABEL_W - GRID_GAP).clamp(72.0, 440.0))
}

/// Label baris properti. Di dalam [`grid`]: sel selebar [`LABEL_W`], rata kiri, dibungkus bila
/// panjang. Di luar grid (bilah kontrol): label biasa.
pub fn label(ui: &mut Ui, text: &str) {
    let rich = RichText::new(text).size(11.0).color(theme::TEXT_DIM);
    if ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::unique("ps-property-grid-width"))).is_none() {
        ui.label(rich);
        return;
    }
    let h = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(vec2(LABEL_W, h), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_size(vec2(LABEL_W, h));
        ui.set_max_width(LABEL_W);
        ui.add(egui::Label::new(rich).wrap());
    });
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
        t.parse::<f64>().ok().filter(|n| n.is_finite())
    };
    let id = ui.next_auto_id();
    let focused = ui.memory(|m| m.has_focus(id));
    let suffix = if unit.is_empty() { String::new() } else { format!(" {unit}") };
    // Draft juga diperlukan pada frame klik keluar, ketika fokus sudah pindah ke widget lain.
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| if focused { fmt(*v) } else { format!("{}{suffix}", fmt(*v)) });
    let cancel = focused && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let resp = ui.add_sized(
        [width, 24.0],
        // Lebar total = `width`: padding kolom (2 × 6) termasuk di dalamnya, bukan ditambahkan.
        egui::TextEdit::singleline(&mut text).id(id).horizontal_align(Align::Center).margin(vec2(6.0, 4.0)).desired_width((width - 12.0).max(8.0)),
    );
    let mut changed = false;
    if cancel {
        resp.surrender_focus();
        ui.data_mut(|d| d.remove::<String>(id));
        return false;
    }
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
    let widths: Vec<f32> = items.iter().map(|(seg,_,_)| match seg {
        Seg::Icon(_) => 28.0,
        Seg::Text(text) => ui.painter().layout_no_wrap((*text).into(), egui::FontId::proportional(12.0), theme::TEXT).size().x + 14.0,
    }).collect();
    let available = if ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::unique("ps-property-grid-width"))).is_some() { field_w(ui) } else { ui.available_width() };
    let scale = ((available - 4.0 - items.len().saturating_sub(1) as f32 * 2.0) / widths.iter().sum::<f32>().max(1.0)).clamp(0.1,1.0);
    let mut clicked = None;
    Frame::new().fill(theme::BG_FIELD).corner_radius(CornerRadius::same(2)).inner_margin(Margin::same(2)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.horizontal(|ui| {
            for (i, (seg, tip, on)) in items.iter().enumerate() {
                let w = widths[i] * scale;
                let (r, resp) = ui.allocate_exact_size(vec2(w, 22.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), *on, *tip));
                let bg = theme::hover_fill(ui, &resp, if *on { theme::ACCENT_SOFT } else { Color32::TRANSPARENT });
                ui.painter().rect_filled(r, 1.0, bg);
                let fg = if *on { Color32::WHITE } else { theme::TEXT };
                match seg {
                    Seg::Icon(icon) => icons::paint_with(ui.painter(), egui::Rect::from_center_size(r.center(), vec2(16.0, 16.0)), *icon, fg, *on),
                    Seg::Text(t) => {
                        let mut job = egui::text::LayoutJob::simple((*t).into(), egui::FontId::proportional(12.0), fg, (w - 8.0).max(4.0));
                        job.wrap.max_rows = 1;
                        let galley = ui.fonts_mut(|f| f.layout_job(job));
                        ui.painter().galley(r.center() - galley.size()/2.0, galley, fg);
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
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), if enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    let bg = if enabled { theme::hover_fill(ui, &resp, theme::BG_BUTTON) } else { theme::BG_FIELD };
    ui.painter().rect(r, 2.0, bg, egui::Stroke::new(1.0, theme::LINE), egui::StrokeKind::Inside);
    let fg = if enabled { theme::TEXT } else { theme::TEXT_DIM.gamma_multiply(0.6) };
    icons::paint(ui.painter(), egui::Rect::from_center_size(r.left_center() + vec2(15.0, 0.0), vec2(14.0, 14.0)), icon, fg);
    ui.painter().text(r.left_center() + vec2(29.0, 0.0), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(11.5), fg);
    resp.on_hover_text(tip)
}

/// Tombol kecil sekunder.
pub fn button(ui: &mut Ui, text: &str, tip: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(text).size(11.5)).min_size(vec2(0.0, 20.0))).on_hover_text(tip).clicked()
}

/// Teks petunjuk redup dengan ikon info.
pub fn hint(ui: &mut Ui, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        icons::small(ui, Icon::Info, theme::TEXT_DIM);
        ui.label(RichText::new(text).size(10.5).color(theme::TEXT_DIM));
    });
}

/// Pilihan dari daftar teks; mengembalikan pilihan baru bila berubah.
pub fn combo(ui: &mut Ui, id: &str, current: &str, items: &[String], width: f32) -> Option<String> {
    let width = if ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::unique("ps-property-grid-width"))).is_some() { field_w(ui) } else { width };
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

/// Pilihan font dengan pencarian nama; Enter menerapkan hasil yang cocok.
pub fn font_combo(ui: &mut Ui, id: &str, current: &str, items: &[String], width: f32) -> Option<String> {
    let width = if ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::unique("ps-property-grid-width"))).is_some() { field_w(ui) } else { width };
    let state_id = ui.make_persistent_id((id, "search"));
    let was_open = ui.data(|d| d.get_temp::<bool>(state_id.with("open"))).unwrap_or(false);
    let mut query = if was_open { ui.data(|d| d.get_temp::<String>(state_id)).unwrap_or_default() } else { String::new() };
    // Menu menangani Enter lebih dahulu; ambil tombolnya untuk memilih hasil pencarian.
    let enter = ui.memory(|m| m.has_focus(state_id)) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    let mut out = None;
    let popup = egui::ComboBox::from_id_salt(id).selected_text(current).width(width).height(380.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show_ui(ui, |ui| {
        let search = ui.add(egui::TextEdit::singleline(&mut query).id(state_id).hint_text("Ketik nama font…").desired_width(width));
        if !was_open {
            search.request_focus();
        }
        let needle = query.trim().to_lowercase();
        let mut matches = items.iter().filter(|name| name.to_lowercase().contains(&needle)).peekable();
        if enter {
            if let Some(name) = items.iter().find(|name| name.eq_ignore_ascii_case(query.trim())).or_else(|| matches.peek().copied()) {
                out = Some(name.clone());
                search.surrender_focus();
                ui.close();
            }
        }
        if matches.peek().is_none() {
            ui.label("Font tidak ditemukan");
        }
        for name in matches {
            if ui.selectable_label(name == current, name).clicked() {
                out = Some(name.clone());
                ui.close();
            }
        }
    });
    ui.data_mut(|d| {
        d.insert_temp(state_id, query);
        d.insert_temp(state_id.with("open"), popup.inner.is_some() && out.is_none());
    });
    out
}

/// Baris tombol kanan.
pub fn right(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), add);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Key, Modifiers, RawInput};

    fn key(key: Key) -> Event {
        Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }
    }

    fn number_frame(ctx: &Context, value: &mut f64, events: Vec<Event>, focus: Option<bool>) -> bool {
        let mut changed = false;
        let mut output = ctx.run_ui(RawInput { events, ..Default::default() }, |ui| {
            let id = ui.next_auto_id();
            match focus {
                Some(true) => ui.memory_mut(|m| m.request_focus(id)),
                Some(false) => ui.memory_mut(|m| m.request_focus(id.with("other-field"))),
                None => {}
            }
            changed = number(ui, value, "pt", -100.0..=100.0, 1.0, 1, 88.0);
        });
        output.textures_delta.clear();
        changed
    }

    #[test]
    fn number_keeps_draft_until_enter_or_focus_moves() {
        let ctx = Context::default();
        let mut value = 0.0;
        number_frame(&ctx, &mut value, vec![], Some(true));
        number_frame(&ctx, &mut value, vec![Event::Text("12,5".into())], None);
        assert_eq!(value, 0.0);
        assert!(number_frame(&ctx, &mut value, vec![key(Key::Enter)], None));
        assert_eq!(value, 12.5);
        number_frame(&ctx, &mut value, vec![], Some(true));
        number_frame(&ctx, &mut value, vec![Event::Text("-8,5".into())], None);
        assert!(number_frame(&ctx, &mut value, vec![], Some(false)));
        assert_eq!(value, -8.5);
    }

    #[test]
    fn number_cancels_invalid_drafts_and_clamps_values() {
        let ctx = Context::default();
        let mut value = 12.0;
        for draft in ["35", "NaN", "infinity", "abc"] {
            number_frame(&ctx, &mut value, vec![], Some(true));
            number_frame(&ctx, &mut value, vec![Event::Text(draft.into())], None);
            let end = if draft == "35" { Key::Escape } else { Key::Enter };
            assert!(!number_frame(&ctx, &mut value, vec![key(end)], None));
            assert_eq!(value, 12.0);
        }
        number_frame(&ctx, &mut value, vec![], Some(true));
        number_frame(&ctx, &mut value, vec![Event::Text("999".into())], None);
        assert!(number_frame(&ctx, &mut value, vec![key(Key::Enter)], None));
        assert_eq!(value, 100.0);
    }

    #[test]
    fn font_search_accepts_a_typed_name() {
        let ctx = Context::default();
        let fonts = vec!["Arial".into(), "Verdana".into(), "Verdana Pro".into()];
        let frame = |events, open| {
            let mut picked = None;
            let mut output = ctx.run_ui(RawInput { events, ..Default::default() }, |ui| {
                if open {
                    egui::Popup::open_id(ui.ctx(), ui.make_persistent_id(egui::IdSalt::new("font")).with("popup"));
                }
                picked = font_combo(ui, "font", "Arial", &fonts, 150.0);
            });
            output.textures_delta.clear();
            picked
        };
        assert_eq!(frame(vec![], true), None);
        assert_eq!(frame(vec![], false), None);
        assert_eq!(frame(vec![Event::Text("vErDaNa".into())], false), None);
        assert_eq!(frame(vec![key(Key::Enter)], false), Some("Verdana".into()));
    }
}
