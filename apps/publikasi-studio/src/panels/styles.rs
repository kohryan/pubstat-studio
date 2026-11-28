//! Gaya paragraf dan karakter: daftar yang bisa dicari, gaya aktif disorot.

use egui::{RichText, Sense, Ui, vec2};
use serde_json::json;

use crate::app::Studio;
use crate::icons::Icon;
use crate::kit;
use crate::theme;

thread_local! {
    static FILTER: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

fn list(ui: &mut Ui, names: &[String], current: &str, filter: &str) -> Option<String> {
    let mut out = None;
    for name in names.iter().filter(|n| filter.is_empty() || n.to_lowercase().contains(&filter.to_lowercase())) {
        let on = name == current;
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
        let bg = if on {
            theme::ACCENT_SOFT
        } else if resp.hovered() {
            theme::BG_HOVER
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter().rect_filled(r, 5.0, bg);
        ui.painter().text(r.left_center() + vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(12.5), if on { egui::Color32::WHITE } else { theme::TEXT });
        if resp.clicked() {
            out = Some(name.clone());
        }
    }
    out
}

pub fn show(app: &mut Studio, ui: &mut Ui) {
    let Some(st) = app.session.active() else { return };
    let para: Vec<String> = st.doc.styles.paragraph.iter().map(|s| s.name.clone()).collect();
    let chars: Vec<String> = st.doc.styles.character.iter().map(|s| s.name.clone()).collect();
    let state = crate::selinfo::text_state(app);
    let has_text = state.is_some();
    let (cur_p, cur_c) = state.map(|t| (t.para_style, t.char_style)).unwrap_or_default();
    FILTER.with(|f| {
        let f = &mut *f.borrow_mut();
        ui.add(egui::TextEdit::singleline(f).hint_text("Cari gaya…").desired_width(f32::INFINITY));
        ui.add_space(8.0);
        if !has_text {
            kit::hint(ui, "Klik di dalam teks (alat Teks) untuk menerapkan gaya.");
            ui.add_space(6.0);
        }
        kit::card(ui, "Gaya paragraf", Some(Icon::Styles), |ui| {
            if let Some(n) = list(ui, &para, &cur_p, f) {
                app.run("style.paragraph.apply", json!({ "name": n }));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if kit::button(ui, "+ Dari teks terpilih", "Gaya paragraf baru dari format paragraf terpilih") {
                    app.run("style.paragraph.create", json!({ "name": format!("Gaya {}", para.len() + 1), "fromSelection": true }));
                }
                if kit::button(ui, "Perbarui gaya", "Masukkan format lokal ke gaya paragrafnya") {
                    app.run("style.paragraph.redefine", json!({}));
                }
            });
        });
        kit::card(ui, "Gaya karakter", Some(Icon::Text), |ui| {
            if chars.is_empty() {
                ui.label(RichText::new("Belum ada gaya karakter.").color(theme::TEXT_DIM));
            }
            if let Some(n) = list(ui, &chars, &cur_c, f) {
                app.run("style.character.apply", json!({ "name": n }));
            }
            ui.add_space(6.0);
            if kit::button(ui, "+ Dari teks terpilih", "Gaya karakter baru dari format karakter terpilih") {
                app.run("style.character.create", json!({ "name": format!("Karakter {}", chars.len() + 1), "fromSelection": true }));
            }
        });
    });
}
