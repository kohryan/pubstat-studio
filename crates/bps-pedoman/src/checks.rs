//! Pemeriksaan kesesuaian terhadap pedoman.

use crate::{Identity, PageLayout, PageNumberPos, RunningTitlePos, SectionKind, cm};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error,
    Warn,
    Info,
    Ok,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub level: Level,
    pub text: String,
    /// Rujukan butir pedoman.
    pub reference: &'static str,
}

fn c(level: Level, text: impl Into<String>, reference: &'static str) -> Check {
    Check { level, text: text.into(), reference }
}

pub fn layout_checks(l: &PageLayout, is_book: bool) -> Vec<Check> {
    let mut out = Vec::new();
    if is_book {
        if l.margins.inside >= 15.0 {
            out.push(c(Level::Ok, format!("Inside margin {} cm (minimal 1,5 cm).", cm(l.margins.inside)), "4.1.2"));
        } else {
            out.push(c(Level::Error, format!("Inside margin {} cm kurang dari minimal 1,5 cm.", cm(l.margins.inside)), "4.1.2"));
        }
        if !l.facing_pages {
            out.push(c(Level::Warn, "Publikasi buku harus dibuat bolak-balik (facing pages).", "4.1.2"));
        }
        if !(8.0..=11.0).contains(&l.base_size_pt) {
            out.push(c(Level::Info, format!("Teks isi {} pt; orang dewasa nyaman membaca 8–11 pt.", l.base_size_pt), "2.6"));
        }
    }
    if l.page_number == PageNumberPos::HeaderOutside {
        out.push(c(Level::Warn, "Nomor halaman di header tidak lazim, sebaiknya dihindari.", "4.1.3"));
    }
    if l.running_title == RunningTitlePos::Header {
        out.push(c(Level::Warn, "Running title di header tidak lazim; gunakan footer atau sisi luar.", "4.1.4"));
    }
    if l.margins.outside < 10.0 && (l.running_title == RunningTitlePos::OutsideMargin || l.page_number == PageNumberPos::OutsideMargin) {
        out.push(c(Level::Warn, "Outside margin sempit: nomor/running title di sisi luar bisa terpotong.", "4.1.2"));
    }
    // Perkiraan karakter per baris: lebar rata-rata glif ≈ 0,5 em.
    let per_col = (l.body_width_mm() - (l.columns.max(1) as f32 - 1.0) * l.column_gap_mm) / l.columns.max(1) as f32;
    let chars = (per_col / (l.base_size_pt * 0.3528 * 0.5)).round();
    if chars > 95.0 {
        out.push(c(Level::Info, format!("±{chars} karakter per baris; idealnya 50–75."), "2.6"));
    }
    out
}

pub fn structure_checks(identity: &Identity, sections: &[SectionKind], is_book: bool) -> Vec<Check> {
    let mut out = Vec::new();
    if identity.title.trim().is_empty() {
        out.push(c(Level::Error, "Judul publikasi belum diisi.", "4.2"));
    }
    if is_book {
        for k in [
            SectionKind::KoverDepan,
            SectionKind::JudulUtama,
            SectionKind::Katalog,
            SectionKind::TimPenyusun,
            SectionKind::KataPengantar,
            SectionKind::DaftarIsi,
            SectionKind::DaftarPustaka,
            SectionKind::KoverBelakang,
        ] {
            if !sections.contains(&k) {
                out.push(c(Level::Error, format!("Bagian wajib belum ada: {}.", k.label()), "4"));
            }
        }
        if !sections.contains(&SectionKind::Bab) {
            out.push(c(Level::Error, "Belum ada bab pada halaman isi.", "4.4"));
        }
        if identity.catalog_no.trim().is_empty() {
            out.push(c(Level::Warn, "Nomor katalog belum diisi.", "3.2"));
        }
    }
    out.extend(identity_checks(identity, crate::current_year(), is_book));
    out
}

