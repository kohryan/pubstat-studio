//! Nomor, judul, catatan, dan sumber untuk tabel (pedoman 4.4.2) dan gambar (4.4.3).
//!
//! - Nomor: "Tabel 2.1"/"Gambar 3.2" (nomor bab + urutan dalam bab) atau "Tabel 1" (urut dari awal
//!   sampai akhir), tanpa titik di akhir.
//! - Tata letak (contoh pedoman): 1. nomor di baris tersendiri rata tengah; 2. nomor sebaris dengan
//!   judul, rata kiri, hanging indent; 3. nomor di baris tersendiri rata kiri.
//! - Tabel: nomor & judul di atas tabel; catatan lalu sumber di bawah tabel.
//! - Gambar: judul di bawah gambar (default) atau di atas; bila di bawah, catatan dan sumber
//!   diletakkan sebelum judul (4.4.3 butir 10).
//!
//! Pengaturan disimpan di dokumen (variabel teks tersembunyi) agar konsisten sepanjang buku.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tataletak_engine::Session;

use crate::bps::STYLE_CHAPTER;

pub const TABLE_NUMBER: &str = "Nomor Tabel";
pub const TABLE_TITLE: &str = "Judul Tabel";
pub const FIG_NUMBER: &str = "Nomor Gambar";
pub const FIG_TITLE: &str = "Judul Gambar";
pub const FIG_PARA: &str = "Gambar";
pub const SOURCE: &str = "Sumber";
pub const NOTE: &str = "Catatan Tabel";

const SETTINGS_VAR: &str = "Pengaturan Keterangan";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    /// Contoh 1: nomor di baris tersendiri, rata tengah.
    Center,
    /// Contoh 2: nomor sebaris dengan judul, rata kiri, hanging indent.
    Inline,
    /// Contoh 3: nomor di baris tersendiri, rata kiri.
    Left,
}

impl Layout {
    pub const ALL: [Layout; 3] = [Layout::Center, Layout::Inline, Layout::Left];
    pub fn label(self) -> &'static str {
        match self {
            Layout::Center => "Terpisah, tengah",
            Layout::Inline => "Sebaris, kiri",
            Layout::Left => "Terpisah, kiri",
        }
    }
    pub fn tip(self) -> &'static str {
        match self {
            Layout::Center => "Contoh 1 pedoman: nomor di baris tersendiri, rata tengah",
            Layout::Inline => "Contoh 2 pedoman: nomor satu baris dengan judul, rata kiri, hanging indent",
            Layout::Left => "Contoh 3 pedoman: nomor di baris tersendiri, rata kiri",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Nomor dua level ("Tabel 2.1": bab.urutan) atau satu level ("Tabel 1").
    pub two_level: bool,
    pub layout: Layout,
    /// Judul gambar di bawah gambar (pedoman 4.4.3 butir 3); false = di atas.
    pub figure_title_below: bool,
    /// Sisipkan baris "Sumber: …" otomatis.
    pub table_source: bool,
    pub figure_source: bool,
    pub default_source: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            two_level: true,
            layout: Layout::Inline,
            figure_title_below: true,
            table_source: true,
            figure_source: true,
            default_source: "Badan Pusat Statistik, [nama kegiatan statistik]".into(),
        }
    }
}

fn run(s: &mut Session, id: &str, p: Value) -> Result<Value, String> {
    s.execute(id, &p).map_err(|e| format!("{id}: {e}"))
}

/// Pengaturan keterangan dokumen aktif.
pub fn load(s: &Session) -> Settings {
    let Some(st) = s.active() else { return Settings::default() };
    st.doc
        .text_variables
        .iter()
        .find(|v| v.name == SETTINGS_VAR)
        .and_then(|v| match &v.kind {
            tataletak_doc::vars::VarKind::Custom { text } => serde_json::from_str(text).ok(),
            _ => None,
        })
        .unwrap_or_default()
}

