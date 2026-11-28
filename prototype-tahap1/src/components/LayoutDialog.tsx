// Dialog "Pilih Layout" (publikasi baru) dan "Pengaturan Halaman" (dokumen terbuka).
import { useState } from "react";
import { layoutChecks } from "../model/checks";
import { EMPTY_META, TEMPLATES, layoutFromTemplate, paperSize, type Template } from "../model/templates";
import { PAPERS, type PageLayout, type PaperId, type PublicationMeta } from "../model/types";
import { FONTS } from "../editor/setup";
import { Icon } from "./Icon";

export function TemplateThumb({ layout, size = 64 }: { layout: PageLayout; size?: number }) {
  const s = size / Math.max(layout.width, layout.height);
  const w = layout.width * s, h = layout.height * s;
  const m = layout.margins;
  const page = (x: number, mirror: boolean) => {
    const left = (mirror ? m.outside : m.inside) * s;
    return (
      <g key={x}>
        <rect x={x} y={0} width={w} height={h} className="th-page" />
        {Array.from({ length: layout.columns }, (_, c) => {
          const bw = (layout.width - m.inside - m.outside) * s;
          const cw = (bw - (layout.columns - 1) * 3) / layout.columns;
          return <rect key={c} x={x + left + c * (cw + 3)} y={m.top * s} width={cw} height={(layout.height - m.top - m.bottom) * s} className="th-body" />;
        })}
      </g>
    );
  };
  const facing = layout.facingPages;
  return (
    <svg width={facing ? w * 2 + 2 : w} height={h} className="thumb">
      {facing ? [page(0, true), page(w + 2, false)] : page(0, false)}
    </svg>
  );
}

function CmInput({ label, mm, onChange, min = 0 }: { label: string; mm: number; onChange: (mm: number) => void; min?: number }) {
  return (
    <label className="field">
      <span>{label}</span>
      <div className="unit-input">
        <input type="number" step={0.1} min={min} value={+(mm / 10).toFixed(2)} onChange={(e) => onChange(Math.max(min, Number(e.target.value) * 10))} />
        <em>cm</em>
      </div>
    </label>
  );
}

