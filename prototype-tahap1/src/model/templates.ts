// Preset layout publikasi dan isi awal tiap bagian, disusun berdasarkan
// Pedoman Pembuatan Publikasi BPS Edisi 2023.
import type { JSONContent } from "@tiptap/react";
import {
  PAPERS, SECTION_INFO, newId,
  type PageLayout, type PaperId, type Publication, type PublicationMeta, type Section, type SectionKind,
} from "./types";

export type TemplateCategory = "buku" | "nonbuku";

export interface Template {
  id: string;
  name: string;
  category: TemplateCategory;
  description: string;
  example: string;
  layout: Partial<PageLayout> & { paper: PaperId; orientation: PageLayout["orientation"] };
  sections: SectionKind[];
  optional?: SectionKind[];
}

const BOOK_SECTIONS: SectionKind[] = [
  "kover-depan", "judul-utama", "katalog", "tim-penyusun", "kata-pengantar", "daftar-isi",
  "bab", "bab", "daftar-pustaka", "kover-belakang",
];

export const TEMPLATES: Template[] = [
  {
    id: "buku-b5",
    name: "Buku Statistik B5",
    category: "buku",
    description: "Buku portrait B5 ISO (17,6 × 25 cm), dominan teks dan tabel. Format bolak-balik (facing pages).",
    example: "Statistik Indonesia, Daerah Dalam Angka",
    layout: { paper: "B5ISO", orientation: "portrait", margins: { top: 20, bottom: 22, inside: 22, outside: 18 } },
    sections: BOOK_SECTIONS,
  },
  {
    id: "buku-a4",
    name: "Buku Analisis A4",
    category: "buku",
    description: "Buku portrait A4 untuk hasil kajian/analisis dengan bab dan subbab bernomor.",
    example: "Analisis Hasil Survei, Kajian Tematik",
    layout: { paper: "A4", orientation: "portrait", margins: { top: 25, bottom: 25, inside: 25, outside: 20 } },
    sections: BOOK_SECTIONS,
  },
  {
    id: "buku-landscape",
    name: "Buku Landscape A4",
    category: "buku",
    description: "Buku landscape untuk tabel dengan banyak kolom, peta, dan grafik.",
    example: "Indikator Ekonomi, Keadaan Pekerja Indonesia",
    layout: { paper: "A4", orientation: "landscape", margins: { top: 20, bottom: 20, inside: 22, outside: 18 } },
    sections: BOOK_SECTIONS,
  },
  {
    id: "buku-dwibahasa",
    name: "Buku Dwibahasa B5",
    category: "buku",
    description: "Buku dwibahasa (Indonesia–Inggris). Tata letak dua kolom per paragraf menyusul di tahap berikutnya.",
    example: "Statistik Telekomunikasi Indonesia",
    layout: { paper: "B5ISO", orientation: "portrait", bilingual: true, margins: { top: 20, bottom: 22, inside: 22, outside: 18 } },
    sections: BOOK_SECTIONS,
  },
  {
    id: "buklet-a5",
    name: "Buklet A5",
    category: "nonbuku",
    description: "Buku kecil ≤ 48 halaman (UNESCO): kover, katalog, kata pengantar, daftar isi, isi.",
    example: "Buklet Indikator Strategis",
    layout: { paper: "A5", orientation: "portrait", margins: { top: 15, bottom: 18, inside: 18, outside: 15 }, baseSize: 10 },
    sections: ["kover-depan", "katalog", "kata-pengantar", "daftar-isi", "bab", "kover-belakang"],
  },
  {
    id: "buletin-a4",
    name: "Buletin A4",
    category: "nonbuku",
    description: "Terbitan berkala dua kolom untuk berita dan ringkasan data.",
    example: "Buletin Statistik Perdagangan",
    layout: { paper: "A4", orientation: "portrait", columns: 2, facingPages: false, margins: { top: 18, bottom: 18, inside: 18, outside: 18 }, chapterNumbering: false },
    sections: ["halaman"],
  },
  {
    id: "leaflet-a4",
    name: "Leaflet Lipat Tiga",
    category: "nonbuku",
    description: "Lembar A4 landscape, tiga panel, untuk keterangan singkat suatu kegiatan.",
    example: "Leaflet Sensus/Survei",
    layout: { paper: "A4", orientation: "landscape", columns: 3, columnGap: 20, facingPages: false, margins: { top: 10, bottom: 10, inside: 10, outside: 10 }, chapterNumbering: false, pageNumberPos: "footer-center", runningTitlePos: "none" },
    sections: ["halaman"],
  },
  {
    id: "poster-a3",
    name: "Poster A3",
    category: "nonbuku",
    description: "Media satu halaman berukuran besar (A3–A0) berisi tulisan, data, dan gambar.",
    example: "Poster Hari Statistik Nasional",
    layout: { paper: "A3", orientation: "portrait", facingPages: false, margins: { top: 15, bottom: 15, inside: 15, outside: 15 }, chapterNumbering: false, baseSize: 16, runningTitlePos: "none" },
    sections: ["halaman"],
  },
  {
    id: "flyer-a5",
    name: "Flyer A5",
    category: "nonbuku",
    description: "Lembaran tunggal kecil untuk informasi singkat atau infografis.",
    example: "Flyer Rilis BRS",
    layout: { paper: "A5", orientation: "portrait", facingPages: false, margins: { top: 10, bottom: 10, inside: 10, outside: 10 }, chapterNumbering: false, runningTitlePos: "none" },
    sections: ["halaman"],
  },
];

