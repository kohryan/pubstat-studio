// Ruang kerja: ribbon, panel struktur publikasi, kanvas halaman, panel cek pedoman, bilah status.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Editor, JSONContent } from "@tiptap/react";
import type { LayoutReport } from "../editor/extensions";
import { documentChecks } from "../model/checks";
import { buildPagePlan, type PlanItem } from "../model/pageplan";
import { TEMPLATES, makeSection } from "../model/templates";
import { SECTION_INFO, type PageLayout, type Publication, type PublicationMeta, type SectionKind } from "../model/types";
import { Icon } from "./Icon";
import { PageSetupDialog } from "./LayoutDialog";
import { Ribbon } from "./Ribbon";
import { SectionView } from "./SectionView";
import { PAGE_GAP, Sheets, geometry } from "./Sheets";
import { TocView, type TocEntry } from "./TocView";

interface Props {
  doc: Publication;
  setDoc: (fn: (d: Publication) => Publication) => void;
  saveState: "saved" | "saving" | "dirty" | "error";
  onSaveNow: () => void;
  onDownload: () => void;
  onHome: () => void;
}

const TOC_KINDS: SectionKind[] = ["daftar-isi", "daftar-tabel", "daftar-gambar"];
const IN_TOC: SectionKind[] = ["sambutan", "kata-pengantar", "abstraksi", "daftar-isi", "daftar-tabel", "daftar-gambar", "penjelasan-umum", "bab", "daftar-pustaka", "glosarium", "lampiran"];
const ADDABLE: SectionKind[] = ["bab", "sambutan", "abstraksi", "daftar-tabel", "daftar-gambar", "penjelasan-umum", "glosarium", "lampiran", "halaman"];
const GROUP_LABEL: Record<string, string> = { kover: "Kover", pendahuluan: "Pendahuluan (i, ii, …)", isi: "Isi (1, 2, …)", penutup: "Penutup" };

function countWords(c: JSONContent | undefined): number {
  if (!c) return 0;
  let n = c.text ? c.text.split(/\s+/).filter(Boolean).length : 0;
  c.content?.forEach((k) => (n += countWords(k)));
  return n;
}

/** Urutan penyisipan bagian baru: pendahuluan sebelum bab pertama, penutup sebelum kover belakang. */
function insertIndex(doc: Publication, kind: SectionKind) {
  const s = doc.sections;
  const group = SECTION_INFO[kind].group;
  const lastIdx = (pred: (k: SectionKind) => boolean) => s.reduce((acc, x, i) => (pred(x.kind) ? i : acc), -1);
  if (group === "pendahuluan") {
    const firstIsi = s.findIndex((x) => ["isi", "penutup"].includes(SECTION_INFO[x.kind].group) || x.kind === "kover-belakang");
    return firstIsi === -1 ? s.length : firstIsi;
  }
  if (kind === "bab" || kind === "halaman") {
    const last = lastIdx((k) => k === kind || SECTION_INFO[k].group === "pendahuluan" || k === "kover-depan");
    return last + 1;
  }
  const back = s.findIndex((x) => x.kind === "kover-belakang");
  return back === -1 ? s.length : back;
}

