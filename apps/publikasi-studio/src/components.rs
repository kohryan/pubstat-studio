//! Tabel dan gambar sebagai komponen terpisah dari bingkai naskah (seperti di InDesign):
//! - Tabel: bingkai teks sendiri (tinggi mengikuti isi) berisi nomor & judul, tabel, catatan, dan
//!   sumber.
//! - Gambar: bingkai gambar + bingkai keterangan, dikelompokkan agar dipindah bersama.
//! Keduanya diberi lilit teks atas-bawah sehingga naskah di bingkai lain menyingkir, dan bisa
//! diseret, diubah lebarnya, atau dihapus seperti objek biasa.

use serde_json::{Value, json};
use tataletak_doc::{Page, PageSide, SpreadRef};
use tataletak_engine::Session;
use tataletak_geom::Point;

use crate::app::Studio;
use crate::captions::{self, Figure, Kind};

pub const TABLE_TAG: &str = "ps-komponen:tabel";
pub const FIGURE_TAG: &str = "ps-komponen:gambar";

fn run(s: &mut Session, id: &str, p: Value) -> Result<Value, String> {
    s.execute(id, &p).map_err(|e| format!("{id}: {e}"))
}

/// Tempat komponen baru: halaman dan posisi y (koordinat spread).
pub struct Spot {
    pub spread: usize,
    pub page: Page,
    pub y: f64,
}

impl Spot {
    /// Batas kiri/kanan area isi halaman (koordinat spread).
    pub fn body_x(&self) -> (f64, f64) {
        let m = &self.page.margins;
        let (l, r) = if self.page.side == PageSide::Left { (m.outside, m.inside) } else { (m.inside, m.outside) };
        (self.page.x + l, self.page.x + self.page.width - r)
    }
}

fn page_containing(doc: &tataletak_doc::Document, spread: usize, x: f64) -> Option<Page> {
    let sp = doc.spreads.get(spread)?;
    sp.pages.iter().find(|p| x >= p.x && x < p.x + p.width).or(sp.pages.first()).cloned()
}

/// Posisi titik sisip teks (bila ada) atau bagian atas area isi halaman yang tampil.
pub fn spot(app: &mut Studio) -> Option<Spot> {
    if let Some(sp) = caret_spot(&app.session) {
        return Some(sp);
    }
    let abs = crate::bps::page_in_view(app)?;
    let st = app.session.active()?;
    let mut n = 0;
    for (si, sp) in st.doc.spreads.iter().enumerate() {
        for p in &sp.pages {
            if n == abs {
                return Some(Spot { spread: si, page: p.clone(), y: p.margins.top });
            }
            n += 1;
        }
    }
    None
}

fn caret_spot(s: &Session) -> Option<Spot> {
    let st = s.active()?;
    let ts = st.selection.text.filter(|t| t.cell.is_none())?;
    let doc = &st.doc;
    let cs = s.cache.get(doc, ts.story, None);
    let (fi, x, bl, _, desc) = tataletak_compose::caret(&cs, ts.focus)?;
    let ft = cs.frames.get(fi)?;
    let loc = doc.find(ft.frame)?;
    let it = doc.item(ft.frame)?;
    let SpreadRef::Doc(si) = loc.spread else { return None };
    let p = doc.parent_xf(&loc) * doc.text_xf(it) * Point::new(x, bl + desc);
    let page = page_containing(doc, si, p.x)?;
    let y = p.y.clamp(page.margins.top, page.height - page.margins.bottom - 40.0);
    Some(Spot { spread: si, page, y: y + 4.0 })
}

/// Bingkai teks komponen: selebar area isi, tinggi otomatis, lilit teks atas-bawah.
fn component_frame(s: &mut Session, sp: &Spot, x0: f64, x1: f64, name: &str) -> Result<Value, String> {
    let r = run(s, "frame.create", json!({ "spread": sp.spread, "rect": [x0, sp.y, x1, sp.y + 60.0], "content": "text" }))?;
    let id = r.get("id").cloned().ok_or("Bingkai gagal dibuat.")?;
    let _ = run(s, "object.textFrameOptions", json!({ "ids": [id.clone()], "autoSize": "heightOnly", "autoSizeReference": "topCenter", "inset": 0, "ignoreWrap": true }));
    let _ = run(s, "object.rename", json!({ "ids": [id.clone()], "name": name }));
    Ok(id)
}

fn wrap(s: &mut Session, ids: &[Value]) {
    let _ = run(s, "object.textWrap", json!({ "ids": ids, "mode": "jumpObject", "offset": [4, 0, 10, 0] }));
}

