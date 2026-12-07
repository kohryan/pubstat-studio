//! PDF yang bisa diedit: grafik tetap di halaman asli, teks yang dikenali menjadi paragraf.
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use craft_pdf::cos::{Dict, Document, ObjRef, Object, Stream, content};
use craft_pdf::interpret::font::{Glyph, OutlineGlyph};
use craft_pdf::interpret::{
    BlendMode, CacheKey, ClipPath, Context, Device, GlyphDrawMode, Image, InterpreterCache,
    InterpreterSettings, Paint, PathDrawMode, SoftMask, TransformExt,
};
use craft_pdf::syntax::object::{Dict as ReadDict, Name, Stream as ReadStream};
use serde_json::{Value, json};
use tataletak_doc::story::{PositionedGlyph, PositionedLine, PositionedText};
use tataletak_engine::Session;
use tataletak_fonts::{FaceRef, FontDb};
use tataletak_geom::kurbo::{Affine, BezPath, PathEl, Point, Rect as KRect, Shape};

const MARK: &str = "PusakaStudioTextImport";

#[derive(Clone, Copy, PartialEq)]
enum ParagraphTag {
    Structure(ObjRef),
    Inline(usize),
}

fn is_paragraph(tag: &[u8]) -> bool {
    matches!(
        tag,
        b"P" | b"H"
            | b"H1"
            | b"H2"
            | b"H3"
            | b"H4"
            | b"H5"
            | b"H6"
            | b"LBody"
            | b"TD"
            | b"TH"
            | b"Caption"
    )
}

pub struct Opened {
    pub pages: usize,
    pub paragraphs: usize,
    pub warnings: Vec<String>,
}

fn run(s: &mut Session, id: &str, p: Value) -> Result<Value, String> {
    s.execute(id, &p).map_err(|e| format!("{id}: {e}"))
}

#[derive(Clone)]
struct Letter {
    show: usize,
    paragraph: Option<ParagraphTag>,
    text: String,
    x: f64,
    y: f64,
    advance: f64,
    size: f64,
    scale: f64,
    font: u128,
    color: [u8; 3],
    decimal_candidate: bool,
}

struct Line {
    letters: Vec<Letter>,
    left: f64,
    right: f64,
    baseline: f64,
    size: f64,
    paragraph: Option<ParagraphTag>,
}

struct ImportedFont {
    face: FaceRef,
    glyph_chars: HashMap<u32, Vec<char>>,
    verify_outlines: bool,
    outline_chars: HashMap<u32, Vec<char>>,
    installed_chars: Option<Vec<(char, u32)>>,
}

#[derive(Debug, PartialEq)]
enum GlyphText {
    Verified(String),
    DecimalCandidate(char),
}

impl ImportedFont {
    fn resolve(glyph: &OutlineGlyph, pdf_name: Option<&str>) -> Option<Self> {
        let data = glyph.font_data();
        let names = [
            pdf_name,
            data.as_ref().and_then(|f| f.postscript_name.as_deref()),
        ];
        let face = names.into_iter().flatten().find_map(resolve_font)?;
        let mut glyph_chars: HashMap<u32, Vec<char>> = HashMap::new();
        let embedded = data.filter(|f| f.embedded);
        if let Some(data) = &embedded {
            for (ch, gid) in tataletak_fonts::character_map(data.data.as_ref().as_ref(), data.index)
            {
                if gid != 0
                    && !ch.is_control()
                    && !matches!(ch, '\u{E000}'..='\u{F8FF}' | '\u{FFFD}')
                {
                    glyph_chars.entry(gid).or_default().push(ch);
                }
            }
        }
        Some(Self {
            face,
            verify_outlines: embedded.is_some() && glyph_chars.is_empty(),
            glyph_chars,
            outline_chars: HashMap::new(),
            installed_chars: None,
        })
    }

    fn text(&self, gid: u32, pdf_text: Option<String>) -> Option<String> {
        let Some(chars) = self.glyph_chars.get(&gid) else {
            return pdf_text;
        };
        mapped_text(chars, pdf_text)
    }

    fn verified_text(
        &mut self,
        gid: u32,
        pdf_text: Option<String>,
        outline: impl FnOnce() -> BezPath,
        advance: f64,
    ) -> Option<GlyphText> {
        if !self.verify_outlines {
            return self.text(gid, pdf_text).map(GlyphText::Verified);
        }
        if gid == 0 {
            return None;
        }
        let chars = self.outline_chars.entry(gid).or_insert_with(|| {
            let source = outline();
            let scale = 1000.0 / self.face.upem;
            if source.elements().is_empty() {
                let space = self.face.glyph_for(' ');
                return if space != 0 && (self.face.advance(space) * scale - advance).abs() < 1.0 {
                    vec![' ']
                } else {
                    Vec::new()
                };
            }
            let db = FontDb::global();
            let candidates = self
                .installed_chars
                .get_or_insert_with(|| self.face.chars());
            candidates
                .iter()
                .filter_map(|&(ch, gid)| {
                    if gid == 0
                        || ch.is_control()
                        || ch.is_whitespace()
                        || matches!(ch, '\u{E000}'..='\u{F8FF}')
                    {
                        return None;
                    }
                    let candidate = db.outline(&self.face, gid);
                    same_outline(&source, &candidate, scale).then_some(ch)
                })
                .collect()
        });
        if chars.len() > 1 && chars.iter().any(char::is_ascii_digit) {
            return None;
        }
        if let Some(text) = mapped_text(chars, pdf_text) {
            return Some(GlyphText::Verified(text));
        }
        // Some fonts give the comma and a low quotation mark identical outlines.
        match (chars.contains(&','), chars.contains(&'.')) {
            (true, false) => Some(GlyphText::DecimalCandidate(',')),
            (false, true) => Some(GlyphText::DecimalCandidate('.')),
            _ => None,
        }
    }
}

