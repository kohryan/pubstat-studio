// Ribbon ala MS Word: Beranda, Sisipkan, Tata Letak, Tampilan.
import { useEffect, useReducer, useRef, useState, type ReactNode } from "react";
import type { Editor } from "@tiptap/react";
import { FONTS, FONT_SIZES, SWATCHES } from "../editor/setup";
import { PAPERS, type PageLayout, type PaperId } from "../model/types";
import { paperSize } from "../model/templates";
import { Icon } from "./Icon";

export type RibbonTab = "beranda" | "sisipkan" | "tata-letak" | "tampilan";

interface RibbonProps {
  editor: Editor | null;
  layout: PageLayout;
  onLayout: (patch: Partial<PageLayout>) => void;
  onOpenPageSetup: () => void;
  zoom: number;
  setZoom: (z: number) => void;
  showGuides: boolean;
  setShowGuides: (v: boolean) => void;
  showNav: boolean;
  setShowNav: (v: boolean) => void;
  showInspector: boolean;
  setShowInspector: (v: boolean) => void;
  onAddChapter: () => void;
  onHome: () => void;
  onSave: () => void;
  onDownload: () => void;
}

function useEditorTick(editor: Editor | null) {
  const [, force] = useReducer((x: number) => x + 1, 0);
  useEffect(() => {
    if (!editor) return;
    editor.on("transaction", force);
    editor.on("focus", force);
    return () => {
      editor.off("transaction", force);
      editor.off("focus", force);
    };
  }, [editor]);
}

const Group = ({ label, children }: { label: string; children: ReactNode }) => (
  <div className="rb-group">
    <div className="rb-group-body">{children}</div>
    <div className="rb-group-label">{label}</div>
  </div>
);

interface BtnProps {
  icon: string;
  title: string;
  onClick: () => void;
  active?: boolean;
  disabled?: boolean;
  label?: string;
  big?: boolean;
}
const Btn = ({ icon, title, onClick, active, disabled, label, big }: BtnProps) => (
  <button
    type="button"
    className={`rb-btn ${big ? "big" : ""} ${active ? "active" : ""}`}
    title={title}
    disabled={disabled}
    onMouseDown={(e) => e.preventDefault()}
    onClick={onClick}
  >
    <Icon name={icon} size={big ? 22 : 16} />
    {label && <span>{label}</span>}
  </button>
);

function Dropdown({ icon, label, title, children, disabled }: { icon?: string; label?: string; title: string; children: (close: () => void) => ReactNode; disabled?: boolean }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const h = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    window.addEventListener("mousedown", h);
    return () => window.removeEventListener("mousedown", h);
  }, [open]);
  return (
    <div className="rb-dd" ref={ref}>
      <button type="button" className={`rb-btn ${open ? "active" : ""}`} title={title} disabled={disabled} onMouseDown={(e) => e.preventDefault()} onClick={() => setOpen(!open)}>
        {icon && <Icon name={icon} size={16} />}
        {label && <span>{label}</span>}
        <Icon name="chevron" size={10} />
      </button>
      {open && <div className="rb-menu" onMouseDown={(e) => e.target instanceof HTMLInputElement || e.preventDefault()}>{children(() => setOpen(false))}</div>}
    </div>
  );
}

function ColorMenu({ onPick, onClear, clearLabel }: { onPick: (c: string) => void; onClear: () => void; clearLabel: string }) {
  return (
    <div className="color-menu">
      <div className="swatches">
        {SWATCHES.map((c) => (
          <button key={c} type="button" className="swatch" style={{ background: c }} title={c} onClick={() => onPick(c)} />
        ))}
      </div>
      <label className="color-custom">
        Warna lain… <input type="color" onChange={(e) => onPick(e.target.value)} />
      </label>
      <button type="button" className="menu-item" onClick={onClear}>{clearLabel}</button>
    </div>
  );
}

