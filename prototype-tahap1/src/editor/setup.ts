import StarterKit from "@tiptap/starter-kit";
import { TextStyle, Color, FontFamily, FontSize, BackgroundColor } from "@tiptap/extension-text-style";
import TextAlign from "@tiptap/extension-text-align";
import Highlight from "@tiptap/extension-highlight";
import Subscript from "@tiptap/extension-subscript";
import Superscript from "@tiptap/extension-superscript";
import { TableKit } from "@tiptap/extension-table";
import Image from "@tiptap/extension-image";
import { Placeholder } from "@tiptap/extensions";
import { BpsBulletList, BpsOrderedList, PageBreak, Pagination, ParagraphFormat, type PaginationConfig } from "./extensions";

export function buildExtensions(pagination: PaginationConfig) {
  return [
    StarterKit.configure({
      heading: { levels: [1, 2, 3, 4] },
      bulletList: false,
      orderedList: false,
      link: { openOnClick: false },
    }),
    BpsBulletList,
    BpsOrderedList,
    TextStyle,
    Color,
    BackgroundColor,
    FontFamily,
    FontSize,
    Highlight.configure({ multicolor: true }),
    Subscript,
    Superscript,
    TextAlign.configure({ types: ["heading", "paragraph"], alignments: ["left", "center", "right", "justify"] }),
    TableKit.configure({ table: { resizable: true } }),
    Image.configure({ allowBase64: true }),
    Placeholder.configure({ placeholder: "Ketik di sini…" }),
    ParagraphFormat,
    PageBreak,
    Pagination.configure({ config: pagination }),
  ];
}

export const FONTS = [
  "Arial", "Calibri", "Cambria", "Georgia", "Helvetica", "Segoe UI", "Tahoma", "Times New Roman", "Verdana", "Roboto",
];
export const FONT_SIZES = [8, 9, 10, 10.5, 11, 12, 14, 16, 18, 20, 24, 28, 32, 36, 48, 60, 72];
export const SWATCHES = [
  "#000000", "#404040", "#7f7f7f", "#bfbfbf", "#ffffff",
  "#00AEEF", "#123a6b", "#1b75bb", "#8dc63f", "#f7941d",
  "#c0392b", "#e67e22", "#f1c40f", "#27ae60", "#8e44ad",
];
