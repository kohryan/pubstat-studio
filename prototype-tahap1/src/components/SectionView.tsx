import { memo, useEffect, useMemo, useRef, type CSSProperties } from "react";
import { EditorContent, useEditor, type Editor, type JSONContent } from "@tiptap/react";
import { buildExtensions } from "../editor/setup";
import { repaginate, type LayoutReport } from "../editor/extensions";
import type { PageInfo } from "../model/pageplan";
import type { PageLayout, Section } from "../model/types";
import { Sheets, geometry } from "./Sheets";

export interface SectionViewProps {
  section: Section;
  layout: PageLayout;
  pages: PageInfo[];
  chapterNo: number;
  showGuides: boolean;
  onReport: (id: string, r: LayoutReport) => void;
  onChange: (id: string, content: JSONContent) => void;
  onFocusEditor: (id: string, e: Editor) => void;
  registerEditor: (id: string, e: Editor | null) => void;
}

export const sectionPaginates = (s: Section, l: PageLayout) =>
  !(s.kind === "kover-depan" || s.kind === "kover-belakang" || (s.kind === "halaman" && l.columns > 1));

function SectionViewImpl(props: SectionViewProps) {
  const { section, layout, pages, chapterNo, showGuides } = props;
  const g = geometry(layout);
  const paginate = sectionPaginates(section, layout);
  const metrics = useRef({ bodyH: g.bodyH, pitch: g.pitch, paginate });
  metrics.current = { bodyH: g.bodyH, pitch: g.pitch, paginate };
  const cb = useRef(props);
  cb.current = props;

  const extensions = useMemo(
    () =>
      buildExtensions({
        metrics: () => metrics.current,
        onLayout: (r) => cb.current.onReport(section.id, r),
      }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [section.id],
  );

  const editor = useEditor({
    extensions,
    content: section.content,
    immediatelyRender: true,
    shouldRerenderOnTransaction: false,
    onUpdate: ({ editor }) => cb.current.onChange(section.id, editor.getJSON()),
    onFocus: ({ editor }) => cb.current.onFocusEditor(section.id, editor),
  });

  useEffect(() => {
    props.registerEditor(section.id, editor);
    return () => props.registerEditor(section.id, null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [editor, section.id]);

  // Ukuran halaman/margin/huruf berubah → hitung ulang paginasi.
  const layoutKey = `${g.bodyW}|${g.bodyH}|${g.pitch}|${paginate}|${layout.baseFont}|${layout.baseSize}|${layout.lineHeight}|${layout.columns}`;
  useEffect(() => {
    if (editor && !editor.isDestroyed) requestAnimationFrame(() => repaginate(editor.view));
  }, [editor, layoutKey]);

  const bodyStyle: CSSProperties & Record<string, string | number> = {
    left: g.x0,
    top: g.top,
    width: g.bodyW,
    fontFamily: `"${layout.baseFont}", Arial, sans-serif`,
    fontSize: `${layout.baseSize}pt`,
    lineHeight: layout.lineHeight,
    "--chap": `"${chapterNo}"`,
  };
  if (!paginate) {
    bodyStyle.height = g.bodyH;
    if (layout.columns > 1 && section.kind === "halaman") {
      bodyStyle.columnCount = layout.columns;
      bodyStyle.columnGap = `${layout.columnGap}mm`;
      bodyStyle.columnFill = "auto";
    }
  }

  const cover = section.kind === "kover-depan" || section.kind === "kover-belakang";
  return (
    <Sheets layout={layout} pages={pages} showGuides={showGuides} variant={cover ? "cover" : "normal"}>
      <div
        className={`section-body sec-${section.kind} ${layout.chapterNumbering && section.kind === "bab" ? "numbered" : ""} ${!paginate ? "fixed" : ""}`}
        style={bodyStyle}
      >
        <EditorContent editor={editor} />
      </div>
    </Sheets>
  );
}

export const SectionView = memo(SectionViewImpl);
