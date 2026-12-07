//! Buka dokumen Word (.docx / .doc) sebagai dokumen tata letak Pusaka Studio.
//!
//! Teks, gaya, tabel, catatan kaki, dan daftar berpoin/bernomor dibawa lewat pengimpor teks
//! mesin (`tataletak-textimport`). Gambar Word ditandai di teks, lalu ditempatkan sebagai gambar
//! tertambat (di atas baris, rata tengah) di posisi aslinya. Ukuran kertas dan margin mengikuti
//! bagian pertama dokumen Word; teks mengalir otomatis ke halaman sebanyak yang dibutuhkan.
//! Gaya judul Word (Heading 1–3) diganti nama menjadi gaya BPS (Judul Bab, Subbab 1–2) agar
//! Daftar Isi, running title, dan Periksa langsung bekerja.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tataletak_engine::Session;

/// Ekstensi yang dibuka sebagai dokumen Word.
pub fn is_word(ext: &str) -> bool {
    matches!(ext, "docx" | "docm" | "dotx" | "doc" | "dot")
}

/// Hasil pembukaan: jumlah gambar yang ditempatkan dan peringatan.
pub struct Opened {
    pub images: usize,
    pub warnings: Vec<String>,
}

fn run(s: &mut Session, id: &str, p: Value) -> Result<Value, String> {
    s.execute(id, &p).map_err(|e| format!("{id}: {e}"))
}

/// Byte .docx dari berkas Word (berkas .doc lama diubah dulu ke .docx).
fn docx_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let raw = std::fs::read(path).map_err(|e| format!("Tidak dapat membaca {}: {e}", path.display()))?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    // Word 97–2003 (.doc) berkas OLE: kenali dari isinya, bukan hanya ekstensinya.
    let ole = raw.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    if ole || matches!(ext.as_str(), "doc" | "dot") {
        let doc = craft_doc_binary::read(&raw).map_err(|e| format!("Berkas .doc tidak dapat dibaca: {e}"))?;
        return craft_docx::write(&doc).map_err(|e| format!("Berkas .doc tidak dapat diubah: {e}"));
    }
    Ok(raw)
}

/// Folder sementara unik per pembukaan (beberapa dokumen bisa dibuka bersamaan).
pub(crate) fn temp_dir(kind: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    std::env::temp_dir().join(format!("pubstat-{kind}-{}-{stamp}-{n}", std::process::id()))
}

/// Ekstensi berkas gambar dari nama media Word (bawaan: png).
fn image_ext(name: &str) -> String {
    Path::new(name).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_else(|| "png".into())
}

/// Tinggi baris "Single" Word untuk keluarga font (em): ascent + descent + line gap tabel hhea,
/// dari font yang terpasang (Word di Mac mengukur baris dengan metrik ini).
fn word_line_height(family: &str) -> Option<f32> {
    let db = tataletak_fonts::FontDb::global();
    if !db.system_fonts_cataloged() {
        db.load_system_fonts();
    }
    if !db.has_family(family) {
        return None;
    }
    let face = db.face(family, "Regular");
    if face.is_placeholder() {
        return None;
    }
    let (upem, asc, desc, gap) = tataletak_fonts::line_metrics(face.data(), face.index())?;
    Some((asc - desc + gap.max(0.0)) / upem)
}

