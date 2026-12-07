//! DOCX to Publikasi Studio story adapter. Package, XML, styles and numbering are read by craft-docx;
//! this module maps the neutral Word model into the app's story and style model.

use std::collections::{HashMap, HashSet};

use craft_wordmodel::Block;
use craft_wordmodel::numbering::LevelSuffix;
use craft_wordmodel::para::{InlineObject, NoteKind, Paragraph};
use craft_wordmodel::props::{Align as WordAlign, CharProps as WordCharProps, NumRef, ParaProps as WordParaProps, Underline, VertAlign};
use craft_wordmodel::section::NumFormat;
use craft_wordmodel::styles::{StyleKind, StyleSheet};
use tataletak_doc::story::{BASIC_PARAGRAPH, NO_CHAR_STYLE};
use tataletak_doc::{CharAttrs, CharFormat, ListCounter, ListType, NumberStyle, ParaAttrs, ParaFormat, ParaProps, Story, StoryId, Table};

use crate::{ImportError, Imported, ImportedStyle};

const MAX_NAME_CHARS: usize = 256;
const MAX_NOTE_BYTES: usize = 8 << 20;
const MAX_WARNINGS: usize = 100;

/// Keep Word's outlines as editable paths instead of replacing every preset by a rectangle.
fn shape_path(kind: craft_wordmodel::para::ShapeKind, w: f32, h: f32, corner: Option<u32>, freeform: Option<&craft_wordmodel::freeform::Freeform>) -> Option<tataletak_doc::geom::PathData> {
    use craft_wordmodel::para::ShapeKind;
    use tataletak_doc::geom::{PathData, Point, SubPath};
    let poly = |pts: &[(f32, f32)], closed| SubPath::polyline(&pts.iter().map(|(x, y)| Point::new(f64::from(*x * w), f64::from(*y * h))).collect::<Vec<_>>(), closed);
    let paths = match kind {
        ShapeKind::Rectangle | ShapeKind::RoundedRectangle | ShapeKind::TextBox | ShapeKind::Ellipse => return None,
        ShapeKind::Freeform => {
            let f = freeform?.clone().sanitized();
            if f.w <= 0.0 || f.h <= 0.0 { return None; }
            f.paths.iter().map(|p| poly(&p.pts.iter().map(|[x, y]| (x / f.w, y / f.h)).collect::<Vec<_>>(), p.closed)).collect()
        }
        ShapeKind::Line | ShapeKind::StraightConnector => vec![poly(&[(0.0, 0.0), (1.0, 1.0)], false)],
        ShapeKind::ElbowConnector => vec![poly(&[(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (1.0, 1.0)], false)],
        ShapeKind::CurvedConnector => {
            use tataletak_doc::geom::Anchor;
            vec![SubPath::new(vec![Anchor::with_handles(Point::ZERO, Point::ZERO, Point::new(f64::from(w * 0.5), 0.0)), Anchor::with_handles(Point::new(f64::from(w), f64::from(h)), Point::new(f64::from(w * 0.5), f64::from(h)), Point::new(f64::from(w), f64::from(h)))], false)]
        }
        ShapeKind::Frame => {
            let inset = craft_wordmodel::connector::frame_width(corner, w, h);
            let (ix, iy) = (inset / w.max(0.01), inset / h.max(0.01));
            vec![poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], true), poly(&[(ix, iy), (ix, 1.0 - iy), (1.0 - ix, 1.0 - iy), (1.0 - ix, iy)], true)]
        }
        _ => {
            let outline = craft_wordmodel::wrap::shape_outline(kind, w, h, corner)?;
            let mut paths = vec![poly(&outline, true)];
            if kind == ShapeKind::FlowchartOr {
                paths.extend([poly(&[(0.0, 0.5), (1.0, 0.5)], false), poly(&[(0.5, 0.0), (0.5, 1.0)], false)]);
            }
            paths
        }
    };
    Some(PathData::new(paths))
}

fn capped_name(name: &str) -> String {
    name.chars().take(MAX_NAME_CHARS).collect()
}

fn style_names(styles: &StyleSheet) -> HashMap<String, String> {
    styles.styles.iter().map(|s| (s.id.clone(), capped_name(&s.name))).collect()
}

/// Warna RGB dari Word yang dipakai teks, arsiran, dan garis tabel: menjadi swatch dokumen
/// bernama "R=… G=… B=…".
#[derive(Default)]
pub(crate) struct Swatches(pub Vec<(String, [u8; 3])>);

impl Swatches {
    fn name(&mut self, c: craft_wordmodel::props::Rgb) -> String {
        let rgb = [c.0, c.1, c.2];
        if rgb == [0, 0, 0] {
            return "[Black]".into();
        }
        if rgb == [255, 255, 255] {
            return "[Paper]".into();
        }
        let name = format!("R={} G={} B={}", rgb[0], rgb[1], rgb[2]);
        if !self.0.iter().any(|(n, _)| *n == name) {
            self.0.push((name.clone(), rgb));
        }
        name
    }
}

/// Tinggi baris "single" Word relatif ukuran huruf (ascent + descent + line gap font umum).
/// Tinggi satu baris Word (em) dari metrik font yang terpasang; dipasang aplikasi lewat
/// [`set_line_height_provider`]. Tanpa penyedia (atau font tak ditemukan) dipakai tabel di bawah.
static LINE_HEIGHT: std::sync::OnceLock<fn(&str) -> Option<f32>> = std::sync::OnceLock::new();

/// Pasang penyedia tinggi baris tunggal Word per keluarga font (em), mis. dari basis data font
/// aplikasi: (ascent + descent + line gap) / em, seperti Word mengukur "Single".
pub fn set_line_height_provider(f: fn(&str) -> Option<f32>) {
    let _ = LINE_HEIGHT.set(f);
}

fn single_line(font: &str) -> f32 {
    if let Some(h) = LINE_HEIGHT.get().and_then(|f| f(font)).filter(|h| h.is_finite() && *h > 0.5 && *h < 3.0) {
        return h;
    }
    let f = font.to_ascii_lowercase();
    if f.contains("calibri") {
        1.22
    } else if f.contains("segoe") {
        1.33
    } else if f.contains("cambria") {
        1.17
    } else if f.contains("tahoma") || f.contains("verdana") || f.contains("bookman") {
        1.215
    } else if f.contains("arial") || f.contains("times") || f.contains("helvetica") || f.contains("liberation") {
        1.15
    } else {
        1.17
    }
}

/// Descent Word (winDescent / em) untuk font umum.
fn word_descent(font: &str) -> f64 {
    let f = font.to_ascii_lowercase();
    if f.contains("calibri") {
        0.25
    } else if f.contains("cambria") {
        0.222
    } else if f.contains("segoe") {
        0.26
    } else if f.contains("times") {
        0.216
    } else if f.contains("tahoma") || f.contains("verdana") {
        0.21
    } else {
        0.212
    }
}

/// Spasi baris Word sebagai leading (pt) untuk huruf `size` pt berjenis `font`.
fn word_leading(ls: craft_wordmodel::props::LineSpacing, size: f32, font: &str) -> Option<f64> {
    use craft_wordmodel::props::LineSpacing as L;
    let single = single_line(font) * size;
    let v = match ls {
        L::Multiple(m) => m * single,
        L::AtLeast(v) => v.max(single),
        L::Exactly(v) => v,
    };
    (v.is_finite() && v > 0.5).then_some(f64::from(v))
}

fn char_attrs(p: &WordCharProps, sw: &mut Swatches) -> CharAttrs {
    CharAttrs {
        fill: match p.color {
            Some(craft_wordmodel::props::TextColor::Rgb(c)) => Some(sw.name(c)),
            _ => None,
        },
        font_family: p.font.as_ref().map(|s| capped_name(s)),
        font_style: match (p.bold, p.italic) {
            (Some(true), Some(true)) => Some("Bold Italic".into()),
            (Some(true), _) => Some("Bold".into()),
            (_, Some(true)) => Some("Italic".into()),
            (Some(false), Some(false)) | (Some(false), None) | (None, Some(false)) => Some("Regular".into()),
            _ => None,
        },
        size: p.size.map(f64::from).and_then(tataletak_doc::attrs::imported_type_size),
        underline: p.underline.map(|u| u != Underline::None),
        strikethrough: p.strike.or(p.double_strike),
        capitalization: p.caps.filter(|&on| on).map(|_| tataletak_doc::Capitalization::AllCaps),
        position: p.vert_align.map(|v| match v {
            VertAlign::Superscript => tataletak_doc::Position::Superscript,
            VertAlign::Subscript => tataletak_doc::Position::Subscript,
            VertAlign::Baseline => tataletak_doc::Position::Normal,
        }),
        // Word: kerning hanya bila "Kerning for fonts" dinyalakan (w:kern), 0 = mati.
        kerning: p.kern.map(|k| if k > 0.0 { tataletak_doc::Kerning::Metrics } else { tataletak_doc::Kerning::None }),
        ..Default::default()
    }
}

fn number_style(fmt: NumFormat) -> Option<NumberStyle> {
    match fmt {
        NumFormat::UpperRoman => Some(NumberStyle::UpperRoman),
        NumFormat::LowerRoman => Some(NumberStyle::LowerRoman),
        NumFormat::UpperLetter => Some(NumberStyle::UpperLetters),
        NumFormat::LowerLetter => Some(NumberStyle::LowerLetters),
        NumFormat::DecimalZero => Some(NumberStyle::ArabicLeadingZero),
        NumFormat::Chicago => Some(NumberStyle::Symbols),
        NumFormat::Bullet | NumFormat::None => None,
        _ => Some(NumberStyle::Arabic),
    }
}

fn bullet_char(text: &str, font: Option<&str>) -> String {
    let font = font.unwrap_or_default().to_ascii_lowercase();
    let symbol = font.contains("symbol");
    let wingdings = font.contains("wingdings");
    text.chars()
        .map(|c| {
            let code = u32::from(c);
            let low = if (0xF000..=0xF0FF).contains(&code) { code - 0xF000 } else { code };
            if wingdings {
                return match low {
                    0x6C => '●',
                    0x6E => '■',
                    0x71 => '❑',
                    0x76 => '❖',
                    0xA7 => '▪',
                    0xD8 => '➢',
                    0xFC => '✓',
                    _ => '•',
                };
            }
            if symbol {
                return match low {
                    0x2D => '–',
                    0x6F => '◦',
                    _ => '•',
                };
            }
            match c {
                'o' => '◦',
                '\u{E000}'..='\u{F8FF}' => '•',
                c => c,
            }
        })
        .filter(|c| *c != '\n' && *c != '\r')
        .collect()
}

