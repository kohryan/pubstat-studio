//! Publikasi BPS di model tata letak: susunan halaman, halaman induk (folio & running title),
//! penomoran per bagian, identitas sebagai variabel teks, serta kover & pembatas bab dari gambar.
//! Mengacu pada Pedoman Pembuatan Publikasi BPS 2023 (4.1.2–4.4.1).

use bps_pedoman::{Identity, PageLayout, SectionKind, Template};
use serde_json::{Value, json};
use tataletak_engine::Session;

use crate::app::Studio;

const MM: f64 = 72.0 / 25.4;
fn pt(mm: f32) -> f64 {
    (mm as f64 * MM * 100.0).round() / 100.0
}

/// Halaman induk per bagian: (awalan, nama, isi kaki halaman).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Folio {
    /// Nomor halaman + running title (judul buku di kiri, judul bab di kanan).
    Running,
    /// Nomor halaman saja.
    Number,
    /// Tanpa nomor.
    None,
}
pub const MASTER_BODY: &str = "A";
pub const MASTER_FRONT: &str = "B";
pub const MASTER_BLANK: &str = "C";
pub const MASTER_OPENER: &str = "D";
pub const MASTER_BACK: &str = "E";
pub const MASTER_UNNUMBERED: &str = "F";
pub const MASTERS: [(&str, &str, Folio); 6] = [
    (MASTER_BODY, "Isi Bab", Folio::Running),
    (MASTER_FRONT, "Pendahuluan (romawi)", Folio::Number),
    (MASTER_BLANK, "Halaman Kosong", Folio::None),
    (MASTER_OPENER, "Pembuka Bab", Folio::Number),
    (MASTER_BACK, "Penutup (Daftar Pustaka, Lampiran)", Folio::Running),
    (MASTER_UNNUMBERED, "Tanpa Nomor (Judul, Katalog, Tim)", Folio::None),
];

/// Indeks halaman induk berawalan `prefix`.
pub fn parent_index(s: &Session, prefix: &str) -> Option<usize> {
    s.active()?.doc.parents.iter().position(|sp| sp.parent.as_ref().is_some_and(|p| p.prefix == prefix))
}

/// Nama variabel teks identitas publikasi.
pub const VAR_TITLE: &str = "Judul Publikasi";
pub const VAR_ISSN: &str = "ISSN";
pub const VAR_CATALOG: &str = "Nomor Katalog";
pub const VAR_PUBNO: &str = "Nomor Publikasi";
pub const VAR_VOLUME: &str = "Volume";
pub const VAR_LANGUAGE: &str = "Bahasa Publikasi";
pub const VAR_CITY: &str = "Kota Penandatanganan";
pub const VAR_SIGN_DATE: &str = "Bulan Penandatanganan";
pub const VAR_SIGNER: &str = "Penanda Tangan";
pub const VAR_SIGNER_TITLE: &str = "Jabatan Penanda Tangan";
pub const STYLE_SIGNATURE: &str = "Tanda Tangan";
pub const STYLE_PREFACE: &str = "Isi Kata Pengantar";
pub const CS_SIGNER: &str = "Nama Penanda Tangan";

const BULAN: [&str; 12] = ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"];

/// "November 2026" (bulan berjalan; kata pengantar paling lama sebulan sebelum rilis).
pub fn month_year_now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let days = secs.div_euclid(86_400);
    // civil_from_days → bulan.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{} {year}", BULAN[(month - 1) as usize])
}

/// "xvi+102 halaman", dihitung otomatis.
pub const VAR_PAGES: &str = "Jumlah Halaman";
const VAR_EMPTY: &str = "Kosong";

/// Nama penerbit: "BPS Provinsi Jawa Timur", atau "Badan Pusat Statistik" untuk BPS pusat.
pub fn publisher(id: &Identity) -> String {
    let r = id.region_name();
    if r.is_empty() { "Badan Pusat Statistik".into() } else { format!("BPS {r}") }
}

/// Nama penerbit di katalog (penyusun naskah, penyunting, pembuat kover, penerbit, hak cipta).
pub const VAR_PUBLISHER: &str = "Penerbit";
/// Wilayah BPS (disimpan agar bisa dibaca & diubah kembali).
pub const VAR_REGION: &str = "Wilayah BPS";

