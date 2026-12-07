//! Uji fitur dasar seperti yang dilakukan pengguna awam: buat bingkai, ubah ukuran, putar,
//! gambar, lilit teks, hapus, tabel.
#![cfg(test)]

use serde_json::{Value, json};
use tataletak_engine::Session;

fn ok(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

fn session() -> Session {
    let mut s = Session::new();
    ok(&mut s, "file.new", json!({ "width": 500, "height": 700, "pages": 2, "facingPages": true }));
    s
}

fn first_item(s: &Session) -> std::sync::Arc<tataletak_doc::Item> {
    s.active().unwrap().doc.spreads.iter().flat_map(|sp| sp.items.iter()).next().unwrap().clone()
}

#[test]
fn audit_form_focus_does_not_type_into_document() {
    let ctx = egui::Context::default();
    let mut s = session();
    ok(&mut s, "frame.create", json!({ "spread": 0, "rect": [40, 40, 460, 600], "content": "text" }));
    let frame = first_item(&s).id.0;
    s.set_tool("type");
    ok(&mut s, "text.placeCaret", json!({ "frame": frame, "point": [45, 45] }));
    ok(&mut s, "text.insert", json!({ "text": "Naskah publikasi", "raw": true }));
    assert!(s.wants_text());
    let story = s.active().unwrap().selection.text.unwrap().story;
    let mut app = crate::app::Studio {
        session: s,
        canvas: crate::canvas::Canvas::default(),
        home: crate::home::Home::new(),
        panel: crate::panels::Panel::Text,
        fonts: vec![],
        status: None,
        identity: Default::default(),
        tabs: Default::default(),
        book: Default::default(),
    };
    let id = egui::Id::unique("audit-form");
    let mut draft = String::new();
    for events in [vec![], vec![egui::Event::Text("12,5".into())]] {
        let mut output = ctx.run_ui(egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 480.0))),
            events,
            ..Default::default()
        }, |ui| {
            if draft.is_empty() {
                ui.memory_mut(|m| m.request_focus(id));
            }
            ui.add(egui::TextEdit::singleline(&mut draft).id(id));
            crate::canvas::show(&mut app, ui);
        });
        output.textures_delta.clear();
        assert_eq!(ctx.memory(|m| m.focused()), Some(id));
        assert_eq!(app.session.active().unwrap().doc.stories[&story].text, "Naskah publikasi");
    }
    assert_eq!(draft, "12,5");
    assert!(app.session.active().unwrap().selection.text.is_some());
}

#[test]
fn audit_frame_resize_rotate_delete() {
    let mut s = session();
    let r = ok(&mut s, "frame.create", json!({ "spread": 0, "rect": [50, 50, 250, 150], "content": "text" }));
    eprintln!("create → {r}");
    let it = first_item(&s);
    ok(&mut s, "selection.set", json!({ "ids": [it.id.0] }));
    ok(&mut s, "transform.resize", json!({ "from": [50, 50, 250, 150], "to": [50, 50, 350, 200] }));
    let b = first_item(&s).bounds();
    eprintln!("resized bounds {b:?}");
    ok(&mut s, "transform.rotate", json!({ "angle": 30 }));
    let xf = first_item(&s).xf.as_coeffs();
    eprintln!("rotated xf {xf:?} angle={}", xf[1].atan2(xf[0]).to_degrees());
    let d = ok(&mut s, "edit.clear", json!({}));
    eprintln!("clear → {d}");
    assert!(s.active().unwrap().doc.spreads.iter().all(|sp| sp.items.is_empty()));
}

#[test]
fn audit_image_place_and_wrap() {
    let mut s = session();
    let dir = std::env::temp_dir().join("ps-audit");
    std::fs::create_dir_all(&dir).unwrap();
    let png = tataletak_images::png_from_rgba(40, 30, vec![200u8; 40 * 30 * 4]).unwrap();
    let path = dir.join("img.png");
    std::fs::write(&path, png).unwrap();
    let r = ok(&mut s, "file.place", json!({ "path": path.to_string_lossy(), "spread": 0, "x": 60, "y": 60, "width": 120 }));
    eprintln!("place → {r}");
    let r = ok(&mut s, "object.textWrap", json!({ "mode": "boundingBox", "offset": 6 }));
    eprintln!("wrap → {r}");
    let it = first_item(&s);
    eprintln!("wrap state {:?}", it.wrap);
}