function TablePicker({ onPick }: { onPick: (r: number, c: number) => void }) {
  const [hover, setHover] = useState<[number, number]>([0, 0]);
  return (
    <div className="table-picker">
      <div className="tp-label">{hover[0] ? `${hover[0]} × ${hover[1]} tabel` : "Sisipkan tabel"}</div>
      <div className="tp-grid" onMouseLeave={() => setHover([0, 0])}>
        {Array.from({ length: 8 }, (_, r) =>
          Array.from({ length: 10 }, (_, c) => (
            <div
              key={`${r}-${c}`}
              className={`tp-cell ${r < hover[0] && c < hover[1] ? "on" : ""}`}
              onMouseEnter={() => setHover([r + 1, c + 1])}
              onClick={() => onPick(r + 1, c + 1)}
            />
          )),
        )}
      </div>
    </div>
  );
}

const STYLES: { id: string; label: string; cls: string }[] = [
  { id: "normal", label: "Normal", cls: "st-normal" },
  { id: "h1", label: "Judul Bab", cls: "st-h1" },
  { id: "h2", label: "Subbab 1.1", cls: "st-h2" },
  { id: "h3", label: "Subbab 1.1.1", cls: "st-h3" },
  { id: "h4", label: "Subbab 1.1.1.1", cls: "st-h4" },
  { id: "table-title", label: "Judul Tabel", cls: "st-cap" },
  { id: "figure-title", label: "Judul Gambar", cls: "st-cap" },
  { id: "source", label: "Sumber", cls: "st-src" },
  { id: "note", label: "Catatan", cls: "st-src" },
  { id: "quote", label: "Kutipan", cls: "st-quote" },
];