fn style_numbering(style_id: &str, doc: &craft_wordmodel::Document) -> Option<NumRef> {
    let mut cur = Some(style_id);
    for _ in 0..32 {
        let id = cur?;
        let s = doc.styles.styles.iter().find(|s| s.id == id)?;
        if let Some(num) = s.para.numbering {
            return Some(num);
        }
        cur = s.based_on.as_deref();
    }
    None
}

#[derive(Default)]
struct NumberingState {
    counters: HashMap<String, [Option<u32>; 9]>,
    model_counter: ListCounter,
}

impl NumberingState {
    fn next_para(&mut self, num_ref: NumRef, doc: &craft_wordmodel::Document) -> Option<ParaAttrs> {
        let lv = usize::from(num_ref.level);
        if lv > 8 {
            return None;
        }
        let num = doc.numbering.num(num_ref.num)?;
        let abs = doc.numbering.abstract_of(num_ref.num)?;
        let level = |k: usize| doc.numbering.level(num_ref.num, k as u8);
        let def = level(lv)?;
        if def.text.is_empty() && def.format != NumFormat::Bullet && def.format != NumFormat::None {
            return None;
        }
        let own = !num.start_overrides.is_empty();
        let key = if own { format!("n:{}", num.id) } else { format!("a:{}", abs.id) };
        let start = |k: usize| {
            let o = if own { num.start_overrides.iter().find(|(l, _)| *l as usize == k).map(|(_, s)| *s) } else { None };
            o.or_else(|| level(k).map(|l| l.start)).unwrap_or(1)
        };
        let counters = self.counters.entry(key).or_default();
        let n = counters.get(lv).copied().flatten().map_or_else(|| start(lv), |v| v.saturating_add(1));
        if let Some(c) = counters.get_mut(lv) {
            *c = Some(n);
        }
        for (m, c) in counters.iter_mut().enumerate().skip(lv + 1) {
            let restart = match level(m) {
                None => true,
                Some(l) => {
                    if !l.restart {
                        false
                    } else {
                        match l.restart_after {
                            None => true,
                            Some(r) => lv < r as usize,
                        }
                    }
                }
            };
            if restart {
                *c = None;
            }
        }

        let parent = |k: usize| -> String {
            let v = counters.get(k).copied().flatten().unwrap_or_else(|| start(k));
            match level(k).map(|l| l.format) {
                Some(fmt) if !def.legal => number_style(fmt).map_or_else(String::new, |s| s.format(v)),
                Some(_) => v.to_string(),
                _ => String::new(),
            }
        };

        let mut parents = Vec::new();
        let mut label = |own_level: &str, escape: bool, refs: bool| -> String {
            let mut out = String::new();
            let mut it = def.text.chars().peekable();
            while let Some(c) = it.next() {
                if c == '%'
                    && let Some(k) = it.peek().and_then(|d| d.to_digit(10)).filter(|d| (1..=9).contains(d))
                {
                    it.next();
                    let k = k as usize - 1;
                    let is_number = matches!(level(k).map(|l| l.format), Some(f) if f != NumFormat::Bullet && f != NumFormat::None);
                    if k == lv {
                        out.push_str(own_level);
                    } else if refs && is_number && !def.legal {
                        out.push('^');
                        out.push_str(&(k + 1).to_string());
                        parents.push((k as u32 + 1, parent(k)));
                    } else {
                        let p = parent(k);
                        out.push_str(&if escape { p.replace('^', "^^") } else { p });
                    }
                } else if escape && c == '^' {
                    out.push_str("^^");
                } else if c != '\n' && c != '\r' {
                    out.push(c);
                }
            }
            out
        };

        let (number_sep, bullet_sep) = match def.suffix {
            LevelSuffix::Tab => ("^t", "\t"),
            LevelSuffix::Space => (" ", " "),
            LevelSuffix::Nothing => ("", ""),
        };
        let mut a = ParaAttrs::default();
        let mut fixed_expression = None;
        if def.format == NumFormat::Bullet {
            a.list_type = Some(ListType::Bullets);
            a.bullet_char = Some(bullet_char(&def.text, def.chr.font.as_deref()));
            a.list_separator = Some(bullet_sep.into());
        } else if def.format == NumFormat::None {
            a.list_type = Some(ListType::Bullets);
            a.bullet_char = Some(label("", false, false));
            a.list_separator = Some(bullet_sep.into());
        } else {
            a.list_type = Some(ListType::Numbers);
            a.number_style = number_style(def.format);
            a.number_expression = Some(format!("{}{number_sep}", label("^#", true, true)));
            fixed_expression = Some(format!("{}{number_sep}", label("^#", true, false)));
        }
        a.left_indent = tataletak_doc::attrs::imported_measure(f64::from(def.indent));
        a.first_line_indent = tataletak_doc::attrs::imported_measure(-f64::from(def.hanging));
        a.list_level = Some(u32::from(num_ref.level) + 1);
        if !def.restart {
            a.restart_numbers = Some(false);
        } else if let Some(r) = def.restart_after {
            a.restart_after_level = Some(u32::from(r));
        }

        if a.list_type == Some(ListType::Numbers) {
            let want = n.max(1);
            let mut pp = ParaProps::default();
            pp.apply(&a);
            let mut model = self.model_counter.clone();
            let start = (model.advance(&pp) != want).then_some(want);
            if start.is_some() {
                model = self.model_counter.clone();
                pp.start_at = start;
                model.advance(&pp);
            }
            let level_text = |k: u32| ParaProps { number_expression: format!("^{k}"), ..ParaProps::default() }.number_label_in(&model);
            let expression = parents.iter().any(|(k, text)| level_text(*k) != *text).then(|| fixed_expression.clone()).flatten();
            self.model_counter = model;
            if let Some(s) = start {
                a.start_at = Some(Some(s));
            }
            if let Some(e) = expression {
                a.number_expression = Some(e);
            }
        }

        Some(a)
    }

    fn reset_model_counter(&mut self) {
        self.model_counter = ListCounter::default();
    }
}

/// Cara Word menyusun baris: satu baris sekaligus (tanpa optimasi paragraf); pada rata
/// kiri-kanan spasi kata boleh dipadatkan (Word memadatkan spasi hingga ±79%, terukur dari
/// PDF Word) dan dilebarkan seperlunya.
fn word_composition(a: &mut ParaAttrs) {
    a.composer = Some(tataletak_doc::Composer::SingleLine);
    a.word_space_min = Some(0.75);
    a.word_space_desired = Some(1.0);
    a.word_space_max = Some(10.0);
}

fn para_attrs(p: &WordParaProps) -> ParaAttrs {
    ParaAttrs {
        align: p.align.map(|a| match a {
            WordAlign::Center => tataletak_doc::Align::Center,
            WordAlign::Right => tataletak_doc::Align::Right,
            WordAlign::Justify | WordAlign::Distribute => tataletak_doc::Align::LeftJustified,
            WordAlign::Left => tataletak_doc::Align::Left,
        }),
        left_indent: p.indent_left.map(f64::from).and_then(tataletak_doc::attrs::imported_measure),
        right_indent: p.indent_right.map(f64::from).and_then(tataletak_doc::attrs::imported_measure),
        first_line_indent: p.indent_first.map(f64::from).and_then(tataletak_doc::attrs::imported_measure),
        space_before: p.space_before.map(f64::from).and_then(tataletak_doc::attrs::imported_measure),
        space_after: p.space_after.map(f64::from).and_then(tataletak_doc::attrs::imported_measure),
        // Keep with next / Keep lines together / Widow/Orphan control Word.
        keep_with_next: p.keep_next.map(|k| if k { 1 } else { 0 }),
        keep_lines_together: match (p.keep_lines, p.widow_control) {
            (Some(true), _) | (_, Some(true)) => Some(true),
            (Some(false), Some(false)) | (None, Some(false)) => Some(false),
            _ => None,
        },
        keep_all_lines: p.keep_lines,
        ..Default::default()
    }
}

fn char_format(p: &WordCharProps, names: &HashMap<String, String>, sw: &mut Swatches) -> CharFormat {
    let style = p.style.as_ref().and_then(|id| names.get(id)).cloned().unwrap_or_else(|| NO_CHAR_STYLE.into());
    CharFormat { style, over: char_attrs(p, sw) }
}

fn style_records(styles: &StyleSheet, sw: &mut Swatches, hyphenate: bool) -> (Vec<ImportedStyle>, Vec<ImportedStyle>, HashMap<String, String>) {
    let names = style_names(styles);
    let mut paras = Vec::new();
    let mut chars = Vec::new();
    for style in &styles.styles {
        let name = names.get(&style.id).cloned().unwrap_or_else(|| capped_name(&style.name));
        let based_on = style.based_on.as_ref().and_then(|id| names.get(id)).cloned();
        let mut para = para_attrs(&style.para);
        let mut char_values = char_attrs(&style.chr, sw);
        if based_on.is_none() {
            let mut defaults = para_attrs(&styles.default_para);
            defaults.merge(&para);
            para = defaults;
            let mut defaults = char_attrs(&styles.default_chr, sw);
            // Tanpa w:kern Word tidak mengerning sama sekali.
            defaults.kerning = defaults.kerning.or(Some(tataletak_doc::Kerning::None));
            defaults.merge(&char_values);
            char_values = defaults;
            if !hyphenate {
                // Word memenggal kata hanya bila Hyphenation › Automatic dinyalakan.
                para.hyphenate = Some(false);
            }
            word_composition(&mut para);
            // Widow/Orphan control Word menyala kecuali dimatikan (Word menulis w:val="0").
            if para.keep_lines_together.is_none() {
                para.keep_lines_together = Some(true);
            }
            para.keep_first = para.keep_first.or(Some(2));
            para.keep_last = para.keep_last.or(Some(2));
        }
        if style.kind == StyleKind::Paragraph {
            // Spasi baris Word ("single", 1,15, tepat …) menjadi leading pasti, sebab "Auto"
            // Pubstat (120%) berbeda dengan single Word.
            let rp = styles.resolve_para(&craft_wordmodel::props::ParaProps { style: Some(style.id.clone()), ..Default::default() });
            let rc = styles.resolve_char(Some(&style.id), &WordCharProps::default());
            if let Some(l) = word_leading(rp.line_spacing, rc.size, &rc.font) {
                char_values.leading = Some(tataletak_doc::Leading::Points(l));
            }
        }
        let record = ImportedStyle { name: name.clone(), based_on, para, chars: char_values };
        match style.kind {
            StyleKind::Paragraph => paras.push(record),
            StyleKind::Character if name != NO_CHAR_STYLE => chars.push(record),
            _ => {}
        }
    }
    (paras, chars, names)
}