export function Workspace({ doc, setDoc, saveState, onSaveNow, onDownload, onHome }: Props) {
  const [reports, setReports] = useState<Record<string, LayoutReport>>({});
  const [active, setActive] = useState<{ id: string; editor: Editor } | null>(null);
  const editors = useRef(new Map<string, Editor>());
  const [zoom, setZoom] = useState(1);
  const [showGuides, setShowGuides] = useState(true);
  const [showNav, setShowNav] = useState(true);
  const [showInspector, setShowInspector] = useState(true);
  const [pageSetup, setPageSetup] = useState(false);
  const [inspectorTab, setInspectorTab] = useState<"cek" | "dokumen">("cek");
  const [addOpen, setAddOpen] = useState(false);
  const [currentPage, setCurrentPage] = useState(1);
  const canvasRef = useRef<HTMLDivElement>(null);
  const itemRefs = useRef(new Map<string, HTMLDivElement>());

  const template = TEMPLATES.find((t) => t.id === doc.templateId);
  const isBook = template?.category === "buku";

  const onReport = useCallback((id: string, r: LayoutReport) => {
    setReports((prev) => {
      const old = prev[id];
      if (old && old.pages === r.pages && old.overflow === r.overflow && JSON.stringify(old.headings) === JSON.stringify(r.headings)) return prev;
      return { ...prev, [id]: r };
    });
  }, []);
  const onChange = useCallback((id: string, content: JSONContent) => {
    setDoc((d) => ({ ...d, sections: d.sections.map((s) => (s.id === id ? { ...s, content } : s)) }));
  }, [setDoc]);
  const onFocusEditor = useCallback((id: string, editor: Editor) => setActive({ id, editor }), []);
  const registerEditor = useCallback((id: string, e: Editor | null) => {
    if (e) editors.current.set(id, e);
    else editors.current.delete(id);
  }, []);

  // Rencana halaman hanya dihitung ulang bila struktur/tata letak/hasil paginasi berubah, bukan tiap ketikan.
  const structureKey = JSON.stringify([doc.sections.map((s) => [s.id, s.kind, s.title]), doc.layout, doc.meta]);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const plan = useMemo(() => buildPagePlan(doc, reports), [structureKey, reports]);

  const tocEntries = useMemo(() => {
    const toc: TocEntry[] = [], tables: TocEntry[] = [], figures: TocEntry[] = [];
    for (const it of plan.items) {
      if (it.type !== "section") continue;
      const s = it.section;
      const r = reports[s.id];
      const label = (page: number) => it.pages[Math.min(page, it.pages.length - 1)]?.label ?? "";
      if (s.kind === "bab") {
        let h2 = 0, tb = 0, fg = 0;
        const n = it.chapterNo;
        const numbered = doc.layout.chapterNumbering;
        toc.push({ level: 1, prefix: `BAB ${n}`, text: it.displayTitle.toUpperCase(), page: label(0) });
        for (const h of r?.headings ?? []) {
          if (h.kind === "heading" && h.level === 2) toc.push({ level: 2, prefix: numbered ? `${n}.${++h2}` : "", text: h.text, page: label(h.page) });
          if (h.kind === "table") tables.push({ level: 2, prefix: `Tabel ${n}.${++tb}`, text: h.text, page: label(h.page) });
          if (h.kind === "figure") figures.push({ level: 2, prefix: `Gambar ${n}.${++fg}`, text: h.text, page: label(h.page) });
        }
      } else if (IN_TOC.includes(s.kind)) {
        toc.push({ level: 0, prefix: "", text: s.title.toUpperCase(), page: label(0) });
      }
    }
    return { "daftar-isi": toc, "daftar-tabel": tables, "daftar-gambar": figures } as Record<string, TocEntry[]>;
  }, [plan, reports, doc.layout.chapterNumbering]);

  const checks = useMemo(() => documentChecks(doc, plan, reports), [plan, reports, doc]);
  const words = useMemo(() => doc.sections.reduce((n, s) => n + countWords(s.content), 0), [doc.sections]);

  const updateLayout = (patch: Partial<PageLayout>) => setDoc((d) => ({ ...d, layout: { ...d.layout, ...patch } }));
  const updateMeta = (patch: Partial<PublicationMeta>) => setDoc((d) => ({ ...d, meta: { ...d.meta, ...patch } }));

  const addSection = (kind: SectionKind) => {
    const chapterNo = doc.sections.filter((s) => s.kind === "bab").length + 1;
    const sec = makeSection(kind, doc.meta, doc.layout, chapterNo);
    if (kind === "bab") sec.title = `Bab ${chapterNo}`;
    setDoc((d) => {
      const idx = insertIndex(d, kind);
      const sections = [...d.sections];
      sections.splice(idx, 0, sec);
      return { ...d, sections };
    });
    setAddOpen(false);
    setTimeout(() => scrollTo(sec.id), 100);
  };
  const moveSection = (id: string, dir: -1 | 1) =>
    setDoc((d) => {
      const i = d.sections.findIndex((s) => s.id === id);
      const j = i + dir;
      if (i < 0 || j < 0 || j >= d.sections.length) return d;
      const sections = [...d.sections];
      [sections[i], sections[j]] = [sections[j], sections[i]];
      return { ...d, sections };
    });
  const removeSection = (id: string) => {
    const s = doc.sections.find((x) => x.id === id);
    if (!s) return;
    const warn = s.required ? `“${s.title}” adalah bagian wajib menurut pedoman. ` : "";
    if (!confirm(`${warn}Hapus bagian “${s.title}”? Isinya ikut terhapus.`)) return;
    setDoc((d) => ({ ...d, sections: d.sections.filter((x) => x.id !== id) }));
  };
  const renameSection = (id: string) => {
    const s = doc.sections.find((x) => x.id === id);
    const t = s && prompt("Nama bagian:", s.title);
    if (t && t.trim()) setDoc((d) => ({ ...d, sections: d.sections.map((x) => (x.id === id ? { ...x, title: t.trim() } : x)) }));
  };

  function scrollTo(id: string) {
    const el = itemRefs.current.get(id);
    const c = canvasRef.current;
    if (el && c) c.scrollTo({ top: el.offsetTop * zoom - 16, behavior: "smooth" });
    editors.current.get(id)?.commands.focus("start", { scrollIntoView: false });
  }

  // Ctrl/⌘+S
  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") { e.preventDefault(); onSaveNow(); }
    };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [onSaveNow]);

  const g = geometry(doc.layout);
  const onScroll = () => {
    const c = canvasRef.current;
    if (!c) return;
    setCurrentPage(Math.min(plan.totalPages, Math.max(1, Math.floor((c.scrollTop / zoom - 24 + g.H / 3) / g.pitch) + 1)));
  };

  const stackH = plan.totalPages * g.pitch - PAGE_GAP + 48;
  const stackW = g.stackW + 80;

  const renderItem = (it: PlanItem) => {
    if (it.type === "blank") {
      return (
        <div key={it.key} className="plan-item">
          <Sheets layout={doc.layout} pages={[it.page]} showGuides={false} blankReason={it.reason} />
        </div>
      );
    }
    const s = it.section;
    return (
      <div key={it.key} className={`plan-item ${active?.id === s.id ? "active" : ""}`} ref={(el) => { if (el) itemRefs.current.set(s.id, el); else itemRefs.current.delete(s.id); }}>
        <div className="item-label">{SECTION_INFO[s.kind].label}{s.kind === "bab" ? ` ${it.chapterNo}` : ""}</div>
        {TOC_KINDS.includes(s.kind) ? (
          <TocView section={s} layout={doc.layout} pages={it.pages} entries={tocEntries[s.kind] ?? []} showGuides={showGuides} onReport={onReport} />
        ) : (
          <SectionView
            section={s}
            layout={doc.layout}
            pages={it.pages}
            chapterNo={it.chapterNo}
            showGuides={showGuides}
            onReport={onReport}
            onChange={onChange}
            onFocusEditor={onFocusEditor}
            registerEditor={registerEditor}
          />
        )}
      </div>
    );
  };

  const errors = checks.filter((c) => c.level === "error").length;
  const warns = checks.filter((c) => c.level === "warn").length;

  return (
    <div className="workspace">
      <div className="titlebar">
        <button type="button" className="tb-home" onClick={onHome} title="Halaman awal"><Icon name="home" size={15} /></button>
        <span className="tb-title">{doc.meta.title || "Tanpa judul"}</span>
        <span className="tb-sub">{template?.name}</span>
        <span className={`tb-save ${saveState}`}>
          {saveState === "saved" ? "Tersimpan" : saveState === "saving" ? "Menyimpan…" : saveState === "error" ? "Gagal menyimpan" : "Belum disimpan"}
        </span>
      </div>

      <Ribbon
        editor={active?.editor ?? null}
        layout={doc.layout}
        onLayout={updateLayout}
        onOpenPageSetup={() => setPageSetup(true)}
        zoom={zoom}
        setZoom={setZoom}
        showGuides={showGuides}
        setShowGuides={setShowGuides}
        showNav={showNav}
        setShowNav={setShowNav}
        showInspector={showInspector}
        setShowInspector={setShowInspector}
        onAddChapter={() => addSection(isBook ? "bab" : "halaman")}
        onHome={onHome}
        onSave={onSaveNow}
        onDownload={onDownload}
      />

      <div className="ws-main">
        {showNav && (
          <aside className="nav">
            <div className="panel-head">
              <span>Struktur Publikasi</span>
              <div className="rb-dd">
                <button type="button" className="icon-btn" title="Tambah bagian" onClick={() => setAddOpen(!addOpen)}><Icon name="plus" size={15} /></button>
                {addOpen && (
                  <div className="rb-menu right">
                    {ADDABLE.filter((k) => isBook ? k !== "halaman" : ["halaman", "bab"].includes(k)).map((k) => (
                      <button key={k} type="button" className="menu-item" onClick={() => addSection(k)}>{SECTION_INFO[k].label}</button>
                    ))}
                  </div>
                )}
              </div>
            </div>
            <div className="nav-list">
              {(() => {
                // Urutan sesuai dokumen; judul kelompok muncul tiap kali kelompok berganti.
                const items = plan.items.filter((it): it is Extract<PlanItem, { type: "section" }> => it.type === "section");
                let prevGroup = "";
                return items.map((it) => {
                  const s = it.section;
                  const grp = SECTION_INFO[s.kind].group;
                  const header = grp !== prevGroup ? GROUP_LABEL[grp] : null;
                  prevGroup = grp;
                  const first = it.pages[0], last = it.pages[it.pages.length - 1];
                  const range = first.label ? (first === last ? first.label : `${first.label}–${last.label}`) : "";
                  return (
                    <div key={s.id}>
                      {header && <div className="nav-group-title">{header}</div>}
                      <div className={`nav-item ${active?.id === s.id ? "on" : ""}`} onClick={() => scrollTo(s.id)} onDoubleClick={() => renameSection(s.id)} title="Klik untuk menuju, klik ganda untuk mengganti nama">
                        <div className="nav-thumb" style={{ aspectRatio: `${doc.layout.width} / ${doc.layout.height}` }}>
                          <span>{it.pages.length}</span>
                        </div>
                        <div className="nav-text">
                          <strong>{s.kind === "bab" ? `Bab ${it.chapterNo}. ${it.displayTitle}` : s.title}</strong>
                          <span>{it.pages.length} hlm {range && `· ${range}`} {s.required && <em className="req">wajib</em>}</span>
                        </div>
                        <div className="nav-actions" onClick={(e) => e.stopPropagation()}>
                          <button type="button" className="icon-btn" title="Naik" onClick={() => moveSection(s.id, -1)}><Icon name="up" size={12} /></button>
                          <button type="button" className="icon-btn" title="Turun" onClick={() => moveSection(s.id, 1)}><Icon name="down" size={12} /></button>
                          <button type="button" className="icon-btn" title="Hapus bagian" onClick={() => removeSection(s.id)}><Icon name="trash" size={12} /></button>
                        </div>
                      </div>
                    </div>
                  );
                });
              })()}
            </div>
          </aside>
        )}

        <div className="canvas" ref={canvasRef} onScroll={onScroll}>
          <div className="canvas-sizer" style={{ width: stackW * zoom, height: stackH * zoom }}>
            <div className="canvas-inner" style={{ transform: `scale(${zoom})`, width: stackW }}>
              {plan.items.map(renderItem)}
            </div>
          </div>
        </div>

        {showInspector && (
          <aside className="inspector">
            <div className="panel-tabs">
              <button type="button" className={inspectorTab === "cek" ? "on" : ""} onClick={() => setInspectorTab("cek")}>
                Cek Pedoman {errors + warns > 0 && <span className="badge">{errors + warns}</span>}
              </button>
              <button type="button" className={inspectorTab === "dokumen" ? "on" : ""} onClick={() => setInspectorTab("dokumen")}>Dokumen</button>
            </div>
            {inspectorTab === "cek" ? (
              <ul className="checks pad">
                {checks.map((c, i) => (
                  <li key={i} className={`chk ${c.level}`}>
                    <Icon name={c.level === "ok" ? "check" : c.level === "info" ? "info" : "warn"} size={14} />
                    <span>{c.text}{c.ref && <em> (pedoman {c.ref})</em>}</span>
                  </li>
                ))}
              </ul>
            ) : (
              <div className="meta-form">
                {([
                  ["title", "Judul publikasi (running title halaman genap)"],
                  ["subtitle", "Anak judul"],
                  ["titleEn", "Judul bahasa Inggris"],
                  ["edition", "Edisi / tahun"],
                  ["region", "Wilayah BPS penerbit"],
                  ["catalogNo", "Nomor katalog"],
                  ["publicationNo", "Nomor publikasi"],
                  ["issn", "ISSN"],
                  ["isbn", "ISBN"],
                ] as [keyof PublicationMeta, string][]).map(([k, label]) => (
                  <label key={k} className="field">
                    <span>{label}</span>
                    <input value={doc.meta[k]} onChange={(e) => updateMeta({ [k]: e.target.value })} />
                  </label>
                ))}
                <p className="muted small">Perubahan identitas langsung memperbarui running title. Teks di kover/katalog yang sudah dibuat tidak berubah otomatis.</p>
                <button type="button" className="btn ghost" onClick={() => setPageSetup(true)}><Icon name="margins" size={14} /> Pengaturan halaman…</button>
              </div>
            )}
          </aside>
        )}
      </div>

      <footer className="statusbar">
        <span>Halaman {currentPage} dari {plan.totalPages}</span>
        <span>{words.toLocaleString("id-ID")} kata</span>
        <span>{(doc.layout.width / 10).toLocaleString("id-ID")} × {(doc.layout.height / 10).toLocaleString("id-ID")} cm</span>
        <span className={errors ? "st-err" : warns ? "st-warn" : "st-ok"}>
          {errors ? `${errors} masalah pedoman` : warns ? `${warns} peringatan` : "Sesuai pedoman"}
        </span>
        <span className="spacer" />
        <span>Bahasa Indonesia</span>
        <button type="button" className="icon-btn" onClick={() => setZoom(Math.max(0.3, +(zoom - 0.1).toFixed(2)))}>−</button>
        <input type="range" min={30} max={200} value={Math.round(zoom * 100)} onChange={(e) => setZoom(Number(e.target.value) / 100)} />
        <button type="button" className="icon-btn" onClick={() => setZoom(Math.min(3, +(zoom + 0.1).toFixed(2)))}>+</button>
        <span className="zoom-val">{Math.round(zoom * 100)}%</span>
      </footer>

      {pageSetup && (
        <PageSetupDialog layout={doc.layout} isBook={!!isBook} onCancel={() => setPageSetup(false)} onApply={(l) => { setDoc((d) => ({ ...d, layout: l })); setPageSetup(false); }} />
      )}
    </div>
  );
}