export const DEFAULT_LAYOUT: PageLayout = {
  paper: "B5ISO",
  width: 176,
  height: 250,
  orientation: "portrait",
  margins: { top: 20, bottom: 22, inside: 22, outside: 18 },
  facingPages: true,
  columns: 1,
  columnGap: 8,
  bilingual: false,
  color: "warna",
  pageNumberPos: "footer-outside",
  runningTitlePos: "footer",
  chapterNumbering: true,
  baseFont: "Arial",
  baseSize: 11,
  lineHeight: 1.4,
};

export function paperSize(paper: PaperId, orientation: PageLayout["orientation"], custom?: { w: number; h: number }) {
  const base = paper === "custom" ? custom ?? { w: 200, h: 200 } : PAPERS[paper];
  const [short, long] = base.w <= base.h ? [base.w, base.h] : [base.h, base.w];
  return orientation === "portrait" ? { width: short, height: long } : { width: long, height: short };
}

export function layoutFromTemplate(t: Template): PageLayout {
  const merged: PageLayout = { ...DEFAULT_LAYOUT, ...t.layout, margins: { ...DEFAULT_LAYOUT.margins, ...t.layout.margins } };
  return { ...merged, ...paperSize(merged.paper, merged.orientation) };
}

// ---------- pembantu isi Tiptap ----------
type Marks = JSONContent["marks"];
const txt = (text: string, marks?: Marks): JSONContent => ({ type: "text", text, ...(marks ? { marks } : {}) });
const style = (attrs: Record<string, string>) => ({ type: "textStyle", attrs });
const para = (content: string | JSONContent[] = "", attrs: Record<string, unknown> = {}): JSONContent => ({
  type: "paragraph",
  attrs,
  ...(content === "" ? {} : { content: typeof content === "string" ? [txt(content)] : content }),
});
const heading = (level: number, text: string, attrs: Record<string, unknown> = {}): JSONContent => ({
  type: "heading", attrs: { level, ...attrs }, content: [txt(text)],
});
export const cm = (mm: number) => (mm / 10).toLocaleString("id-ID", { maximumFractionDigits: 1 });
const BPS_BLUE = "#00AEEF"; // C=100 M=0 Y=0 K=0

function bpsName(meta: PublicationMeta, size = "13pt"): JSONContent[] {
  const marks: Marks = [{ type: "bold" }, { type: "italic" }, style({ fontFamily: "Arial", fontSize: size, color: BPS_BLUE })];
  const lines = [para([txt("BADAN PUSAT STATISTIK", marks)], { textAlign: "left" })];
  if (meta.region.trim()) lines.push(para([txt(meta.region.toUpperCase(), marks)], { textAlign: "left" }));
  return lines;
}