fn mapped_text(chars: &[char], pdf_text: Option<String>) -> Option<String> {
    // Quartz can carry a stale ToUnicode table even though the embedded font draws the right glyph.
    if let Some(text) = pdf_text
        && chars.iter().any(|ch| {
            (text.starts_with(*ch) && ch.len_utf8() == text.len())
                || ligature(*ch) == Some(text.as_str())
        })
    {
        return Some(text);
    }
    match chars {
        [ch] => Some(decoded_char(*ch)),
        chars if !chars.is_empty() && chars.iter().all(|ch| ch.is_whitespace()) => Some(" ".into()),
        _ => None,
    }
}

/// The PDF outline is in a 1000-unit em with y up; installed faces use their own em with y down.
fn same_outline(source: &BezPath, installed: &BezPath, scale: f64) -> bool {
    let source = source.elements();
    let installed = installed.elements();
    if source.len() != installed.len() {
        return false;
    }
    let close =
        |a: Point, b: Point| (a.x - b.x * scale).abs() <= 0.12 && (a.y + b.y * scale).abs() <= 0.12;
    source
        .iter()
        .zip(installed)
        .all(|(&source, &installed)| match (source, installed) {
            (PathEl::MoveTo(a), PathEl::MoveTo(b)) | (PathEl::LineTo(a), PathEl::LineTo(b)) => {
                close(a, b)
            }
            (PathEl::QuadTo(a, b), PathEl::QuadTo(c, d)) => close(a, c) && close(b, d),
            (PathEl::CurveTo(a, b, c), PathEl::CurveTo(d, e, f)) => {
                close(a, d) && close(b, e) && close(c, f)
            }
            (PathEl::ClosePath, PathEl::ClosePath) => true,
            _ => false,
        })
}

fn decoded_char(ch: char) -> String {
    ligature(ch).map_or_else(|| ch.to_string(), str::to_string)
}

fn ligature(ch: char) -> Option<&'static str> {
    match ch {
        'ﬀ' => Some("ff"),
        'ﬁ' => Some("fi"),
        'ﬂ' => Some("fl"),
        'ﬃ' => Some("ffi"),
        'ﬄ' => Some("ffl"),
        _ => None,
    }
}

#[cfg(test)]
#[test]
fn pdf_uses_embedded_glyph_for_wrong_unicode_numbers() {
    let db = FontDb::global();
    let face = db.face(tataletak_fonts::DEFAULT_FAMILY, "Regular");
    let one = face.glyph_for('1');
    let six = face.glyph_for('6');
    let hyphen = face.glyph_for('-');
    assert!(one != 0 && six != 0 && hyphen != 0);
    let font = ImportedFont {
        face: FaceRef::of(&face),
        glyph_chars: HashMap::from([
            (one, vec!['1']),
            (six, vec!['6']),
            (hyphen, vec!['-', '\u{2010}']),
        ]),
        verify_outlines: false,
        outline_chars: HashMap::new(),
        installed_chars: None,
    };
    assert_eq!(font.text(one, Some("k".into())).as_deref(), Some("1"));
    assert_eq!(font.text(six, Some("0".into())).as_deref(), Some("6"));
    assert_eq!(font.text(six, None).as_deref(), Some("6"));
    assert_eq!(font.text(hyphen, Some("-".into())).as_deref(), Some("-"));
    assert!(font.text(hyphen, Some("ņ".into())).is_none());
}

#[cfg(test)]
#[test]
fn pdf_checks_outlines_when_a_compressed_font_loses_its_character_map() {
    let db = FontDb::global();
    let face = db.face(tataletak_fonts::DEFAULT_FAMILY, "Regular");
    let digit = face.glyph_for('7');
    let scale = 1000.0 / face.upem;
    let mut font = ImportedFont {
        face: FaceRef::of(&face),
        glyph_chars: HashMap::new(),
        verify_outlines: true,
        outline_chars: HashMap::new(),
        installed_chars: None,
    };
    // The subset may assign an ID different from the installed font's.
    let source = || Affine::scale_non_uniform(scale, -scale) * (*db.outline(&face, digit)).clone();
    assert_eq!(
        font.verified_text(9001, Some("g".into()), source, face.advance(digit) * scale),
        Some(GlyphText::Verified("7".into()))
    );
    assert!(
        font.verified_text(9002, Some("9".into()), BezPath::new, 625.0)
            .is_none()
    );
}

#[derive(Default)]
struct Collect {
    letters: Vec<Letter>,
    marks: Vec<(Option<usize>, Option<ParagraphTag>)>,
    tags: Vec<Option<ParagraphTag>>,
    next_paragraph: usize,
    /// A shared form's text operator can occur more than once. Keep every occurrence if one is unsafe to move.
    rejected: HashSet<usize>,
    fonts: HashMap<u128, Option<ImportedFont>>,
    font_names: HashMap<u128, String>,
    clipped: Vec<KRect>,
    complex_group: Vec<bool>,
    masked: bool,
    blend: BlendMode,
    covers: Vec<(usize, KRect)>,
    annotations: bool,
}

impl Collect {
    fn cover(&mut self, b: KRect) {
        if !self.letters.is_empty() && !self.masked && !self.complex_group.contains(&true) {
            let b = self.clipped.last().map_or(b, |clip| b.intersect(*clip));
            if b.width() > 4.0 && b.height() > 4.0 {
                self.covers.push((self.letters.len(), b));
            }
        }
    }
}