/// Keselarasan tahun: nomor publikasi `xxxx.YYzz` harus memakai dua digit tahun berjalan, dan
/// tahun volume harus sama dengan tahun pada nomor publikasi (mis. `xxxx.27zz` → Volume …, 2027).
pub fn identity_checks(identity: &Identity, current_year: i32, is_book: bool) -> Vec<Check> {
    let mut out = Vec::new();
    let no = identity.publication_no.trim();
    // Tahun terbit = tahun volume (bukan tahun data pada judul, bukan tahun berjalan).
    let year = identity.year.trim();
    let vol_year = (year.len() == 4).then(|| year.parse::<i32>().ok()).flatten();
    let reference = vol_year.unwrap_or(current_year);
    let yy = reference.rem_euclid(100);
    if year.is_empty() {
        out.push(c(Level::Warn, "Tahun volume belum diisi.", "3"));
    } else if vol_year.is_none() {
        out.push(c(Level::Error, format!("Tahun volume \"{year}\" harus empat digit, mis. {current_year}."), "3"));
    }
    if no.is_empty() {
        if is_book {
            out.push(c(Level::Warn, "Nomor publikasi belum diisi.", "3.3"));
        }
    } else {
        match crate::publication_no_year(no) {
            None => out.push(c(Level::Error, format!("Nomor publikasi \"{no}\" tidak sesuai format xxxx.{yy:02}xx."), "3.3")),
            Some(y) if y != reference => out.push(c(Level::Error, format!("Volume tahun {reference}: nomor publikasi harus xxxx.{yy:02}xx, bukan {no}."), "3.3")),
            Some(_) => out.push(c(Level::Ok, format!("Nomor publikasi {no} sesuai tahun volume {reference}."), "3.3")),
        }
    }
    if let Some(v) = vol_year
        && v != current_year
    {
        out.push(c(Level::Info, format!("Volume tahun {v} (tahun berjalan {current_year}); pastikan sesuai tahun terbit."), "3"));
    }
    if !identity.volume.trim().is_empty() && identity.volume.trim().parse::<u32>().map_or(true, |v| v == 0) {
        out.push(c(Level::Error, "Nomor volume harus bilangan bulat positif.", "3"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_inside_margin_is_an_error_for_books_only() {
        let mut l = PageLayout::default();
        l.margins.inside = 12.0;
        assert!(layout_checks(&l, true).iter().any(|c| c.level == Level::Error));
        assert!(!layout_checks(&l, false).iter().any(|c| c.level == Level::Error));
    }

    fn id(no: &str, year: &str) -> Identity {
        Identity { publication_no: no.into(), volume: "1".into(), year: year.into(), ..Identity::default() }
    }
    fn errors(i: &Identity, now: i32) -> usize {
        identity_checks(i, now, true).iter().filter(|c| c.level == Level::Error).count()
    }

    #[test]
    fn publication_number_and_volume_follow_the_year() {
        assert_eq!(errors(&id("35000.2701", "2027"), 2027), 0);
        assert_eq!(errors(&id("1102.2705", "2027"), 2027), 0);
        // nomor & volume sama-sama 2026 → sah walau tahun berjalan 2027 (hanya info)
        assert_eq!(errors(&id("35000.2601", "2026"), 2027), 0);
        // volume 2027 disiapkan pada 2026 (kasus nyata) → sah
        assert_eq!(errors(&id("35000.2701", "2027"), 2026), 0);
        // nomor 27 tetapi volume 2026
        assert_eq!(errors(&id("35000.2701", "2026"), 2027), 1);
        // format salah
        assert_eq!(errors(&id("35000-2701", "2027"), 2027), 1);
        assert_eq!(errors(&id("35000.271", "2027"), 2027), 1);
        assert_eq!(crate::publication_no_year("35000.2601"), Some(2026));
    }

    #[test]
    fn calendar_year_from_days() {
        assert_eq!(crate::year_of_unix_day(0), 1970);
        assert_eq!(crate::year_of_unix_day(20_454), 2026); // 2026-01-01
        assert_eq!(crate::year_of_unix_day(20_453), 2025);
        assert_eq!(crate::year_of_unix_day(20_819), 2027); // 2027-01-01
    }
}
