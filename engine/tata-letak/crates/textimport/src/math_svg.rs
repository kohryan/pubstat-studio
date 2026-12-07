//! Persamaan Word (OMML) sebagai SVG vektor bertata letak dua dimensi, seperti Word
//! menampilkannya: pecahan bertumpuk, skrip, operator n-ary (∑ ∏ ∫) dengan batas di bawah/atas,
//! kurung yang membesar mengikuti isinya, akar, garis atas, aksen, matriks, dan larik persamaan.
//! Huruf memakai Cambria Math (font rumus Word); lebar glyph dari tabel metrik font itu.

use craft_wordmodel::math::{ColJc, FracKind, LimLoc, MNode, MSty, ScriptKind};

include!("math_metrics.rs");

/// Lebar glyph Cambria Math (em).
fn adv(c: char) -> f64 {
    if ('\u{0300}'..='\u{036F}').contains(&c) || ('\u{20D0}'..='\u{20FF}').contains(&c) {
        return 0.0;
    }
    match ADVANCE.binary_search_by_key(&(c as u32), |e| e.0) {
        Ok(i) => f64::from(ADVANCE[i].1) / 1000.0,
        Err(_) => 0.6,
    }
}

/// Tinggi di atas dan di bawah garis dasar (em) untuk satu karakter (berdasarkan huruf
/// Latin dasarnya).
fn extent(c: char) -> (f64, f64) {
    let base = latin_base(c);
    let a = match base {
        'a' | 'c' | 'e' | 'm' | 'n' | 'o' | 'r' | 's' | 'u' | 'v' | 'w' | 'x' | 'z' | 'g' | 'p' | 'q' | 'y' | '+' | '−' | '=' | '-' | '×' | '·' | '<' | '>' => 0.47,
        '(' | ')' | '[' | ']' | '{' | '}' | '|' => 0.75,
        ' ' => 0.0,
        _ => 0.68,
    };
    let d = match base {
        'g' | 'j' | 'p' | 'q' | 'y' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | ',' | ';' | 'f' => 0.22,
        _ => 0.0,
    };
    (a, d)
}

/// Huruf Latin dasar dari huruf miring matematis Unicode (𝑃 → P).
fn latin_base(c: char) -> char {
    let u = c as u32;
    let blocks = [(0x1D434, 'A'), (0x1D44E, 'a'), (0x1D400, 'A'), (0x1D41A, 'a')];
    for (start, base) in blocks {
        if (start..start + 26).contains(&u) {
            return char::from_u32(base as u32 + (u - start)).unwrap_or(c);
        }
    }
    if c == 'ℎ' { 'h' } else { c }
}

#[derive(Clone, Debug)]
enum It {
    /// Teks pada garis dasar `y`; `sx`/`sy` meregangkan glyph (kurung yang membesar).
    T { x: f64, y: f64, s: String, size: f64, sx: f64, sy: f64 },
    R { x: f64, y: f64, w: f64, h: f64 },
    /// Garis bertitik (x, y) dengan tebal `w`.
    L { pts: Vec<(f64, f64)>, w: f64 },
}

#[derive(Clone, Debug, Default)]
struct Bx {
    w: f64,
    a: f64,
    d: f64,
    it: Vec<It>,
    /// Huruf terakhir miring (koreksi miring untuk superskrip).
    italic_end: bool,
}

impl Bx {
    fn put(&mut self, other: &Bx, dx: f64, dy: f64) {
        for i in &other.it {
            self.it.push(match i.clone() {
                It::T { x, y, s, size, sx, sy } => It::T { x: x + dx, y: y + dy, s, size, sx, sy },
                It::R { x, y, w, h } => It::R { x: x + dx, y: y + dy, w, h },
                It::L { pts, w } => It::L { pts: pts.into_iter().map(|(x, y)| (x + dx, y + dy)).collect(), w },
            });
        }
        self.a = self.a.max(other.a - dy);
        self.d = self.d.max(other.d + dy);
    }
    fn append(&mut self, other: &Bx, gap: f64) {
        let x = self.w + gap;
        self.put(other, x, 0.0);
        self.w = x + other.w;
        self.italic_end = other.italic_end;
    }
}

#[derive(Clone, Copy)]
struct Cx {
    base: f64,
    level: u8,
    display: bool,
}