impl<'a> Device<'a> for Collect {
    fn set_soft_mask(&mut self, mask: Option<SoftMask<'a>>) {
        self.masked = mask.is_some();
    }
    fn set_blend_mode(&mut self, blend: BlendMode) {
        self.blend = blend;
    }
    fn draw_path(
        &mut self,
        path: &BezPath,
        transform: Affine,
        paint: &Paint<'a>,
        mode: &PathDrawMode,
    ) {
        if matches!(mode, PathDrawMode::Fill(_))
            && matches!(paint, Paint::Color(c) if c.to_rgba().to_rgba8()[3] == 255)
        {
            self.cover((transform * path.clone()).bounding_box());
        }
    }
    fn draw_rect(
        &mut self,
        rect: &KRect,
        transform: Affine,
        paint: &Paint<'a>,
        mode: &PathDrawMode,
    ) {
        if matches!(mode, PathDrawMode::Fill(_))
            && matches!(paint, Paint::Color(c) if c.to_rgba().to_rgba8()[3] == 255)
            && transform.as_coeffs()[1..3] == [0.0, 0.0]
        {
            self.cover(transform.transform_rect_bbox(*rect));
        }
    }
    fn push_clip_path(&mut self, clip: &ClipPath) {
        let b = clip.path.bounding_box();
        self.clipped
            .push(self.clipped.last().map_or(b, |parent| b.intersect(*parent)));
    }
    fn pop_clip_path(&mut self) {
        self.clipped.pop();
    }
    fn push_transparency_group(
        &mut self,
        opacity: f32,
        mask: Option<SoftMask<'a>>,
        blend: BlendMode,
    ) {
        self.complex_group
            .push(opacity < 1.0 || mask.is_some() || blend != BlendMode::Normal);
    }
    fn pop_transparency_group(&mut self) {
        self.complex_group.pop();
    }
    fn draw_image(&mut self, image: Image<'a, '_>, transform: Affine) {
        let Image::Raster(image) = image else { return };
        let d = image.stream().dict();
        if !d.contains_key(b"SMask")
            && !d.contains_key(b"Mask")
            && transform.as_coeffs()[1..3] == [0.0, 0.0]
        {
            self.cover(transform.transform_rect_bbox(KRect::new(0.0, 0.0, 1.0, 1.0)));
        }
    }
    fn begin_marked_content(&mut self, tag: &[u8], mcid: Option<i32>) {
        let (mut show, mut paragraph) = self.marks.last().copied().unwrap_or_default();
        if tag == MARK.as_bytes() {
            show = mcid.and_then(|id| usize::try_from(id).ok());
        } else if let Some(tag) =
            mcid.and_then(|id| self.tags.get(usize::try_from(id).ok()?).copied().flatten())
        {
            paragraph = Some(tag);
        } else if is_paragraph(tag) {
            self.next_paragraph += 1;
            paragraph = Some(ParagraphTag::Inline(self.next_paragraph));
        }
        self.marks.push((show, paragraph));
    }
    fn end_marked_content(&mut self) {
        self.marks.pop();
    }
    fn begin_annotations(&mut self) {
        self.annotations = true;
    }
    fn end_annotations(&mut self) {
        self.annotations = false;
    }

    fn draw_glyph(
        &mut self,
        glyph: &Glyph<'a>,
        transform: Affine,
        glyph_transform: Affine,
        paint: &Paint<'a>,
        mode: &GlyphDrawMode,
    ) {
        let Some((Some(show), paragraph)) = self.marks.last().copied() else {
            return;
        };
        if matches!(mode, GlyphDrawMode::Invisible) {
            return;
        }
        let mut inner = || {
            if self.annotations
                || self.blend != BlendMode::Normal
                || self.masked
                || self.complex_group.contains(&true)
                || !matches!(mode, GlyphDrawMode::Fill)
            {
                return None;
            }
            let Glyph::Outline(glyph) = glyph else {
                return None;
            };
            let Paint::Color(color) = paint else {
                return None;
            };
            let [r, g, b, alpha] = color.to_rgba().to_rgba8();
            let matrix = transform * glyph_transform;
            let [a, shear_y, shear_x, d, x, y] = matrix.as_coeffs();
            let size = -1000.0 * d;
            if alpha != 255
                || glyph.is_vertical()
                || ![a, x, y].iter().all(|n| n.is_finite())
                || a <= 0.0
                || !(0.5..=1296.0).contains(&size)
                || shear_y.abs() > a * 0.002
                || shear_x.abs() > -d * 0.002
            {
                return None;
            }
            let pdf_text = glyph.as_unicode().map(|text| match text {
                craft_pdf::interpret::hayro_cmap::BfString::Char(ch) => ch.to_string(),
                craft_pdf::interpret::hayro_cmap::BfString::String(text) => text,
            });
            let key = glyph.font_cache_key();
            let font = self
                .fonts
                .entry(key)
                .or_insert_with(|| {
                    ImportedFont::resolve(glyph, self.font_names.get(&key).map(String::as_str))
                })
                .as_mut()?;
            let advance = f64::from(glyph.advance_width()?);
            let (text, decimal_candidate) = match font.verified_text(
                glyph.glyph_id().to_u32(),
                pdf_text,
                || glyph.outline(),
                advance,
            )? {
                GlyphText::Verified(text) => (text, false),
                GlyphText::DecimalCandidate(ch) => (ch.to_string(), true),
            };
            if text.is_empty()
                || text.chars().any(|c| {
                    c.is_control()
                        || matches!(
                            c,
                            '\u{2028}' | '\u{2029}' | '\u{E000}'..='\u{F8FF}' | '\u{FFFD}'
                        )
                })
            {
                return None;
            }
            if text
                .chars()
                .any(|c| !c.is_whitespace() && !font.face.covers(c))
            {
                return None;
            }
            if let Some(clip) = self.clipped.last() {
                let bounds = (matrix * glyph.outline()).bounding_box();
                if bounds.width() > 0.0
                    && bounds.height() > 0.0
                    && !clip.inflate(0.05, 0.05).contains_rect(bounds)
                {
                    return None;
                }
            }
            Some(Letter {
                show,
                paragraph,
                text,
                x,
                y,
                advance: advance * a,
                size,
                scale: a / -d,
                font: key,
                color: [r, g, b],
                decimal_candidate,
            })
        };
        if let Some(letter) = inner() {
            self.letters.push(letter);
        } else {
            self.rejected.insert(show);
        }
    }
}

