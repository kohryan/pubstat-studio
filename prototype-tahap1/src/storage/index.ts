// Penyimpanan lokal per pengguna.
// - Desktop (Tauri): berkas JSON di folder data aplikasi, ditangani oleh backend Rust.
// - Web/online: IndexedDB di peramban masing-masing pengguna (tidak dikirim ke server).
import { createStore, del, entries, get, set } from "idb-keyval";
import type { DocSummary, Publication } from "../model/types";

export interface Storage {
  kind: "desktop" | "browser";
  list(): Promise<DocSummary[]>;
  load(id: string): Promise<Publication | null>;
  save(doc: Publication): Promise<void>;
  remove(id: string): Promise<void>;
  location(): Promise<string>;
}

export const isTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const summarize = (d: Publication): DocSummary => ({
  id: d.id,
  title: d.meta.title || "Tanpa judul",
  templateId: d.templateId,
  updatedAt: d.updatedAt,
});

function browserStorage(): Storage {
  const store = createStore("publikasi-studio", "documents");
  return {
    kind: "browser",
    async list() {
      const all = await entries<string, Publication>(store);
      return all.map(([, d]) => summarize(d)).sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
    },
    load: async (id) => (await get<Publication>(id, store)) ?? null,
    save: (doc) => set(doc.id, doc, store),
    remove: (id) => del(id, store),
    location: async () => "IndexedDB peramban ini (lokal, tidak diunggah)",
  };
}

function desktopStorage(): Storage {
  const call = async <T,>(cmd: string, args?: Record<string, unknown>) => {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  };
  return {
    kind: "desktop",
    list: () => call<DocSummary[]>("list_documents"),
    load: (id) => call<Publication | null>("load_document", { id }),
    save: (doc) => call<void>("save_document", { id: doc.id, document: doc }),
    remove: (id) => call<void>("delete_document", { id }),
    location: () => call<string>("storage_location"),
  };
}

export const storage: Storage = isTauri() ? desktopStorage() : browserStorage();

export function downloadJson(doc: Publication) {
  const blob = new Blob([JSON.stringify(doc, null, 2)], { type: "application/json" });
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = `${(doc.meta.title || "publikasi").replace(/[^\w\- ]+/g, "").trim() || "publikasi"}.pubs.json`;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}

export async function readJsonFile(file: File): Promise<Publication> {
  const data = JSON.parse(await file.text());
  if (!data || data.version !== 1 || !Array.isArray(data.sections) || !data.layout) {
    throw new Error("Berkas bukan dokumen Publikasi Studio yang valid.");
  }
  return data as Publication;
}