export function LayoutForm({ layout, onChange, isBook }: { layout: PageLayout; onChange: (l: PageLayout) => void; isBook: boolean }) {
  const set = (patch: Partial<PageLayout>) => onChange({ ...layout, ...patch });
  const setPaper = (paper: PaperId) => set({ paper, ...paperSize(paper, layout.orientation, { w: layout.width, h: layout.height }) });
  const setOri = (orientation: PageLayout["orientation"]) => set({ orientation, ...paperSize(layout.paper, orientation, { w: layout.width, h: layout.height }) });
  const checks = layoutChecks(layout, isBook);
  return (
    <div className="layout-form">
      <div className="lf-fields">
        <fieldset>
          <legend>Kertas (Tabel 1 pedoman)</legend>
          <label className="field">
            <span>Ukuran</span>
            <select value={layout.paper} onChange={(e) => setPaper(e.target.value as PaperId)}>
              {(Object.keys(PAPERS) as (keyof typeof PAPERS)[]).map((k) => <option key={k} value={k}>{PAPERS[k].label}</option>)}
              <option value="custom">Kustom</option>
            </select>
          </label>
          {layout.paper === "custom" && (
            <div className="row2">
              <CmInput label="Lebar" mm={layout.width} min={50} onChange={(width) => set({ width })} />
              <CmInput label="Tinggi" mm={layout.height} min={50} onChange={(height) => set({ height })} />
            </div>
          )}
          <div className="seg">
            {(["portrait", "landscape"] as const).map((o) => (
              <button key={o} type="button" className={layout.orientation === o ? "on" : ""} onClick={() => setOri(o)}>
                {o === "portrait" ? "Portrait" : "Landscape"}
              </button>
            ))}
          </div>
        </fieldset>
        <fieldset>
          <legend>Margin (4.1.2)</legend>
          <div className="row2">
            <CmInput label="Atas" mm={layout.margins.top} onChange={(top) => set({ margins: { ...layout.margins, top } })} />
            <CmInput label="Bawah" mm={layout.margins.bottom} onChange={(bottom) => set({ margins: { ...layout.margins, bottom } })} />
            <CmInput label={layout.facingPages ? "Dalam (inside)" : "Kiri"} mm={layout.margins.inside} onChange={(inside) => set({ margins: { ...layout.margins, inside } })} />
            <CmInput label={layout.facingPages ? "Luar (outside)" : "Kanan"} mm={layout.margins.outside} onChange={(outside) => set({ margins: { ...layout.margins, outside } })} />
          </div>
          <label className="check"><input type="checkbox" checked={layout.facingPages} onChange={(e) => set({ facingPages: e.target.checked })} /> Bolak-balik / halaman berhadapan</label>
        </fieldset>
        <fieldset>
          <legend>Nomor halaman &amp; running title</legend>
          <label className="field"><span>Nomor halaman</span>
            <select value={layout.pageNumberPos} onChange={(e) => set({ pageNumberPos: e.target.value as PageLayout["pageNumberPos"] })}>
              <option value="footer-outside">Footer, sisi luar</option>
              <option value="footer-center">Footer, tengah</option>
              <option value="outside-margin">Samping luar bidang cetak</option>
              <option value="header-outside">Header (tidak lazim)</option>
            </select>
          </label>
          <label className="field"><span>Running title</span>
            <select value={layout.runningTitlePos} onChange={(e) => set({ runningTitlePos: e.target.value as PageLayout["runningTitlePos"] })}>
              <option value="footer">Footer</option>
              <option value="outside-margin">Samping luar bidang cetak</option>
              <option value="header">Header (tidak lazim)</option>
              <option value="none">Tidak ada</option>
            </select>
          </label>
        </fieldset>
        <fieldset>
          <legend>Teks &amp; cetak</legend>
          <div className="row2">
            <label className="field"><span>Huruf dasar</span>
              <select value={layout.baseFont} onChange={(e) => set({ baseFont: e.target.value })}>
                {FONTS.map((f) => <option key={f}>{f}</option>)}
              </select>
            </label>
            <label className="field"><span>Ukuran (pt)</span>
              <input type="number" min={6} max={72} step={0.5} value={layout.baseSize} onChange={(e) => set({ baseSize: Number(e.target.value) || 11 })} />
            </label>
            <label className="field"><span>Kolom</span>
              <select value={layout.columns} onChange={(e) => set({ columns: Number(e.target.value) as 1 | 2 | 3 })}>
                <option value={1}>1</option><option value={2}>2</option><option value={3}>3</option>
              </select>
            </label>
            <label className="field"><span>Warna cetak</span>
              <select value={layout.color} onChange={(e) => set({ color: e.target.value as PageLayout["color"] })}>
                <option value="warna">Berwarna</option>
                <option value="hitam-putih">Hitam putih</option>
              </select>
            </label>
          </div>
          <label className="check"><input type="checkbox" checked={layout.chapterNumbering} onChange={(e) => set({ chapterNumbering: e.target.checked })} /> Penomoran bab dan subbab (1.1, 1.1.1, 1.1.1.1)</label>
        </fieldset>
      </div>
      <div className="lf-preview">
        <div className="lf-thumb"><TemplateThumb layout={layout} size={170} /></div>
        <div className="lf-dims">{(layout.width / 10).toLocaleString("id-ID")} × {(layout.height / 10).toLocaleString("id-ID")} cm · {layout.orientation}</div>
        <ul className="checks">
          {checks.map((c, i) => (
            <li key={i} className={`chk ${c.level}`}>
              <Icon name={c.level === "ok" ? "check" : c.level === "info" ? "info" : "warn"} size={14} />
              <span>{c.text}{c.ref && <em> ({c.ref})</em>}</span>
            </li>
          ))}
          {checks.length === 0 && <li className="chk ok"><Icon name="check" size={14} /> Sesuai pedoman.</li>}
        </ul>
      </div>
    </div>
  );
}