/// Tabel BPS sebagai komponen terpisah di posisi kursor / halaman yang tampil.
pub fn insert_table(app: &mut Studio, spec: &crate::bpstable::Spec) {
    let r = (|| -> Result<String, String> {
        let sp = spot(app).ok_or("Tampilkan halaman tujuan di kanvas terlebih dahulu.")?;
        insert_table_at(&mut app.session, &sp, spec)
    })();
    app.status = Some(match r {
        Ok(m) => (true, m),
        Err(e) => (false, e),
    });
}

pub fn insert_table_at(s: &mut Session, sp: &Spot, spec: &crate::bpstable::Spec) -> Result<String, String> {
    let (x0, x1) = sp.body_x();
    let id = component_frame(s, sp, x0, x1, TABLE_TAG)?;
    run(s, "text.placeCaret", json!({ "frame": id, "point": [x0 + 2.0, sp.y + 2.0] }))?;
    let m = crate::bpstable::insert_at_caret(s, spec)?;
    // Paragraf kosong terakhir tidak perlu.
    trim_trailing_newline(s, &id);
    wrap(s, std::slice::from_ref(&id));
    let mut it = m.split_whitespace();
    let word = it.next().unwrap_or("Tabel").to_string();
    let number = format!("{word} {}", it.next().unwrap_or(""));
    let pages = flow_to_next_pages(s, &id, sp, &number);
    let _ = run(s, "selection.set", json!({ "ids": [id] }));
    let more = if pages > 0 { format!(" Tabel panjang dilanjutkan ke {pages} halaman berikutnya (judul kolom diulang).") } else { String::new() };
    Ok(format!("{m}{more} Seret bingkainya untuk memindah; naskah di sekitarnya menyingkir."))
}

/// Tabel yang lebih tinggi dari sisa halaman: potong bingkai di margin bawah dan sambungkan ke
/// bingkai baru di halaman berikutnya (seperti InDesign; baris judul tabel berulang otomatis).
/// Mengembalikan jumlah halaman lanjutan.
fn flow_to_next_pages(s: &mut Session, first: &Value, sp: &Spot, number: &str) -> usize {
    let mut frame = first.clone();
    let mut page_abs = {
        let Some(st) = s.active() else { return 0 };
        st.doc.first_page_of_spread(sp.spread) + st.doc.spreads[sp.spread].pages.iter().position(|p| p.id == sp.page.id).unwrap_or(0)
    };
    let mut added = 0;
    for _ in 0..12 {
        let Some(st) = s.active() else { break };
        let Some(page) = page_by_abs(&st.doc, page_abs) else { break };
        let bottom_limit = page.1.height - page.1.margins.bottom;
        let Some(bottom) = frame_bottom(s, &frame) else { break };
        if bottom <= bottom_limit + 0.5 {
            break;
        }
        let Some(b) = s.active().and_then(|st| st.doc.item(tataletak_doc::ItemId(frame.as_u64()?)).map(|it| it.bounds())) else { break };
        // Tinggi tetap sampai margin bawah halaman ini.
        let _ = run(s, "object.textFrameOptions", json!({ "ids": [frame.clone()], "autoSize": "off" }));
        let _ = run(s, "selection.set", json!({ "ids": [frame.clone()] }));
        let _ = run(s, "transform.resize", json!({ "from": [b.x0, b.y0, b.x1, b.y1], "to": [b.x0, b.y0, b.x1, bottom_limit] }));
        // Halaman berikutnya.
        let Some(st) = s.active() else { break };
        let Some((si, next)) = page_by_abs(&st.doc, page_abs + 1) else { break };
        let mut nsp = Spot { spread: si, page: next.clone(), y: next.margins.top };
        let (x0, x1) = nsp.body_x();
        // "Lanjutan Tabel 1.1" di atas lanjutan tabel (pedoman 4.4.2 butir 2k), tanpa judul.
        if let Ok(lr) = run(s, "frame.create", json!({ "spread": si, "rect": [x0, nsp.y, x1, nsp.y + 16.0], "content": "text" }))
            && let Some(lid) = lr.get("id").cloned()
        {
            let _ = run(s, "text.placeCaret", json!({ "frame": lid.clone(), "point": [x0 + 2.0, nsp.y + 2.0] }));
            let _ = run(s, "style.paragraph.apply", json!({ "name": crate::captions::TABLE_NUMBER }));
            let _ = run(s, "text.insert", json!({ "text": format!("Lanjutan {number}"), "raw": true }));
            let _ = run(s, "type.para", json!({ "attrs": { "align": "left", "spaceBefore": 0 } }));
            let _ = run(s, "object.textFrameOptions", json!({ "ids": [lid.clone()], "inset": 0, "ignoreWrap": true }));
            let _ = run(s, "object.rename", json!({ "ids": [lid.clone()], "name": TABLE_TAG }));
            wrap(s, std::slice::from_ref(&lid));
            nsp.y += 20.0;
        }
        let Ok(r) = run(s, "text.thread", json!({ "from": frame.clone(), "rect": [x0, nsp.y, x1, nsp.y + 60.0], "spread": si })) else { break };
        let Some(id) = r.get("id").or_else(|| r.get("to")).cloned() else { break };
        let _ = run(s, "object.textFrameOptions", json!({ "ids": [id.clone()], "autoSize": "heightOnly", "autoSizeReference": "topCenter", "inset": 0, "ignoreWrap": true }));
        let _ = run(s, "object.rename", json!({ "ids": [id.clone()], "name": TABLE_TAG }));
        wrap(s, std::slice::from_ref(&id));
        frame = id;
        page_abs += 1;
        added += 1;
    }
    added
}