fn plain_blocks(blocks: &[std::sync::Arc<Block>]) -> String {
    let mut out = String::new();
    let mut first = true;
    for block in blocks {
        match block.as_ref() {
            Block::Para(p) => {
                if !first {
                    out.push('\n');
                }
                first = false;
                // The importer accepts tracked changes: deletions are left out, inline objects expanded.
                let text = p.final_text();
                let is_break = |c: char| matches!(c, tataletak_doc::PAGE_BREAK | tataletak_doc::COLUMN_BREAK);
                out.push_str(&text.chars().map(|c| if is_break(c) { '\n' } else { c }).collect::<String>());
            }
            Block::Table(t) => {
                for row in &t.rows {
                    if !first {
                        out.push('\n');
                    }
                    first = false;
                    out.push_str(&row.cells.iter().map(|c| plain_blocks(&c.blocks)).collect::<Vec<_>>().join("\t"));
                }
            }
        }
    }
    out
}

fn word_text(c: char) -> char {
    use craft_wordmodel::para::{COLUMN_BREAK, LINE_BREAK, PAGE_BREAK};
    match c {
        LINE_BREAK => tataletak_doc::FORCED_LINE_BREAK,
        PAGE_BREAK => tataletak_doc::PAGE_BREAK,
        COLUMN_BREAK => tataletak_doc::COLUMN_BREAK,
        c => c,
    }
}

/// A floating picture's position, or `None` when it is in line with the text.
fn word_float(f: &craft_wordmodel::para::Float) -> Option<crate::WordFloat> {
    use craft_wordmodel::para::{Anchor, FloatAlign, Wrap};
    let wrap = match f.wrap {
        Wrap::Inline => return None,
        Wrap::BehindText => "behind",
        Wrap::InFrontOfText => "front",
        Wrap::Square => "square",
        Wrap::Tight => "tight",
        Wrap::Through => "through",
        Wrap::TopAndBottom => "topBottom",
    };
    let rel = |a: &Anchor| match a {
        Anchor::Page => "page",
        Anchor::Column => "column",
        Anchor::Paragraph => "paragraph",
        Anchor::Line => "line",
        Anchor::Character => "character",
        Anchor::LeftMargin | Anchor::InsideMargin => "leftMargin",
        Anchor::RightMargin | Anchor::OutsideMargin => "rightMargin",
        Anchor::TopMargin => "topMargin",
        Anchor::BottomMargin => "bottomMargin",
        _ => "margin",
    };
    let align = |a: &Option<FloatAlign>| {
        a.as_ref().map(|a| match a {
            FloatAlign::Start => "start",
            FloatAlign::Center => "center",
            FloatAlign::End => "end",
            FloatAlign::Inside => "inside",
            FloatAlign::Outside => "outside",
        })
    };
    let num = |v: f32| if v.is_finite() { f64::from(v) } else { 0.0 };
    Some(crate::WordFloat { wrap, h_rel: rel(&f.h_rel), v_rel: rel(&f.v_rel), x: num(f.x), y: num(f.y), h_align: align(&f.h_align), v_align: align(&f.v_align) })
}

