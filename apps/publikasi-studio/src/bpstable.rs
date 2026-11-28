//! Tabel BPS menurut Pedoman Pembuatan Publikasi 2023 (4.4.2):
//! nomor tabel ("Tabel 2.3", tanpa titik, nomor bab + urutan), judul tabel, judul stub, judul
//! kolom, subjudul kolom (dipisah garis horizontal), nomor kolom "(1) (2) …", isi, catatan
//! (opsional), dan sumber. Tabel berwarna: judul kolom, nomor kolom, dan isi dibedakan warna;
//! garis vertikal dihindari. Warna memakai swatch bernama sehingga bisa diganti kapan saja dan
//! semua tabel mengikuti.

use serde_json::{Value, json};
use tataletak_engine::Session;

use crate::app::Studio;


/// Swatch warna tabel: (nama, warna awal, keterangan).
pub const SWATCHES: [(&str, &str, &str); 4] = [
    (SW_HEAD, "#0F4C9A", "Judul & subjudul kolom"),
    (SW_NUM, "#D6E4F5", "Nomor kolom"),
    (SW_BODY, "#F4F7FB", "Isi tabel (baris selang)"),
    (SW_LINE, "#FFFFFF", "Garis pemisah judul–subjudul"),
];
pub const SW_HEAD: &str = "Tabel Judul Kolom";
pub const SW_NUM: &str = "Tabel Nomor Kolom";
pub const SW_BODY: &str = "Tabel Isi";
pub const SW_LINE: &str = "Tabel Garis";

#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub title: String,
    /// Kolom data (tanpa kolom stub).
    pub cols: u32,
    pub rows: u32,
    /// Judul kolom dua tingkat (judul + subjudul).
    pub two_level: bool,
    pub stub: String,
    pub note: String,
    pub source: String,
    /// Baris isi selang-seling berwarna.
    pub zebra: bool,
    /// Tabel berwarna (judul/nomor kolom dibedakan warna) atau hitam-putih bergaris (pedoman
    /// 4.4.2: garis di atas judul kolom, pengapit nomor kolom, dan di bawah tabel).
    pub colored: bool,
    /// Judul 2 tingkat: jumlah subjudul tiap judul kolom (1 = tanpa subjudul).
    pub groups: Vec<u32>,
    /// Isi kolom stub.
    pub preset: StubPreset,
    /// Baris jumlah di akhir (Indonesia / nama provinsi), huruf tebal.
    pub total_row: bool,
    /// Nama administratif melekat ("Kabupaten Pacitan", "Provinsi Jawa Timur").
    pub admin_names: bool,
    /// Tabel lampiran: "Lampiran 1", "Lanjutan Lampiran 1", masuk Daftar Lampiran.
    pub appendix: bool,
}

/// Isi stub: bebas, 38 provinsi, atau kabupaten/kota satu provinsi (urut kode BPS).
#[derive(Clone, Debug, PartialEq)]
pub enum StubPreset {
    Custom,
    Provinces,
    Regencies(String),
}

impl Spec {
    /// Nama baris stub (tanpa baris jumlah).
    pub fn stub_rows(&self) -> Vec<String> {
        match &self.preset {
            StubPreset::Custom => (1..=self.rows.clamp(1, 500)).map(|i| format!("Wilayah {i}")).collect(),
            StubPreset::Provinces => crate::regions::PROVINCES.iter().map(|(_, n)| n.to_string()).collect(),
            StubPreset::Regencies(p) => crate::regions::REGENCIES
                .iter()
                .filter(|(_, pc, _)| pc == p)
                .map(|(_, _, n)| if self.admin_names && !n.starts_with("Kota ") && !n.starts_with("Kepulauan Seribu") { format!("Kabupaten {n}") } else if self.admin_names && n.starts_with("Kepulauan Seribu") { format!("Kabupaten Administrasi {n}") } else { n.to_string() })
                .collect(),
        }
    }