/// Hitung "Jumlah Halaman" untuk katalog: halaman romawi (dibulatkan genap) + halaman Arab
/// sampai sebelum kover belakang, mis. "xvi+102 halaman".
pub fn page_count_text(s: &Session) -> Option<String> {
    let doc = &s.active()?.doc;
    let total = doc.page_count();
    let roman_start = doc.sections.iter().filter(|x| matches!(x.style, tataletak_doc::NumberStyle::LowerRoman | tataletak_doc::NumberStyle::UpperRoman)).map(|x| x.start).min()?;
    let arabic_start = doc.sections.iter().filter(|x| matches!(x.style, tataletak_doc::NumberStyle::Arabic) && x.start > roman_start).map(|x| x.start).min()?;
    // Halaman romawi dihitung dari halaman judul utama (sesudah kover & halaman kosongnya).
    let front_start = if doc.settings.facing_pages { 2 } else { 1 };
    let mut roman = arabic_start.saturating_sub(front_start.min(roman_start));
    if roman % 2 == 1 {
        roman += 1;
    }
    let arabic = total.saturating_sub(1).saturating_sub(arabic_start);
    Some(format!("{}+{} halaman", bps_pedoman::to_roman(roman as u32), arabic))
}

/// Perbarui variabel "Jumlah Halaman".
pub fn update_page_count(s: &mut Session) {
    if let Some(t) = page_count_text(s) {
        let _ = run(s, "variables.define", json!({ "name": VAR_PAGES, "type": "custom", "text": t }));
    }
}
pub const VAR_VOLUME_NO: &str = "Nomor Volume";
pub const VAR_YEAR: &str = "Tahun Terbit";
pub const VAR_CHAPTER: &str = "Judul Bab";
pub const STYLE_CHAPTER: &str = "Judul Bab";
pub const STYLE_CHAPTER_NUMBER: &str = "Nomor Bab";

fn run(s: &mut Session, id: &str, p: Value) -> Result<Value, String> {
    s.execute(id, &p).map_err(|e| format!("{id}: {e}"))
}

/// Halaman dokumen ke-`abs` → (indeks spread, indeks halaman di spread, halaman).
fn page_at(s: &Session, abs: usize) -> Option<(usize, f64, f64, f64, f64)> {
    let doc = &s.active()?.doc;
    let mut n = 0;
    for (si, sp) in doc.spreads.iter().enumerate() {
        for p in &sp.pages {
            if n == abs {
                return Some((si, p.x, p.width, p.height, 0.0));
            }
            n += 1;
        }
    }
    None
}

/// Buat bingkai teks di halaman `abs` (koordinat relatif halaman, poin) lalu tulis `parts`.
fn text_frame(s: &mut Session, spread: Value, rect: [f64; 4], parts: &[Part], align: &str, folio: bool) -> Result<(), String> {
    let r = run(s, "frame.create", json!({ "spread": spread, "rect": rect, "content": "text" }))?;
    let id = r.get("id").cloned().or_else(|| r.get("ids").and_then(|v| v.get(0)).cloned()).unwrap_or(Value::Null);
    run(s, "text.placeCaret", json!({ "frame": id, "point": [rect[0] + 1.0, rect[1] + 1.0] }))?;
    for p in parts {
        match p {
            Part::Text(t) => {
                run(s, "text.insert", json!({ "text": t, "raw": true }))?;
            }
            Part::Var(name) => {
                run(s, "variables.insert", json!({ "name": name }))?;
            }
            Part::PageNumber => {
                run(s, "text.insert", json!({ "text": "\u{E000}", "raw": true }))?;
            }
            Part::Style(name) => {
                run(s, "style.paragraph.apply", json!({ "name": name }))?;
            }
            Part::Para => {
                run(s, "text.insert", json!({ "text": "\n", "raw": true }))?;
            }
            Part::Signer => {
                let story = s.active().and_then(|st| st.selection.text).map(|t| t.story.0);
                let a = s.active().and_then(|st| st.selection.text).map_or(0, |t| t.range().start);
                run(s, "variables.insert", json!({ "name": VAR_SIGNER }))?;
                let b = s.active().and_then(|st| st.selection.text).map_or(a, |t| t.range().start);
                if let Some(story) = story {
                    let _ = run(s, "text.select", json!({ "story": story, "anchor": a, "focus": b }));
                    let _ = run(s, "style.character.apply", json!({ "name": CS_SIGNER }));
                    let _ = run(s, "text.select", json!({ "story": story, "anchor": b, "focus": b }));
                }
            }
        }
    }
    if align != "left" || folio {
        let _ = run(s, "edit.selectAll", json!({}));
        let _ = run(s, "type.para", json!({ "attrs": { "align": align } }));
        if folio {
            let _ = run(s, "type.char", json!({ "attrs": { "size": 8.5 } }));
        }
    }
    let _ = run(s, "edit.deselectAll", json!({}));
    Ok(())
}