struct ImportContext<'a> {
    doc: &'a craft_wordmodel::Document,
    /// Perataan vertikal sel dari `w:tcPr` gaya tabel (dibaca langsung dari styles.xml).
    style_valign: HashMap<String, craft_wordmodel::props::VAlign>,
    names: &'a HashMap<String, String>,
    default_para: String,
    warned_objects: bool,
    notes_done: HashSet<u32>,
    note_bytes: usize,
    warnings: Vec<String>,
    numbering: NumberingState,
    /// Keep pictures: each becomes [`crate::image_token`] in the text and an entry in `images`.
    image_tokens: bool,
    images: Vec<crate::WordImage>,
    /// How each Word section starts, in order, and the section the import is in: a paragraph
    /// after a section break starts on the next (odd/even) page, like the section.
    section_starts: Vec<craft_wordmodel::section::SectionStart>,
    section: usize,
    pending_start: Option<tataletak_doc::StartParagraph>,
    /// Page numbering of each Word section (start number, style), the one waiting for the next
    /// section's first paragraph, and the restarts found (paragraph index, start, style).
    section_numbers: Vec<(Option<u32>, &'static str)>,
    pending_restart: Option<(u32, &'static str)>,
    restarts: Vec<(usize, u32, &'static str)>,
    /// A section waiting for its first paragraph, and the section starts found.
    pending_section: Option<usize>,
    section_paras: Vec<(usize, usize)>,
    /// Width tables are set to: the first section's text width (300 pt when unknown).
    table_width: f64,
    /// Page width: a Word table may run past the margins up to it.
    page_width: f64,
    swatches: Swatches,
    /// Word's Automatic hyphenation.
    hyphenate: bool,
    /// Inside a table: the table style's paragraph and run formatting for the current cell
    /// (whole table + its conditional regions), applied under the paragraph style chain.
    cell_format: Option<(craft_wordmodel::props::ParaProps, WordCharProps)>,
    /// The previous paragraph of the current story: style id, Word's contextual spacing, and
    /// where it starts (for "Don't add space between paragraphs of the same style").
    last_para: Option<(Option<String>, bool, usize)>,
    /// Leading, ukuran, dan font run pertama sel tabel yang sedang dibaca (baseline pertama).
    first_line: Option<(f64, f64, String)>,
    /// Inside the cached result of a PAGE field (replaced by the live page number).
    skip_field_result: bool,
    /// The format of the previous paragraph's mark (Word's ¶): the paragraph break carries it,
    /// so an empty paragraph is as tall as Word makes it.
    last_mark: Option<CharFormat>,
}

/// Kode bidang Word nomor halaman (`PAGE`, bukan `PAGEREF`/`NUMPAGES`).
fn is_page_field(instr: &str) -> bool {
    instr.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case("PAGE"))
}

fn append_paragraph(ctx: &mut ImportContext<'_>, p: &Paragraph, st: &mut Story) {
    let para_at = st.len();
    let style = p.props.style.as_ref().and_then(|id| ctx.names.get(id)).cloned().unwrap_or_else(|| ctx.default_para.clone());

    let props = match &ctx.cell_format {
        Some((tp, _)) => {
            let mut patched = ctx.doc.styles.table_para_patch(&p.props, tp);
            patched.overlay(&p.props);
            patched
        }
        None => p.props.clone(),
    };
    let mut attrs = para_attrs(&props);
    // Paragraf yang hanya berisi rumus tampilan (display) berada di tengah, seperti di Word.
    let only_display_math = !p.objects.is_empty()
        && p.objects.iter().all(|o| matches!(o, InlineObject::Equation { display: true, .. }))
        && p.text.chars().all(|c| c == craft_wordmodel::para::OBJ || c.is_whitespace());
    if only_display_math {
        attrs.align = Some(tataletak_doc::Align::Center);
        attrs.first_line_indent = Some(0.0);
    }
    if !ctx.hyphenate {
        attrs.hyphenate = Some(false);
    }
    word_composition(&mut attrs);
    // Spasi baris Word dihitung per run dari ukuran dan jenis huruf run itu sendiri (Word
    // mengukur baris dari huruf yang ada di baris tersebut).
    let resolved_para = ctx.doc.styles.resolve_para(&props);
    // Tab stop Word (gaya + langsung, "clear" sudah diterapkan): posisi dari tepi kiri kolom,
    // perataan, dan pemandu titik/garis (Daftar Isi "Judul ........ 5").
    {
        use craft_wordmodel::props::{TabAlign as WA, TabLeader as WL};
        let tabs: Vec<tataletak_doc::TabStop> = resolved_para
            .tabs
            .iter()
            .filter(|t| !matches!(t.align, WA::Clear | WA::Bar) && t.pos.is_finite() && t.pos >= 0.0)
            .map(|t| tataletak_doc::TabStop {
                position: f64::from(t.pos),
                align: match t.align {
                    WA::Center => tataletak_doc::TabAlign::Center,
                    WA::Right => tataletak_doc::TabAlign::Right,
                    WA::Decimal => tataletak_doc::TabAlign::Char,
                    _ => tataletak_doc::TabAlign::Left,
                },
                leader: match t.leader {
                    WL::Dot => ".".into(),
                    WL::Hyphen => "-".into(),
                    WL::Underscore => "_".into(),
                    WL::MiddleDot => "·".into(),
                    WL::None => String::new(),
                },
                align_on: if t.align == WA::Decimal { ",".into() } else { String::new() },
            })
            .collect();
        if !tabs.is_empty() {
            // Word membiarkan tab melewati inden kanan sampai margin (nomor halaman Daftar Isi);
            // inden kanan dikurangi seperlunya agar tab terjauh tetap muat di baris yang sama.
            let far = tabs.iter().map(|t| t.position).fold(0.0f64, f64::max);
            let right = attrs.right_indent.unwrap_or(0.0);
            if ctx.cell_format.is_none() && far > ctx.table_width - right {
                attrs.right_indent = Some((ctx.table_width - far).max(0.0));
            }
            attrs.tabs = Some(tabs);
        }
    }
    let line_spacing = resolved_para.line_spacing;
    // Spasi kontekstual Word: antara dua paragraf bergaya sama, spasi milik paragraf yang
    // menyalakannya diabaikan.
    let this_style = p.props.style.clone().or_else(|| Some("Normal".into()));
    if let Some((prev_style, prev_ctx, prev_at)) = ctx.last_para.take()
        && prev_style == this_style
    {
        if resolved_para.contextual_spacing {
            attrs.space_before = Some(0.0);
        }
        if prev_ctx {
            let pi = st.para_at(prev_at);
            if let Some(pf) = st.paras.get_mut(pi) {
                pf.para.space_after = Some(0.0);
            }
        }
    }
    ctx.last_para = Some((this_style, resolved_para.contextual_spacing, para_at));
    let table_chr = ctx.cell_format.as_ref().map(|(_, tc)| ctx.doc.styles.table_char_patch(p.props.style.as_deref(), None, tc));
    if let Some(start) = ctx.pending_start.take() {
        attrs.start_paragraph = Some(start);
    }
    if ctx.cell_format.is_none()
        && let Some((n, style)) = ctx.pending_restart.take()
    {
        ctx.restarts.push((st.para_at(para_at), n, style));
    }
    if ctx.cell_format.is_none()
        && let Some(sec) = ctx.pending_section.take()
    {
        ctx.section_paras.push((st.para_at(para_at), sec));
    }
    let num_ref = match p.props.numbering {
        Some(n) if n.num == 0 => None,
        Some(n) => Some(n),
        None => p.props.style.as_deref().and_then(|id| style_numbering(id, ctx.doc)),
    };
    let list_attrs = num_ref.and_then(|nr| ctx.numbering.next_para(nr, ctx.doc));
    if let Some(la) = list_attrs {
        let direct = attrs;
        attrs = la;
        attrs.merge(&direct);
    } else {
        ctx.numbering.reset_model_counter();
    }

    st.format_paras(para_at..para_at, |fmt| *fmt = ParaFormat { style: style.clone(), para: attrs.clone(), ..Default::default() });

    let mut object_i = 0usize;
    let mut last_format: Option<CharFormat> = None;
    let mut chunk = String::new();
    let flush = |st: &mut Story, fmt: &mut Option<CharFormat>, text: &mut String| {
        if !text.is_empty() {
            st.insert_with(st.len(), text, fmt.clone().unwrap_or_default());
            text.clear();
        }
    };
    for (at, c) in p.text.char_indices() {
        let run = p
            .runs
            .iter()
            .scan(0usize, |offset, r| {
                let range = *offset..offset.saturating_add(r.len);
                *offset = range.end;
                Some((range, r))
            })
            .find(|(range, _)| range.contains(&at))
            .map(|(_, r)| r);

        if run.is_some_and(|r| r.props.del.is_some()) {
            if c == craft_wordmodel::para::OBJ {
                object_i = object_i.saturating_add(1);
            }
            continue;
        }

        let mut fmt = run.map(|r| char_format(&r.props, ctx.names, &mut ctx.swatches)).unwrap_or_default();
        if let Some(tc) = &table_chr {
            // Format gaya tabel (judul kolom tebal, warna, dsb.) di bawah format langsung run.
            let mut base = char_attrs(tc, &mut ctx.swatches);
            base.merge(&fmt.over);
            fmt.over = base;
        }
        if fmt.over.leading.is_none() {
            let rc = ctx.doc.styles.resolve_char(p.props.style.as_deref(), &run.map(|r| r.props.clone()).unwrap_or_default());
            let size = fmt.over.size.map(|v| v as f32).unwrap_or(rc.size);
            let font = fmt.over.font_family.clone().unwrap_or_else(|| rc.font.clone());
            if let Some(l) = word_leading(line_spacing, size, &font) {
                fmt.over.leading = Some(tataletak_doc::Leading::Points(l));
            }
        }
        if ctx.first_line.is_none()
            && let Some(tataletak_doc::Leading::Points(l)) = fmt.over.leading
        {
            let rc = ctx.doc.styles.resolve_char(p.props.style.as_deref(), &run.map(|r| r.props.clone()).unwrap_or_default());
            let size = fmt.over.size.unwrap_or(f64::from(rc.size));
            let font = fmt.over.font_family.clone().unwrap_or_else(|| rc.font.clone());
            ctx.first_line = Some((l, size, font));
        }
        if last_format.as_ref().is_some_and(|prev| prev != &fmt) {
            flush(st, &mut last_format, &mut chunk);
        }
        last_format = Some(fmt);
        if c == craft_wordmodel::para::OBJ {
            flush(st, &mut last_format, &mut chunk);
            if let Some(object) = p.objects.get(object_i) {
                match object {
                    InlineObject::Image { media, w, h, float, crop, .. } if ctx.image_tokens => match ctx.doc.media.get(media) {
                        Some(bytes) => {
                            let token = crate::image_token(ctx.images.len());
                            let (width, height) = (f64::from(*w), f64::from(*h));
                            let crop = crop.map(|c| if c.is_finite() { f64::from(c).clamp(0.0, 0.95) } else { 0.0 });
                            let (rotation, flip_h, flip_v) = (if float.rot.is_finite() { f64::from(float.rot) } else { 0.0 }, float.flip_h, float.flip_v);
                            let float = word_float(float);
                            ctx.images.push(crate::WordImage { name: media.clone(), bytes: bytes.clone(), width, height, float, shape: None, crop, rotation, flip_h, flip_v, baseline: None, math_line: [0.0; 2] });
                            st.insert_with(st.len(), &token, last_format.clone().unwrap_or_default());
                        }
                        None => ctx.warned_objects = true,
                    },
                    InlineObject::Graphic { w, h, float, graphic, .. } if ctx.image_tokens && !graphic.items.is_empty() => {
                        // Grafik (chart) dan SmartArt Word: digambar ulang sebagai SVG vektor.
                        let token = crate::image_token(ctx.images.len());
                        ctx.images.push(crate::WordImage {
                            name: format!("grafik-{}.svg", ctx.images.len()),
                            bytes: std::sync::Arc::new(graphic_svg(graphic, *w, *h)),
                            width: f64::from(*w),
                            height: f64::from(*h),
                            float: word_float(float),
                            shape: None,
                            crop: [0.0; 4],
                            rotation: if float.rot.is_finite() { f64::from(float.rot) } else { 0.0 },
                            flip_h: float.flip_h,
                            flip_v: float.flip_v,
                            baseline: None,
                            math_line: [0.0; 2],
                        });
                        st.insert_with(st.len(), &token, last_format.clone().unwrap_or_default());
                    }
                    InlineObject::Shape { kind, w, h, fill, stroke, stroke_width, float, story, extra, freeform, .. } if ctx.image_tokens => {
                        use craft_wordmodel::para::ShapeKind;
                        // Kotak teks: isinya menjadi .docx kecil (gaya & gambar sama).
                        let text_docx = story.and_then(|id| ctx.doc.parts.get(&id)).filter(|part| !plain_blocks(&part.blocks).trim().is_empty()).and_then(|part| {
                            let mut sub = ctx.doc.clone();
                            sub.body = part.blocks.clone();
                            craft_docx::write(&sub).ok()
                        });
                        let gradient = match fill {
                            Some(craft_wordmodel::fill::Fill::Gradient(g)) => {
                                use tataletak_doc::color::{Color, Gradient, GradientKind, GradientStop};
                                let (kind, angle) = match g.kind {
                                    craft_wordmodel::fill::GradientKind::Linear { angle, .. } => (GradientKind::Linear, -f64::from(angle)),
                                    _ => (GradientKind::Radial, 0.0),
                                };
                                Some((Gradient { kind, stops: g.stops.iter().map(|s| GradientStop { opacity: (1.0 - s.transparency / 100.0).clamp(0.0, 1.0), ..GradientStop::new((s.pos / 100.0).clamp(0.0, 1.0), Color::rgb(f32::from(s.color.0) / 255.0, f32::from(s.color.1) / 255.0, f32::from(s.color.2) / 255.0)) }).collect() }, angle))
                            }
                            _ => None,
                        };
                        let (fill, fill_opacity) = match fill {
                            Some(craft_wordmodel::fill::Fill::Solid { color, transparency }) => (Some([color.0, color.1, color.2]), (1.0 - transparency / 100.0).clamp(0.0, 1.0)),
                            Some(craft_wordmodel::fill::Fill::Gradient(g)) => (g.stops.first().map(|s| [s.color.0, s.color.1, s.color.2]), 1.0),
                            None => (None, 1.0),
                        };
                        let token = crate::image_token(ctx.images.len());
                        ctx.images.push(crate::WordImage {
                            name: "shape".into(),
                            bytes: std::sync::Arc::new(Vec::new()),
                            width: f64::from(*w),
                            height: f64::from(*h),
                            float: word_float(float),
                            shape: Some(crate::WordShape {
                                ellipse: matches!(kind, ShapeKind::Ellipse),
                                path: shape_path(*kind, *w, *h, extra.corner, freeform.as_deref()),
                                corner: if matches!(kind, ShapeKind::RoundedRectangle) { extra.corner.map_or(1.0 / 6.0, |c| f64::from(c) / 100_000.0) } else { 0.0 },
                                inset: {
                                    let body = story.and_then(|id| ctx.doc.parts.get(&id)).map(|p| p.body).unwrap_or_default();
                                    body.inset.unwrap_or(craft_wordmodel::TEXT_BOX_INSET).map(|e| f64::from(e) / 12_700.0)
                                },
                                v_anchor: match story.and_then(|id| ctx.doc.parts.get(&id)).map(|p| p.body.anchor) {
                                    Some(craft_wordmodel::props::VAlign::Center) => "center",
                                    Some(craft_wordmodel::props::VAlign::Bottom) => "bottom",
                                    _ => "top",
                                },
                                auto_fit: story.and_then(|id| ctx.doc.parts.get(&id)).is_some_and(|p| p.body.auto_fit),
                                fill,
                                gradient,
                                fill_opacity,
                                stroke: stroke.map(|c| [c.0, c.1, c.2]),
                                stroke_width: f64::from(*stroke_width),
                                text_docx,
                            }),
                            crop: [0.0; 4],
                            rotation: if float.rot.is_finite() { f64::from(float.rot) } else { 0.0 },
                            flip_h: float.flip_h,
                            flip_v: float.flip_v,
                            baseline: None,
                            math_line: [0.0; 2],
                        });
                        st.insert_with(st.len(), &token, last_format.clone().unwrap_or_default());
                    }
                    InlineObject::Field { instr, .. } if is_page_field(instr) => {
                        st.insert_with(st.len(), &tataletak_doc::story::PAGE_NUMBER.to_string(), last_format.clone().unwrap_or_default());
                    }
                    InlineObject::FieldStart { instr, .. } if is_page_field(instr) => {
                        // Nomor halaman otomatis; hasil tersimpan bidang (angka lama) dilewati.
                        st.insert_with(st.len(), &tataletak_doc::story::PAGE_NUMBER.to_string(), last_format.clone().unwrap_or_default());
                        ctx.skip_field_result = true;
                    }
                    InlineObject::FieldEnd if ctx.skip_field_result => {
                        ctx.skip_field_result = false;
                    }
                    InlineObject::FieldStart { .. } | InlineObject::FieldEnd => {}
                    InlineObject::Equation { linear, math, display } => {
                        let nodes = if math.nodes.is_empty() { craft_wordmodel::math::parse_linear(linear) } else { math.nodes.clone() };
                        if ctx.image_tokens && crate::math_svg::needs_layout(&nodes) {
                            // Rumus 2D (pecahan, ∏/∑ dengan batas, akar, garis atas …) seperti
                            // tampilan Word: SVG vektor sebaris, garis dasarnya segaris teks.
                            let rc = ctx.doc.styles.resolve_char(p.props.style.as_deref(), &run.map(|r| r.props.clone()).unwrap_or_default());
                            // Ukuran rumus: ukuran run rumus Word (m:r), lalu teks di sekitarnya.
                            let size = crate::math_svg::run_size(&nodes)
                                .or(last_format.as_ref().and_then(|f| f.over.size))
                                .unwrap_or(f64::from(rc.size))
                                .max(1.0);
                            let (svg, w, a, d) = crate::math_svg::render(&nodes, size, *display, [0, 0, 0]);
                            // Word: baris rumus dimulai di bawah baris sebelumnya; garis dasarnya
                            // turun sejauh descent baris itu + ascent rumus + tambahan spasi baris
                            // (pengali × satu baris Cambria Math, terukur dari PDF Word).
                            let multiple = match line_spacing {
                                craft_wordmodel::props::LineSpacing::Multiple(m) if m.is_finite() && m > 0.0 => f64::from(m),
                                _ => 1.0,
                            };
                            let math_line = [a + 0.212 * size + (multiple - 1.0) * single_line("Cambria Math") as f64 * size, d];
                            let token = crate::image_token(ctx.images.len());
                            ctx.images.push(crate::WordImage {
                                name: format!("rumus-{}.svg", ctx.images.len()),
                                bytes: std::sync::Arc::new(svg),
                                width: w,
                                height: a + d,
                                float: None,
                                shape: None,
                                crop: [0.0; 4],
                                baseline: Some(d),
                                math_line,
                                rotation: 0.0,
                                flip_h: false,
                                flip_v: false,
                            });
                            // Seperti Word, baris rumus setinggi rumusnya (leading otomatis).
                            let mut f = last_format.clone().unwrap_or_default();
                            f.over.leading = Some(tataletak_doc::Leading::Auto);
                            st.insert_with(st.len(), &token, f);
                            object_i = object_i.saturating_add(1);
                            continue;
                        }
                        let mut segs = Vec::new();
                        math_segments(&nodes, tataletak_doc::Position::Normal, &mut segs);
                        let base = last_format.clone().unwrap_or_default();
                        for seg in segs {
                            let mut f = base.clone();
                            // Seperti Word: huruf rumus Cambria Math, variabel berupa huruf miring
                            // matematis Unicode (𝑃, 𝑛), bukan gaya Italic.
                            f.over.font_family = Some("Cambria Math".into());
                            f.over.font_style = Some("Regular".into());
                            if seg.pos != tataletak_doc::Position::Normal {
                                f.over.position = Some(seg.pos);
                            }
                            let text: String = if seg.italic {
                                seg.text.chars().map(|c| if c.is_ascii_alphabetic() { craft_wordmodel::math::math_alnum(c, false, true, Default::default()) } else { c }).collect()
                            } else {
                                seg.text
                            };
                            st.insert_with(st.len(), &text, f);
                        }
                    }
                    InlineObject::NoteRef { kind: NoteKind::Footnote, id, .. } => {
                        let mut text = ctx.doc.parts.get(id).map(|part| plain_blocks(&part.blocks)).unwrap_or_default();
                        if ctx.notes_done.contains(id) {
                            text.clear();
                            add_warning(
                                &mut ctx.warnings,
                                format!("Footnote {id} is referenced more than once in the Word file: the text is kept at its first reference."),
                            );
                        } else if ctx.note_bytes.saturating_add(text.len()) > MAX_NOTE_BYTES {
                            text.clear();
                            add_warning(
                                &mut ctx.warnings,
                                format!("The Word file's footnotes are longer than {} MB: the rest were imported empty.", MAX_NOTE_BYTES / (1 << 20)),
                            );
                        } else {
                            ctx.notes_done.insert(*id);
                            ctx.note_bytes = ctx.note_bytes.saturating_add(text.len());
                        }
                        let _ = st.insert_note(st.len(), &text, ParaFormat::default());
                    }
                    InlineObject::NoteRef { .. } => {
                        ctx.warned_objects = true;
                        let _ = st.insert_note(st.len(), "", ParaFormat::default());
                    }
                    other => {
                        let text = other.plain_text();
                        if text.is_empty() {
                            ctx.warned_objects = true;
                        } else {
                            st.insert_with(st.len(), text, last_format.clone().unwrap_or_default());
                        }
                    }
                }
            } else {
                ctx.warned_objects = true;
            }
            object_i = object_i.saturating_add(1);
        } else if !ctx.skip_field_result {
            chunk.push(word_text(c));
        }
    }
    flush(st, &mut last_format, &mut chunk);
    // Tanda paragraf Word (¶): ukuran & huruf baris kosong, serta spasi barisnya.
    let mut mark = char_format(&p.mark, ctx.names, &mut ctx.swatches);
    if let Some(tc) = &table_chr {
        let mut base = char_attrs(tc, &mut ctx.swatches);
        base.merge(&mark.over);
        mark.over = base;
    }
    let rc = ctx.doc.styles.resolve_char(p.props.style.as_deref(), &p.mark);
    let size = mark.over.size.map(|v| v as f32).unwrap_or(rc.size);
    let font = mark.over.font_family.clone().unwrap_or_else(|| rc.font.clone());
    if let Some(l) = word_leading(line_spacing, size, &font) {
        mark.over.leading = Some(tataletak_doc::Leading::Points(l));
    }
    // Paragraf kosong: tanpa huruf, tingginya dari tanda paragrafnya.
    if st.len() == para_at {
        st.insert_with(st.len(), "", mark.clone());
    }
    ctx.last_mark = Some(mark);
}

/// Gaya tabel Word beserta rantai `basedOn`-nya: format paragraf, run, dan bagian bersyarat.
fn table_style(doc: &craft_wordmodel::Document, id: Option<&str>) -> (craft_wordmodel::props::ParaProps, WordCharProps, craft_wordmodel::styles::TableStyleParts) {
    let mut para = craft_wordmodel::props::ParaProps::default();
    let mut chr = WordCharProps::default();
    let mut parts = craft_wordmodel::styles::TableStyleParts::default();
    if let Some(id) = id {
        for s in doc.styles.chain(id) {
            para.overlay(&s.para);
            chr.overlay(&s.chr);
            if let Some(t) = &s.table {
                parts.overlay(t);
            }
        }
    }
    (para, chr, parts)
}

/// `w:style/w:tcPr/w:vAlign` gaya tabel (dengan pewarisan basedOn). Pembaca DOCX hanya
/// membaca perataan vertikal dari bagian bersyarat, padahal Word juga memakainya di tingkat gaya.
fn table_style_valign(bytes: &[u8]) -> HashMap<String, craft_wordmodel::props::VAlign> {
    use craft_wordmodel::props::VAlign;
    use std::io::Read;
    let mut out = HashMap::new();
    let Ok(mut zip) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) else { return out };
    let mut xml = String::new();
    let Ok(mut f) = zip.by_name("word/styles.xml") else { return out };
    if f.read_to_string(&mut xml).is_err() {
        return out;
    }
    let attr = |tag: &str, name: &str| -> Option<String> {
        let i = tag.find(&format!("{name}=\""))? + name.len() + 2;
        Some(tag[i..].split('"').next()?.to_string())
    };
    let mut own: HashMap<String, (Option<VAlign>, Option<String>)> = HashMap::new();
    for chunk in xml.split("<w:style ").skip(1) {
        let Some(end) = chunk.find("</w:style>") else { continue };
        let body = &chunk[..end];
        let head = body.split('>').next().unwrap_or("");
        if !head.contains("w:type=\"table\"") {
            continue;
        }
        let Some(id) = attr(head, "w:styleId") else { continue };
        // Buang bagian bersyarat; sisanya tcPr milik gaya itu sendiri.
        let mut plain = String::new();
        let mut rest = body;
        while let Some(i) = rest.find("<w:tblStylePr") {
            plain.push_str(&rest[..i]);
            rest = rest[i..].find("</w:tblStylePr>").map(|j| &rest[i + j..][15..]).unwrap_or("");
        }
        plain.push_str(rest);
        let based = plain.find("<w:basedOn ").and_then(|i| attr(plain[i..].split('>').next().unwrap_or(""), "w:val"));
        let va = plain.find("<w:tcPr>").and_then(|i| {
            let tc = &plain[i..plain[i..].find("</w:tcPr>").map(|j| i + j).unwrap_or(plain.len())];
            let k = tc.find("<w:vAlign ")?;
            attr(tc[k..].split('>').next().unwrap_or(""), "w:val")
        });
        let va = va.map(|v| match v.as_str() {
            "center" => VAlign::Center,
            "bottom" => VAlign::Bottom,
            _ => VAlign::Top,
        });
        own.insert(id, (va, based));
    }
    for id in own.keys() {
        let mut cur = Some(id.clone());
        for _ in 0..16 {
            let Some(k) = cur else { break };
            let Some((va, based)) = own.get(&k) else { break };
            if let Some(v) = va {
                out.insert(id.clone(), *v);
                break;
            }
            cur = based.clone();
        }
    }
    out
}

