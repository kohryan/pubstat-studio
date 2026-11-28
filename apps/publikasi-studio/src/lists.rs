//! Daftar Isi, Daftar Tabel, dan Daftar Gambar otomatis (pedoman 4.3.7–4.3.9): diambil dari
//! judul bab/subbab dan keterangan tabel/gambar, lengkap dengan titik-titik pengisi, nomor
//! halaman, dan tautan ke halamannya (juga di PDF). Diperbarui setiap kali tabel/gambar
//! disisipkan, dokumen disimpan, atau PDF diekspor.

use std::collections::HashMap;

use serde_json::{Value, json};
use tataletak_doc::{PageSide, StoryId};
use tataletak_engine::Session;

use crate::bps::{MASTER_BLANK, MASTER_FRONT, STYLE_CHAPTER};
use crate::captions::{FIG_NUMBER, FIG_TITLE, TABLE_NUMBER, TABLE_TITLE};

pub const TOC_1: &str = "Daftar Isi 1";
pub const TOC_2: &str = "Daftar Isi 2";
pub const TOC_3: &str = "Daftar Isi 3";
pub const LIST_ENTRY: &str = "Daftar Tabel Gambar";

pub const HEAD_TOC: &str = "Daftar Isi";
pub const HEAD_TABLES: &str = "Daftar Tabel";
pub const HEAD_FIGURES: &str = "Daftar Gambar";
pub const HEAD_APPENDIX: &str = "Daftar Lampiran";

/// Judul bagian yang tidak dimasukkan ke daftar isi.
const NOT_IN_TOC: [&str; 4] = ["Tim Penyusun", "Daftar Isi", "Halaman Katalog", "Katalog"];

fn run(s: &mut Session, id: &str, p: Value) -> Result<Value, String> {
    s.execute(id, &p).map_err(|e| format!("{id}: {e}"))
}

#[derive(Clone, Debug)]
struct Entry {
    level: u8,
    text: String,
    page: String,
}

