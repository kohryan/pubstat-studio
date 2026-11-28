//! Nomor halaman dan running title (pedoman 4.1.3–4.1.4) pada halaman induk, dengan gaya
//! karakter "Nomor Halaman", "Running Title", dan "Pemisah Folio" agar mudah diubah, serta preset
//! tampilan (meniru publikasi BPS yang sudah lolos pemeriksaan).
//!
//! Halaman kiri (genap): nomor di sisi luar + judul buku. Halaman kanan (ganjil): judul bab +
//! nomor di sisi luar. Halaman induk tanpa running title hanya memuat nomor.

use serde_json::{Value, json};
use tataletak_doc::PageSide;
use tataletak_engine::Session;

use crate::bps::{Folio, MASTERS, VAR_CHAPTER, VAR_TITLE, parent_index};

pub const CS_NUMBER: &str = "Nomor Halaman";
pub const CS_RUNNING: &str = "Running Title";
pub const CS_SEPARATOR: &str = "Pemisah Folio";
pub const SW_FOLIO: &str = "Warna Folio";
const TAG: &str = "ps-folio";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    /// Polos: running title & nomor kecil, sewarna teks.
    Sederhana,
    /// "Pendahuluan | 3": running title miring, garis tegak, nomor tebal (Statistik Pemuda).
    GarisTegak,
    /// Nomor besar tebal berwarna, running title miring berwarna (IKK).
    NomorBesar,
    /// Running title huruf kapital berspasi, titik tengah, nomor tebal.
    Kapital,
    /// Nomor putih di dalam kotak berwarna di sisi luar.
    Kotak,
}

impl Preset {
    pub const ALL: [Preset; 5] = [Preset::Sederhana, Preset::GarisTegak, Preset::NomorBesar, Preset::Kapital, Preset::Kotak];

    pub fn label(self) -> &'static str {
        match self {
            Preset::Sederhana => "Sederhana",
            Preset::GarisTegak => "Garis tegak",
            Preset::NomorBesar => "Nomor besar berwarna",
            Preset::Kapital => "Kapital berspasi",
            Preset::Kotak => "Nomor dalam kotak",
        }
    }

    /// Contoh halaman kanan: (running title, pemisah, nomor).
    pub fn sample(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Preset::Sederhana => ("Pendahuluan", "     ", "3"),
            Preset::GarisTegak => ("Pendahuluan", " | ", "3"),
            Preset::NomorBesar => ("Pendahuluan", "   ", "3"),
            Preset::Kapital => ("PENDAHULUAN", "  ·  ", "3"),
            Preset::Kotak => ("Pendahuluan", "   ", "3"),
        }
    }

    fn separator(self) -> &'static str {
        self.sample().1
    }

    /// (gaya nomor, gaya running title, gaya pemisah) sebagai atribut karakter.
    fn styles(self) -> (Value, Value, Value) {
        let base = crate::fonts::DEFAULT_FAMILY;
        match self {
            Preset::Sederhana => (
                json!({ "fontFamily": base, "fontStyle": "Regular", "size": 9.0, "fill": "[Black]" }),
                json!({ "fontFamily": base, "fontStyle": "Regular", "size": 8.5, "fill": "[Black]", "capitalization": "normal", "tracking": 0 }),
                json!({ "fontFamily": base, "fontStyle": "Regular", "size": 8.5, "fill": "[Black]" }),
            ),
            Preset::GarisTegak => (
                json!({ "fontFamily": base, "fontStyle": "Bold", "size": 10.0, "fill": "[Black]" }),
                json!({ "fontFamily": base, "fontStyle": "Italic", "size": 9.0, "fill": "[Black]", "capitalization": "normal", "tracking": 0 }),
                json!({ "fontFamily": base, "fontStyle": "Regular", "size": 10.0, "fill": "[Black]" }),
            ),
            Preset::NomorBesar => (
                json!({ "fontFamily": base, "fontStyle": "Bold", "size": 20.0, "fill": SW_FOLIO }),
                json!({ "fontFamily": base, "fontStyle": "Italic", "size": 10.0, "fill": SW_FOLIO, "capitalization": "normal", "tracking": 0 }),
                json!({ "fontFamily": base, "fontStyle": "Regular", "size": 10.0, "fill": SW_FOLIO }),
            ),
            Preset::Kapital => (
                json!({ "fontFamily": base, "fontStyle": "Bold", "size": 9.5, "fill": SW_FOLIO }),
                json!({ "fontFamily": base, "fontStyle": "Regular", "size": 8.0, "fill": "[Black]", "capitalization": "allCaps", "tracking": 120 }),
                json!({ "fontFamily": base, "fontStyle": "Bold", "size": 9.0, "fill": SW_FOLIO }),
            ),
            Preset::Kotak => (
                json!({ "fontFamily": base, "fontStyle": "Bold", "size": 10.0, "fill": "[Paper]" }),
                json!({ "fontFamily": base, "fontStyle": "Italic", "size": 9.0, "fill": SW_FOLIO, "capitalization": "normal", "tracking": 0 }),
                json!({ "fontFamily": base, "fontStyle": "Regular", "size": 9.0, "fill": SW_FOLIO }),
            ),
        }
    }

    /// Tinggi bingkai folio (pt).
    fn height(self) -> f64 {
        if self == Preset::NomorBesar { 26.0 } else { 16.0 }
    }
}