fn word_stroke(b: Option<&craft_wordmodel::props::Border>, sw: &mut Swatches) -> tataletak_doc::CellStroke {
    use craft_wordmodel::props::BorderStyle;
    match b {
        Some(b) if b.style != BorderStyle::None => tataletak_doc::CellStroke {
            weight: f64::from(b.width.max(0.25)),
            color: b.color.map(|c| sw.name(c)).unwrap_or_else(|| "[Black]".into()),
            ..Default::default()
        },
        _ => tataletak_doc::CellStroke { weight: 0.0, ..Default::default() },
    }
}

/// Tabel Word menjadi tabel Pubstat: lebar kolom dari grid, sel gabungan (gridSpan, vMerge),
/// arsiran, garis, margin sel, perataan vertikal, tinggi baris, baris judul berulang, serta
/// format gaya tabel (baris judul, baris berselang, kolom pertama, baris total).
fn word_table(ctx: &mut ImportContext<'_>, table: &craft_wordmodel::table::Table, id: u64) -> Table {
    use craft_wordmodel::props::{HeightRule, VAlign, VMerge};
    let ncols = table.grid.len().max(table.rows.iter().map(|r| r.cells.iter().map(|c| c.props.span.max(1) as usize).sum::<usize>() + r.props.grid_before as usize).max().unwrap_or(1)).max(1);
    let nrows = table.rows.len().max(1);
    let header_rows = table.rows.iter().take_while(|r| r.props.header).count();
    let mut t = Table::new(id, nrows.saturating_sub(header_rows).max(1), ncols, header_rows.min(nrows.saturating_sub(1)), 0, ctx.table_width);
    let (ncols, nrows) = (t.ncols(), t.nrows());
    // Lebar kolom: grid Word (pt), diperkecil seimbang bila melebihi lebar teks.
    let mut widths: Vec<f64> = (0..ncols).map(|i| table.grid.get(i).map(|w| f64::from(*w)).filter(|w| *w > 1.0).unwrap_or(0.0)).collect();
    let known: f64 = widths.iter().sum();
    let missing = widths.iter().filter(|w| **w <= 0.0).count();
    if missing > 0 {
        let rest = ((ctx.table_width - known) / missing as f64).max(18.0);
        for w in widths.iter_mut().filter(|w| **w <= 0.0) {
            *w = rest;
        }
    }
    let total: f64 = widths.iter().sum();
    // Word membiarkan tabel melewati margin (lebar tabel + inden negatif); hanya tabel yang
    // lebih lebar dari halaman diperkecil.
    let max_w = (ctx.page_width - 24.0).max(ctx.table_width);
    let scale = if total > max_w { max_w / total } else { 1.0 };
    for (c, w) in widths.iter().enumerate() {
        t.columns[c].width = (w * scale).max(3.0);
    }
    t.options.border = tataletak_doc::CellStroke { weight: 0.0, ..Default::default() };
    t.options.borders = [None, None, None, None];
    t.options.repeat_header = header_rows > 0;
    let (style_para, style_chr, parts) = table_style(ctx.doc, table.props.style.as_deref());
    let look = &table.props.look;
    // Garis tabel: gaya tabel lalu garis langsung tabel, digabung per sisi (seperti Word).
    let tb = match (parts.borders, table.props.borders) {
        (Some(mut b), Some(p)) => {
            b.overlay(&p);
            Some(b)
        }
        (b, p) => p.or(b),
    };
    let margins = table.props.cell_margins.or(parts.cell_margins).unwrap_or([0.0, 5.4, 0.0, 5.4]);
    let band = parts.band_size.unwrap_or(0).max(0);
    let col_band = parts.col_band_size.unwrap_or(0).max(0);
    let mut owner: Vec<Option<usize>> = vec![None; ncols];
    let saved = ctx.cell_format.take();
    for (r, row) in table.rows.iter().enumerate().take(nrows) {
        if let Some(h) = row.props.height.filter(|h| *h > 0.0) {
            t.rows[r].height = f64::from(h);
            t.rows[r].mode = if row.props.height_rule == HeightRule::Exact { tataletak_doc::RowHeightMode::Exactly } else { tataletak_doc::RowHeightMode::AtLeast };
        }
        let is_header = look.header_row && r == 0 || row.props.header;
        let is_total = look.total_row && r + 1 == table.rows.len();
        let body_index = r.saturating_sub(if look.header_row { 1 } else { 0 });
        let band_row = (look.banded_rows && band > 0 && !is_header && !is_total).then(|| (body_index / band as usize) % 2 == 0);
        let mut c = row.props.grid_before as usize;
        for cell in &row.cells {
            if c >= ncols {
                break;
            }
            let span = (cell.props.span.max(1) as usize).min(ncols - c);
            if cell.props.vmerge == VMerge::Continue {
                if let Some(r0) = owner[c]
                    && let Some(o) = t.cell_mut(r0, c)
                {
                    o.row_span = (r - r0 + 1) as u32;
                }
                c += span;
                continue;
            }
            owner[c] = (cell.props.vmerge == VMerge::Restart).then_some(r);
            let first_col = look.first_column && c == 0;
            let last_col = look.last_column && c + span == ncols;
            // Bagian bersyarat gaya tabel yang berlaku untuk sel ini, urutan prioritas Word
            // (ECMA-376 §17.7.6): seluruh tabel < kolom berselang < baris berselang < kolom
            // pertama/terakhir < baris judul/total < sel sudut.
            use craft_wordmodel::styles::TablePart as P;
            let body_col = c.saturating_sub(if look.first_column { 1 } else { 0 });
            let band_col = (look.banded_columns && col_band > 0 && !first_col && !last_col).then(|| (body_col / col_band as usize) % 2 == 0);
            let applies = |p: P| match p {
                P::WholeTable => true,
                P::Band1Vert => band_col == Some(true),
                P::Band2Vert => band_col == Some(false),
                P::Band1Horz => band_row == Some(true),
                P::Band2Horz => band_row == Some(false),
                P::FirstCol => first_col,
                P::LastCol => last_col,
                P::FirstRow => is_header,
                P::LastRow => is_total,
                P::NwCell => is_header && first_col,
                P::NeCell => is_header && last_col,
                P::SwCell => is_total && first_col,
                P::SeCell => is_total && last_col,
            };
            let mut part = craft_wordmodel::styles::PartFormat::default();
            // Garis bagian bersyarat: sisi luar bagian = top/left/bottom/right, di dalamnya
            // = insideH/insideV. Bagian berprioritas lebih tinggi menimpa per sisi.
            let mut region = craft_wordmodel::props::Borders::default();
            for p in P::ALL {
                if !applies(p) {
                    continue;
                }
                let f = parts.part(p);
                if p != P::WholeTable && let Some(b) = f.borders {
                    // Batas bagian: baris (judul/total/berselang) membentang semua kolom; kolom
                    // membentang semua baris; sel sudut hanya dirinya.
                    let row_part = matches!(p, P::FirstRow | P::LastRow | P::Band1Horz | P::Band2Horz);
                    let col_part = matches!(p, P::FirstCol | P::LastCol | P::Band1Vert | P::Band2Vert);
                    let (top_out, bottom_out) = if col_part { (r == 0, r + 1 == table.rows.len()) } else { (true, true) };
                    let (left_out, right_out) = if row_part { (c == 0, c + span == ncols) } else { (true, true) };
                    let pick = |outer: bool, edge: Option<craft_wordmodel::props::Border>, inner: Option<craft_wordmodel::props::Border>| if outer { edge } else { inner };
                    region.top = pick(top_out, b.top, b.between).or(region.top);
                    region.bottom = pick(bottom_out, b.bottom, b.between).or(region.bottom);
                    region.left = pick(left_out, b.left, b.inside_v).or(region.left);
                    region.right = pick(right_out, b.right, b.inside_v).or(region.right);
                }
                let mut f = f;
                f.borders = None;
                part.overlay(&f);
            }
            let mut chr = style_chr.clone();
            chr.overlay(&part.chr);
            let mut para = style_para.clone();
            if part.align.is_some() {
                para.align = part.align;
            }
            ctx.cell_format = Some((para, chr));
            let mut story = Story::new(StoryId(0));
            let outer_last = ctx.last_para.take();
            ctx.first_line = None;
            append_blocks(ctx, &cell.blocks, &mut story);
            let first_line = ctx.first_line.take();
            ctx.last_para = outer_last;
            ctx.cell_format = None;
            let fill = cell.props.shading.or(part.fill).or(table.props.shading);
            // Garis: sel > bagian bersyarat > tabel (tepi luar) / garis dalam.
            let edge = |own: Option<craft_wordmodel::props::Border>, region: Option<craft_wordmodel::props::Border>, outer: bool, outer_b: Option<craft_wordmodel::props::Border>, inner_b: Option<craft_wordmodel::props::Border>| {
                own.or(region).or(if outer { outer_b } else { inner_b })
            };
            let cb = cell.props.borders.unwrap_or_default();
            let rb = region;
            let tbb = tb.unwrap_or_default();
            let last_row = r + 1 == table.rows.len();
            let top = edge(cb.top, rb.top, r == 0, tbb.top, tbb.between);
            let bottom = edge(cb.bottom, rb.bottom, last_row, tbb.bottom, tbb.between);
            let left = edge(cb.left, rb.left, c == 0, tbb.left, tbb.inside_v);
            let right = edge(cb.right, rb.right, c + span == ncols, tbb.right, tbb.inside_v);
            let strokes = [word_stroke(top.as_ref(), &mut ctx.swatches), word_stroke(left.as_ref(), &mut ctx.swatches), word_stroke(bottom.as_ref(), &mut ctx.swatches), word_stroke(right.as_ref(), &mut ctx.swatches)];
            let fill = fill.map(|f| ctx.swatches.name(f));
            let valign = cell.props.valign.or(part.v_align).or_else(|| table.props.style.as_ref().and_then(|id| ctx.style_valign.get(id).copied()));
            let m = cell.props.margins.unwrap_or(margins);
            let Some(dst) = t.cell_mut(r, c) else { break };
            dst.text = story;
            dst.col_span = span as u32;
            dst.row_span = 1;
            dst.insets = [f64::from(m[0]), f64::from(m[1]), f64::from(m[2]), f64::from(m[3])];
            // Word: tinggi baris penuh (ruang tambahan di atas teks), baseline pertama = leading
            // dikurangi descent font, bukan ascent tipografis.
            if let Some((l, size, font)) = first_line {
                dst.first_baseline = tataletak_doc::FirstBaseline::Fixed;
                dst.first_baseline_min = (l - word_descent(&font) * size).max(size * 0.5);
            }
            dst.vj = match valign {
                Some(VAlign::Center) => tataletak_doc::VerticalJustification::Center,
                Some(VAlign::Bottom) => tataletak_doc::VerticalJustification::Bottom,
                _ => tataletak_doc::VerticalJustification::Top,
            };
            if let Some(f) = fill {
                dst.fill = f;
                dst.fill_tint = 1.0;
            }
            dst.strokes = strokes;
            dst.border_overrides = [true; 4];
            dst.stroke_defined = [true; 4];
            for k in c + 1..c + span {
                owner[k] = None;
            }
            c += span;
        }
    }
    ctx.cell_format = saved;
    resolve_shared_edges(&mut t);
    t
}