fn base_name(ps: &str) -> &str {
    ps.split_once('+')
        .filter(|(prefix, _)| prefix.len() == 6 && prefix.bytes().all(|b| b.is_ascii_uppercase()))
        .map_or(ps, |(_, rest)| rest)
}

fn resolve_font(ps: &str) -> Option<FaceRef> {
    let ps = base_name(ps);
    let db = FontDb::global();
    if let Some((family, style)) = db.postscript_face(ps) {
        return Some(FaceRef::of(&db.face(&family, &style)));
    }

    let (family, style) = ps.rsplit_once([',', '-']).unwrap_or((ps, "Regular"));
    let normalize = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let family_key = normalize(family);
    let style_key = normalize(style);
    let family = db
        .families()
        .into_iter()
        .find(|f| normalize(f) == family_key)?;
    let style = db.styles(&family).into_iter().find(|s| {
        let key = normalize(s);
        key == style_key
            || (matches!(style_key.as_str(), "regular" | "roman")
                && matches!(key.as_str(), "regular" | "roman" | "book"))
    })?;
    Some(FaceRef::of(&db.face(&family, &style)))
}

fn font_names(fonts: &ReadDict<'_>, names: &mut HashMap<u128, String>) {
    for key in fonts.keys() {
        let Some(font) = fonts.get::<ReadDict<'_>>(key.as_ref()) else {
            continue;
        };
        if let Some(name) = font.get::<Name<'_>>(b"BaseFont") {
            names
                .entry(font.cache_key())
                .or_insert_with(|| String::from_utf8_lossy(name.as_ref()).into_owned());
        }
    }
}

fn form_font_names(
    objects: &ReadDict<'_>,
    names: &mut HashMap<u128, String>,
    seen: &mut HashSet<u128>,
    depth: u32,
) {
    if depth == 16 {
        return;
    }
    for key in objects.keys() {
        let Some(stream) = objects.get::<ReadStream<'_>>(key.as_ref()) else {
            continue;
        };
        let dict = stream.dict();
        if !dict
            .get::<Name<'_>>(b"Subtype")
            .is_some_and(|name| name.as_ref() == b"Form")
            || !seen.insert(dict.cache_key())
        {
            continue;
        }
        if let Some(res) = dict.get::<ReadDict<'_>>(b"Resources") {
            if let Some(fonts) = res.get::<ReadDict<'_>>(b"Font") {
                font_names(&fonts, names);
            }
            if let Some(forms) = res.get::<ReadDict<'_>>(b"XObject") {
                form_font_names(&forms, names, seen, depth + 1);
            }
        }
    }
}

struct TextStream {
    id: ObjRef,
    dict: Dict,
    bytes: Vec<u8>,
    shows: Vec<(usize, std::ops::Range<usize>)>,
    form: bool,
}

fn page_streams(doc: &Document) -> (HashSet<ObjRef>, HashSet<ObjRef>) {
    let mut streams = HashSet::new();
    let mut split = HashSet::new();
    let mut seen = HashSet::new();
    let Some(root) = doc.root().map(|id| doc.get(id)) else {
        return (streams, split);
    };
    let mut pending: Vec<_> = root
        .as_dict()
        .and_then(|dict| dict.get(b"Pages"))
        .cloned()
        .into_iter()
        .collect();
    while let Some(page) = pending.pop() {
        if let Object::Ref(id) = page
            && !seen.insert(id)
        {
            continue;
        }
        let Some(page) = doc.dict(&page) else {
            continue;
        };
        if let Some(kids) = page
            .get(b"Kids")
            .and_then(|obj| doc.resolve(obj).as_array().cloned())
        {
            pending.extend(kids);
        }
        if let Some(contents) = page.get(b"Contents") {
            if let Some(array) = doc.resolve(contents).as_array() {
                let refs = array.iter().filter_map(|obj| match obj {
                    Object::Ref(id) => Some(*id),
                    _ => None,
                });
                streams.extend(refs.clone());
                if array.len() > 1 {
                    split.extend(refs);
                }
            } else if let Object::Ref(id) = contents {
                streams.insert(*id);
            }
        }
    }
    (streams, split)
}

fn text_streams(doc: &Document) -> Vec<TextStream> {
    let (pages, split) = page_streams(doc);
    let mut next = 0;
    let mut streams = Vec::new();
    let mut has_custom_mode = false;
    for (id, obj) in doc.scan_objects() {
        let Object::Stream(stream) = &*obj else {
            continue;
        };
        let form = stream.dict.name(b"Subtype") == Some(b"Form");
        if !pages.contains(&id) && !form {
            continue;
        }
        let Ok(bytes) = stream.decoded() else {
            has_custom_mode = true;
            continue;
        };
        let parsed = content::parse(&bytes);
        if parsed.skipped > 0 || parsed.ambiguous_images > 0 {
            has_custom_mode = true;
            continue;
        }
        let mut mode = 0.0;
        let mut stack = Vec::new();
        let mut shows = Vec::new();
        for op in parsed.ops {
            match op.op.as_slice() {
                b"q" => stack.push(mode),
                b"Q" => mode = stack.pop().unwrap_or(0.0),
                b"Tr" => {
                    mode = op.num_back(0).unwrap_or(-1.0);
                    has_custom_mode |= mode != 0.0;
                }
                b"Tj" | b"TJ" | b"'" | b"\"" if mode == 0.0 => {
                    shows.push((next, op.span));
                    next += 1;
                }
                _ => {}
            }
        }
        if !shows.is_empty() {
            streams.push(TextStream {
                id,
                dict: stream.dict.clone(),
                bytes,
                shows,
                form,
            });
        }
    }
    // Forms and consecutive page streams can inherit a render mode from another stream.
    if has_custom_mode {
        streams.retain(|s| !s.form && !split.contains(&s.id));
    }
    streams
}