fn page_by_abs(doc: &tataletak_doc::Document, abs: usize) -> Option<(usize, Page)> {
    let mut n = 0;
    for (si, sp) in doc.spreads.iter().enumerate() {
        for p in &sp.pages {
            if n == abs {
                return Some((si, p.clone()));
            }
            n += 1;
        }
    }
    None
}

fn trim_trailing_newline(s: &mut Session, frame: &Value) {
    let Some((story, len)) = s.active().and_then(|st| {
        let it = st.doc.item(tataletak_doc::ItemId(frame.as_u64()?))?;
        let sid = it.text_frame()?.story;
        let t = &st.doc.stories.get(&sid)?.text;
        t.ends_with('\n').then_some((sid.0, t.len()))
    }) else {
        return;
    };
    let _ = run(s, "text.select", json!({ "story": story, "anchor": len - 1, "focus": len }));
    let _ = run(s, "edit.clear", json!({}));
}

/// Gambar konten sebagai komponen: bingkai gambar + keterangan (nomor, judul, catatan, sumber).
pub fn insert_figure(app: &mut Studio, path: &str, fig: &Figure) {
    insert_figure_kind(app, path, fig, Kind::Figure);
}

/// Gambar konten atau lampiran gambar (`Kind::Appendix`: judul di atas, tanpa sumber).
pub fn insert_figure_kind(app: &mut Studio, path: &str, fig: &Figure, kind: Kind) {
    let r = (|| -> Result<String, String> {
        let sp = spot(app).ok_or("Tampilkan halaman tujuan di kanvas terlebih dahulu.")?;
        insert_figure_as(&mut app.session, &sp, path, fig, kind)
    })();
    app.status = Some(match r {
        Ok(m) => (true, m),
        Err(e) => (false, e),
    });
}

pub fn insert_figure_at(s: &mut Session, sp: &Spot, path: &str, fig: &Figure) -> Result<String, String> {
    insert_figure_as(s, sp, path, fig, Kind::Figure)
}

pub fn insert_figure_as(s: &mut Session, sp: &Spot, path: &str, fig: &Figure, kind: Kind) -> Result<String, String> {
    let mut cfg = captions::load(s);
    captions::ensure_styles(s, &cfg);
    let appendix = kind == Kind::Appendix;
    if appendix {
        // Lampiran: judul selalu di atas (pedoman 4.5.4) dan tanpa sumber; nomor urut 1, 2, ….
        cfg.figure_title_below = false;
        cfg.figure_source = false;
        cfg.two_level = false;
    }
    let (x0, x1) = sp.body_x();
    let body_w = x1 - x0;
    let source = if cfg.figure_source { Some(if fig.source.trim().is_empty() { cfg.default_source.clone() } else { fig.source.clone() }) } else { None };
    let mut ids: Vec<Value> = Vec::new();
    let mut y = sp.y;

    // Judul di atas gambar (bila dipilih): bingkai judul dulu.
    let mut number = String::new();
    if !cfg.figure_title_below {
        let tsp = Spot { spread: sp.spread, page: sp.page.clone(), y };
        let id = component_frame(s, &tsp, x0, x1, FIGURE_TAG)?;
        run(s, "text.placeCaret", json!({ "frame": id, "point": [x0 + 2.0, y + 2.0] }))?;
        number = captions::next_number(s, kind, cfg.two_level);
        captions::write_caption(s, kind, &cfg, &number, &fig.title)?;
        trim_trailing_newline(s, &id);
        y = frame_bottom(s, &id).unwrap_or(y + 30.0) + 4.0;
        ids.push(id);
    }

    // Gambar: selebar ±85% area isi, di tengah.
    let w = body_w * 0.85;
    let r = run(s, "file.place", json!({ "path": path, "spread": sp.spread, "x": x0 + (body_w - w) / 2.0, "y": y, "width": w }))?;
    let img = r.get("id").cloned().ok_or("Gambar gagal ditempatkan.")?;
    let _ = run(s, "object.rename", json!({ "ids": [img.clone()], "name": FIGURE_TAG }));
    y = frame_bottom(s, &img).unwrap_or(y + w * 0.6) + 4.0;
    ids.push(img);

    // Di bawah gambar: catatan, sumber, lalu nomor & judul (4.4.3 butir 10). Lampiran gambar
    // hanya memuat catatan bila ada.
    let below_needed = !appendix || !fig.note.trim().is_empty();
    if below_needed {
        let below = Spot { spread: sp.spread, page: sp.page.clone(), y };
        let id = component_frame(s, &below, x0, x1, FIGURE_TAG)?;
        run(s, "text.placeCaret", json!({ "frame": id, "point": [x0 + 2.0, y + 2.0] }))?;
        if cfg.figure_title_below {
            captions::write_note_source(s, &fig.note, source.as_deref(), true)?;
            number = captions::next_number(s, kind, cfg.two_level);
            captions::write_caption(s, kind, &cfg, &number, &fig.title)?;
        } else {
            captions::write_note_source(s, &fig.note, source.as_deref(), true)?;
        }
        trim_trailing_newline(s, &id);
        ids.push(id);
    }

    wrap(s, &ids);
    let g = run(s, "object.group", json!({ "ids": ids }))?;
    if let Some(gid) = g.get("id").cloned() {
        let _ = run(s, "object.rename", json!({ "ids": [gid.clone()], "name": FIGURE_TAG }));
        let _ = run(s, "selection.set", json!({ "ids": [gid] }));
    }
    Ok(format!("{} {number} disisipkan sebagai komponen: seret untuk memindah, klik ganda untuk mengedit judul.", kind.word()))
}

