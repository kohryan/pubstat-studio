//! Bilah kontrol kontekstual: isinya mengikuti pilihan (teks, objek, atau dokumen).

use egui::{RichText, Ui};
use serde_json::json;
use tataletak_doc::Align;

use crate::app::Studio;
use crate::icons::{self, Icon};
use crate::kit::{self, Seg};
use crate::selinfo::{self, TextState};
use crate::theme;

pub enum Context {
    Text,
    Object,
    Document,
}

pub fn context(app: &Studio) -> Context {
    let Some(st) = app.session.active() else { return Context::Document };
    if st.selection.text.is_some() {
        Context::Text
    } else if !st.selection.items.is_empty() {
        Context::Object
    } else {
        Context::Document
    }
}

pub fn apply_char(app: &mut Studio, attrs: serde_json::Value) {
    app.run("type.char", json!({ "attrs": attrs }));
}

pub fn apply_para(app: &mut Studio, attrs: serde_json::Value) {
    app.run("type.para", json!({ "attrs": attrs }));
}

pub fn font_list(app: &Studio) -> Vec<String> {
    if app.fonts.is_empty() {
        ["Lato", "Arial", "Calibri", "Cambria", "Georgia", "Helvetica", "Times New Roman", "Verdana"].iter().map(|s| s.to_string()).collect()
    } else {
        app.fonts.clone()
    }
}

fn group_sep(ui: &mut Ui) {
    ui.add_space(4.0);
    let (r, _) = ui.allocate_exact_size(egui::vec2(1.0, 22.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 0.0, theme::LINE);
    ui.add_space(4.0);
}

pub fn show(app: &mut Studio, ui: &mut Ui) {
    if matches!(context(app), Context::Text) {
        // Bilah teks dua baris: bisa digeser ke samping bila jendela sempit.
        egui::ScrollArea::horizontal().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                match selinfo::text_state(app) {
                    Some(t) => text_controls(app, ui, t),
                    None => doc_info(app, ui),
                }
            });
        });
        return;
    }
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        match context(app) {
            Context::Text => match selinfo::text_state(app) {
                Some(t) => text_controls(app, ui, t),
                None => doc_info(app, ui),
            },
            Context::Object => object_controls(app, ui),
            Context::Document => doc_info(app, ui),
        }
    });
}

fn doc_info(app: &mut Studio, ui: &mut Ui) {
    icons::small(ui, Icon::Page, theme::TEXT_DIM);
    if let Some(doc) = app.session.active() {
        ui.label(RichText::new(format!("{} halaman", doc.doc.page_count())).family(theme::medium()));
        ui.separator();
    }
    ui.label(RichText::new(crate::menus::tool_label(app.session.tool_id())).color(theme::TEXT_DIM));
    kit::right(ui, |ui| {
        if kit::button(ui, "Tempatkan gambar…", "Tempatkan gambar (⌘D)") { app.place_image(); }
    });
}

/// Satu kelompok dua baris (seperti panel Kontrol InDesign).
fn stack(ui: &mut Ui, top: impl FnOnce(&mut Ui), bottom: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            top(ui);
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            bottom(ui);
        });
    });
}

/// Ikon + kolom angka dengan keterangan; true saat nilainya diubah.
#[allow(clippy::too_many_arguments)]
fn field(ui: &mut Ui, icon: Icon, tip: &str, v: &mut f64, unit: &str, range: std::ops::RangeInclusive<f64>, step: f64, decimals: usize, w: f32) -> bool {
    let r = ui.allocate_exact_size(egui::vec2(14.0, 22.0), egui::Sense::hover()).1.on_hover_text(tip);
    icons::paint(ui.painter(), egui::Rect::from_center_size(r.rect.center(), egui::vec2(13.0, 13.0)), icon, theme::TEXT_DIM);
    kit::number(ui, v, unit, range, step, decimals, w)
}

/// Tombol ikon kecil yang bisa aktif/nonaktif.
fn toggle(ui: &mut Ui, icon: Icon, on: bool, tip: &str) -> bool {
    icons::button(ui, icon, 22.0, on, tip).clicked()
}

/// Tombol teks kecil yang bisa aktif/nonaktif (TT, Tᴛ).
fn text_toggle(ui: &mut Ui, label: &str, on: bool, tip: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
    let bg = if on { theme::ACCENT } else if resp.hovered() { theme::BG_HOVER } else { egui::Color32::TRANSPARENT };
    ui.painter().rect_filled(r, 4.0, bg);
    let fg = if on { egui::Color32::WHITE } else { theme::TEXT_DIM };
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::new(10.5, theme::bold()), fg);
    resp.on_hover_text(tip).clicked()
}

