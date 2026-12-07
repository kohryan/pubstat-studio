//! Text import (File › Place of text files): plain text, Word documents (`.docx`) and RTF become
//! a frameless [`Story`] with paragraph and character styles, local bold/italic/underline/size,
//! footnotes, tables and bullets/numbering (Word), ready to flow into text frames.
//!
//! Word styles are imported by name (their font, size, bold/italic and space before/after become
//! the style definition, like InDesign's "Use Word styles" import option). RTF keeps bold,
//! italic, underline, size and paragraph breaks.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod docx;
pub use docx::set_line_height_provider;
mod math_svg;
pub mod export;
mod rtf;
pub mod tagged;
mod xlsx;

/// Data-merge row cap (header not included). More than this is an error.
pub const DATA_MERGE_MAX_ROWS: usize = 100_000;
/// Data-merge column cap. More than this is an error.
pub const DATA_MERGE_MAX_COLS: usize = 200;

/// Worksheet rows for data merge. Empty cells inside the header width are kept.
/// `sheet` names a worksheet; `None` is the first sheet in workbook order.
/// Place keeps [`xlsx::import`], which drops empty cells.
pub fn xlsx_records(bytes: &[u8], sheet: Option<&str>) -> Result<Vec<Vec<String>>, ImportError> {
    xlsx::records(bytes, sheet)
}

use tataletak_doc::{CharAttrs, ParaAttrs, Story};

/// A paragraph or character style found in the source.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportedStyle {
    pub name: String,
    pub based_on: Option<String>,
    pub para: ParaAttrs,
    pub chars: CharAttrs,
}

/// The imported text.
#[derive(Clone, Debug)]
pub struct Imported {
    pub story: Story,
    pub para_styles: Vec<ImportedStyle>,
    pub char_styles: Vec<ImportedStyle>,
    /// Anything the import couldn't keep (images, fields, …).
    pub warnings: Vec<String>,
    /// RGB colours the text uses (swatch name, colour), added to the document as swatches.
    pub swatches: Vec<(String, [u8; 3])>,
}

#[derive(Debug, PartialEq)]
pub enum ImportError {
    Unsupported(String),
    Corrupt(String),
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportError::Unsupported(s) => write!(f, "unsupported text file: {s}"),
            ImportError::Corrupt(s) => write!(f, "can't read the file: {s}"),
        }
    }
}

/// A picture kept from a Word file (see [`import_word`]).
#[derive(Clone, Debug)]
pub struct WordImage {
    /// The media part's name (e.g. `word/media/image3.png`).
    pub name: String,
    pub bytes: std::sync::Arc<Vec<u8>>,
    /// Display size in the Word document, points.
    pub width: f64,
    pub height: f64,
    /// Where a floating picture sits; `None` for a picture in line with the text.
    pub float: Option<WordFloat>,
    /// A Word shape or text box instead of a picture (`bytes` is empty).
    pub shape: Option<WordShape>,
    /// Picture crop (left, top, right, bottom) as fractions of the picture (Word's Crop).
    pub crop: [f64; 4],
    /// Rumus sebaris: kedalaman di bawah garis dasar (pt); objeknya ditambatkan sebaris
    /// sehingga garis dasar rumus segaris dengan teks.
    pub baseline: Option<f64>,
    /// Rumus: jarak garis dasar dari baris sebelumnya dan tambahan ruang di bawah baris rumus
    /// (pt), meniru tinggi baris Word (spasi baris dikalikan pada tinggi rumus).
    pub math_line: [f64; 2],
    /// Rotation (degrees clockwise) and mirroring (Word's Rotate / Flip).
    pub rotation: f64,
    pub flip_h: bool,
    pub flip_v: bool,
}

/// A Word shape (rectangle, ellipse …) or text box.
#[derive(Clone, Debug, PartialEq)]
pub struct WordShape {
    pub ellipse: bool,
    /// Shape-local editable geometry; absent for native rectangles and ellipses.
    pub path: Option<tataletak_doc::geom::PathData>,
    /// Persegi bersudut bulat (roundRect): jari-jari sebagai bagian sisi terpendek (bawaan
    /// Word 1/6); 0 = sudut siku.
    pub corner: f64,
    /// Margin dalam kotak teks (kiri, atas, kanan, bawah), pt; bawaan Word 7,2/3,6 pt.
    pub inset: [f64; 4],
    /// Perataan vertikal teks di kotak: "top", "center", "bottom".
    pub v_anchor: &'static str,
    /// Kotak membesar mengikuti teksnya (Resize shape to fit text).
    pub auto_fit: bool,
    pub fill: Option<[u8; 3]>,
    /// Gradient stops and angle (degrees counterclockwise in the layout model).
    pub gradient: Option<(tataletak_doc::color::Gradient, f64)>,
    /// 0..1.
    pub fill_opacity: f32,
    pub stroke: Option<[u8; 3]>,
    pub stroke_width: f64,
    /// The text box's content as a small .docx (same styles and media), placed into the frame.
    pub text_docx: Option<Vec<u8>>,
}

