//! Ikon garis Pusaka Studio, digambar sebagai vektor (tajam di semua skala dan tema).
//! Setiap ikon dirancang di kotak 24×24 lalu diskalakan ke ukuran tombol.

use egui::{Color32, Painter, Rect, Response, Sense, Ui, Vec2, vec2};

use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // sebagian ikon disiapkan untuk panel berikutnya
pub enum Icon {
    Select,
    Direct,
    Page,
    Type,
    Line,
    Pen,
    FrameRect,
    Rect,
    Ellipse,
    Table,
    Image,
    Hand,
    Zoom,
    Pages,
    Text,
    Styles,
    Object,
    Swatch,
    Publication,
    Layers,
    AlignLeft,
    AlignCenter,
    AlignRight,
    Justify,
    Plus,
    Minus,
    Trash,
    Undo,
    Redo,
    Export,
    Check,
    Warn,
    Cover,
    Divider,
    Home,
    Info,
    Bold,
    Italic,
    Underline,
    Strike,
    Superscript,
    Subscript,
    IndentLeft,
    IndentFirst,
    SpaceBefore,
    SpaceAfter,
    Leading,
    Tracking,
    FontSize,
    Fill,
    Stroke,
    Rotate,
    FitFill,
    FitContain,
    Center,
    Front,
    Back,
    Group,
    Lock,
    RowAdd,
    ColAdd,
    Merge,
    Split,
    PageNumber,
    CaretDown,
    CaretRight,
    Close,
    Design,
    RotateLeft,
    RotateRight,
    FlipH,
    FlipV,
    TextBox,
    Eyedropper,
    Grid,
    Magnet,
    Paperclip,
    Folder,
    Kerning,
    HScale,
    VScale,
    Baseline,
    Skew,
    Language,
    IndentRight,
}

use egui_phosphor::regular as ph;

