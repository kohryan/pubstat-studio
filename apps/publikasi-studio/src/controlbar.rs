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
    let tool = app.session.tool_id();
    let tip = match tool {
        "type" => "Klik di dalam bingkai teks untuk menulis, atau seret di halaman untuk membuat bingkai teks baru.",
        "rectangleFrame" => "Seret di halaman untuk membuat bingkai gambar, lalu Tempatkan gambar (⌘D).",
        "selection" => "Klik objek untuk memilih · seret untuk memindah · T untuk menulis · F untuk bingkai gambar.",
        _ => "Seret di halaman untuk menggambar.",
    };
    icons::small(ui, Icon::Info, theme::TEXT_DIM);
    ui.label(RichText::new(tip).color(theme::TEXT_DIM));
    kit::right(ui, |ui| {
        if kit::button(ui, "Tempatkan gambar…", "Tempatkan gambar atau berkas Word ke dokumen (⌘D)") {
            app.place_image();
        }
    });
}

fn text_controls(app: &mut Studio, ui: &mut Ui, t: TextState) {
    let fonts = font_list(app);
    if let Some(f) = kit::combo(ui, "cb-font", &t.font, &fonts, 170.0) {
        apply_char(app, json!({ "fontFamily": f }));
    }
    let styles: Vec<String> = ["Regular", "Italic", "Bold", "Bold Italic", "Light", "Medium", "Semibold", "Black"].iter().map(|s| s.to_string()).collect();
    if let Some(s) = kit::combo(ui, "cb-style", &t.style, &styles, 100.0) {
        apply_char(app, json!({ "fontStyle": s }));
    }
    icons::small(ui, Icon::FontSize, theme::TEXT_DIM);
    let mut size = t.size;
    if kit::num(ui, &mut size, "pt", 1.0..=1296.0, 0.25) {
        apply_char(app, json!({ "size": size }));
    }
    icons::small(ui, Icon::Leading, theme::TEXT_DIM);
    let mut leading = t.leading.unwrap_or(t.size * 1.2);
    if kit::num(ui, &mut leading, "pt", 0.0..=5000.0, 0.25) {
        apply_char(app, json!({ "leading": { "kind": "points", "value": leading } }));
    }
    group_sep(ui);
    let bold = selinfo::is_bold(&t.style);
    let italic = selinfo::is_italic(&t.style);
    if let Some(i) = kit::segmented(
        ui,
        &[
            (Seg::Icon(Icon::Bold), "Tebal", bold),
            (Seg::Icon(Icon::Italic), "Miring", italic),
            (Seg::Icon(Icon::Underline), "Garis bawah", t.underline),
            (Seg::Icon(Icon::Strike), "Coret", t.strike),
        ],
    ) {
        match i {
            0 => apply_char(app, json!({ "fontStyle": selinfo::with_flags(!bold, italic) })),
            1 => apply_char(app, json!({ "fontStyle": selinfo::with_flags(bold, !italic) })),
            2 => apply_char(app, json!({ "underline": !t.underline })),
            _ => apply_char(app, json!({ "strikethrough": !t.strike })),
        }
    }
    group_sep(ui);
    let aligns = [(Icon::AlignLeft, "left", "Rata kiri"), (Icon::AlignCenter, "center", "Rata tengah"), (Icon::AlignRight, "right", "Rata kanan"), (Icon::Justify, "leftJustified", "Rata kiri-kanan")];
    let cur = align_name(t.align);
    let items: Vec<(Seg, &str, bool)> = aligns.iter().map(|(i, a, tip)| (Seg::Icon(*i), *tip, *a == cur)).collect();
    if let Some(i) = kit::segmented(ui, &items) {
        apply_para(app, json!({ "align": aligns[i].1 }));
    }
    group_sep(ui);
    icons::small(ui, Icon::IndentFirst, theme::TEXT_DIM);
    let mut first = t.first_indent;
    if kit::num(ui, &mut first, "pt", -5000.0..=5000.0, 0.25) {
        apply_para(app, json!({ "firstLineIndent": first }));
    }
    icons::small(ui, Icon::SpaceAfter, theme::TEXT_DIM);
    let mut after = t.space_after;
    if kit::num(ui, &mut after, "pt", 0.0..=5000.0, 0.25) {
        apply_para(app, json!({ "spaceAfter": after }));
    }
    kit::right(ui, |ui| {
        ui.label(RichText::new(format!("Gaya: {}", if t.para_style.is_empty() { "[Paragraf dasar]" } else { &t.para_style })).color(theme::TEXT_DIM));
    });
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