fn structure_tags(doc: &Document) -> HashMap<i32, Vec<Option<ParagraphTag>>> {
    let Some(root) = doc
        .root()
        .and_then(|id| doc.dict(&Object::Ref(id)))
        .and_then(|dict| doc.dict(dict.get(b"StructTreeRoot")?))
        .and_then(|tree| tree.get(b"ParentTree").cloned())
    else {
        return HashMap::new();
    };
    let mut map = HashMap::new();
    let mut pending = vec![(root, 0)];
    while let Some((node, depth)) = pending.pop() {
        if depth > 32 {
            continue;
        }
        let Some(tree) = doc.dict(&node) else {
            continue;
        };
        if let Some(kids) = tree
            .get(b"Kids")
            .and_then(|kids| doc.resolve(kids).as_array().cloned())
        {
            pending.extend(kids.into_iter().map(|kid| (kid, depth + 1)));
        }
        let Some(nums) = tree.get(b"Nums").map(|nums| doc.resolve(nums)) else {
            continue;
        };
        let Some(nums) = nums.as_array() else {
            continue;
        };
        for pair in nums.chunks_exact(2) {
            let Some(key) = pair[0].as_f64() else {
                continue;
            };
            let parents = doc.resolve(&pair[1]);
            let Some(parents) = parents.as_array() else {
                continue;
            };
            let tags = parents
                .iter()
                .map(|entry| {
                    let mut current = entry.clone();
                    for _ in 0..32 {
                        let Object::Ref(id) = current else { break };
                        let dict = doc.dict(&current)?;
                        if dict.name(b"S").is_some_and(is_paragraph) {
                            return Some(ParagraphTag::Structure(id));
                        }
                        current = dict.get(b"P")?.clone();
                    }
                    None
                })
                .collect();
            map.insert(key as i32, tags);
        }
    }
    map
}

/// Mark a working copy for the interpreter. The background hides only operators confirmed editable,
/// leaving the original content order, vector artwork, clipping and unsupported text in place.
fn rewrite(
    bytes: &[u8],
    streams: &[TextStream],
    editable: Option<&HashSet<usize>>,
) -> Result<Vec<u8>, String> {
    let mut doc = Document::open(Arc::new(bytes.to_vec())).map_err(|e| e.to_string())?;
    for stream in streams {
        let mut out = Vec::new();
        let mut start = 0;
        for (id, span) in &stream.shows {
            if editable.is_some_and(|set| !set.contains(id)) {
                continue;
            }
            out.extend_from_slice(&stream.bytes[start..span.start]);
            if editable.is_some() {
                // Keep text advances but suppress the old characters in search and copy.
                out.extend_from_slice(b"\n/Span <</ActualText ()>> BDC\n3 Tr\n");
            } else {
                out.extend_from_slice(format!("\n/{MARK} <</MCID {id}>> BDC\n").as_bytes());
            }
            out.extend_from_slice(&stream.bytes[span.clone()]);
            out.extend_from_slice(if editable.is_some() {
                b"\n0 Tr\nEMC\n"
            } else {
                b"\nEMC\n"
            });
            start = span.end;
        }
        if start > 0 {
            out.extend_from_slice(&stream.bytes[start..]);
            let mut dict = stream.dict.clone();
            dict.remove(b"Filter");
            dict.remove(b"DecodeParms");
            doc.set(stream.id, Object::Stream(Stream::flate(dict, &out)));
        }
    }
    craft_pdf::cos::write_incremental(&doc, &craft_pdf::cos::SaveOptions::default())
        .map_err(|e| e.to_string())
}

fn reject_unverified_decimals(letters: &[Letter], rejected: &mut HashSet<usize>) {
    let mut unresolved = Vec::new();
    let touching = |left: &Letter, right: &Letter| {
        let em = left.size.min(right.size);
        left.font == right.font
            && (left.y - right.y).abs() < em * 0.12
            && (left.x + left.advance - right.x).abs() < em * 0.2
    };
    for (i, separator) in letters
        .iter()
        .enumerate()
        .filter(|(_, l)| l.decimal_candidate)
    {
        let left = i
            .checked_sub(1)
            .and_then(|pos| letters.get(pos))
            .filter(|digit| {
                touching(digit, separator) && digit.text.ends_with(|ch: char| ch.is_ascii_digit())
            });
        let right = letters.get(i + 1).filter(|digit| {
            touching(separator, digit) && digit.text.starts_with(|ch: char| ch.is_ascii_digit())
        });
        let valid = [left, right]
            .iter()
            .all(|digit| digit.is_some_and(|l| !rejected.contains(&l.show)));
        if !valid || rejected.contains(&separator.show) {
            // Keep the whole value in the background if its separator can't be read safely.
            unresolved.push(separator.show);
            unresolved.extend([left, right].into_iter().flatten().map(|l| l.show));
        }
    }
    rejected.extend(unresolved);
}

#[cfg(test)]
#[test]
fn pdf_keeps_an_ambiguous_decimal_only_between_adjacent_digits() {
    let letter = |show, x, text: &str| Letter {
        show,
        paragraph: None,
        text: text.into(),
        x,
        y: 20.0,
        advance: 5.0,
        size: 10.0,
        scale: 1.0,
        font: 10,
        color: [0; 3],
        decimal_candidate: text == ",",
    };
    let mut letters = [
        letter(1, 0.0, "2"),
        letter(2, 5.0, ","),
        letter(3, 10.0, "5"),
    ];
    let mut rejected = HashSet::new();
    reject_unverified_decimals(&letters, &mut rejected);
    assert!(rejected.is_empty());

    letters[2].x = 25.0;
    reject_unverified_decimals(&letters, &mut rejected);
    assert_eq!(rejected, HashSet::from([1, 2]));
}

