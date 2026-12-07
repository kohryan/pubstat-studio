//! Pemeriksa naskah (proofing) — dibangun dari kesalahan yang paling sering ditemukan pada
//! pemeriksaan publikasi BPS (lampiran pemantauan ARC 2026) dan Pedoman Pembuatan Publikasi 2023:
//!
//! - EYD pada judul (tabel, gambar, lampiran, bab, subbab): kata tugas huruf kecil (di, ke, dari,
//!   terhadap, antara, per, …), "Menurut" berhuruf kapital, kata ulang murni "Rata-Rata",
//!   kata ulang berimbuhan "Buah-buahan", tanpa kata "Tahun" sebelum tahun, koma sebelum tahun,
//!   "dan" untuk dua tahun, tanpa titik di akhir, satuan huruf kecil.
//! - Tanda baca naskah: en dash tanpa spasi untuk rentang (2021–2025), spasi ganda, spasi sebelum
//!   tanda baca, koma desimal, "non" serangkai, "Keterangan:" → "Catatan:", sumber diawali nama
//!   instansi ("Badan Pusat Statistik, …").
//! - Istilah asing dicetak miring (year-on-year, online, ready mix, …).
//! - Bahasa Inggris (publikasi dwibahasa): ejaan umum, a/an, kapitalisasi judul, BPS-Statistics.
//! - Isi tabel: nol mutlak "–", mendekati nol "~0", strip "-" → en dash, angka rata kanan.
//! - Halaman katalog: "Katalog:", "Nomor Publikasi", "21 cm x 29,7 cm", "xvi+102", "©BPS …".

use std::ops::Range;

use serde_json::{Value, json};
use tataletak_doc::StoryId;
use tataletak_engine::Session;

use crate::bps::STYLE_CHAPTER;
use crate::captions::{FIG_NUMBER, FIG_TITLE, NOTE, SOURCE, TABLE_NUMBER, TABLE_TITLE};

const SPACE_BEFORE_PUNCTUATION: &str = "Hapus spasi sebelum tanda baca";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    Judul,
    TandaBaca,
    IstilahAsing,
    Inggris,
    Tabel,
    Standar,
}