/// Simpan pengaturan ke dokumen dan perbarui gaya keterangan (berlaku juga untuk keterangan lama
/// yang tata letaknya sama).
pub fn save(s: &mut Session, cfg: &Settings) {
    let text = serde_json::to_string(cfg).unwrap_or_default();
    let _ = run(s, "variables.define", json!({ "name": SETTINGS_VAR, "type": "custom", "text": text }));
    ensure_styles(s, cfg);
}

/// Gaya paragraf keterangan menurut tata letak.
pub fn ensure_styles(s: &mut Session, cfg: &Settings) {
    let styles: Vec<String> = s.active().map(|st| st.doc.styles.paragraph.iter().map(|p| p.name.clone()).collect()).unwrap_or_default();
    let base = crate::fonts::DEFAULT_FAMILY;
    let align = if cfg.layout == Layout::Center { "center" } else { "left" };
    // Hanging indent untuk "Tabel 2.1⇥Judul…" (contoh 2).
    let hang = if cfg.layout == Layout::Inline { 62.0 } else { 0.0 };
    let title_before = if cfg.layout == Layout::Inline { 12 } else { 0 };
    let title_para = json!({ "align": align, "spaceBefore": title_before, "spaceAfter": 6, "leftIndent": hang, "firstLineIndent": -hang, "tabs": if hang > 0.0 { json!([{ "position": hang }]) } else { json!([]) } });
    for (name, para, chars) in [
        (TABLE_NUMBER, json!({ "align": align, "spaceBefore": 12, "spaceAfter": 0, "keepWithNext": 1 }), json!({ "fontStyle": "Bold", "size": 10.0 })),
        (TABLE_TITLE, { let mut p = title_para.clone(); p["keepWithNext"] = json!(1); p }, json!({ "fontStyle": "Bold", "size": 10.0 })),
        (FIG_NUMBER, json!({ "align": align, "spaceBefore": 6, "spaceAfter": 0, "keepWithNext": 1 }), json!({ "fontStyle": "Bold", "size": 10.0 })),
        (FIG_TITLE, title_para.clone(), json!({ "fontStyle": "Bold", "size": 10.0 })),
        (FIG_PARA, json!({ "align": "center", "spaceBefore": 12, "spaceAfter": 4, "firstLineIndent": 0 }), json!({ "size": 10.0 })),
        (NOTE, json!({ "align": "left", "spaceBefore": 3, "spaceAfter": 0, "leftIndent": 0, "firstLineIndent": 0 }), json!({ "fontStyle": "Regular", "size": 8.0 })),
        (SOURCE, json!({ "align": "left", "spaceBefore": 2, "spaceAfter": 10, "leftIndent": 0, "firstLineIndent": 0 }), json!({ "fontStyle": "Italic", "size": 8.0 })),
    ] {
        let mut chars = chars;
        chars["fontFamily"] = json!(base);
        let p = json!({ "name": name, "para": para, "chars": chars });
        if styles.iter().any(|n| n == name) {
            if run(s, "style.paragraph.edit", p.clone()).is_err() {
                // Atribut yang belum didukung mesin: ulangi tanpa keepWithNext/tabs.
                let mut q = p;
                q["para"].as_object_mut().map(|o| {
                    o.remove("keepWithNext");
                    o.remove("tabs")
                });
                let _ = run(s, "style.paragraph.edit", q);
            }
        } else if run(s, "style.paragraph.create", p.clone()).is_err() {
            let mut q = p;
            q["para"].as_object_mut().map(|o| {
                o.remove("keepWithNext");
                o.remove("tabs")
            });
            let _ = run(s, "style.paragraph.create", q);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Table,
    Figure,
    /// Tabel lampiran: "Lampiran 1".
    Appendix,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Table => "Tabel",
            Kind::Figure => "Gambar",
            Kind::Appendix => "Lampiran",
        }
    }
    fn styles(self) -> [&'static str; 2] {
        match self {
            Kind::Table | Kind::Appendix => [TABLE_NUMBER, TABLE_TITLE],
            Kind::Figure => [FIG_NUMBER, FIG_TITLE],
        }
    }
}