    /// Teks baris jumlah.
    pub fn total_label(&self) -> Option<String> {
        if !self.total_row {
            return None;
        }
        Some(match &self.preset {
            StubPreset::Provinces => "Indonesia".to_string(),
            StubPreset::Regencies(p) => crate::regions::PROVINCES.iter().find(|(c, _)| c == p).map_or("Jumlah".into(), |(_, n)| if self.admin_names { format!("Provinsi {n}") } else { n.to_string() }),
            StubPreset::Custom => "Jumlah".to_string(),
        })
    }

    /// Jumlah baris isi tabel.
    pub fn body_rows(&self) -> u32 {
        self.stub_rows().len() as u32 + u32::from(self.total_row)
    }
}

impl Default for Spec {
    fn default() -> Self {
        Self {
            title: "Judul Tabel Menurut Wilayah (satuan), 2026".into(),
            cols: 4,
            rows: 5,
            two_level: false,
            stub: "Kabupaten/Kota".into(),
            note: String::new(),
            source: "Badan Pusat Statistik, [nama kegiatan statistik]".into(),
            zebra: true,
            colored: true,
            groups: vec![2, 2],
            preset: StubPreset::Custom,
            total_row: false,
            admin_names: true,
            appendix: false,
        }
    }
}

fn run(s: &mut Session, id: &str, p: Value) -> Result<Value, String> {
    s.execute(id, &p).map_err(|e| format!("{id}: {e}"))
}

fn rgb_of(hex: &str) -> [u8; 3] {
    let h = hex.trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).unwrap_or(0);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

/// Pastikan swatch tabel dan gaya paragraf tabel ada di dokumen.
pub fn ensure_resources(s: &mut Session) {
    let have: Vec<String> = s.active().map(|st| st.doc.swatches.iter().map(|w| w.name.clone()).collect()).unwrap_or_default();
    for (name, color, _) in SWATCHES {
        if !have.iter().any(|n| n == name) {
            let _ = run(s, "swatch.create", json!({ "name": name, "color": color }));
        }
    }
    let cfg = crate::captions::load(s);
    crate::captions::ensure_styles(s, &cfg);
}

/// Warna swatch tabel saat ini (untuk panel).
pub fn swatch_color(s: &Session, name: &str) -> Option<[u8; 3]> {
    let st = s.active()?;
    let w = st.doc.swatches.iter().find(|w| w.name == name)?;
    match &w.value {
        tataletak_color::SwatchValue::Color { color, .. } => {
            let c = color.to_rgba8(1.0);
            Some([c[0], c[1], c[2]])
        }
        _ => None,
    }
}

pub fn default_color(name: &str) -> [u8; 3] {
    SWATCHES.iter().find(|(n, ..)| *n == name).map_or([0, 0, 0], |(_, c, _)| rgb_of(c))
}

/// Ganti warna swatch tabel: semua tabel BPS di dokumen ikut berubah.
pub fn set_color(app: &mut Studio, name: &str, rgb: [u8; 3]) {
    ensure_resources(&mut app.session);
    app.run("swatch.options", json!({ "name": name, "color": format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]) }));
}

/// Sisipkan tabel BPS lengkap di titik sisip.
pub fn insert(app: &mut Studio, spec: &Spec) {
    crate::components::insert_table(app, spec);
    let status = app.status.take();
    app.refresh_lists();
    app.status = status;
}

