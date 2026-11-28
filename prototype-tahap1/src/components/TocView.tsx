// Daftar Isi / Daftar Tabel / Daftar Gambar yang dibuat otomatis dari judul bab,
// subbab, judul tabel, dan judul gambar beserta nomor halamannya.
import { memo, useEffect } from "react";
import type { LayoutReport } from "../editor/extensions";
import type { PageInfo } from "../model/pageplan";
import type { PageLayout, Section } from "../model/types";
import { Sheets, geometry, leftMargin } from "./Sheets";

export interface TocEntry {
  level: number; // 0 = bagian pendahuluan/penutup, 1 = bab, 2 = subbab
  prefix: string;
  text: string;
  page: string;
}

interface Props {
  section: Section;
  layout: PageLayout;
  pages: PageInfo[];
  entries: TocEntry[];
  showGuides: boolean;
  onReport: (id: string, r: LayoutReport) => void;
}

function TocViewImpl({ section, layout, pages, entries, showGuides, onReport }: Props) {
  const g = geometry(layout);
  const rowH = layout.baseSize * 1.9 * (4 / 3);
  const headerH = 90;
  const firstCap = Math.max(1, Math.floor((g.bodyH - headerH) / rowH));
  const nextCap = Math.max(1, Math.floor(g.bodyH / rowH));
  const chunks: TocEntry[][] = [entries.slice(0, firstCap)];
  for (let i = firstCap; i < entries.length; i += nextCap) chunks.push(entries.slice(i, i + nextCap));
  const count = chunks.length;

  useEffect(() => {
    onReport(section.id, { pages: count, headings: [{ kind: "heading", level: 1, text: section.title, page: 0 }], overflow: false });
  }, [count, section.id, section.title, onReport]);

  const empty =
    section.kind === "daftar-isi" ? "Daftar isi akan terisi otomatis dari judul bab dan subbab."
    : section.kind === "daftar-tabel" ? "Belum ada tabel. Beri gaya “Judul Tabel” pada judul tabel agar tercantum di sini."
    : "Belum ada gambar. Beri gaya “Judul Gambar” pada judul gambar agar tercantum di sini.";

  return (
    <Sheets
      layout={layout}
      pages={pages}
      showGuides={showGuides}
      pageOverlay={(p, i) => (
        <div
          className="toc-page"
          style={{ left: leftMargin(g, p, layout.facingPages), top: g.top, width: g.bodyW, height: g.bodyH, fontFamily: `"${layout.baseFont}", Arial, sans-serif`, fontSize: `${layout.baseSize}pt` }}
        >
          {i === 0 && (
            <>
              <h1 className="toc-title">{section.title}</h1>
              <div className="toc-head">Halaman</div>
            </>
          )}
          {i === 0 && entries.length === 0 && <p className="toc-empty">{empty}</p>}
          {(chunks[i] ?? []).map((e, k) => (
            <div key={k} className={`toc-row lvl${e.level}`} style={{ height: rowH }}>
              {e.prefix && <span className="toc-prefix">{e.prefix}</span>}
              <span className="toc-text">{e.text}</span>
              <span className="toc-dots" />
              <span className="toc-num">{e.page}</span>
            </div>
          ))}
        </div>
      )}
    />
  );
}

export const TocView = memo(TocViewImpl);
