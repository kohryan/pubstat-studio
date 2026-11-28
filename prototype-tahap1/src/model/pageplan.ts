// Penyusunan urutan halaman fisik sesuai pedoman 4.1.2–4.1.5:
// - format bolak-balik: jumlah halaman genap, halaman ganjil = rekto (kanan);
// - halaman kosong setelah kover depan;
// - pendahuluan bernomor romawi mulai dari halaman judul utama, jumlahnya genap;
// - isi bernomor arab mulai 1, setiap bab dimulai di halaman ganjil;
// - running title mulai halaman isi: halaman genap = judul buku, ganjil = judul bab.
import type { LayoutReport } from "../editor/extensions";
import { SECTION_INFO, toRoman, type Publication, type Section } from "./types";

export interface PageInfo {
  physical: number; // 1-based
  recto: boolean;
  label: string | null; // nomor halaman tercetak
  runningTitle: string | null;
  blank: boolean;
}

export type PlanItem =
  | { type: "blank"; key: string; page: PageInfo; reason: string }
  | { type: "section"; key: string; section: Section; pages: PageInfo[]; chapterNo: number; displayTitle: string };

export interface PagePlan {
  items: PlanItem[];
  totalPages: number;
  romanCount: number;
}

export function chapterTitle(section: Section, report?: LayoutReport) {
  const h1 = report?.headings.find((h) => h.level === 1 && h.text.trim());
  return h1?.text.trim() || section.title;
}

export function buildPagePlan(doc: Publication, reports: Record<string, LayoutReport>): PagePlan {
  const { layout, meta } = doc;
  const facing = layout.facingPages;
  const items: PlanItem[] = [];
  let physical = 0;
  let roman = 0;
  let arabic = 0;
  let chapter = 0;
  let inFront = false; // sedang di bagian pendahuluan
  let blankN = 0;

  const isRecto = (p: number) => !facing || p % 2 === 1;
  const blank = (reason: string, label: string | null = null) => {
    physical += 1;
    items.push({
      type: "blank",
      key: `blank-${blankN++}`,
      reason,
      page: { physical, recto: isRecto(physical), label, runningTitle: null, blank: true },
    });
  };

  doc.sections.forEach((section, idx) => {
    const info = SECTION_INFO[section.kind];
    const report = reports[section.id];
    const count = Math.max(1, report?.pages ?? 1);

    // Penutupan bagian pendahuluan: jumlah halaman romawi harus genap.
    if (facing && inFront && info.numbering !== "roman") {
      if (roman % 2 === 1) { roman += 1; blank("Halaman kosong — jumlah halaman pendahuluan harus genap", null); }
      inFront = false;
    }
    if (info.numbering === "roman") inFront = true;

    if (section.kind === "bab") chapter += 1;
    // Bab dimulai pada halaman ganjil (rekto).
    if (facing && section.kind === "bab" && physical % 2 === 1) {
      if (arabic > 0) arabic += 1;
      blank("Halaman kosong — bab dimulai pada halaman ganjil", null);
    }
    // Kover belakang berada di halaman genap agar total halaman genap.
    if (facing && section.kind === "kover-belakang" && physical % 2 === 0) {
      blank("Halaman kosong — total halaman buku harus genap");
    }

    const displayTitle = section.kind === "bab" ? chapterTitle(section, report) : section.title;
    const pages: PageInfo[] = [];
    for (let i = 0; i < count; i++) {
      physical += 1;
      let label: string | null = null;
      let running: string | null = null;
      if (info.numbering === "roman") {
        roman += 1;
        label = section.kind === "judul-utama" ? null : toRoman(roman);
      } else if (info.numbering === "arabic") {
        arabic += 1;
        label = String(arabic);
        const chapterOpener = section.kind === "bab" && i === 0;
        if (!chapterOpener && layout.runningTitlePos !== "none") {
          running = arabic % 2 === 0 ? meta.title || "Judul Publikasi" : displayTitle;
        }
      }
      pages.push({ physical, recto: isRecto(physical), label, runningTitle: running, blank: false });
    }
    items.push({ type: "section", key: section.id, section, pages, chapterNo: section.kind === "bab" ? chapter : 0, displayTitle });

    // Sisi belakang kover depan dibiarkan kosong (Gambar 12 pedoman).
    if (facing && section.kind === "kover-depan" && idx < doc.sections.length - 1) blank("Halaman kosong setelah kover depan");
  });

  return { items, totalPages: physical, romanCount: roman };
}