/// Sisipkan tabel BPS di titik sisip teks sesi `s`.
pub fn insert_at_caret(s: &mut Session, spec: &Spec) -> Result<String, String> {
    {
        ensure_resources(s);
        let cfg = crate::captions::load(s);
        let kind = if spec.appendix { crate::captions::Kind::Appendix } else { crate::captions::Kind::Table };
        // Lampiran bernomor urut 1, 2, … (satu level).
        let number = crate::captions::next_number(s, kind, cfg.two_level && !spec.appendix);
        let (story, _) = crate::captions::start_paragraph(s)?;
        // Nomor & judul di atas tabel (4.4.2 butir 1–2).
        crate::captions::write_caption(s, kind, &cfg, &number, &spec.title)?;
        run(s, "style.paragraph.apply", json!({ "name": "Isi Teks" })).ok();
        let table_at = s.active().and_then(|st| st.selection.text).map(|t| t.range().start).ok_or("Titik sisip hilang.")?;
        run(s, "text.insert", json!({ "text": "\n", "raw": true }))?;
        // Catatan lalu sumber di bawah tabel (butir 7–8); sumber bisa dimatikan atau dihapus.
        let source = cfg.table_source.then(|| if spec.source.trim().is_empty() { cfg.default_source.clone() } else { spec.source.clone() });
        crate::captions::write_note_source(s, &spec.note, source.as_deref(), true)?;
        run(s, "style.paragraph.apply", json!({ "name": "Isi Teks" })).ok();
        // Tabel di paragraf kosong antara judul dan sumber.
        run(s, "text.select", json!({ "story": story.0, "anchor": table_at, "focus": table_at }))?;
        let cols = columns(spec).len();
        let head = if spec.two_level { 3 } else { 2 };
        let r = run(s, "table.insert", json!({ "rows": spec.body_rows().clamp(1, 600), "cols": cols, "headerRows": head }))?;
        let table = r.get("table").cloned().unwrap_or(Value::Null);
        let tstory = r.get("story").cloned().unwrap_or(json!(story.0));
        format_table(s, &tstory, &table, spec)?;
        let _ = run(s, "edit.deselectAll", json!({}));
        Ok(format!("{} {number} disisipkan. Klik sel untuk mengisi; warna bisa diganti di panel Tabel.", kind.word()))
    }
}

/// Isi teks, gabungan sel, warna, garis, dan perataan tabel BPS.
/// Jenis kolom tabel BPS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Col {
    Stub,
    /// Kolom data ke-k (mulai 1).
    Data(i64),
    /// Kolom kosong sempit pemisah antar grup judul kolom (tabel 2 tingkat), agar garis
    /// horizontal judul–subjudul tidak tersambung antar grup.
    Gap,
}

/// Lebar kolom pemisah (pt).
pub const GAP_WIDTH: f64 = 5.0;

/// Susunan kolom: stub, lalu kolom data; pada judul 2 tingkat data dikelompokkan berdua dengan
/// kolom pemisah di antara grup.
pub fn columns(spec: &Spec) -> Vec<Col> {
    let mut out = vec![Col::Stub];
    if spec.two_level {
        let mut k = 1;
        for (gi, g) in spec.groups.iter().take(20).enumerate() {
            if gi > 0 {
                out.push(Col::Gap);
            }
            for _ in 0..(*g).clamp(1, 12) {
                out.push(Col::Data(k));
                k += 1;
            }
        }
    } else {
        for k in 1..=spec.cols.clamp(1, 60) as i64 {
            out.push(Col::Data(k));
        }
    }
    out
}

/// Grup judul kolom (tabel 2 tingkat): (kolom tabel pertama, terakhir).
fn groups(cols: &[Col]) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    let mut start: Option<i64> = None;
    for (i, c) in cols.iter().enumerate() {
        let i = i as i64;
        match c {
            Col::Data(_) => {
                start.get_or_insert(i);
            }
            _ => {
                if let Some(st) = start.take() {
                    out.push((st, i - 1));
                }
            }
        }
    }
    if let Some(st) = start {
        out.push((st, cols.len() as i64 - 1));
    }
    out
}