/// Glyph Phosphor untuk tiap ikon.
pub fn glyph(icon: Icon) -> &'static str {
    match icon {
        Icon::Select => ph::NAVIGATION_ARROW,
        Icon::Direct => ph::CURSOR,
        Icon::Page => ph::FILE,
        Icon::Type => ph::TEXT_T,
        Icon::Line => ph::LINE_SEGMENT,
        Icon::Pen => ph::PEN_NIB,
        Icon::FrameRect => ph::FRAME_CORNERS,
        Icon::Rect => ph::SQUARE,
        Icon::Ellipse => ph::CIRCLE,
        Icon::Table => ph::TABLE,
        Icon::Image => ph::IMAGE,
        Icon::Hand => ph::HAND,
        Icon::Zoom => ph::MAGNIFYING_GLASS,
        Icon::Pages => ph::COPY,
        Icon::Text => ph::TEXT_AA,
        Icon::Styles => ph::PARAGRAPH,
        Icon::Object => ph::BOUNDING_BOX,
        Icon::Swatch => ph::SWATCHES,
        Icon::Publication => ph::BOOK_OPEN,
        Icon::Layers => ph::STACK,
        Icon::AlignLeft => ph::TEXT_ALIGN_LEFT,
        Icon::AlignCenter => ph::TEXT_ALIGN_CENTER,
        Icon::AlignRight => ph::TEXT_ALIGN_RIGHT,
        Icon::Justify => ph::TEXT_ALIGN_JUSTIFY,
        Icon::Plus => ph::PLUS,
        Icon::Minus => ph::MINUS,
        Icon::Trash => ph::TRASH,
        Icon::Undo => ph::ARROW_COUNTER_CLOCKWISE,
        Icon::Redo => ph::ARROW_CLOCKWISE,
        Icon::Export => ph::EXPORT,
        Icon::Check => ph::CHECK_CIRCLE,
        Icon::Warn => ph::WARNING,
        Icon::Cover => ph::IMAGE_SQUARE,
        Icon::Divider => ph::BOOKMARK_SIMPLE,
        Icon::Home => ph::HOUSE,
        Icon::Info => ph::INFO,
        Icon::Bold => ph::TEXT_B,
        Icon::Italic => ph::TEXT_ITALIC,
        Icon::Underline => ph::TEXT_UNDERLINE,
        Icon::Strike => ph::TEXT_STRIKETHROUGH,
        Icon::Superscript => ph::TEXT_SUPERSCRIPT,
        Icon::Subscript => ph::TEXT_SUBSCRIPT,
        Icon::IndentLeft => ph::TEXT_INDENT,
        Icon::IndentFirst => ph::TEXT_INDENT,
        Icon::SpaceBefore => ph::ARROW_LINE_UP,
        Icon::SpaceAfter => ph::ARROW_LINE_DOWN,
        Icon::Leading => ph::ARROWS_VERTICAL,
        Icon::Tracking => ph::ARROWS_HORIZONTAL,
        Icon::FontSize => ph::TEXT_H,
        Icon::Fill => ph::PAINT_BUCKET,
        Icon::Stroke => ph::SQUARE_HALF,
        Icon::Rotate => ph::ARROW_ARC_RIGHT,
        Icon::FitFill => ph::ARROWS_OUT,
        Icon::FitContain => ph::ARROWS_IN,
        Icon::Center => ph::CROSSHAIR,
        Icon::Front => ph::SELECTION_FOREGROUND,
        Icon::Back => ph::SELECTION_BACKGROUND,
        Icon::Group => ph::SELECTION,
        Icon::Lock => ph::LOCK,
        Icon::RowAdd => ph::ROWS_PLUS_BOTTOM,
        Icon::ColAdd => ph::COLUMNS_PLUS_RIGHT,
        Icon::Merge => ph::ARROWS_MERGE,
        Icon::Split => ph::ARROWS_SPLIT,
        Icon::PageNumber => ph::HASH,
        Icon::CaretDown => ph::CARET_DOWN,
        Icon::CaretRight => ph::CARET_RIGHT,
        Icon::Close => ph::X,
        Icon::Design => ph::PAINT_BRUSH_BROAD,
        Icon::RotateLeft => ph::ARROW_COUNTER_CLOCKWISE,
        Icon::RotateRight => ph::ARROW_CLOCKWISE,
        Icon::FlipH => ph::FLIP_HORIZONTAL,
        Icon::FlipV => ph::FLIP_VERTICAL,
        Icon::TextBox => ph::TEXTBOX,
        Icon::Eyedropper => ph::EYEDROPPER,
        Icon::Grid => ph::GRID_FOUR,
        Icon::Magnet => ph::MAGNET,
        Icon::Paperclip => ph::PAPERCLIP,
        Icon::Folder => ph::FOLDER_OPEN,
        Icon::Kerning => ph::ARROWS_IN_LINE_HORIZONTAL,
        Icon::HScale => ph::ARROWS_OUT_LINE_HORIZONTAL,
        Icon::VScale => ph::ARROWS_OUT_LINE_VERTICAL,
        Icon::Baseline => ph::ARROW_UP,
        Icon::Skew => ph::PARALLELOGRAM,
        Icon::Language => ph::GLOBE,
        Icon::IndentRight => ph::TEXT_OUTDENT,
    }
}

/// Keluarga font ikon: garis (biasa) atau isi (aktif).
pub fn family(filled: bool) -> egui::FontFamily {
    egui::FontFamily::Name(if filled { "phosphor-fill" } else { "phosphor" }.into())
}

pub fn paint(p: &Painter, r: Rect, icon: Icon, color: Color32) {
    paint_with(p, r, icon, color, false);
}

pub fn paint_with(p: &Painter, r: Rect, icon: Icon, color: Color32, filled: bool) {
    let size = r.width().min(r.height());
    p.text(r.center(), egui::Align2::CENTER_CENTER, glyph(icon), egui::FontId::new(size, family(filled)), color);
}

/// Tombol ikon persegi dengan keadaan aktif.
pub fn button(ui: &mut Ui, icon: Icon, size: f32, active: bool, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), active, tip));
    let hovered = resp.hovered();
    let bg = theme::hover_fill(ui, &resp, if active { theme::ACCENT_SOFT } else { Color32::TRANSPARENT });
    ui.painter().rect_filled(rect, 2.0, bg);
    let pad = size * 0.24;
    let color = if active { Color32::WHITE } else if hovered { theme::TEXT } else { theme::TEXT_DIM };
    paint_with(ui.painter(), rect.shrink(pad), icon, color, active);
    resp.on_hover_text(tip)
}

/// Ikon kecil di sebelah teks (untuk menu dan judul).
pub fn small(ui: &mut Ui, icon: Icon, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(13.0, 13.0), Sense::hover());
    paint(ui.painter(), rect, icon, color);
}
