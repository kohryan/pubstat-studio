//! Objek: posisi & ukuran, tampilan (isi, garis, opasitas), isi bingkai, lilit teks, susunan.

use egui::Ui;
use serde_json::json;

use crate::app::Studio;
use crate::icons::Icon;
use crate::kit::{self, Seg};

thread_local! {
    static STATE_WRAP: std::cell::Cell<f64> = const { std::cell::Cell::new(6.0) };
    static STATE: std::cell::Cell<(f64, f64, f64, f64)> = const { std::cell::Cell::new((1.0, 100.0, 0.0, 1.0)) };
}

pub fn show(app: &mut Studio, ui: &mut Ui) {
    if app.session.active().is_none_or(|d| d.selection.items.is_empty()) {
        kit::hint(ui, "Pilih objek di kanvas dengan alat Pilih (V) untuk mengatur posisi, ukuran, warna, dan susunannya.");
        ui.add_space(8.0);
        if kit::action(ui, Icon::Select, "Pakai alat Pilih", "Alat Pilih (V)", true).clicked() {
            app.session.set_tool("selection");
        }
        return;
    }
    let (mut weight, mut opacity, mut angle, mut cols) = STATE.with(|s| s.get());
    kit::card(ui, "Posisi & ukuran", Some(Icon::Object), |ui| {
        crate::controlbar::geometry_fields(app, ui, false);
        ui.add_space(4.0);
        let _ = &mut angle;
        ui.horizontal_wrapped(|ui| crate::controlbar::rotate_controls(app, ui));
        kit::hint(ui, "Putar dengan mouse: arahkan kursor tepat di luar sudut kotak pilihan (muncul ikon putar), lalu seret.");
    });
    kit::card(ui, "Tampilan", Some(Icon::Fill), |ui| {
        kit::grid(ui, "obj-look", |ui| {
            kit::label(ui, "Tebal garis");
            if kit::num(ui, &mut weight, "pt", 0.0..=1000.0, 0.05) {
                app.run("object.stroke", json!({ "weight": weight }));
            }
            ui.end_row();
            kit::label(ui, "Opasitas");
            if ui.add(egui::Slider::new(&mut opacity, 0.0..=100.0).suffix(" %")).changed() {
                app.run("object.opacity", json!({ "opacity": opacity / 100.0 }));
            }
            ui.end_row();
        });
        kit::hint(ui, "Warna isi dan garis: panel Warna.");
        ui.add_space(4.0);
        if let Some(i) = kit::segmented(ui, &[(Seg::Text("Bayangan"), "Bayangan jatuh", false), (Seg::Text("Tanpa"), "Hapus bayangan", false), (Seg::Text("Sudut bulat"), "Sudut membulat 8 pt", false)]) {
            match i {
                0 => app.run("object.dropShadow", json!({ "on": true })),
                1 => app.run("object.dropShadow", json!({ "on": false })),
                _ => app.run("object.cornerOptions", json!({ "shape": "rounded", "size": 8.0 })),
            };
        }
    });
    kit::card(ui, "Isi bingkai", Some(Icon::Image), |ui| {
        if let Some(i) = kit::segmented(
            ui,
            &[
                (Seg::Icon(Icon::FitFill), "Penuhi bingkai (proporsional)", false),
                (Seg::Icon(Icon::FitContain), "Muatkan ke bingkai (proporsional)", false),
                (Seg::Icon(Icon::Center), "Pusatkan isi", false),
                (Seg::Text("Bingkai pas isi"), "Ubah ukuran bingkai mengikuti isi", false),
            ],
        ) {
            let mode = ["fillProportionally", "fitProportionally", "centerContent", "fitFrameToContent"][i];
            app.run("object.fit", json!({ "mode": mode }));
        }
        ui.add_space(6.0);
        kit::grid(ui, "obj-frame", |ui| {
            kit::label(ui, "Jenis bingkai");
            if let Some(i) = kit::segmented(ui, &[(Seg::Text("Teks"), "Jadikan bingkai teks", false), (Seg::Text("Gambar"), "Jadikan bingkai gambar", false)]) {
                let kind = ["text", "graphic"][i];
                app.run("object.content", json!({ "type": kind }));
            }
            ui.end_row();
            kit::label(ui, "Kolom teks");
            if kit::num(ui, &mut cols, "", 1.0..=40.0, 0.1) {
                app.run("object.textFrameOptions", json!({ "columns": cols.round() as u32 }));
            }
            ui.end_row();
        });
    });
    kit::card(ui, "Lilit teks", Some(Icon::Text), |ui| {
        ui.horizontal_wrapped(|ui| crate::controlbar::wrap_controls(app, ui));
        if crate::controlbar::wrap_mode(app).is_some_and(|m| m != tataletak_doc::WrapMode::None) {
            let mut off = STATE_WRAP.with(|c| c.get());
            kit::grid(ui, "obj-wrap", |ui| {
                kit::label(ui, "Jarak teks");
                if kit::num(ui, &mut off, "pt", 0.0..=72.0, 0.2) {
                    app.run("object.textWrap", json!({ "offset": off }));
                }
                ui.end_row();
            });
            STATE_WRAP.with(|c| c.set(off));
        }
        kit::hint(ui, "Lilit teks berlaku untuk teks di bingkai lain yang tertimpa objek ini.");
    });
    kit::card(ui, "Hapus", Some(Icon::Trash), |ui| {
        if kit::action(ui, Icon::Trash, "Hapus objek terpilih", "Sama dengan tombol Delete / ⌫ di papan ketik", true).clicked() {
            app.run("edit.clear", json!({}));
        }
    });
    kit::card(ui, "Susunan", Some(Icon::Front), |ui| {
        if let Some(i) = kit::segmented(
            ui,
            &[
                (Seg::Icon(Icon::Front), "Paling depan", false),
                (Seg::Icon(Icon::Back), "Paling belakang", false),
                (Seg::Icon(Icon::Group), "Kelompokkan", false),
                (Seg::Text("Pisah"), "Pisahkan kelompok", false),
                (Seg::Icon(Icon::Lock), "Kunci", false),
            ],
        ) {
            let id = ["object.bringToFront", "object.sendToBack", "object.group", "object.ungroup", "object.lock"][i];
            app.run(id, json!({}));
        }
    });
    STATE.with(|s| s.set((weight, opacity, angle, cols)));
}