export function Ribbon(p: RibbonProps) {
  const [tab, setTab] = useState<RibbonTab>("beranda");
  const ed = p.editor && !p.editor.isDestroyed ? p.editor : null;
  useEditorTick(ed);
  const fileRef = useRef<HTMLInputElement>(null);

  const chain = () => ed!.chain().focus();
  const is = (name: string, attrs?: Record<string, unknown>) => !!ed?.isActive(name, attrs);
  const ts = ed?.getAttributes("textStyle") ?? {};
  const para = ed ? { ...ed.getAttributes("paragraph"), ...ed.getAttributes("heading") } : {};
  const curFont = (ts.fontFamily as string | undefined)?.replace(/"/g, "") ?? p.layout.baseFont;
  const curSize = (ts.fontSize as string | undefined)?.replace("pt", "") ?? String(p.layout.baseSize);
  const align = ["left", "center", "right", "justify"].find((a) => ed?.isActive({ textAlign: a })) ?? "left";
  const inTable = is("table");
  const off = !ed;

  const currentStyle = (() => {
    if (!ed) return "normal";
    for (const l of [1, 2, 3, 4]) if (ed.isActive("heading", { level: l })) return `h${l}`;
    if (ed.isActive("blockquote")) return "quote";
    return (para.pstyle as string) || "normal";
  })();

  const applyStyle = (id: string) => {
    if (!ed) return;
    const c = chain();
    if (ed.isActive("blockquote") && id !== "quote") c.lift("blockquote");
    if (id.startsWith("h")) c.setNode("heading", { level: Number(id.slice(1)) }).setParagraphStyle(null).run();
    else if (id === "quote") c.setParagraph().setParagraphStyle(null).wrapIn("blockquote").run();
    else c.setParagraph().setParagraphStyle(id === "normal" ? null : id).run();
  };

  const stepSize = (d: number) => {
    const cur = Number(curSize) || p.layout.baseSize;
    const idx = FONT_SIZES.findIndex((s) => s >= cur);
    const next = FONT_SIZES[Math.min(FONT_SIZES.length - 1, Math.max(0, (idx === -1 ? FONT_SIZES.length - 1 : idx) + d))];
    chain().setFontSize(`${next}pt`).run();
  };

  const insertImage = (file: File) => {
    const r = new FileReader();
    r.onload = () => chain().setImage({ src: String(r.result), alt: file.name }).run();
    r.readAsDataURL(file);
  };

  const setPaper = (paper: PaperId) => p.onLayout({ paper, ...paperSize(paper, p.layout.orientation, { w: p.layout.width, h: p.layout.height }) });
  const setOrientation = (orientation: PageLayout["orientation"]) =>
    p.onLayout({ orientation, ...paperSize(p.layout.paper, orientation, { w: p.layout.width, h: p.layout.height }) });

  return (
    <div className="ribbon">
      <div className="rb-tabs">
        <button type="button" className="rb-tab file" onClick={p.onHome}>Berkas</button>
        {([
          ["beranda", "Beranda"],
          ["sisipkan", "Sisipkan"],
          ["tata-letak", "Tata Letak"],
          ["tampilan", "Tampilan"],
        ] as [RibbonTab, string][]).map(([id, label]) => (
          <button key={id} type="button" className={`rb-tab ${tab === id ? "on" : ""}`} onClick={() => setTab(id)}>
            {label}
          </button>
        ))}
        {inTable && <span className="rb-context">Alat Tabel tersedia di Sisipkan</span>}
        <div className="rb-tabs-right">
          <button type="button" className="rb-tab" onClick={p.onSave} title="Simpan (Ctrl/⌘+S)"><Icon name="save" size={14} /> Simpan</button>
          <button type="button" className="rb-tab" onClick={p.onDownload} title="Unduh salinan .json"><Icon name="download" size={14} /> Unduh</button>
        </div>
      </div>

      <div className="rb-body">
        {tab === "beranda" && (
          <>
            <Group label="Riwayat">
              <div className="rb-col">
                <Btn icon="undo" title="Urungkan (Ctrl/⌘+Z)" disabled={off || !ed.can().undo()} onClick={() => chain().undo().run()} />
                <Btn icon="redo" title="Ulangi (Ctrl/⌘+Shift+Z)" disabled={off || !ed.can().redo()} onClick={() => chain().redo().run()} />
              </div>
              <Btn big icon="eraser" label="Hapus Format" title="Hapus semua format karakter" disabled={off} onClick={() => chain().unsetAllMarks().run()} />
            </Group>

            <Group label="Huruf">
              <div className="rb-col">
                <div className="rb-row">
                  <select className="rb-select font" value={FONTS.includes(curFont) ? curFont : ""} disabled={off} onChange={(e) => chain().setFontFamily(e.target.value).run()} title="Jenis huruf">
                    {!FONTS.includes(curFont) && <option value="">{curFont}</option>}
                    {FONTS.map((f) => <option key={f} value={f} style={{ fontFamily: f }}>{f}</option>)}
                  </select>
                  <select className="rb-select size" value={curSize} disabled={off} onChange={(e) => chain().setFontSize(`${e.target.value}pt`).run()} title="Ukuran huruf (pt)">
                    {!FONT_SIZES.map(String).includes(curSize) && <option value={curSize}>{curSize}</option>}
                    {FONT_SIZES.map((s) => <option key={s} value={String(s)}>{s}</option>)}
                  </select>
                  <Btn icon="font-up" title="Perbesar huruf" disabled={off} onClick={() => stepSize(1)} />
                  <Btn icon="font-down" title="Perkecil huruf" disabled={off} onClick={() => stepSize(-1)} />
                </div>
                <div className="rb-row">
                  <Btn icon="bold" title="Tebal (Ctrl/⌘+B)" active={is("bold")} disabled={off} onClick={() => chain().toggleBold().run()} />
                  <Btn icon="italic" title="Miring (Ctrl/⌘+I)" active={is("italic")} disabled={off} onClick={() => chain().toggleItalic().run()} />
                  <Btn icon="underline" title="Garis bawah (Ctrl/⌘+U)" active={is("underline")} disabled={off} onClick={() => chain().toggleUnderline().run()} />
                  <Btn icon="strike" title="Coret" active={is("strike")} disabled={off} onClick={() => chain().toggleStrike().run()} />
                  <Btn icon="sub" title="Subskrip" active={is("subscript")} disabled={off} onClick={() => chain().toggleSubscript().run()} />
                  <Btn icon="sup" title="Superskrip" active={is("superscript")} disabled={off} onClick={() => chain().toggleSuperscript().run()} />
                  <Dropdown icon="color" title="Warna huruf" disabled={off}>
                    {(close) => <ColorMenu clearLabel="Otomatis (hitam)" onPick={(c) => { chain().setColor(c).run(); close(); }} onClear={() => { chain().unsetColor().run(); close(); }} />}
                  </Dropdown>
                  <Dropdown icon="highlight" title="Warna sorotan" disabled={off}>
                    {(close) => <ColorMenu clearLabel="Tanpa sorotan" onPick={(c) => { chain().setHighlight({ color: c }).run(); close(); }} onClear={() => { chain().unsetHighlight().run(); close(); }} />}
                  </Dropdown>
                </div>
              </div>
            </Group>

            <Group label="Paragraf">
              <div className="rb-col">
                <div className="rb-row">
                  <Btn icon="list-bullet" title="Poin" active={is("bulletList")} disabled={off} onClick={() => chain().toggleBulletList().run()} />
                  <Dropdown icon="list-number" title="Penomoran (pedoman 4.1.6)" disabled={off}>
                    {(close) => (
                      <div className="menu">
                        {[
                          ["decimal", "1. 2. 3."],
                          ["lower-alpha", "a. b. c."],
                          ["decimal-paren", "1) 2) 3)"],
                          ["alpha-paren", "a) b) c)"],
                        ].map(([v, l]) => (
                          <button key={v} type="button" className="menu-item" onClick={() => {
                            if (!is("orderedList")) chain().toggleOrderedList().run();
                            chain().updateAttributes("orderedList", { listStyle: v }).run();
                            close();
                          }}>{l}</button>
                        ))}
                        <hr />
                        {[["disc", "• Bullet poin"], ["dash", "– Strip"]].map(([v, l]) => (
                          <button key={v} type="button" className="menu-item" onClick={() => {
                            if (!is("bulletList")) chain().toggleBulletList().run();
                            chain().updateAttributes("bulletList", { listStyle: v }).run();
                            close();
                          }}>{l}</button>
                        ))}
                      </div>
                    )}
                  </Dropdown>
                  <Btn icon="outdent" title="Kurangi inden (Ctrl/⌘+[)" disabled={off} onClick={() => (is("listItem") ? chain().liftListItem("listItem").run() : chain().changeIndent(-10).run())} />
                  <Btn icon="indent" title="Tambah inden (Ctrl/⌘+])" disabled={off} onClick={() => (is("listItem") ? chain().sinkListItem("listItem").run() : chain().changeIndent(10).run())} />
                  <Dropdown icon="spacing" title="Spasi baris dan paragraf" disabled={off}>
                    {(close) => (
                      <div className="menu">
                        {["1.0", "1.15", "1.5", "2.0", "2.5"].map((v) => (
                          <button key={v} type="button" className={`menu-item ${String(para.lineHeight ?? "") === v ? "on" : ""}`} onClick={() => { chain().setParagraphAttr("lineHeight", v).run(); close(); }}>{v.replace(".", ",")}</button>
                        ))}
                        <button type="button" className="menu-item" onClick={() => { chain().setParagraphAttr("lineHeight", null).run(); close(); }}>Ikuti dokumen</button>
                        <hr />
                        <NumberField label="Spasi sebelum (pt)" value={para.spaceBefore as number | null} onChange={(v) => chain().setParagraphAttr("spaceBefore", v).run()} />
                        <NumberField label="Spasi sesudah (pt)" value={para.spaceAfter as number | null} onChange={(v) => chain().setParagraphAttr("spaceAfter", v).run()} />
                        <NumberField label="Inden kiri (mm)" value={para.indent as number | null} onChange={(v) => chain().setParagraphAttr("indent", v).run()} />
                        <NumberField label="Baris pertama (mm)" value={para.firstLine as number | null} onChange={(v) => chain().setParagraphAttr("firstLine", v).setParagraphAttr("hanging", null).run()} />
                        <NumberField label="Gantung (mm)" value={para.hanging as number | null} onChange={(v) => chain().setParagraphAttr("hanging", v).setParagraphAttr("firstLine", null).run()} />
                      </div>
                    )}
                  </Dropdown>
                </div>
                <div className="rb-row">
                  {(["left", "center", "right", "justify"] as const).map((a) => (
                    <Btn key={a} icon={`align-${a}`} title={{ left: "Rata kiri", center: "Rata tengah", right: "Rata kanan", justify: "Rata kiri-kanan" }[a]} active={!off && align === a} disabled={off} onClick={() => chain().setTextAlign(a).run()} />
                  ))}
                  <Btn icon="quote" title="Kutipan" active={is("blockquote")} disabled={off} onClick={() => chain().toggleBlockquote().run()} />
                  <Btn icon="pagebreak" title="Pemisah halaman (Ctrl/⌘+Enter)" disabled={off} onClick={() => chain().insertPageBreak().run()} />
                </div>
              </div>
            </Group>

            <Group label="Gaya (pedoman 4.1.5)">
              <div className="styles-gallery">
                {STYLES.map((s) => (
                  <button key={s.id} type="button" className={`style-card ${s.cls} ${currentStyle === s.id ? "on" : ""}`} disabled={off} onMouseDown={(e) => e.preventDefault()} onClick={() => applyStyle(s.id)}>
                    <span className="style-sample">Aa</span>
                    <span>{s.label}</span>
                  </button>
                ))}
              </div>
            </Group>
          </>
        )}

        {tab === "sisipkan" && (
          <>
            <Group label="Halaman">
              <Btn big icon="pagebreak" label="Pemisah Halaman" title="Mulai halaman baru" disabled={off} onClick={() => chain().insertPageBreak().run()} />
              <Btn big icon="chapter" label="Bab Baru" title="Tambah bab di akhir bagian isi" onClick={p.onAddChapter} />
            </Group>
            <Group label="Tabel">
              <Dropdown icon="table" label="Tabel" title="Sisipkan tabel" disabled={off}>
                {(close) => <TablePicker onPick={(r, c) => { chain().insertTable({ rows: r + 1, cols: c, withHeaderRow: true }).run(); close(); }} />}
              </Dropdown>
              {inTable && (
                <div className="rb-col">
                  <div className="rb-row">
                    <Btn icon="row-above" title="Sisipkan baris di atas" onClick={() => chain().addRowBefore().run()} />
                    <Btn icon="row-below" title="Sisipkan baris di bawah" onClick={() => chain().addRowAfter().run()} />
                    <Btn icon="col-left" title="Sisipkan kolom di kiri" onClick={() => chain().addColumnBefore().run()} />
                    <Btn icon="col-right" title="Sisipkan kolom di kanan" onClick={() => chain().addColumnAfter().run()} />
                    <Btn icon="header-row" title="Baris judul kolom" onClick={() => chain().toggleHeaderRow().run()} />
                  </div>
                  <div className="rb-row">
                    <Btn icon="merge" title="Gabungkan/pisahkan sel" onClick={() => chain().mergeOrSplit().run()} />
                    <Btn icon="del-row" title="Hapus baris" onClick={() => chain().deleteRow().run()} />
                    <Btn icon="del-col" title="Hapus kolom" onClick={() => chain().deleteColumn().run()} />
                    <Btn icon="trash" title="Hapus tabel" onClick={() => chain().deleteTable().run()} />
                  </div>
                </div>
              )}
            </Group>
            <Group label="Ilustrasi">
              <Btn big icon="image" label="Gambar" title="Sisipkan gambar dari berkas" disabled={off} onClick={() => fileRef.current?.click()} />
              <input ref={fileRef} type="file" accept="image/*" hidden onChange={(e) => { const f = e.target.files?.[0]; if (f) insertImage(f); e.target.value = ""; }} />
              <Btn big icon="hr" label="Garis" title="Garis horizontal" disabled={off} onClick={() => chain().setHorizontalRule().run()} />
            </Group>
            <Group label="Keterangan">
              <Btn big icon="caption" label="Judul Tabel" title="Judul tabel bernomor otomatis (Tabel 1.1)" disabled={off} onClick={() => applyStyle("table-title")} />
              <Btn big icon="caption" label="Judul Gambar" title="Judul gambar bernomor otomatis (Gambar 1.1)" disabled={off} onClick={() => applyStyle("figure-title")} />
              <Btn big icon="source" label="Sumber" title="Baris sumber data di bawah tabel/gambar" disabled={off} onClick={() => applyStyle("source")} />
            </Group>
          </>
        )}

        {tab === "tata-letak" && (
          <>
            <Group label="Pengaturan Halaman">
              <Btn big icon="margins" label="Margin" title="Atur margin dan tata letak" onClick={p.onOpenPageSetup} />
              <Dropdown icon="orientation" label={p.layout.orientation === "portrait" ? "Portrait" : "Landscape"} title="Orientasi">
                {(close) => (
                  <div className="menu">
                    <button type="button" className="menu-item" onClick={() => { setOrientation("portrait"); close(); }}>Portrait (tegak)</button>
                    <button type="button" className="menu-item" onClick={() => { setOrientation("landscape"); close(); }}>Landscape (mendatar)</button>
                  </div>
                )}
              </Dropdown>
              <Dropdown icon="paper" label={p.layout.paper === "custom" ? "Kustom" : p.layout.paper.replace("JIS", " JIS").replace("ISO", " ISO")} title="Ukuran kertas (Tabel 1 pedoman)">
                {(close) => (
                  <div className="menu">
                    {(Object.keys(PAPERS) as (keyof typeof PAPERS)[]).map((k) => (
                      <button key={k} type="button" className={`menu-item ${p.layout.paper === k ? "on" : ""}`} onClick={() => { setPaper(k); close(); }}>{PAPERS[k].label}</button>
                    ))}
                    <button type="button" className="menu-item" onClick={() => { p.onOpenPageSetup(); close(); }}>Ukuran kustom…</button>
                  </div>
                )}
              </Dropdown>
              <Dropdown icon="columns" label={`${p.layout.columns} Kolom`} title="Kolom (untuk halaman nonbuku)">
                {(close) => (
                  <div className="menu">
                    {[1, 2, 3].map((c) => (
                      <button key={c} type="button" className={`menu-item ${p.layout.columns === c ? "on" : ""}`} onClick={() => { p.onLayout({ columns: c as 1 | 2 | 3 }); close(); }}>{c} kolom</button>
                    ))}
                    <div className="menu-note">Kolom berlaku pada halaman bebas (buletin, leaflet, poster).</div>
                  </div>
                )}
              </Dropdown>
            </Group>
            <Group label="Format Buku">
              <label className="rb-check"><input type="checkbox" checked={p.layout.facingPages} onChange={(e) => p.onLayout({ facingPages: e.target.checked })} /> Bolak-balik (facing pages)</label>
              <label className="rb-check"><input type="checkbox" checked={p.layout.chapterNumbering} onChange={(e) => p.onLayout({ chapterNumbering: e.target.checked })} /> Penomoran bab &amp; subbab</label>
              <label className="rb-check"><input type="checkbox" checked={p.layout.color === "hitam-putih"} onChange={(e) => p.onLayout({ color: e.target.checked ? "hitam-putih" : "warna" })} /> Cetak hitam putih</label>
            </Group>
            <Group label="Nomor Halaman & Running Title">
              <div className="rb-col">
                <label className="rb-field">Nomor
                  <select className="rb-select" value={p.layout.pageNumberPos} onChange={(e) => p.onLayout({ pageNumberPos: e.target.value as PageLayout["pageNumberPos"] })}>
                    <option value="footer-outside">Footer, sisi luar</option>
                    <option value="footer-center">Footer, tengah</option>
                    <option value="outside-margin">Samping luar bidang cetak</option>
                    <option value="header-outside">Header (tidak lazim)</option>
                  </select>
                </label>
                <label className="rb-field">Running title
                  <select className="rb-select" value={p.layout.runningTitlePos} onChange={(e) => p.onLayout({ runningTitlePos: e.target.value as PageLayout["runningTitlePos"] })}>
                    <option value="footer">Footer</option>
                    <option value="outside-margin">Samping luar bidang cetak</option>
                    <option value="header">Header (tidak lazim)</option>
                    <option value="none">Tidak ada</option>
                  </select>
                </label>
              </div>
            </Group>
            <Group label="Teks Dasar">
              <div className="rb-col">
                <div className="rb-row">
                  <select className="rb-select font" value={p.layout.baseFont} onChange={(e) => p.onLayout({ baseFont: e.target.value })} title="Huruf dasar dokumen">
                    {FONTS.map((f) => <option key={f} value={f}>{f}</option>)}
                  </select>
                  <select className="rb-select size" value={p.layout.baseSize} onChange={(e) => p.onLayout({ baseSize: Number(e.target.value) })} title="Ukuran huruf dasar (pt)">
                    {FONT_SIZES.filter((s) => s <= 24).map((s) => <option key={s} value={s}>{s}</option>)}
                  </select>
                </div>
                <label className="rb-field">Spasi baris
                  <select className="rb-select" value={p.layout.lineHeight} onChange={(e) => p.onLayout({ lineHeight: Number(e.target.value) })}>
                    {[1, 1.15, 1.25, 1.4, 1.5, 2].map((v) => <option key={v} value={v}>{String(v).replace(".", ",")}</option>)}
                  </select>
                </label>
              </div>
            </Group>
          </>
        )}

        {tab === "tampilan" && (
          <>
            <Group label="Zoom">
              <Btn icon="zoom-out" title="Perkecil" onClick={() => p.setZoom(Math.max(0.3, +(p.zoom - 0.1).toFixed(2)))} />
              <span className="rb-zoom">{Math.round(p.zoom * 100)}%</span>
              <Btn icon="zoom-in" title="Perbesar" onClick={() => p.setZoom(Math.min(3, +(p.zoom + 0.1).toFixed(2)))} />
              <Btn big icon="page" label="100%" title="Ukuran sebenarnya" onClick={() => p.setZoom(1)} />
            </Group>
            <Group label="Tampilkan">
              <label className="rb-check"><input type="checkbox" checked={p.showGuides} onChange={(e) => p.setShowGuides(e.target.checked)} /> Garis bidang cetak (margin)</label>
              <label className="rb-check"><input type="checkbox" checked={p.showNav} onChange={(e) => p.setShowNav(e.target.checked)} /> Panel struktur publikasi</label>
              <label className="rb-check"><input type="checkbox" checked={p.showInspector} onChange={(e) => p.setShowInspector(e.target.checked)} /> Panel cek pedoman</label>
            </Group>
          </>
        )}
      </div>
    </div>
  );
}

function NumberField({ label, value, onChange }: { label: string; value: number | null | undefined; onChange: (v: number | null) => void }) {
  return (
    <label className="menu-field">
      <span>{label}</span>
      <input
        type="number"
        step={1}
        min={0}
        defaultValue={value ?? ""}
        placeholder="otomatis"
        onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
        onBlur={(e) => onChange(e.target.value === "" ? null : Number(e.target.value))}
      />
    </label>
  );
}