fn lines_of(letters: Vec<Letter>, rejected: &HashSet<usize>) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    for letter in letters.into_iter().filter(|l| !rejected.contains(&l.show)) {
        let whitespace = letter.text.trim().is_empty();
        let end = letter.x + letter.advance;
        if let Some(line) = lines.last_mut() {
            let gap = letter.x - line.right;
            let size = line.size.max(letter.size);
            if (letter.y - line.baseline).abs() <= size * 0.32
                && gap > -size * 0.5
                && gap < size * 1.7
                && line.paragraph == letter.paragraph
            {
                line.right = line.right.max(end);
                // Superscripts and subscripts share the line's baseline without changing it.
                if line.size < letter.size {
                    line.baseline = letter.y;
                    line.size = letter.size;
                }
                line.letters.push(letter);
                continue;
            }
        }
        if !whitespace {
            lines.push(Line {
                left: letter.x,
                right: end,
                baseline: letter.y,
                size: letter.size,
                paragraph: letter.paragraph,
                letters: vec![letter],
            });
        }
    }
    for line in &mut lines {
        while line
            .letters
            .last()
            .is_some_and(|l| l.text.trim().is_empty())
        {
            line.letters.pop();
        }
        line.right = line
            .letters
            .iter()
            .map(|l| l.x + l.advance)
            .fold(line.left, f64::max);
    }
    lines
}

/// Use paragraph marks when present. Untagged text uses baseline gaps, column edges and the previous line length.
fn paragraphs(lines: Vec<Line>) -> Vec<Vec<Line>> {
    let mut blocks: Vec<Vec<Line>> = Vec::new();
    for line in lines {
        if let Some(block) = blocks.last_mut()
            && let Some(last) = block.last()
        {
            let first = &block[0];
            let step = line.baseline - last.baseline;
            let em = last.size.max(line.size);
            let aligned = (line.left - last.left).abs() < 1.7
                || (line.right - last.right).abs() < 1.7
                || ((line.left + line.right) - (last.left + last.right)).abs() < 3.4;
            let reaches =
                last.right >= block.iter().map(|l| l.right).fold(line.right, f64::max) - em * 3.5;
            let overlap = last.right.min(line.right) - last.left.max(line.left);
            let tagged = line.paragraph.is_some() && line.paragraph == last.paragraph;
            let regular = block.len() == 1
                || (step - (last.baseline - first.baseline) / (block.len() - 1) as f64).abs()
                    < em * 0.3;
            let first_indent = block.len() == 1 && (line.left - last.left).abs() <= em * 3.0;
            if step > em * 0.64
                && step < em * 2.1
                && overlap > 0.0
                && line.paragraph == last.paragraph
                && (tagged
                    || (regular
                        && reaches
                        && (aligned || first_indent)
                        && (line.size - last.size).abs() <= em * 0.12))
            {
                block.push(line);
                continue;
            }
        }
        blocks.push(vec![line]);
    }
    blocks
}

struct Page {
    width: f64,
    height: f64,
    letters: Vec<Letter>,
}

struct Imported {
    pages: Vec<Page>,
    fonts: HashMap<u128, Option<ImportedFont>>,
    background: Vec<u8>,
    rejected: HashSet<usize>,
    warnings: Vec<String>,
}

fn extract(bytes: &[u8]) -> Result<Imported, String> {
    let original =
        craft_pdf::open_slice(bytes, None).map_err(|e| format!("PDF tidak dapat dibuka: {e}"))?;
    let mut pages: Vec<_> = original
        .pages()
        .iter()
        .map(|p| {
            let (w, h) = p.render_dimensions();
            Page {
                width: f64::from(w),
                height: f64::from(h),
                letters: Vec::new(),
            }
        })
        .collect();
    let mut warnings = Vec::new();
    let mut rejected = HashSet::new();
    let mut fonts = HashMap::new();
    let background = (|| -> Result<Vec<u8>, String> {
        let cos = Document::open(Arc::new(bytes.to_vec())).map_err(|e| e.to_string())?;
        let streams = text_streams(&cos);
        let tags = structure_tags(&cos);
        if streams.is_empty() {
            return Ok(bytes.to_vec());
        }
        let marked = rewrite(bytes, &streams, None)?;
        let pdf = craft_pdf::open_slice(&marked, None).map_err(|e| e.to_string())?;
        if pdf.pages().iter().count() != pages.len() {
            return Err("Jumlah halaman tidak konsisten.".into());
        }
        let mut names = HashMap::new();
        let mut seen = HashSet::new();
        for p in pdf.pages().iter() {
            font_names(&p.resources().fonts, &mut names);
            form_font_names(&p.resources().x_objects, &mut names, &mut seen, 0);
        }
        let cache = InterpreterCache::new();
        let mut dev = Collect {
            font_names: names,
            ..Collect::default()
        };
        for (p, page) in pdf.pages().iter().zip(&mut pages) {
            dev.tags = p
                .raw()
                .get::<i32>(b"StructParents")
                .and_then(|key| tags.get(&key))
                .cloned()
                .unwrap_or_default();
            let initial = p.initial_transform(true).to_kurbo();
            let bounds = KRect::new(0.0, 0.0, page.width, page.height);
            let mut ctx = Context::new(
                initial,
                bounds,
                &cache,
                p.xref(),
                InterpreterSettings::default(),
            );
            craft_pdf::interpret_page(p, &mut ctx, &mut dev).map_err(|e| e.to_string())?;
            for (start, rect) in dev.covers.drain(..) {
                dev.rejected.extend(
                    dev.letters[..start]
                        .iter()
                        .filter(|l| rect.contains((l.x + l.advance / 2.0, l.y - l.size * 0.3)))
                        .map(|l| l.show),
                );
            }
            page.letters = std::mem::take(&mut dev.letters);
            dev.marks.clear();
            dev.clipped.clear();
            dev.complex_group.clear();
        }
        rejected = dev.rejected;
        fonts = dev.fonts;
        for page in &pages {
            reject_unverified_decimals(&page.letters, &mut rejected);
        }
        let editable = pages
            .iter()
            .flat_map(|p| &p.letters)
            .filter(|l| !rejected.contains(&l.show))
            .map(|l| l.show)
            .collect();
        rewrite(bytes, &streams, Some(&editable))
    })()
    .unwrap_or_else(|e| {
        for page in &mut pages {
            page.letters.clear();
        }
        warnings.push(format!(
            "Teks tidak dapat dipisahkan. Halaman asli ditampilkan utuh ({e})."
        ));
        bytes.to_vec()
    });
    if !rejected.is_empty() {
        warnings.push("Sebagian teks tetap di halaman asli karena font, pemetaan karakter, atau efek PDF-nya memerlukan tampilan sumber.".into());
    }
    Ok(Imported {
        pages,
        fonts,
        background,
        rejected,
        warnings,
    })
}
/// Buka `path` sebagai dokumen baru di sesi.
pub fn open(s: &mut Session, path: &Path) -> Result<Opened, String> {
    let count = s.documents().len();
    let active = s.active_index();
    let result = open_inner(s, path);
    if result.is_err() {
        // Impor yang gagal tidak boleh menyisakan dokumen setengah jadi sebagai hasil sukses.
        while s.documents().len() > count {
            s.close_document(count);
        }
        if let Some(index) = active {
            s.set_active(index);
        }
    }
    result
}

