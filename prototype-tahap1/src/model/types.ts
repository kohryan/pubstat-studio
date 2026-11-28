// Model dokumen publikasi. Semua ukuran panjang dalam milimeter (mm).
import type { JSONContent } from "@tiptap/react";

export type PaperId = "A4" | "A5" | "B5JIS" | "B5ISO" | "A3" | "custom";
export type Orientation = "portrait" | "landscape";
export type Numbering = "none" | "roman" | "arabic";
export type PageNumberPos = "footer-outside" | "footer-center" | "outside-margin" | "header-outside";
export type RunningTitlePos = "footer" | "outside-margin" | "header" | "none";

/** Jenis bagian, mengikuti anatomi buku pada Pedoman Pembuatan Publikasi BPS 2023 (Bab 4). */
export type SectionKind =
  | "kover-depan"
  | "judul-utama"
  | "katalog"
  | "tim-penyusun"
  | "sambutan"
  | "kata-pengantar"
  | "abstraksi"
  | "daftar-isi"
  | "daftar-tabel"
  | "daftar-gambar"
  | "penjelasan-umum"
  | "bab"
  | "daftar-pustaka"
  | "glosarium"
  | "lampiran"
  | "kover-belakang"
  | "halaman"; // halaman bebas (publikasi nonbuku)

export type SectionGroup = "kover" | "pendahuluan" | "isi" | "penutup";

export interface Margins {
  top: number;
  bottom: number;
  inside: number;
  outside: number;
}

export interface PageLayout {
  paper: PaperId;
  width: number; // mm, sudah memperhitungkan orientasi
  height: number;
  orientation: Orientation;
  margins: Margins;
  facingPages: boolean;
  columns: 1 | 2 | 3;
  columnGap: number;
  bilingual: boolean;
  color: "warna" | "hitam-putih";
  pageNumberPos: PageNumberPos;
  runningTitlePos: RunningTitlePos;
  chapterNumbering: boolean;
  baseFont: string;
  baseSize: number; // pt
  lineHeight: number;
}

export interface PublicationMeta {
  title: string;
  subtitle: string;
  titleEn: string;
  edition: string; // tahun/edisi
  region: string; // kosong = BPS pusat
  catalogNo: string;
  publicationNo: string;
  issn: string;
  isbn: string;
}

export interface Section {
  id: string;
  kind: SectionKind;
  title: string;
  required: boolean;
  content: JSONContent;
}

export interface Publication {
  id: string;
  version: 1;
  templateId: string;
  createdAt: string;
  updatedAt: string;
  meta: PublicationMeta;
  layout: PageLayout;
  sections: Section[];
}

export interface DocSummary {
  id: string;
  title: string;
  templateId: string;
  updatedAt: string;
}

/** Tabel 1 Pedoman: ukuran publikasi yang biasa digunakan di BPS (lebar x tinggi, mm). */
export const PAPERS: Record<Exclude<PaperId, "custom">, { label: string; w: number; h: number }> = {
  A4: { label: "A4 (21 × 29,7 cm)", w: 210, h: 297 },
  A5: { label: "A5 (14,8 × 21 cm)", w: 148, h: 210 },
  B5JIS: { label: "B5 JIS (18,2 × 25,7 cm)", w: 182, h: 257 },
  B5ISO: { label: "B5 ISO (17,6 × 25 cm)", w: 176, h: 250 },
  A3: { label: "A3 (29,7 × 42 cm) — poster", w: 297, h: 420 },
};

export const SECTION_INFO: Record<SectionKind, { label: string; group: SectionGroup; numbering: Numbering }> = {
  "kover-depan": { label: "Kover Depan", group: "kover", numbering: "none" },
  "judul-utama": { label: "Halaman Judul Utama", group: "pendahuluan", numbering: "roman" },
  katalog: { label: "Halaman Katalog", group: "pendahuluan", numbering: "roman" },
  "tim-penyusun": { label: "Tim Penyusun", group: "pendahuluan", numbering: "roman" },
  sambutan: { label: "Sambutan", group: "pendahuluan", numbering: "roman" },
  "kata-pengantar": { label: "Kata Pengantar", group: "pendahuluan", numbering: "roman" },
  abstraksi: { label: "Abstraksi", group: "pendahuluan", numbering: "roman" },
  "daftar-isi": { label: "Daftar Isi", group: "pendahuluan", numbering: "roman" },
  "daftar-tabel": { label: "Daftar Tabel", group: "pendahuluan", numbering: "roman" },
  "daftar-gambar": { label: "Daftar Gambar", group: "pendahuluan", numbering: "roman" },
  "penjelasan-umum": { label: "Penjelasan Umum", group: "pendahuluan", numbering: "roman" },
  bab: { label: "Bab", group: "isi", numbering: "arabic" },
  "daftar-pustaka": { label: "Daftar Pustaka", group: "penutup", numbering: "arabic" },
  glosarium: { label: "Glosarium", group: "penutup", numbering: "arabic" },
  lampiran: { label: "Lampiran", group: "penutup", numbering: "arabic" },
  "kover-belakang": { label: "Kover Belakang", group: "kover", numbering: "none" },
  halaman: { label: "Halaman", group: "isi", numbering: "none" },
};

export const MM_TO_PX = 96 / 25.4;
export const px = (mm: number) => mm * MM_TO_PX;

export function toRoman(n: number): string {
  const map: [number, string][] = [
    [1000, "m"], [900, "cm"], [500, "d"], [400, "cd"], [100, "c"], [90, "xc"],
    [50, "l"], [40, "xl"], [10, "x"], [9, "ix"], [5, "v"], [4, "iv"], [1, "i"],
  ];
  let out = "";
  for (const [v, s] of map) while (n >= v) { out += s; n -= v; }
  return out;
}

export const newId = () =>
  (crypto.randomUUID?.() ?? `${Date.now()}-${Math.random().toString(16).slice(2)}`).replace(/[^a-zA-Z0-9-]/g, "");
