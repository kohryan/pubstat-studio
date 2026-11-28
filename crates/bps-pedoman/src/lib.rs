//! Aturan Pedoman Pembuatan Publikasi BPS Edisi 2023, tanpa ketergantungan UI.
//!
//! Dipakai oleh peluncur Publikasi Studio dan (bertahap) oleh mesin Naskah dan Tata Letak:
//! ukuran kertas (Tabel 1), preset layout, anatomi buku (Bab 4), aturan penomoran halaman
//! (4.1.2–4.1.5) dan pemeriksaan kesesuaian.

#![forbid(unsafe_code)]

mod checks;
mod pageplan;
mod templates;

pub use checks::{Check, Level, identity_checks, layout_checks, structure_checks};
pub use pageplan::{Numbering, PageInfo, plan_pages, to_roman};
pub use templates::{Category, Engine, TEMPLATES, Template, template};

use serde::{Deserialize, Serialize};

/// Ukuran kertas pada Tabel 1 pedoman (lebar × tinggi, milimeter, portrait).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Paper {
    A4,
    A5,
    B5Jis,
    B5Iso,
    A3,
    Custom { width_mm: u32, height_mm: u32 },
}

impl Paper {
    pub const STANDARD: [Paper; 5] = [Paper::A4, Paper::A5, Paper::B5Jis, Paper::B5Iso, Paper::A3];

    pub fn portrait_mm(self) -> (f32, f32) {
        match self {
            Paper::A4 => (210.0, 297.0),
            Paper::A5 => (148.0, 210.0),
            Paper::B5Jis => (182.0, 257.0),
            Paper::B5Iso => (176.0, 250.0),
            Paper::A3 => (297.0, 420.0),
            Paper::Custom { width_mm, height_mm } => {
                let (a, b) = (width_mm as f32, height_mm as f32);
                (a.min(b), a.max(b))
            }
        }
    }

