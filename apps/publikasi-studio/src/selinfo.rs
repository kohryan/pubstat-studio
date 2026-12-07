//! Format teks pada pilihan/kursor, dibaca dari model dokumen (gaya paragraf ← gaya karakter ←
//! format lokal), agar bilah kontrol dan panel menampilkan nilai yang sebenarnya.

use tataletak_doc::{Align, Capitalization, Kerning, Leading, Position};

use crate::app::Studio;

#[derive(Clone, Debug)]
pub struct TextState {
    pub font: String,
    pub style: String,
    pub size: f64,
    /// `None` = spasi baris otomatis.
    pub leading: Option<f64>,
    pub tracking: f64,
    pub kerning: Kerning,
    /// Skala horizontal / vertikal, 1,0 = 100%.
    pub h_scale: f64,
    pub v_scale: f64,
    pub baseline_shift: f64,
    pub skew: f64,
    pub language: String,
    pub underline: bool,
    pub strike: bool,
    pub caps: Capitalization,
    pub position: Position,
    pub para_style: String,
    pub char_style: String,
    pub align: Align,
    pub left_indent: f64,
    pub right_indent: f64,
    pub first_indent: f64,
    pub space_before: f64,
    pub space_after: f64,
    pub hyphenate: bool,
    pub drop_cap_lines: u32,
}

pub fn text_state(app: &Studio) -> Option<TextState> {
    let st = app.session.active()?;
    let ts = st.selection.text?;
    let doc = &st.doc;
    let story = doc.stories.get(&ts.story)?;
    let pos = ts.range().start.min(story.text.len());
    let pi = story.para_at(pos);
    let pf = story.paras.get(pi).cloned().unwrap_or_default();
    let (pp, cp) = doc.styles.resolve_para(&pf);
    let cf = story.char_format_at(pos);
    let ch = doc.styles.resolve_char(&cp, cf);
    Some(TextState {
        font: ch.font_family.clone(),
        style: ch.font_style.clone(),
        size: ch.size,
        leading: match ch.leading {
            Leading::Auto => None,
            Leading::Points(v) => Some(v),
        },
        tracking: ch.tracking,
        kerning: ch.kerning,
        h_scale: ch.h_scale,
        v_scale: ch.v_scale,
        baseline_shift: ch.baseline_shift,
        skew: ch.skew,
        language: ch.language.clone(),
        underline: ch.underline,
        strike: ch.strikethrough,
        caps: ch.capitalization,
        position: ch.position,
        para_style: pf.style.clone(),
        char_style: cf.style.clone(),
        align: pp.align,
        left_indent: pp.left_indent,
        right_indent: pp.right_indent,
        first_indent: pp.first_line_indent,
        space_before: pp.space_before,
        space_after: pp.space_after,
        hyphenate: pp.hyphenate,
        drop_cap_lines: pp.drop_cap_lines,
    })
}

/// Gaya huruf tebal/miring dari nama gaya (mis. "Bold Italic").
pub fn is_bold(style: &str) -> bool {
    let s = style.to_ascii_lowercase();
    s.contains("bold") || s.contains("black") || s.contains("heavy") || s.contains("semibold")
}

pub fn is_italic(style: &str) -> bool {
    let s = style.to_ascii_lowercase();
    s.contains("italic") || s.contains("oblique")
}

/// Gaya huruf setelah tebal/miring diubah.
pub fn with_flags(bold: bool, italic: bool) -> &'static str {
    match (bold, italic) {
        (true, true) => "Bold Italic",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (false, false) => "Regular",
    }
}
