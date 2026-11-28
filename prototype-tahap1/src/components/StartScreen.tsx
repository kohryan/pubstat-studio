// Halaman awal: buat baru dari layout, dokumen terbaru, buka berkas.
import { useEffect, useRef, useState } from "react";
import { TEMPLATES, layoutFromTemplate } from "../model/templates";
import type { DocSummary, Publication } from "../model/types";
import { readJsonFile, storage } from "../storage";
import { Icon } from "./Icon";
import { TemplateThumb } from "./LayoutDialog";

interface Props {
  onNew: (templateId?: string) => void;
  onOpen: (id: string) => void;
  onImport: (doc: Publication) => void;
}

const fmtDate = (iso: string) => {
  const d = new Date(iso);
  return isNaN(d.getTime()) ? "" : d.toLocaleString("id-ID", { dateStyle: "medium", timeStyle: "short" });
};

export function StartScreen({ onNew, onOpen, onImport }: Props) {
  const [docs, setDocs] = useState<DocSummary[] | null>(null);
  const [where, setWhere] = useState("");
  const [error, setError] = useState("");
  const fileRef = useRef<HTMLInputElement>(null);

  const refresh = () => storage.list().then(setDocs).catch((e) => { setDocs([]); setError(String(e)); });
  useEffect(() => {
    refresh();
    storage.location().then(setWhere).catch(() => {});
  }, []);

  const remove = async (d: DocSummary) => {
    if (!confirm(`Hapus “${d.title}” dari penyimpanan lokal? Tindakan ini tidak dapat dibatalkan.`)) return;
    await storage.remove(d.id);
    refresh();
  };

  return (
    <div className="start">
      <aside className="start-side">
        <div className="brand">
          <div className="brand-mark"><Icon name="book" size={22} /></div>
          <div>
            <strong>Publikasi Studio</strong>
            <span>Penyusun publikasi BPS</span>
          </div>
        </div>
        <nav>
          <button type="button" className="side-item on"><Icon name="home" /> Beranda</button>
          <button type="button" className="side-item" onClick={() => onNew()}><Icon name="plus" /> Baru</button>
          <button type="button" className="side-item" onClick={() => fileRef.current?.click()}><Icon name="folder" /> Buka berkas…</button>
        </nav>
        <input ref={fileRef} type="file" accept=".json,application/json" hidden onChange={async (e) => {
          const f = e.target.files?.[0];
          e.target.value = "";
          if (!f) return;
          try { onImport(await readJsonFile(f)); } catch (err) { setError(String((err as Error).message ?? err)); }
        }} />
        <div className="side-foot">
          <div className="store-badge">{storage.kind === "desktop" ? "Mode desktop" : "Mode web"}</div>
          <p>Dokumen disimpan lokal di perangkat Anda:</p>
          <code title={where}>{where || "…"}</code>
          <p className="muted">Mengacu pada Pedoman Pembuatan Publikasi BPS Edisi 2023.</p>
        </div>
      </aside>

      <main className="start-main">
        <header className="start-hero">
          <h1>Selamat datang</h1>
          <p>Mulai publikasi baru dari layout yang sesuai pedoman, atau lanjutkan dokumen terakhir.</p>
        </header>
        {error && <div className="alert">{error}</div>}

        <section>
          <div className="sec-head">
            <h2>Buat baru</h2>
            <button type="button" className="link" onClick={() => onNew()}>Lihat semua layout →</button>
          </div>
          <div className="tpl-strip">
            {TEMPLATES.map((t) => (
              <button key={t.id} type="button" className="tpl-mini" onClick={() => onNew(t.id)} title={t.description}>
                <div className="tpl-thumb"><TemplateThumb layout={layoutFromTemplate(t)} size={84} /></div>
                <strong>{t.name}</strong>
                <span>{t.category === "buku" ? "Buku" : "Nonbuku"}</span>
              </button>
            ))}
          </div>
        </section>

        <section>
          <div className="sec-head"><h2>Terbaru</h2></div>
          {docs === null ? (
            <p className="muted">Memuat…</p>
          ) : docs.length === 0 ? (
            <div className="empty">
              <Icon name="file" size={28} />
              <p>Belum ada dokumen. Pilih salah satu layout di atas untuk memulai.</p>
            </div>
          ) : (
            <table className="recent">
              <thead><tr><th>Nama</th><th>Layout</th><th>Diubah</th><th /></tr></thead>
              <tbody>
                {docs.map((d) => (
                  <tr key={d.id} onDoubleClick={() => onOpen(d.id)}>
                    <td><button type="button" className="doc-link" onClick={() => onOpen(d.id)}><Icon name="file" /> {d.title}</button></td>
                    <td>{TEMPLATES.find((t) => t.id === d.templateId)?.name ?? d.templateId}</td>
                    <td>{fmtDate(d.updatedAt)}</td>
                    <td className="right"><button type="button" className="icon-btn" title="Hapus" onClick={() => remove(d)}><Icon name="trash" size={14} /></button></td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </section>
      </main>
    </div>
  );
}