impl Cx {
    fn size(&self) -> f64 {
        self.base * [1.0, 0.73, 0.6][usize::from(self.level.min(2))]
    }
    fn script(self) -> Cx {
        Cx { level: self.level + 1, ..self }
    }
    fn axis(&self) -> f64 {
        0.25 * self.size()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Class {
    Ord,
    Bin,
    Rel,
    Punct,
    Open,
}

fn class_of(c: char) -> Class {
    match c {
        '=' | '<' | '>' | '≤' | '≥' | '≠' | '≈' | '≡' | '→' | '←' | '↔' | '∈' | '∉' | '⊂' | '⊆' | '∝' | '~' | '≅' => Class::Rel,
        '+' | '−' | '-' | '×' | '±' | '∓' | '·' | '÷' | '*' | '∗' | '∩' | '∪' => Class::Bin,
        ',' | ';' => Class::Punct,
        '(' | '[' | '{' => Class::Open,
        _ => Class::Ord,
    }
}

fn run_box(text: &str, plain: bool, cx: Cx, prev: &mut Option<Class>) -> Bx {
    let size = cx.size();
    let mut b = Bx::default();
    for ch in text.chars() {
        let ch = if ch == '-' { '−' } else { ch };
        let italic = !plain && ch.is_alphabetic() && !matches!(ch, 'Δ' | 'Σ' | 'Π' | '∂' | '∇');
        let shown = if italic { craft_wordmodel::math::math_alnum(ch, false, true, Default::default()) } else { ch };
        let mut class = if plain { Class::Ord } else { class_of(ch) };
        // Tanda di awal atau sesudah operator/kurung buka adalah tanda bilangan (unary).
        if class == Class::Bin && matches!(prev, None | Some(Class::Bin) | Some(Class::Rel) | Some(Class::Open) | Some(Class::Punct)) {
            class = Class::Ord;
        }
        let em = size;
        // Spasi matematis seperti Word: relasi 5/18 em, biner 4/18 em, koma 1/6 em (tingkat teks).
        let space = |c: Class| if cx.level > 0 { 0.0 } else { match c { Class::Rel => 5.0 / 18.0, Class::Bin => 4.0 / 18.0, _ => 0.0 } };
        let before = if prev.is_some() { space(class) * em } else { 0.0 };
        let w = adv(shown) * size;
        let (a, d) = extent(shown);
        let x = b.w + before;
        if let Some(It::T { s, size: ps, y, sx, sy, x: px }) = b.it.last_mut()
            && *ps == size
            && *y == 0.0
            && *sx == 1.0
            && *sy == 1.0
            && before == 0.0
            && (*px + text_width(s, size) - x).abs() < 1e-6
        {
            s.push(shown);
        } else {
            b.it.push(It::T { x, y: 0.0, s: shown.to_string(), size, sx: 1.0, sy: 1.0 });
        }
        b.w = x + w + space(class) * em + if class == Class::Punct && cx.level == 0 { em / 6.0 } else { 0.0 };
        b.a = b.a.max(a * size);
        b.d = b.d.max(d * size);
        b.italic_end = italic;
        *prev = Some(class);
    }
    b
}

fn text_width(s: &str, size: f64) -> f64 {
    s.chars().map(adv).sum::<f64>() * size
}

fn glyph(c: char, cx: Cx) -> Bx {
    let size = cx.size();
    let (a, d) = extent(c);
    Bx { w: adv(c) * size, a: a * size, d: d * size, it: vec![It::T { x: 0.0, y: 0.0, s: c.to_string(), size, sx: 1.0, sy: 1.0 }], italic_end: false }
}

/// Kurung/pemisah setinggi `h` berpusat di sumbu matematika.
fn stretched(c: char, cx: Cx, a: f64, d: f64) -> Bx {
    let size = cx.size();
    let natural = 0.927 * size;
    let need = a + d;
    if need <= natural * 1.05 {
        return glyph(c, cx);
    }
    let k = need / natural;
    // Glyph kurung: atas −0,706 em, bawah +0,221 em dari garis dasar.
    let base_y = d - 0.221 * size * k;
    Bx { w: adv(c) * size * (1.0 + (k - 1.0) * 0.15), a, d, it: vec![It::T { x: 0.0, y: base_y, s: c.to_string(), size, sx: 1.0 + (k - 1.0) * 0.15, sy: k }], italic_end: false }
}

fn row(nodes: &[MNode], cx: Cx) -> Bx {
    let mut out = Bx::default();
    let mut prev: Option<Class> = None;
    for n in nodes {
        let b = node(n, cx, &mut prev);
        out.append(&b, 0.0);
    }
    if out.it.is_empty() && out.w == 0.0 {
        // Kotak kosong (mis. batas yang tidak diisi) tetap punya tinggi baris.
        out.a = 0.0;
        out.d = 0.0;
    }
    out
}

fn center(b: &Bx, w: f64) -> f64 {
    (w - b.w) / 2.0
}

fn node(n: &MNode, cx: Cx, prev: &mut Option<Class>) -> Bx {
    let size = cx.size();
    let em = size;
    let rule = 0.055 * em;
    match n {
        MNode::Run(r) => {
            let plain = r.nor || matches!(r.sty, Some(MSty::Plain) | Some(MSty::Bold));
            run_box(&r.text, plain, cx, prev)
        }
        MNode::Frac { kind, num, den } => {
            *prev = Some(Class::Ord);
            // Pembilang/penyebut pecahan tampilan: ukuran sama tetapi bergaya teks (∑ di dalamnya
            // memakai batas sub/superskrip), seperti Word.
            let inner = if cx.display && cx.level == 0 { Cx { display: false, ..cx } } else { cx.script() };
            let (n, d) = (row(num, inner), row(den, inner));
            match kind {
                FracKind::Linear | FracKind::Skewed => {
                    let mut b = row(num, cx);
                    b.append(&glyph('/', cx), 0.0);
                    b.append(&row(den, cx), 0.0);
                    b
                }
                FracKind::Bar | FracKind::NoBar => {
                    let pad = 0.1 * em;
                    let w = n.w.max(d.w) + 2.0 * pad;
                    let gap = if cx.display && cx.level == 0 { 0.12 * em } else { 0.08 * em };
                    let axis = cx.axis();
                    let mut b = Bx { w, ..Default::default() };
                    let num_y = -(axis + rule / 2.0 + gap + n.d);
                    let den_y = -(axis - rule / 2.0 - gap - d.a);
                    b.put(&n, center(&n, w), num_y);
                    b.put(&d, center(&d, w), den_y);
                    if *kind == FracKind::Bar {
                        b.it.push(It::R { x: pad * 0.5, y: -axis - rule / 2.0, w: w - pad, h: rule });
                    }
                    b
                }
            }
        }
        MNode::Script { kind, base, sub, sup } => {
            let b0 = row(base, cx);
            *prev = Some(Class::Ord);
            let s_cx = cx.script();
            let (sb, sp) = (row(sub, s_cx), row(sup, s_cx));
            let has_sub = !sub.is_empty();
            let has_sup = !sup.is_empty();
            let mut up = (b0.a - 0.5 * sp.a).max(0.38 * em).max(sp.d + 0.22 * em);
            let mut down = (0.2 * em).max(b0.d * 0.6).max(sb.a - 0.45 * em);
            if has_sub && has_sup {
                // Jarak minimum antara superskrip dan subskrip.
                let gap = (up - sp.d) - (sb.a - down);
                if gap < 0.15 * em {
                    let extra = 0.15 * em - gap;
                    up += extra / 2.0;
                    down += extra / 2.0;
                }
            }
            let mut b = Bx::default();
            let (sw, base_x) = if *kind == ScriptKind::Pre { (sb.w.max(sp.w) + 0.05 * em, sb.w.max(sp.w) + 0.05 * em) } else { (0.0, 0.0) };
            let _ = sw;
            b.put(&b0, base_x, 0.0);
            let sx = if *kind == ScriptKind::Pre { 0.0 } else { b0.w + 0.02 * em };
            let italic = if b0.italic_end { 0.06 * em } else { 0.0 };
            if has_sup {
                b.put(&sp, sx + if *kind == ScriptKind::Pre { 0.0 } else { italic }, -up);
            }
            if has_sub {
                b.put(&sb, sx, down);
            }
            let scripts = if has_sup { sp.w + italic } else { 0.0 }.max(if has_sub { sb.w } else { 0.0 });
            b.w = if *kind == ScriptKind::Pre { base_x + b0.w } else { sx + scripts };
            b
        }
        MNode::Rad { deg, deg_hide, e } => {
            *prev = Some(Class::Ord);
            let eb = row(e, cx);
            let gap = 0.1 * em;
            let top = eb.a.max(0.6 * em) + gap + rule;
            let bot = eb.d.max(0.1 * em) + 0.05 * em;
            let sign_w = 0.55 * em;
            let mut b = Bx { w: 0.0, a: top + rule, d: bot, ..Default::default() };
            let mut x0 = 0.0;
            if !deg_hide && !deg.is_empty() {
                let db = row(deg, cx.script().script());
                b.put(&db, 0.0, -(top * 0.45));
                x0 = (db.w - 0.25 * em).max(0.0);
            }
            let w = 1.2 * rule;
            b.it.push(It::L {
                pts: vec![(x0, -0.25 * em), (x0 + 0.12 * em, -0.32 * em), (x0 + 0.3 * em, bot - 0.02 * em), (x0 + sign_w, -top), (x0 + sign_w + eb.w + 0.08 * em, -top)],
                w,
            });
            b.put(&eb, x0 + sign_w + 0.04 * em, 0.0);
            b.w = x0 + sign_w + eb.w + 0.12 * em;
            b
        }
        MNode::Nary { chr, lim_loc, sub_hide, sup_hide, sub, sup, e, .. } => {
            *prev = Some(Class::Ord);
            let integral = craft_wordmodel::math::is_integral(*chr);
            let big = cx.display && cx.level == 0;
            // Operator besar: ±2 em di persamaan tampilan, 1,3 em sebaris.
            let h = if big { 1.95 * em } else { 1.25 * em };
            let fs = h / 0.91;
            // Glyph ∏/∑: atas −0,699, bawah +0,21 (em) dari garis dasar; dipusatkan di sumbu.
            let axis = cx.axis();
            let base_y = -axis + 0.2445 * fs;
            let op_w = adv(*chr) * fs * if integral { 0.8 } else { 1.0 };
            let op = Bx { w: op_w, a: 0.699 * fs - base_y, d: base_y + 0.21 * fs, it: vec![It::T { x: 0.0, y: base_y, s: chr.to_string(), size: fs, sx: 1.0, sy: 1.0 }], italic_end: integral };
            let s_cx = cx.script();
            let lo = if *sub_hide { Bx::default() } else { row(sub, s_cx) };
            let hi = if *sup_hide { Bx::default() } else { row(sup, s_cx) };
            // Di luar gaya tampilan (sebaris, di pembilang/penyebut) Word selalu menaruh batas
            // sebagai sub/superskrip.
            let under_over = big
                && match lim_loc {
                    Some(LimLoc::UndOvr) => true,
                    Some(LimLoc::SubSup) => false,
                    None => !integral,
                };
            let mut b = Bx::default();
            if under_over {
                let w = op.w.max(lo.w).max(hi.w);
                b.put(&op, center(&op, w), 0.0);
                // Jarak batas ke operator (terukur dari PDF Word: ±0,15 em).
                let gap = 0.15 * em;
                if !lo.it.is_empty() {
                    b.put(&lo, center(&lo, w), op.d + gap + lo.a);
                }
                if !hi.it.is_empty() {
                    b.put(&hi, center(&hi, w), -(op.a + gap + hi.d));
                }
                b.w = w;
            } else {
                b.put(&op, 0.0, 0.0);
                let x = op.w + 0.03 * em;
                if !hi.it.is_empty() {
                    b.put(&hi, x + if integral { 0.1 * em } else { 0.0 }, -(op.a - hi.a * 0.6));
                }
                if !lo.it.is_empty() {
                    b.put(&lo, x - if integral { 0.15 * em } else { 0.0 }, op.d - lo.d * 0.3);
                }
                b.w = x + hi.w.max(lo.w);
            }
            let eb = row(e, cx);
            b.append(&eb, 0.12 * em);
            b
        }
        MNode::Delim { beg, end, sep, grow, elems, .. } => {
            *prev = Some(Class::Ord);
            let parts: Vec<Bx> = elems.iter().map(|a| row(a, cx)).collect();
            let a = parts.iter().map(|p| p.a).fold(0.0, f64::max);
            let d = parts.iter().map(|p| p.d).fold(0.0, f64::max);
            let axis = cx.axis();
            // Simetris di sumbu matematika, sedikit melewati isi.
            let half = (a - axis).max(d + axis) + 0.08 * em;
            let (ga, gd) = if *grow { (axis + half, half - axis) } else { (0.75 * em, 0.22 * em) };
            let delim = |c: char| if *grow { stretched(c, cx, ga, gd) } else { glyph(c, cx) };
            let mut b = Bx::default();
            if let Some(c) = beg {
                b.append(&delim(*c), 0.0);
            }
            for (i, p) in parts.iter().enumerate() {
                if i > 0 {
                    b.append(&delim(sep.unwrap_or('|')), 0.05 * em);
                }
                b.append(p, 0.03 * em);
            }
            if let Some(c) = end {
                b.append(&delim(*c), 0.03 * em);
            }
            b
        }
        MNode::Func { name, e } => {
            *prev = Some(Class::Ord);
            let mut p2 = None;
            let mut nb = Bx::default();
            for n in name {
                let b = match n {
                    MNode::Run(r) => run_box(&r.text, true, cx, &mut p2),
                    other => node(other, cx, &mut p2),
                };
                nb.append(&b, 0.0);
            }
            nb.append(&row(e, cx), em / 6.0);
            nb
        }
        MNode::Lim { upper, e, lim } => {
            *prev = Some(Class::Ord);
            let mut p2 = None;
            let mut eb = Bx::default();
            for n in e {
                let b = match n {
                    MNode::Run(r) => run_box(&r.text, true, cx, &mut p2),
                    other => node(other, cx, &mut p2),
                };
                eb.append(&b, 0.0);
            }
            let lb = row(lim, cx.script());
            let w = eb.w.max(lb.w);
            let mut b = Bx { w, ..Default::default() };
            b.put(&eb, center(&eb, w), 0.0);
            if *upper {
                b.put(&lb, center(&lb, w), -(eb.a + 0.08 * em + lb.d));
            } else {
                b.put(&lb, center(&lb, w), eb.d + 0.08 * em + lb.a);
            }
            b
        }
        MNode::Acc { chr, e } => {
            *prev = Some(Class::Ord);
            let eb = row(e, cx);
            let mut b = Bx { w: eb.w, ..Default::default() };
            b.put(&eb, 0.0, 0.0);
            match chr {
                '\u{0305}' | '\u{0304}' | '¯' => {
                    b.it.push(It::R { x: 0.05 * em, y: -(eb.a + 0.12 * em), w: (eb.w - 0.05 * em).max(0.2 * em), h: rule });
                    b.a = b.a.max(eb.a + 0.12 * em + rule);
                }
                c => {
                    let shown = match c {
                        '\u{0302}' => 'ˆ',
                        '\u{0303}' => '˜',
                        '\u{0307}' => '˙',
                        '\u{0308}' => '¨',
                        '\u{030C}' => 'ˇ',
                        '\u{0301}' => '´',
                        '\u{0300}' => '`',
                        '\u{20D7}' => '→',
                        other => *other,
                    };
                    let g = glyph(shown, cx);
                    let dy = -(eb.a - 0.47 * em).max(0.0) - 0.05 * em;
                    b.put(&Bx { a: 0.75 * em, ..g.clone() }, center(&g, eb.w) + if eb.italic_end { 0.06 * em } else { 0.0 }, dy);
                }
            }
            b
        }
        MNode::Bar { top, e } => {
            *prev = Some(Class::Ord);
            let eb = row(e, cx);
            let mut b = Bx { w: eb.w, ..Default::default() };
            b.put(&eb, 0.0, 0.0);
            if *top {
                let y = -(eb.a.max(0.68 * em) + 0.1 * em + rule);
                b.it.push(It::R { x: 0.0, y, w: eb.w, h: rule });
                b.a = b.a.max(-y);
            } else {
                let y = eb.d.max(0.1 * em) + 0.08 * em;
                b.it.push(It::R { x: 0.0, y, w: eb.w, h: rule });
                b.d = b.d.max(y + rule);
            }
            b
        }
        MNode::GroupChr { chr, top, e } => {
            *prev = Some(Class::Ord);
            let eb = row(e, cx);
            let mut b = Bx { w: eb.w, ..Default::default() };
            b.put(&eb, 0.0, 0.0);
            let g = glyph(*chr, cx);
            let sx = if g.w > 0.0 { (eb.w / g.w).max(1.0) } else { 1.0 };
            let y = if *top { -(eb.a + 0.1 * em) } else { eb.d + 0.6 * em };
            b.it.push(It::T { x: 0.0, y, s: chr.to_string(), size, sx, sy: 1.0 });
            if *top {
                b.a = b.a.max(eb.a + 0.6 * em);
            } else {
                b.d = b.d.max(eb.d + 0.7 * em);
            }
            b
        }
        MNode::EqArr { rows } => {
            *prev = Some(Class::Ord);
            let boxes: Vec<Bx> = rows.iter().map(|r| row(r, cx)).collect();
            stack(&boxes, &[], cx, 0.25 * em, false)
        }
        MNode::Matrix { rows, col_jc } => {
            *prev = Some(Class::Ord);
            let ncols = rows.iter().map(Vec::len).max().unwrap_or(0);
            let cells: Vec<Vec<Bx>> = rows.iter().map(|r| r.iter().map(|c| row(c, cx)).collect()).collect();
            let col_w: Vec<f64> = (0..ncols).map(|c| cells.iter().filter_map(|r| r.get(c)).map(|b| b.w).fold(0.0, f64::max)).collect();
            let gap = 0.6 * em;
            let row_boxes: Vec<Bx> = cells
                .iter()
                .map(|r| {
                    let mut rb = Bx::default();
                    let mut x = 0.0;
                    for (c, cb) in r.iter().enumerate() {
                        let off = match col_jc.get(c).copied().unwrap_or_default() {
                            ColJc::Left => 0.0,
                            ColJc::Right => col_w[c] - cb.w,
                            ColJc::Center => (col_w[c] - cb.w) / 2.0,
                        };
                        rb.put(cb, x + off, 0.0);
                        x += col_w[c] + gap;
                    }
                    rb.w = (x - gap).max(0.0);
                    rb
                })
                .collect();
            stack(&row_boxes, &[], cx, 0.3 * em, true)
        }
        MNode::BorderBox { hide, e, .. } => {
            *prev = Some(Class::Ord);
            let eb = row(e, cx);
            let p = 0.12 * em;
            let mut b = Bx::default();
            b.put(&eb, p, 0.0);
            b.w = eb.w + 2.0 * p;
            let (t, bt) = (-(eb.a + p), eb.d + p);
            let edges = [((0.0, t), (b.w, t)), ((0.0, bt), (b.w, bt)), ((0.0, t), (0.0, bt)), ((b.w, t), (b.w, bt))];
            for (k, (p0, p1)) in edges.into_iter().enumerate() {
                if !hide[k] {
                    b.it.push(It::L { pts: vec![p0, p1], w: rule });
                }
            }
            b.a = b.a.max(-t + rule);
            b.d = b.d.max(bt + rule);
            b
        }
        MNode::Boxed { e } => row(e, cx),
        MNode::Phant { show, zero_wid, zero_asc, zero_desc, e } => {
            let eb = row(e, cx);
            let mut b = if *show { eb.clone() } else { Bx { w: eb.w, a: eb.a, d: eb.d, ..Default::default() } };
            if *zero_wid {
                b.w = 0.0;
            }
            if *zero_asc {
                b.a = 0.0;
            }
            if *zero_desc {
                b.d = 0.0;
            }
            b
        }
    }
}

/// Baris-baris bertumpuk, berpusat di sumbu matematika.
fn stack(rows: &[Bx], _align: &[f64], cx: Cx, gap: f64, centered: bool) -> Bx {
    let w = rows.iter().map(|r| r.w).fold(0.0, f64::max);
    let total: f64 = rows.iter().map(|r| r.a + r.d).sum::<f64>() + gap * rows.len().saturating_sub(1) as f64;
    let mut y = -cx.axis() - total / 2.0;
    let mut b = Bx { w, ..Default::default() };
    for r in rows {
        y += r.a;
        b.put(r, if centered { center(r, w) } else { 0.0 }, y);
        y += r.d + gap;
    }
    b
}

/// Ukuran huruf run rumus pertama yang menyebutkannya (pt).
pub fn run_size(nodes: &[MNode]) -> Option<f64> {
    fn walk(nodes: &[MNode]) -> Option<f32> {
        nodes.iter().find_map(|n| match n {
            MNode::Run(r) => r.size.filter(|s| *s > 0.0),
            MNode::Frac { num, den, .. } => walk(num).or_else(|| walk(den)),
            MNode::Script { base, sub, sup, .. } => walk(base).or_else(|| walk(sub)).or_else(|| walk(sup)),
            MNode::Rad { e, .. } | MNode::Acc { e, .. } | MNode::Bar { e, .. } | MNode::GroupChr { e, .. } | MNode::BorderBox { e, .. } | MNode::Boxed { e } | MNode::Phant { e, .. } => walk(e),
            MNode::Nary { e, sub, sup, .. } => walk(e).or_else(|| walk(sub)).or_else(|| walk(sup)),
            MNode::Delim { elems, .. } => elems.iter().find_map(|a| walk(a)),
            MNode::Func { name, e } => walk(name).or_else(|| walk(e)),
            MNode::Lim { e, lim, .. } => walk(e).or_else(|| walk(lim)),
            MNode::EqArr { rows } => rows.iter().find_map(|a| walk(a)),
            MNode::Matrix { rows, .. } => rows.iter().flatten().find_map(|a| walk(a)),
        })
    }
    walk(nodes).map(f64::from)
}

/// Rumus perlu tata letak 2D (bukan sekadar teks dengan sub/superskrip).
/// Rumus dengan struktur (skrip, pecahan, operator, kurung …) ditata sebagai rumus seperti di
/// Word; rumus yang hanya berupa teks (mis. satu variabel) tetap teks biasa.
pub fn needs_layout(nodes: &[MNode]) -> bool {
    nodes.iter().any(|n| match n {
        MNode::Run(_) => false,
        MNode::Frac { kind, .. } => !matches!(kind, FracKind::Linear),
        MNode::Boxed { e } => needs_layout(e),
        _ => true,
    })
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// SVG rumus dan ukurannya: (svg, lebar, tinggi di atas garis dasar, kedalaman di bawahnya), pt.
pub fn render(nodes: &[MNode], size: f64, display: bool, color: [u8; 3]) -> (Vec<u8>, f64, f64, f64) {
    let cx = Cx { base: size.max(1.0), level: 0, display };
    let mut b = row(nodes, cx);
    let pad = 0.06 * size;
    b.a += pad;
    b.d += pad;
    let (w, h) = (b.w.max(0.5), (b.a + b.d).max(0.5));
    let col = format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2]);
    let mut s = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.3}pt" height="{h:.3}pt" viewBox="0 {:.3} {w:.3} {h:.3}">"#,
        -b.a
    );
    for i in &b.it {
        match i {
            It::T { x, y, s: t, size, sx, sy } => {
                if (*sx - 1.0).abs() < 1e-6 && (*sy - 1.0).abs() < 1e-6 {
                    s.push_str(&format!(r#"<text x="{x:.3}" y="{y:.3}" font-family="Cambria Math" font-size="{size:.3}" fill="{col}" xml:space="preserve">{}</text>"#, esc(t)));
                } else {
                    s.push_str(&format!(
                        r#"<text transform="translate({x:.3} {y:.3}) scale({sx:.4} {sy:.4})" font-family="Cambria Math" font-size="{size:.3}" fill="{col}" xml:space="preserve">{}</text>"#,
                        esc(t)
                    ));
                }
            }
            It::R { x, y, w, h } => s.push_str(&format!(r#"<rect x="{x:.3}" y="{y:.3}" width="{w:.3}" height="{h:.3}" fill="{col}"/>"#)),
            It::L { pts, w } => {
                let d: Vec<String> = pts.iter().enumerate().map(|(k, (x, y))| format!("{}{x:.3} {y:.3}", if k == 0 { "M" } else { "L" })).collect();
                s.push_str(&format!(r#"<path d="{}" fill="none" stroke="{col}" stroke-width="{w:.3}" stroke-linejoin="round"/>"#, d.join(" ")));
            }
        }
    }
    s.push_str("</svg>");
    (s.into_bytes(), w, b.a, b.d)
}