fn run(s: &mut Session, id: &str, p: Value) -> Result<Value, String> {
    s.execute(id, &p).map_err(|e| format!("{id}: {e}"))
}

/// Buat/perbarui gaya karakter folio dan swatch warnanya.
pub fn ensure_styles(s: &mut Session, preset: Preset) {
    let has_sw = s.active().is_some_and(|st| st.doc.swatches.iter().any(|w| w.name == SW_FOLIO));
    if !has_sw {
        let _ = run(s, "swatch.create", json!({ "name": SW_FOLIO, "color": "#0F4C9A" }));
    }
    let names: Vec<String> = s.active().map(|st| st.doc.styles.character.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
    let (num, rt, sep) = preset.styles();
    for (name, chars) in [(CS_NUMBER, num), (CS_RUNNING, rt), (CS_SEPARATOR, sep)] {
        let id = if names.iter().any(|n| n == name) { "style.character.edit" } else { "style.character.create" };
        if run(s, id, json!({ "name": name, "chars": chars.clone() })).is_err() {
            // Atribut yang belum dikenal mesin: ulangi tanpa kapitalisasi/tracking.
            let mut c = chars;
            if let Some(o) = c.as_object_mut() {
                o.remove("capitalization");
                o.remove("tracking");
            }
            let _ = run(s, id, json!({ "name": name, "chars": c }));
        }
    }
}

#[derive(Clone, Copy)]
enum Piece {
    Number,
    Running(&'static str),
    Sep,
}

/// Tulis potongan folio ke bingkai `frame` dan terapkan gaya karakter masing-masing.
fn write_pieces(s: &mut Session, frame: &Value, at: [f64; 2], pieces: &[Piece], preset: Preset, align: &str) -> Result<(), String> {
    run(s, "text.placeCaret", json!({ "frame": frame, "point": at }))?;
    let story = s.active().and_then(|st| st.selection.text).map(|t| t.story.0).ok_or("Kursor folio hilang.")?;
    let pos = |s: &Session| s.active().and_then(|st| st.selection.text).map_or(0, |t| t.range().start);
    let mut ranges = Vec::new();
    for p in pieces {
        let start = pos(s);
        match p {
            Piece::Number => {
                run(s, "text.insert", json!({ "text": "\u{E000}", "raw": true }))?;
            }
            Piece::Running(var) => {
                run(s, "variables.insert", json!({ "name": var }))?;
            }
            Piece::Sep => {
                run(s, "text.insert", json!({ "text": preset.separator(), "raw": true }))?;
            }
        }
        ranges.push((start, pos(s), *p));
    }
    run(s, "edit.selectAll", json!({}))?;
    let _ = run(s, "type.para", json!({ "attrs": { "align": align, "spaceBefore": 0, "spaceAfter": 0, "firstLineIndent": 0, "leftIndent": 0 } }));
    for (a, b, p) in ranges {
        let name = match p {
            Piece::Number => CS_NUMBER,
            Piece::Running(_) => CS_RUNNING,
            Piece::Sep => CS_SEPARATOR,
        };
        run(s, "text.select", json!({ "story": story, "anchor": a, "focus": b }))?;
        run(s, "style.character.apply", json!({ "name": name }))?;
    }
    let _ = run(s, "edit.deselectAll", json!({}));
    Ok(())
}

/// Hapus folio lama di halaman induk `index` (bingkai bernama ps-folio, atau bingkai berisi
/// penanda nomor halaman, juga kotak nomor).
fn clear(s: &mut Session, index: usize) {
    let ids: Vec<u64> = s
        .active()
        .and_then(|st| {
            let sp = st.doc.parents.get(index)?;
            Some(
                sp.items
                    .iter()
                    .filter(|it| {
                        it.name.starts_with(TAG) || it.text_frame().and_then(|tf| st.doc.stories.get(&tf.story)).is_some_and(|story| story.text.contains('\u{E000}'))
                    })
                    .map(|it| it.id.0)
                    .collect(),
            )
        })
        .unwrap_or_default();
    if !ids.is_empty() {
        let _ = run(s, "edit.clear", json!({ "ids": ids }));
    }
}

/// Pasang folio pada semua halaman induk BPS sesuai `preset`.
pub fn apply(s: &mut Session, preset: Preset) -> Result<(), String> {
    ensure_styles(s, preset);
    for (prefix, _, folio) in MASTERS {
        if folio == Folio::None {
            continue;
        }
        let Some(index) = parent_index(s, prefix) else { continue };
        clear(s, index);
        let pages: Vec<(f64, f64, f64, f64, f64, PageSide)> = s
            .active()
            .and_then(|st| st.doc.parents.get(index).map(|sp| sp.pages.iter().map(|p| (p.x, p.width, p.height, p.margins.inside, p.margins.bottom, p.side)).collect()))
            .unwrap_or_default();
        let outside = s.active().and_then(|st| st.doc.parents.get(index)?.pages.first().map(|p| p.margins.outside)).unwrap_or(36.0);
        let spread = json!({ "kind": "parent", "index": index });
        for (x, w, h, inside, mb, side) in pages {
            let verso = side == PageSide::Left;
            let (l, r) = if verso { (outside, inside) } else if side == PageSide::Right { (inside, outside) } else { (inside, outside) };
            let fh = preset.height();
            let y = h - mb + (mb - fh) * 0.35;
            let (x0, x1) = (x + l, x + w - r);
            let pieces: Vec<Piece> = match (folio, verso) {
                (Folio::Running, true) => vec![Piece::Number, Piece::Sep, Piece::Running(VAR_TITLE)],
                (Folio::Running, false) => vec![Piece::Running(VAR_CHAPTER), Piece::Sep, Piece::Number],
                _ => vec![Piece::Number],
            };
            let align = if side == PageSide::Single { "center" } else if verso { "left" } else { "right" };
            // Kotak berwarna di sisi luar dengan nomor di tengahnya (preset Kotak); running title
            // di bingkai sendiri sesudah kotak agar tidak bertumpuk.
            let mut rect = [x0, y, x1, y + fh];
            let mut pieces = pieces;
            if preset == Preset::Kotak {
                let bw = 26.0;
                let bx = if verso || side == PageSide::Single && false { x0 } else { x1 - bw };
                let box_rect = [bx, y - 3.0, bx + bw, y + fh + 3.0];
                if let Ok(rr) = run(s, "frame.create", json!({ "spread": spread.clone(), "rect": box_rect, "content": "text" })) {
                    let id = rr.get("id").cloned().unwrap_or(Value::Null);
                    let _ = run(s, "object.fill", json!({ "ids": [id.clone()], "swatch": SW_FOLIO }));
                    let _ = run(s, "object.textFrameOptions", json!({ "ids": [id.clone()], "inset": 0, "verticalJustification": "center", "ignoreWrap": true }));
                    write_pieces(s, &id, [box_rect[0] + 1.0, box_rect[1] + 1.0], &[Piece::Number], preset, "center")?;
                    let _ = run(s, "object.rename", json!({ "ids": [id], "name": TAG }));
                }
                pieces.retain(|p| matches!(p, Piece::Running(_)));
                if verso {
                    rect[0] += bw + 8.0;
                } else {
                    rect[2] -= bw + 8.0;
                }
            }
            if !pieces.is_empty() {
                let r = run(s, "frame.create", json!({ "spread": spread.clone(), "rect": rect, "content": "text" }))?;
                let id = r.get("id").cloned().unwrap_or(Value::Null);
                let _ = run(s, "object.textFrameOptions", json!({ "ids": [id.clone()], "inset": 0, "verticalJustification": "center", "ignoreWrap": true }));
                write_pieces(s, &id, [rect[0] + 1.0, rect[1] + 1.0], &pieces, preset, align)?;
                let _ = run(s, "object.rename", json!({ "ids": [id], "name": TAG }));
            }
            let _ = run(s, "edit.deselectAll", json!({}));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folio_presets_use_character_styles_on_all_numbered_parents() {
        let t = bps_pedoman::template("buku-b5").unwrap();
        let mut s = Session::new();
        let id = bps_pedoman::Identity { title: "Uji".into(), ..bps_pedoman::Identity::new_for_current_year() };
        crate::bps::create(&mut s, t, &id, &t.layout()).unwrap();
        for p in Preset::ALL {
            apply(&mut s, p).unwrap_or_else(|e| panic!("{p:?}: {e}"));
            let st = s.active().unwrap();
            let doc = &st.doc;
            // Setiap induk bernomor punya dua bingkai folio (spread berhadapan) dengan nomor halaman.
            for (prefix, _, folio) in MASTERS {
                let i = parent_index(&s, prefix).unwrap();
                let frames: Vec<_> = doc.parents[i].items.iter().filter(|it| it.name == TAG).collect();
                if folio == Folio::None {
                    assert!(frames.is_empty(), "{prefix}");
                    continue;
                }
                assert!(frames.len() >= 2, "{p:?} {prefix}");
                let numbered: Vec<_> = frames.iter().filter(|f| doc.stories[&f.text_frame().unwrap().story].text.contains('\u{E000}')).collect();
                assert_eq!(numbered.len(), 2, "{p:?} {prefix}: nomor di kedua halaman");
                for f in numbered {
                    let story = &doc.stories[&f.text_frame().unwrap().story];
                    let pos = story.text.find('\u{E000}').unwrap();
                    assert_eq!(story.char_format_of(pos).style, CS_NUMBER, "{p:?} {prefix}");
                }
            }
            assert!(doc.styles.character.iter().any(|c| c.name == CS_RUNNING));
        }
    }
}
