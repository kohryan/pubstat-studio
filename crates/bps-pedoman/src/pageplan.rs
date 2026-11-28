//! Urutan halaman fisik menurut pedoman 4.1.2–4.1.5.

use crate::{Identity, PageLayout, RunningTitlePos, SectionKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Numbering {
    None,
    Roman,
    Arabic,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageInfo {
    /// Nomor urut fisik, mulai 1.
    pub physical: u32,
    /// Halaman kanan (rekto) pada format bolak-balik.
    pub recto: bool,
    /// Nomor yang tercetak, bila ada.
    pub label: Option<String>,
    pub running_title: Option<String>,
    /// Indeks bagian asal, atau `None` untuk halaman kosong sisipan.
    pub section: Option<usize>,
    pub blank_reason: Option<&'static str>,
}

pub fn to_roman(mut n: u32) -> String {
    const MAP: [(u32, &str); 13] =
        [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")];
    let mut s = String::new();
    for (v, r) in MAP {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

/// Susun halaman: `sections` berisi (jenis, judul tampil, jumlah halaman isi).
pub fn plan_pages(layout: &PageLayout, identity: &Identity, sections: &[(SectionKind, String, u32)]) -> Vec<PageInfo> {
    let facing = layout.facing_pages;
    let mut out: Vec<PageInfo> = Vec::new();
    let (mut roman, mut arabic) = (0u32, 0u32);
    let mut in_front = false;
    let recto = |p: u32| !facing || p % 2 == 1;
    let blank = |out: &mut Vec<PageInfo>, reason: &'static str| {
        let physical = out.len() as u32 + 1;
        out.push(PageInfo { physical, recto: recto(physical), label: None, running_title: None, section: None, blank_reason: Some(reason) });
    };

    for (idx, (kind, title, count)) in sections.iter().enumerate() {
        let numbering = kind.numbering();
        if facing && in_front && numbering != Numbering::Roman {
            if roman % 2 == 1 {
                roman += 1;
                blank(&mut out, "Jumlah halaman pendahuluan harus genap");
            }
            in_front = false;
        }
        if numbering == Numbering::Roman {
            in_front = true;
        }
        // Setiap bagian (judul utama, tim penyusun, kata pengantar, daftar isi, bab, daftar pustaka,
        // lampiran, …) dimulai di halaman ganjil; halaman katalog berada di balik halaman judul
        // utama, dan kover punya aturannya sendiri. Halaman kosong sisipan ikut dihitung (4.1.3).
        let starts_odd = !matches!(kind, SectionKind::KoverDepan | SectionKind::Katalog | SectionKind::KoverBelakang | SectionKind::Halaman);
        if facing && starts_odd && out.len() % 2 == 1 {
            match numbering {
                Numbering::Roman if in_front || roman > 0 => roman += 1,
                Numbering::Arabic if arabic > 0 => arabic += 1,
                _ => {}
            }
            blank(&mut out, "Bagian baru dimulai pada halaman ganjil");
        }
        if facing && *kind == SectionKind::KoverBelakang && out.len() % 2 == 0 {
            blank(&mut out, "Total halaman buku harus genap");
        }
        for i in 0..(*count).max(1) {
            let physical = out.len() as u32 + 1;
            let mut label = None;
            let mut running = None;
            match numbering {
                Numbering::Roman => {
                    roman += 1;
                    // Halaman judul utama, katalog dan tim penyusun dihitung tetapi tanpa nomor (4.1.3).
                    if !matches!(kind, SectionKind::JudulUtama | SectionKind::Katalog | SectionKind::TimPenyusun) {
                        label = Some(to_roman(roman));
                    }
                }
                Numbering::Arabic => {
                    arabic += 1;
                    label = Some(arabic.to_string());
                    let opener = *kind == SectionKind::Bab && i == 0;
                    if !opener && layout.running_title != RunningTitlePos::None {
                        running = Some(if arabic % 2 == 0 { identity.title.clone() } else { title.clone() });
                    }
                }
                Numbering::None => {}
            }
            out.push(PageInfo { physical, recto: recto(physical), label, running_title: running, section: Some(idx), blank_reason: None });
        }
        if facing && *kind == SectionKind::KoverDepan && idx + 1 < sections.len() {
            blank(&mut out, "Halaman kosong setelah kover depan");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SectionKind::*;

    fn book(bab1_pages: u32) -> Vec<PageInfo> {
        let s = |k: SectionKind, n: u32| (k, k.label().to_string(), n);
        let identity = Identity { title: "Judul Buku".into(), ..Identity::default() };
        plan_pages(
            &PageLayout::default(),
            &identity,
            &[s(KoverDepan, 1), s(JudulUtama, 1), s(Katalog, 1), s(KataPengantar, 1), s(DaftarIsi, 1), s(Bab, bab1_pages), s(Bab, 2), s(DaftarPustaka, 1), s(KoverBelakang, 1)],
        )
    }

    #[test]
    fn chapters_open_on_odd_rekto_pages_and_book_is_even() {
        for n in 1..5 {
            let pages = book(n);
            assert_eq!(pages.len() % 2, 0, "total halaman genap");
            for p in pages.iter().filter(|p| p.running_title.is_none() && p.label.is_some()) {
                if p.label.as_deref().is_some_and(|l| l.parse::<u32>().is_ok()) && p.section.is_some() {
                    // pembuka bab bernomor ganjil dan rekto
                    let num: u32 = p.label.as_deref().unwrap_or("0").parse().unwrap_or(0);
                    assert_eq!(num % 2, 1);
                    assert!(p.recto);
                }
            }
        }
    }

    /// Setiap bagian kecuali katalog dan kover mulai di halaman ganjil (rekto), berapa pun
    /// panjang bagian sebelumnya.
    #[test]
    fn every_section_except_catalog_opens_on_a_recto_page() {
        let s = |k: SectionKind, n: u32| (k, k.label().to_string(), n);
        let identity = Identity { title: "Judul Buku".into(), ..Identity::default() };
        for n in 1..5 {
            let sections = [
                s(KoverDepan, 1),
                s(JudulUtama, 1),
                s(Katalog, 1),
                s(TimPenyusun, n),
                s(KataPengantar, n),
                s(DaftarIsi, n),
                s(Bab, n),
                s(Bab, n + 1),
                s(DaftarPustaka, n),
                s(Lampiran, 1),
                s(KoverBelakang, 1),
            ];
            let pages = plan_pages(&PageLayout::default(), &identity, &sections);
            for (idx, (kind, _, _)) in sections.iter().enumerate() {
                let first = pages.iter().find(|p| p.section == Some(idx)).unwrap();
                if matches!(kind, KoverDepan | JudulUtama | TimPenyusun | KataPengantar | DaftarIsi | Bab | DaftarPustaka | Lampiran) {
                    assert!(first.recto, "{kind:?} (n={n}) harus di halaman ganjil, mulai di halaman fisik {}", first.physical);
                }
                if *kind == Katalog {
                    assert!(!first.recto, "katalog di balik halaman judul utama");
                }
            }
            assert_eq!(pages.len() % 2, 0, "total halaman genap");
        }
    }

    #[test]
    fn front_matter_is_roman_and_even() {
        let pages = book(1);
        let romans = pages.iter().take_while(|p| p.label.as_deref() != Some("1")).skip(2).count();
        assert_eq!(romans % 2, 0);
        // kata pengantar iii (rekto), halaman kosong iv dihitung tanpa nomor, daftar isi v (rekto)
        assert!(pages.iter().any(|p| p.label.as_deref() == Some("iii") && p.recto));
        assert!(pages.iter().any(|p| p.label.as_deref() == Some("v") && p.recto));
        assert!(!pages.iter().any(|p| p.label.as_deref() == Some("iv")), "halaman kosong tanpa nomor");
        assert!(!pages.iter().any(|p| p.label.as_deref() == Some("ii")), "katalog tanpa nomor");
    }

    #[test]
    fn running_titles_alternate_book_and_chapter() {
        let pages = book(3);
        let even = pages.iter().find(|p| p.label.as_deref() == Some("2")).and_then(|p| p.running_title.clone());
        let odd = pages.iter().find(|p| p.label.as_deref() == Some("3")).and_then(|p| p.running_title.clone());
        assert_eq!(even.as_deref(), Some("Judul Buku"));
        assert_ne!(odd, even);
    }
}
