//! Desain grafis: pustaka motif vektor untuk header, footer, halaman kosong, dan elemen grafis.
//!
//! Motif dibangkitkan sebagai SVG dari palet tiga warna (utama, aksen, pendamping), lalu ditempel
//! lewat `edit.pasteSvg` sehingga menjadi objek vektor biasa di dokumen: bisa dipilih, diubah
//! warnanya di panel Warna, dipindah, atau dihapus. Tanpa berkas dari luar, tanpa internet.
//! Header/footer dipasang di halaman induk (A isi, B pendahuluan), halaman kosong mendapat halaman
//! induk C sendiri.

use egui::Color32;
use serde_json::{Value, json};
use tataletak_engine::Session;

use crate::app::Studio;

/// Nama objek hasil desain, agar bisa diganti atau dihapus tanpa menyentuh objek lain.
const TAG: &str = "ps-desain:";
const ELEMENT_TAG: &str = "ps-elemen";
const BLANK_PREFIX: &str = "C";
const BLANK_NAME: &str = "Halaman Kosong";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub name: &'static str,
    pub primary: Color32,
    pub accent: Color32,
    pub soft: Color32,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const PALETTES: [Palette; 7] = [
    Palette { name: "BPS", primary: hex(0x0f4c9a), accent: hex(0xf28c28), soft: hex(0x7db343) },
    Palette { name: "Samudra", primary: hex(0x0e4d64), accent: hex(0x19a7ce), soft: hex(0xafd3e2) },
    Palette { name: "Hutan", primary: hex(0x1b5e20), accent: hex(0x8bc34a), soft: hex(0xdcedc8) },
    Palette { name: "Senja", primary: hex(0x5a189a), accent: hex(0xf25c54), soft: hex(0xf7b267) },
    Palette { name: "Terakota", primary: hex(0x8c3b2e), accent: hex(0xe07a5f), soft: hex(0xf2cc8f) },
    Palette { name: "Toska", primary: hex(0x00695c), accent: hex(0xffb300), soft: hex(0xb2dfdb) },
    Palette { name: "Monokrom", primary: hex(0x263238), accent: hex(0x607d8b), soft: hex(0xcfd8dc) },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Motif {
    Gelombang,
    PitaMiring,
    Segitiga,
    Titik,
    GarisAksen,
    Lengkung,
    Chevron,
    BarData,
    Organik,
}

impl Motif {
    pub const ALL: [Motif; 9] =
        [Motif::Gelombang, Motif::PitaMiring, Motif::Segitiga, Motif::Titik, Motif::GarisAksen, Motif::Lengkung, Motif::Chevron, Motif::BarData, Motif::Organik];

    pub fn label(self) -> &'static str {
        match self {
            Motif::Gelombang => "Gelombang",
            Motif::PitaMiring => "Pita miring",
            Motif::Segitiga => "Segitiga",
            Motif::Titik => "Titik halftone",
            Motif::GarisAksen => "Garis aksen",
            Motif::Lengkung => "Lengkung sudut",
            Motif::Chevron => "Chevron",
            Motif::BarData => "Bar statistik",
            Motif::Organik => "Organik",
        }
    }
}

/// Pengaturan desain yang sedang dipilih di panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    pub motif: Motif,
    pub palette: Palette,
    pub header: bool,
    pub footer: bool,
    /// Halaman induk A (isi), B (pendahuluan), dan halaman kosong.
    pub isi: bool,
    pub pendahuluan: bool,
    pub kosong: bool,
    /// Tinggi pita sebagai bagian dari margin atas/bawah.
    pub height: f32,
    /// Keburaman 0..1.
    pub opacity: f32,
}

impl Default for Design {
    fn default() -> Self {
        Self { motif: Motif::Gelombang, palette: PALETTES[0], header: true, footer: true, isi: true, pendahuluan: true, kosong: false, height: 0.6, opacity: 1.0 }
    }
}

/// Penulis SVG kecil yang mencatat kotak batas geometrinya dan bisa mencerminkan bidang.
struct Svg {
    body: String,
    w: f64,
    h: f64,
    mirror_x: bool,
    mirror_y: bool,
    bbox: Option<[f64; 4]>,
    opacity: f32,
}