impl Category {
    pub const ALL: [Category; 6] = [Category::Judul, Category::TandaBaca, Category::IstilahAsing, Category::Inggris, Category::Tabel, Category::Standar];
    pub fn label(self) -> &'static str {
        match self {
            Category::Judul => "Judul (EYD)",
            Category::TandaBaca => "Ejaan & tanda baca",
            Category::IstilahAsing => "Istilah asing (miring)",
            Category::Inggris => "Bahasa Inggris",
            Category::Tabel => "Isi tabel",
            Category::Standar => "Standar BPS (katalog, sumber, catatan)",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fix {
    /// Ganti teks pada rentang.
    Replace(String),
    /// Cetak miring rentang.
    Italic,
    /// Rata kanan paragraf sel tabel.
    AlignRight,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Text { story: StoryId, range: Range<usize> },
    Cell { story: StoryId, table: u64, row: i64, col: i64, range: Range<usize> },
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub category: Category,
    pub message: String,
    /// Teks yang dipersoalkan.
    pub found: String,
    pub place: Place,
    pub fix: Option<Fix>,
    pub page: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub indonesian: bool,
    pub foreign: bool,
    pub english: bool,
    pub tables: bool,
    pub standard: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { indonesian: true, foreign: true, english: false, tables: true, standard: true }
    }
}

// ---------------------------------------------------------------------------------------------
// Kamus

/// Kata tugas yang ditulis kecil di judul (kecuali di awal): kata depan, kata sambung, partikel.
const FUNCTION_WORDS: &[&str] = &[
    "di", "ke", "dari", "dan", "atau", "yang", "untuk", "pada", "per", "dengan", "dalam", "oleh", "sebagai", "bagi", "tentang", "terhadap", "antara",
    "serta", "maupun", "karena", "kepada", "daripada", "tanpa", "sejak", "hingga", "sampai", "akan", "agar", "bahwa", "tetapi", "namun", "pun",
    "lah", "kah", "si", "sang", "para", "atas", "demi", "ala", "via", "versus", "vs",
];

/// Kata yang sering keliru ditulis kecil padahal kata utama (bukan kata tugas).
const CAPITALIZE: &[&str] = &["menurut"];

/// Satuan yang ditulis huruf kecil.
const UNITS: &[&str] = &[
    "persen", "rupiah", "ribu", "juta", "miliar", "triliun", "jiwa", "orang", "ton", "kg", "kilogram", "gram", "hektare", "ha", "km", "kilometer", "meter",
    "unit", "rumah", "tangga", "tahun", "bulan", "hari", "jam", "poin", "liter", "kuintal", "ekor", "buah", "batang", "lembar", "kapita", "per", "dolar",
];

/// Istilah asing yang lazim di publikasi BPS (dicetak miring).
const FOREIGN: &[&str] = &[
    "year-on-year", "year on year", "y-on-y", "yoy", "month-to-month", "month to month", "m-to-m", "mtm", "quarter-to-quarter", "q-to-q", "c-to-c",
    "year-to-date", "y-to-d", "ytd", "online", "offline", "daring", "smartphone", "gadget", "e-commerce", "e-money", "e-wallet", "website", "web",
    "software", "hardware", "ready mix", "awning", "real estate", "outlier", "outliers", "sampling", "cluster", "proxy", "trend", "sharing", "update",
    "upgrade", "download", "upload", "dashboard", "big data", "machine learning", "deep learning", "start-up", "startup", "fintech", "marketplace",
    "platform", "mobile banking", "internet banking", "cash", "cashless", "booking", "travel", "homestay", "check-in", "check out", "e-learning",
    "work from home", "wfh", "self employed", "own account worker", "casual worker", "unpaid family worker", "labour force", "labor force",
    "et al.", "et al", "ad hoc", "de facto", "de jure", "status quo", "vice versa", "per se", "a priori", "a posteriori", "ceteris paribus",
    "goodness of fit", "standard error", "relative standard error", "margin of error", "confidence interval", "weighted", "unweighted",
    "headline", "core inflation", "volatile food", "administered price", "supply", "demand", "output", "gap", "stunting", "wasting", "underweight",
    "dependency ratio", "sex ratio", "life expectancy", "gender", "gender gap", "smart city", "the", "free on board", "fob", "cif", "cost insurance freight",
];

/// Ejaan Inggris yang sering salah.
const EN_MISSPELL: &[(&str, &str)] = &[
    ("recieve", "receive"), ("seperate", "separate"), ("occured", "occurred"), ("goverment", "government"), ("enviroment", "environment"),
    ("accomodation", "accommodation"), ("definately", "definitely"), ("untill", "until"), ("wich", "which"), ("teh", "the"), ("thier", "their"),
    ("acheive", "achieve"), ("begining", "beginning"), ("buisness", "business"), ("calender", "calendar"), ("commited", "committed"),
    ("concious", "conscious"), ("existance", "existence"), ("independant", "independent"), ("occurence", "occurrence"), ("persue", "pursue"),
    ("publically", "publicly"), ("recomend", "recommend"), ("refered", "referred"), ("relevent", "relevant"), ("succesful", "successful"),
    ("tommorow", "tomorrow"), ("percentange", "percentage"), ("populaton", "population"), ("statistcs", "statistics"), ("inflaton", "inflation"),
    ("regencies/municipalities", "regencies/municipalities"),
];

const EN_SMALL: &[&str] = &["a", "an", "the", "and", "but", "or", "nor", "for", "of", "on", "in", "at", "to", "by", "from", "with", "as", "per", "vs"];
const EN_STOP: &[&str] = &["the", "of", "and", "in", "by", "to", "for", "with", "is", "are", "was", "were", "this", "that", "which", "province", "regency"];

// ---------------------------------------------------------------------------------------------
// Utilitas

fn is_title_style(style: &str) -> bool {
    if [TABLE_TITLE, FIG_TITLE, STYLE_CHAPTER, "Subbab 1", "Subbab 2"].contains(&style) {
        return true;
    }
    // Gaya dari IDML/templat lain: "Judul Tabel INA", "Judul Gambar ENG", "Sub Bab", "Bab", …
    let l = style.to_lowercase();
    (l.contains("judul") && !l.contains("kolom")) || l.contains("sub bab") || l.contains("subbab") || l == "bab" || l.contains("judul lampiran")
}

fn is_generated(style: &str) -> bool {
    style.starts_with("Daftar Isi") || style == crate::lists::LIST_ENTRY
}

/// Batas kata (byte) dalam `s`: (awal, akhir, kata).
fn words(s: &str) -> Vec<(usize, usize, &str)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in s.char_indices() {
        let w = c.is_alphanumeric() || c == '-' || c == '\'';
        match (w, start) {
            (true, None) => start = Some(i),
            (false, Some(st)) => {
                out.push((st, i, &s[st..i]));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(st) = start {
        out.push((st, s.len(), &s[st..]));
    }
    out
}

fn cap_first(w: &str) -> String {
    let mut c = w.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn is_upper_abbrev(w: &str) -> bool {
    let letters: Vec<char> = w.chars().filter(|c| c.is_alphabetic()).collect();
    letters.len() >= 2 && letters.iter().filter(|c| c.is_uppercase()).count() >= 2
}

fn is_english(s: &str) -> bool {
    let ws = words(s);
    if ws.len() < 4 {
        return false;
    }
    let hits = ws.iter().filter(|(_, _, w)| EN_STOP.contains(&w.to_lowercase().as_str())).count();
    hits * 6 >= ws.len()
}

/// Kapitalisasi judul menurut EYD. Mengembalikan judul yang benar (hanya kata yang berubah).
pub fn title_case_id(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut last = 0;
    let mut first = true;
    let mut paren = 0i32;
    let ws = words(title);
    for (st, en, w) in ws {
        // Hitung kedalaman kurung sebelum kata ini.
        paren += title[last..st].matches('(').count() as i32 - title[last..st].matches(')').count() as i32;
        out.push_str(&title[last..st]);
        last = en;
        let lower = w.to_lowercase();
        let fixed = if w.chars().next().is_some_and(|c| c.is_ascii_digit()) || is_upper_abbrev(w) {
            w.to_string()
        } else if paren > 0 {
            // Dalam kurung: satuan huruf kecil, selain itu biarkan.
            if UNITS.contains(&lower.as_str()) { lower.clone() } else { w.to_string() }
        } else if !first && (FUNCTION_WORDS.contains(&lower.as_str()) || EN_SMALL.contains(&lower.as_str())) {
            lower.clone()
        } else if let Some((a, b)) = w.split_once('-') {
            // Kata ulang: murni (sama) → keduanya kapital; berimbuhan/berubah → bagian kedua kecil.
            if a.eq_ignore_ascii_case(b) {
                format!("{}-{}", cap_first(&a.to_lowercase()), cap_first(&b.to_lowercase()))
            } else if b.chars().next().is_some_and(|c| c.is_lowercase() || c.is_uppercase()) && !is_upper_abbrev(b) && b.len() > 2 {
                // "Buah-buahan", "Sayur-mayur"; nama dengan tanda hubung (Toli-Toli) dibiarkan.
                if b.to_lowercase().starts_with(&a.to_lowercase()) || a.len() > 2 && b.len() > 2 && !b.to_lowercase().starts_with(&a.to_lowercase()[..1]) {
                    format!("{}-{}", cap_first(a), b.to_lowercase())
                } else {
                    w.to_string()
                }
            } else {
                w.to_string()
            }
        } else if CAPITALIZE.contains(&lower.as_str()) || w.chars().next().is_some_and(|c| c.is_lowercase()) {
            cap_first(w)
        } else {
            w.to_string()
        };
        out.push_str(&fixed);
        first = false;
    }
    out.push_str(&title[last..]);
    out
}

fn title_case_en(title: &str) -> String {
    let mut out = String::new();
    let mut last = 0;
    for (i, (st, en, w)) in words(title).into_iter().enumerate() {
        out.push_str(&title[last..st]);
        last = en;
        let lower = w.to_lowercase();
        let f = if is_upper_abbrev(w) || w.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            w.to_string()
        } else if i > 0 && EN_SMALL.contains(&lower.as_str()) {
            lower
        } else {
            cap_first(w)
        };
        out.push_str(&f);
    }
    out.push_str(&title[last..]);
    out
}

// ---------------------------------------------------------------------------------------------
// Pemeriksaan teks

struct Ctx<'a> {
    out: &'a mut Vec<Issue>,
    opts: Options,
    /// Sel tabel: spasi dipakai untuk perataan, aturan spasi dilewati.
    in_cell: bool,
}

impl Ctx<'_> {
    fn push(&mut self, category: Category, message: impl Into<String>, place: Place, found: &str, fix: Option<Fix>) {
        self.out.push(Issue { category, message: message.into(), found: found.to_string(), place, fix, page: String::new() });
    }
}

/// Periksa satu paragraf `text` (offset `base` dalam cerita/sel) bergaya `style`.
fn check_para(cx: &mut Ctx, text: &str, base: usize, style: &str, place: &dyn Fn(Range<usize>) -> Place, italic_at: &dyn Fn(usize) -> bool) {
    if text.trim().is_empty() || is_generated(style) {
        return;
    }
    let p = |r: Range<usize>| place(base + r.start..base + r.end);
    let english = is_english(text);

    if cx.opts.indonesian && !english {
        // Rentang tahun/angka dengan tanda hubung atau en dash berspasi → en dash rapat.
        let b = text.as_bytes();
        let mut i = 0;
        while i + 9 <= text.len() {
            if b[i..i + 4].iter().all(u8::is_ascii_digit) && (i == 0 || !b[i - 1].is_ascii_digit()) {
                let rest = &text[i + 4..];
                let trimmed = rest.trim_start();
                let sp1 = rest.len() - trimmed.len();
                for dash in ["-", "\u{2013}", "\u{2014}", "\u{2012}"] {
                    if let Some(after) = trimmed.strip_prefix(dash) {
                        let t2 = after.trim_start();
                        let sp2 = after.len() - t2.len();
                        let two_years_in_title = is_title_style(style) && t2.get(..4).and_then(|z| z.parse::<u32>().ok()) == text[i..i + 4].parse::<u32>().ok().map(|a| a + 1);
                        if !two_years_in_title && t2.len() >= 4 && t2.as_bytes()[..4].iter().all(u8::is_ascii_digit) && !t2.as_bytes().get(4).is_some_and(u8::is_ascii_digit) && (dash != "\u{2013}" || sp1 + sp2 > 0) {
                            let end = i + 4 + sp1 + dash.len() + sp2 + 4;
                            let a = &text[i..i + 4];
                            let z = &text[end - 4..end];
                            cx.push(Category::TandaBaca, "Rentang tahun/nilai memakai en dash (–) tanpa spasi", p(i..end), &text[i..end], Some(Fix::Replace(format!("{a}\u{2013}{z}"))));
                            i = end;
                        }
                        break;
                    }
                }
            }
            i += 1;
        }
        // Spasi ganda dan spasi sebelum tanda baca (bukan di sel tabel).
        let mut idx = if cx.in_cell { text.len() } else { 0 };
        while let Some(k) = text[idx..].find("  ") {
            let st = idx + k;
            let en = st + text[st..].chars().take_while(|c| *c == ' ').count();
            cx.push(Category::TandaBaca, "Spasi ganda", p(st..en), &text[st..en], Some(Fix::Replace(" ".into())));
            idx = en;
        }
        for punct in [" ,", " .", " ;", " :", " )"] {
            let mut idx = if cx.in_cell { text.len() } else { 0 };
            while let Some(k) = text[idx..].find(punct) {
                let st = idx + k;
                cx.push(Category::TandaBaca, SPACE_BEFORE_PUNCTUATION, p(st..st + punct.len()), punct, Some(Fix::Replace(punct.trim().into())));
                idx = st + punct.len();
            }
        }
        // Koma desimal (bahasa Indonesia): 12.5 persen → 12,5 persen.
        for (st, en, w) in words(text) {
            if let Some((a, d)) = w.split_once('.') {
                let _ = (a, d);
            }
            let _ = (st, en);
        }
        let mut idx = 0;
        while idx < text.len() {
            let Some(k) = text[idx..].find('.') else { break };
            let dot = idx + k;
            idx = dot + 1;
            let before: String = text[..dot].chars().rev().take_while(|c| c.is_ascii_digit()).collect();
            let after: String = text[dot + 1..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if before.is_empty() || after.is_empty() || after.len() == 3 || after.len() > 3 {
                continue;
            }
            let start = dot - before.len();
            let pre = text[..start].trim_end().to_lowercase();
            if ["tabel", "gambar", "lampiran", "bab", "subbab", "versi", "pasal", "ayat"].iter().any(|w| pre.ends_with(w)) {
                continue;
            }
            let tail = text[dot + 1 + after.len()..].trim_start().to_lowercase();
            if ["persen", "%", "juta", "ribu", "miliar", "triliun", "poin", "jiwa", "orang", "ton", "kg", "hektare", "rupiah"].iter().any(|u| tail.starts_with(u)) {
                let end = dot + 1 + after.len();
                cx.push(Category::TandaBaca, "Bahasa Indonesia memakai koma sebagai tanda desimal", p(start..end), &text[start..end], Some(Fix::Replace(format!("{},{}", before.chars().rev().collect::<String>(), after))));
            }
        }
        // "non" serangkai.
        for (st, en, w) in words(text) {
            let lw = w.to_lowercase();
            if lw == "non" {
                let rest = &text[en..];
                if let Some(next) = rest.strip_prefix(' ')
                    && let Some(nw) = words(next).first()
                    && nw.0 == 0
                    && nw.2.chars().next().is_some_and(char::is_lowercase)
                {
                    let end = en + 1 + nw.1;
                    let joined = format!("{w}{}", nw.2);
                    cx.push(Category::TandaBaca, "\"non\" ditulis serangkai dengan kata berikutnya", p(st..end), &text[st..end], Some(Fix::Replace(joined)));
                }
            }
        }
    }

    // Istilah asing → miring.
    if cx.opts.foreign && !english {
        let lower = text.to_lowercase();
        for term in FOREIGN {
            let mut idx = 0;
            while let Some(k) = lower[idx..].find(term) {
                let st = idx + k;
                let en = st + term.len();
                idx = en;
                let ok_l = st == 0 || !lower[..st].chars().next_back().is_some_and(|c| c.is_alphanumeric());
                let ok_r = en >= lower.len() || !lower[en..].chars().next().is_some_and(|c| c.is_alphanumeric() || c == '-');
                if !ok_l || !ok_r || (term.len() <= 3 && !text[st..en].chars().all(|c| !c.is_uppercase())) {
                    continue;
                }
                if *term == "the" {
                    continue;
                }
                if !italic_at(base + st) {
                    cx.push(Category::IstilahAsing, "Istilah asing dicetak miring", p(st..en), &text[st..en], Some(Fix::Italic));
                }
            }
        }
    }

    // Bahasa Inggris.
    if cx.opts.english && english {
        let lower = text.to_lowercase();
        for (bad, good) in EN_MISSPELL {
            for (st, en, w) in words(text) {
                if w.to_lowercase() == *bad && bad != good {
                    cx.push(Category::Inggris, format!("Ejaan: \"{good}\""), p(st..en), w, Some(Fix::Replace(good.to_string())));
                }
            }
        }
        let ws = words(text);
        for pair in ws.windows(2) {
            let (st, _, a) = pair[0];
            let (_, _, b) = pair[1];
            let starts_vowel = b.chars().next().is_some_and(|c| "aeiouAEIOU".contains(c));
            let exceptions = ["uni", "use", "usu", "one", "eur", "uti", "ubi"];
            let bl = b.to_lowercase();
            if a == "a" && starts_vowel && !exceptions.iter().any(|e| bl.starts_with(e)) {
                cx.push(Category::Inggris, "Pakai \"an\" sebelum bunyi vokal", p(st..st + 1), a, Some(Fix::Replace("an".into())));
            }
        }
        if lower.contains("bps statistics") || lower.contains("bps - statistics") {
            let k = lower.find("bps statistics").or_else(|| lower.find("bps - statistics")).unwrap_or(0);
            let len = if lower[k..].starts_with("bps statistics") { 14 } else { 16 };
            cx.push(Category::Inggris, "Penulisan resmi: \"BPS-Statistics\"", p(k..k + len), &text[k..k + len], Some(Fix::Replace("BPS-Statistics".into())));
        }
        if is_title_style(style) {
            let t = title_case_en(text.trim_end());
            if t != text.trim_end() {
                cx.push(Category::Inggris, "Judul bahasa Inggris: kapital di setiap kata utama", p(0..text.trim_end().len()), text.trim_end(), Some(Fix::Replace(t)));
            }
        }
    }

    // Judul (tabel, gambar, lampiran, bab, subbab).
    if cx.opts.indonesian && is_title_style(style) && !english {
        // Bagian judul: sesudah tab nomor ("Tabel 1.1⇥Judul") atau nomor subbab ("1.1 Judul").
        let (off, title) = match text.find('\t') {
            Some(t) => (t + 1, &text[t + 1..]),
            None => (0, text),
        };
        let title_end = title.trim_end().len();
        let t = &title[..title_end];
        // Nomor subbab/judul tanpa titik di akhir: "1.1. Judul" → "1.1 Judul".
        let lead: String = t.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        if lead.len() > 1 && lead.ends_with('.') && lead.contains(|c: char| c.is_ascii_digit()) {
            let n = lead.len();
            cx.push(Category::Judul, "Nomor tidak diakhiri titik", p(off..off + n), &t[..n], Some(Fix::Replace(lead.trim_end_matches('.').to_string())));
        }
        if text[..off].trim_end().ends_with('.') && off > 0 {
            let num_end = text[..off].trim_end().len();
            cx.push(Category::Judul, "Nomor bab/tabel/gambar tidak diakhiri titik", p(num_end - 1..num_end), ".", Some(Fix::Replace(String::new())));
        }
        if t.ends_with('.') && !t.ends_with("..") {
            cx.push(Category::Judul, "Judul tidak diakhiri titik", p(off + title_end - 1..off + title_end), ".", Some(Fix::Replace(String::new())));
        }
        // "Tahun 2025" → ", 2025".
        for kw in [" Tahun ", " tahun "] {
            if let Some(k) = t.find(kw) {
                let after = &t[k + kw.len()..];
                if after.len() >= 4 && after.as_bytes()[..4].iter().all(u8::is_ascii_digit) {
                    let comma = t[..k].ends_with(',');
                    let st = if comma { k - 1 } else { k };
                    cx.push(Category::Judul, "Tanpa kata \"Tahun\": cukup koma sebelum tahun", p(off + st..off + k + kw.len()), &t[st..k + kw.len()], Some(Fix::Replace(", ".into())));
                }
            }
        }
        // Dua tahun → "dan".
        let bytes = t.as_bytes();
        for i in 0..t.len().saturating_sub(8) {
            if !t.is_char_boundary(i) || i + 9 > t.len() || !t.is_char_boundary(i + 4) {
                continue;
            }
            if bytes[i..i + 4].iter().all(u8::is_ascii_digit) && (i == 0 || !bytes[i - 1].is_ascii_digit()) {
                let rest = &t[i + 4..];
                for dash in ["\u{2013}", "-"] {
                    if let Some(after) = rest.strip_prefix(dash)
                        && after.len() >= 4
                        && after.as_bytes()[..4].iter().all(u8::is_ascii_digit)
                        && !after.as_bytes().get(4).is_some_and(u8::is_ascii_digit)
                    {
                        let a: u32 = t[i..i + 4].parse().unwrap_or(0);
                        let z: u32 = after[..4].parse().unwrap_or(0);
                        if z == a + 1 {
                            let end = i + 4 + dash.len() + 4;
                            cx.push(Category::Judul, "Dua tahun ditulis dengan \"dan\" (rentang untuk lebih dari dua tahun)", p(off + i..off + end), &t[i..end], Some(Fix::Replace(format!("{a} dan {z}"))));
                        }
                    }
                }
            }
        }
        // Kapitalisasi EYD.
        let fixed = title_case_id(t);
        if fixed != t {
            // Laporkan per kata yang berubah.
            let a = words(t);
            let b = words(&fixed);
            for ((st, en, w1), (_, _, w2)) in a.iter().zip(b.iter()) {
                if w1 != w2 {
                    let why = if FUNCTION_WORDS.contains(&w2.as_ref()) {
                        format!("\"{w2}\" adalah kata tugas: huruf kecil di judul")
                    } else if w2.contains('-') {
                        format!("Kata ulang di judul: \"{w2}\"")
                    } else if UNITS.contains(&w2.as_ref()) {
                        "Satuan ditulis huruf kecil".to_string()
                    } else {
                        format!("Huruf awal kata utama di judul kapital: \"{w2}\"")
                    };
                    cx.push(Category::Judul, why, p(off + st..off + en), w1, Some(Fix::Replace(w2.to_string())));
                }
            }
        }
    }

    // Catatan & sumber (standar BPS).
    if cx.opts.standard {
        let tl = text.trim_start();
        let lead = text.len() - tl.len();
        if let Some(rest) = tl.strip_prefix("Keterangan:").or_else(|| tl.strip_prefix("Keterangan :")) {
            let n = tl.len() - rest.len();
            cx.push(Category::Standar, "Penjelasan di bawah tabel/gambar diawali \"Catatan:\"", p(lead..lead + n), &tl[..n], Some(Fix::Replace("Catatan:".into())));
        }
        if let Some(rest) = tl.strip_prefix("Sumber:").or_else(|| tl.strip_prefix("Sumber :")) {
            let n = tl.len() - rest.len();
            let r = rest.trim_start();
            let at = lead + n + (rest.len() - r.len());
            if r.starts_with("BPS") && !r.starts_with("BPS-") {
                cx.push(Category::Standar, "Sumber diawali nama instansi lengkap: \"Badan Pusat Statistik\"", p(at..at + 3), "BPS", Some(Fix::Replace("Badan Pusat Statistik".into())));
            } else {
                let lr = r.to_lowercase();
                let activity_first = ["survei", "susenas", "sakernas", "sensus", "pendataan", "podes", "sp20", "st20", "se20", "hasil "].iter().any(|w| lr.starts_with(w));
                if activity_first {
                    cx.push(Category::Standar, "Sumber: sebutkan instansi lebih dulu, lalu kegiatan (\"Badan Pusat Statistik, …\")", p(at..at), "", Some(Fix::Replace("Badan Pusat Statistik, ".into())));
                }
            }
            if style != SOURCE && style != NOTE {
                let _ = 0;
            }
        }
        // Katalog dan halaman pendahuluan.
        for (bad, good, msg) in [
            ("Katalog BPS:", "Katalog:", "Komponen katalog tanpa kata \"BPS\""),
            ("No. Publikasi", "Nomor Publikasi", "\"Nomor Publikasi\" tidak disingkat"),
            ("Desain Kover", "Pembuat Kover", "Komponen yang benar: \"Pembuat Kover\""),
            ("Ilustrasi Kover", "Sumber Ilustrasi", "Komponen yang benar: \"Sumber Ilustrasi\""),
            ("Diterbitkan Oleh", "Penerbit", "Komponen yang benar: \"Penerbit\""),
            ("Diterbitkan oleh", "Penerbit", "Komponen yang benar: \"Penerbit\""),
            ("© ", "©", "Ikon © ditulis tanpa spasi"),
        ] {
            let mut idx = 0;
            while let Some(k) = text[idx..].find(bad) {
                let st = idx + k;
                cx.push(Category::Standar, msg, p(st..st + bad.len()), bad, Some(Fix::Replace(good.into())));
                idx = st + bad.len();
            }
        }
        if let Some(k) = text.find("ISSN:")
            && !text.contains("Katalog")
        {
            cx.push(Category::Standar, "Penulisan ISSN tanpa titik dua (kover, judul utama, tim penyusun, daftar isi)", p(k..k + 5), "ISSN:", Some(Fix::Replace("ISSN".into())));
        }
        // Jumlah halaman "xvi + 102" → "xvi+102".
        if let Some(k) = text.find(" + ")
            && text[..k].chars().last().is_some_and(|c| "ivxlcdm".contains(c))
        {
            cx.push(Category::Standar, "Jumlah halaman tanpa spasi di sekitar \"+\"", p(k..k + 3), " + ", Some(Fix::Replace("+".into())));
        }
        // Ukuran buku "21 x 29,7 cm" → "21 cm x 29,7 cm".
        if let Some(k) = text.find("Ukuran Buku") {
            let seg = &text[k..];
            if let Some(x) = seg.find(" x ").or_else(|| seg.find("x")) {
                let before = seg[..x].trim_end();
                if !before.ends_with("cm") && before.chars().last().is_some_and(|c| c.is_ascii_digit()) {
                    let at = k + before.len();
                    cx.push(Category::Standar, "Ukuran buku: satuan di kedua sisi (\"21 cm x 29,7 cm\")", p(at..at), "", Some(Fix::Replace(" cm".into())));
                }
            }
        }
        // Tanda bintang hanya untuk angka sementara.
        if (style == NOTE || style == SOURCE || style == TABLE_TITLE || style == FIG_TITLE) && text.contains('*') && !text.to_lowercase().contains("sementara") {
            let k = text.find('*').unwrap_or(0);
            cx.push(Category::Standar, "Tanda bintang (*) hanya untuk angka sementara; gunakan superskrip angka/huruf", p(k..k + 1), "*", None);
        }
    }
}

/// Periksa isi sel tabel bernomor/data.
fn check_cell(cx: &mut Ctx, text: &str, place: Place, header: bool, align_right: bool) {
    if !cx.opts.tables || header {
        return;
    }
    let t = text.trim();
    if t.is_empty() {
        return;
    }
    let numeric = t.chars().all(|c| c.is_ascii_digit() || ",.-–~ %".contains(c)) && t.chars().any(|c| c.is_ascii_digit() || c == '-' || c == '–');
    if t == "-" {
        cx.push(Category::Tabel, "Nol mutlak/tidak ada ditulis en dash (–)", place.clone(), t, Some(Fix::Replace("\u{2013}".into())));
    } else if t.chars().all(|c| c == '0' || c == ',' || c == '.') && t.contains('0') && t.len() > 1 {
        cx.push(Category::Tabel, "Nilai nol: \"–\" bila nol mutlak, \"~0\" bila mendekati nol (bukan 0,00)", place.clone(), t, None);
    }
    if numeric && !align_right {
        cx.push(Category::Tabel, "Isi tabel berupa angka/simbol rata kanan", place, t, Some(Fix::AlignRight));
    }
}

// ---------------------------------------------------------------------------------------------

/// Halaman fisik (indeks) tempat posisi `pos` cerita `sid` tersusun.
pub fn page_index(s: &Session, sid: StoryId, pos: usize) -> Option<usize> {
    let st = s.active()?;
    let d = &st.doc;
    let cs = s.cache.get(d, sid, None);
    let (fi, ..) = tataletak_compose::caret(&cs, pos)?;
    let ft = cs.frames.get(fi)?;
    let loc = d.find(ft.frame)?;
    let tataletak_doc::SpreadRef::Doc(si) = loc.spread else { return None };
    let item = d.item(ft.frame)?;
    Some(d.first_page_of_spread(si) + d.spreads[si].page_at_x(item.bounds().center().x).unwrap_or(0))
}

/// Tampilkan temuan: lompat ke halamannya dan sorot teksnya (teks biasa) di kanvas.
pub fn reveal(app: &mut crate::app::Studio, i: &Issue) -> bool {
    let (story, pos) = match &i.place {
        Place::Text { story, range } => (*story, range.start),
        Place::Cell { story, .. } => {
            let pos = app.session.active().and_then(|st| st.doc.stories.get(story)).map_or(0, |st| st.text.find('\u{E000}').unwrap_or(0));
            (*story, pos)
        }
    };
    let Some(abs) = page_index(&app.session, story, pos) else { return false };
    let Some(doc) = app.session.active().map(|st| st.doc.clone()) else { return false };
    let layout = app.session.layout();
    let Some(r) = layout.page_rect(&doc, abs) else { return false };
    app.canvas.show_rect(r);
    if let Place::Text { story, range } = &i.place {
        // Sorot teks yang dipersoalkan (seperti Find/Change di InDesign).
        let _ = app.session.execute("text.select", &serde_json::json!({ "story": story.0, "anchor": range.start, "focus": range.end }));
    }
    true
}

/// Nama halaman tempat posisi `pos` cerita `sid` tersusun.
fn page_of(s: &Session, sid: StoryId, pos: usize) -> String {
    let Some(st) = s.active() else { return String::new() };
    let d = &st.doc;
    let cs = s.cache.get(d, sid, None);
    let Some((fi, ..)) = tataletak_compose::caret(&cs, pos) else { return "berlebih".into() };
    let Some(ft) = cs.frames.get(fi) else { return String::new() };
    let Some(loc) = d.find(ft.frame) else { return String::new() };
    let tataletak_doc::SpreadRef::Doc(si) = loc.spread else { return "induk".into() };
    let Some(item) = d.item(ft.frame) else { return String::new() };
    let abs = d.first_page_of_spread(si) + d.spreads[si].page_at_x(item.bounds().center().x).unwrap_or(0);
    let name = d.page_name(abs);
    if name.is_empty() { format!("hlm. fisik {}", abs + 1) } else { name }
}

fn pages_with_aligned_spacing(s: &Session) -> Vec<bool> {
    use crate::lists::{HEAD_APPENDIX, HEAD_FIGURES, HEAD_TABLES, HEAD_TOC};
    const HEADINGS: [&str; 4] = [HEAD_TOC, HEAD_TABLES, HEAD_FIGURES, HEAD_APPENDIX];
    const ENTRY_PREFIXES: [&str; 3] = ["tabel", "gambar", "lampiran"];

    #[derive(Clone, Default)]
    struct PageMarks {
        list: [bool; 4],
        entries: [usize; 3],
        leaders: bool,
        catalog: bool,
        catalog_label: bool,
        publication_label: bool,
    }

    let Some(st) = s.active() else { return Vec::new() };
    let doc = &st.doc;
    let mut pages = vec![PageMarks::default(); doc.page_count()];
    for (page, marks) in pages.iter_mut().enumerate() {
        if let Some(section) = doc.section_of(page) {
            let marker = section.marker.trim();
            marks.catalog = marker.eq_ignore_ascii_case("Katalog") || marker.eq_ignore_ascii_case("Halaman Katalog");
            if let Some(kind) = HEADINGS.iter().position(|heading| marker.eq_ignore_ascii_case(heading)) {
                marks.list[kind] = true;
            }
        }
    }
    for story in doc.stories.values() {
        for range in story.para_ranges() {
            let text = story.text[range.clone()].trim();
            let heading = HEADINGS.iter().position(|heading| text.eq_ignore_ascii_case(heading));
            let label = text.split_once(':').map_or(text, |(label, _)| label).trim();
            let catalog = text.eq_ignore_ascii_case("Halaman Katalog");
            let catalog_label = ["Katalog", "Katalog BPS"].iter().any(|name| label.eq_ignore_ascii_case(name));
            let publication_label = ["Nomor Publikasi", "No. Publikasi", "Ukuran Buku", "Jumlah Halaman"].iter().any(|name| label.eq_ignore_ascii_case(name));
            let leaders = text.contains("....") || text.contains("……");
            let mut tokens = text.split_whitespace();
            let entry = tokens.next().zip(tokens.next())
                .filter(|(_, number)| number.starts_with(|ch: char| ch.is_ascii_digit()))
                .and_then(|(prefix, _)| ENTRY_PREFIXES.iter().position(|word| prefix.eq_ignore_ascii_case(word)));
            if !(catalog || catalog_label || publication_label || leaders || heading.is_some() || entry.is_some()) {
                continue;
            }
            let Some(marks) = page_index(s, story.id, range.start).and_then(|page| pages.get_mut(page)) else { continue };
            if let Some(heading) = heading {
                marks.list[heading] = true;
            }
            if let Some(entry) = entry {
                marks.entries[entry] += 1;
            }
            marks.catalog |= catalog;
            marks.catalog_label |= catalog_label;
            marks.publication_label |= publication_label;
            marks.leaders |= leaders;
        }
    }
    let mut lists = [false; 4];
    pages.into_iter().map(|marks| {
        let has_heading = marks.list.iter().any(|listed| *listed);
        if has_heading {
            lists = marks.list;
        } else if !marks.leaders && !marks.entries.iter().zip(&lists[1..]).any(|(count, listed)| *listed && *count >= 2) {
            lists = [false; 4];
        }
        lists.iter().any(|listed| *listed) || marks.catalog || (marks.catalog_label && marks.publication_label)
    }).collect()
}

/// Jalankan semua pemeriksaan pada dokumen aktif.
pub fn check(s: &mut Session, opts: Options) -> Vec<Issue> {
    let mut out = Vec::new();
    let Some(st) = s.active() else { return out };
    let doc = st.doc.clone();
    let mut cx = Ctx { out: &mut out, opts, in_cell: false };
    let italic = |story: &tataletak_doc::Story, pos: usize| -> bool {
        let pi = story.para_at(pos);
        let pf = story.paras.get(pi).cloned().unwrap_or_default();
        let (_, cp) = doc.styles.resolve_para(&pf);
        let ch = doc.styles.resolve_char(&cp, story.char_format_of(pos));
        crate::selinfo::is_italic(&ch.font_style)
    };
    for (sid, story) in &doc.stories {
        for (pi, r) in story.para_ranges().into_iter().enumerate() {
            let style = story.paras.get(pi).map(|p| p.style.clone()).unwrap_or_default();
            let text: String = story.text[r.clone()].to_string();
            // Penanda objek/variabel (U+E000…) tidak diperiksa sebagai teks.
            if text.chars().all(|c| ('\u{E000}'..='\u{E1FF}').contains(&c) || c.is_whitespace()) {
                continue;
            }
            let sid = *sid;
            let place = move |rr: Range<usize>| Place::Text { story: sid, range: rr };
            let it = |pos: usize| italic(story, pos);
            check_para(&mut cx, &text, r.start, &style, &place, &it);
        }
        // Sel tabel.
        for (tid, table) in &story.tables {
            let ncols = table.columns.len().max(1);
            let header_rows = table.rows.iter().take_while(|r| format!("{:?}", r.kind).to_lowercase().contains("header")).count();
            for (ci, cell) in table.cells.iter().enumerate() {
                let (row, col) = ((ci / ncols) as i64, (ci % ncols) as i64);
                let ctext = cell.text.text.clone();
                let pf = cell.text.paras.first().cloned().unwrap_or_default();
                let (pp, _) = doc.styles.resolve_para(&pf);
                let right = matches!(pp.align, tataletak_doc::Align::Right);
                let place = Place::Cell { story: *sid, table: *tid, row, col, range: 0..ctext.len() };
                check_cell(&mut cx, &ctext, place, (row as usize) < header_rows + 1, right);
                // Teks sel juga diperiksa ejaan/istilah asing (judul kolom, stub).
                let cs = *sid;
                let t = *tid;
                let p2 = move |rr: Range<usize>| Place::Cell { story: cs, table: t, row, col, range: rr };
                let it = |pos: usize| italic(&cell.text, pos);
                let mut sub = Ctx { out: cx.out, opts: Options { standard: false, ..opts }, in_cell: true };
                check_para(&mut sub, &ctext, 0, "", &p2, &it);
            }
        }
    }
    drop(cx);
    if out.iter().any(|i| i.message == SPACE_BEFORE_PUNCTUATION) {
        let protected = pages_with_aligned_spacing(s);
        out.retain(|i| {
            let Place::Text { story, range } = &i.place else { return true };
            i.message != SPACE_BEFORE_PUNCTUATION
                || !page_index(s, *story, range.start).and_then(|p| protected.get(p)).copied().unwrap_or(false)
        });
    }
    // Nomor halaman untuk setiap temuan.
    for i in &mut out {
        i.page = match &i.place {
            Place::Text { story, range } => page_of(s, *story, range.start),
            Place::Cell { story, .. } => {
                let pos = s.active().and_then(|st| st.doc.stories.get(story)).map_or(0, |st| st.text.find('\u{E000}').unwrap_or(0));
                page_of(s, *story, pos)
            }
        };
    }
    out.sort_by(|a, b| a.category.cmp(&b.category));
    out
}

fn run(s: &mut Session, id: &str, p: Value) -> Result<Value, String> {
    s.execute(id, &p).map_err(|e| format!("{id}: {e}"))
}

/// Terapkan perbaikan satu temuan.
pub fn apply(s: &mut Session, issue: &Issue) -> Result<(), String> {
    let Some(fix) = &issue.fix else { return Err("Temuan ini perlu diperbaiki manual.".into()) };
    match (&issue.place, fix) {
        (Place::Text { story, range }, Fix::Replace(t)) => {
            run(s, "text.select", json!({ "story": story.0, "anchor": range.start, "focus": range.end }))?;
            if range.is_empty() {
                run(s, "text.insert", json!({ "text": t, "raw": true }))?;
            } else if t.is_empty() {
                run(s, "edit.clear", json!({}))?;
            } else {
                run(s, "text.insert", json!({ "text": t, "raw": true }))?;
            }
        }
        (Place::Text { story, range }, Fix::Italic) => {
            run(s, "text.select", json!({ "story": story.0, "anchor": range.start, "focus": range.end }))?;
            ensure_foreign_style(s);
            run(s, "style.character.apply", json!({ "name": FOREIGN_STYLE }))?;
        }
        (Place::Cell { story, table, row, col, range }, fix) => {
            let cell = |extra: Value| {
                let mut p = json!({ "story": story.0, "table": table, "rows": [row, row], "cols": [col, col] });
                if let (Some(o), Some(e)) = (p.as_object_mut(), extra.as_object()) {
                    o.extend(e.clone());
                }
                p
            };
            match fix {
                Fix::Replace(t) => {
                    let cur = s
                        .active()
                        .and_then(|st| st.doc.stories.get(story))
                        .and_then(|sto| sto.tables.get(table))
                        .and_then(|tb| tb.cells.get(*row as usize * tb.columns.len() + *col as usize).map(|c| c.text.text.clone()))
                        .unwrap_or_default();
                    let mut new = cur.clone();
                    if range.end <= new.len() {
                        new.replace_range(range.clone(), t);
                    }
                    run(s, "table.setCell", cell(json!({ "text": new })))?;
                }
                Fix::AlignRight => {
                    run(s, "table.select", cell(json!({})))?;
                    run(s, "type.para", json!({ "attrs": { "align": "right" } }))?;
                }
                Fix::Italic => {
                    run(s, "table.select", cell(json!({})))?;
                    run(s, "type.char", json!({ "attrs": { "fontStyle": "Italic" } }))?;
                }
            }
        }
        _ => return Err("Perbaikan tidak didukung.".into()),
    }
    let _ = run(s, "edit.deselectAll", json!({}));
    Ok(())
}

pub const FOREIGN_STYLE: &str = "Istilah Asing";

fn ensure_foreign_style(s: &mut Session) {
    let has = s.active().is_some_and(|st| st.doc.styles.character.iter().any(|c| c.name == FOREIGN_STYLE));
    if !has {
        let _ = run(s, "style.character.create", json!({ "name": FOREIGN_STYLE, "chars": { "fontStyle": "Italic" } }));
    }
}

/// Perbaiki semua temuan yang punya perbaikan otomatis (dari belakang agar posisi tetap sah).
pub fn apply_all(s: &mut Session, issues: &[Issue]) -> usize {
    let mut list: Vec<&Issue> = issues.iter().filter(|i| i.fix.is_some()).collect();
    list.sort_by(|a, b| {
        let key = |i: &Issue| match &i.place {
            Place::Text { story, range } => (story.0, 0u64, range.start),
            Place::Cell { story, table, row, col, range } => (story.0, *table * 100_000 + (*row as u64) * 1000 + *col as u64, range.start),
        };
        key(b).cmp(&key(a))
    });
    let mut n = 0;
    let mut last: Option<Place> = None;
    for i in list {
        // Rentang tumpang tindih dengan perbaikan sebelumnya: lewati (diperiksa ulang nanti).
        if let (Some(Place::Text { story: s0, range: r0 }), Place::Text { story, range }) = (&last, &i.place)
            && s0 == story
            && range.end > r0.start
        {
            continue;
        }
        if apply(s, i).is_ok() {
            n += 1;
            last = Some(i.place.clone());
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eyd_title_case_follows_review_notes() {
        assert_eq!(title_case_id("Rata-rata Upah Buruh Menurut Kabupaten/Kota Di Jawa Timur"), "Rata-Rata Upah Buruh Menurut Kabupaten/Kota di Jawa Timur");
        assert_eq!(title_case_id("Inflasi Terhadap Bulan Sebelumnya menurut Kelompok"), "Inflasi terhadap Bulan Sebelumnya Menurut Kelompok");
        assert_eq!(title_case_id("Perbandingan Antara Kota Dan Kabupaten"), "Perbandingan antara Kota dan Kabupaten");
        assert_eq!(title_case_id("Produksi Buah-Buahan Menurut Jenis (Ton), 2025"), "Produksi Buah-Buahan Menurut Jenis (ton), 2025");
        assert_eq!(title_case_id("Pengeluaran Per Kapita (Ribu Rupiah)"), "Pengeluaran per Kapita (ribu rupiah)");
        assert_eq!(title_case_id("Tingkat Pengangguran Terbuka (TPT)"), "Tingkat Pengangguran Terbuka (TPT)");
    }

    fn issues(text: &str, style: &str, opts: Options) -> Vec<Issue> {
        let mut out = Vec::new();
        let mut cx = Ctx { out: &mut out, opts, in_cell: false };
        let place = |r: Range<usize>| Place::Text { story: StoryId(1), range: r };
        check_para(&mut cx, text, 0, style, &place, &|_| false);
        out
    }

    #[test]
    fn prose_and_caption_rules() {
        let o = Options::default();
        let i = issues("Seperti tertuang dalam RPJMN 2020-2024 bahwa  pembangunan naik 12.5 persen secara year-on-year .", "Isi Teks", o);
        let msgs: Vec<_> = i.iter().map(|x| (x.found.clone(), x.fix.clone())).collect();
        eprintln!("{msgs:?}");
        assert!(i.iter().any(|x| x.fix == Some(Fix::Replace("2020\u{2013}2024".into()))));
        assert!(i.iter().any(|x| x.message.contains("Spasi ganda")));
        assert!(i.iter().any(|x| x.fix == Some(Fix::Replace("12,5".into()))));
        assert!(i.iter().any(|x| x.found == "year-on-year" && x.fix == Some(Fix::Italic)));
        assert!(i.iter().any(|x| x.found == " ."));
        let t = issues("Tabel 1.1.\tJumlah Penduduk Tahun 2024-2025.", TABLE_TITLE, o);
        eprintln!("{:?}", t.iter().map(|x| (&x.message, &x.found)).collect::<Vec<_>>());
        assert!(t.iter().any(|x| x.message.contains("Nomor bab/tabel/gambar")));
        assert!(t.iter().any(|x| x.message.contains("\"Tahun\"")));
        assert!(t.iter().any(|x| x.fix == Some(Fix::Replace("2024 dan 2025".into()))));
        assert!(t.iter().any(|x| x.message.contains("tidak diakhiri titik")));
        let s = issues("Sumber: BPS, Susenas Maret", SOURCE, o);
        assert!(s.iter().any(|x| x.fix == Some(Fix::Replace("Badan Pusat Statistik".into()))));
        let k = issues("Keterangan: angka sementara", NOTE, o);
        assert!(k.iter().any(|x| x.fix == Some(Fix::Replace("Catatan:".into()))));
        let n = issues("Hasil hutan non kayu meningkat", "Isi Teks", o);
        assert!(n.iter().any(|x| x.fix == Some(Fix::Replace("nonkayu".into()))));
    }

    #[test]
    fn idml_style_names_are_checked_as_titles() {
        let o = Options::default();
        let i = issues("1.2\tPersentase Luas Wilayah Terhadap Luas Provinsi menurut Kabupaten/Kota", "Judul Gambar INA", o);
        assert!(i.iter().any(|x| x.fix == Some(Fix::Replace("terhadap".into()))), "{:?}", i.iter().map(|x| &x.found).collect::<Vec<_>>());
        assert!(i.iter().any(|x| x.fix == Some(Fix::Replace("Menurut".into()))));
        assert!(issues("(1)", "judul kolom", o).is_empty());
        let b = issues("1.\tGeografi dan Iklim", "Bab", o);
        assert!(b.iter().any(|x| x.message.contains("tidak diakhiri titik")), "{:?}", b.iter().map(|x| &x.message).collect::<Vec<_>>());
    }

    #[test]
    fn english_rules() {
        let o = Options { english: true, ..Options::default() };
        let i = issues("This is a estimate of the population in the province by BPS Statistics of Jawa Timur.", "Isi Teks", o);
        assert!(i.iter().any(|x| x.fix == Some(Fix::Replace("an".into()))));
        assert!(i.iter().any(|x| x.fix == Some(Fix::Replace("BPS-Statistics".into()))));
        let t = issues("Population of the Province by regency and sex", TABLE_TITLE, o);
        assert!(t.iter().any(|x| x.fix == Some(Fix::Replace("Population of the Province by Regency and Sex".into()))));
    }
}

#[cfg(test)]
mod end_to_end {
    use super::*;

    #[test]
    fn spacing_fixes_skip_catalog_and_list_pages() {
        let pages = [
            "Katalog\t : 4103008.35\nNomor Publikasi\t : 35000.26010",
            "DAFTAR ISI\nKata Pengantar\t ........ iii",
            "BAB V\t ........ 45",
            "Naskah biasa .",
            "DAFTAR TABEL\nTabel 1.1\t ........ 5",
            "DAFTAR GAMBAR\nGambar 1.1\t ........ 5",
            "Gambar 1.2 Keterangan\t .\nGambar 1.3 Keterangan\t .",
            "DAFTAR LAMPIRAN\nLampiran 1\t ........ 9",
            "Naskah lain .",
        ];
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 640, "pages": pages.len(), "facingPages": false})).unwrap();
        for (spread, text) in pages.iter().enumerate() {
            s.execute("frame.create", &json!({"spread": spread, "rect": [40, 50, 350, 440], "content": "text", "text": text})).unwrap();
        }
        let mut issues: Vec<_> = check(&mut s, Options::default()).into_iter().filter(|i| i.message == SPACE_BEFORE_PUNCTUATION).collect();
        issues.sort_by(|a, b| a.page.cmp(&b.page));
        assert_eq!(issues.iter().map(|i| i.page.as_str()).collect::<Vec<_>>(), ["4", "9"]);
        assert_eq!(apply_all(&mut s, &issues), 2);
        let doc = &s.active().unwrap().doc;
        for index in [0, 1, 2, 4, 5, 6, 7] {
            assert!(doc.stories.values().any(|story| story.text == pages[index]));
        }
    }

    #[test]
    fn pemuda_pdf_keeps_table_numbers_and_layout_spacing() {
        let Some(home) = std::env::var_os("HOME") else { return };
        let path = std::path::PathBuf::from(home).join("Downloads/27.11 Perbaikan Diseminasi Statistik Pemuda 2025.pdf");
        if !path.is_file() {
            return;
        }
        crate::fonts::register();
        let mut s = Session::new();
        let imported = crate::pdf::open(&mut s, &path).unwrap();
        assert_eq!(imported.pages, 134);
        let doc = &s.active().unwrap().doc;
        let texts: Vec<_> = doc.stories.values().filter(|story| page_index(&s, story.id, 0) == Some(120))
            .map(|story| story.text.replace(['–', '—', '─'], "-").replace(char::is_whitespace, ""))
            .collect();
        for label in ["16-18", "19-24", "25-30", "(1)", "(2)", "(3)", "(4)"] {
            assert!(texts.iter().any(|text| text.contains(label)), "label {label} hilang dari Lampiran 3: {texts:?}");
        }
        let protected = pages_with_aligned_spacing(&s);
        for page in [4, 9, 10, 11, 13, 14, 15] {
            assert!(protected[page - 1], "spasi halaman {page} harus dilindungi");
        }
        assert!(!protected[18] && !protected[120]);
    }

    #[test]
    fn check_and_fix_a_real_document() {
        let t = bps_pedoman::template("buku-b5").unwrap();
        let mut s = Session::new();
        let id = bps_pedoman::Identity { title: "Uji".into(), ..bps_pedoman::Identity::new_for_current_year() };
        crate::bps::create(&mut s, t, &id, &t.layout()).unwrap();
        let (story, end) = s
            .active()
            .unwrap()
            .doc
            .stories
            .iter()
            .find(|(_, x)| x.text.contains("Latar Belakang"))
            .map(|(k, x)| (k.0, x.text.len()))
            .unwrap();
        s.execute("text.select", &json!({ "story": story, "anchor": end, "focus": end })).unwrap();
        s.execute("text.insert", &json!({ "text": "\nSeperti tertuang dalam RPJMN 2020-2024, inflasi year-on-year naik 2.5 persen  di tahun ini .\nKeterangan: angka sementara\nSumber: BPS, Susenas Maret", "raw": true })).unwrap();
        let before = check(&mut s, Options::default());
        eprintln!("{:#?}", before.iter().map(|i| (&i.message, &i.found, &i.page)).collect::<Vec<_>>());
        assert!(before.len() >= 6, "{}", before.len());
        let n = apply_all(&mut s, &before);
        let after = check(&mut s, Options::default());
        let text = s.active().unwrap().doc.stories.values().find(|x| x.text.contains("RPJMN")).unwrap().text.clone();
        eprintln!("fixed {n}\n{text}\nremaining {:#?}", after.iter().map(|i| (&i.message, &i.found)).collect::<Vec<_>>());
        assert!(text.contains("2020\u{2013}2024") && text.contains("2,5 persen") && text.contains("Catatan:") && text.contains("Sumber: Badan Pusat Statistik, Susenas"));
        assert!(!text.contains("  "));
        assert!(after.iter().all(|i| i.category != Category::IstilahAsing), "istilah asing sudah miring");
    }
}
