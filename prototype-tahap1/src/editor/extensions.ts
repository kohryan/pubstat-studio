// Ekstensi editor: format paragraf ala MS Word, gaya daftar sesuai pedoman,
// pemisah halaman, dan paginasi blok (konten mengalir ke halaman berikutnya).
import { Extension, Node, mergeAttributes } from "@tiptap/core";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { Decoration, DecorationSet, type EditorView } from "@tiptap/pm/view";
import { BulletList, OrderedList } from "@tiptap/extension-list";

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    paragraphFormat: {
      setParagraphAttr: (name: ParagraphAttr, value: unknown) => ReturnType;
      setParagraphStyle: (pstyle: string | null) => ReturnType;
      changeIndent: (deltaMm: number) => ReturnType;
    };
    pageBreak: { insertPageBreak: () => ReturnType };
  }
}

export type ParagraphAttr = "lineHeight" | "spaceBefore" | "spaceAfter" | "indent" | "firstLine" | "hanging" | "pstyle";

const num = (v: string | null) => (v == null || v === "" ? null : Number(v));

/** Atribut paragraf: spasi baris, spasi sebelum/sesudah (pt), inden kiri/baris pertama/gantung (mm), gaya paragraf. */
export const ParagraphFormat = Extension.create({
  name: "paragraphFormat",
  addGlobalAttributes() {
    return [
      {
        types: ["paragraph", "heading"],
        attributes: {
          lineHeight: { default: null, parseHTML: (el) => el.style.lineHeight || null, renderHTML: () => ({}) },
          spaceBefore: { default: null, parseHTML: (el) => num(el.getAttribute("data-sb")), renderHTML: () => ({}) },
          spaceAfter: { default: null, parseHTML: (el) => num(el.getAttribute("data-sa")), renderHTML: () => ({}) },
          indent: { default: null, parseHTML: (el) => num(el.getAttribute("data-indent")), renderHTML: () => ({}) },
          firstLine: { default: null, parseHTML: (el) => num(el.getAttribute("data-fl")), renderHTML: () => ({}) },
          hanging: { default: null, parseHTML: (el) => num(el.getAttribute("data-hang")), renderHTML: () => ({}) },
          pstyle: {
            default: null,
            parseHTML: (el) => el.getAttribute("data-pstyle"),
            renderHTML: (a) => (a.pstyle ? { "data-pstyle": a.pstyle } : {}),
          },
          // Satu atribut sintetis yang menggabungkan semua nilai di atas menjadi style CSS.
          _fmt: {
            default: null,
            parseHTML: () => null,
            renderHTML: (a) => {
              const css: string[] = [];
              if (a.lineHeight) css.push(`line-height:${a.lineHeight}`);
              if (a.spaceBefore != null) css.push(`padding-top:${a.spaceBefore}pt`);
              if (a.spaceAfter != null) css.push(`padding-bottom:${a.spaceAfter}pt`);
              const left = (a.indent ?? 0) + (a.hanging ?? 0);
              if (left) css.push(`padding-left:${left}mm`);
              if (a.hanging) css.push(`text-indent:-${a.hanging}mm`);
              else if (a.firstLine) css.push(`text-indent:${a.firstLine}mm`);
              return css.length ? { style: css.join(";") } : {};
            },
          },
        },
      },
    ];
  },
  addCommands() {
    const each = (fn: (attrs: Record<string, unknown>) => Record<string, unknown>) =>
      ({ tr, state, dispatch }: { tr: import("@tiptap/pm/state").Transaction; state: import("@tiptap/pm/state").EditorState; dispatch?: unknown }) => {
        const { from, to } = state.selection;
        let changed = false;
        state.doc.nodesBetween(from, to, (node, pos) => {
          if (node.type.name === "paragraph" || node.type.name === "heading") {
            if (dispatch) tr.setNodeMarkup(pos, undefined, { ...node.attrs, ...fn(node.attrs) });
            changed = true;
          }
        });
        return changed;
      };
    return {
      setParagraphAttr: (name, value) => each(() => ({ [name]: value })),
      setParagraphStyle: (pstyle) => each(() => ({ pstyle })),
      changeIndent: (delta) => each((a) => ({ indent: Math.max(0, Math.round(((a.indent as number) ?? 0) + delta)) || null })),
    };
  },
  addKeyboardShortcuts() {
    return {
      "Mod-]": () => this.editor.commands.changeIndent(10),
      "Mod-[": () => this.editor.commands.changeIndent(-10),
      "Mod-Enter": () => this.editor.commands.insertPageBreak(),
    };
  },
});

/** Penanda perincian pedoman 4.1.6: 1, 2, 3 · a, b, c · 1), 2) · a), b) */
export const BpsOrderedList = OrderedList.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      listStyle: {
        default: "decimal",
        parseHTML: (el) => el.getAttribute("data-style") ?? "decimal",
        renderHTML: (a) => ({ "data-style": a.listStyle }),
      },
    };
  },
});

/** Penanda bullet poin dan strip. */
export const BpsBulletList = BulletList.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      listStyle: {
        default: "disc",
        parseHTML: (el) => el.getAttribute("data-style") ?? "disc",
        renderHTML: (a) => ({ "data-style": a.listStyle }),
      },
    };
  },
});

export const PageBreak = Node.create({
  name: "pageBreak",
  group: "block",
  atom: true,
  selectable: true,
  parseHTML: () => [{ tag: "div[data-page-break]" }],
  renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-page-break": "", class: "page-break" })],
  addCommands() {
    return {
      insertPageBreak: () => ({ chain }) =>
        chain().insertContent([{ type: "pageBreak" }, { type: "paragraph" }]).run(),
    };
  },
});