#[test]
fn audit_table_ops() {
    let mut s = session();
    ok(&mut s, "frame.create", json!({ "spread": 0, "rect": [40, 40, 460, 600], "content": "text" }));
    let it = first_item(&s);
    ok(&mut s, "text.placeCaret", json!({ "frame": it.id.0, "point": [45, 45] }));
    ok(&mut s, "text.insert", json!({ "text": "Tabel 1.1\nJudul\n", "raw": true }));
    let r = ok(&mut s, "table.insert", json!({ "rows": 3, "cols": 4, "headerRows": 3 }));
    eprintln!("table.insert → {r}");
    let sel = s.active().unwrap().selection.text;
    eprintln!("text sel after insert {sel:?}");
    let g = ok(&mut s, "table.get", json!({ "cells": false }));
    eprintln!("table.get → {}", g.to_string().chars().take(400).collect::<String>());
    let r = ok(&mut s, "table.setCell", json!({ "rows": [0, 0], "cols": [1, 2], "text": "Judul" }));
    eprintln!("setCell → {r}");
    let r = ok(&mut s, "table.merge", json!({ "rows": [0, 0], "cols": [1, 2] }));
    eprintln!("merge → {r}");
    let r = ok(&mut s, "swatch.create", json!({ "name": "Tabel Judul", "color": "#0f4c9a" }));
    eprintln!("swatch.create → {r}");
    let r = ok(&mut s, "table.setCell", json!({ "rows": [0, 1], "cols": [0, 3], "fill": "Tabel Judul" }));
    eprintln!("fill → {r}");
    let r = ok(&mut s, "table.select", json!({ "rows": [0, 1], "cols": [0, 3] }));
    eprintln!("select → {r}");
    let r = s.execute("type.char", &json!({ "attrs": { "fill": "[Paper]" } }));
    eprintln!("type.char on cells → {r:?}");
    let r = s.execute("type.para", &json!({ "attrs": { "align": "center" } }));
    eprintln!("type.para on cells → {r:?}");
    let r = ok(&mut s, "table.setCell", json!({ "rows": [0, 4], "cols": [0, 3], "stroke": { "weight": 0, "edges": "all" } }));
    eprintln!("stroke → {r}");
    let g = ok(&mut s, "table.get", json!({ "rows": [0, 0] }));
    eprintln!("row0 → {}", g.to_string().chars().take(700).collect::<String>());
}

#[test]
fn audit_design_is_editable_after_apply() {
    let t = bps_pedoman::template("buku-b5").unwrap();
    let mut s = Session::new();
    let id = bps_pedoman::Identity { title: "Uji".into(), ..bps_pedoman::Identity::new_for_current_year() };
    crate::bps::create(&mut s, t, &id, &t.layout()).unwrap();
    let d = crate::design::Design { kosong: true, ..Default::default() };
    crate::design::apply_to(&mut s, &d).unwrap();
    let doc = &s.active().unwrap().doc;
    // Warna motif merujuk swatch desain bernama → bisa diganti sekaligus.
    let fills: Vec<String> = doc.parents[0].items.iter().filter(|it| it.name.starts_with("ps-desain:")).flat_map(|it| {
        let mut v = Vec::new();
        it.walk(&mut |i| v.push(i.fill.swatch.clone()));
        v
    }).collect();
    eprintln!("fills {fills:?}");
    assert!(fills.iter().any(|f| f == crate::design::SW_PRIMARY), "{fills:?}");
    ok(&mut s, "swatch.options", json!({ "name": crate::design::SW_PRIMARY, "color": "#ff0000" }));
    // Halaman induk bisa dibuka untuk diedit, elemennya bisa dipilih & dihapus.
    ok(&mut s, "layout.parents.edit", json!({ "on": true, "parent": "A" }));
    assert!(s.active().unwrap().editing_parents);
    let ids: Vec<u64> = s.active().unwrap().doc.parents[0].items.iter().filter(|it| it.name == "ps-desain:header").map(|it| it.id.0).collect();
    ok(&mut s, "selection.set", json!({ "ids": [ids[0]] }));
    ok(&mut s, "edit.clear", json!({}));
    ok(&mut s, "layout.parents.edit", json!({ "on": false }));
    // Salin elemen induk ke satu halaman agar bisa diedit di halaman itu saja.
    let r = ok(&mut s, "layout.overrideParentItems", json!({ "page": 10 }));
    eprintln!("override → {r}");
    assert!(r["ids"].as_array().is_some_and(|a| !a.is_empty()));
}

