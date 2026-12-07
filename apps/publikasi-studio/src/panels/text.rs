//! Teks: format karakter dan paragraf dalam satu panel, menampilkan format teks yang dipilih.

use egui::Ui;
use serde_json::json;
use tataletak_doc::{Capitalization, Position};

use crate::app::Studio;
use crate::controlbar::{align_name, apply_char, apply_para, font_list};
use crate::icons::Icon;
use crate::kit::{self, Seg};
use crate::selinfo;

pub fn show(app: &mut Studio, ui: &mut Ui) {
    let Some(t) = selinfo::text_state(app) else {
        kit::hint(ui, "Pilih alat Teks (T), lalu klik di dalam bingkai teks atau sorot teks. Pengaturan di sini mengikuti teks yang dipilih.");
        ui.add_space(8.0);
        if kit::action(ui, Icon::Type, "Pakai alat Teks", "Alat Teks (T)", true).clicked() {
            app.session.set_tool("type");
        }
        return;
    };

    kit::card(ui, "Huruf", Some(Icon::Text), |ui| {
        let fonts = font_list(app);
        kit::grid(ui, "txt-font", |ui| {
            kit::label(ui, "Jenis huruf");
            if let Some(f) = kit::font_combo(ui, "pn-font", &t.font, &fonts, 160.0) {
                apply_char(app, json!({ "fontFamily": f }));
            }
            ui.end_row();
            kit::label(ui, "Gaya");
            let styles: Vec<String> = ["Regular", "Italic", "Bold", "Bold Italic", "Light", "Medium", "Semibold", "Black"].iter().map(|s| s.to_string()).collect();
            if let Some(s) = kit::combo(ui, "pn-style", &t.style, &styles, 160.0) {
                apply_char(app, json!({ "fontStyle": s }));
            }
            ui.end_row();
            kit::label(ui, "Ukuran");
            let mut size = t.size;
            if kit::num(ui, &mut size, "pt", 1.0..=1296.0, 0.25) {
                apply_char(app, json!({ "size": size }));
            }
            ui.end_row();
            kit::label(ui, "Spasi baris");
            ui.horizontal(|ui| {
                let mut leading = t.leading.unwrap_or(t.size * 1.2);
                if kit::num(ui, &mut leading, "pt", 0.0..=5000.0, 0.25) {
                    apply_char(app, json!({ "leading": { "kind": "points", "value": leading } }));
                }
                let auto = t.leading.is_none();
                if ui.selectable_label(auto, "Otomatis").on_hover_text("Spasi baris otomatis (120% ukuran huruf)").clicked() && !auto {
                    apply_char(app, json!({ "leading": { "kind": "auto" } }));
                }
            });
            ui.end_row();
            kit::label(ui, "Jarak huruf");
            let mut tracking = t.tracking;
            if kit::num(ui, &mut tracking, "/1000 em", -1000.0..=10000.0, 1.0) {
                apply_char(app, json!({ "tracking": tracking }));
            }
            ui.end_row();
        });
        ui.add_space(6.0);
        let bold = selinfo::is_bold(&t.style);
        let italic = selinfo::is_italic(&t.style);
        if let Some(i) = kit::segmented(
            ui,
            &[
                (Seg::Icon(Icon::Bold), "Tebal", bold),
                (Seg::Icon(Icon::Italic), "Miring", italic),
                (Seg::Icon(Icon::Underline), "Garis bawah", t.underline),
                (Seg::Icon(Icon::Strike), "Coret", t.strike),
                (Seg::Icon(Icon::Superscript), "Superskrip", t.position == Position::Superscript),
                (Seg::Icon(Icon::Subscript), "Subskrip", t.position == Position::Subscript),
            ],
        ) {
            match i {
                0 => apply_char(app, json!({ "fontStyle": selinfo::with_flags(!bold, italic) })),
                1 => apply_char(app, json!({ "fontStyle": selinfo::with_flags(bold, !italic) })),
                2 => apply_char(app, json!({ "underline": !t.underline })),
                3 => apply_char(app, json!({ "strikethrough": !t.strike })),
                4 => apply_char(app, json!({ "position": if t.position == Position::Superscript { "normal" } else { "superscript" } })),
                _ => apply_char(app, json!({ "position": if t.position == Position::Subscript { "normal" } else { "subscript" } })),
            }
        }
        ui.add_space(6.0);
        if let Some(i) = kit::segmented(
            ui,
            &[
                (Seg::Text("Aa"), "Huruf normal", t.caps == Capitalization::Normal),
                (Seg::Text("AA"), "Kapital semua", t.caps == Capitalization::AllCaps),
                (Seg::Text("Kᴀᴘ"), "Kapital kecil", t.caps == Capitalization::SmallCaps),
            ],
        ) {
            let v = ["normal", "allCaps", "smallCaps"][i];
            apply_char(app, json!({ "capitalization": v }));
        }
    });

    kit::card(ui, "Paragraf", Some(Icon::AlignLeft), |ui| {
        let aligns = [
            (Icon::AlignLeft, "left", "Rata kiri"),
            (Icon::AlignCenter, "center", "Rata tengah"),
            (Icon::AlignRight, "right", "Rata kanan"),
            (Icon::Justify, "leftJustified", "Rata kiri-kanan (baris akhir rata kiri)"),
            (Icon::Justify, "fullyJustified", "Rata penuh"),
        ];
        let cur = align_name(t.align);
        let items: Vec<(Seg, &str, bool)> = aligns.iter().map(|(i, a, tip)| (Seg::Icon(*i), *tip, *a == cur)).collect();
        if let Some(i) = kit::segmented(ui, &items) {
            apply_para(app, json!({ "align": aligns[i].1 }));
        }
        ui.add_space(6.0);
        kit::grid(ui, "txt-para", |ui| {
            for (label, v, key) in [
                ("Inden kiri", t.left_indent, "leftIndent"),
                ("Inden kanan", t.right_indent, "rightIndent"),
                ("Baris pertama", t.first_indent, "firstLineIndent"),
                ("Spasi sebelum", t.space_before, "spaceBefore"),
                ("Spasi sesudah", t.space_after, "spaceAfter"),
            ] {
                kit::label(ui, label);
                let mut v = v;
                let range = if key.contains("space") { 0.0..=5000.0 } else { -5000.0..=5000.0 };
                if kit::num(ui, &mut v, "pt", range, 0.25) {
                    apply_para(app, json!({ key: v }));
                }
                ui.end_row();
            }
            kit::label(ui, "Huruf awal besar");
            let mut lines = t.drop_cap_lines as f64;
            if kit::num(ui, &mut lines, "baris", 0.0..=20.0, 0.1) {
                apply_para(app, json!({ "dropCapLines": lines.round() as u32, "dropCapChars": if lines >= 1.0 { 1 } else { 0 } }));
            }
            ui.end_row();
        });
        let mut hy = t.hyphenate;
        if ui.checkbox(&mut hy, "Pemenggalan kata otomatis").changed() {
            apply_para(app, json!({ "hyphenate": hy }));
        }
    });

    kit::card(ui, "Sisipkan", Some(Icon::Plus), |ui| {
        if kit::action(ui, Icon::PageNumber, "Nomor halaman otomatis", "Penanda nomor halaman (biasanya di halaman induk)", true).clicked() {
            app.run("text.insert", json!({ "text": "\u{E000}", "raw": true }));
        }
        ui.add_space(4.0);
        if kit::action(ui, Icon::Table, "Tabel", "Sisipkan tabel di titik sisip", true).clicked() {
            app.panel = super::Panel::Table;
        }
        ui.add_space(4.0);
        if kit::action(ui, Icon::Text, "Isi dengan teks contoh", "Isi bingkai dengan teks contoh", true).clicked() {
            app.run("type.fillWithPlaceholder", json!({}));
        }
    });
}