fn kerning_label(k: tataletak_doc::Kerning) -> String {
    match k {
        tataletak_doc::Kerning::Metrics => "Metrik".into(),
        tataletak_doc::Kerning::Optical => "Optik".into(),
        tataletak_doc::Kerning::None => "0".into(),
        tataletak_doc::Kerning::Manual(v) => format!("{v:.0}"),
    }
}

/// Bilah Kontrol teks dua baris seperti InDesign (Essentials Classic): karakter lalu paragraf.
fn text_controls(app: &mut Studio, ui: &mut Ui, t: TextState) {
    let fonts = font_list(app);
    let (para_styles, char_styles) = app
        .session
        .active()
        .map(|st| {
            let p: Vec<String> = st.doc.styles.paragraph.iter().map(|x| x.name.clone()).collect();
            let c: Vec<String> = st.doc.styles.character.iter().map(|x| x.name.clone()).collect();
            (p, c)
        })
        .unwrap_or_default();
    let ch = std::cell::RefCell::new(Vec::<serde_json::Value>::new());
    let pa = std::cell::RefCell::new(Vec::<serde_json::Value>::new());
    let runs = std::cell::RefCell::new(Vec::<(&'static str, serde_json::Value)>::new());
    let styles: Vec<String> = ["Regular", "Italic", "Medium", "Medium Italic", "Semibold", "Semibold Italic", "Bold", "Bold Italic", "Light", "Light Italic", "Black"].iter().map(|s| s.to_string()).collect();

    // Huruf dan gaya huruf.
    stack(
        ui,
        |ui| {
            if let Some(f) = kit::font_combo(ui, "cb-font", &t.font, &fonts, 150.0) {
                ch.borrow_mut().push(json!({ "fontFamily": f }));
            }
        },
        |ui| {
            if let Some(s) = kit::combo(ui, "cb-style", &t.style, &styles, 150.0) {
                ch.borrow_mut().push(json!({ "fontStyle": s }));
            }
        },
    );
    group_sep(ui);
    // Ukuran dan spasi baris.
    stack(
        ui,
        |ui| {
            let mut size = t.size;
            if field(ui, Icon::FontSize, "Ukuran huruf", &mut size, "pt", 1.0..=1296.0, 0.5, 1, 62.0) {
                ch.borrow_mut().push(json!({ "size": size }));
            }
        },
        |ui| {
            let mut leading = t.leading.unwrap_or(t.size * 1.2);
            if field(ui, Icon::Leading, "Spasi baris (leading)", &mut leading, "pt", 0.0..=5000.0, 0.5, 1, 62.0) {
                ch.borrow_mut().push(json!({ "leading": { "kind": "points", "value": leading } }));
            }
        },
    );
    group_sep(ui);
    // Kapital, posisi, garis, tebal/miring.
    let bold = selinfo::is_bold(&t.style);
    let italic = selinfo::is_italic(&t.style);
    stack(
        ui,
        |ui| {
            use tataletak_doc::{Capitalization as C, Position as P};
            if text_toggle(ui, "TT", t.caps == C::AllCaps, "Kapital semua") {
                ch.borrow_mut().push(json!({ "capitalization": if t.caps == C::AllCaps { "normal" } else { "allCaps" } }));
            }
            if toggle(ui, Icon::Superscript, t.position == P::Superscript, "Superskrip") {
                ch.borrow_mut().push(json!({ "position": if t.position == P::Superscript { "normal" } else { "superscript" } }));
            }
            if toggle(ui, Icon::Underline, t.underline, "Garis bawah") {
                ch.borrow_mut().push(json!({ "underline": !t.underline }));
            }
            if toggle(ui, Icon::Bold, bold, "Tebal") {
                ch.borrow_mut().push(json!({ "fontStyle": selinfo::with_flags(!bold, italic) }));
            }
        },
        |ui| {
            use tataletak_doc::{Capitalization as C, Position as P};
            if text_toggle(ui, "Tᴛ", t.caps == C::SmallCaps, "Kapital kecil") {
                ch.borrow_mut().push(json!({ "capitalization": if t.caps == C::SmallCaps { "normal" } else { "smallCaps" } }));
            }
            if toggle(ui, Icon::Subscript, t.position == P::Subscript, "Subskrip") {
                ch.borrow_mut().push(json!({ "position": if t.position == P::Subscript { "normal" } else { "subscript" } }));
            }
            if toggle(ui, Icon::Strike, t.strike, "Coret") {
                ch.borrow_mut().push(json!({ "strikethrough": !t.strike }));
            }
            if toggle(ui, Icon::Italic, italic, "Miring") {
                ch.borrow_mut().push(json!({ "fontStyle": selinfo::with_flags(bold, !italic) }));
            }
        },
    );
    group_sep(ui);
    // Kerning dan tracking.
    stack(
        ui,
        |ui| {
            let r = ui.allocate_exact_size(egui::vec2(14.0, 22.0), egui::Sense::hover()).1.on_hover_text("Kerning");
            icons::paint(ui.painter(), egui::Rect::from_center_size(r.rect.center(), egui::vec2(13.0, 13.0)), Icon::Kerning, theme::TEXT_DIM);
            let items: Vec<String> = ["Metrik", "Optik", "0"].iter().map(|s| s.to_string()).collect();
            if let Some(k) = kit::combo(ui, "cb-kern", &kerning_label(t.kerning), &items, 62.0) {
                let kind = match k.as_str() {
                    "Optik" => "optical",
                    "0" => "none",
                    _ => "metrics",
                };
                ch.borrow_mut().push(json!({ "kerning": { "kind": kind } }));
            }
        },
        |ui| {
            let mut tr = t.tracking;
            if field(ui, Icon::Tracking, "Tracking (1/1000 em)", &mut tr, "", -1000.0..=10000.0, 5.0, 0, 62.0) {
                ch.borrow_mut().push(json!({ "tracking": tr }));
            }
        },
    );
    group_sep(ui);
    // Skala vertikal dan horizontal.
    stack(
        ui,
        |ui| {
            let mut v = t.v_scale * 100.0;
            if field(ui, Icon::VScale, "Skala vertikal", &mut v, "%", 1.0..=1000.0, 1.0, 0, 58.0) {
                ch.borrow_mut().push(json!({ "vScale": v / 100.0 }));
            }
        },
        |ui| {
            let mut h = t.h_scale * 100.0;
            if field(ui, Icon::HScale, "Skala horizontal", &mut h, "%", 1.0..=1000.0, 1.0, 0, 58.0) {
                ch.borrow_mut().push(json!({ "hScale": h / 100.0 }));
            }
        },
    );
    group_sep(ui);
    // Geser garis dasar dan kemiringan.
    stack(
        ui,
        |ui| {
            let mut b = t.baseline_shift;
            if field(ui, Icon::Baseline, "Geser garis dasar (baseline shift)", &mut b, "pt", -5000.0..=5000.0, 0.5, 1, 58.0) {
                ch.borrow_mut().push(json!({ "baselineShift": b }));
            }
        },
        |ui| {
            let mut k = t.skew;
            if field(ui, Icon::Skew, "Miring palsu (skew)", &mut k, "°", -85.0..=85.0, 1.0, 0, 58.0) {
                ch.borrow_mut().push(json!({ "skew": k }));
            }
        },
    );
    group_sep(ui);
    // Gaya karakter dan bahasa.
    stack(
        ui,
        |ui| {
            let r = ui.allocate_exact_size(egui::vec2(14.0, 22.0), egui::Sense::hover()).1.on_hover_text("Gaya karakter");
            icons::paint(ui.painter(), egui::Rect::from_center_size(r.rect.center(), egui::vec2(13.0, 13.0)), Icon::Text, theme::TEXT_DIM);
            let cur = if t.char_style.is_empty() || t.char_style == "[None]" { "[Tanpa gaya]".to_string() } else { t.char_style.clone() };
            if let Some(n) = kit::combo(ui, "cb-cstyle", &cur, &char_styles, 120.0) {
                runs.borrow_mut().push(("style.character.apply", json!({ "name": n })));
            }
        },
        |ui| {
            let r = ui.allocate_exact_size(egui::vec2(14.0, 22.0), egui::Sense::hover()).1.on_hover_text("Bahasa (ejaan dan pemenggalan kata)");
            icons::paint(ui.painter(), egui::Rect::from_center_size(r.rect.center(), egui::vec2(13.0, 13.0)), Icon::Language, theme::TEXT_DIM);
            let langs: Vec<String> = ["Indonesian", "English: USA", "English: UK", "[No Language]"].iter().map(|s| s.to_string()).collect();
            if let Some(l) = kit::combo(ui, "cb-lang", &t.language, &langs, 120.0) {
                ch.borrow_mut().push(json!({ "language": l }));
            }
        },
    );
    group_sep(ui);
    // Paragraf: perataan.
    let cur = align_name(t.align);
    stack(
        ui,
        |ui| {
            for (icon, a, tip) in [(Icon::AlignLeft, "left", "Rata kiri"), (Icon::AlignCenter, "center", "Rata tengah"), (Icon::AlignRight, "right", "Rata kanan"), (Icon::Justify, "leftJustified", "Rata kiri-kanan, baris akhir rata kiri")] {
                if toggle(ui, icon, cur == a, tip) {
                    pa.borrow_mut().push(json!({ "align": a }));
                }
            }
        },
        |ui| {
            for (label, a, tip) in [("≡c", "centerJustified", "Rata kiri-kanan, baris akhir di tengah"), ("≡r", "rightJustified", "Rata kiri-kanan, baris akhir rata kanan"), ("≡", "fullyJustified", "Rata kiri-kanan penuh (termasuk baris akhir)"), ("⇥", "towardsSpine", "Rata ke arah punggung buku")] {
                if text_toggle(ui, label, cur == a, tip) {
                    pa.borrow_mut().push(json!({ "align": a }));
                }
            }
        },
    );
    group_sep(ui);
    // Paragraf: inden.
    stack(
        ui,
        |ui| {
            let mut v = t.left_indent;
            if field(ui, Icon::IndentLeft, "Inden kiri", &mut v, "pt", 0.0..=5000.0, 1.0, 1, 58.0) {
                pa.borrow_mut().push(json!({ "leftIndent": v }));
            }
            let mut f = t.first_indent;
            if field(ui, Icon::IndentFirst, "Inden baris pertama", &mut f, "pt", -5000.0..=5000.0, 1.0, 1, 58.0) {
                pa.borrow_mut().push(json!({ "firstLineIndent": f }));
            }
        },
        |ui| {
            let mut v = t.right_indent;
            if field(ui, Icon::IndentRight, "Inden kanan", &mut v, "pt", 0.0..=5000.0, 1.0, 1, 58.0) {
                pa.borrow_mut().push(json!({ "rightIndent": v }));
            }
            let mut d = t.drop_cap_lines as f64;
            if field(ui, Icon::Type, "Huruf awal besar (drop cap): jumlah baris", &mut d, "", 0.0..=25.0, 1.0, 0, 58.0) {
                pa.borrow_mut().push(json!({ "dropCapLines": d as u32, "dropCapChars": if d > 0.0 { 1 } else { 0 } }));
            }
        },
    );
    group_sep(ui);
    // Paragraf: spasi sebelum/sesudah.
    stack(
        ui,
        |ui| {
            let mut v = t.space_before;
            if field(ui, Icon::SpaceBefore, "Spasi sebelum paragraf", &mut v, "pt", 0.0..=5000.0, 1.0, 1, 58.0) {
                pa.borrow_mut().push(json!({ "spaceBefore": v }));
            }
        },
        |ui| {
            let mut v = t.space_after;
            if field(ui, Icon::SpaceAfter, "Spasi sesudah paragraf", &mut v, "pt", 0.0..=5000.0, 1.0, 1, 58.0) {
                pa.borrow_mut().push(json!({ "spaceAfter": v }));
            }
        },
    );
    group_sep(ui);
    // Gaya paragraf dan pemenggalan.
    stack(
        ui,
        |ui| {
            let r = ui.allocate_exact_size(egui::vec2(14.0, 22.0), egui::Sense::hover()).1.on_hover_text("Gaya paragraf");
            icons::paint(ui.painter(), egui::Rect::from_center_size(r.rect.center(), egui::vec2(13.0, 13.0)), Icon::Styles, theme::TEXT_DIM);
            let cur = if t.para_style.is_empty() { "[Paragraf dasar]".to_string() } else { t.para_style.clone() };
            if let Some(n) = kit::combo(ui, "cb-pstyle", &cur, &para_styles, 130.0) {
                runs.borrow_mut().push(("style.paragraph.apply", json!({ "name": n })));
            }
        },
        |ui| {
            let mut h = t.hyphenate;
            if ui.checkbox(&mut h, RichText::new("Pemenggalan").size(11.0)).on_hover_text("Pemenggalan kata otomatis").changed() {
                pa.borrow_mut().push(json!({ "hyphenate": h }));
            }
        },
    );
    for a in ch.into_inner() {
        apply_char(app, a);
    }
    for a in pa.into_inner() {
        apply_para(app, a);
    }
    for (id, p) in runs.into_inner() {
        app.run(id, p);
    }
}

pub fn align_name(a: Align) -> &'static str {
    match a {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
        Align::LeftJustified => "leftJustified",
        Align::CenterJustified => "centerJustified",
        Align::RightJustified => "rightJustified",
        Align::FullyJustified => "fullyJustified",
        Align::TowardsSpine => "towardsSpine",
        Align::AwayFromSpine => "awayFromSpine",
    }
}

/// Batas pilihan (koordinat spread), untuk posisi dan ukuran.
pub fn selection_bounds(app: &Studio) -> Option<tataletak_geom::Rect> {
    bounds_of(&app.session)
}

/// Batas pilihan di sesi `s` (koordinat spread).
pub fn bounds_of(s: &tataletak_engine::Session) -> Option<tataletak_geom::Rect> {
    let st = s.active()?;
    let doc = &st.doc;
    let mut out: Option<tataletak_geom::Rect> = None;
    for id in &st.selection.items {
        let (Some(loc), Some(it)) = (doc.find(*id), doc.item(*id)) else { continue };
        // Batas item (grup: gabungan anaknya) di koordinat spread.
        let a = doc.parent_xf(&loc);
        let b = it.bounds();
        for p in [(b.x0, b.y0), (b.x1, b.y0), (b.x1, b.y1), (b.x0, b.y1)] {
            let q = a * tataletak_geom::Point::new(p.0, p.1);
            let r = tataletak_geom::Rect::new(q.x, q.y, q.x, q.y);
            out = Some(out.map_or(r, |o| o.union(r)));
        }
    }
    out
}

const PT_PER_MM: f64 = 72.0 / 25.4;

/// Kolom X, Y, L, T (mm) untuk objek terpilih. `compact`: satu baris (bilah kontrol).
pub fn geometry_fields(app: &mut Studio, ui: &mut Ui, compact: bool) {
    let Some(b) = selection_bounds(app) else { return };
    let (mut x, mut y, mut w, mut h) = (b.x0 / PT_PER_MM, b.y0 / PT_PER_MM, b.width() / PT_PER_MM, b.height() / PT_PER_MM);
    let mut moved = false;
    let mut sized = false;
    let mut field = |ui: &mut Ui, label: &str, v: &mut f64, size: bool| {
        kit::label(ui, label);
        let ch = kit::num(ui, v, "mm", if size { 0.1..=5000.0 } else { -5000.0..=5000.0 }, 0.25);
        if size {
            sized |= ch;
        } else {
            moved |= ch;
        }
    };
    if compact {
        field(ui, "X", &mut x, false);
        field(ui, "Y", &mut y, false);
        field(ui, "L", &mut w, true);
        field(ui, "T", &mut h, true);
    } else {
        kit::grid(ui, "geo-grid", |ui| {
            field(ui, "X", &mut x, false);
            ui.end_row();
            field(ui, "Y", &mut y, false);
            ui.end_row();
            field(ui, "Lebar", &mut w, true);
            ui.end_row();
            field(ui, "Tinggi", &mut h, true);
            ui.end_row();
        });
    }
    let (nx, ny) = (x * PT_PER_MM, y * PT_PER_MM);
    if moved {
        app.run("transform.move", json!({ "dx": nx - b.x0, "dy": ny - b.y0 }));
    }
    if sized {
        app.run("transform.resize", json!({ "from": [b.x0, b.y0, b.x1, b.y1], "to": [nx, ny, nx + w * PT_PER_MM, ny + h * PT_PER_MM] }));
    }
}

/// Sudut putar objek terpilih pertama (derajat, berlawanan jarum jam).
pub fn selection_angle(app: &Studio) -> Option<f64> {
    let st = app.session.active()?;
    let id = *st.selection.items.first()?;
    let c = st.doc.item(id)?.xf.as_coeffs();
    let a = -c[1].atan2(c[0]).to_degrees();
    Some(if a.abs() < 1e-6 { 0.0 } else { a })
}

/// Putar, balik, dan hapus: kontrol yang sama di bilah kontrol dan menu klik kanan.
pub fn rotate_controls(app: &mut Studio, ui: &mut Ui) {
    if let Some(cur) = selection_angle(app) {
        kit::label(ui, "∠");
        let mut a = (cur * 10.0).round() / 10.0;
        let changed = kit::number(ui, &mut a, "°", -360.0..=360.0, 1.0, 1, 62.0);
        if changed && (a - cur).abs() > 1e-6 {
            app.run("transform.rotate", json!({ "angle": a - cur }));
        }
    }
    if let Some(i) = kit::segmented(
        ui,
        &[
            (Seg::Icon(Icon::RotateLeft), "Putar 90° ke kiri", false),
            (Seg::Icon(Icon::RotateRight), "Putar 90° ke kanan", false),
            (Seg::Icon(Icon::FlipH), "Balik mendatar", false),
            (Seg::Icon(Icon::FlipV), "Balik tegak", false),
        ],
    ) {
        match i {
            0 => app.run("transform.rotate", json!({ "angle": 90 })),
            1 => app.run("transform.rotate", json!({ "angle": -90 })),
            2 => app.run("transform.flip", json!({ "axis": "horizontal" })),
            _ => app.run("transform.flip", json!({ "axis": "vertical" })),
        };
    }
}

/// Mode lilit teks objek terpilih pertama.
pub fn wrap_mode(app: &Studio) -> Option<tataletak_doc::WrapMode> {
    let st = app.session.active()?;
    let id = *st.selection.items.first()?;
    Some(st.doc.item(id)?.wrap.mode)
}

pub fn wrap_controls(app: &mut Studio, ui: &mut Ui) {
    use tataletak_doc::WrapMode as W;
    let cur = wrap_mode(app);
    if let Some(i) = kit::segmented(
        ui,
        &[
            (Seg::Text("Tanpa lilit"), "Teks tidak melilit objek (bisa tertimpa)", cur == Some(W::None)),
            (Seg::Text("Kotak"), "Teks melilit kotak objek (seperti Word: Square)", cur == Some(W::BoundingBox)),
            (Seg::Text("Kontur"), "Teks mengikuti bentuk gambar (Word: Tight)", cur == Some(W::Contour)),
            (Seg::Text("Atas-bawah"), "Teks di atas dan di bawah objek saja (Word: Top and Bottom)", cur == Some(W::JumpObject)),
        ],
    ) {
        let p = match i {
            0 => json!({ "mode": "none" }),
            1 => json!({ "mode": "boundingBox", "offset": 6 }),
            2 => json!({ "mode": "contour", "offset": 6, "contour": "boundingBox" }),
            _ => json!({ "mode": "jumpObject", "offset": 6 }),
        };
        app.run("object.textWrap", p);
    }
}

fn object_controls(app: &mut Studio, ui: &mut Ui) {
    geometry_fields(app, ui, true);
    group_sep(ui);
    rotate_controls(app, ui);
    group_sep(ui);
    kit::label(ui, "Lilit teks");
    wrap_controls(app, ui);
    group_sep(ui);
    if let Some(i) = kit::segmented(
        ui,
        &[
            (Seg::Icon(Icon::FitFill), "Penuhi bingkai (proporsional)", false),
            (Seg::Icon(Icon::FitContain), "Muatkan ke bingkai (proporsional)", false),
            (Seg::Icon(Icon::Center), "Pusatkan isi", false),
        ],
    ) {
        let mode = ["fillProportionally", "fitProportionally", "centerContent"][i];
        app.run("object.fit", json!({ "mode": mode }));
    }
    group_sep(ui);
    if let Some(i) = kit::segmented(
        ui,
        &[(Seg::Icon(Icon::Front), "Bawa ke paling depan", false), (Seg::Icon(Icon::Back), "Kirim ke paling belakang", false), (Seg::Icon(Icon::Group), "Kelompokkan", false), (Seg::Icon(Icon::Lock), "Kunci", false)],
    ) {
        let id = ["object.bringToFront", "object.sendToBack", "object.group", "object.lock"][i];
        app.run(id, json!({}));
    }
    group_sep(ui);
    if kit::segmented(ui, &[(Seg::Icon(Icon::Trash), "Hapus objek (Delete / ⌫)", false)]).is_some() {
        app.run("edit.clear", json!({}));
    }
}