#[test]
fn audit_inline_image_in_text() {
    let mut s = session();
    let r = ok(&mut s, "frame.create", json!({ "spread": 0, "rect": [40, 40, 460, 600], "content": "text" }));
    ok(&mut s, "text.placeCaret", json!({ "frame": r["id"], "point": [45, 45] }));
    ok(&mut s, "text.insert", json!({ "text": "Paragraf.\n", "raw": true }));
    let dir = std::env::temp_dir().join("ps-audit");
    std::fs::create_dir_all(&dir).unwrap();
    let png = tataletak_images::png_from_rgba(400, 200, vec![120u8; 400 * 200 * 4]).unwrap();
    let path = dir.join("inline.png");
    std::fs::write(&path, png).unwrap();
    let r = s.execute("file.place", &json!({ "path": path.to_string_lossy() }));
    eprintln!("place at caret → {r:?}");
    let st = s.active().unwrap();
    let story = st.doc.stories.values().next().unwrap();
    eprintln!("story text {:?} sel {:?}", story.text, st.selection.text);
    let r = s.execute("text.insert", &json!({ "text": "\nSumber: X", "raw": true }));
    eprintln!("insert after → {r:?}");
}

#[test]
fn audit_style_attrs() {
    let mut s = session();
    for p in [json!({ "name": "X1", "para": { "keepWithNext": 1 } }), json!({ "name": "X2", "para": { "tabs": [{ "position": 62 }] } }), json!({ "name": "X3", "para": { "leftIndent": 62, "firstLineIndent": -62 } })] {
        eprintln!("{} → {:?}", p, s.execute("style.paragraph.create", &p).err());
    }
    s.execute("style.paragraph.create", &json!({ "name": "Judul Tabel", "para": { "spaceBefore": 8 }, "chars": { "size": 10 } })).unwrap();
    let full = json!({ "name": "Judul Tabel", "para": { "align": "left", "spaceBefore": 12, "spaceAfter": 6, "leftIndent": 62.0, "firstLineIndent": -62.0, "tabs": [{ "position": 62.0 }], "keepWithNext": 1 }, "chars": { "fontStyle": "Bold", "size": 10.0, "fontFamily": "Lato" } });
    eprintln!("edit → {:?}", s.execute("style.paragraph.edit", &full).err());
}

/// Alat Teks: seret di dalam sel tabel memblok teks sel (bukan membuat bingkai baru).
#[test]
fn audit_type_tool_selects_cell_text() {
    let path = std::path::Path::new("/private/tmp/claude-501/-Users-kohryan-Documents-Storage-Terabox-coding-publikasi/03513df9-d886-4c5d-9ed1-7c00d2417961/scratchpad/idml5/Bab05_1.idml");
    if !path.exists() {
        return;
    }
    let mut s = Session::new();
    ok(&mut s, "file.openIdml", json!({ "path": path.to_string_lossy() }));
    let layout = s.layout();
    let doc = s.active().unwrap().doc.clone();
    // Sel berisi "40.944,0" di tabel 5.1.3.
    let mut target = None;
    for (sid, story) in doc.stories.iter() {
        for (tid, t) in &story.tables {
            for (i, c) in t.cells.iter().enumerate() {
                if c.text.text.starts_with("40.944,0") {
                    target = Some((*sid, *tid, i / t.ncols(), i % t.ncols()));
                }
            }
        }
    }
    let (sid, tid, row, col) = target.expect("sel 40.944,0");
    let cs = s.cache.get(&doc, sid, None);
    let (fi, _, pc) = tataletak_compose::find_cell(&cs, tid, row, col).expect("sel tersusun");
    let ft = &cs.frames[fi];
    let loc = doc.find(ft.frame).unwrap();
    let it = doc.item(ft.frame).unwrap();
    let slot = layout.slot(loc.spread).unwrap();
    let a = slot.xf * doc.parent_xf(&loc) * doc.text_xf(it);
    let y = (pc.clip.y0 + pc.clip.y1) / 2.0;
    let p0 = a * tataletak_geom::Point::new(pc.clip.x0 + 12.0, y);
    let p1 = a * tataletak_geom::Point::new(pc.clip.x1 - 6.0, y);
    eprintln!("cell r{row} c{col} clip {:?} → canvas {p0:?}..{p1:?}", pc.clip);
    let view = tataletak_engine::ViewInfo::at_zoom(1.0);
    let ev = |kind, pos, clicks| tataletak_tools::PointerEvent { kind, pos, mods: tataletak_tools::Mods::default(), clicks };
    s.set_tool("type");
    let items_before = doc.spreads.iter().map(|sp| sp.items.len()).sum::<usize>();
    s.pointer(&ev(tataletak_tools::PointerKind::Down, p0, 1), view).unwrap();
    s.pointer(&ev(tataletak_tools::PointerKind::Drag, p1, 0), view).unwrap();
    s.pointer(&ev(tataletak_tools::PointerKind::Up, p1, 0), view).unwrap();
    let st = s.active().unwrap();
    let items_after = st.doc.spreads.iter().map(|sp| sp.items.len()).sum::<usize>();
    eprintln!("selection text={:?} cells={:?} items {items_before}→{items_after} dirty={}", st.selection.text, st.selection.cells, st.is_dirty());
    let ts = st.selection.text.expect("teks terpilih");
    assert!(ts.cell.is_some(), "pilihan ada di sel");
    assert!(!ts.range().is_empty(), "teks sel terblok");
    assert_eq!(items_before, items_after, "tidak membuat bingkai baru");
}

