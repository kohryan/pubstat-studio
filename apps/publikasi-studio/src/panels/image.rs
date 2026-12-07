//! Gambar: impor gambar konten (nomor, judul, catatan, sumber otomatis menurut pedoman 4.4.3),
//! gambar bebas tanpa keterangan, pengaturan keterangan gambar, dan pengaturan gambar terpilih.

use std::cell::RefCell;

use egui::{Color32, RichText, Ui, vec2};
use serde_json::json;

use crate::app::Studio;
use crate::captions::{Figure, Kind};
use crate::icons::Icon;
use crate::kit::{self, Seg};
use crate::theme;

thread_local! {
    static FIG: RefCell<Figure> = RefCell::new(Figure::default());
}

/// Keterangan untuk gambar konten berikutnya (diatur di panel Gambar).
pub fn current_figure() -> Figure {
    FIG.with(|f| f.borrow().clone())
}

pub fn show(app: &mut Studio, ui: &mut Ui) {
    let has_doc = app.session.active().is_some();

    kit::card(ui, "Impor gambar konten", Some(Icon::Image), |ui| {
        kit::hint(ui, "Grafik, bagan, peta, foto, atau infografis di isi buku: otomatis diberi nomor, judul, dan sumber.");
        ui.add_space(6.0);
        FIG.with(|f| {
            let fig = &mut *f.borrow_mut();
            kit::grid(ui, "img-fig", |ui| {
                kit::label(ui, "Judul gambar");
                ui.add(egui::TextEdit::multiline(&mut fig.title).desired_rows(2).desired_width(kit::field_w(ui)));
                ui.end_row();
                kit::label(ui, "Catatan");
                ui.add(egui::TextEdit::singleline(&mut fig.note).hint_text("opsional").desired_width(kit::field_w(ui)));
                ui.end_row();
                kit::label(ui, "Sumber");
                ui.add(egui::TextEdit::multiline(&mut fig.source).hint_text("kosong = sumber bawaan").desired_rows(2).desired_width(kit::field_w(ui)));
                ui.end_row();
            });
        });
        ui.add_space(8.0);
        let btn = egui::Button::new(RichText::new("Pilih berkas & sisipkan gambar…").strong().family(crate::theme::bold()).color(Color32::WHITE)).fill(theme::ACCENT).min_size(vec2(ui.available_width(), 30.0)).corner_radius(2);
        if ui.add_enabled(has_doc, btn).on_hover_text("⌘D — di posisi kursor teks atau di halaman yang tampil").clicked() {
            app.place_image();
        }
        ui.add_space(4.0);
        if kit::action(ui, Icon::Image, "Gambar bebas (tanpa keterangan)…", "Hiasan/ilustrasi: tanpa nomor, judul, dan sumber", has_doc).clicked() {
            app.place_free_image();
        }
    });

    crate::panels::caption_settings(app, ui, Kind::Figure);

    // Gambar yang sedang dipilih: isi bingkai, lilit teks, putar.
    let graphic = app.session.active().is_some_and(|st| {
        st.selection.items.first().and_then(|id| st.doc.item(*id)).is_some_and(|it| {
            let mut g = false;
            it.walk(&mut |i| g |= i.graphic().is_some());
            g
        })
    });
    kit::card(ui, "Gambar terpilih", Some(Icon::Object), |ui| {
        if !graphic {
            kit::hint(ui, "Pilih gambar di halaman (alat Pilih, V) untuk mengatur isi bingkai, lilit teks, dan putaran.");
            return;
        }
        kit::grid(ui, "img-sel", |ui| {
            kit::label(ui, "Isi bingkai");
            if let Some(i) = kit::segmented(
                ui,
                &[
                    (Seg::Icon(Icon::FitContain), "Muatkan gambar utuh (proporsional)", false),
                    (Seg::Icon(Icon::FitFill), "Penuhi bingkai (proporsional, bisa terpotong)", false),
                    (Seg::Icon(Icon::Center), "Pusatkan gambar", false),
                    (Seg::Text("Pas"), "Bingkai mengikuti ukuran gambar", false),
                ],
            ) {
                let mode = ["fitProportionally", "fillProportionally", "centerContent", "fitFrameToContent"][i];
                app.run("object.fit", json!({ "mode": mode }));
            }
            ui.end_row();
            kit::label(ui, "Lilit teks");
            ui.horizontal_wrapped(|ui| crate::controlbar::wrap_controls(app, ui));
            ui.end_row();
            kit::label(ui, "Putar");
            ui.horizontal_wrapped(|ui| crate::controlbar::rotate_controls(app, ui));
            ui.end_row();
        });
        ui.add_space(6.0);
        if kit::action(ui, Icon::Image, "Ganti gambar…", "Ganti berkas gambar di bingkai terpilih, ukuran bingkai tetap", true).clicked() {
            replace_image(app);
        }
    });

    kit::card(ui, "Kover & pembatas bab", Some(Icon::Cover), |ui| {
        kit::hint(ui, "Kover dan pembatas bab adalah gambar satu halaman penuh tanpa nomor; diatur di panel Publikasi BPS.");
        ui.add_space(4.0);
        if kit::action(ui, Icon::Publication, "Buka panel Publikasi BPS", "", true).clicked() {
            app.panel = crate::panels::Panel::Publication;
        }
    });
}

/// Ganti berkas gambar pada bingkai gambar terpilih (di dalam grup komponen pun).
pub fn replace_image(app: &mut Studio) {
    let frame = app.session.active().and_then(|st| {
        let id = *st.selection.items.first()?;
        let mut found = None;
        st.doc.item(id)?.walk(&mut |i| {
            if found.is_none() && i.graphic().is_some() {
                found = Some(i.id.0);
            }
        });
        found
    });
    let Some(frame) = frame else {
        app.status = Some((false, "Pilih gambar yang akan diganti terlebih dahulu.".into()));
        return;
    };
    let Some(path) = crate::app::pick_image("Ganti gambar") else { return };
    if app.run("file.place", json!({ "path": path, "frame": frame })).is_some() {
        let _ = app.session.execute("object.fit", &json!({ "ids": [frame], "mode": "fitProportionally" }));
        app.status = Some((true, "Gambar diganti.".into()));
    }
}