function starterContent(kind: SectionKind, meta: PublicationMeta, chapterNo: number, layout: PageLayout): { title: string; content: JSONContent } {
  const doc = (...content: JSONContent[]): JSONContent => ({ type: "doc", content });
  const T = meta.title || "Judul Publikasi";
  switch (kind) {
    case "kover-depan":
      return {
        title: "Kover Depan",
        content: doc(
          para([txt(`Katalog: ${meta.catalogNo || "…"}`, [style({ fontSize: "9pt" })])], { textAlign: "right" }),
          para([txt(T, [{ type: "bold" }, style({ fontSize: "30pt", color: "#123a6b" })])], { spaceBefore: 120, lineHeight: 1.1 }),
          ...(meta.subtitle ? [para([txt(meta.subtitle, [style({ fontSize: "16pt", color: "#123a6b" })])])] : []),
          para([txt(meta.edition, [{ type: "bold" }, style({ fontSize: "20pt", color: BPS_BLUE })])], { spaceBefore: 12 }),
          para("", { spaceBefore: 220 }),
          ...bpsName(meta),
        ),
      };
    case "judul-utama":
      return {
        title: "Halaman Judul Utama",
        content: doc(
          para([txt(T, [{ type: "bold" }, style({ fontSize: "22pt" })])], { textAlign: "center", spaceBefore: 120 }),
          ...(meta.subtitle ? [para([txt(meta.subtitle, [style({ fontSize: "14pt" })])], { textAlign: "center" })] : []),
          para([txt(meta.edition, [style({ fontSize: "14pt" })])], { textAlign: "center", spaceBefore: 8 }),
          para("", { spaceBefore: 200 }),
          ...bpsName(meta).map((n) => ({ ...n, attrs: { ...n.attrs, textAlign: "center" } })),
        ),
      };
    case "katalog": {
      const row = (k: string, v: string) => para([txt(`${k}: `, [{ type: "bold" }]), txt(v)], { spaceAfter: 0 });
      return {
        title: "Halaman Katalog",
        content: doc(
          para([txt(T, [{ type: "bold" }])], { spaceBefore: 260 }),
          para(meta.edition ? `Edisi ${meta.edition}` : "Edisi …"),
          row("Katalog", meta.catalogNo || "…"),
          row("Nomor Publikasi", meta.publicationNo || "…"),
          ...(meta.issn ? [row("ISSN", meta.issn)] : []),
          ...(meta.isbn ? [row("ISBN", meta.isbn)] : []),
          para("", { spaceAfter: 6 }),
          row("Ukuran Buku", `${cm(layout.width)} cm x ${cm(layout.height)} cm`),
          row("Jumlah Halaman", "…"),
          para("", { spaceAfter: 6 }),
          row("Penyusun Naskah", "…"),
          row("Penyunting", "…"),
          row("Pembuat Kover", "…"),
          row("Penerbit", "©Badan Pusat Statistik"),
          para("", { spaceAfter: 6 }),
          para([txt("Dilarang mereproduksi dan/atau menggandakan sebagian atau seluruh isi buku ini untuk tujuan komersial tanpa izin tertulis dari Badan Pusat Statistik", [{ type: "italic" }])]),
        ),
      };
    }
    case "tim-penyusun":
      return {
        title: "Tim Penyusun",
        content: doc(
          para([txt("Tim Penyusun", [{ type: "bold" }, style({ fontSize: "14pt" })])], { textAlign: "center" }),
          para([txt(T, [{ type: "bold" }])], { textAlign: "center" }),
          para(meta.edition, { textAlign: "center", spaceAfter: 18 }),
          ...["Pengarah:", "Penanggung Jawab:", "Penyunting:", "Penulis Naskah:", "Penata Letak:", "Pembuat Kover:"].flatMap((r) => [
            para([txt(r, [{ type: "bold" }])], { textAlign: "center", spaceBefore: 10 }),
            para("Nama Lengkap", { textAlign: "center" }),
          ]),
        ),
      };
    case "kata-pengantar":
    case "sambutan":
    case "abstraksi": {
      const label = SECTION_INFO[kind].label;
      return {
        title: label,
        content: doc(
          heading(1, label),
          para(`${T} merupakan publikasi yang … Tuliskan latar belakang, tujuan, dan cakupan publikasi pada bagian ini.`, { textAlign: "justify", firstLine: 10 }),
          para("Kepada semua pihak yang telah berpartisipasi dalam penyusunan publikasi ini, kami sampaikan penghargaan dan terima kasih.", { textAlign: "justify", firstLine: 10 }),
          ...(kind === "abstraksi" ? [] : [
            para(`Jakarta, ${new Date().toLocaleDateString("id-ID", { month: "long", year: "numeric" })}`, { textAlign: "right", spaceBefore: 24 }),
            para("Kepala Badan Pusat Statistik", { textAlign: "right" }),
            para([txt("Nama Pejabat", [{ type: "bold" }])], { textAlign: "right", spaceBefore: 48 }),
          ]),
        ),
      };
    }
    case "daftar-isi":
    case "daftar-tabel":
    case "daftar-gambar":
      return { title: SECTION_INFO[kind].label, content: doc(heading(1, SECTION_INFO[kind].label)) };
    case "bab": {
      const name = chapterNo === 1 ? "Pendahuluan" : chapterNo === 2 ? "Metodologi" : "Judul Bab";
      return {
        title: name,
        content: doc(
          heading(1, name),
          heading(2, "Latar Belakang"),
          para("Tulis narasi di sini. Satu baris paragraf idealnya terdiri atas 50–75 karakter termasuk spasi dan tanda baca.", { textAlign: "justify", firstLine: 10 }),
          heading(2, "Tujuan"),
          para("Tujuan penyusunan publikasi ini adalah:", { textAlign: "justify" }),
          {
            type: "orderedList",
            attrs: { start: 1, listStyle: "decimal" },
            content: ["menyajikan …;", "memberikan gambaran …."].map((t) => ({ type: "listItem", content: [para(t)] })),
          },
        ),
      };
    }
    case "daftar-pustaka":
      return {
        title: "Daftar Pustaka",
        content: doc(
          heading(1, "Daftar Pustaka"),
          para("Badan Pusat Statistik. (2023). Pedoman Pembuatan Publikasi BPS Edisi 2023. Jakarta: Badan Pusat Statistik.", { hanging: 10 }),
        ),
      };
    case "glosarium":
    case "lampiran":
    case "penjelasan-umum":
      return { title: SECTION_INFO[kind].label, content: doc(heading(1, SECTION_INFO[kind].label), para("")) };
    case "kover-belakang":
      return {
        title: "Kover Belakang",
        content: doc(
          para("", { spaceBefore: 300 }),
          para([txt("Sinopsis singkat isi publikasi …", [{ type: "italic" }])], { textAlign: "center" }),
          para("", { spaceBefore: 120 }),
          ...bpsName(meta, "12pt").map((n) => ({ ...n, attrs: { ...n.attrs, textAlign: "center" } })),
          para([txt("Jl. Dr. Sutomo 6-8 Jakarta 10710 · www.bps.go.id", [style({ fontSize: "8pt" })])], { textAlign: "center" }),
        ),
      };
    case "halaman":
    default:
      return {
        title: "Halaman",
        content: doc(
          para([txt(T, [{ type: "bold" }, style({ fontSize: "24pt", color: "#123a6b" })])]),
          para(meta.edition),
          para("Mulai menulis di sini…", { spaceBefore: 12 }),
        ),
      };
  }
}

export function makeSection(kind: SectionKind, meta: PublicationMeta, layout: PageLayout, chapterNo = 1): Section {
  const { title, content } = starterContent(kind, meta, chapterNo, layout);
  const required = ["kover-depan", "judul-utama", "katalog", "tim-penyusun", "kata-pengantar", "daftar-isi", "daftar-pustaka", "kover-belakang"].includes(kind);
  return { id: newId(), kind, title, required, content };
}

export function createPublication(t: Template, meta: PublicationMeta, layout: PageLayout): Publication {
  const now = new Date().toISOString();
  let chapter = 0;
  const sections = t.sections.map((k) => makeSection(k, meta, layout, k === "bab" ? ++chapter : 0));
  return { id: newId(), version: 1, templateId: t.id, createdAt: now, updatedAt: now, meta, layout, sections };
}

export const EMPTY_META: PublicationMeta = {
  title: "",
  subtitle: "",
  titleEn: "",
  edition: String(new Date().getFullYear()),
  region: "",
  catalogNo: "",
  publicationNo: "",
  issn: "",
  isbn: "",
};