fn open_inner(s: &mut Session, path: &Path) -> Result<Opened, String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("Tidak dapat membaca {}: {e}", path.display()))?;
    let Imported {
        pages,
        fonts,
        background,
        rejected,
        warnings,
    } = extract(&bytes)?;
    let first = pages.first().ok_or("PDF tidak berisi halaman")?;
    let (w0, h0) = (first.width, first.height);
    let dir = crate::word::temp_dir("pdf");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let bg_path = dir.join("latar.pdf");
    std::fs::write(&bg_path, &background).map_err(|e| e.to_string())?;
    if let Some(dump) = std::env::var_os("PUBSTAT_LATAR") {
        let _ = std::fs::write(dump, &background);
    }

    let title = path
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("Dokumen PDF")
        .to_string();
    run(
        s,
        "file.new",
        json!({
            "intent": "print", "units": "millimeters", "width": w0, "height": h0, "pages": pages.len(),
            "facingPages": false, "margins": { "top": 0, "bottom": 0, "inside": 0, "outside": 0 }, "title": title,
        }),
    )?;
    // Grafik dan teks yang tetap di PDF berada di lapisan terkunci.
    if let Ok(v) = run(s, "layer.new", json!({ "name": "Halaman PDF" }))
        && let Some(id) = v.get("id").and_then(Value::as_u64)
    {
        let _ = run(s, "layer.activate", json!({ "id": id }));
    }
    let mut bg_ids = Vec::new();
    for (i, page) in pages.iter().enumerate() {
        let (width, height) = (page.width, page.height);
        run(
            s,
            "layout.pageSize",
            json!({ "pages": [i + 1], "width": width, "height": height }),
        )?;
        let x = s
            .active()
            .and_then(|st| st.doc.spreads.get(i)?.pages.first().map(|pg| pg.x))
            .unwrap_or(0.0);
        match run(
            s,
            "file.place",
            json!({ "path": bg_path.to_string_lossy(), "pdfPage": i + 1, "spread": i, "x": x, "y": 0.0, "width": width, "embed": true }),
        ) {
            Ok(v) => bg_ids.extend(v.get("id").and_then(Value::as_u64)),
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dir);
                return Err(format!(
                    "Latar halaman {} gagal diimpor: {e}. Impor dibatalkan agar isi halaman tidak hilang.",
                    i + 1
                ));
            }
        }
    }
    if !bg_ids.is_empty() {
        let _ = run(s, "object.lock", json!({ "ids": bg_ids }));
    }
    let _ = std::fs::remove_dir_all(&dir);
    let layer = if pages
        .iter()
        .any(|p| p.letters.iter().any(|l| !rejected.contains(&l.show)))
    {
        let layer = run(s, "layer.new", json!({ "name": "Teks PDF" }))?;
        let id = layer
            .get("id")
            .and_then(Value::as_u64)
            .ok_or("Lapisan teks PDF tidak tersedia")?;
        run(s, "layer.activate", json!({ "id": id }))?;
        s.active()
            .map(|st| st.active_layer)
            .ok_or("Dokumen tidak aktif")?
    } else {
        return Ok(Opened {
            pages: pages.len(),
            paragraphs: 0,
            warnings,
        });
    };

    let page_count = pages.len();
    let mut count = 0;
    s.edit(|doc, _| {
        for (index, page) in pages.into_iter().enumerate() {
            let page_x = doc.spreads[index].pages[0].x;
            for block in paragraphs(lines_of(page.letters, &rejected)) {
                add_paragraph(doc, index, page_x, layer, &block, &fonts)?;
                count += 1;
            }
        }
        Ok(())
    })
    .map_err(|e| e.to_string())?;
    let _ = run(s, "selection.set", json!({ "ids": [] }));
    Ok(Opened {
        pages: page_count,
        paragraphs: count,
        warnings,
    })
}