// ------------------------------------------------------------------ paginasi

export interface HeadingInfo {
  kind: "heading" | "table" | "figure";
  level: number;
  text: string;
  page: number; // indeks halaman di dalam bagian (0-based)
}

export interface LayoutReport {
  pages: number;
  headings: HeadingInfo[];
  overflow: boolean;
}

export interface PaginationConfig {
  /** Tinggi bidang cetak (px) dan jarak antar awal halaman (px). */
  metrics: () => { bodyH: number; pitch: number; paginate: boolean };
  onLayout: (r: LayoutReport) => void;
}

export const paginationKey = new PluginKey<DecorationSet>("pagination");

function spacer(height: number) {
  const el = document.createElement("div");
  el.className = "pm-page-spacer";
  el.style.height = `${height}px`;
  el.contentEditable = "false";
  return el;
}

/** Mengembalikan true bila dekorasi berubah (perlu diukur ulang). */
function measure(view: EditorView, cfg: PaginationConfig): boolean {
  const { bodyH, pitch, paginate } = cfg.metrics();
  const deco = paginationKey.getState(view.state) ?? DecorationSet.empty;
  const current = new Map<number, number>();
  deco.find().forEach((d) => current.set(d.from, (d.spec as { h: number }).h));

  const next: [number, number][] = [];
  const headings: HeadingInfo[] = [];
  let removed = 0;
  let added = 0;
  let lastBottom = 0;
  let forceBreak = false;

  view.state.doc.forEach((node, offset) => {
    const el = view.nodeDOM(offset) as HTMLElement | null;
    if (!el || !(el instanceof HTMLElement)) return;
    removed += current.get(offset) ?? 0;
    let y = el.offsetTop - removed + added;
    const h = el.offsetHeight;
    if (paginate) {
      const page = Math.floor(y / pitch);
      const pageTop = page * pitch;
      const bodyEnd = pageTop + bodyH;
      const atTop = y <= pageTop + 1;
      let push = 0;
      if (forceBreak && !atTop) push = pageTop + pitch - y;
      else if (y >= bodyEnd - 1) push = pageTop + pitch - y; // mulai di celah antarhalaman
      else if (y + h > bodyEnd + 0.5 && !atTop) push = pageTop + pitch - y;
      if (push > 0.5) {
        next.push([offset, Math.round(push * 100) / 100]);
        added += push;
        y += push;
      }
    }
    forceBreak = node.type.name === "pageBreak";
    const page = paginate ? Math.floor(y / pitch) : 0;
    if (node.type.name === "heading") headings.push({ kind: "heading", level: node.attrs.level, text: node.textContent, page });
    else if (node.attrs.pstyle === "table-title") headings.push({ kind: "table", level: 0, text: node.textContent, page });
    else if (node.attrs.pstyle === "figure-title") headings.push({ kind: "figure", level: 0, text: node.textContent, page });
    lastBottom = Math.max(lastBottom, y + h);
  });

  const pages = paginate ? Math.max(1, Math.floor(Math.max(0, lastBottom - 1) / pitch) + 1) : 1;
  const overflow = !paginate && lastBottom > bodyH + 1;
  const same = next.length === current.size && next.every(([o, h]) => Math.abs((current.get(o) ?? -1) - h) < 0.6);
  if (!same) {
    const set = DecorationSet.create(view.state.doc, next.map(([o, h]) => Decoration.widget(o, () => spacer(h), { side: -1, h, key: `sp${o}-${h}` })));
    view.dispatch(view.state.tr.setMeta(paginationKey, set).setMeta("addToHistory", false));
    return true; // ukur ulang setelah render berikutnya
  }
  cfg.onLayout({ pages, headings, overflow });
  return false;
}

export const Pagination = Extension.create<{ config: PaginationConfig | null }>({
  name: "pagination",
  addOptions: () => ({ config: null }),
  addProseMirrorPlugins() {
    const cfg = this.options.config;
    if (!cfg) return [];
    return [
      new Plugin<DecorationSet>({
        key: paginationKey,
        state: {
          init: () => DecorationSet.empty,
          apply: (tr, old) => tr.getMeta(paginationKey) ?? old.map(tr.mapping, tr.doc),
        },
        props: { decorations: (state) => paginationKey.getState(state) },
        view: (view) => {
          let frame = 0;
          let rounds = 0;
          const schedule = (fromSelf = false) => {
            rounds = fromSelf ? rounds + 1 : 0;
            if (rounds > 6) return; // pengaman agar tidak berulang tanpa henti
            cancelAnimationFrame(frame);
            frame = requestAnimationFrame(() => {
              if (!measure(view, cfg)) rounds = 0;
            });
          };
          const ro = new ResizeObserver(() => schedule(true));
          ro.observe(view.dom);
          const onLoad = (e: Event) => (e.target as HTMLElement).tagName === "IMG" && schedule();
          view.dom.addEventListener("load", onLoad, true);
          document.fonts?.ready.then(() => schedule());
          schedule();
          return {
            update: (v, prev) => {
              const own = v.state.doc === prev.doc && paginationKey.getState(v.state) !== paginationKey.getState(prev);
              if (v.state.doc !== prev.doc || own) schedule(own);
            },
            destroy: () => {
              cancelAnimationFrame(frame);
              ro.disconnect();
              view.dom.removeEventListener("load", onLoad, true);
            },
          };
        },
      }),
    ];
  },
});

/** Paksa pengukuran ulang (mis. setelah margin/ukuran kertas berubah). */
export function repaginate(view: EditorView) {
  view.dispatch(view.state.tr.setMeta(paginationKey, DecorationSet.empty).setMeta("addToHistory", false));
}
