// Pemeriksaan kesesuaian dokumen terhadap Pedoman Pembuatan Publikasi BPS 2023.
import type { LayoutReport } from "../editor/extensions";
import type { PagePlan } from "./pageplan";
import { TEMPLATES } from "./templates";
import { SECTION_INFO, type PageLayout, type Publication, type SectionKind } from "./types";

export type Level = "ok" | "warn" | "error" | "info";
export interface Check {
  level: Level;
  text: string;
  ref?: string; // rujukan bagian pedoman
}

export function layoutChecks(l: PageLayout, isBook: boolean): Check[] {
  const out: Check[] = [];
  if (isBook) {
    out.push(
      l.margins.inside >= 15
        ? { level: "ok", text: `Inside margin ${fmt(l.margins.inside)} cm (minimal 1,5 cm).`, ref: "4.1.2" }
        : { level: "error", text: `Inside margin ${fmt(l.margins.inside)} cm kurang dari minimal 1,5 cm.`, ref: "4.1.2" },
    );
    if (!l.facingPages) out.push({ level: "warn", text: "Publikasi buku harus dibuat bolak-balik (facing pages).", ref: "4.1.2" });
  }
  if (l.pageNumberPos === "header-outside") out.push({ level: "warn", text: "Nomor halaman di header tidak lazim, sebaiknya dihindari.", ref: "4.1.3" });
  if (l.runningTitlePos === "header") out.push({ level: "warn", text: "Running title di header tidak lazim, sebaiknya di footer atau sisi luar.", ref: "4.1.4" });
  if (l.margins.outside < 10 && (l.runningTitlePos === "outside-margin" || l.pageNumberPos === "outside-margin"))
    out.push({ level: "warn", text: "Outside margin sempit: nomor/running title di sisi luar bisa terpotong saat perapihan.", ref: "4.1.2" });
  if (isBook && (l.baseSize < 8 || l.baseSize > 11))
    out.push({ level: "info", text: `Teks isi ${l.baseSize} pt. Orang dewasa nyaman membaca 8–11 pt.`, ref: "2.6" });
  const bodyMm = l.width - l.margins.inside - l.margins.outside;
  const charsPerLine = Math.round(bodyMm / (l.baseSize * 0.3528 * 0.5) / Math.max(1, l.columns));
  if (charsPerLine > 95) out.push({ level: "info", text: `±${charsPerLine} karakter per baris; idealnya 50–75. Pertimbangkan huruf lebih besar atau kolom.`, ref: "2.6" });
  return out;
}

const REQUIRED_BOOK: SectionKind[] = ["kover-depan", "judul-utama", "katalog", "tim-penyusun", "kata-pengantar", "daftar-isi", "daftar-pustaka", "kover-belakang"];

export function documentChecks(doc: Publication, plan: PagePlan, reports: Record<string, LayoutReport>): Check[] {
  const tpl = TEMPLATES.find((t) => t.id === doc.templateId);
  const isBook = tpl?.category === "buku";
  const out: Check[] = [];
  const kinds = new Set(doc.sections.map((s) => s.kind));

  if (isBook) {
    for (const k of REQUIRED_BOOK) {
      if (!kinds.has(k)) out.push({ level: "error", text: `Bagian wajib belum ada: ${SECTION_INFO[k].label}.`, ref: "4" });
    }
    if (!kinds.has("bab")) out.push({ level: "error", text: "Belum ada bab pada halaman isi.", ref: "4.4" });
    if (doc.layout.facingPages && plan.totalPages % 2 === 1) out.push({ level: "warn", text: `Jumlah halaman ${plan.totalPages} (ganjil); buku harus genap.`, ref: "4.1.2" });
    else out.push({ level: "ok", text: `Jumlah halaman ${plan.totalPages}, genap.`, ref: "4.1.2" });
  }
  if (!doc.meta.title.trim()) out.push({ level: "error", text: "Judul publikasi belum diisi.", ref: "4.2" });
  if (isBook && !doc.meta.catalogNo.trim()) out.push({ level: "warn", text: "Nomor katalog belum diisi.", ref: "3.2" });
  if (isBook && !doc.meta.publicationNo.trim()) out.push({ level: "warn", text: "Nomor publikasi belum diisi.", ref: "3.3" });
  if (isBook && !doc.meta.issn.trim() && !doc.meta.isbn.trim()) out.push({ level: "info", text: "ISSN/ISBN belum diisi (wajib bila publikasi memilikinya).", ref: "3.4–3.5" });

  for (const s of doc.sections) {
    const r = reports[s.id];
    if (r?.overflow) out.push({ level: "warn", text: `${s.title}: isi melebihi satu halaman bidang cetak.` });
    if (s.kind === "bab" && r && !r.headings.some((h) => h.kind === "heading" && h.level === 1))
      out.push({ level: "warn", text: `Bab “${s.title}” belum memiliki Judul Bab.`, ref: "4.1.5" });
  }
  out.push(...layoutChecks(doc.layout, !!isBook));
  return out;
}

const fmt = (mm: number) => (mm / 10).toLocaleString("id-ID", { maximumFractionDigits: 2 });