export function NewPublicationDialog({ onCancel, onCreate, initialTemplate }: {
  onCancel: () => void;
  onCreate: (t: Template, meta: PublicationMeta, layout: PageLayout) => void;
  initialTemplate?: string;
}) {
  const [tpl, setTpl] = useState<Template | null>(TEMPLATES.find((t) => t.id === initialTemplate) ?? null);
  const [meta, setMeta] = useState<PublicationMeta>(EMPTY_META);
  const [layout, setLayout] = useState<PageLayout | null>(tpl ? layoutFromTemplate(tpl) : null);
  const choose = (t: Template) => { setTpl(t); setLayout(layoutFromTemplate(t)); };
  const m = (k: keyof PublicationMeta) => ({ value: meta[k], onChange: (e: React.ChangeEvent<HTMLInputElement>) => setMeta({ ...meta, [k]: e.target.value }) });

  return (
    <div className="modal-backdrop">
      <div className="modal wide">
        <header className="modal-head">
          <div>
            <h2>{tpl ? "Atur Publikasi Baru" : "Pilih Layout Publikasi"}</h2>
            <p>{tpl ? `${tpl.name} — ${tpl.description}` : "Layout disusun berdasarkan Pedoman Pembuatan Publikasi BPS Edisi 2023."}</p>
          </div>
          <button type="button" className="icon-btn" onClick={onCancel} title="Tutup"><Icon name="x" /></button>
        </header>

        {!tpl || !layout ? (
          <div className="modal-body">
            {(["buku", "nonbuku"] as const).map((cat) => (
              <section key={cat}>
                <h3 className="cat-title">{cat === "buku" ? "Publikasi Buku (Bab 4)" : "Publikasi Nonbuku (Bab 5)"}</h3>
                <div className="tpl-grid">
                  {TEMPLATES.filter((t) => t.category === cat).map((t) => (
                    <button key={t.id} type="button" className="tpl-card" onClick={() => choose(t)}>
                      <div className="tpl-thumb"><TemplateThumb layout={layoutFromTemplate(t)} size={92} /></div>
                      <strong>{t.name}</strong>
                      <span>{t.description}</span>
                      <em>Contoh: {t.example}</em>
                    </button>
                  ))}
                </div>
              </section>
            ))}
          </div>
        ) : (
          <div className="modal-body">
            <fieldset className="meta-fields">
              <legend>Identitas publikasi</legend>
              <div className="row3">
                <label className="field span2"><span>Judul publikasi *</span><input autoFocus placeholder="mis. Statistik Daerah Kota Contoh" {...m("title")} /></label>
                <label className="field"><span>Edisi / tahun</span><input {...m("edition")} /></label>
                <label className="field span2"><span>Anak judul</span><input placeholder="opsional" {...m("subtitle")} /></label>
                <label className="field"><span>Wilayah BPS penerbit</span><input placeholder="kosong = BPS pusat" {...m("region")} /></label>
                <label className="field"><span>Nomor katalog</span><input placeholder="mis. 1102001.3500" {...m("catalogNo")} /></label>
                <label className="field"><span>Nomor publikasi</span><input placeholder="mis. 35000.2401" {...m("publicationNo")} /></label>
                <label className="field"><span>ISSN / ISBN</span><input placeholder="opsional" {...m(tpl.category === "buku" ? "isbn" : "issn")} /></label>
              </div>
            </fieldset>
            <LayoutForm layout={layout} onChange={setLayout} isBook={tpl.category === "buku"} />
          </div>
        )}

        <footer className="modal-foot">
          {tpl && <button type="button" className="btn ghost" onClick={() => setTpl(null)}>← Ganti layout</button>}
          <span className="spacer" />
          <button type="button" className="btn ghost" onClick={onCancel}>Batal</button>
          {tpl && layout && (
            <button type="button" className="btn primary" disabled={!meta.title.trim()} onClick={() => onCreate(tpl, meta, layout)}>
              Buat Publikasi
            </button>
          )}
        </footer>
      </div>
    </div>
  );
}

export function PageSetupDialog({ layout, isBook, onCancel, onApply }: { layout: PageLayout; isBook: boolean; onCancel: () => void; onApply: (l: PageLayout) => void }) {
  const [draft, setDraft] = useState(layout);
  return (
    <div className="modal-backdrop">
      <div className="modal">
        <header className="modal-head">
          <div><h2>Pengaturan Halaman</h2><p>Ukuran kertas, margin, penomoran, dan teks dasar.</p></div>
          <button type="button" className="icon-btn" onClick={onCancel} title="Tutup"><Icon name="x" /></button>
        </header>
        <div className="modal-body"><LayoutForm layout={draft} onChange={setDraft} isBook={isBook} /></div>
        <footer className="modal-foot">
          <span className="spacer" />
          <button type="button" className="btn ghost" onClick={onCancel}>Batal</button>
          <button type="button" className="btn primary" onClick={() => onApply(draft)}>Terapkan</button>
        </footer>
      </div>
    </div>
  );
}