fn add_paragraph(
    doc: &mut tataletak_doc::Document,
    page: usize,
    page_x: f64,
    layer: tataletak_doc::LayerId,
    lines: &[Line],
    fonts: &HashMap<u128, Option<ImportedFont>>,
) -> tataletak_doc::Result<()> {
    use tataletak_doc::story::CharRun;
    use tataletak_doc::{Align, CharFormat, FirstBaseline, Leading, ParaFormat, SpreadRef};

    let first = &lines[0];
    let last = &lines[lines.len() - 1];
    let left = lines.iter().map(|l| l.left).fold(first.left, f64::min);
    let right = lines.iter().map(|l| l.right).fold(first.right, f64::max);
    let size = lines.iter().map(|l| l.size).fold(first.size, f64::max);
    let leading = if lines.len() > 1 {
        (last.baseline - first.baseline) / (lines.len() - 1) as f64
    } else {
        size * 1.2
    };
    let top = first.baseline - size;
    let single = lines.len() == 1;
    let width = (right - left).max(1.0) + if single { size * 2.0 } else { 0.0 };
    let height = last.baseline - top + size * 0.65 + if single { leading } else { 0.0 };
    let rect = tataletak_geom::Rect::new(page_x + left, top, page_x + left + width, top + height);
    let mut para = ParaFormat::default();
    let body = lines.get(1).map_or(first.left, |l| l.left);
    let same = |f: fn(&Line) -> f64| lines.iter().all(|l| (f(l) - f(first)).abs() < 1.5);
    let align = if lines.len() == 1 || same(|l| l.left) {
        Align::Left
    } else if same(|l| (l.left + l.right) / 2.0) {
        Align::Center
    } else if same(|l| l.right) {
        Align::Right
    } else {
        Align::Left
    };
    let justified = lines.len() > 2
        && align == Align::Left
        && lines[..lines.len() - 1]
            .iter()
            .all(|l| right - l.right < 2.0)
        && last.right < right - size;
    para.para.align = Some(if justified {
        Align::LeftJustified
    } else {
        align
    });
    para.para.hyphenate = Some(false);
    para.chars.leading = Some(Leading::Points(leading));
    if align == Align::Left {
        para.para.left_indent = Some(body - left);
        para.para.first_line_indent = Some(first.left - body);
    }

    let mut text = String::new();
    let mut runs: Vec<CharRun> = Vec::new();
    let mut positioned = Vec::with_capacity(lines.len());
    for (index, line) in lines.iter().enumerate() {
        let start = text.len();
        let mut glyphs: Vec<PositionedGlyph> = Vec::new();
        let mut previous: Option<&Letter> = None;
        for (i, letter) in line.letters.iter().enumerate() {
            if let Some(prev) = previous
                && !prev.text.ends_with(char::is_whitespace)
                && !letter.text.starts_with(char::is_whitespace)
                && letter.x - prev.x - prev.advance > letter.size.min(prev.size) * 0.14
            {
                let prev_end = prev.x + prev.advance;
                if let Some(g) = glyphs.last_mut() {
                    g.advance = prev.advance;
                }
                glyphs.push(PositionedGlyph {
                    byte: text.len(),
                    len: 1,
                    x: prev_end - left,
                    y: prev.y - top,
                    advance: letter.x - prev_end,
                    horizontal_scale: prev.scale,
                });
                text.push(' ');
                if let Some(run) = runs.last_mut() {
                    run.len += 1;
                }
            }
            let advance = line
                .letters
                .get(i + 1)
                .map_or(letter.advance, |next| (next.x - letter.x).max(0.0));
            glyphs.push(PositionedGlyph {
                byte: text.len(),
                len: letter.text.len(),
                x: letter.x - left,
                y: letter.y - top,
                advance,
                horizontal_scale: letter.scale,
            });
            text.push_str(&letter.text);
            let Some(font) = fonts.get(&letter.font).and_then(Option::as_ref) else {
                return Err(tataletak_doc::DocError::Invalid(
                    "Font teks PDF tidak tersedia".into(),
                ));
            };
            let fill = if letter.color == [0; 3] {
                tataletak_color::swatch::BLACK.to_string()
            } else {
                let [r, g, b] = letter.color;
                let color = tataletak_color::Color::rgb8(r, g, b);
                let name = tataletak_color::swatch::value_name(color);
                if doc.swatch(&name).is_none() {
                    let mut swatch = tataletak_color::swatch::Swatch::color(&name, color);
                    swatch.named = false;
                    doc.swatches.push(swatch);
                }
                name
            };
            let mut format = CharFormat::default();
            format.over.font_family = Some(font.face.family.clone());
            format.over.font_style = Some(font.face.style.clone());
            format.over.size = Some(letter.size);
            format.over.h_scale = Some(letter.scale);
            format.over.baseline_shift = Some(line.baseline - letter.y);
            format.over.fill = Some(fill);
            if let Some(run) = runs.last_mut().filter(|r| r.format == format) {
                run.len += letter.text.len();
            } else {
                runs.push(CharRun {
                    len: letter.text.len(),
                    format,
                });
            }
            previous = Some(letter);
        }
        if index + 1 < lines.len() {
            glyphs.push(PositionedGlyph {
                byte: text.len(),
                len: 1,
                x: line.right - left,
                y: line.baseline - top,
                advance: 0.0,
                horizontal_scale: 1.0,
            });
            text.push(' ');
            if let Some(run) = runs.last_mut() {
                run.len += 1;
            }
        }
        positioned.push(PositionedLine {
            baseline: line.baseline - top,
            range: start..text.len(),
            glyphs,
        });
    }

    let (frame, story) = doc.add_text_frame(SpreadRef::Doc(page), rect, layer, &text, para)?;
    if let Some(story) = doc.story_mut(story) {
        story.chars = runs;
        story.positioned_text = Some(Arc::new(PositionedText {
            revision: story.rev,
            width,
            height,
            lines: positioned,
        }));
    }
    if let Some(frame) = doc.item_mut(frame).and_then(|it| it.text_frame_mut()) {
        frame.options.inset = [0.0; 4];
        frame.options.first_baseline = FirstBaseline::Fixed;
        frame.options.first_baseline_min = size;
    }
    Ok(())
}