/// Word → tata letak: dokumen IKK (bila berkasnya ada) terbuka dengan gambar, bab di halaman
/// baru, dan gaya judul BPS.
#[test]
fn audit_open_word_document() {
    let path = std::path::Path::new("/Users/kohryan/Downloads/draft_publikasi_ikk_27.11.26.docx");
    if !path.exists() {
        return;
    }
    crate::fonts::register();
    let mut s = Session::new();
    let o = crate::word::open(&mut s, path).expect("buka Word");
    let d = &s.active().unwrap().doc;
    eprintln!("Word: {} halaman, {} gambar", d.page_count(), o.images);
    assert!(o.images >= 40, "gambar Word ikut: {}", o.images);
    assert!(d.page_count() >= 60, "teks mengalir ke banyak halaman: {}", d.page_count());
    assert!(d.styles.paragraph.iter().any(|p| p.name == crate::bps::STYLE_CHAPTER), "Heading 1 menjadi Judul Bab");
    assert!(!d.stories.values().any(|st| st.text.contains('\u{27E6}')), "tidak ada penanda gambar yang tertinggal");
}

/// PDF → teks yang bisa diedit: satu bingkai per paragraf dengan posisi baris asli.
#[test]
fn audit_open_pdf_editable() {
    let path = std::path::Path::new("/Users/kohryan/Downloads/publikasi_ikk_27.11.26.pdf");
    if !path.exists() {
        return;
    }
    crate::fonts::register();
    let mut s = Session::new();
    let o = crate::pdf::open(&mut s, path).expect("buka PDF");
    eprintln!("PDF: {} halaman, {} paragraf; {:?}", o.pages, o.paragraphs, o.warnings);
    assert!(o.pages > 70 && o.paragraphs > 0);
    let d = &s.active().unwrap().doc;
    let lines: usize = d.stories.values().filter_map(|st| st.positioned_text.as_ref()).map(|p| p.lines.len()).sum();
    assert!(lines > 1500, "baris teks yang diimpor: {lines}");
    let text: String = d.stories.values().map(|st| st.text.as_str()).collect::<Vec<_>>().join("\n");
    assert!(text.contains("KATA PENGANTAR"), "judul terbaca sebagai teks");
    assert!(text.contains("Indeks Kemahalan Konstruksi"), "isi terbaca sebagai teks");
    assert!(
        d.stories.values().any(|st| st.text.contains("Segala puji dan syukur kami panjatkan ke hadirat Allah SWT atas limpahan rahmat")),
        "baris-baris satu paragraf menjadi satu teks"
    );
}

/// Ekspor Word: dokumen IKK hasil impor Word disimpan lagi sebagai .docx tanpa kehilangan teks.
#[test]
fn audit_export_docx_roundtrip() {
    let path = std::path::Path::new("/Users/kohryan/Downloads/draft_publikasi_ikk_27.11.26.docx");
    if !path.exists() {
        return;
    }
    crate::fonts::register();
    let mut s = Session::new();
    crate::word::open(&mut s, path).expect("buka Word");
    let out = std::env::temp_dir().join(format!("pubstat-ekspor-{}.docx", std::process::id()));
    let x = crate::docx_export::export(&s, &out).expect("ekspor Word");
    assert!(x.paragraphs > 100 && x.tables >= 20 && x.images >= 40, "{} paragraf, {} tabel, {} gambar", x.paragraphs, x.tables, x.images);
    // Terbaca lagi oleh pengimpor Word.
    let bytes = std::fs::read(&out).unwrap();
    let (imp, images, page) = tataletak_textimport::import_word(&bytes, true).expect("baca ulang");
    let _ = std::fs::remove_file(&out);
    assert!(imp.story.text.contains("KATA PENGANTAR") && imp.story.text.contains("Indeks Kemahalan Konstruksi"));
    assert!(images.len() >= 40);
    assert!(page.is_some_and(|p| (p.width - 515.95).abs() < 2.0), "ukuran kertas 18,2 cm ikut");
}