enum Part {
    /// Nama penanda tangan, dicetak tebal (gaya karakter "Nama Penanda Tangan").
    Signer,
    Text(String),
    Var(&'static str),
    PageNumber,
    /// Gaya paragraf untuk paragraf tempat kursor berada.
    Style(&'static str),
    /// Paragraf baru.
    Para,
}

/// Simpan identitas sebagai variabel teks (dipakai di halaman induk, katalog, ISSN).
pub fn define_identity(s: &mut Session, id: &Identity) -> Result<(), String> {
    let issn = if id.issn.trim().is_empty() { String::new() } else { id.issn.trim().to_string() };
    for (name, text) in [
        (VAR_TITLE, id.title.trim()),
        (VAR_ISSN, issn.as_str()),
        (VAR_CATALOG, id.catalog_no.trim()),
        (VAR_PUBNO, id.publication_no.trim()),
    ] {
        run(s, "variables.define", json!({ "name": name, "type": "custom", "text": text }))?;
    }
    // "Volume 1, 2026"; nomor & tahun juga disimpan terpisah agar bisa dibaca kembali.
    run(s, "variables.define", json!({ "name": VAR_VOLUME, "type": "custom", "text": id.volume_text() }))?;
    run(s, "variables.define", json!({ "name": VAR_VOLUME_NO, "type": "custom", "text": id.volume.trim() }))?;
    run(s, "variables.define", json!({ "name": VAR_YEAR, "type": "custom", "text": id.year.trim() }))?;
    let _ = run(s, "variables.define", json!({ "name": VAR_EMPTY, "type": "custom", "text": "" }));
    // Wilayah BPS → penerbit di katalog (ikut berubah bila wilayah diganti).
    let _ = run(s, "variables.define", json!({ "name": VAR_PUBLISHER, "type": "custom", "text": publisher(id) }));
    let _ = run(s, "variables.define", json!({ "name": VAR_REGION, "type": "custom", "text": id.region.trim() }));
    let city = if id.city.trim().is_empty() { "[Kota]".to_string() } else { id.city.trim().to_string() };
    let signer = if id.signer.trim().is_empty() { "[Nama Lengkap]".to_string() } else { id.signer.trim().to_string() };
    for (name, text) in [(VAR_CITY, city), (VAR_SIGNER, signer), (VAR_SIGNER_TITLE, id.signer_title_text())] {
        let _ = run(s, "variables.define", json!({ "name": name, "type": "custom", "text": text }));
    }
    let has_date = s.active().is_some_and(|st| st.doc.text_variables.iter().any(|v| v.name == VAR_SIGN_DATE));
    if !has_date {
        let _ = run(s, "variables.define", json!({ "name": VAR_SIGN_DATE, "type": "custom", "text": month_year_now() }));
    }
    let _ = run(s, "variables.define", json!({ "name": VAR_PAGES, "type": "custom", "text": "…" }));
    let _ = run(s, "file.info", json!({ "documentTitle": id.title, "author": "Badan Pusat Statistik" }));
    Ok(())
}

pub fn read_identity(app: &mut Studio) -> Identity {
    let list = app.session.execute("variables.list", &json!({})).unwrap_or(Value::Null);
    let get = |name: &str| -> String {
        list.as_array()
            .and_then(|a| a.iter().find(|v| v.get("name").and_then(Value::as_str) == Some(name)))
            .and_then(|v| v.get("text").or_else(|| v.get("value")).and_then(Value::as_str))
            .unwrap_or_default()
            .to_string()
    };
    Identity {
        title: get(VAR_TITLE),
        issn: get(VAR_ISSN),
        catalog_no: get(VAR_CATALOG),
        publication_no: get(VAR_PUBNO),
        volume: get(VAR_VOLUME_NO),
        year: get(VAR_YEAR),
        city: get(VAR_CITY),
        region: get(VAR_REGION),
        signer: get(VAR_SIGNER),
        signer_title: get(VAR_SIGNER_TITLE),
        ..Identity::default()
    }
}

/// Susun publikasi baru sesuai pedoman di sesi `s` (dokumen baru menjadi aktif).
pub fn create(s: &mut Session, t: &Template, id: &Identity, l: &PageLayout) -> Result<Vec<String>, String> {
    let mut warn = Vec::new();
    let (w, h) = l.size_mm();
    let sections: Vec<(SectionKind, String, u32)> = t.sections.iter().map(|k| (*k, k.label().to_string(), 1)).collect();
    let plan = bps_pedoman::plan_pages(l, id, &sections);
    run(
        s,
        "file.new",
        json!({
            "intent": "print", "units": "millimeters",
            "width": pt(w), "height": pt(h), "pages": plan.len().max(1),
            "facingPages": l.facing_pages, "columns": l.columns.max(1), "gutter": pt(l.column_gap_mm),
            "margins": { "top": pt(l.margins.top), "bottom": pt(l.margins.bottom), "inside": pt(l.margins.inside), "outside": pt(l.margins.outside) },
            "bleed": pt(3.0), "title": id.title,
        }),
    )?;
    define_identity(s, id)?;
    let lang = if t.id.contains("dwibahasa") { "Indonesia dan Inggris" } else { "Indonesia" };
    let _ = run(s, "variables.define", json!({ "name": VAR_LANGUAGE, "type": "custom", "text": lang }));
    // Huruf default dokumen: Lato (gaya dasar menurunkannya ke semua teks baru).
    if let Err(e) = run(s, "style.paragraph.edit", json!({ "name": "[Basic Paragraph]", "chars": { "fontFamily": crate::fonts::DEFAULT_FAMILY, "fontStyle": "Regular", "size": l.base_size_pt } })) {
        warn.push(e);
    }

    // Gaya teks dasar sesuai hierarki bab/subbab (4.1.5).
    let base = &l.base_font;
    for (name, size, style, before, after) in [
        (STYLE_CHAPTER_NUMBER, 12.0, "Bold", 0.0, 2.0),
        (STYLE_CHAPTER, 20.0, "Bold", 0.0, 18.0),
        ("Subbab 1", 13.0, "Bold", 12.0, 6.0),
        ("Subbab 2", 11.5, "Bold", 10.0, 4.0),
        ("Isi Teks", l.base_size_pt as f64, "Regular", 0.0, 6.0),
        ("Judul Tabel", 10.0, "Bold", 8.0, 4.0),
        ("Sumber", 8.0, "Italic", 2.0, 8.0),
    ] {
        if let Err(e) = run(
            s,
            "style.paragraph.create",
            json!({ "name": name, "para": keeps(name, before, after), "chars": { "fontFamily": base, "fontStyle": style, "size": size } }),
        ) {
            warn.push(e);
        }
    }
    // Kata pengantar: paragraf menjorok satu tab (1,27 cm); blok tanda tangan di separuh kanan.
    let body_w_pt = pt(w) - pt(l.margins.inside) - pt(l.margins.outside);
    for (name, para) in [
        (STYLE_PREFACE, json!({ "align": "leftJustified", "firstLineIndent": 36.0, "spaceAfter": 6.0, "keepLinesTogether": true, "keepFirst": 2, "keepLast": 2, "hyphenate": false })),
        (STYLE_SIGNATURE, json!({ "align": "center", "leftIndent": (body_w_pt * 0.35).round(), "firstLineIndent": 0.0, "spaceBefore": 0.0, "spaceAfter": 0.0, "keepWithNext": 6, "keepLinesTogether": true, "keepAllLines": true, "hyphenate": false })),
    ] {
        if let Err(e) = run(s, "style.paragraph.create", json!({ "name": name, "basedOn": "Isi Teks", "para": para, "chars": { "fontFamily": base } })) {
            warn.push(e);
        }
    }
    let _ = run(s, "style.character.create", json!({ "name": CS_SIGNER, "chars": { "fontStyle": "Bold" } }));
    // Running title ganjil = judul bab, diambil otomatis dari paragraf bergaya "Judul Bab".
    if let Err(e) = run(s, "variables.define", json!({ "name": VAR_CHAPTER, "type": "runningHeader", "style": STYLE_CHAPTER, "use": "firstOnPage" })) {
        warn.push(e);
    }

    // Halaman induk per bagian (4.1.3–4.1.4), agar tiap jenis halaman mudah diatur gayanya.
    let (pw, ph) = (pt(w), pt(h));
    let m = l.margins;
    let foot_y = ph - pt(m.bottom) + 6.0;
    let body_w = pw - pt(m.outside) - pt(m.inside);
    let _ = run(s, "layout.parents.options", json!({ "parent": "A", "name": MASTERS[0].1 }));
    for (prefix, name, _) in MASTERS.iter().skip(1) {
        if let Err(e) = run(s, "layout.parents.new", json!({ "prefix": prefix, "name": name })) {
            warn.push(e);
        }
    }
    // Nomor halaman & running title dengan gaya karakter (preset bisa diganti di menu Desain).
    if let Err(e) = crate::folio::apply(s, crate::folio::Preset::Sederhana) {
        warn.push(e);
    }
    let _ = (foot_y, body_w, pw);

    // Penomoran per bagian dan halaman tanpa nomor (4.1.3).
    let mut first_roman = None;
    let mut first_arabic = None;
    let mut bab_no = 0u32;
    for (i, p) in plan.iter().enumerate() {
        let kind = p.section.map(|si| t.sections[si]);
        let numbered = p.label.is_some();
        match kind.map(|k| k.numbering()) {
            Some(bps_pedoman::Numbering::Roman) if first_roman.is_none() => first_roman = Some(i),
            Some(bps_pedoman::Numbering::Arabic) if first_arabic.is_none() => first_arabic = Some(i),
            _ => {}
        }
        let opener = p.section.is_some() && (i == 0 || plan[i - 1].section != p.section);
        let parent: Value = match kind {
            None => json!(MASTER_BLANK),
            Some(SectionKind::KoverDepan | SectionKind::KoverBelakang) => Value::Null,
            Some(_) if !numbered => json!(MASTER_UNNUMBERED),
            Some(k) if k.numbering() == bps_pedoman::Numbering::Roman => json!(MASTER_FRONT),
            Some(SectionKind::Bab) if opener => json!(MASTER_OPENER),
            Some(SectionKind::DaftarPustaka | SectionKind::Glosarium | SectionKind::Lampiran) => json!(MASTER_BACK),
            Some(_) => json!(MASTER_BODY),
        };
        let _ = run(s, "layout.pages.applyParent", json!({ "pages": [i], "parent": parent }));
        // Isi awal tiap halaman.
        let Some(kind) = kind else { continue };
        if kind == SectionKind::Bab && opener {
            bab_no += 1;
        }
        let Some((si, x, _, _, _)) = page_at(s, i) else { continue };
        let spread = json!(si);
        let body = [x + inner_left(l, p.recto), pt(m.top), x + pw - inner_right(l, p.recto), ph - pt(m.bottom)];
        let content: Vec<Part> = match kind {
            SectionKind::KoverDepan | SectionKind::KoverBelakang | SectionKind::JudulUtama => vec![],
            SectionKind::Katalog => vec![
                Part::Style("Isi Teks"),
                Part::Var(VAR_TITLE),
                Part::Text("\n".into()),
                Part::Var(VAR_VOLUME),
                // Susunan baku (catatan pemeriksaan): Katalog, ISSN (bila ada), Nomor Publikasi,
                // Ukuran Buku (satuan di kedua sisi), Jumlah Halaman (romawi genap, tanpa spasi di
                // sekitar "+"), lalu Penyusun Naskah, Penyunting, Pembuat Kover, Penerbit (©BPS…).
                Part::Text("\n\nKatalog: ".into()),
                Part::Var(VAR_CATALOG),
                Part::Text(if id.issn.trim().is_empty() { String::new() } else { "\nISSN: ".into() }),
                Part::Var(if id.issn.trim().is_empty() { VAR_EMPTY } else { VAR_ISSN }),
                Part::Text("\nNomor Publikasi: ".into()),
                Part::Var(VAR_PUBNO),
                Part::Text(format!("\n\nUkuran Buku: {} cm x {} cm\nJumlah Halaman: ", bps_pedoman::cm(w), bps_pedoman::cm(h))),
                Part::Var(VAR_PAGES),
                Part::Text("\n\nPenyusun Naskah:\n".into()),
                Part::Var(VAR_PUBLISHER),
                Part::Text("\n\nPenyunting:\n".into()),
                Part::Var(VAR_PUBLISHER),
                Part::Text("\n\nPembuat Kover:\n".into()),
                Part::Var(VAR_PUBLISHER),
                Part::Text("\n\nPenerbit:\n©".into()),
                Part::Var(VAR_PUBLISHER),
                Part::Text("\n\nDilarang mereproduksi dan/atau menggandakan sebagian atau seluruh isi buku ini untuk tujuan komersial tanpa izin tertulis dari ".into()),
                Part::Var(VAR_PUBLISHER),
            ],
            SectionKind::TimPenyusun => vec![
                Part::Style(STYLE_CHAPTER),
                Part::Text("Tim Penyusun".into()),
                Part::Para,
                Part::Style("Isi Teks"),
                Part::Var(VAR_TITLE),
                Part::Text("\n\nPengarah:\nNama Lengkap\n\nPenanggung Jawab:\nNama Lengkap\n\nPenyunting:\nNama Lengkap\n\nPenulis Naskah:\nNama Lengkap".into()),
            ],
            // Nomor bab ditulis di awal bab (catatan pemeriksaan); Daftar Pustaka & Lampiran
            // tidak bernomor bab.
            SectionKind::Bab => vec![
                Part::Style(STYLE_CHAPTER_NUMBER),
                Part::Text(format!("BAB {}", bps_pedoman::to_roman(bab_no.max(1)).to_uppercase())),
                Part::Para,
                Part::Style(STYLE_CHAPTER),
                Part::Text("Judul Bab".into()),
                Part::Para,
                Part::Style("Subbab 1"),
                Part::Text(format!("{}.1 Latar Belakang", bab_no.max(1))),
                Part::Para,
                Part::Style("Isi Teks"),
                Part::Text("Tulis naskah di sini, atau tempatkan berkas Word ke bingkai ini (menu Berkas › Tempatkan).".into()),
            ],
            SectionKind::DaftarIsi => vec![Part::Style(STYLE_CHAPTER), Part::Text("Daftar Isi".into()), Part::Para, Part::Style("Isi Teks")],
            // Kata pengantar (pedoman 4.3.5): judul, isi berparagraf menjorok satu tab, tempat &
            // bulan penandatanganan, jabatan, ruang tanda tangan, nama jelas tebal (tanpa NIP).
            SectionKind::KataPengantar => vec![
                Part::Style(STYLE_CHAPTER),
                Part::Text("Kata Pengantar".into()),
                Part::Para,
                Part::Style(STYLE_PREFACE),
                Part::Text("Publikasi ".into()),
                Part::Var(VAR_TITLE),
                Part::Text(" merupakan publikasi yang diterbitkan secara berkala oleh Badan Pusat Statistik. Publikasi ini menyajikan data dan informasi statistik yang diharapkan dapat menjadi rujukan bagi perencanaan, pemantauan, dan evaluasi pembangunan.".into()),
                Part::Para,
                Part::Text("Terima kasih dan penghargaan disampaikan kepada semua pihak yang telah berkontribusi dalam penyusunan publikasi ini. Kritik dan saran yang membangun sangat diharapkan untuk perbaikan publikasi pada masa mendatang.".into()),
                Part::Para,
                Part::Style(STYLE_SIGNATURE),
                Part::Text("\n".into()),
                Part::Var(VAR_CITY),
                Part::Text(", ".into()),
                Part::Var(VAR_SIGN_DATE),
                Part::Text("\n".into()),
                Part::Var(VAR_SIGNER_TITLE),
                Part::Text(",\n\n\n".into()),
                Part::Signer,
            ],
            other => vec![Part::Style(STYLE_CHAPTER), Part::Text(other.label().to_string()), Part::Para, Part::Style("Isi Teks")],
        };
        if !content.is_empty()
            && let Err(e) = text_frame(s, spread.clone(), body, &content, if kind == SectionKind::TimPenyusun { "center" } else { "left" }, false)
        {
            warn.push(e);
        }
        // ISSN di pojok kanan atas halaman tim penyusun dan daftar isi (Bab 3, butir 10c).
        if matches!(kind, SectionKind::TimPenyusun | SectionKind::DaftarIsi | SectionKind::DaftarPustaka) && !id.issn.trim().is_empty() {
            let top = [body[2] - 120.0, pt(m.top) - 22.0, body[2], pt(m.top) - 8.0];
            if let Err(e) = text_frame(s, spread, top, &[Part::Text("ISSN ".into()), Part::Var(VAR_ISSN)], "right", true) {
                warn.push(e);
            }
        }
    }
    if let Some(i) = first_roman {
        let _ = run(s, "layout.section", json!({ "page": i + 1, "startNumber": 1, "style": "lowerRoman" }));
    }
    if let Some(i) = first_arabic {
        let _ = run(s, "layout.section", json!({ "page": i + 1, "startNumber": 1, "style": "arabic" }));
    }
    let _ = run(s, "edit.deselectAll", json!({}));
    Ok(warn)
}

/// Atribut paragraf dengan pencegahan widow/orphan (minimal 2 baris di awal & akhir halaman)
/// dan judul/subjudul yang tidak tertinggal sendirian di bawah halaman.
fn keeps(name: &str, before: f64, after: f64) -> Value {
    let mut p = json!({ "spaceBefore": before, "spaceAfter": after });
    match name {
        "Isi Teks" => {
            p["keepLinesTogether"] = json!(true);
            p["keepFirst"] = json!(2);
            p["keepLast"] = json!(2);
            p["align"] = json!("leftJustified");
            p["firstLineIndent"] = json!(18.0);
        }
        STYLE_CHAPTER | STYLE_CHAPTER_NUMBER | "Subbab 1" | "Subbab 2" => {
            p["keepWithNext"] = json!(2);
            p["keepLinesTogether"] = json!(true);
            p["keepAllLines"] = json!(true);
        }
        _ => {}
    }
    p
}

/// Pastikan gaya isi & subjudul punya pencegahan widow/orphan (juga untuk dokumen lama).
pub fn ensure_keeps(s: &mut Session) {
    for name in ["Isi Teks", "Subbab 1", "Subbab 2", STYLE_CHAPTER] {
        let mut p = keeps(name, 0.0, 0.0);
        if let Some(o) = p.as_object_mut() {
            o.remove("spaceBefore");
            o.remove("spaceAfter");
            o.remove("align");
            o.remove("firstLineIndent");
        }
        let _ = run(s, "style.paragraph.edit", json!({ "name": name, "para": p }));
    }
}

fn inner_left(l: &PageLayout, recto: bool) -> f64 {
    if !l.facing_pages || recto { pt(l.margins.inside) } else { pt(l.margins.outside) }
}
fn inner_right(l: &PageLayout, recto: bool) -> f64 {
    if !l.facing_pages || recto { pt(l.margins.outside) } else { pt(l.margins.inside) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    Front,
    Inner,
    Back,
}

/// Tempatkan gambar sebagai isi penuh halaman `abs` (sampai bleed), tanpa halaman induk.
pub fn full_page_image(s: &mut Session, abs: usize, path: &str) -> Result<(), String> {
    let (si, x, w, h, _) = page_at(s, abs).ok_or("Halaman tidak ditemukan.")?;
    let bleed = pt(3.0);
    let _ = run(s, "layout.pages.applyParent", json!({ "pages": [abs], "parent": null }));
    run(s, "file.place", json!({ "path": path, "spread": si, "x": x - bleed, "y": -bleed, "width": w + 2.0 * bleed }))?;
    if let Some(b) = crate::controlbar::bounds_of(s) {
        let _ = run(s, "transform.resize", json!({ "from": [b.x0, b.y0, b.x1, b.y1], "to": [x - bleed, -bleed, x + w + bleed, h + bleed] }));
    }
    let _ = run(s, "object.fit", json!({ "mode": "fillProportionally" }));
    let _ = run(s, "object.sendToBack", json!({}));
    let _ = run(s, "edit.deselectAll", json!({}));
    Ok(())
}

pub fn import_cover(app: &mut Studio, which: Cover) {
    let Some(path) = crate::app::pick_image(match which {
        Cover::Front => "Pilih gambar kover depan",
        Cover::Inner => "Pilih gambar kover dalam (halaman judul utama)",
        Cover::Back => "Pilih gambar kover belakang",
    }) else {
        return;
    };
    let Some(st) = app.session.active() else { return };
    let total = st.doc.page_count();
    let facing = st.doc.settings.facing_pages;
    let page = match which {
        Cover::Front => 0,
        // Halaman judul utama: halaman ganjil sesudah kover depan (dan halaman kosong di baliknya).
        Cover::Inner => {
            if facing {
                2.min(total.saturating_sub(1))
            } else {
                1.min(total.saturating_sub(1))
            }
        }
        Cover::Back => total.saturating_sub(1),
    };
    app.status = Some(match full_page_image(&mut app.session, page, &path) {
        Ok(()) => (true, format!("Kover ditempatkan di halaman {}.", page + 1)),
        Err(e) => (false, e),
    });
}

/// Halaman yang sedang terlihat di tengah kanvas.
pub fn page_in_view(app: &mut Studio) -> Option<usize> {
    let layout = app.session.layout();
    let st = app.session.active()?;
    let c = app.canvas.center_point();
    let (sr, pi) = layout.page_at(&st.doc, c)?;
    let tataletak_doc::SpreadRef::Doc(si) = sr else { return None };
    Some(st.doc.spreads.iter().take(si).map(|s| s.pages.len()).sum::<usize>() + pi)
}

/// Pembatas bab (4.4.1): lembar di halaman ganjil tanpa nomor & running title, disusul halaman
/// baru, sehingga isi bab tetap dimulai di halaman ganjil. Disisipkan sebelum halaman yang tampil.
pub fn insert_divider(app: &mut Studio) {
    let Some(at) = page_in_view(app) else {
        app.status = Some((false, "Tampilkan halaman awal bab di kanvas terlebih dahulu.".into()));
        return;
    };
    let Some(path) = crate::app::pick_image("Pilih gambar pembatas bab") else { return };
    // Lembar pembatas harus di halaman ganjil (indeks genap).
    let mut first = at;
    let mut count = 2;
    if first % 2 == 1 {
        count += 1;
    }
    let s = &mut app.session;
    let r = (|| -> Result<(), String> {
        run(s, "layout.pages.insert", json!({ "count": count, "before": first }))?;
        if count == 3 {
            let _ = run(s, "layout.pages.applyParent", json!({ "pages": [first], "parent": null }));
            first += 1;
        }
        full_page_image(s, first, &path)?;
        let _ = run(s, "layout.pages.applyParent", json!({ "pages": [first + 1], "parent": null }));
        Ok(())
    })();
    app.status = Some(match r {
        Ok(()) => (true, format!("Pembatas bab disisipkan di halaman {}.", first + 1)),
        Err(e) => (false, e),
    });
}