fn format_table(s: &mut Session, story: &Value, table: &Value, spec: &Spec) -> Result<(), String> {
    let layout = columns(spec);
    let last_col = layout.len() as i64 - 1;
    let gaps: Vec<i64> = layout.iter().enumerate().filter(|(_, c)| **c == Col::Gap).map(|(i, _)| i as i64).collect();
    let data_cols: Vec<i64> = layout.iter().enumerate().filter(|(_, c)| matches!(c, Col::Data(_))).map(|(i, _)| i as i64).collect();
    let two = spec.two_level;
    let head_rows: i64 = if two { 2 } else { 1 };
    let num_row = head_rows;
    let body0 = head_rows + 1;
    let last_row = body0 + spec.body_rows().clamp(1, 600) as i64 - 1;
    let cell = |s: &mut Session, r: [i64; 2], c: [i64; 2], extra: Value| -> Result<Value, String> {
        let mut p = json!({ "story": story, "table": table, "rows": r, "cols": c });
        if let (Some(o), Some(e)) = (p.as_object_mut(), extra.as_object()) {
            for (k, v) in e {
                o.insert(k.clone(), v.clone());
            }
        }
        run(s, "table.setCell", p)
    };
    let with_cells = |s: &mut Session, r: [i64; 2], c: [i64; 2], f: &dyn Fn(&mut Session)| -> Result<(), String> {
        run(s, "table.select", json!({ "story": story, "table": table, "rows": r, "cols": c }))?;
        f(s);
        Ok(())
    };

    // Tanpa garis bawaan (garis vertikal dihindari), lalu garis seperlunya.
    let _ = run(s, "table.options", json!({ "story": story, "table": table, "border": { "weight": 0 } }));
    cell(s, [0, last_row], [0, last_col], json!({ "stroke": { "weight": 0, "edges": "all" }, "insets": [3.0, 4.0, 3.0, 4.0], "vj": "center" }))?;
    for g in &gaps {
        cell(s, [0, last_row], [*g, *g], json!({ "insets": [3.0, 0.0, 3.0, 0.0] }))?;
    }

    // Judul stub (menutup baris judul) dan judul kolom.
    if two {
        let _ = run(s, "table.merge", json!({ "story": story, "table": table, "rows": [0, 1], "cols": [0, 0] }));
        // Kolom pemisah: satu sel kosong setinggi baris judul.
        for g in &gaps {
            let _ = run(s, "table.merge", json!({ "story": story, "table": table, "rows": [0, 1], "cols": [*g, *g] }));
        }
        let line = if spec.colored { SW_LINE } else { "[Black]" };
        for (k, (c0, c1)) in groups(&layout).into_iter().enumerate() {
            let k = k + 1;
            if c1 > c0 {
                let _ = run(s, "table.merge", json!({ "story": story, "table": table, "rows": [0, 0], "cols": [c0, c1] }));
                cell(s, [0, 0], [c0, c0], json!({ "text": format!("Judul Kolom {k}") }))?;
                for (j, c) in (c0..=c1).enumerate() {
                    // Label pendek bila subjudul banyak (kolom sempit); pengguna menggantinya.
                    let label = if c1 - c0 >= 2 { format!("Sub {}", j + 1) } else { format!("Subjudul {}", j + 1) };
                    cell(s, [1, 1], [c, c], json!({ "text": label }))?;
                }
                // Garis horizontal judul–subjudul hanya selebar grupnya (4.4.2, garis butir 3).
                cell(s, [0, 0], [c0, c1], json!({ "stroke": { "weight": 0.5, "color": line, "edges": "bottom" } }))?;
            } else {
                let _ = run(s, "table.merge", json!({ "story": story, "table": table, "rows": [0, 1], "cols": [c0, c0] }));
                cell(s, [0, 0], [c0, c0], json!({ "text": format!("Judul Kolom {k}") }))?;
            }
        }
        if spec.colored {
            // Subjudul kolom berwarna sama dengan judul kolom.
            cell(s, [1, 1], [1, last_col], json!({ "fill": SW_HEAD }))?;
        }
    } else {
        for (c, col) in layout.iter().enumerate() {
            if let Col::Data(k) = col {
                cell(s, [0, 0], [c as i64, c as i64], json!({ "text": format!("Judul Kolom {k}") }))?;
            }
        }
    }
    cell(s, [0, 0], [0, 0], json!({ "text": spec.stub.trim() }))?;
    if spec.colored {
        cell(s, [0, 0], [0, last_col], json!({ "fill": SW_HEAD }))?;
        for g in &gaps {
            cell(s, [0, 0], [*g, *g], json!({ "fill": SW_HEAD }))?;
        }
        if two {
            cell(s, [0, 0], [0, 0], json!({ "fill": SW_HEAD }))?;
        }
    }

    // Nomor kolom (1), (2), … mulai dari kolom stub; kolom pemisah tidak bernomor (4.4.2 butir 3).
    let mut no = 0;
    for (c, col) in layout.iter().enumerate() {
        if *col != Col::Gap {
            no += 1;
            cell(s, [num_row, num_row], [c as i64, c as i64], json!({ "text": format!("({no})") }))?;
        }
    }
    if spec.colored {
        cell(s, [num_row, num_row], [0, last_col], json!({ "fill": SW_NUM }))?;
    } else {
        // Hitam-putih: garis di atas judul kolom dan pengapit nomor kolom (4.4.2, garis butir 1).
        cell(s, [0, 0], [0, last_col], json!({ "stroke": { "weight": 0.75, "color": "[Black]", "edges": "top" } }))?;
        cell(s, [num_row, num_row], [0, last_col], json!({ "stroke": { "weight": 0.5, "color": "[Black]", "edges": ["top", "bottom"] } }))?;
    }

    // Isi: stub dan contoh angka; baris selang berwarna lembut.
    let names = spec.stub_rows();
    let total = spec.total_label();
    for (i, r) in (body0..=last_row).enumerate() {
        let name = names.get(i).cloned().or_else(|| total.clone()).unwrap_or_default();
        cell(s, [r, r], [0, 0], json!({ "text": name }))?;
        for c in &data_cols {
            cell(s, [r, r], [*c, *c], json!({ "text": "0,00" }))?;
        }
        if spec.colored && spec.zebra && i % 2 == 1 {
            cell(s, [r, r], [0, last_col], json!({ "fill": SW_BODY }))?;
        }
    }
    // Baris jumlah: tebal, dengan garis di atasnya.
    if total.is_some() {
        cell(s, [last_row, last_row], [0, last_col], json!({ "stroke": { "weight": 0.5, "color": if spec.colored { SW_HEAD } else { "[Black]" }, "edges": "top" } }))?;
    }
    // Garis bawah tabel.
    let bottom = if spec.colored { SW_HEAD } else { "[Black]" };
    cell(s, [last_row, last_row], [0, last_col], json!({ "stroke": { "weight": 0.75, "color": bottom, "edges": "bottom" } }))?;

    // Huruf: judul kolom putih tebal rata tengah; nomor kolom miring kecil; angka rata kanan.
    with_cells(s, [0, head_rows - 1], [0, last_col], &|s| {
        let fill = if spec.colored { "[Paper]" } else { "[Black]" };
        let _ = run(s, "type.char", json!({ "attrs": { "fill": fill, "fontStyle": "Bold", "size": 9.0 } }));
        let _ = run(s, "type.para", json!({ "attrs": { "align": "center", "spaceBefore": 0, "spaceAfter": 0, "hyphenate": false } }));
    })?;
    with_cells(s, [num_row, num_row], [0, last_col], &|s| {
        let _ = run(s, "type.char", json!({ "attrs": { "fontStyle": "Italic", "size": 8.0 } }));
        let _ = run(s, "type.para", json!({ "attrs": { "align": "center", "spaceBefore": 0, "spaceAfter": 0 } }));
    })?;
    with_cells(s, [body0, last_row], [0, last_col], &|s| {
        let _ = run(s, "type.char", json!({ "attrs": { "size": 9.0 } }));
        let _ = run(s, "type.para", json!({ "attrs": { "align": "right", "spaceBefore": 0, "spaceAfter": 0, "firstLineIndent": 0 } }));
    })?;
    with_cells(s, [body0, last_row], [0, 0], &|s| {
        let _ = run(s, "type.para", json!({ "attrs": { "align": "left" } }));
    })?;
    if total.is_some() {
        with_cells(s, [last_row, last_row], [0, last_col], &|s| {
            let _ = run(s, "type.char", json!({ "attrs": { "fontStyle": "Bold" } }));
        })?;
    }

    // Lebar kolom: stub tetap, pemisah sempit, sisanya dibagi rata ke kolom data.
    let widths: Vec<f64> = s
        .execute("table.get", &json!({ "story": story, "table": table, "cells": false }))
        .ok()
        .and_then(|g| g.get("columns").and_then(Value::as_array).map(|a| a.iter().filter_map(|c| c.get("width").and_then(Value::as_f64)).collect()))
        .unwrap_or_default();
    if widths.len() == layout.len() && !data_cols.is_empty() {
        let total: f64 = widths.iter().sum();
        let stub = widths[0].max(total * 0.22);
        let each = ((total - stub - GAP_WIDTH * gaps.len() as f64) / data_cols.len() as f64).max(12.0);
        let _ = run(s, "table.setColumnWidth", json!({ "story": story, "table": table, "cols": [0, 0], "width": stub }));
        for c in &data_cols {
            let _ = run(s, "table.setColumnWidth", json!({ "story": story, "table": table, "cols": [*c, *c], "width": each }));
        }
        for g in &gaps {
            let _ = run(s, "table.setColumnWidth", json!({ "story": story, "table": table, "cols": [*g, *g], "width": GAP_WIDTH }));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_presets_follow_bps_codes() {
        let p = Spec { preset: StubPreset::Provinces, total_row: true, ..Spec::default() };
        let rows = p.stub_rows();
        assert_eq!(rows.len(), 38);
        assert_eq!(rows.first().map(String::as_str), Some("Aceh"));
        assert_eq!(rows.last().map(String::as_str), Some("Papua Pegunungan"));
        assert_eq!(p.total_label().as_deref(), Some("Indonesia"));
        let k = Spec { preset: StubPreset::Regencies("35".into()), total_row: true, ..Spec::default() };
        let rows = k.stub_rows();
        assert_eq!((rows.first().unwrap().as_str(), rows.last().unwrap().as_str(), rows.len()), ("Kabupaten Pacitan", "Kota Batu", 38));
        assert_eq!(k.total_label().as_deref(), Some("Provinsi Jawa Timur"));
        let plain = Spec { admin_names: false, ..k.clone() };
        assert_eq!(plain.stub_rows().first().map(String::as_str), Some("Pacitan"));
        assert_eq!(crate::regions::REGENCIES.len(), 514);
    }

    #[test]
    fn custom_subheading_counts() {
        let s = Spec { two_level: true, groups: vec![3, 4, 1], ..Spec::default() };
        let cols = columns(&s);
        // stub + 3 + gap + 4 + gap + 1
        assert_eq!(cols.len(), 1 + 3 + 1 + 4 + 1 + 1);
        assert_eq!(groups(&cols), vec![(1, 3), (5, 8), (10, 10)]);
    }

    fn session_with_caret() -> Session {
        let mut s = Session::new();
        s.execute("file.new", &json!({ "width": 500, "height": 700, "pages": 1 })).unwrap();
        let r = s.execute("frame.create", &json!({ "spread": 0, "rect": [40, 40, 460, 660], "content": "text" })).unwrap();
        s.execute("text.placeCaret", &json!({ "frame": r["id"], "point": [45, 45] })).unwrap();
        s.execute("text.insert", &json!({ "text": "Paragraf pembuka.", "raw": true })).unwrap();
        s
    }

    fn texts(s: &mut Session) -> Vec<(i64, i64, String, String)> {
        let g = s.execute("table.get", &json!({})).unwrap();
        g["cells"].as_array().unwrap().iter().map(|c| (c["row"].as_i64().unwrap(), c["col"].as_i64().unwrap(), c["text"].as_str().unwrap_or("").to_string(), c["fill"].as_str().unwrap_or("").to_string())).collect()
    }

    #[test]
    fn bps_table_has_number_title_headers_column_numbers_and_source() {
        for two in [false, true] {
            let mut s = session_with_caret();
            let spec = Spec { cols: 3, rows: 2, two_level: two, groups: vec![2, 1], ..Spec::default() };
            let mut app_s = std::mem::replace(&mut s, Session::new());
            // `insert` butuh Studio; uji inti langkahnya langsung pada sesi.
            ensure_resources(&mut app_s);
            let number = crate::captions::next_number(&app_s, crate::captions::Kind::Table, true);
            assert_eq!(number, "1");
            let story = app_s.active().unwrap().selection.text.unwrap().story;
            app_s.execute("text.insert", &json!({ "text": "\n", "raw": true })).unwrap();
            let at = app_s.active().unwrap().selection.text.unwrap().range().start;
            app_s.execute("text.insert", &json!({ "text": "\nSumber: X", "raw": true })).unwrap();
            app_s.execute("text.select", &json!({ "story": story.0, "anchor": at, "focus": at })).unwrap();
            let r = app_s.execute("table.insert", &json!({ "rows": spec.body_rows(), "cols": columns(&spec).len(), "headerRows": if two { 3 } else { 2 } })).unwrap();
            format_table(&mut app_s, &r["story"], &r["table"], &spec).unwrap();
            app_s.execute("table.select", &json!({ "story": r["story"], "table": r["table"], "rows": [0, 0], "cols": [0, 0] })).unwrap();
            let cells = texts(&mut app_s);
            let num_row = if two { 2 } else { 1 };
            let nums: Vec<String> = cells.iter().filter(|c| c.0 == num_row && !c.2.is_empty()).map(|c| c.2.clone()).collect();
            assert_eq!(nums, ["(1)", "(2)", "(3)", "(4)"], "two={two} {cells:?}");
            assert!(cells.iter().any(|c| c.0 == 0 && c.1 == 0 && c.2 == "Kabupaten/Kota" && c.3 == SW_HEAD), "{cells:?}");
            assert!(cells.iter().any(|c| c.0 == num_row && c.3 == SW_NUM));
            if two {
                assert!(cells.iter().any(|c| c.0 == 1 && c.2 == "Subjudul 1" && c.3 == SW_HEAD), "{cells:?}");
                let st = app_s.execute("table.getCellStroke", &json!({ "story": r["story"], "table": r["table"], "rows": [0, 0], "cols": [1, 2], "edges": ["bottom"] })).unwrap();
                assert!(st.to_string().contains(SW_LINE), "garis judul–subjudul: {st}");
                // Kolom 3 = pemisah antar grup: tanpa garis, sehingga garis grup tidak tersambung.
                assert_eq!(columns(&spec)[3], Col::Gap);
                let gap = app_s.execute("table.getCellStroke", &json!({ "story": r["story"], "table": r["table"], "rows": [0, 0], "cols": [3, 3], "edges": ["bottom"] })).unwrap();
                assert!(!gap.to_string().contains(SW_LINE), "pemisah tanpa garis: {gap}");
                assert!(cells.iter().any(|c| c.0 == 0 && c.1 == 4 && c.2 == "Judul Kolom 2"), "grup kedua sesudah pemisah: {cells:?}");
            }
        }
    }
}