/// Halaman (absolut) tempat sebuah item berada.
fn page_of_item(doc: &tataletak_doc::Document, spread: usize, it: &tataletak_doc::Item) -> usize {
    let before: usize = doc.spreads.iter().take(spread).map(|s| s.pages.len()).sum();
    let c = it.bounds().center();
    let sp = &doc.spreads[spread];
    let idx = sp.pages.iter().position(|p| c.x >= p.x && c.x < p.x + p.width).unwrap_or(0);
    before + idx
}

/// Nomor berikutnya di titik sisip. Dua level: "bab.urut" di halaman isi (angka Arab), urutan
/// saja di luar bab. Satu level: urutan dari awal buku.
pub fn next_number(s: &Session, kind: Kind, two_level: bool) -> String {
    let Some(st) = s.active() else { return "1".into() };
    let doc = &st.doc;
    let caret = st.selection.text.map(|t| (t.story, t.range().start));
    let arabic_start = doc.sections.iter().filter(|sec| matches!(sec.style, tataletak_doc::NumberStyle::Arabic)).map(|sec| sec.start).max();
    let mut frames: Vec<(usize, f64, f64, tataletak_doc::StoryId)> = Vec::new();
    for (si, sp) in doc.spreads.iter().enumerate() {
        for it in &sp.items {
            if let Some(tf) = it.text_frame() {
                let b = it.bounds();
                frames.push((page_of_item(doc, si, it), b.y0, b.x0, tf.story));
            }
        }
    }
    frames.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2)));
    let word = kind.word();
    let styles = kind.styles();
    let mut seen = Vec::new();
    let (mut chapter, mut in_chapter, mut total) = (0u32, 0u32, 0u32);
    'outer: for (page, _, _, sid) in frames {
        if seen.contains(&sid) {
            continue;
        }
        seen.push(sid);
        let Some(story) = doc.stories.get(&sid) else { continue };
        let body = arabic_start.is_some_and(|a| page >= a);
        for (pi, r) in story.para_ranges().into_iter().enumerate() {
            if let Some((cs, cp)) = caret
                && cs == sid
                && r.start >= cp
            {
                break 'outer;
            }
            let style = story.paras.get(pi).map(|p| p.style.as_str()).unwrap_or("");
            let text = story.slice(r.clone()).trim();
            if style == STYLE_CHAPTER && body && !text.is_empty() {
                chapter += 1;
                in_chapter = 0;
            } else if styles.contains(&style) && text.starts_with(word) && text[word.len()..].trim_start().starts_with(|c: char| c.is_ascii_digit()) {
                in_chapter += 1;
                total += 1;
            }
        }
        if caret.is_some_and(|(cs, _)| cs == sid) {
            break;
        }
    }
    if two_level && chapter > 0 { format!("{chapter}.{}", in_chapter + 1) } else { format!("{}", total + 1) }
}

/// Tulis nomor + judul di titik sisip (diakhiri paragraf baru).
pub fn write_caption(s: &mut Session, kind: Kind, cfg: &Settings, number: &str, title: &str) -> Result<(), String> {
    let [num_style, title_style] = kind.styles();
    let title = title.trim().trim_end_matches('.');
    if cfg.layout == Layout::Inline {
        run(s, "style.paragraph.apply", json!({ "name": title_style }))?;
        run(s, "text.insert", json!({ "text": format!("{} {number}\t{title}\n", kind.word()), "raw": true }))?;
    } else {
        run(s, "style.paragraph.apply", json!({ "name": num_style }))?;
        run(s, "text.insert", json!({ "text": format!("{} {number}\n", kind.word()), "raw": true }))?;
        run(s, "style.paragraph.apply", json!({ "name": title_style }))?;
        run(s, "text.insert", json!({ "text": format!("{title}\n"), "raw": true }))?;
    }
    Ok(())
}

