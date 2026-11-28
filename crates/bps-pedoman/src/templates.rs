//! Preset layout publikasi (Bab 4 buku, Bab 5 nonbuku).

use crate::{Margins, Orientation, PageLayout, PageNumberPos, Paper, RunningTitlePos, SectionKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Buku,
    NonBuku,
}

/// Mesin yang paling cocok untuk preset ini.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    /// Naskah: alur teks panjang ala pengolah kata (WordCraft).
    Naskah,
    /// Tata letak: bingkai dan halaman bebas ala desktop publishing (DesignCraft).
    TataLetak,
}

#[derive(Clone, Debug)]
pub struct Template {
    pub id: &'static str,
    pub name: &'static str,
    pub category: Category,
    pub description: &'static str,
    pub example: &'static str,
    pub engine: Engine,
    pub sections: &'static [SectionKind],
    layout: fn() -> PageLayout,
}

impl Template {
    pub fn layout(&self) -> PageLayout {
        (self.layout)()
    }
}

use SectionKind::*;
const BOOK: &[SectionKind] = &[KoverDepan, JudulUtama, Katalog, TimPenyusun, KataPengantar, DaftarIsi, Bab, Bab, DaftarPustaka, KoverBelakang];

fn m(top: f32, bottom: f32, inside: f32, outside: f32) -> Margins {
    Margins { top, bottom, inside, outside }
}

fn flat(paper: Paper, orientation: Orientation, margin: f32) -> PageLayout {
    PageLayout {
        paper,
        orientation,
        margins: m(margin, margin, margin, margin),
        facing_pages: false,
        chapter_numbering: false,
        running_title: RunningTitlePos::None,
        page_number: PageNumberPos::FooterCenter,
        ..PageLayout::default()
    }
}

pub static TEMPLATES: &[Template] = &[
    Template {
        id: "buku-b5",
        name: "Buku Statistik B5",
        category: Category::Buku,
        description: "Buku portrait B5 ISO (17,6 × 25 cm), dominan teks dan tabel, bolak-balik.",
        example: "Statistik Indonesia, Daerah Dalam Angka",
        engine: Engine::Naskah,
        sections: BOOK,
        layout: PageLayout::default,
    },
    Template {
        id: "buku-a4",
        name: "Buku Analisis A4",
        category: Category::Buku,
        description: "Buku portrait A4 untuk hasil kajian dengan bab dan subbab bernomor.",
        example: "Analisis Hasil Survei, Kajian Tematik",
        engine: Engine::Naskah,
        sections: BOOK,
        layout: || PageLayout { paper: Paper::A4, margins: m(25.0, 25.0, 25.0, 20.0), ..PageLayout::default() },
    },
    Template {
        id: "buku-landscape",
        name: "Buku Landscape A4",
        category: Category::Buku,
        description: "Buku landscape untuk tabel berkolom banyak, peta, dan grafik.",
        example: "Indikator Ekonomi, Keadaan Pekerja Indonesia",
        engine: Engine::Naskah,
        sections: BOOK,
        layout: || PageLayout { paper: Paper::A4, orientation: Orientation::Landscape, margins: m(20.0, 20.0, 22.0, 18.0), ..PageLayout::default() },
    },
    Template {
        id: "buku-dwibahasa",
        name: "Buku Dwibahasa B5",
        category: Category::Buku,
        description: "Dua kolom: kiri bahasa Indonesia (tegak), kanan bahasa Inggris (miring).",
        example: "Statistik Telekomunikasi Indonesia",
        engine: Engine::TataLetak,
        sections: BOOK,
        layout: || PageLayout { columns: 2, column_gap_mm: 6.0, ..PageLayout::default() },
    },
    Template {
        id: "buklet-a5",
        name: "Buklet A5",
        category: Category::NonBuku,
        description: "Buku kecil maksimal 48 halaman: kover, katalog, kata pengantar, daftar isi, isi.",
        example: "Buklet Indikator Strategis",
        engine: Engine::Naskah,
        sections: &[KoverDepan, Katalog, KataPengantar, DaftarIsi, Bab, KoverBelakang],
        layout: || PageLayout { paper: Paper::A5, margins: m(15.0, 18.0, 18.0, 15.0), base_size_pt: 10.0, ..PageLayout::default() },
    },
    Template {
        id: "buletin-a4",
        name: "Buletin A4",
        category: Category::NonBuku,
        description: "Terbitan berkala dua kolom untuk berita dan ringkasan data.",
        example: "Buletin Statistik Perdagangan",
        engine: Engine::TataLetak,
        sections: &[Halaman],
        layout: || PageLayout { columns: 2, column_gap_mm: 6.0, ..flat(Paper::A4, Orientation::Portrait, 18.0) },
    },
    Template {
        id: "leaflet-a4",
        name: "Leaflet Lipat Tiga",
        category: Category::NonBuku,
        description: "Lembar A4 landscape, tiga panel, untuk keterangan singkat suatu kegiatan.",
        example: "Leaflet Sensus/Survei",
        engine: Engine::TataLetak,
        sections: &[Halaman],
        layout: || PageLayout { columns: 3, column_gap_mm: 20.0, ..flat(Paper::A4, Orientation::Landscape, 10.0) },
    },
    Template {
        id: "poster-a3",
        name: "Poster A3",
        category: Category::NonBuku,
        description: "Satu halaman berukuran besar (A3–A0) berisi tulisan, data, dan gambar.",
        example: "Poster Hari Statistik Nasional",
        engine: Engine::TataLetak,
        sections: &[Halaman],
        layout: || PageLayout { base_size_pt: 16.0, ..flat(Paper::A3, Orientation::Portrait, 15.0) },
    },
    Template {
        id: "flyer-a5",
        name: "Flyer A5",
        category: Category::NonBuku,
        description: "Lembaran tunggal kecil untuk informasi singkat atau infografis.",
        example: "Flyer Rilis BRS",
        engine: Engine::TataLetak,
        sections: &[Halaman],
        layout: || flat(Paper::A5, Orientation::Portrait, 10.0),
    },
];

pub fn template(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.id == id)
}