/// Garis bersama dua sel yang bersebelahan: seperti Word (ECMA-376 §17.4.66), garis yang
/// tampil/lebih tebal menang dan dipakai kedua sel, sehingga urutan gambar tidak berpengaruh.
fn resolve_shared_edges(t: &mut Table) {
    let (nr, nc) = (t.nrows(), t.ncols());
    let owners = t.owners();
    let stronger = |a: &tataletak_doc::CellStroke, b: &tataletak_doc::CellStroke| if b.weight > a.weight { b.clone() } else { a.clone() };
    for r in 0..nr {
        for c in 0..nc {
            let me = owners[r * nc + c];
            // Tetangga kanan (sisi kanan [3] ↔ kiri [1]) dan bawah (bawah [2] ↔ atas [0]).
            for (dr, dc, mine, theirs) in [(0usize, 1usize, 3usize, 1usize), (1, 0, 2, 0)] {
                let (rr, cc) = (r + dr, c + dc);
                if rr >= nr || cc >= nc {
                    continue;
                }
                let other = owners[rr * nc + cc];
                if other == me {
                    continue;
                }
                let (Some(a), Some(b)) = (t.cell(me.0, me.1), t.cell(other.0, other.1)) else { continue };
                let (sa, sb) = (&a.strokes[mine], &b.strokes[theirs]);
                if sa.weight == sb.weight && sa.color == sb.color {
                    continue;
                }
                let win = stronger(sa, sb);
                if let Some(a) = t.cell_mut(me.0, me.1) {
                    a.strokes[mine] = win.clone();
                }
                if let Some(b) = t.cell_mut(other.0, other.1) {
                    b.strokes[theirs] = win;
                }
            }
        }
    }
}