/// Tulis "Catatan: …" (bila ada) dan "Sumber: …" (bila diminta), masing-masing paragraf sendiri.
/// `end_with_newline`: tambahkan paragraf baru sesudahnya.
pub fn write_note_source(s: &mut Session, note: &str, source: Option<&str>, end_with_newline: bool) -> Result<(), String> {
    let mut parts: Vec<(&str, String)> = Vec::new();
    if !note.trim().is_empty() {
        parts.push((NOTE, format!("Catatan: {}", note.trim())));
    }
    if let Some(src) = source {
        parts.push((SOURCE, format!("Sumber: {}", src.trim())));
    }
    let n = parts.len();
    for (i, (style, text)) in parts.into_iter().enumerate() {
        run(s, "style.paragraph.apply", json!({ "name": style }))?;
        let nl = if i + 1 < n || end_with_newline { "\n" } else { "" };
        run(s, "text.insert", json!({ "text": format!("{text}{nl}"), "raw": true }))?;
    }
    Ok(())
}

/// Pastikan titik sisip berada di awal paragraf kosong baru.
pub fn start_paragraph(s: &mut Session) -> Result<(tataletak_doc::StoryId, usize), String> {
    let (story, pos) = {
        let st = s.active().ok_or("Tidak ada dokumen.")?;
        let t = st.selection.text.ok_or("Tidak ada titik sisip teks.")?;
        (t.story, t.range().start)
    };
    let at_start = s.active().and_then(|st| st.doc.stories.get(&story)).is_none_or(|st| pos == 0 || st.text[..pos].ends_with('\n'));
    if !at_start {
        run(s, "text.insert", json!({ "text": "\n", "raw": true }))?;
    }
    let pos = s.active().and_then(|st| st.selection.text).map(|t| t.range().start).ok_or("Titik sisip hilang.")?;
    Ok((story, pos))
}

/// Keterangan gambar yang akan dibuat.
#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    pub title: String,
    pub note: String,
    pub source: String,
}

impl Default for Figure {
    fn default() -> Self {
        Self { title: "Judul Gambar Menurut Wilayah (satuan), 2026".into(), note: String::new(), source: String::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caret_session() -> Session {
        let mut s = Session::new();
        s.execute("file.new", &json!({ "width": 500, "height": 700, "pages": 1 })).unwrap();
        let r = s.execute("frame.create", &json!({ "spread": 0, "rect": [40, 40, 460, 660], "content": "text" })).unwrap();
        s.execute("text.placeCaret", &json!({ "frame": r["id"], "point": [45, 45] })).unwrap();
        s.execute("text.insert", &json!({ "text": "Paragraf.", "raw": true })).unwrap();
        s
    }

    fn story_text(s: &Session) -> String {
        s.active().unwrap().doc.stories.values().map(|st| st.text.clone()).collect::<Vec<_>>().join("|")
    }

    #[test]
    fn one_or_two_level_numbers_and_inline_layout() {
        let mut s = caret_session();
        let mut cfg = Settings { two_level: false, layout: Layout::Inline, ..Settings::default() };
        save(&mut s, &cfg);
        assert_eq!(load(&s), cfg);
        start_paragraph(&mut s).unwrap();
        let n = next_number(&s, Kind::Table, cfg.two_level);
        write_caption(&mut s, Kind::Table, &cfg, &n, "Judul Satu.").unwrap();
        assert!(story_text(&s).contains("Tabel 1\tJudul Satu\n"), "{:?}", story_text(&s));
        cfg.two_level = true;
        assert_eq!(next_number(&s, Kind::Table, true), "2", "tanpa bab: urutan saja");
    }
}