fn rgb(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

impl Svg {
    fn new(w: f64, h: f64, mirror_x: bool, mirror_y: bool, opacity: f32) -> Self {
        Self { body: String::new(), w, h, mirror_x, mirror_y, bbox: None, opacity }
    }

    fn map(&mut self, x: f64, y: f64) -> (f64, f64) {
        let x = x.clamp(0.0, self.w);
        let y = y.clamp(0.0, self.h);
        let p = (if self.mirror_x { self.w - x } else { x }, if self.mirror_y { self.h - y } else { y });
        let b = self.bbox.get_or_insert([p.0, p.1, p.0, p.1]);
        b[0] = b[0].min(p.0);
        b[1] = b[1].min(p.1);
        b[2] = b[2].max(p.0);
        b[3] = b[3].max(p.1);
        p
    }

    fn poly(&mut self, pts: &[(f64, f64)], color: Color32, opacity: f32) {
        if pts.len() < 3 {
            return;
        }
        let mut d = String::new();
        for (i, (x, y)) in pts.iter().enumerate() {
            let (x, y) = self.map(*x, *y);
            d.push_str(&format!("{}{x:.2},{y:.2} ", if i == 0 { 'M' } else { 'L' }));
        }
        d.push('Z');
        let o = (opacity * self.opacity).clamp(0.0, 1.0);
        self.body.push_str(&format!(r#"<path d="{d}" fill="{}" fill-opacity="{o:.3}"/>"#, rgb(color)));
    }

    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: Color32, opacity: f32) {
        self.poly(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], color, opacity);
    }

    fn circle(&mut self, cx: f64, cy: f64, r: f64, color: Color32, opacity: f32) {
        let n = 20;
        let pts: Vec<(f64, f64)> = (0..n).map(|i| {
            let a = i as f64 / n as f64 * std::f64::consts::TAU;
            (cx + r * a.cos(), cy + r * a.sin())
        }).collect();
        self.poly(&pts, color, opacity);
    }

    fn finish(self) -> (String, [f64; 4]) {
        let (w, h) = (self.w, self.h);
        (
            format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.2} {h:.2}" width="{w:.2}pt" height="{h:.2}pt">{}</svg>"#, self.body),
            self.bbox.unwrap_or([0.0, 0.0, w, h]),
        )
    }
}

