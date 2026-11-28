import { useCallback, useEffect, useRef, useState } from "react";
import { NewPublicationDialog } from "./components/LayoutDialog";
import { StartScreen } from "./components/StartScreen";
import { Workspace } from "./components/Workspace";
import { createPublication } from "./model/templates";
import { newId, type Publication } from "./model/types";
import { downloadJson, storage } from "./storage";

type SaveState = "saved" | "saving" | "dirty" | "error";

export function App() {
  const [doc, setDocState] = useState<Publication | null>(null);
  const [newDialog, setNewDialog] = useState<{ template?: string } | null>(null);
  const [saveState, setSaveState] = useState<SaveState>("saved");
  const latest = useRef<Publication | null>(null);
  const timer = useRef<number>(0);

  const save = useCallback(async () => {
    window.clearTimeout(timer.current);
    const d = latest.current;
    if (!d) return;
    setSaveState("saving");
    try {
      await storage.save(d);
      setSaveState(latest.current === d ? "saved" : "dirty");
    } catch (e) {
      console.error(e);
      setSaveState("error");
    }
  }, []);

  // Simpan otomatis 800 ms setelah perubahan terakhir.
  const setDoc = useCallback((fn: (d: Publication) => Publication) => {
    setDocState((prev) => {
      if (!prev) return prev;
      const next = { ...fn(prev), updatedAt: new Date().toISOString() };
      latest.current = next;
      return next;
    });
    setSaveState("dirty");
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(save, 800);
  }, [save]);

  const open = (d: Publication) => {
    latest.current = d;
    setDocState(d);
    setSaveState("saved");
  };

  const goHome = async () => {
    if (latest.current && saveState !== "saved") await save();
    latest.current = null;
    setDocState(null);
  };

  useEffect(() => {
    const h = (e: BeforeUnloadEvent) => { if (saveState === "dirty" || saveState === "saving") e.preventDefault(); };
    window.addEventListener("beforeunload", h);
    return () => window.removeEventListener("beforeunload", h);
  }, [saveState]);

  return (
    <>
      {doc ? (
        <Workspace
          key={doc.id}
          doc={doc}
          setDoc={setDoc}
          saveState={saveState}
          onSaveNow={save}
          onDownload={() => downloadJson(doc)}
          onHome={goHome}
        />
      ) : (
        <StartScreen
          onNew={(template) => setNewDialog({ template })}
          onOpen={async (id) => {
            const d = await storage.load(id);
            if (d) open(d);
            else alert("Dokumen tidak ditemukan.");
          }}
          onImport={async (d) => {
            // Salinan impor diberi id baru agar tidak menimpa dokumen yang sudah ada.
            const copy = { ...d, id: newId(), updatedAt: new Date().toISOString() };
            await storage.save(copy);
            open(copy);
          }}
        />
      )}
      {newDialog && (
        <NewPublicationDialog
          initialTemplate={newDialog.template}
          onCancel={() => setNewDialog(null)}
          onCreate={async (t, meta, layout) => {
            const d = createPublication(t, meta, layout);
            await storage.save(d);
            setNewDialog(null);
            open(d);
          }}
        />
      )}
    </>
  );
}