fn entries(s: &mut Session, styles: &[(&str, u8)]) -> Vec<Entry> {
    let p = json!({ "entries": styles.iter().map(|(st, l)| json!({ "style": st, "level": l })).collect::<Vec<_>>() });
    let Ok(v) = s.execute("toc.entries", &p) else { return vec![] };
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|e| Entry {
                    level: e.get("level").and_then(Value::as_u64).unwrap_or(1) as u8,
                    text: e.get("text").and_then(Value::as_str).unwrap_or("").trim().to_string(),
                    page: e.get("page").and_then(Value::as_str).map(str::to_string).or_else(|| e.get("page").map(|p| p.to_string())).unwrap_or_default(),
                })
                .filter(|e| !e.text.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Entri tabel/gambar: (nomor "Tabel 1.1", judul, halaman). Keterangan bertata letak nomor
/// terpisah (dua paragraf) digabung.
fn captions(s: &mut Session, word: &str, num_style: &str, title_style: &str) -> Vec<(String, String, String)> {
    let found = entries(s, &[(num_style, 1), (title_style, 2)]);
    let mut out: Vec<(String, String, String)> = Vec::new();
    let is_num = |t: &str| t.strip_prefix(word).is_some_and(|r| r.trim_start().starts_with(|c: char| c.is_ascii_digit()));
    let mut i = 0;
    while i < found.len() {
        let e = &found[i];
        if is_num(&e.text) {
            let rest = e.text[word.len()..].trim_start();
            let (num, title) = match rest.split_once(char::is_whitespace) {
                Some((n, t)) => (n.to_string(), t.trim().to_string()),
                None => (rest.to_string(), String::new()),
            };
            let title = if title.is_empty() && found.get(i + 1).is_some_and(|n| !is_num(&n.text)) {
                i += 1;
                found[i].text.clone()
            } else {
                title
            };
            out.push((format!("{word} {num}"), title, e.page.clone()));
        }
        i += 1;
    }
    out
}

/// Lampiran yang ada di dokumen: (nomor "Lampiran 1", judul, halaman).
pub fn appendix_entries(s: &mut Session) -> Vec<(String, String, String)> {
    captions(s, "Lampiran", TABLE_NUMBER, TABLE_TITLE)
}

/// Cerita daftar berjudul `heading`: (cerita, akhir paragraf judul, lebar teks bingkai).
fn list_story(s: &Session, heading: &str) -> Option<(StoryId, usize, f64)> {
    let st = s.active()?;
    for (sid, story) in &st.doc.stories {
        let r = story.para_ranges().into_iter().next()?;
        if story.paras.first().is_some_and(|p| p.style == STYLE_CHAPTER) && story.slice(r.clone()).trim() == heading {
            let frame = story.frames.first().and_then(|f| st.doc.item(*f))?;
            let w = frame.inner_bounds().width();
            return Some((*sid, r.end, w));
        }
    }
    None
}

/// Indeks halaman (1-based) dari nama halaman ("iii", "12").
fn page_index(s: &Session) -> HashMap<String, usize> {
    let mut m = HashMap::new();
    if let Some(st) = s.active() {
        for i in 0..st.doc.page_count() {
            m.entry(st.doc.page_name(i)).or_insert(i + 1);
        }
    }
    m
}

fn ensure_styles(s: &mut Session, width: f64) {
    let styles: Vec<String> = s.active().map(|st| st.doc.styles.paragraph.iter().map(|p| p.name.clone()).collect()).unwrap_or_default();
    let base = crate::fonts::DEFAULT_FAMILY;
    let right = json!({ "position": (width - 0.5).max(60.0), "align": "right", "leader": ". " });
    for (name, indent, first, bold, tabs, before) in [
        (TOC_1, 0.0, 0.0, true, json!([right.clone()]), 8.0),
        (TOC_2, 16.0, 0.0, false, json!([right.clone()]), 2.0),
        (TOC_3, 32.0, 0.0, false, json!([right.clone()]), 1.0),
        (LIST_ENTRY, 62.0, -62.0, false, json!([{ "position": 62.0 }, right.clone()]), 3.0),
    ] {
        let p = json!({
            "name": name,
            "para": { "align": "left", "leftIndent": indent, "firstLineIndent": first, "rightIndent": 0.0, "spaceBefore": before, "spaceAfter": 1.0, "tabs": tabs, "hyphenate": false },
            "chars": { "fontFamily": base, "fontStyle": if bold { "Bold" } else { "Regular" }, "size": 10.0 },
        });
        let id = if styles.iter().any(|n| n == name) { "style.paragraph.edit" } else { "style.paragraph.create" };
        let _ = run(s, id, p);
    }
}

/// Tulis ulang isi daftar (sesudah judulnya) dengan `rows` = (gaya, teks, nama halaman).
fn write_list(s: &mut Session, story: StoryId, from: usize, rows: &[(&str, String, String)]) -> Result<(), String> {
    let pages = page_index(s);
    let len = s.active().and_then(|st| st.doc.stories.get(&story)).map_or(from, |st| st.text.len());
    // Hapus isi lama (tautan lama ikut terhapus bersama teksnya).
    if len > from {
        run(s, "text.select", json!({ "story": story.0, "anchor": from, "focus": len }))?;
        run(s, "edit.clear", json!({}))?;
    }
    run(s, "text.select", json!({ "story": story.0, "anchor": from, "focus": from }))?;
    for (style, text, page) in rows {
        run(s, "text.insert", json!({ "text": "\n", "raw": true }))?;
        run(s, "style.paragraph.apply", json!({ "name": style }))?;
        let start = s.active().and_then(|st| st.selection.text).map(|t| t.range().start).unwrap_or(from);
        run(s, "text.insert", json!({ "text": format!("{text}\t{page}"), "raw": true }))?;
        let end = s.active().and_then(|st| st.selection.text).map(|t| t.range().start).unwrap_or(start);
        // Tautan ke halamannya (klik di aplikasi PDF membuka halaman itu).
        if let Some(n) = pages.get(page) {
            let _ = run(s, "text.select", json!({ "story": story.0, "anchor": start, "focus": end }));
            let _ = run(s, "hyperlink.create", json!({ "page": n, "name": text }));
            let _ = run(s, "text.select", json!({ "story": story.0, "anchor": end, "focus": end }));
        }
    }
    Ok(())
}

/// Hapus tautan lama yang sumbernya sudah tidak ada.
fn prune_links(s: &mut Session) {
    let ids: Vec<u64> = s
        .execute("hyperlink.list", &json!({}))
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter(|h| h.get("source").is_none_or(Value::is_null))
        .filter_map(|h| h.get("id").and_then(Value::as_u64))
        .collect();
    for id in ids {
        let _ = run(s, "hyperlink.delete", json!({ "id": id }));
    }
}

/// Sisipkan dua halaman untuk daftar baru sesudah bagian daftar isi (bagian baru mulai di
/// halaman ganjil, jumlah halaman tetap genap): halaman judul (induk B) + halaman kosong (C).
fn add_list_pages(s: &mut Session, heading: &str, after: &str) -> Result<(), String> {
    let (toc_story, _, _) = list_story(s, after).or_else(|| list_story(s, HEAD_TOC)).ok_or("Halaman Daftar Isi tidak ditemukan.")?;
    let (toc_page, next) = {
        let st = s.active().ok_or("Tidak ada dokumen.")?;
        let doc = &st.doc;
        let page_of = |id: tataletak_doc::ItemId| -> Option<usize> {
            let loc = doc.find(id)?;
            let tataletak_doc::SpreadRef::Doc(si) = loc.spread else { return None };
            let b = doc.item(id)?.bounds();
            Some(doc.first_page_of_spread(si) + doc.spreads[si].page_at_x(b.center().x).unwrap_or(0))
        };
        let last_toc_frame = *doc.stories.get(&toc_story).and_then(|s| s.frames.last()).ok_or("Bingkai daftar isi hilang.")?;
        let toc_page = page_of(last_toc_frame).ok_or("Halaman daftar isi tidak ditemukan.")?;
        // Bagian berikutnya: halaman pertama sesudahnya yang dibuka judul bagian.
        let mut next = doc.page_count();
        for (sid, story) in &doc.stories {
            if *sid == toc_story || !story.paras.first().is_some_and(|p| p.style == STYLE_CHAPTER || p.style == crate::bps::STYLE_CHAPTER_NUMBER) {
                continue;
            }
            if let Some(p) = story.frames.first().and_then(|f| page_of(*f))
                && p > toc_page
            {
                next = next.min(p);
            }
        }
        (toc_page, next)
    };
    let _ = toc_page;
    run(s, "layout.pages.insert", json!({ "count": 2, "before": next }))?;
    let _ = run(s, "layout.pages.applyParent", json!({ "pages": [next], "parent": MASTER_FRONT }));
    let _ = run(s, "layout.pages.applyParent", json!({ "pages": [next + 1], "parent": MASTER_BLANK }));
    // Bingkai isi dengan judul bagian.
    let (si, rect) = {
        let st = s.active().ok_or("Tidak ada dokumen.")?;
        let mut n = 0;
        let mut found = None;
        for (si, sp) in st.doc.spreads.iter().enumerate() {
            for p in &sp.pages {
                if n == next {
                    let (l, r) = if p.side == PageSide::Left { (p.margins.outside, p.margins.inside) } else { (p.margins.inside, p.margins.outside) };
                    found = Some((si, [p.x + l, p.margins.top, p.x + p.width - r, p.height - p.margins.bottom]));
                }
                n += 1;
            }
        }
        found.ok_or("Halaman baru tidak ditemukan.")?
    };
    let r = run(s, "frame.create", json!({ "spread": si, "rect": rect, "content": "text" }))?;
    run(s, "text.placeCaret", json!({ "frame": r["id"], "point": [rect[0] + 2.0, rect[1] + 2.0] }))?;
    run(s, "style.paragraph.apply", json!({ "name": STYLE_CHAPTER }))?;
    run(s, "text.insert", json!({ "text": heading, "raw": true }))?;
    Ok(())
}

/// Perbarui ketiga daftar. Mengembalikan ringkasan untuk bilah status.
pub fn update_all(s: &mut Session) -> Result<String, String> {
    if s.active().is_none() {
        return Err("Tidak ada dokumen.".into());
    }
    let selection = s.active().map(|st| st.selection.clone());
    let mut report = Vec::new();

    // Daftar tabel & gambar dulu (bisa menambah halaman, yang ikut masuk daftar isi).
    for (heading, word, num, title) in [(HEAD_TABLES, "Tabel", TABLE_NUMBER, TABLE_TITLE), (HEAD_FIGURES, "Gambar", FIG_NUMBER, FIG_TITLE), (HEAD_APPENDIX, "Lampiran", TABLE_NUMBER, TABLE_TITLE)] {
        let items = captions(s, word, num, title);
        if items.is_empty() && list_story(s, heading).is_none() {
            continue;
        }
        if list_story(s, heading).is_none() && list_story(s, HEAD_TOC).is_some() {
            // Urutan pedoman: Daftar Isi, Daftar Tabel, Daftar Gambar.
            let after = [HEAD_FIGURES, HEAD_TABLES, HEAD_TOC]
                .into_iter()
                .filter(|h| match heading {
                    HEAD_APPENDIX => true,
                    HEAD_FIGURES => *h != HEAD_FIGURES,
                    _ => *h == HEAD_TOC,
                })
                .find(|h| list_story(s, h).is_some())
                .unwrap_or(HEAD_TOC);
            add_list_pages(s, heading, after)?;
        }
        let Some((story, from, w)) = list_story(s, heading) else { continue };
        ensure_styles(s, w);
        // Halaman bisa bergeser setelah halaman baru disisipkan: ambil ulang.
        let items = captions(s, word, num, title);
        let rows: Vec<(&str, String, String)> = items.into_iter().map(|(n, t, p)| (LIST_ENTRY, format!("{n}\t{t}"), p)).collect();
        write_list(s, story, from, &rows)?;
        report.push(format!("{} {} entri", heading.to_lowercase(), rows.len()));
    }

    if let Some((story, from, w)) = list_story(s, HEAD_TOC) {
        ensure_styles(s, w);
        let found = entries(s, &[(STYLE_CHAPTER, 1), ("Subbab 1", 2), ("Subbab 2", 3)]);
        let rows: Vec<(&str, String, String)> = found
            .into_iter()
            .filter(|e| !(e.level == 1 && NOT_IN_TOC.contains(&e.text.as_str())))
            .map(|e| ([TOC_1, TOC_2, TOC_3][(e.level as usize).clamp(1, 3) - 1], e.text, e.page))
            .collect();
        write_list(s, story, from, &rows)?;
        report.push(format!("daftar isi {} entri", rows.len()));
    }
    prune_links(s);
    if let Some(sel) = selection {
        // Kembalikan pilihan objek pengguna (pilihan teks di daftar sudah tidak berlaku).
        if !sel.items.is_empty() {
            let ids: Vec<u64> = sel.items.iter().map(|i| i.0).collect();
            let _ = run(s, "selection.set", json!({ "ids": ids }));
        } else {
            let _ = run(s, "edit.deselectAll", json!({}));
        }
    }
    Ok(if report.is_empty() { "Belum ada halaman Daftar Isi untuk diperbarui.".into() } else { format!("Diperbarui: {}.", report.join(", ")) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toc_tables_and_figures_are_generated_with_pages_and_links() {
        let t = bps_pedoman::template("buku-b5").unwrap();
        let mut s = Session::new();
        let id = bps_pedoman::Identity { title: "Uji".into(), ..bps_pedoman::Identity::new_for_current_year() };
        crate::bps::create(&mut s, t, &id, &t.layout()).unwrap();
        // Tabel di halaman bab pertama.
        let (si, page) = {
            let st = s.active().unwrap();
            let doc = &st.doc;
            let (si, it) = doc.spreads.iter().enumerate().flat_map(|(si, sp)| sp.items.iter().map(move |it| (si, it))).find(|(_, it)| it.text_frame().is_some_and(|tf| doc.stories[&tf.story].text.contains("Latar Belakang"))).unwrap();
            let b = it.bounds();
            (si, doc.spreads[si].pages.iter().find(|p| b.center().x >= p.x && b.center().x < p.x + p.width).unwrap().clone())
        };
        let sp = crate::components::Spot { spread: si, page, y: 200.0 };
        crate::components::insert_table_at(&mut s, &sp, &crate::bpstable::Spec::default()).unwrap();
        let pages_before = s.active().unwrap().doc.page_count();
        let m = update_all(&mut s).unwrap();
        eprintln!("{m}");
        let doc = &s.active().unwrap().doc;
        assert_eq!(doc.page_count(), pages_before + 2, "halaman Daftar Tabel + halaman kosong");
        assert_eq!(doc.page_count() % 2, 0);
        let text = |h: &str| doc.stories.values().find(|st| st.text.starts_with(h)).map(|st| st.text.clone()).unwrap_or_default();
        let toc = text("Daftar Isi");
        eprintln!("{toc:?}\n{:?}", text("Daftar Tabel"));
        assert!(toc.contains("Judul Bab\t") && toc.contains("1.1 Latar Belakang\t") && toc.contains("Daftar Tabel\t"), "{toc:?}");
        assert!(!toc.contains("Tim Penyusun"));
        assert!(text("Daftar Tabel").contains("Tabel 1.1\tJudul Tabel"), "{:?}", text("Daftar Tabel"));
        assert!(!doc.hyperlinks.is_empty(), "tautan ke halaman");
        // Memperbarui lagi tidak menggandakan entri atau halaman.
        update_all(&mut s).unwrap();
        let doc = &s.active().unwrap().doc;
        assert_eq!(doc.page_count(), pages_before + 2);
        let toc2 = doc.stories.values().find(|st| st.text.starts_with("Daftar Isi")).unwrap().text.clone();
        assert_eq!(toc2, toc);
    }
}

#[cfg(test)]
mod appendix_tests {
    use super::*;

    #[test]
    fn appendix_tables_and_images_share_numbers_and_all_lists_are_in_toc() {
        let t = bps_pedoman::template("buku-b5").unwrap();
        let mut s = Session::new();
        let id = bps_pedoman::Identity { title: "Uji".into(), ..bps_pedoman::Identity::new_for_current_year() };
        crate::bps::create(&mut s, t, &id, &t.layout()).unwrap();
        let spot = |s: &Session, needle: &str, y: f64| {
            let st = s.active().unwrap();
            let doc = &st.doc;
            let (si, it) = doc.spreads.iter().enumerate().flat_map(|(si, sp)| sp.items.iter().map(move |it| (si, it))).find(|(_, it)| it.text_frame().is_some_and(|tf| doc.stories[&tf.story].text.contains(needle))).unwrap();
            let b = it.bounds();
            crate::components::Spot { spread: si, page: doc.spreads[si].pages.iter().find(|p| b.center().x >= p.x && b.center().x < p.x + p.width).unwrap().clone(), y }
        };
        let dir = std::env::temp_dir().join("ps-app");
        std::fs::create_dir_all(&dir).unwrap();
        let png = tataletak_images::png_from_rgba(200, 120, vec![70u8; 200 * 120 * 4]).unwrap();
        let img = dir.join("a.png");
        std::fs::write(&img, png).unwrap();
        let img = img.to_string_lossy().to_string();
        let bab = spot(&s, "Latar Belakang", 200.0);
        crate::components::insert_table_at(&mut s, &bab, &crate::bpstable::Spec::default()).unwrap();
        let sp2 = spot(&s, "Latar Belakang", 420.0);
        crate::components::insert_figure_at(&mut s, &sp2, &img, &crate::captions::Figure::default()).unwrap();
        let pustaka = spot(&s, "Daftar Pustaka", 200.0);
        let m = crate::components::insert_table_at(&mut s, &pustaka, &crate::bpstable::Spec { appendix: true, title: "Lampiran Tabel".into(), ..Default::default() }).unwrap();
        assert!(m.starts_with("Lampiran 1"), "{m}");
        let sp4 = spot(&s, "Daftar Pustaka", 450.0);
        let m = crate::components::insert_figure_as(&mut s, &sp4, &img, &crate::captions::Figure { title: "Kuesioner".into(), ..Default::default() }, crate::captions::Kind::Appendix).unwrap();
        assert!(m.starts_with("Lampiran 2"), "{m}");
        update_all(&mut s).unwrap();
        let doc = &s.active().unwrap().doc;
        let text = |h: &str| doc.stories.values().find(|st| st.text.starts_with(h)).map(|st| st.text.clone()).unwrap_or_default();
        let toc = text("Daftar Isi");
        let app = text("Daftar Lampiran");
        eprintln!("{toc:?}\n{app:?}");
        assert!(app.contains("Lampiran 1\tLampiran Tabel") && app.contains("Lampiran 2\tKuesioner"), "{app:?}");
        for h in ["Daftar Tabel\t", "Daftar Gambar\t", "Daftar Lampiran\t"] {
            assert!(toc.contains(h), "{h} di daftar isi: {toc:?}");
        }
        assert!(!text("Daftar Tabel").contains("Lampiran"), "lampiran tidak masuk daftar tabel");
        // Lampiran gambar tanpa sumber.
        let fig_texts: String = doc.stories.values().filter(|st| st.text.contains("Kuesioner")).map(|st| st.text.clone()).collect();
        assert!(!fig_texts.contains("Sumber"), "{fig_texts:?}");
        assert_eq!(doc.page_count() % 2, 0);
        // Daftar Tabel/Gambar/Lampiran di bagian pendahuluan (romawi), sebelum bab.
        for h in ["Daftar Tabel\t", "Daftar Gambar\t", "Daftar Lampiran\t"] {
            let line = toc.lines().find(|l| l.starts_with(h)).unwrap();
            let page = line.rsplit('\t').next().unwrap();
            assert!(page.chars().all(|c| "ivxlc".contains(c)), "{h} di halaman romawi, bukan {page}");
        }
    }
}