/// Bilangan acak yang selalu sama untuk motif yang sama.
struct Rng(u64);
impl Rng {
    fn f(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Gambar motif pada pita `w × h`. Sisi bawah pita = tepi halaman, sisi kanan = sisi luar.
fn band(svg: &mut Svg, motif: Motif, p: &Palette) {
    let (w, h) = (svg.w, svg.h);
    let mut rng = Rng(0x5eed + motif as u64);
    match motif {
        Motif::Gelombang => {
            for (base, amp, phase, freq, color, o) in [(0.18, 0.13, 0.4, 1.3, p.soft, 1.0), (0.45, 0.11, 1.7, 1.6, p.accent, 1.0), (0.66, 0.09, 3.1, 1.1, p.primary, 1.0)] {
                let n = 64;
                let mut pts = vec![(0.0, h)];
                for i in 0..=n {
                    let x = w * i as f64 / n as f64;
                    let y = h * (base + amp * (std::f64::consts::TAU * freq * x / w + phase).sin());
                    pts.push((x, y));
                }
                pts.push((w, h));
                svg.poly(&pts, color, o);
            }
        }
        Motif::PitaMiring => {
            svg.rect(0.0, h * 0.86, w, h * 0.14, p.soft, 1.0);
            let s = h * 0.35;
            svg.poly(&[(w * 0.43, h), (w * 0.43 + s, 0.0), (w * 0.43 + s + w * 0.025, 0.0), (w * 0.455, h)], p.soft, 1.0);
            svg.poly(&[(w * 0.50, h), (w * 0.50 + s, 0.0), (w * 0.545 + s, 0.0), (w * 0.545, h)], p.accent, 1.0);
            svg.poly(&[(w * 0.58, h), (w * 0.58 + s, 0.0), (w, 0.0), (w, h)], p.primary, 1.0);
        }
        Motif::Segitiga => {
            let size = (h * 0.95).max(8.0);
            let n = (w / size).ceil() as usize + 1;
            let colors = [p.primary, p.accent, p.soft];
            for i in 0..n {
                let x0 = i as f64 * size;
                let t = i as f64 / n.max(1) as f64;
                let up = h * (0.3 + 0.7 * t) * (0.75 + 0.25 * rng.f());
                let up = if i + 1 >= n { h } else { up };
                let c = colors[(i + (rng.f() * 3.0) as usize) % 3];
                svg.poly(&[(x0, h), (x0 + size * 0.5, h - up), (x0 + size, h)], c, 0.95);
                let down = up * 0.6;
                svg.poly(&[(x0 + size * 0.5, h), (x0 + size, h - down), (x0 + size * 1.5, h)], colors[(i + 1) % 3], 0.75);
            }
        }
        Motif::Titik => {
            svg.rect(0.0, h * 0.88, w, h * 0.12, p.primary, 1.0);
            let d = (h / 5.0).max(3.0);
            let cols = (w / d) as usize;
            for r in 0..5 {
                for c in 0..=cols {
                    let x = c as f64 * d + d * 0.5;
                    let y = h * 0.88 - d * (r as f64 + 0.5);
                    let k = (x / w).powf(1.4) * (1.0 - r as f64 / 6.0);
                    let rad = d * 0.42 * k;
                    if rad > 0.35 {
                        svg.circle(x, y, rad, if r == 0 && c % 7 == 3 { p.accent } else { p.primary }, 0.9);
                    }
                }
            }
        }
        Motif::GarisAksen => {
            svg.rect(0.0, h * 0.52, w, (h * 0.05).max(0.8), p.soft, 1.0);
            svg.rect(w * 0.70, h * 0.38, w * 0.30, h * 0.33, p.primary, 1.0);
            svg.rect(w * 0.62, h * 0.38, w * 0.06, h * 0.33, p.accent, 1.0);
            svg.rect(w * 0.58, h * 0.38, w * 0.02, h * 0.33, p.soft, 1.0);
        }
        Motif::Lengkung => {
            svg.rect(0.0, h * 0.92, w, h * 0.08, p.soft, 1.0);
            let ring = |svg: &mut Svg, r0: f64, r1: f64, color: Color32| {
                let n = 24;
                let mut pts = Vec::new();
                for i in 0..=n {
                    let a = std::f64::consts::FRAC_PI_2 * i as f64 / n as f64;
                    pts.push((w - r1 * a.cos(), h - r1 * a.sin()));
                }
                for i in (0..=n).rev() {
                    let a = std::f64::consts::FRAC_PI_2 * i as f64 / n as f64;
                    pts.push((w - r0 * a.cos(), h - r0 * a.sin()));
                }
                svg.poly(&pts, color, 1.0);
            };
            ring(svg, h * 0.82, h * 1.0, p.primary);
            ring(svg, h * 0.62, h * 0.74, p.accent);
            ring(svg, h * 0.44, h * 0.54, p.soft);
            ring(svg, 0.0, h * 0.34, p.primary);
        }
        Motif::Chevron => {
            svg.rect(0.0, h * 0.9, w, h * 0.1, p.primary, 1.0);
            let hh = h * 0.55;
            let t = h * 0.16;
            let step = hh * 0.5 + t * 1.7;
            let count = 7;
            let start = w - count as f64 * step - w * 0.03;
            let yc = h * 0.45;
            for i in 0..count {
                let x = start + i as f64 * step;
                let c = if i == count - 1 { p.accent } else { p.primary };
                let o = 0.25 + 0.75 * (i as f64 / (count - 1) as f64) as f32;
                svg.poly(&[(x, yc - hh / 2.0), (x + t, yc - hh / 2.0), (x + t + hh / 2.0, yc), (x + t, yc + hh / 2.0), (x, yc + hh / 2.0), (x + hh / 2.0, yc)], c, o);
            }
        }
        Motif::BarData => {
            svg.rect(0.0, h * 0.92, w, h * 0.08, p.soft, 1.0);
            let k = 16;
            let span = w * 0.5;
            let slot = span / k as f64;
            for i in 0..k {
                let x = w - span + i as f64 * slot + slot * 0.2;
                let trend = 0.3 + 0.6 * i as f64 / k as f64;
                let bh = h * 0.92 * (trend * (0.75 + 0.35 * rng.f())).min(1.0);
                let c = if i % 5 == 3 { p.accent } else { p.primary };
                svg.rect(x, h * 0.92 - bh, slot * 0.6, bh, c, 1.0);
            }
        }
        Motif::Organik => {
            let blob = |svg: &mut Svg, rng: &mut Rng, cx: f64, cy: f64, r: f64, color: Color32, o: f32| {
                let n = 9;
                let rad: Vec<f64> = (0..n).map(|_| r * (0.8 + 0.35 * rng.f())).collect();
                let mut pts = Vec::new();
                let steps = 72;
                for s in 0..steps {
                    let a = s as f64 / steps as f64 * std::f64::consts::TAU;
                    let f = a / std::f64::consts::TAU * n as f64;
                    let (i, t) = (f.floor() as usize % n, f.fract());
                    let t = t * t * (3.0 - 2.0 * t);
                    let rr = rad[i] * (1.0 - t) + rad[(i + 1) % n] * t;
                    pts.push((cx + rr * a.cos() * 1.6, cy + rr * a.sin()));
                }
                svg.poly(&pts, color, o);
            };
            blob(svg, &mut rng, w * 0.86, h * 1.05, h * 0.95, p.soft, 1.0);
            blob(svg, &mut rng, w * 0.95, h * 1.1, h * 0.7, p.accent, 0.9);
            blob(svg, &mut rng, w * 0.70, h * 1.2, h * 0.45, p.primary, 0.85);
            svg.rect(0.0, h * 0.93, w, h * 0.07, p.primary, 1.0);
        }
    }
}

/// SVG pita motif: `header` mencerminkan vertikal (tepi halaman di atas), `verso` mencerminkan
/// horizontal (sisi luar di kiri).
pub fn band_svg(motif: Motif, p: &Palette, w: f64, h: f64, header: bool, verso: bool, opacity: f32) -> (String, [f64; 4]) {
    let mut svg = Svg::new(w, h, verso, header, opacity);
    band(&mut svg, motif, p);
    svg.finish()
}

/// Pratinjau halaman (rekto) dengan header dan footer motif, untuk kartu pustaka.
pub fn preview_svg(motif: Motif, p: &Palette, blank: bool) -> String {
    let (w, h) = (100.0, 140.0);
    let mut out = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}"><rect width="{w}" height="{h}" fill="#ffffff"/>"##);
    let bands: &[(f64, bool)] = if blank { &[(h * 0.12, true), (h * 0.32, false)] } else { &[(h * 0.11, true), (h * 0.09, false)] };
    for (bh, header) in bands {
        let mut svg = Svg::new(w, *bh, false, *header, 1.0);
        band(&mut svg, motif, p);
        let y = if *header { 0.0 } else { h - bh };
        out.push_str(&format!(r#"<g transform="translate(0 {y:.2})">{}</g>"#, svg.body));
    }
    if !blank {
        for i in 0..7 {
            let y = 28.0 + i as f64 * 11.0;
            let lw = if i == 0 { 50.0 } else if i % 3 == 2 { 48.0 } else { 70.0 };
            out.push_str(&format!(r##"<rect x="15" y="{y}" width="{lw}" height="{}" rx="1" fill="#{}"/>"##, if i == 0 { 5.0 } else { 3.0 }, if i == 0 { "33414f" } else { "c9ced6" }));
        }
    }
    out.push_str("</svg>");
    out
}

fn run(s: &mut Session, id: &str, p: Value) -> Result<Value, String> {
    s.execute(id, &p).map_err(|e| format!("{id}: {e}"))
}

/// Swatch bernama untuk palet desain. Warna SVG yang ditempel memakai swatch dengan warna sama,
/// jadi semua motif & elemen merujuk swatch ini dan ikut berubah saat warnanya diganti.
pub const SW_PRIMARY: &str = "Desain Utama";
pub const SW_ACCENT: &str = "Desain Aksen";
pub const SW_SOFT: &str = "Desain Pendamping";

/// Buat/perbarui swatch palet desain dengan warna `p`.
pub fn sync_swatches(s: &mut Session, p: &Palette) {
    let have: Vec<String> = s.active().map(|st| st.doc.swatches.iter().map(|w| w.name.clone()).collect()).unwrap_or_default();
    for (name, c) in [(SW_PRIMARY, p.primary), (SW_ACCENT, p.accent), (SW_SOFT, p.soft)] {
        let color = rgb(c);
        if have.iter().any(|n| n == name) {
            let _ = run(s, "swatch.options", json!({ "name": name, "color": color }));
        } else {
            let _ = run(s, "swatch.create", json!({ "name": name, "color": color }));
        }
    }
}

/// Apakah dokumen sudah punya swatch desain (desain pernah diterapkan).
pub fn has_swatches(s: &Session) -> bool {
    s.active().is_some_and(|st| st.doc.swatches.iter().any(|w| w.name == SW_PRIMARY))
}

/// Tampilkan halaman induk `prefix` di kanvas untuk diedit (perubahan berlaku di semua halaman
/// yang memakainya), atau kembali ke halaman dokumen.
pub fn edit_parent(app: &mut Studio, prefix: Option<&str>) {
    let r = match prefix {
        Some(p) => app.session.execute("layout.parents.edit", &json!({ "on": true, "parent": p })),
        None => app.session.execute("layout.parents.edit", &json!({ "on": false })),
    };
    app.canvas.fit_pending = true;
    app.status = Some(match (r, prefix) {
        (Ok(_), Some(p)) => (true, format!("Mengedit halaman induk {p}: pilih elemen desain lalu hapus (⌫), ubah warna (panel Warna), atau ubah bentuk (alat Pilih Langsung, A).")),
        (Ok(_), None) => (true, "Kembali ke halaman dokumen.".into()),
        (Err(e), _) => (false, format!("Halaman induk: {e}")),
    });
}

/// Salin elemen halaman induk ke halaman yang tampil agar bisa diedit di halaman ini saja.
pub fn override_here(app: &mut Studio) {
    let Some(page) = crate::bps::page_in_view(app) else {
        app.status = Some((false, "Tampilkan halaman tujuan di kanvas terlebih dahulu.".into()));
        return;
    };
    app.status = Some(match app.session.execute("layout.overrideParentItems", &json!({ "page": page })) {
        Ok(v) => {
            let n = v.get("ids").and_then(Value::as_array).map_or(0, Vec::len);
            if n > 0 {
                let _ = app.session.execute("selection.set", &json!({ "ids": v["ids"] }));
            }
            (true, format!("{n} elemen halaman induk kini bisa diedit di halaman {} saja.", page + 1))
        }
        Err(e) => (false, format!("Tidak ada elemen halaman induk untuk diedit: {e}")),
    });
}

/// Tempel SVG ke `spread` lalu sesuaikan tepat ke `target` (koordinat spread) dan beri nama.
fn place(s: &mut Session, spread: Value, svg: &str, target: [f64; 4], name: &str, back: bool) -> Result<Vec<u64>, String> {
    let r = run(s, "edit.pasteSvg", json!({ "svg": svg, "spread": spread, "at": [(target[0] + target[2]) / 2.0, (target[1] + target[3]) / 2.0] }))?;
    let ids: Vec<u64> = r.get("ids").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).collect()).unwrap_or_default();
    if let Some(b) = crate::controlbar::bounds_of(s)
        && b.width() > 0.01
        && b.height() > 0.01
    {
        let _ = run(s, "transform.resize", json!({ "from": [b.x0, b.y0, b.x1, b.y1], "to": target }));
    }
    relink_fills(s, &ids);
    let _ = run(s, "object.rename", json!({ "ids": ids, "name": name }));
    if back {
        let _ = run(s, "object.sendToBack", json!({}));
    }
    let _ = run(s, "edit.deselectAll", json!({}));
    Ok(ids)
}

/// Tautkan warna objek hasil tempel ke swatch desain bila warnanya sama (tempel SVG memakai
/// swatch pertama yang warnanya sama, yang bisa saja swatch lain seperti "Warna Folio").
fn relink_fills(s: &mut Session, ids: &[u64]) {
    let Some(st) = s.active() else { return };
    let doc = &st.doc;
    let rgb_of = |name: &str| -> Option<[u8; 3]> {
        let w = doc.swatches.iter().find(|w| w.name == name)?;
        match &w.value {
            tataletak_color::SwatchValue::Color { color, .. } => {
                let c = color.to_rgba8(1.0);
                Some([c[0], c[1], c[2]])
            }
            _ => None,
        }
    };
    let targets: Vec<(&str, [u8; 3])> = [SW_PRIMARY, SW_ACCENT, SW_SOFT].iter().filter_map(|n| rgb_of(n).map(|c| (*n, c))).collect();
    let mut changes: Vec<(u64, &str)> = Vec::new();
    for id in ids {
        if let Some(it) = doc.item(tataletak_doc::ItemId(*id)) {
            it.walk(&mut |i| {
                if let Some(c) = rgb_of(&i.fill.swatch)
                    && let Some((name, _)) = targets.iter().find(|(n, t)| *t == c && *n != i.fill.swatch)
                {
                    changes.push((i.id.0, name));
                }
            });
        }
    }
    for (id, name) in changes {
        let _ = run(s, "object.fill", json!({ "ids": [id], "swatch": name }));
    }
}

/// Hapus objek desain (bernama `TAG…`) dari spread `spread`.
fn clear_spread(s: &mut Session, spread: tataletak_doc::SpreadRef) {
    let ids: Vec<u64> = s
        .active()
        .and_then(|st| st.doc.spread(spread))
        .map(|sp| sp.items.iter().filter(|it| it.name.starts_with(TAG)).map(|it| it.id.0).collect())
        .unwrap_or_default();
    if !ids.is_empty() {
        let _ = run(s, "edit.clear", json!({ "ids": ids }));
    }
}

fn parent_index(s: &Session, prefix: &str) -> Option<usize> {
    s.active()?.doc.parents.iter().position(|sp| sp.parent.as_ref().is_some_and(|p| p.prefix == prefix))
}

/// Pasang header/footer motif pada semua halaman spread induk `index`.
fn decorate_parent(s: &mut Session, index: usize, d: &Design, blank: bool) -> Result<(), String> {
    use tataletak_doc::{PageSide, SpreadRef};
    clear_spread(s, SpreadRef::Parent(index));
    let pages: Vec<(f64, f64, f64, f64, f64, PageSide, bool)> = {
        let st = s.active().ok_or("Tidak ada dokumen.")?;
        let sp = st.doc.parents.get(index).ok_or("Halaman induk tidak ada.")?;
        let n = sp.pages.len();
        sp.pages.iter().enumerate().map(|(i, p)| (p.x, p.width, p.height, p.margins.top, p.margins.bottom, p.side, n == 2 && i == 0)).collect()
    };
    let bleed = 3.0 * 72.0 / 25.4;
    let spread = json!({ "kind": "parent", "index": index });
    for (x, w, ph, mt, mb, side, first_of_two) in pages {
        let verso = side == PageSide::Left || (side == PageSide::Single && first_of_two);
        let (left, right) = match side {
            PageSide::Left => (x - bleed, x + w),
            PageSide::Right => (x, x + w + bleed),
            PageSide::Single => (x - bleed, x + w + bleed),
        };
        let bw = right - left;
        let mut bands = Vec::new();
        if blank {
            bands.push((true, ph * 0.12 + bleed));
            bands.push((false, ph * 0.30 + bleed));
        } else {
            if d.header {
                bands.push((true, (mt * d.height as f64).max(8.0) + bleed));
            }
            if d.footer {
                // Di bawah nomor halaman & running title (yang mulai di margin bawah + 6 pt).
                bands.push((false, (mb * 0.9 * d.height as f64).clamp(6.0, (mb - 24.0).max(6.0)) + bleed));
            }
        }
        for (header, bh) in bands {
            let (svg, bb) = band_svg(d.motif, &d.palette, bw, bh, header, verso, d.opacity);
            let y0 = if header { -bleed } else { ph + bleed - bh };
            let target = [left + bb[0], y0 + bb[1], left + bb[2], y0 + bb[3]];
            place(s, spread.clone(), &svg, target, &format!("{TAG}{}", if header { "header" } else { "footer" }), true)?;
        }
    }
    Ok(())
}

/// Halaman kosong sisipan: tanpa halaman induk dan tanpa objek, bukan kover/judul utama.
fn blank_pages(s: &Session) -> Vec<usize> {
    let Some(st) = s.active() else { return vec![] };
    let doc = &st.doc;
    let total = doc.page_count();
    let facing = doc.settings.facing_pages;
    let mut out = Vec::new();
    let mut abs = 0;
    for sp in &doc.spreads {
        for p in &sp.pages {
            let pb = p.bounds();
            let empty = !sp.items.iter().any(|it| {
                let b = it.bounds();
                b.x1 > pb.x0 + 1.0 && b.x0 < pb.x1 - 1.0 && b.y1 > pb.y0 + 1.0 && b.y0 < pb.y1 - 1.0
            });
            let reserved = abs == 0 || abs + 1 == total || (facing && abs == 2);
            let blank_parent = p.parent.is_none() || p.parent.is_some_and(|pid| doc.parents.iter().any(|sp| sp.id == pid && sp.parent.as_ref().is_some_and(|pi| pi.prefix == BLANK_PREFIX)));
            if empty && !reserved && blank_parent {
                out.push(abs);
            }
            abs += 1;
        }
    }
    out
}

/// Terapkan desain ke halaman induk & halaman kosong yang dipilih.
pub fn apply(app: &mut Studio, d: &Design) {
    let r = apply_to(&mut app.session, d);
    app.status = Some(match r {
        Ok(m) => (true, m),
        Err(e) => (false, e),
    });
}

/// [`apply`] pada sesi (juga dipakai mode `--buat`).
pub fn apply_to(s: &mut Session, d: &Design) -> Result<String, String> {
    sync_swatches(s, &d.palette);
    {
        let mut done = Vec::new();
        if (d.header || d.footer) && d.isi {
            for prefix in [crate::bps::MASTER_BODY, crate::bps::MASTER_OPENER, crate::bps::MASTER_BACK] {
                if let Some(i) = parent_index(s, prefix) {
                    decorate_parent(s, i, d, false)?;
                }
            }
            done.push("isi (A, D, E)");
        }
        if (d.header || d.footer) && d.pendahuluan
            && let Some(b) = parent_index(s, "B")
        {
            decorate_parent(s, b, d, false)?;
            done.push("pendahuluan (B)");
        }
        if d.kosong {
            let pages = blank_pages(s);
            let c = match parent_index(s, BLANK_PREFIX) {
                Some(c) => c,
                None => {
                    run(s, "layout.parents.new", json!({ "prefix": BLANK_PREFIX, "name": BLANK_NAME }))?;
                    parent_index(s, BLANK_PREFIX).ok_or("Halaman induk C gagal dibuat.")?
                }
            };
            decorate_parent(s, c, d, true)?;
            if !pages.is_empty() {
                run(s, "layout.pages.applyParent", json!({ "pages": pages, "parent": BLANK_PREFIX }))?;
            }
            done.push("halaman kosong (C)");
        }
        if done.is_empty() {
            return Err("Pilih header/footer dan halaman tujuan terlebih dahulu.".into());
        }
        Ok(format!("Desain {} diterapkan ke {}.", d.motif.label(), done.join(", ")))
    }
}

/// Hapus semua header/footer desain dari halaman induk.
pub fn clear(app: &mut Studio) {
    let n = app.session.active().map_or(0, |st| st.doc.parents.len());
    for i in 0..n {
        clear_spread(&mut app.session, tataletak_doc::SpreadRef::Parent(i));
    }
    app.status = Some((true, "Desain header/footer dihapus.".into()));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    Pemisah,
    Sudut,
    PitaJudul,
    KotakSorotan,
    Lencana,
    Bar,
}

impl Element {
    pub const ALL: [Element; 6] = [Element::Pemisah, Element::Sudut, Element::PitaJudul, Element::KotakSorotan, Element::Lencana, Element::Bar];

    pub fn label(self) -> &'static str {
        match self {
            Element::Pemisah => "Garis pemisah",
            Element::Sudut => "Ornamen sudut",
            Element::PitaJudul => "Pita judul",
            Element::KotakSorotan => "Kotak sorotan",
            Element::Lencana => "Lencana angka",
            Element::Bar => "Ikon bar statistik",
        }
    }

    /// SVG elemen dan ukurannya di halaman (pt).
    fn svg(self, p: &Palette, body_w: f64) -> (String, f64, f64) {
        let (w, h) = match self {
            Element::Pemisah => (body_w, 10.0),
            Element::Sudut => (90.0, 90.0),
            Element::PitaJudul => (body_w, 34.0),
            Element::KotakSorotan => (body_w, 110.0),
            Element::Lencana => (44.0, 44.0),
            Element::Bar => (64.0, 52.0),
        };
        let mut s = Svg::new(w, h, false, false, 1.0);
        match self {
            Element::Pemisah => {
                s.rect(0.0, 4.2, w, 1.6, p.soft, 1.0);
                s.rect(0.0, 2.5, w * 0.18, 5.0, p.primary, 1.0);
                s.rect(w * 0.19, 2.5, w * 0.04, 5.0, p.accent, 1.0);
            }
            Element::Sudut => {
                s.poly(&[(0.0, 0.0), (w, 0.0), (0.0, h)], p.primary, 1.0);
                s.poly(&[(w * 0.72, 0.0), (w, 0.0), (w, h * 0.06), (0.0, h), (0.0, h * 0.72)], p.accent, 1.0);
                s.poly(&[(0.0, 0.0), (w * 0.45, 0.0), (0.0, h * 0.45)], p.soft, 1.0);
            }
            Element::PitaJudul => {
                s.poly(&[(0.0, 0.0), (w * 0.9, 0.0), (w, h / 2.0), (w * 0.9, h), (0.0, h)], p.primary, 1.0);
                s.rect(0.0, 0.0, 6.0, h, p.accent, 1.0);
            }
            Element::KotakSorotan => {
                s.rect(0.0, 0.0, w, h, p.soft, 0.35);
                s.rect(0.0, 0.0, 5.0, h, p.primary, 1.0);
                s.poly(&[(w - 26.0, 0.0), (w, 0.0), (w, 26.0)], p.accent, 1.0);
            }
            Element::Lencana => {
                s.circle(w / 2.0, h / 2.0, w / 2.0, p.primary, 1.0);
                s.circle(w / 2.0, h / 2.0, w * 0.36, p.accent, 1.0);
            }
            Element::Bar => {
                for (i, k) in [0.45, 0.7, 0.55, 1.0].iter().enumerate() {
                    let bh = (h - 6.0) * k;
                    s.rect(4.0 + i as f64 * 15.0, h - 6.0 - bh, 11.0, bh, if i == 3 { p.accent } else { p.primary }, 1.0);
                }
                s.rect(0.0, h - 4.0, w, 2.5, p.soft, 1.0);
            }
        }
        let (svg, _) = s.finish();
        (svg, w, h)
    }
}

/// Sisipkan elemen grafis di tengah halaman yang tampil.
pub fn insert_element(app: &mut Studio, e: Element, p: &Palette) {
    let Some(abs) = crate::bps::page_in_view(app) else {
        app.status = Some((false, "Tampilkan halaman tujuan di kanvas terlebih dahulu.".into()));
        return;
    };
    let Some((si, page)) = page_of(&app.session, abs) else { return };
    sync_swatches(&mut app.session, p);
    let body_w = page.width - page.margins.inside - page.margins.outside;
    let (svg, w, h) = e.svg(p, body_w.max(60.0));
    let (cx, cy) = (page.x + page.width / 2.0, page.height / 2.0);
    let target = [cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0];
    app.status = Some(match place(&mut app.session, json!(si), &svg, target, ELEMENT_TAG, false) {
        Ok(ids) => {
            let _ = app.session.execute("selection.set", &json!({ "ids": ids }));
            (true, format!("{} disisipkan di halaman {}; warnanya bisa diganti di panel Warna.", e.label(), abs + 1))
        }
        Err(e) => (false, e),
    });
}

fn page_of(s: &Session, abs: usize) -> Option<(usize, tataletak_doc::Page)> {
    let doc = &s.active()?.doc;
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

/// Impor berkas SVG dari luar (mis. dari pustaka ilustrasi) sebagai objek vektor di halaman tampil.
pub fn import_svg(app: &mut Studio) {
    let Some(path) = rfd::FileDialog::new().set_title("Pilih grafik SVG").add_filter("SVG", &["svg"]).pick_file() else { return };
    let svg = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            app.status = Some((false, format!("Gagal membaca SVG: {e}")));
            return;
        }
    };
    app.paste(Some(svg));
}

/// Warna sebagai teks heksadesimal (untuk tooltip).
pub fn hex_of(c: Color32) -> String {
    rgb(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_motif_renders_inside_its_band() {
        for m in Motif::ALL {
            for (header, verso) in [(false, false), (true, false), (false, true), (true, true)] {
                let (svg, bb) = band_svg(m, &PALETTES[0], 500.0, 40.0, header, verso, 1.0);
                assert!(svg.starts_with("<svg") && svg.contains("<path"), "{m:?}");
                assert!(bb[0] >= 0.0 && bb[1] >= 0.0 && bb[2] <= 500.0 && bb[3] <= 40.0, "{m:?} {bb:?}");
                assert!(tataletak_images::is_svg(svg.as_bytes()));
            }
        }
    }
}