/// Buka `path` sebagai dokumen baru di sesi.
pub fn open(s: &mut Session, path: &Path) -> Result<Opened, String> {
    tataletak_textimport::set_line_height_provider(word_line_height);
    let docx = docx_bytes(path)?;
    let metadata_warning = match crate::docx_layout::restore(&docx) {
        Ok(crate::docx_layout::Restored::Current(native)) => {
            match tataletak_engine::cmd::open_native_bytes(s, &native, &path.to_string_lossy()) {
                Ok(opened) => {
                    let images = s.active().map_or(0, |st| st.doc.assets.len());
                    let warnings = opened["warnings"].as_array().into_iter().flatten().filter_map(|w| w.as_str().map(str::to_owned)).collect();
                    return Ok(Opened { images, warnings });
                }
                Err(e) => Some(format!("Layout Pubstat tidak dapat dibaca ({e}); isi Word diimpor ulang.")),
            }
        }
        Ok(crate::docx_layout::Restored::Absent) => None,
        Ok(crate::docx_layout::Restored::WordChanged) => Some("Dokumen telah diubah di luar Pubstat; isi Word terbaru diimpor ulang.".to_string()),
        Err(e) => Some(format!("Layout Pubstat tidak dapat dipulihkan ({e}); isi Word diimpor ulang.")),
    };
    let (_, images, page) = tataletak_textimport::import_word(&docx, true).map_err(|e| format!("Dokumen Word tidak dapat dibaca: {e}"))?;
    // A4 dengan margin 2,5 cm bila Word tidak menyebut ukuran kertas.
    let page = page.filter(|p| p.width > 72.0 && p.height > 72.0).unwrap_or(tataletak_textimport::WordPage {
        width: 595.28,
        height: 841.89,
        top: 70.87,
        bottom: 70.87,
        left: 70.87,
        right: 70.87,
        restarts: Vec::new(),
        sections: Vec::new(),
    });
    // Word tidak mengenal spread: halaman berhadapan hanya bila "Mirror margins" dinyalakan.
    // Ganjil/genap header-footer mengikuti nomor halaman, bukan sisi spread.
    let mirror = craft_docx::read(&docx).map(|d| d.settings.mirror_margins).unwrap_or(false);
    let dir = temp_dir("word");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let docx_path = dir.join("naskah.docx");
    std::fs::write(&docx_path, &docx).map_err(|e| e.to_string())?;

    let title = path.file_stem().and_then(|n| n.to_str()).unwrap_or("Dokumen Word").to_string();
    run(
        s,
        "file.new",
        json!({
            "intent": "print", "units": "millimeters",
            "width": page.width, "height": page.height, "pages": 1, "facingPages": mirror,
            "margins": { "top": page.top, "bottom": page.bottom, "inside": page.left, "outside": page.right },
            "title": title,
        }),
    )?;
    // Bingkai teks pertama di dalam margin halaman 1 (halaman kanan: kiri = margin dalam).
    let (px, py) = s.active().and_then(|st| st.doc.spreads.first()?.pages.first().map(|pg| (pg.x, 0.0))).unwrap_or((0.0, 0.0));
    let rect = [px + page.left, py + page.top, px + page.width - page.right, py + page.height - page.bottom];
    let frame = run(s, "frame.create", json!({ "spread": 0, "rect": rect, "content": "text", "label": "pubstat:word-body" }))?;
    let fid = frame.get("id").and_then(Value::as_u64).ok_or("Bingkai teks tidak dibuat")?;
    let placed = run(s, "file.place", json!({ "path": docx_path.to_string_lossy(), "frame": fid, "imageTokens": true, "link": false }))?;
    let mut warnings: Vec<String> = placed.get("warnings").and_then(Value::as_array).into_iter().flatten().filter_map(|w| w.as_str().map(str::to_string)).collect();
    warnings.extend(metadata_warning);
    let sid = s
        .active()
        .and_then(|st| st.doc.item(tataletak_doc::ItemId(fid))?.text_frame().map(|t| t.story.0))
        .ok_or("Teks Word tidak masuk ke bingkai")?;

    // Gambar: dari yang terakhir, agar posisi token sebelumnya tidak bergeser.
    let column_w = page.width - page.left - page.right;
    let mut placed_images = 0;
    // Latar dan textbox bebas baru ditaruh di halaman setelah posisi penandanya diketahui.
    let mut behind: Vec<usize> = Vec::new();
    let mut floating = Vec::new();
    for (n, img) in images.iter().enumerate().rev() {
        let token = tataletak_textimport::image_token(n);
        let page_textbox = img.shape.as_ref().is_some_and(|shape| shape.text_docx.is_some())
            && img.float.as_ref().is_some_and(|f| f.wrap == "front" && f.h_rel == "page" && f.v_rel == "page");
        if img.float.as_ref().is_some_and(|f| f.wrap == "behind") || page_textbox {
            behind.push(n);
            continue;
        }
        let in_story = s.active().and_then(|st| st.doc.story(tataletak_doc::StoryId(sid))?.text.find(&token));
        // Penanda di dalam sel tabel: hapus dari teks sel, objek ditambatkan di sel itu.
        let in_cell = if in_story.is_none() { take_cell_token(s, sid, &token) } else { None };
        let Some(pos) = in_story.or(in_cell.map(|c| c.3)) else { continue };
        if in_cell.is_none() {
            run(s, "text.select", json!({ "story": sid, "anchor": pos, "focus": pos + token.len() }))?;
            run(s, "text.delete", json!({}))?;
        }
        let file = dir.join(format!("gambar-{n}.{}", image_ext(&img.name)));
        // Gambar sebaris dibatasi lebar kolom; gambar mengambang memakai ukuran aslinya di Word.
        let natural = img.width.is_finite() && img.width > 1.0;
        let width = match (&img.float, natural) {
            (Some(_), true) => img.width,
            (None, true) => img.width.min(column_w),
            _ => column_w * 0.8,
        };
        let id = match create_object(s, img, &file, json!(0), rect[0], rect[1], width) {
            Ok(v) => v,
            Err(e) => {
                warnings.push(format!("Objek {} ({}) tidak dapat ditempatkan: {e}", n + 1, img.name));
                continue;
            }
        };
        let params = match &img.float {
            // Rumus: sebaris, bagian bawahnya turun sedalam kedalaman rumus di bawah garis dasar.
            None if img.baseline.is_some() => json!({ "ids": [id], "story": sid, "pos": pos, "position": "inline", "yOffset": -img.baseline.unwrap_or(0.0) }),
            None => json!({ "ids": [id], "story": sid, "pos": pos, "position": "aboveLine", "align": "center", "spaceBefore": 4.0, "spaceAfter": 4.0 }),
            Some(f) => {
                // Lilitan teks seperti di Word (Layout Options).
                // Square: kotak pembatas; Tight/Through: mengikuti kontur gambar (kanal alfa),
                // seperti Word melilitkan teks pada bentuk foto berlatar transparan.
                match f.wrap {
                    "square" => {
                        let _ = run(s, "object.textWrap", json!({ "ids": [id], "mode": "boundingBox", "offset": 6.0 }));
                    }
                    "tight" | "through" => {
                        let contour = run(s, "object.textWrap", json!({ "ids": [id], "mode": "contour", "contour": "alphaChannel", "offset": 6.0 }));
                        if contour.is_err() {
                            let _ = run(s, "object.textWrap", json!({ "ids": [id], "mode": "boundingBox", "offset": 6.0 }));
                        }
                    }
                    "topBottom" => {
                        let _ = run(s, "object.textWrap", json!({ "ids": [id], "mode": "jumpObject", "offset": 6.0 }));
                    }
                    _ => {}
                }
                float_params(id, sid, pos, f, &page, (img.width.max(1.0), img.height.max(1.0)))
            }
        };
        let mut params = params;
        // Word mengukur posisi relatif paragraf dari atas baris, penambat dari baseline-nya.
        if params["yRelative"] == "anchor" && img.float.as_ref().is_some_and(|f| f.v_align.is_none()) {
            let asc = anchor_ascent(s, sid, in_cell, pos);
            params["yOffset"] = json!(params["yOffset"].as_f64().unwrap_or(0.0) - asc);
        }
        if let Some((table, row, col, _)) = in_cell {
            params["cell"] = json!({ "table": table, "row": row, "col": col });
            if params["position"] == "aboveLine" {
                params["position"] = json!("inline");
            }
        }
        match run(s, "anchored.insert", params) {
            Ok(_) if img.baseline.is_some() && in_cell.is_none() => {
                // Baris rumus setinggi rumusnya, seperti Word (leading otomatis pada karakternya).
                let _ = s.edit(|d, _| {
                    let mark = tataletak_doc::OBJECT_MARK.len_utf8();
                    let Some(st) = d.story(tataletak_doc::StoryId(sid)) else { return Ok(json!(null)) };
                    // Rumus tampilan (sendirian di paragrafnya): Word mengukur barisnya dari
                    // atas sampai bawah rumus, jadi bagian di bawah garis dasar ikut mendorong
                    // paragraf berikutnya.
                    let pi = st.para_at(pos);
                    let alone = st.para_ranges().get(pi).is_some_and(|r| st.text[r.clone()].trim_end_matches('\n') == tataletak_doc::OBJECT_MARK.to_string());
                    let after = st.paras.get(pi).map(|pf| d.styles.resolve_para(pf).0.space_after).unwrap_or(0.0);
                    let [lead, below] = img.math_line;
                    let text_lead = match st.char_format_of(pos.saturating_sub(1)).over.leading {
                        Some(tataletak_doc::Leading::Points(l)) => l,
                        _ => 0.0,
                    };
                    if let Some(st) = d.story_mut(tataletak_doc::StoryId(sid)) {
                        st.format_chars(pos..pos + mark, |f| f.over.leading = Some(tataletak_doc::Leading::Points(lead.max(text_lead))));
                        if alone {
                            st.format_paras(pos..pos + mark, |p| p.para.space_after = Some(after + below));
                        }
                    }
                    Ok(json!(null))
                });
                placed_images += 1;
            }
            Ok(_) => {
                placed_images += 1;
                if img.float.is_some() && in_cell.is_none() { floating.push(id); }
            },
            Err(e) => warnings.push(format!("Gambar {} tidak dapat ditambatkan: {e}", n + 1)),
        }
    }

    // Gaya judul Word → gaya BPS (yang dipakai Daftar Isi, running title, dan Periksa).
    for (word, bps) in [("Heading 1", crate::bps::STYLE_CHAPTER), ("Heading 2", "Subbab 1"), ("Heading 3", "Subbab 2")] {
        let exists = s.active().is_some_and(|st| st.doc.styles.paragraph.iter().any(|p| p.name == word));
        let taken = s.active().is_some_and(|st| st.doc.styles.paragraph.iter().any(|p| p.name == bps));
        if exists && !taken {
            let _ = run(s, "style.paragraph.edit", json!({ "name": word, "rename": bps }));
        }
    }
    // Alirkan teks ke halaman berikutnya sampai seluruhnya tampil.
    run(s, "story.autoflow", json!({ "story": sid }))?;
    // Word floating objects remain independent page objects at their composed positions.
    for id in floating {
        let index = s.active().and_then(|st| st.doc.story(tataletak_doc::StoryId(sid))?.objects.iter().position(|o| o.item.id.0 == id));
        if let Some(index) = index && let Err(e) = run(s, "anchored.release", json!({"story": sid, "index": index})) {
            warnings.push(format!("Objek mengambang belum dapat dipisahkan: {e}"));
        }
    }

    // Bagian Word berikutnya yang memulai ulang nomor halaman (mis. sesudah kover: i, ii, …
    // lalu Bab mulai 1): di halaman tempat paragraf pertamanya jatuh.
    for (pi, start, style) in &page.restarts {
        if let Some(abs) = section_page(s, sid, *pi) {
            let _ = run(s, "layout.section", json!({ "page": abs + 1, "startNumber": (*start).max(1), "style": style }));
            if abs == 0 {
                let _ = s.edit(|d, _| {
                    d.settings.book_restart = true;
                    Ok(json!(null))
                });
            }
        }
    }
    // Latar tetap di belakang, textbox bebas tetap menjadi bingkai yang bisa dipilih.
    behind.sort_by_key(|n| if images[*n].float.as_ref().is_some_and(|f| f.wrap == "behind") { (0, usize::MAX - *n) } else { (1, *n) });
    for n in behind {
        let img = &images[n];
        let Some(f) = &img.float else { continue };
        let token = tataletak_textimport::image_token(n);
        let Some((si, x, y, pos)) = behind_place(s, sid, &token, img, f) else { continue };
        let _ = run(s, "text.select", json!({ "story": sid, "anchor": pos, "focus": pos + token.len() }));
        let _ = run(s, "text.delete", json!({}));
        let file = dir.join(format!("gambar-{n}.{}", image_ext(&img.name)));
        match create_object(s, img, &file, json!(si), x, y, img.width.max(1.0)) {
            Ok(id) => {
                let _ = run(s, "selection.set", json!({ "ids": [id] }));
                if f.wrap == "behind" {
                    let _ = run(s, "object.arrange", json!({ "to": "back" }));
                }
                placed_images += 1;
            }
            Err(e) => warnings.push(format!("Gambar {} ({}) tidak dapat ditempatkan: {e}", n + 1, img.name)),
        }
    }
    // Header dan footer Word (teks, nomor halaman, ornamen) di halaman induk.
    match header_footer(s, &docx, &page, &dir, sid) {
        Ok(n) => placed_images += n,
        Err(e) => warnings.push(format!("Header/footer: {e}")),
    }
    if std::env::var_os("PUBSTAT_DEBUG_HF").is_some()
        && let Some(st) = s.active()
    {
        for (i, p) in st.doc.parents.iter().enumerate() {
            eprintln!("parent {i} {:?}: {} items, pages {:?}", p.parent.as_ref().map(|x| x.label()), p.items.len(), p.pages.iter().map(|pg| pg.side).collect::<Vec<_>>());
        }
        for (si, sp) in st.doc.spreads.iter().enumerate().take(10) {
            eprintln!("spread {si}: {:?}", sp.pages.iter().map(|pg| (pg.side, pg.parent)).collect::<Vec<_>>());
        }
    }
    let _ = run(s, "selection.set", json!({ "ids": [] }));
    let _ = std::fs::remove_dir_all(&dir);
    let st = s.doc_mut().map_err(|e| e.to_string())?;
    st.path = Some(path.to_string_lossy().into_owned());
    st.saved_revision = st.revision;
    st.saved_doc = st.doc.clone();
    Ok(Opened { images: placed_images, warnings })
}