    pub fn label(self) -> String {
        match self {
            Paper::A4 => "A4 (21 × 29,7 cm)".into(),
            Paper::A5 => "A5 (14,8 × 21 cm)".into(),
            Paper::B5Jis => "B5 JIS (18,2 × 25,7 cm)".into(),
            Paper::B5Iso => "B5 ISO (17,6 × 25 cm)".into(),
            Paper::A3 => "A3 (29,7 × 42 cm)".into(),
            Paper::Custom { width_mm, height_mm } => format!("Kustom ({} × {} cm)", cm(width_mm as f32), cm(height_mm as f32)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Orientation {
    Portrait,
    Landscape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageNumberPos {
    FooterOutside,
    FooterCenter,
    OutsideMargin,
    HeaderOutside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunningTitlePos {
    Footer,
    OutsideMargin,
    Header,
    None,
}

/// Margin dalam milimeter. Pada format bolak-balik `inside` = sisi jilid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Margins {
    pub top: f32,
    pub bottom: f32,
    pub inside: f32,
    pub outside: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageLayout {
    pub paper: Paper,
    pub orientation: Orientation,
    pub margins: Margins,
    pub facing_pages: bool,
    pub columns: u8,
    pub column_gap_mm: f32,
    pub color: bool,
    pub page_number: PageNumberPos,
    pub running_title: RunningTitlePos,
    pub chapter_numbering: bool,
    pub base_font: String,
    pub base_size_pt: f32,
    pub line_spacing: f32,
}

impl PageLayout {
    /// Lebar dan tinggi kertas sesuai orientasi (mm).
    pub fn size_mm(&self) -> (f32, f32) {
        let (w, h) = self.paper.portrait_mm();
        match self.orientation {
            Orientation::Portrait => (w, h),
            Orientation::Landscape => (h, w),
        }
    }

    pub fn body_width_mm(&self) -> f32 {
        self.size_mm().0 - self.margins.inside - self.margins.outside
    }
}

impl Default for PageLayout {
    fn default() -> Self {
        Self {
            paper: Paper::B5Iso,
            orientation: Orientation::Portrait,
            margins: Margins { top: 20.0, bottom: 22.0, inside: 22.0, outside: 18.0 },
            facing_pages: true,
            columns: 1,
            column_gap_mm: 8.0,
            color: true,
            page_number: PageNumberPos::FooterOutside,
            running_title: RunningTitlePos::Footer,
            chapter_numbering: true,
            base_font: "Lato".into(),
            base_size_pt: 11.0,
            line_spacing: 1.15,
        }
    }
}

/// Identitas publikasi (Bab 3 dan halaman katalog).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Identity {
    pub title: String,
    pub subtitle: String,
    pub title_en: String,
    /// Nomor volume terbitan, mis. "1" → "Volume 1, 2026".
    pub volume: String,
    /// Tahun terbit volume (empat digit); harus sama dengan tahun pada nomor publikasi.
    pub year: String,
    /// Kosong untuk BPS pusat; selain itu nama provinsi/kabupaten/kota.
    pub region: String,
    pub catalog_no: String,
    pub publication_no: String,
    pub issn: String,
    pub isbn: String,
    /// Kota tempat kata pengantar ditandatangani (ibu kota negara/provinsi/kabupaten/kota).
    pub city: String,
    /// Nama jelas pejabat penanda tangan kata pengantar (dicetak tebal, tanpa NIP).
    pub signer: String,
    /// Jabatan penanda tangan; kosong = "Kepala Badan Pusat Statistik …" sesuai wilayah.
    pub signer_title: String,
}

impl Identity {
    /// Identitas kosong untuk tahun berjalan.
    pub fn new_for_current_year() -> Self {
        Self { volume: "1".into(), year: current_year().to_string(), ..Self::default() }
    }

    /// Jabatan penanda tangan kata pengantar (pedoman 4.3.5 butir 2–4).
    pub fn signer_title_text(&self) -> String {
        if !self.signer_title.trim().is_empty() {
            return self.signer_title.trim().to_string();
        }
        let r = self.region_name();
        if r.is_empty() { "Kepala Badan Pusat Statistik".into() } else { format!("Kepala Badan Pusat Statistik {r}") }
    }

    /// Teks volume untuk katalog: "Volume 1, 2026".
    pub fn volume_text(&self) -> String {
        match (self.volume.trim(), self.year.trim()) {
            ("", "") => String::new(),
            ("", y) => y.to_string(),
            (v, "") => format!("Volume {v}"),
            (v, y) => format!("Volume {v}, {y}"),
        }
    }

    /// Nama BPS penerbit (4.2): dua baris untuk BPS daerah.
    pub fn publisher_lines(&self) -> Vec<String> {
        let mut v = vec!["BADAN PUSAT STATISTIK".to_string()];
        let r = self.region_name();
        if !r.is_empty() {
            v.push(r.to_uppercase());
        }
        v
    }

    /// Nama wilayah tanpa awalan instansi: "Badan Pusat Statistik Provinsi Jawa Timur",
    /// "BPS Provinsi Jawa Timur", atau "Provinsi Jawa Timur" → "Provinsi Jawa Timur".
    pub fn region_name(&self) -> String {
        let mut r = self.region.trim().to_string();
        for p in ["Badan Pusat Statistik", "BADAN PUSAT STATISTIK", "badan pusat statistik", "BPS", "Bps", "bps"] {
            if let Some(rest) = r.strip_prefix(p) {
                r = rest.trim_start_matches([' ', '-', ',']).to_string();
                break;
            }
        }
        r.trim().to_string()
    }
}

/// Bagian buku menurut anatomi pada Bab 4 pedoman.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SectionKind {
    KoverDepan,
    JudulUtama,
    Katalog,
    TimPenyusun,
    Sambutan,
    KataPengantar,
    Abstraksi,
    DaftarIsi,
    DaftarTabel,
    DaftarGambar,
    PenjelasanUmum,
    Bab,
    DaftarPustaka,
    Glosarium,
    Lampiran,
    KoverBelakang,
    Halaman,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Kover,
    Pendahuluan,
    Isi,
    Penutup,
}

impl SectionKind {
    pub fn label(self) -> &'static str {
        use SectionKind::*;
        match self {
            KoverDepan => "Kover Depan",
            JudulUtama => "Halaman Judul Utama",
            Katalog => "Halaman Katalog",
            TimPenyusun => "Tim Penyusun",
            Sambutan => "Sambutan",
            KataPengantar => "Kata Pengantar",
            Abstraksi => "Abstraksi",
            DaftarIsi => "Daftar Isi",
            DaftarTabel => "Daftar Tabel",
            DaftarGambar => "Daftar Gambar",
            PenjelasanUmum => "Penjelasan Umum",
            Bab => "Bab",
            DaftarPustaka => "Daftar Pustaka",
            Glosarium => "Glosarium",
            Lampiran => "Lampiran",
            KoverBelakang => "Kover Belakang",
            Halaman => "Halaman",
        }
    }

    pub fn group(self) -> Group {
        use SectionKind::*;
        match self {
            KoverDepan | KoverBelakang => Group::Kover,
            JudulUtama | Katalog | TimPenyusun | Sambutan | KataPengantar | Abstraksi | DaftarIsi | DaftarTabel | DaftarGambar
            | PenjelasanUmum => Group::Pendahuluan,
            Bab | Halaman => Group::Isi,
            DaftarPustaka | Glosarium | Lampiran => Group::Penutup,
        }
    }

    pub fn numbering(self) -> Numbering {
        match self.group() {
            Group::Kover => Numbering::None,
            Group::Pendahuluan => Numbering::Roman,
            Group::Isi if self == SectionKind::Halaman => Numbering::None,
            Group::Isi | Group::Penutup => Numbering::Arabic,
        }
    }

    /// Bagian wajib pada publikasi buku.
    pub fn required_in_book(self) -> bool {
        use SectionKind::*;
        matches!(self, KoverDepan | JudulUtama | Katalog | TimPenyusun | KataPengantar | DaftarIsi | DaftarPustaka | KoverBelakang)
    }
}

/// Format sentimeter Indonesia: koma desimal.
pub fn cm(mm: f32) -> String {
    let v = (mm / 10.0 * 100.0).round() / 100.0;
    let s = format!("{v}");
    s.trim_end_matches(".0").replace('.', ",")
}

/// Tahun kalender saat ini (UTC), tanpa pustaka waktu tambahan.
pub fn current_year() -> i32 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    year_of_unix_day(secs.div_euclid(86_400))
}

/// Tahun dari jumlah hari sejak 1970-01-01 (algoritme civil_from_days, Howard Hinnant).
pub fn year_of_unix_day(days: i64) -> i32 {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2)) as i32
}

/// Tahun pada nomor publikasi BPS `xxxx.YYzz` (mis. `35000.2601` → 2026). `None` bila
/// formatnya tidak sesuai.
pub fn publication_no_year(no: &str) -> Option<i32> {
    let (head, tail) = no.trim().split_once('.')?;
    let ok = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !ok(head) || !(4..=5).contains(&head.len()) || !ok(tail) || tail.len() != 4 {
        return None;
    }
    Some(2000 + tail[..2].parse::<i32>().ok()?)
}