/// A floating Word picture's position (Layout Options › Position).
#[derive(Clone, Debug, PartialEq)]
pub struct WordFloat {
    /// `behind`, `front`, `square`, `tight`, `through` or `topBottom`.
    pub wrap: &'static str,
    /// What `x` / `y` are measured from: `page`, `margin`, `column`, `paragraph`, `line` or
    /// `character`.
    pub h_rel: &'static str,
    pub v_rel: &'static str,
    /// Offsets, points.
    pub x: f64,
    pub y: f64,
    /// Alignment instead of an offset: `start`, `center`, `end`, `inside` or `outside`.
    pub h_align: Option<&'static str>,
    pub v_align: Option<&'static str>,
}

/// Page setup of a Word document's first section, points.
#[derive(Clone, Debug, PartialEq)]
pub struct WordPage {
    pub width: f64,
    pub height: f64,
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64,
    /// Later Word sections that restart page numbering: (paragraph index in the story where the
    /// section starts, start number, number style name as `layout.section` takes it).
    pub restarts: Vec<(usize, u32, &'static str)>,
    /// Where each Word section starts: (paragraph index in the story, section index in
    /// document order). The first section starts at paragraph 0.
    pub sections: Vec<(usize, usize)>,
}

/// The text that stands for picture `n` when a Word file is imported with image tokens.
pub fn image_token(n: usize) -> String {
    format!("\u{27E6}GAMBAR {n}\u{27E7}")
}

/// Import a `.docx`; with `image_tokens`, each picture becomes [`image_token`] in the text and
/// its bytes are returned in text order, so a caller can place them as anchored graphics.
pub fn import_word(bytes: &[u8], image_tokens: bool) -> Result<(Imported, Vec<WordImage>, Option<WordPage>), ImportError> {
    docx::import_with(bytes, image_tokens)
}

/// Text files this crate reads, by extension.
pub fn is_text_file(name: &str) -> bool {
    matches!(
        craft_file_formats::detect(name, &[]),
        Some(
            craft_file_formats::Format::PlainText
                | craft_file_formats::Format::Docx
                | craft_file_formats::Format::Rtf
                | craft_file_formats::Format::Xlsx
        )
    )
}

/// Import `bytes` (format from the file name, else sniffed).
pub fn import(name: &str, bytes: &[u8]) -> Result<Imported, ImportError> {
    match craft_file_formats::detect(name, bytes) {
        Some(craft_file_formats::Format::Xlsx) => return xlsx::import(bytes),
        Some(craft_file_formats::Format::Docx) => return docx::import(bytes),
        Some(craft_file_formats::Format::Rtf) => return rtf::import(bytes),
        Some(craft_file_formats::Format::TaggedText) => return tagged::import(bytes),
        Some(craft_file_formats::Format::LegacyDoc) => {
            return Err(ImportError::Unsupported("legacy Word .doc (save it as .docx)".into()));
        }
        _ => {}
    }
    Ok(plain(&tagged::decode(bytes)))
}

/// Plain text: line breaks become paragraphs (CRLF / CR normalised). The private-use characters
/// (U+E000–U+E1FF) that stories use as markers are dropped, since a stray one would be read as a
/// marker without its payload.
pub fn plain(text: &str) -> Imported {
    let t = text.trim_start_matches('\u{FEFF}').replace("\r\n", "\n").replace('\r', "\n");
    let t: String = t.chars().filter(|c| !('\u{E000}'..='\u{E1FF}').contains(c)).collect();
    let story = Story::with_text(tataletak_doc::StoryId(0), &t, Default::default());
    Imported { story, para_styles: vec![], char_styles: vec![], warnings: vec![], swatches: vec![] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_paragraphs() {
        let i = import("a.txt", b"\xEF\xBB\xBFOne\r\nTwo\rThree").unwrap();
        assert_eq!(i.story.text, "One\nTwo\nThree");
        assert_eq!(i.story.paras.len(), 3);
        assert!(is_text_file("Report.DOCX") && !is_text_file("a.png"));
        assert!(matches!(import("x.doc", b"\xD0\xCF"), Err(ImportError::Unsupported(_))));
    }

    #[test]
    fn plain_text_drops_story_markers() {
        let i = import("a.txt", "a\u{E009}b\u{E000}c\u{E002}d".as_bytes()).unwrap();
        assert_eq!(i.story.text, "abcd");
    }

    #[test]
    fn plain_text_utf16() {
        let mut le = vec![0xFF, 0xFE];
        le.extend("Hi there".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(import("a.txt", &le).unwrap().story.text, "Hi there");
        let mut be = vec![0xFE, 0xFF];
        be.extend("Hi there".encode_utf16().flat_map(u16::to_be_bytes));
        assert_eq!(import("a.txt", &be).unwrap().story.text, "Hi there");
    }
}