fn frame_bottom(s: &Session, id: &Value) -> Option<f64> {
    let st = s.active()?;
    let it = st.doc.item(tataletak_doc::ItemId(id.as_u64()?))?;
    let loc = st.doc.find(it.id)?;
    let b = it.bounds();
    let a = st.doc.parent_xf(&loc);
    Some((a * Point::new(b.x0, b.y1)).y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> (Session, Spot) {
        let mut s = Session::new();
        s.execute("file.new", &json!({ "width": 500, "height": 700, "pages": 1, "margins": { "top": 50, "bottom": 50, "inside": 40, "outside": 40 } })).unwrap();
        let r = s.execute("frame.create", &json!({ "spread": 0, "rect": [40, 50, 460, 650], "content": "text" })).unwrap();
        s.execute("text.placeCaret", &json!({ "frame": r["id"], "point": [45, 55] })).unwrap();
        s.execute("text.insert", &json!({ "text": "Naskah bab.\n".repeat(20), "raw": true })).unwrap();
        s.execute("edit.deselectAll", &json!({})).unwrap();
        let page = s.active().unwrap().doc.spreads[0].pages[0].clone();
        (s, Spot { spread: 0, page, y: 120.0 })
    }

    #[test]
    fn table_component_is_its_own_movable_frame_with_wrap() {
        let (mut s, sp) = session();
        insert_table_at(&mut s, &sp, &crate::bpstable::Spec::default()).unwrap();
        let doc = &s.active().unwrap().doc;
        let comp = doc.spreads[0].items.iter().find(|it| it.name == TABLE_TAG).expect("komponen tabel");
        assert_eq!(comp.wrap.mode, tataletak_doc::WrapMode::JumpObject);
        let story = &doc.stories[&comp.text_frame().unwrap().story];
        assert!(story.text.starts_with("Tabel 1\t"), "{:?}", story.text);
        assert!(story.text.contains("Sumber: "));
        // Bisa dipindah sebagai satu objek.
        s.execute("selection.set", &json!({ "ids": [comp.id.0] })).unwrap();
        s.execute("transform.move", &json!({ "dx": 0, "dy": 100 })).unwrap();
    }

    #[test]
    fn figure_component_is_a_group_of_image_and_caption() {
        let (mut s, sp) = session();
        let dir = std::env::temp_dir().join("ps-comp");
        std::fs::create_dir_all(&dir).unwrap();
        let png = tataletak_images::png_from_rgba(300, 150, vec![90u8; 300 * 150 * 4]).unwrap();
        let path = dir.join("g.png");
        std::fs::write(&path, png).unwrap();
        let m = insert_figure_at(&mut s, &sp, &path.to_string_lossy(), &Figure::default()).unwrap();
        eprintln!("{m}");
        let doc = &s.active().unwrap().doc;
        let g = doc.spreads[0].items.iter().find(|it| it.name == FIGURE_TAG && it.shape == tataletak_doc::Shape::Group).expect("grup gambar");
        let mut texts = Vec::new();
        g.walk(&mut |i| {
            if let Some(tf) = i.text_frame() {
                texts.push(doc.stories[&tf.story].text.clone());
            }
        });
        let all = texts.join("|");
        assert!(all.contains("Sumber: ") && all.contains("Gambar 1\t"), "{all:?}");
        assert!(all.find("Sumber").unwrap() < all.find("Gambar 1").unwrap());
    }
}