/// Simpan Word ke DOCX sumber, dengan cadangan asli sebelum penulisan pertama.
pub fn save(s: &mut Session, path: &Path) -> Result<(), String> {
    let source = s.active().and_then(|st| st.path.as_ref()).map(PathBuf::from)
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("docx")));
    let template = match source {
        Some(source) => craft_docx::read(&tataletak_engine::io::read_file(source)?).map_err(|e| format!("Word sumber tidak dapat dibaca: {e}"))?,
        None => craft_wordmodel::Document::default(),
    };
    crate::docx_export::export_with_template(s, path, template)?;
    let st = s.doc_mut().map_err(|e| e.to_string())?;
    st.path = Some(path.to_string_lossy().into_owned());
    st.saved_revision = st.revision;
    st.saved_doc = st.doc.clone();
    s.prefs.note_recent_file(&path.to_string_lossy());
    crate::book::invalidate_external(path);
    Ok(())
}

/// Header dan footer bagian pertama dokumen Word ke halaman induk A: setiap bagian ditulis
/// sebagai .docx kecil (gaya dan gambar yang sama), lalu ditempatkan ke bingkai teks di area
/// header/footer halaman induk. Nomor halaman Word menjadi nomor halaman otomatis; gambar
/// mengambang (ornamen) ditaruh di halaman induk pada posisinya di Word, paling belakang.
fn header_footer(s: &mut Session, docx: &[u8], page: &tataletak_textimport::WordPage, dir: &Path, body: u64) -> Result<usize, String> {
    let doc = craft_docx::read(docx).map_err(|e| e.to_string())?;
    let Some((_, sec)) = doc.sections().first().map(|(i, s)| (*i, (*s).clone())) else { return Ok(0) };
    let even_odd = doc.settings.even_odd_headers;
    // Nomor halaman awal dan gayanya dari bagian pertama Word (mis. Bab II mulai hlm. 17).
    if sec.page_num_set || sec.page_num_start.is_some() {
        use craft_wordmodel::section::NumFormat as F;
        let style = match sec.page_num_format {
            F::UpperRoman => "upperRoman",
            F::LowerRoman => "lowerRoman",
            F::UpperLetter => "upperLetters",
            F::LowerLetter => "lowerLetters",
            _ => "arabic",
        };
        let _ = run(s, "layout.section", json!({ "page": 1, "startNumber": sec.page_num_start.unwrap_or(1).max(1), "style": style }));
        // Di buku, nomor awal Word ini dipertahankan (seperti "Start Page Numbering at").
        if sec.page_num_start.is_some() {
            let _ = s.edit(|d, _| {
                d.settings.book_restart = true;
                Ok(json!(null))
            });
        }
    }
    // Header/footer per bagian Word, seperti di Word: tiap bagian mewarisi dari bagian
    // sebelumnya bila tidak menetapkan sendiri; "halaman pertama berbeda" dan "ganjil/genap
    // berbeda". Tiap kombinasi unik menjadi satu halaman induk (A, B, …) yang diterapkan ke
    // halaman-halaman bagian itu.
    let secs: Vec<craft_wordmodel::section::SectionProps> = doc.sections().iter().map(|(_, x)| (*x).clone()).collect();
    let mut inherited_h = [None, None, None];
    let mut inherited_f = [None, None, None];
    // (default, first, even) per bagian, sudah diwarisi.
    let mut sets: Vec<([Option<u32>; 3], [Option<u32>; 3], bool)> = Vec::new();
    for x in &secs {
        let h = [x.headers.default.or(inherited_h[0]), x.headers.first.or(inherited_h[1]), x.headers.even.or(inherited_h[2])];
        let f = [x.footers.default.or(inherited_f[0]), x.footers.first.or(inherited_f[1]), x.footers.even.or(inherited_f[2])];
        inherited_h = h;
        inherited_f = f;
        sets.push((h, f, x.title_page));
    }
    // Halaman awal tiap bagian setelah teks mengalir.
    let total = s.active().map(|st| st.doc.page_count()).unwrap_or(0);
    let mut starts: Vec<(usize, usize)> = page
        .sections
        .iter()
        .filter_map(|(pi, si)| section_page(s, body, *pi).map(|pg| (pg, *si)))
        .collect();
    if starts.is_empty() {
        starts.push((0, 0));
    }
    starts.sort();
    starts[0].0 = 0;
    // Kunci halaman induk per halaman: (header, footer) yang berlaku di halaman itu.
    type Key = (Option<u32>, Option<u32>);
    let numbers: Vec<u32> = s.active().map(|st| (0..total).map(|i| st.doc.page_number(i)).collect()).unwrap_or_default();
    let key_of = |si: usize, first: bool, odd: bool| -> Key {
        let (h, f, title) = sets.get(si).copied().unwrap_or(([None; 3], [None; 3], false));
        if first && title {
            return (h[1], f[1]);
        }
        // Word: header/footer "genap" hanya bila Different Odd & Even Pages menyala.
        let pick = |set: [Option<u32>; 3]| if even_odd && !odd { set[2] } else { set[0] };
        (pick(h), pick(f))
    };
    let _ = &numbers;
    // Ganjil/genap menurut posisi halaman fisik (halaman 1, 3, 5 … ganjil), seperti cetak Word.
    let mut page_keys: Vec<Key> = (0..total).map(|i| key_of(0, i == 0, i % 2 == 0)).collect();
    for (n, (p0, si)) in starts.iter().enumerate() {
        let p1 = starts.get(n + 1).map_or(total, |x| x.0).min(total);
        for (k, pk) in page_keys.iter_mut().enumerate().take(p1).skip(*p0) {
            let odd = k % 2 == 0;
            *pk = key_of(*si, k == *p0, odd);
        }
    }
    let mut keys: Vec<Key> = Vec::new();
    for k in &page_keys {
        if !keys.contains(k) {
            keys.push(*k);
        }
    }
    let mut placed = 0;
    for (ki, key) in keys.iter().enumerate() {
        // Kunci pertama memakai halaman induk A; lainnya halaman induk baru (tanpa dasar).
        let (pidx, prefix) = if ki == 0 {
            (0usize, None)
        } else {
            let made = run(s, "layout.parents.new", json!({ "name": format!("Word {}", ki + 1), "basedOn": null }))?;
            let idx = s.active().map(|st| st.doc.parents.len().saturating_sub(1)).unwrap_or(0);
            (idx, made.get("prefix").and_then(Value::as_str).map(str::to_string))
        };
        if let Some(prefix) = &prefix {
            let pages: Vec<usize> = page_keys.iter().enumerate().filter(|(_, k)| *k == key).map(|(i, _)| i).collect();
            let _ = run(s, "layout.pages.applyParent", json!({ "pages": pages, "parent": prefix }));
        }
        let parent_pages: Vec<(f64, f64, f64, bool)> = s
            .active()
            .and_then(|st| st.doc.parents.get(pidx).map(|p| p.pages.iter().map(|pg| (pg.x, pg.width, pg.height, pg.side == tataletak_doc::PageSide::Left)).collect()))
            .unwrap_or_default();
        let spread = json!({ "kind": "parent", "index": pidx });
        for (k, (px, pw, ph, _left)) in parent_pages.into_iter().enumerate() {
            for header in [true, false] {
                let id = if header { key.0 } else { key.1 };
                let Some(part) = id.and_then(|id| doc.parts.get(&id)) else { continue };
                let mut sub = doc.clone();
                sub.body = part.blocks.clone();
                let Ok(bytes) = craft_docx::write(&sub) else { continue };
                let Ok((imported, images, _)) = tataletak_textimport::import_word(&bytes, true) else { continue };
                if imported.story.text.trim().is_empty() && images.is_empty() {
                    continue;
                }
                let file = dir.join(format!("{}-{ki}-{k}.docx", if header { "header" } else { "footer" }));
                std::fs::write(&file, &bytes).map_err(|e| e.to_string())?;
                let (x0, x1) = (px + page.left, px + pw - page.right);
                let rect = if header {
                    let y0 = f64::from(sec.header).max(4.0);
                    [x0, y0, x1, page.top.max(y0 + 14.0)]
                } else {
                    let y1 = ph - f64::from(sec.footer).max(4.0);
                    [x0, (ph - page.bottom).min(y1 - 14.0).min(ph * 0.75), x1, y1]
                };
                let frame = run(s, "frame.create", json!({ "spread": spread, "rect": rect, "content": "text" }))?;
                let Some(fid) = frame.get("id").and_then(Value::as_u64) else { continue };
                run(s, "file.place", json!({ "path": file.to_string_lossy(), "frame": fid, "imageTokens": true, "link": false }))?;
                if !header {
                    // Footer Word bertumpu di jarak footer dan tumbuh ke atas.
                    let _ = run(s, "object.textFrameOptions", json!({ "ids": [fid], "verticalJustification": "bottom", "inset": 0.0 }));
                }
                let Some(sid) = s.active().and_then(|st| st.doc.item(tataletak_doc::ItemId(fid))?.text_frame().map(|t| t.story.0)) else { continue };
                for (n, img) in images.iter().enumerate().rev() {
                    let token = tataletak_textimport::image_token(n);
                    let Some(pos) = s.active().and_then(|st| st.doc.story(tataletak_doc::StoryId(sid))?.text.find(&token)) else { continue };
                    // Atas baris penanda (≈ atas paragraf) untuk posisi vertikal relatif paragraf.
                    let para_top = s
                        .active()
                        .and_then(|st| {
                            let cs = s.cache.get(&st.doc, tataletak_doc::StoryId(sid), None);
                            // Baris di ruang dalam bingkai = koordinat spread (bingkai tanpa transformasi).
                            cs.frames.iter().find_map(|ft| ft.lines.iter().find(|l| l.range.start <= pos && pos <= l.range.end).map(|l| l.baseline - l.ascent))
                        })
                        .unwrap_or(rect[1]);
                    if std::env::var_os("PUBSTAT_DEBUG_HF").is_some() { eprintln!("hf {header} img{n} para_top={para_top} rect={rect:?} float={:?}", img.float); }
                    let _ = run(s, "text.select", json!({ "story": sid, "anchor": pos, "focus": pos + token.len() }));
                    let _ = run(s, "text.delete", json!({}));
                    let path = dir.join(format!("hf-{ki}-{k}-{header}-{n}.{}", image_ext(&img.name)));
                    let (w, h) = (img.width.max(1.0), img.height.max(1.0));
                    match &img.float {
                        Some(f) => {
                            let m = [page.left, page.top, page.right, page.bottom];
                            let x = word_place(word_area(f.h_rel, true, px, pw, ph, m, (0.0, 0.0)), f.h_align, f.x, w);
                            let y = word_place(word_area(f.v_rel, false, px, pw, ph, m, (para_top, para_top + h)), f.v_align, f.y, h);
                            if let Ok(id) = create_object(s, img, &path, spread.clone(), x, y, w) {
                                if f.wrap == "behind" {
                                    let _ = run(s, "selection.set", json!({ "ids": [id] }));
                                    let _ = run(s, "object.arrange", json!({ "to": "back" }));
                                }
                                placed += 1;
                            }
                        }
                        None => {
                            if let Ok(id) = create_object(s, img, &path, spread.clone(), rect[0], rect[1], w.min(x1 - x0))
                                && run(s, "anchored.insert", json!({ "ids": [id], "story": sid, "pos": pos, "position": "inline" })).is_ok()
                            {
                                placed += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(placed)
}


/// Jarak atas baris ke baseline di penanda (leading − descent Word), untuk posisi Word yang
/// relatif terhadap paragraf.
fn anchor_ascent(s: &Session, sid: u64, cell: Option<(u64, usize, usize, usize)>, pos: usize) -> f64 {
    let fmt = s.active().and_then(|st| {
        let story = st.doc.story(tataletak_doc::StoryId(sid))?;
        Some(match cell {
            Some((t, r, c, _)) => story.tables.get(&t)?.cell(r, c)?.text.char_format_of(pos).clone(),
            None => story.char_format_of(pos).clone(),
        })
    });
    let size = fmt.as_ref().and_then(|f| f.over.size).unwrap_or(12.0);
    let leading = match fmt.as_ref().and_then(|f| f.over.leading.clone()) {
        Some(tataletak_doc::Leading::Points(l)) => l,
        _ => size * 1.15,
    };
    (leading - 0.212 * size).max(0.0)
}

/// Cari penanda gambar di teks sel tabel story `sid`, hapus, dan kembalikan
/// (id tabel, baris, kolom, posisi byte di teks sel).
fn take_cell_token(s: &mut Session, sid: u64, token: &str) -> Option<(u64, usize, usize, usize)> {
    let found = s.active().and_then(|st| {
        let story = st.doc.story(tataletak_doc::StoryId(sid))?;
        story.tables.iter().find_map(|(id, t)| {
            (0..t.nrows()).find_map(|r| (0..t.ncols()).find_map(|c| t.cell(r, c)?.text.text.find(token).map(|p| (*id, r, c, p))))
        })
    })?;
    let (table, row, col, pos) = found;
    let len = token.len();
    s.edit(|d, _| {
        if let Some(c) = d.story_mut(tataletak_doc::StoryId(sid)).and_then(|st| st.table_mut(table)).and_then(|t| t.cell_mut(row, col)) {
            c.text.delete(pos..pos + len);
        }
        Ok(json!(null))
    })
    .ok()?;
    Some(found)
}

/// Nama swatch untuk warna RGB (dibuat bila belum ada).
fn swatch_for(s: &mut Session, rgb: [u8; 3]) -> String {
    if rgb == [0, 0, 0] {
        return "[Black]".into();
    }
    if rgb == [255, 255, 255] {
        return "[Paper]".into();
    }
    let name = format!("R={} G={} B={}", rgb[0], rgb[1], rgb[2]);
    let exists = s.active().is_some_and(|st| st.doc.swatches.iter().any(|w| w.name == name));
    if !exists {
        let _ = run(s, "swatch.create", json!({ "name": name, "color": [rgb[0], rgb[1], rgb[2]] }));
    }
    name
}

/// Objek Word (gambar atau bentuk/kotak teks) di `spread` dengan sudut kiri-atas (x, y) dan
/// lebar `width`. Mengembalikan id objeknya.
fn create_object(s: &mut Session, img: &tataletak_textimport::WordImage, path: &Path, spread: Value, x: f64, y: f64, width: f64) -> Result<u64, String> {
    let id = create_object_plain(s, img, path, spread, x, y, width)?;
    // Rotate/Flip Word berporos di tengah objek; posisi Word mengacu ke kotak sebelum diputar.
    // Kotak teks yang dibalik tetap terbaca (Word tidak mencerminkan teksnya).
    let text_box = img.shape.as_ref().is_some_and(|sh| sh.text_docx.is_some());
    if !text_box {
        if img.flip_h {
            let _ = run(s, "transform.flip", json!({ "axis": "horizontal", "ids": [id] }));
        }
        if img.flip_v {
            let _ = run(s, "transform.flip", json!({ "axis": "vertical", "ids": [id] }));
        }
    }
    let rot = img.rotation.rem_euclid(360.0);
    if rot > 0.01 && rot < 359.99 {
        let _ = run(s, "transform.rotate", json!({ "angle": -img.rotation, "ids": [id] }));
    }
    Ok(id)
}

fn create_object_plain(s: &mut Session, img: &tataletak_textimport::WordImage, path: &Path, spread: Value, x: f64, y: f64, width: f64) -> Result<u64, String> {
    let Some(shape) = &img.shape else {
        std::fs::write(path, img.bytes.as_slice()).map_err(|e| e.to_string())?;
        let [l, t, r, b] = img.crop;
        if l + r > 0.001 || t + b > 0.001 {
            // Crop Word: gambar utuh ditaruh seukuran tanpa potongan (bergeser sebesar potongan
            // kiri/atas), lalu hanya bingkainya dikecilkan ke ukuran tampil Word.
            let k = width / img.width.max(1.0);
            let (w, h) = (img.width.max(1.0) * k, img.height.max(1.0) * k);
            let (fw, fh) = (w / (1.0 - l - r).max(0.05), h / (1.0 - t - b).max(0.05));
            let (fx, fy) = (x - l * fw, y - t * fh);
            let item = run(s, "file.place", json!({ "path": path.to_string_lossy(), "spread": spread, "x": fx, "y": fy, "width": fw, "embed": true }))?;
            let id = item.get("id").and_then(Value::as_u64).ok_or("gambar tidak dibuat")?;
            let _ = run(s, "transform.resize", json!({ "ids": [id], "from": [fx, fy, fx + fw, fy + fh], "to": [x, y, x + w, y + h], "content": false }));
            return Ok(id);
        }
        let item = run(s, "file.place", json!({ "path": path.to_string_lossy(), "spread": spread, "x": x, "y": y, "width": width, "embed": true }))?;
        return item.get("id").and_then(Value::as_u64).ok_or_else(|| "gambar tidak dibuat".to_string());
    };
    let (w, h) = (img.width.max(1.0), img.height.max(1.0));
    let content = if shape.text_docx.is_some() { "text" } else { "unassigned" };
    let item = run(s, "frame.create", json!({ "spread": spread, "rect": [x, y, x + w, y + h], "shape": if shape.ellipse { "ellipse" } else { "rectangle" }, "content": content, "label": if content == "text" { "pubstat:textbox" } else { "" } }))?;
    let id = item.get("id").and_then(Value::as_u64).ok_or("bentuk tidak dibuat")?;
    if let Some(path) = &shape.path {
        s.edit(|d, _| {
            if let Some(it) = d.item_mut(tataletak_doc::ItemId(id)) {
                it.path = path.transformed(tataletak_doc::geom::Affine::translate((x, y)));
                it.shape = if path.subpaths.iter().all(|p| !p.closed) { tataletak_doc::Shape::GraphicLine } else { tataletak_doc::Shape::Polygon };
            }
            Ok(json!(null))
        }).map_err(|e| e.to_string())?;
    }
    let fill = match shape.fill {
        Some(c) => swatch_for(s, c),
        None => "[None]".into(),
    };
    let _ = run(s, "object.fill", json!({ "ids": [id], "swatch": fill }));
    let gradient = shape.gradient.clone().or_else(|| {
        let rgb = shape.fill.filter(|_| shape.fill_opacity < 0.999)?;
        let color = tataletak_color::Color::rgb(f32::from(rgb[0]) / 255.0, f32::from(rgb[1]) / 255.0, f32::from(rgb[2]) / 255.0);
        let stops = [0.0, 1.0].into_iter().map(|offset| tataletak_color::GradientStop { opacity: shape.fill_opacity, ..tataletak_color::GradientStop::new(offset, color) }).collect();
        Some((tataletak_color::Gradient { kind: tataletak_color::GradientKind::Linear, stops }, 0.0))
    });
    if let Some((gradient, angle)) = gradient {
        s.edit(|d, _| {
            let name = format!("Word gradient {}", id);
            d.swatches.push(tataletak_color::Swatch { name: name.clone(), value: tataletak_color::SwatchValue::Gradient { gradient: gradient.clone() }, locked: false, named: false, hidden: false });
            if let Some(it) = d.item_mut(tataletak_doc::ItemId(id)) {
                it.fill.swatch = name;
                it.fill.gradient_angle = Some(angle);
            }
            Ok(json!(null))
        }).map_err(|e| e.to_string())?;
    }
    if shape.corner > 0.0 {
        let _ = run(s, "object.cornerOptions", json!({ "ids": [id], "shape": "rounded", "size": w.min(h) * shape.corner.min(0.5) }));
    }
    match shape.stroke {
        Some(c) if shape.stroke_width > 0.0 => {
            let sw = swatch_for(s, c);
            let _ = run(s, "object.stroke", json!({ "ids": [id], "swatch": sw, "weight": shape.stroke_width }));
        }
        _ => {
            let _ = run(s, "object.stroke", json!({ "ids": [id], "swatch": "[None]" }));
        }
    }
    if let Some(bytes) = &shape.text_docx {
        let doc_path = path.with_extension("docx");
        std::fs::write(&doc_path, bytes).map_err(|e| e.to_string())?;
        let _ = run(s, "file.place", json!({ "path": doc_path.to_string_lossy(), "frame": id, "imageTokens": false, "link": false }));
        // Margin dalam dan perataan vertikal kotak teks Word; teks yang tidak muat tersembunyi
        // seperti di Word, kecuali kotaknya diatur membesar mengikuti teks.
        let [l, t, r, b] = shape.inset;
        let mut opts = json!({ "ids": [id], "inset": [t, l, b, r], "verticalJustification": shape.v_anchor });
        if shape.auto_fit {
            opts["autoSize"] = json!("heightOnly");
        } else {
            // Word memotong teks yang tidak muat di kotak teks, tetapi tidak memecah satu kata per
            // huruf (nomor halaman "10" di kotak sempit tetap utuh). Kotak berisi satu kata
            // dibiarkan melebar mengikuti katanya, ukuran Word sebagai ukuran minimum.
            let story = s.active().and_then(|st| st.doc.item(tataletak_doc::ItemId(id))?.text_frame().map(|t| t.story)).and_then(|sid| {
                let st = s.active()?;
                let story = st.doc.story(sid)?;
                let align = story.paras.first().map(|pf| st.doc.styles.resolve_para(pf).0.align);
                Some((story.text.trim().contains(char::is_whitespace), align))
            });
            if let Some((false, _)) = story {
                // Kata tunggal (mis. nomor halaman yang angkanya berbeda per halaman) tidak
                // dipecah; seperti Word ia meluber ke arah perataannya.
                let _ = s.edit(|d, _| {
                    let sid = d.item(tataletak_doc::ItemId(id)).and_then(|it| it.text_frame().map(|t| t.story));
                    if let Some(st) = sid.and_then(|sid| d.story_mut(sid)) {
                        let n = st.text.len();
                        st.format_chars(0..n, |f| f.over.no_break = Some(true));
                    }
                    Ok(json!(null))
                });
            }
        }
        let _ = run(s, "object.textFrameOptions", opts);
    }
    Ok(id)
}

/// Parameter `anchored.insert` untuk gambar mengambang: posisi khusus relatif terhadap halaman,
/// margin, atau paragrafnya, dengan offset atau perataan dari Word.
fn float_params(id: u64, sid: u64, pos: usize, f: &tataletak_textimport::WordFloat, page: &tataletak_textimport::WordPage, size: (f64, f64)) -> Value {
    // Area margin kiri/kanan/atas/bawah Word tidak ada di penambat mesin: diubah ke posisi
    // pasti dari tepi halaman.
    let m = [page.left, page.top, page.right, page.bottom];
    let h_margin = matches!(f.h_rel, "leftMargin" | "rightMargin");
    let v_margin = matches!(f.v_rel, "topMargin" | "bottomMargin");
    if h_margin || v_margin {
        let mut v = float_params_plain(id, sid, pos, f);
        if h_margin {
            let a = word_area(f.h_rel, true, 0.0, page.width, page.height, m, (0.0, 0.0));
            v["xRelative"] = json!("pageEdge");
            v["xOffset"] = json!(word_place(a, f.h_align, f.x, size.0));
        }
        if v_margin {
            let a = word_area(f.v_rel, false, 0.0, page.width, page.height, m, (0.0, 0.0));
            v["yRelative"] = json!("pageEdge");
            v["yOffset"] = json!(word_place(a, f.v_align, f.y, size.1));
        }
        // Posisi pasti: titik acuan kiri-atas.
        if h_margin && v_margin {
            v["refPoint"] = json!(0);
            v["objectPoint"] = json!(0);
        }
        return v;
    }
    float_params_plain(id, sid, pos, f)
}

fn float_params_plain(id: u64, sid: u64, pos: usize, f: &tataletak_textimport::WordFloat) -> Value {
    let rel = |r: &str, vertical: bool| match r {
        "page" => "pageEdge",
        "margin" => "pageMargin",
        "column" => "columnEdge",
        _ if vertical => "anchor",
        _ => "textFrame",
    };
    // Titik acuan 0..8 (baris × 3 + kolom): awal, tengah, akhir.
    let idx = |a: Option<&str>| match a {
        Some("center") => 1,
        Some("end") | Some("outside") => 2,
        _ => 0,
    };
    let (col, row) = (idx(f.h_align), idx(f.v_align));
    let point = row * 3 + col;
    json!({
        "ids": [id], "story": sid, "pos": pos, "position": "custom",
        "xRelative": rel(f.h_rel, false), "yRelative": rel(f.v_rel, true),
        "xOffset": if f.h_align.is_some() { 0.0 } else { f.x },
        "yOffset": if f.v_align.is_some() { 0.0 } else { f.y },
        "refPoint": point, "objectPoint": point, "keepWithinColumn": false,
    })
}

/// Spread dan titik kiri-atas (koordinat spread) untuk gambar Word di belakang teks: halaman
/// tempat penandanya jatuh setelah teks mengalir, lalu posisi Word relatif halaman/margin
/// (atau baris penanda untuk posisi vertikal relatif paragraf).
fn behind_place(s: &Session, sid: u64, token: &str, img: &tataletak_textimport::WordImage, f: &tataletak_textimport::WordFloat) -> Option<(usize, f64, f64, usize)> {
    let st = s.active()?;
    let doc = &st.doc;
    let story = doc.story(tataletak_doc::StoryId(sid))?;
    let pos = story.text.find(token)?;
    let cs = s.cache.get(doc, tataletak_doc::StoryId(sid), None);
    let (frame, line_top) = cs.frames.iter().find_map(|ft| {
        let l = ft.lines.iter().find(|l| l.range.start <= pos && pos <= l.range.end)?;
        Some((ft.frame, l.baseline - l.ascent))
    })?;
    let loc = doc.find(frame)?;
    let tataletak_doc::SpreadRef::Doc(si) = loc.spread else { return None };
    let fb = doc.item(frame)?.bounds();
    let spread = doc.spreads.get(si)?;
    let cx = (fb.x0 + fb.x1) / 2.0;
    let k = spread.pages.iter().position(|p| cx >= p.x && cx < p.x + p.width).unwrap_or(0);
    let pg = spread.pages.get(k)?;
    // Halaman kiri di spread berhadapan: margin luar di kiri.
    let left_page = spread.pages.len() > 1 && k == 0;
    let (ml, mr) = if left_page { (pg.margins.outside, pg.margins.inside) } else { (pg.margins.inside, pg.margins.outside) };
    let (w, h) = (img.width.max(1.0), img.height.max(1.0));
    let m = [ml, pg.margins.top, mr, pg.margins.bottom];
    let x = word_place(word_area(f.h_rel, true, pg.x, pg.width, pg.height, m, (0.0, 0.0)), f.h_align, f.x, w);
    let y = word_place(word_area(f.v_rel, false, pg.x, pg.width, pg.height, m, (line_top, line_top + h)), f.v_align, f.y, h);
    Some((si, x, y, pos))
}

/// Halaman tempat bagian Word yang dimulai di paragraf `pi` berlaku. Seperti Word, header,
/// footer, dan penomoran sebuah halaman mengikuti bagian yang aktif di awal halaman itu: bagian
/// (bersambung) yang dimulai di tengah halaman baru berlaku di halaman berikutnya.
fn section_page(s: &Session, story: u64, pi: usize) -> Option<usize> {
    let sid = tataletak_doc::StoryId(story);
    let off = s.active().and_then(|st| {
        let text = &st.doc.story(sid)?.text;
        if pi == 0 { Some(0) } else { text.match_indices('\n').nth(pi - 1).map(|(i, _)| i + 1) }
    })?;
    let page = crate::proof::page_index(s, sid, off)?;
    if off == 0 {
        return Some(page);
    }
    // Paragraf sebelumnya (juga paragraf kosong, yang di Word tetap mengisi baris) di halaman
    // yang sama: bagian dimulai di tengah halaman.
    match crate::proof::page_index(s, sid, off - 1) {
        Some(prev) if prev == page => Some(page + 1),
        _ => Some(page),
    }
}

/// Daerah acuan posisi objek mengambang Word di sebuah halaman (`px` = tepi kiri halaman di
/// spread). Horizontal: halaman, margin kiri/kanan (area di luar teks), atau kolom teks.
/// Vertikal: halaman, margin atas/bawah, area teks, atau paragrafnya (`para`).
fn word_area(rel: &str, horizontal: bool, px: f64, pw: f64, ph: f64, m: [f64; 4], para: (f64, f64)) -> (f64, f64) {
    let [l, t, r, b] = m;
    if horizontal {
        match rel {
            "page" => (px, px + pw),
            "leftMargin" => (px, px + l),
            "rightMargin" => (px + pw - r, px + pw),
            _ => (px + l, px + pw - r),
        }
    } else {
        match rel {
            "page" => (0.0, ph),
            "topMargin" => (0.0, t),
            "bottomMargin" => (ph - b, ph),
            "margin" => (t, ph - b),
            _ => para,
        }
    }
}

/// Posisi objek berukuran `size` di daerah `area`: perataan Word (awal/tengah/akhir) atau offset.
fn word_place(area: (f64, f64), align: Option<&str>, offset: f64, size: f64) -> f64 {
    match align {
        Some("center") => (area.0 + area.1 - size) / 2.0,
        Some("end") | Some("outside") => area.1 - size,
        Some(_) => area.0,
        None => area.0 + offset,
    }
}