/// Grafik/diagram Word (item gambar hasil tata letak pembaca DOCX) menjadi SVG: bentuk, jalur,
/// teks (termasuk teks sumbu yang diputar), dan gambar tidak disertakan.
fn graphic_svg(g: &craft_wordmodel::graphic::Graphic, w: f32, h: f32) -> Vec<u8> {
    use craft_wordmodel::graphic::{GraphicItem, PathSeg, TextAlign};
    use craft_wordmodel::para::ShapeKind;
    use std::fmt::Write;
    let rgb = |c: &craft_wordmodel::props::Rgb| format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2);
    let paint = |fill: &Option<craft_wordmodel::props::Rgb>, stroke: &Option<craft_wordmodel::props::Rgb>, sw: f32| {
        format!(
            "fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"",
            fill.as_ref().map(rgb).unwrap_or_else(|| "none".into()),
            stroke.as_ref().map(rgb).unwrap_or_else(|| "none".into()),
            if stroke.is_some() { sw.max(0.25) } else { 0.0 }
        )
    };
    let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let (gw, gh) = (if g.w > 0.0 { g.w } else { w }, if g.h > 0.0 { g.h } else { h });
    let mut out = String::new();
    let _ = write!(out, r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}pt" height="{h}pt" viewBox="0 0 {gw} {gh}">"#);
    for it in &g.items {
        match it {
            GraphicItem::Shape { rect, kind, fill, stroke, stroke_width, alpha } => {
                let [x, y, rw, rh] = *rect;
                let op = if *alpha < 0.999 { format!(" opacity=\"{alpha}\"") } else { String::new() };
                let p = paint(fill, stroke, *stroke_width);
                match kind {
                    ShapeKind::Ellipse => {
                        let _ = write!(out, r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" {p}{op}/>"#, x + rw / 2.0, y + rh / 2.0, rw / 2.0, rh / 2.0);
                    }
                    ShapeKind::Line => {
                        let _ = write!(out, r#"<line x1="{x}" y1="{y}" x2="{}" y2="{}" {p}{op}/>"#, x + rw, y + rh);
                    }
                    _ => {
                        let _ = write!(out, r#"<rect x="{x}" y="{y}" width="{rw}" height="{rh}" {p}{op}/>"#);
                    }
                }
            }
            GraphicItem::Path { segs, fill, stroke, stroke_width } => {
                let mut d = String::new();
                for sg in segs {
                    let _ = match sg {
                        PathSeg::Move(x, y) => write!(d, "M{x} {y} "),
                        PathSeg::Line(x, y) => write!(d, "L{x} {y} "),
                        PathSeg::Cubic(a, b, c, e, f, g2) => write!(d, "C{a} {b} {c} {e} {f} {g2} "),
                        PathSeg::Close => write!(d, "Z "),
                    };
                }
                let _ = write!(out, r#"<path d="{}" {} stroke-linejoin="round"/>"#, d.trim(), paint(fill, stroke, *stroke_width));
            }
            GraphicItem::Text { rect, text, size, color, bold, align, font, angle } => {
                let [x, y, rw, rh] = *rect;
                let (ax, anchor) = match align {
                    TextAlign::Left => (x, "start"),
                    TextAlign::Center => (x + rw / 2.0, "middle"),
                    TextAlign::Right => (x + rw, "end"),
                };
                let cy = y + rh / 2.0 + size * 0.35;
                let rot = if angle.abs() > 0.01 { format!(r#" transform="rotate({angle} {} {})""#, x + rw / 2.0, y + rh / 2.0) } else { String::new() };
                let family = font.clone().unwrap_or_else(|| "Calibri".into());
                let _ = write!(
                    out,
                    r#"<text x="{ax}" y="{cy}" font-family="{}" font-size="{size}" fill="{}" text-anchor="{anchor}"{}{rot}>{}</text>"#,
                    esc(&family),
                    rgb(color),
                    if *bold { r#" font-weight="bold""# } else { "" },
                    esc(text)
                );
            }
            GraphicItem::Image { .. } => {}
        }
    }
    out.push_str("</svg>");
    out.into_bytes()
}

/// Satu potongan teks rumus: teks, posisi (biasa/super/sub), miring.
struct MathSeg {
    text: String,
    pos: tataletak_doc::Position,
    italic: bool,
}

/// Rumus Word (OMML) menjadi teks berformat: variabel miring, subskrip/superskrip sungguhan,
/// akar, sigma, garis atas, pecahan a/b. Tanpa penata rumus, ini mendekati tampilan Word.
fn math_segments(nodes: &[craft_wordmodel::math::MNode], pos: tataletak_doc::Position, out: &mut Vec<MathSeg>) {
    use craft_wordmodel::math::{MNode, MSty, ScriptKind};
    use tataletak_doc::Position as P;
    let push = |out: &mut Vec<MathSeg>, text: &str, italic: bool| {
        if text.is_empty() {
            return;
        }
        if let Some(last) = out.last_mut()
            && last.pos == pos
            && last.italic == italic
        {
            last.text.push_str(text);
            return;
        }
        out.push(MathSeg { text: text.to_string(), pos, italic });
    };
    // Pada skrip bertingkat, posisi tetap skrip pertama (tanpa superskrip di dalam superskrip).
    let inner = |p: P| if pos == P::Normal { p } else { pos };
    let simple = |a: &[MNode]| a.len() == 1 && matches!(&a[0], MNode::Run(r) if r.text.chars().count() <= 2);
    for n in nodes {
        match n {
            MNode::Run(r) => {
                // Huruf Latin pada rumus miring kecuali gaya Plain / teks biasa.
                let plain = r.nor || matches!(r.sty, Some(MSty::Plain) | Some(MSty::Bold));
                let mut buf = String::new();
                let mut buf_italic = false;
                for ch in r.text.chars() {
                    let it = !plain && ch.is_alphabetic();
                    if !buf.is_empty() && it != buf_italic {
                        push(out, &buf, buf_italic);
                        buf.clear();
                    }
                    buf_italic = it;
                    buf.push(ch);
                }
                push(out, &buf, buf_italic);
            }
            MNode::Frac { num, den, .. } => {
                let wrap = |out: &mut Vec<MathSeg>, a: &[MNode]| {
                    if simple(a) {
                        math_segments(a, pos, out);
                    } else {
                        push(out, "(", false);
                        math_segments(a, pos, out);
                        push(out, ")", false);
                    }
                };
                wrap(out, num);
                push(out, "/", false);
                wrap(out, den);
            }
            MNode::Script { kind, base, sub, sup } => {
                if *kind == ScriptKind::Pre {
                    math_segments(sub, inner(P::Subscript), out);
                    math_segments(sup, inner(P::Superscript), out);
                    math_segments(base, pos, out);
                } else {
                    math_segments(base, pos, out);
                    math_segments(sub, inner(P::Subscript), out);
                    math_segments(sup, inner(P::Superscript), out);
                }
            }
            MNode::Rad { deg, deg_hide, e } => {
                if !deg_hide {
                    math_segments(deg, inner(P::Superscript), out);
                }
                push(out, "√", false);
                if simple(e) {
                    math_segments(e, pos, out);
                } else {
                    push(out, "(", false);
                    math_segments(e, pos, out);
                    push(out, ")", false);
                }
            }
            MNode::Nary { chr, sub_hide, sup_hide, sub, sup, e, .. } => {
                push(out, &chr.to_string(), false);
                if !sub_hide {
                    math_segments(sub, inner(P::Subscript), out);
                }
                if !sup_hide {
                    math_segments(sup, inner(P::Superscript), out);
                }
                push(out, " ", false);
                math_segments(e, pos, out);
            }
            MNode::Delim { beg, end, sep, elems, .. } => {
                push(out, &beg.unwrap_or('(').to_string(), false);
                for (i, a) in elems.iter().enumerate() {
                    if i > 0 {
                        push(out, &sep.unwrap_or('|').to_string(), false);
                    }
                    math_segments(a, pos, out);
                }
                push(out, &end.unwrap_or(')').to_string(), false);
            }
            MNode::Func { name, e } => {
                math_segments(name, pos, out);
                for s in out.iter_mut().rev().take(1) {
                    s.italic = false;
                }
                push(out, " ", false);
                math_segments(e, pos, out);
            }
            MNode::Lim { upper, e, lim } => {
                math_segments(e, pos, out);
                math_segments(lim, inner(if *upper { P::Superscript } else { P::Subscript }), out);
            }
            MNode::Acc { chr, e } => {
                let start = out.len();
                math_segments(e, pos, out);
                let at = start.max(out.len().saturating_sub(1));
                if let Some(s) = out.get_mut(at) {
                    s.text.push(*chr);
                }
            }
            MNode::Bar { top, e } => {
                // Garis atas/bawah: tanda kombinasi pada setiap huruf.
                let mark = if *top { '\u{0305}' } else { '\u{0332}' };
                let start = out.len();
                math_segments(e, pos, out);
                for s in out.iter_mut().skip(start) {
                    s.text = s.text.chars().flat_map(|c| [c, mark]).collect();
                }
            }
            MNode::BorderBox { e, .. } | MNode::Boxed { e } | MNode::GroupChr { e, .. } | MNode::Phant { e, .. } => math_segments(e, pos, out),
            MNode::EqArr { rows } => {
                for (i, r) in rows.iter().enumerate() {
                    if i > 0 {
                        push(out, "; ", false);
                    }
                    math_segments(r, pos, out);
                }
            }
            MNode::Matrix { rows, .. } => {
                push(out, "[", false);
                for (i, r) in rows.iter().enumerate() {
                    if i > 0 {
                        push(out, "; ", false);
                    }
                    for (j, c) in r.iter().enumerate() {
                        if j > 0 {
                            push(out, " ", false);
                        }
                        math_segments(c, pos, out);
                    }
                }
                push(out, "]", false);
            }
        }
    }
}

fn append_blocks(ctx: &mut ImportContext<'_>, blocks: &[std::sync::Arc<Block>], st: &mut Story) {
    let mut first = st.is_empty();
    for block in blocks {
        match block.as_ref() {
            Block::Para(p) => {
                // Setiap paragraf Word dimulai dengan pemisahnya sendiri, juga paragraf kosong
                // (baris kosong Word); hanya paragraf pertama dan sesudah tabel yang tidak.
                if !first {
                    let mut mark = ctx.last_mark.take().unwrap_or_default();
                    // Paragraf berisi teks: ukuran tanda paragrafnya tidak menambah tinggi baris
                    // terakhir (Word); leading pemisah mengikuti teks terakhir paragraf itu.
                    if let Some(last) = st.text.chars().next_back().filter(|c| *c != '\n') {
                        let at = st.len() - last.len_utf8();
                        if let Some(l) = st.char_format_of(at).over.leading.clone() {
                            mark.over.leading = Some(l);
                        }
                    }
                    st.insert_with(st.len(), "\n", mark);
                }
                first = false;
                append_paragraph(ctx, p, st);
                // A section break: the next section's start applies to the next paragraph.
                if p.section.is_some() {
                    use craft_wordmodel::section::SectionStart;
                    ctx.section = ctx.section.saturating_add(1);
                    ctx.pending_section = Some(ctx.section);
                    if let Some((Some(n), style)) = ctx.section_numbers.get(ctx.section) {
                        ctx.pending_restart = Some((*n, style));
                    }
                    ctx.pending_start = match ctx.section_starts.get(ctx.section) {
                        Some(SectionStart::NextPage) => Some(tataletak_doc::StartParagraph::NextPage),
                        Some(SectionStart::OddPage) => Some(tataletak_doc::StartParagraph::NextOddPage),
                        Some(SectionStart::EvenPage) => Some(tataletak_doc::StartParagraph::NextEvenPage),
                        Some(SectionStart::NextColumn) => Some(tataletak_doc::StartParagraph::NextColumn),
                        _ => None,
                    };
                }
            }
            Block::Table(table) => {
                if !table.rows.is_empty() {
                    let id = st.tables.keys().next_back().copied().unwrap_or(0).saturating_add(1);
                    let t = word_table(ctx, table, id);
                    let total = t.width();
                    let at = st.len();
                    st.insert_table(at, t);
                    // Inden dan perataan tabel Word pada paragraf penambatnya: inden negatif
                    // (dan inden kanan negatif untuk tabel lebar) membuat tabel melewati margin.
                    let (_, _, parts) = table_style(ctx.doc, table.props.style.as_deref());
                    let indent = f64::from(table.props.indent.or(parts.indent).unwrap_or(0.0));
                    let right = (ctx.table_width - indent - total).min(0.0);
                    let align = match table.props.align {
                        Some(WordAlign::Center) => Some(tataletak_doc::Align::Center),
                        Some(WordAlign::Right) => Some(tataletak_doc::Align::Right),
                        _ => None,
                    };
                    let _ = at;
                    if let Some(pf) = st.paras.iter_mut().rev().find(|pf| pf.table == Some(id)) {
                        // Paragraf penambat tabel tidak mewarisi inden gaya/daftar.
                        pf.style = BASIC_PARAGRAPH.into();
                        // Penambat menyalin format paragraf sebelumnya (mis. "mulai di halaman
                        // baru" milik judul tabel): awal paragrafnya ditetapkan sendiri.
                        pf.para.start_paragraph = Some(ctx.pending_start.take().unwrap_or(tataletak_doc::StartParagraph::Anywhere));
                        pf.para.left_indent = Some(indent);
                        pf.para.right_indent = Some(right);
                        pf.para.first_line_indent = Some(0.0);
                        if align.is_some() {
                            pf.para.align = align;
                        }
                    }
                    first = st.text.ends_with('\n');
                }
            }
        }
    }
}

pub fn import(bytes: &[u8]) -> Result<Imported, ImportError> {
    import_with(bytes, false).map(|(imported, _, _)| imported)
}

/// Like [`import`]; with `image_tokens`, pictures are kept as tokens plus their bytes. Also
/// returns the page setup of the document's first section.
pub fn import_with(bytes: &[u8], image_tokens: bool) -> Result<(Imported, Vec<crate::WordImage>, Option<crate::WordPage>), ImportError> {
    let doc = craft_docx::read(bytes).map_err(|e| ImportError::Corrupt(e.to_string()))?;
    let page = doc.sections().first().map(|(_, s)| crate::WordPage {
        width: f64::from(s.page_w),
        height: f64::from(s.page_h),
        top: f64::from(s.margin_top),
        bottom: f64::from(s.margin_bottom),
        left: f64::from(s.margin_left),
        right: f64::from(s.margin_right),
        restarts: Vec::new(),
        sections: Vec::new(),
    });
    let hyphenate = doc.settings.auto_hyphenation;
    let mut swatches = Swatches::default();
    let (mut para_styles, mut char_styles, names) = style_records(&doc.styles, &mut swatches, hyphenate);
    let builtin_styles = craft_wordmodel::styles::StyleSheet::builtin();
    let is_default_stylesheet = doc.styles.as_ref() == &builtin_styles;
    let is_explicit = |s: &craft_wordmodel::styles::Style| {
        if is_default_stylesheet {
            return false;
        }
        if s.id == "Normal" && builtin_styles.get("Normal") == Some(s) {
            return doc.styles.styles.first().is_some_and(|first| first.id == "Normal");
        }
        builtin_styles.get(&s.id).is_none_or(|b| b != s)
    };
    let default_para = doc
        .styles
        .styles
        .iter()
        .filter(|s| is_explicit(s))
        .find(|s| s.kind == StyleKind::Paragraph && s.default)
        .or_else(|| doc.styles.styles.iter().filter(|s| is_explicit(s)).find(|s| s.kind == StyleKind::Paragraph && s.id == "Normal"))
        .and_then(|s| names.get(&s.id))
        .cloned()
        .unwrap_or_else(|| BASIC_PARAGRAPH.into());
    let mut story = Story::new(StoryId(0));
    let mut ctx = ImportContext {
        doc: &doc,
        style_valign: table_style_valign(bytes),
        names: &names,
        default_para,
        warned_objects: false,
        notes_done: HashSet::new(),
        note_bytes: 0,
        warnings: Vec::new(),
        numbering: NumberingState::default(),
        image_tokens,
        images: Vec::new(),
        section_starts: doc.sections().iter().map(|(_, s)| s.start).collect(),
        section: 0,
        pending_start: None,
        section_numbers: doc
            .sections()
            .iter()
            .map(|(_, s)| {
                use craft_wordmodel::section::NumFormat as F;
                let style = match s.page_num_format {
                    F::UpperRoman => "upperRoman",
                    F::LowerRoman => "lowerRoman",
                    F::UpperLetter => "upperLetters",
                    F::LowerLetter => "lowerLetters",
                    _ => "arabic",
                };
                (s.page_num_start, style)
            })
            .collect(),
        pending_restart: None,
        restarts: Vec::new(),
        pending_section: None,
        section_paras: vec![(0, 0)],
        table_width: page
            .as_ref()
            .map(|p| p.width - p.left - p.right)
            .filter(|w| w.is_finite() && *w > 72.0)
            .unwrap_or(300.0),
        page_width: page.as_ref().map(|p| p.width).filter(|w| w.is_finite() && *w > 72.0).unwrap_or(595.0),
        swatches,
        hyphenate,
        cell_format: None,
        last_para: None,
        first_line: None,
        skip_field_result: false,
        last_mark: None,
    };
    append_blocks(&mut ctx, &doc.body, &mut story);
    story.end_paragraphs_at_breaks();
    if ctx.warned_objects {
        add_warning(&mut ctx.warnings, "Images, drawings and endnotes in the Word file were not imported (place them separately).".into());
    }
    let used_p: HashSet<String> = story.paras.iter().map(|p| p.style.clone()).collect();
    let used_c: HashSet<String> = story.runs().map(|(_, f)| f.style.clone()).collect();
    let keep = |list: &mut Vec<ImportedStyle>, used: &HashSet<String>| {
        let mut want = used.clone();
        let mut todo: Vec<String> = used.iter().cloned().collect();
        while let Some(name) = todo.pop() {
            for base in list.iter().filter(|s| s.name == name).filter_map(|s| s.based_on.as_ref()) {
                if want.insert(base.clone()) {
                    todo.push(base.clone());
                }
            }
        }
        list.retain(|s| want.contains(&s.name));
    };
    keep(&mut para_styles, &used_p);
    keep(&mut char_styles, &used_c);
    let mut page = page;
    if let Some(pg) = page.as_mut() {
        pg.restarts = ctx.restarts;
        pg.sections = ctx.section_paras;
    }
    Ok((Imported { story, para_styles, char_styles, warnings: ctx.warnings, swatches: ctx.swatches.0 }, ctx.images, page))
}

fn add_warning(warnings: &mut Vec<String>, message: String) {
    if warnings.contains(&message) || warnings.len() > MAX_WARNINGS {
        return;
    }
    if warnings.len() == MAX_WARNINGS {
        warnings.push(format!("The Word file has more than {MAX_WARNINGS} kinds of problem: the rest are not listed."));
    } else {
        warnings.push(message);
    }
}

#[cfg(test)]
mod tests;
