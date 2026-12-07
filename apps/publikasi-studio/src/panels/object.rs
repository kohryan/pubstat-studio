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
    elements(app, ui);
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

/// Daftar objek membantu memilih gambar yang tertutup bingkai teks transparan.
fn elements(app: &mut Studio, ui: &mut Ui) {
    use tataletak_doc::{Content, ItemId, SpreadRef};
    #[derive(Clone)]
    struct Entry { id: ItemId, title: String, selected: bool, locked: bool, anchor: Option<(u64,usize,usize)> }
    let Some(st) = app.session.active() else { return };
    let doc = st.doc.clone();
    let layout = app.session.layout();
    let spread = layout.selected_page(&doc, &st.selection).map(|(sr,_)| sr)
        .or_else(|| layout.spread_at(app.canvas.center_point()).map(|(sr,_)| sr)).unwrap_or(SpreadRef::Doc(0));
    let Some(sp) = doc.spread(spread) else { return };
    let mut entries = Vec::new();
    for it in sp.items.iter().rev() {
        let layer = doc.layer(it.layer);
        if it.hidden || layer.is_some_and(|l| !l.visible) { continue; }
        let kind = match it.content { Content::Text(_) => "Teks", Content::Graphic(_) => "Gambar", Content::Group {..} => "Grup", _ => "Bentuk" };
        let label = if it.name.is_empty() { format!("{kind} {}", entries.len()+1) } else { format!("{kind} · {}", it.name) };
        entries.push(Entry { id: it.id, title: label, selected: st.selection.contains(it.id), locked: it.locked || layer.is_some_and(|l| l.locked), anchor: None });
        if let Some(tf) = it.text_frame() && let Some(story) = doc.story(tf.story) {
            let composed = app.session.cache.get(&doc, tf.story, None);
            let placed = composed.frames.iter().find(|f| f.frame == it.id);
            let marks: Vec<_> = story.text.match_indices(tataletak_doc::OBJECT_MARK).map(|(pos,_)| pos).collect();
            for (index,obj) in story.objects.iter().enumerate() {
                if !placed.is_some_and(|f| f.objects.iter().any(|o| o.index == index)) { continue; }
                let Some(&pos) = marks.get(index) else { continue };
                let kind = if obj.item.graphic().is_some() { "Gambar" } else if obj.item.is_text_frame() { "Kotak teks" } else { "Objek" };
                let selected = st.selection.text.is_some_and(|sel| sel.story == tf.story && sel.range().start == pos && sel.range().end == pos+tataletak_doc::OBJECT_MARK.len_utf8());
                entries.push(Entry { id: obj.item.id, title: format!("↳ {kind} tertambat"), selected, locked: it.locked || obj.item.locked, anchor: Some((tf.story.0,index,pos)) });
            }
        }
    }
    kit::card(ui, "Objek pada spread", Some(Icon::Layers), |ui| {
        egui::ScrollArea::vertical().id_salt("page-object-list").max_height(156.0).show(ui, |ui| {
            for entry in &entries {
                let button = egui::Button::new(&entry.title).selected(entry.selected).frame(false).truncate().min_size(egui::vec2(ui.available_width(),24.0));
                if ui.add_enabled(!entry.locked, button).clicked() {
                    app.session.set_tool("selection");
                    if let Some((story,_,pos)) = entry.anchor {
                        app.run("text.select", json!({"story": story, "anchor": pos, "focus": pos+tataletak_doc::OBJECT_MARK.len_utf8()}));
                    } else { app.run("selection.set", json!({"ids": [entry.id.0]})); }
                }
            }
        });
        if let Some(entry) = entries.iter().find(|entry| entry.selected && entry.anchor.is_some()) {
            if kit::action(ui, Icon::Object, "Jadikan objek halaman", "Lepaskan dari paragraf pada posisi yang sama; dapat dipindah dan diubah ukurannya secara mandiri", !entry.locked).clicked() {
                let (story,index,_) = entry.anchor.unwrap();
                app.run("anchored.release", json!({"story": story, "index": index}));
            }
        }
        kit::hint(ui, "⌘/Ctrl + klik untuk memilih objek di bawah teks atau objek lain.");
    });
}
