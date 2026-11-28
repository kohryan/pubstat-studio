// Lembar halaman (kertas), margin, nomor halaman, dan running title.
import type { CSSProperties, ReactNode } from "react";
import type { PageInfo } from "../model/pageplan";
import { px, type PageLayout } from "../model/types";

export const PAGE_GAP = 28;

export interface Geometry {
  W: number; H: number; pitch: number;
  top: number; bottom: number; inside: number; outside: number;
  bodyW: number; bodyH: number;
  x0: number; // posisi x bidang cetak di dalam tumpukan halaman
  stackW: number;
}

export function geometry(l: PageLayout): Geometry {
  const W = px(l.width), H = px(l.height);
  const top = px(l.margins.top), bottom = px(l.margins.bottom);
  const inside = px(l.margins.inside), outside = px(l.margins.outside);
  const x0 = l.facingPages ? Math.max(inside, outside) : inside;
  return {
    W, H, pitch: H + PAGE_GAP, top, bottom, inside, outside,
    bodyW: W - inside - outside, bodyH: H - top - bottom,
    x0, stackW: l.facingPages ? W + Math.abs(inside - outside) : W,
  };
}

/** Margin kiri suatu halaman: rekto (kanan) → inside di kiri; verso (kiri) → outside di kiri. */
export const leftMargin = (g: Geometry, p: PageInfo, facing: boolean) => (!facing || p.recto ? g.inside : g.outside);

interface SheetsProps {
  layout: PageLayout;
  pages: PageInfo[];
  showGuides: boolean;
  variant?: "cover" | "normal";
  children?: ReactNode;
  pageOverlay?: (p: PageInfo, i: number) => ReactNode;
  style?: CSSProperties;
  className?: string;
  blankReason?: string;
}

export function Sheets({ layout, pages, showGuides, variant = "normal", children, pageOverlay, style, className, blankReason }: SheetsProps) {
  const g = geometry(layout);
  const height = pages.length * g.pitch - PAGE_GAP;
  return (
    <div className={`sheet-stack ${className ?? ""}`} style={{ width: g.stackW, height, ...style }}>
      {pages.map((p, i) => {
        const lm = leftMargin(g, p, layout.facingPages);
        const left = g.x0 - lm;
        return (
          <div
            key={i}
            className={`sheet ${variant === "cover" ? "sheet-cover" : ""} ${layout.color === "hitam-putih" ? "bw" : ""}`}
            style={{ left, top: i * g.pitch, width: g.W, height: g.H }}
            data-physical={p.physical}
          >
            {showGuides && (
              <div className="guide" style={{ left: lm, top: g.top, width: g.bodyW, height: g.bodyH }} />
            )}
            {p.blank && <div className="blank-note">{blankReason ?? "Halaman kosong"}</div>}
            <Folio layout={layout} page={p} g={g} lm={lm} />
            {pageOverlay?.(p, i)}
          </div>
        );
      })}
      {children}
    </div>
  );
}

function Folio({ layout, page, g, lm }: { layout: PageLayout; page: PageInfo; g: Geometry; lm: number }) {
  if (page.blank || (!page.label && !page.runningTitle)) return null;
  const verso = layout.facingPages && !page.recto;
  const num = page.label;
  const rt = page.runningTitle;
  const numPos = layout.pageNumberPos;
  const rtPos = layout.runningTitlePos;

  const bandStyle = (where: "top" | "bottom"): CSSProperties => ({
    left: lm,
    width: g.bodyW,
    ...(where === "bottom" ? { top: g.H - g.bottom, height: g.bottom } : { top: 0, height: g.top }),
  });
  const side = (): CSSProperties => {
    const w = verso ? g.outside : g.outside;
    return { top: g.top, height: g.bodyH, width: w, ...(verso ? { left: 0 } : { left: g.W - w }) };
  };

  // Nomor + running title dalam satu baris di header/footer; nomor di sisi luar.
  const inline = (where: "top" | "bottom", showNum: boolean, showRt: boolean) => (
    <div className={`folio-band ${where}`} style={bandStyle(where)}>
      <div className="folio-row" style={{ justifyContent: verso ? "flex-start" : "flex-end" }}>
        {verso ? (
          <>{showNum && num && <b className="folio-num">{num}</b>}{showRt && rt && <span className="folio-rt">{rt}</span>}</>
        ) : (
          <>{showRt && rt && <span className="folio-rt">{rt}</span>}{showNum && num && <b className="folio-num">{num}</b>}</>
        )}
      </div>
    </div>
  );

  const parts: ReactNode[] = [];
  const rtWhere = rtPos === "header" ? "top" : rtPos === "footer" ? "bottom" : null;
  const numWhere = numPos === "header-outside" ? "top" : numPos === "outside-margin" ? null : "bottom";

  if (numPos === "footer-center") {
    if (num) parts.push(<div key="c" className="folio-band bottom center" style={bandStyle("bottom")}><b className="folio-num">{num}</b></div>);
    if (rtWhere) parts.push(<div key="r">{inline(rtWhere, false, true)}</div>);
  } else if (numWhere && numWhere === rtWhere) {
    parts.push(<div key="b">{inline(numWhere, true, true)}</div>);
  } else {
    if (numWhere) parts.push(<div key="n">{inline(numWhere, true, false)}</div>);
    if (rtWhere) parts.push(<div key="r">{inline(rtWhere, false, true)}</div>);
  }
  if (rtPos === "outside-margin" || numPos === "outside-margin") {
    parts.push(
      <div key="s" className={`folio-side ${verso ? "verso" : "recto"}`} style={side()}>
        {rtPos === "outside-margin" && rt && <span className="folio-rt">{rt}</span>}
        {numPos === "outside-margin" && num && <b className="folio-num">{num}</b>}
      </div>,
    );
  }
  return <>{parts}</>;
}
