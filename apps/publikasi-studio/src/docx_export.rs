//! Ekspor dokumen tata letak ke Word (.docx).
//!
//! Teks setiap cerita (urut halaman) menjadi paragraf Word dengan gayanya (Judul Bab/Subbab
//! diberi tingkat kerangka agar Navigation Pane dan daftar isi Word bekerja), perataan, indentasi,
//! spasi, dan pemisah halaman; huruf, ukuran, tebal/miring, garis bawah, dan warna ikut per
//! potongan teks. Tabel menjadi tabel Word. Gambar tertambat menjadi gambar sebaris; gambar
//! lepas di halaman (kover, latar) menjadi gambar mengambang di belakang teks pada posisi yang
//! sama. Kotak teks mandiri dan tertambat menjadi textbox Word dengan isi yang bisa diedit.
//! Grafik PDF dijadikan PNG karena Word tidak bisa memuat PDF.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use craft_wordmodel::para::{Anchor, Float, InlineObject, Paragraph, Run, ShapeKind, Wrap};
use craft_wordmodel::props::{Align as WAlign, CharProps as WChar, LineSpacing, ParaProps as WPara, Rgb, TextColor};
use craft_wordmodel::styles::{Style, StyleKind};
use craft_wordmodel::table::{Cell as WCell, Row as WRow, Table as WTable};
use craft_wordmodel::{Block, Document as WDoc};
use tataletak_doc::{Content, Document, Item, ItemId, SpreadRef, StartParagraph, StoryId};
use tataletak_engine::Session;

/// Hasil ekspor.
pub struct Exported {
    pub paragraphs: usize,
    pub tables: usize,
    pub images: usize,
}

/// Gaya BPS dan Word yang menjadi judul (tingkat kerangka 0–2).
fn outline_level(style: &str) -> Option<u8> {
    match style {
        crate::bps::STYLE_CHAPTER => Some(0),
        "Subbab 1" => Some(1),
        "Subbab 2" => Some(2),
        s => s.strip_prefix("Heading ").and_then(|n| n.trim().parse::<u8>().ok()).map(|n| n.saturating_sub(1).min(8)),
    }
}

fn style_id(name: &str) -> String {
    if name == "[Basic Paragraph]" || name.is_empty() {
        return "Normal".into();
    }
    let id: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if id.is_empty() { "Gaya".into() } else { id }
}

fn rgb_of(doc: &Document, swatch: &str, tint: f64) -> Option<Rgb> {
    let c = tataletak_color::swatch::resolve(&doc.swatches, swatch, tint as f32)?;
    let [r, g, b] = c.to_rgb();
    let v = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(Rgb(v(r), v(g), v(b)))
}

/// Atribut huruf mesin tata letak → atribut run Word.
fn char_props(doc: &Document, cp: &tataletak_doc::CharProps) -> WChar {
    let style = cp.font_style.to_ascii_lowercase();
    let bold = ["bold", "black", "heavy", "semibold", "demibold", "extrabold"].iter().any(|k| style.contains(k));
    let italic = style.contains("italic") || style.contains("oblique");
    let mut w =
        WChar { font: Some(cp.font_family.clone()), size: Some(cp.size as f32), bold: Some(bold), italic: Some(italic), ..Default::default() };
    if cp.underline {
        w.underline = Some(craft_wordmodel::props::Underline::Single);
    }
    if cp.strikethrough {
        w.strike = Some(true);
    }
    if let Some(rgb) = rgb_of(doc, &cp.fill, f64::from(cp.fill_tint))
        && rgb != Rgb(0, 0, 0)
    {
        w.color = Some(TextColor::Rgb(rgb));
    }
    w
}

/// Atribut paragraf mesin tata letak → atribut paragraf Word.
fn para_props(pp: &tataletak_doc::ParaProps, leading: Option<f64>) -> WPara {
    use tataletak_doc::Align as A;
    let align = match pp.align {
        A::Center | A::CenterJustified => WAlign::Center,
        A::Right | A::RightJustified => WAlign::Right,
        A::LeftJustified | A::FullyJustified => WAlign::Justify,
        _ => WAlign::Left,
    };
    let mut w = WPara {
        align: Some(align),
        indent_left: Some(pp.left_indent as f32),
        indent_right: Some(pp.right_indent as f32),
        indent_first: Some(pp.first_line_indent as f32),
        space_before: Some(pp.space_before as f32),
        space_after: Some(pp.space_after as f32),
        ..Default::default()
    };
    if let Some(l) = leading.filter(|l| l.is_finite() && *l > 0.0) {
        w.line_spacing = Some(LineSpacing::Exactly(l as f32));
    }
    w
}

/// Byte gambar untuk Word dan ekstensinya; halaman PDF dijadikan PNG.
fn image_bytes(doc: &Document, item: &Item) -> Option<(Vec<u8>, &'static str)> {
    let Content::Graphic(g) = &item.content else { return None };
    let asset = doc.assets.get(&g.asset)?;
    let loaded = asset.data.load().ok()?;
    let data: &[u8] = loaded.as_slice();
    if data.is_empty() {
        return None;
    }
    let mime = asset.mime.as_str();
    let ext = match mime {
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpeg",
        "image/gif" => "gif",
        "image/bmp" => "bmp",
        "image/tiff" => "tiff",
        _ => "",
    };
    if !ext.is_empty() {
        return Some((data.to_vec(), ext));
    }
    // PDF, SVG, PSD, EPS, …: gambar ulang sebagai PNG.
    if tataletak_render::is_pdf(data) {
        return tataletak_render::pdf_page_png(data, asset.page as usize, 2200, &[], None).map(|png| (png, "png"));
    }
    None
}

/// Halaman (urutan dokumen) tempat titik spread `x` di spread `si` berada.
fn page_index(doc: &Document, si: usize, x: f64) -> usize {
    let before: usize = doc.spreads.iter().take(si).map(|s| s.pages.len()).sum();
    let Some(sp) = doc.spreads.get(si) else { return before };
    let k = sp.pages.iter().position(|p| x >= p.x && x < p.x + p.width).unwrap_or(0);
    before + k
}

/// Halaman dan posisi bingkai (untuk mengurutkan cerita).
fn frame_page(doc: &Document, id: ItemId) -> Option<(usize, f64, f64)> {
    let loc = doc.find(id)?;
    let SpreadRef::Doc(si) = loc.spread else { return None };
    let b = doc.item(id)?.bounds();
    Some((page_index(doc, si, (b.x0 + b.x1) / 2.0), b.y0, b.x0))
}

/// Bingkai mandiri lama dikenali dari geometri; naskah Word selalu tetap menjadi alur utama.
fn is_textbox(doc: &Document, item: &Item, sid: StoryId) -> bool {
    if item.label == "pubstat:word-body" || doc.stories[&sid].frames.len() != 1 {
        return false;
    }
    if item.label == "pubstat:textbox" {
        return true;
    }
    let Some(loc) = doc.find(item.id) else { return false };
    let SpreadRef::Doc(si) = loc.spread else { return false };
    let b = item.bounds();
    let Some(pg) = doc.spreads[si].pages.iter().find(|p| b.center().x >= p.x && b.center().x < p.x + p.width) else { return false };
    let body_w = pg.width - pg.margins.inside - pg.margins.outside;
    let body_h = pg.height - pg.margins.top - pg.margins.bottom;
    b.width() < body_w - 1.0 || b.height() < body_h - 1.0
}

fn textbox_geometry(item: &Item) -> (tataletak_geom::Rect, f32) {
    let b = item.path.bounds().unwrap_or_default();
    let [a, bxy, c, d, _, _] = item.xf.as_coeffs();
    let (w, h) = (b.width() * a.hypot(bxy), b.height() * c.hypot(d));
    let center = item.xf * b.center();
    (tataletak_geom::Rect::new(center.x - w / 2.0, center.y - h / 2.0, center.x + w / 2.0, center.y + h / 2.0), bxy.atan2(a).to_degrees() as f32)
}

fn textbox_shape(doc: &Document, item: &Item, part: u32, mut float: Float) -> InlineObject {
    let (b, rot) = textbox_geometry(item);
    float.rot = rot;
    let [a, bxy, c, d, _, _] = item.xf.as_coeffs();
    float.flip_v = a * d - bxy * c < 0.0;
    let fill = rgb_of(doc, &item.fill.swatch, f64::from(item.fill.tint))
        .map(|color| craft_wordmodel::fill::Fill::Solid { color, transparency: 1.0 - item.opacity });
    InlineObject::Shape {
        kind: ShapeKind::TextBox,
        w: b.width() as f32,
        h: b.height() as f32,
        story: Some(part),
        fill,
        stroke: rgb_of(doc, &item.stroke.swatch, f64::from(item.stroke.tint)),
        stroke_width: item.stroke.weight as f32,
        float,
        effects: Default::default(),
        freeform: None,
        extra: Default::default(),
    }
}

fn push_object(para: &mut Paragraph, object: InlineObject, props: WChar) {
    para.text.push(craft_wordmodel::para::OBJ);
    para.runs.push(Run { len: craft_wordmodel::para::OBJ.len_utf8(), props });
    para.objects.push(object);
}

fn page_carrier<'a>(body: &'a mut Vec<Arc<Block>>, pages: &mut Vec<usize>, page: usize) -> &'a mut Paragraph {
    for n in 0..=page {
        if !pages.contains(&n) || n == page && !pages.iter().enumerate().any(|(i, p)| *p == n && matches!(&*body[i], Block::Para(_))) {
            let index = pages.iter().position(|p| *p >= n).unwrap_or(body.len());
            let mut para = Paragraph::new();
            para.props.page_break_before = Some(index > 0);
            if let Some(block) = body.get_mut(index)
                && let Block::Para(next) = Arc::make_mut(block)
            {
                next.props.page_break_before = Some(true);
            }
            body.insert(index, Arc::new(Block::Para(para)));
            pages.insert(index, n);
        }
    }
    let index = pages.iter().enumerate().find(|(i, p)| **p == page && matches!(&*body[*i], Block::Para(_))).map(|(i, _)| i).expect("page carrier");
    let Block::Para(para) = Arc::make_mut(&mut body[index]) else { unreachable!() };
    para
}

fn anchored_float(position: &tataletak_doc::AnchorPosition, item: &Item) -> Float {
    match &position {
        tataletak_doc::AnchorPosition::Custom { x_relative, y_relative, x_offset, y_offset, ref_point, .. } => {
            use craft_wordmodel::para::FloatAlign;
            use tataletak_doc::anchored::AnchorRelative as R;
            let rel = |r: &R, vertical: bool| match r {
                R::PageEdge => Anchor::Page,
                R::PageMargin | R::TextFrame => Anchor::Margin,
                R::ColumnEdge => Anchor::Column,
                R::Anchor if vertical => Anchor::Paragraph,
                R::Anchor => Anchor::Character,
            };
            // Titik acuan tengah/kanan (bawah) → perataan Word; kiri-atas → offset.
            let align = |k: u8| match k {
                1 => Some(FloatAlign::Center),
                2 => Some(FloatAlign::End),
                _ => None,
            };
            let (h_align, v_align) = (align(ref_point % 3), align(ref_point / 3));
            let wrap = if item.wrap.mode == tataletak_doc::WrapMode::None { Wrap::InFrontOfText } else { Wrap::Square };
            Float {
                wrap,
                h_rel: rel(x_relative, false),
                v_rel: rel(y_relative, true),
                x: if h_align.is_some() { 0.0 } else { *x_offset as f32 },
                y: if v_align.is_some() { 0.0 } else { *y_offset as f32 },
                h_align,
                v_align,
                ..Default::default()
            }
        }
        _ => Float::default(),
    }
}

/// Ekspor dokumen aktif ke `path`.
pub fn export(s: &Session, path: &Path) -> Result<Exported, String> {
    export_with_template(s, path, WDoc::default())
}

/// Saat menyimpan ke Word sumber, pertahankan header/footer, media, dan pengaturan Word-nya.
pub fn export_with_template(s: &Session, path: &Path, mut w: WDoc) -> Result<Exported, String> {
    crate::docx_layout::strip_template(&mut w);
    let st = s.active().ok_or("Tidak ada dokumen")?;
    let doc = &st.doc;
    let mut sheet = (*w.styles).clone();
    let mut styles_done: HashMap<String, String> = HashMap::new();
    let mut stats = Exported { paragraphs: 0, tables: 0, images: 0 };

    // Ukuran kertas dan margin dari halaman pertama.
    if let Some(pg) = doc.spreads.first().and_then(|sp| sp.pages.first()) {
        let sec = &mut w.last_section;
        sec.page_w = pg.width as f32;
        sec.page_h = pg.height as f32;
        sec.margin_top = pg.margins.top as f32;
        sec.margin_bottom = pg.margins.bottom as f32;
        sec.margin_left = pg.margins.inside as f32;
        sec.margin_right = pg.margins.outside as f32;
    }

    // Isi textbox tertambat diproses juga, tetapi hanya ditulis melalui objek pemiliknya.
    let mut textboxes: HashMap<StoryId, (&Item, bool)> =
        doc.stories.values().flat_map(|s| &s.objects).filter_map(|o| o.item.text_frame().map(|tf| (tf.story, (&o.item as &Item, false)))).collect();
    // Cerita di halaman dokumen, urut halaman lalu posisi bingkai pertamanya.
    let mut stories: Vec<(usize, f64, f64, StoryId)> = doc
        .stories
        .values()
        .filter_map(|story| {
            if textboxes.contains_key(&story.id) {
                return Some((0, 0.0, 0.0, story.id));
            }
            let first = story.frames.first()?;
            let item = doc.item(*first)?;
            if item.hidden || item.nonprinting {
                return None;
            }
            let (page, y, x) = frame_page(doc, *first)?;
            if is_textbox(doc, item, story.id) {
                textboxes.insert(story.id, (item, true));
            }
            Some((page, y, x, story.id))
        })
        .collect();
    stories.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2)));
    let mut textbox_parts = HashMap::new();
    for (_, _, _, sid) in &stories {
        if let Some((item, _)) = textboxes.get(sid) {
            let part = w.add_part(craft_wordmodel::PartKind::TextBox, Vec::new());
            if let Some(tf) = item.text_frame() {
                let [t, l, b, r] = tf.options.inset;
                let body = &mut w.parts.get_mut(&part).expect("new textbox").body;
                body.inset = Some([l, t, r, b].map(|v| (v.max(0.0) * 12_700.0).round() as u32));
                body.anchor = match tf.options.vertical_justification {
                    tataletak_doc::VerticalJustification::Center => craft_wordmodel::props::VAlign::Center,
                    tataletak_doc::VerticalJustification::Bottom => craft_wordmodel::props::VAlign::Bottom,
                    _ => craft_wordmodel::props::VAlign::Top,
                };
                body.auto_fit = tf.options.auto_size != tataletak_doc::AutoSize::Off;
            }
            textbox_parts.insert(*sid, part);
        }
    }

    // Gambar lepas di halaman (bukan bingkai teks): menjadi gambar mengambang per halaman.
    let mut page_images: HashMap<usize, Vec<(Vec<u8>, &'static str, f64, f64, f64, f64, Wrap)>> = HashMap::new();
    for (si, sp) in doc.spreads.iter().enumerate() {
        for (index, it) in sp.items.iter().enumerate() {
            if it.text_frame().is_some() || it.hidden {
                continue;
            }
            let b = it.bounds();
            let page = page_index(doc, si, (b.x0 + b.x1) / 2.0);
            let px = doc
                .spreads
                .get(si)
                .and_then(|sp| sp.pages.iter().find(|p| (b.x0 + b.x1) / 2.0 >= p.x && (b.x0 + b.x1) / 2.0 < p.x + p.width).map(|p| p.x))
                .unwrap_or(0.0);
            if let Some((bytes, ext)) = image_bytes(doc, it) {
                let wrap = match it.wrap.mode {
                    tataletak_doc::WrapMode::BoundingBox => Wrap::Square,
                    tataletak_doc::WrapMode::Contour => Wrap::Tight,
                    tataletak_doc::WrapMode::JumpObject => Wrap::TopAndBottom,
                    _ if sp.items[..index].iter().any(|item| item.is_text_frame()) => Wrap::InFrontOfText,
                    _ => Wrap::BehindText,
                };
                page_images.entry(page).or_default().push((bytes, ext, b.x0 - px, b.y0, b.width(), b.height(), wrap));
            }
        }
    }

    let mut last_page: Option<usize> = None;
    let mut body: Vec<Arc<Block>> = Vec::new();
    let mut body_pages = Vec::new();
    let mut floating_boxes = Vec::new();
    for (story_page, _, _, sid) in stories {
        let Some(story) = doc.story(sid) else { continue };
        let in_box = textbox_parts.contains_key(&sid);
        let block_start = body.len();
        let previous_page = last_page;
        // Halaman tiap paragraf, dari susunan teks.
        let cs = s.cache.get(doc, sid, None);
        let line_page = |pos: usize| -> Option<usize> {
            for ft in &cs.frames {
                if ft.lines.iter().any(|l| l.range.contains(&pos) || l.range.start == pos) {
                    return frame_page(doc, ft.frame).map(|(p, _, _)| p);
                }
            }
            None
        };
        let ranges = story.para_ranges();
        let mut obj_index = 0usize;
        for (pi, range) in ranges.iter().enumerate() {
            let pf = &story.paras[pi];
            let page = line_page(range.start).unwrap_or(story_page);
            // Pemisah halaman paksa hanya di awal cerita yang mulai di halaman lebih lanjut (mis.
            // paragraf PDF yang masing-masing satu cerita), bukan saat teks mengalir ke halaman
            // berikutnya di cerita yang sama.
            let new_page = !in_box && pi == 0 && last_page.is_some_and(|lp| page > lp);
            // Tabel: menjadi tabel Word.
            if let Some(t) = story.para_table(pi) {
                let mut wt = WTable::default();
                wt.grid = t.columns.iter().map(|c| c.width as f32).collect();
                for r in 0..t.nrows() {
                    let mut row = WRow::default();
                    for c in 0..t.ncols() {
                        let text = t
                            .cell(r, c)
                            .map(|cell| cell.text.text.chars().filter(|ch| !('\u{E000}'..='\u{F8FF}').contains(ch)).collect::<String>())
                            .unwrap_or_default();
                        let mut cell = WCell::default();
                        cell.props.width = t.columns.get(c).map(|col| col.width as f32);
                        cell.blocks = vec![Arc::new(Block::Para(Paragraph::with_text(text.trim_end(), WChar::default())))];
                        row.cells.push(cell);
                    }
                    wt.rows.push(row);
                }
                body.push(Arc::new(Block::Table(wt)));
                body_pages.push(page);
                stats.tables += 1;
                obj_index += story.text[range.clone()].matches(tataletak_doc::OBJECT_MARK).count();
                last_page = Some(page);
                continue;
            }
            let (pp, para_chars) = doc.styles.resolve_para(pf);
            // Gaya paragraf Word (dibuat sekali per nama gaya).
            let id = styles_done
                .entry(pf.style.clone())
                .or_insert_with(|| {
                    let id = style_id(&pf.style);
                    if id != "Normal" && sheet.get(&id).is_none() {
                        let (spp, schar) = doc.styles.resolve_para_style(&pf.style);
                        let mut para = para_props(&spp, None);
                        para.outline_level = outline_level(&pf.style);
                        sheet.styles.push(Style {
                            id: id.clone(),
                            name: pf.style.clone(),
                            kind: StyleKind::Paragraph,
                            based_on: Some("Normal".into()),
                            para,
                            chr: char_props(doc, &schar),
                            quick: outline_level(&pf.style).is_some(),
                            ..Default::default()
                        });
                    }
                    id
                })
                .clone();
            let mut wp = Paragraph::new();
            let leading = match para_chars.leading {
                tataletak_doc::Leading::Points(l) => Some(l),
                _ => None,
            };
            wp.props = para_props(&pp, leading);
            wp.props.style = Some(id);
            if !in_box
                && (new_page || matches!(pp.start_paragraph, StartParagraph::NextPage | StartParagraph::NextOddPage | StartParagraph::NextEvenPage))
            {
                wp.props.page_break_before = Some(true);
            }
            // Gambar lepas di halaman baru ini: mengikuti lilit dan susunan objek, posisi dari halaman.
            if !in_box
                && last_page != Some(page)
                && let Some(imgs) = page_images.remove(&page)
            {
                for (bytes, ext, x, y, iw, ih, wrap) in imgs {
                    let media = w.add_media(bytes, ext);
                    wp.text.push(craft_wordmodel::para::OBJ);
                    wp.runs.push(Run { len: craft_wordmodel::para::OBJ.len_utf8(), props: WChar::default() });
                    wp.objects.push(InlineObject::Image {
                        media,
                        w: iw as f32,
                        h: ih as f32,
                        alt: String::new(),
                        float: Float {
                            wrap,
                            h_rel: Anchor::Page,
                            v_rel: Anchor::Page,
                            x: x as f32,
                            y: y as f32,
                            ..Default::default()
                        },
                        crop: [0.0; 4],
                        fx: Default::default(),
                        ole: None,
                    });
                    stats.images += 1;
                }
            }
            last_page = Some(page);
            // Teks per potongan format.
            for (run_range, fmt) in story.runs() {
                let a = run_range.start.max(range.start);
                let b = run_range.end.min(range.end);
                if a >= b {
                    continue;
                }
                let props = char_props(doc, &doc.styles.resolve_char(&para_chars, fmt));
                let mut chunk = String::new();
                let flush = |chunk: &mut String, wp: &mut Paragraph| {
                    if !chunk.is_empty() {
                        wp.runs.push(Run { len: chunk.len(), props: props.clone() });
                        wp.text.push_str(chunk);
                        chunk.clear();
                    }
                };
                for ch in story.text[a..b].chars() {
                    match ch {
                        tataletak_doc::OBJECT_MARK => {
                            flush(&mut chunk, &mut wp);
                            if let Some(obj) = story.objects.get(obj_index) {
                                let float = anchored_float(&obj.position, &obj.item);
                                if let Some(tf) = obj.item.text_frame()
                                    && let Some(part) = textbox_parts.get(&tf.story)
                                {
                                    push_object(&mut wp, textbox_shape(doc, &obj.item, *part, float), props.clone());
                                } else if let Some((bytes, ext)) = image_bytes(doc, &obj.item) {
                                    let (iw, ih) = obj.size();
                                    let media = w.add_media(bytes, ext);
                                    push_object(
                                        &mut wp,
                                        InlineObject::Image {
                                            media,
                                            w: iw as f32,
                                            h: ih as f32,
                                            alt: String::new(),
                                            float,
                                            crop: [0.0; 4],
                                            fx: Default::default(),
                                            ole: None,
                                        },
                                        props.clone(),
                                    );
                                    stats.images += 1;
                                }
                            }
                            obj_index += 1;
                        }
                        tataletak_doc::FORCED_LINE_BREAK => chunk.push(craft_wordmodel::para::LINE_BREAK),
                        tataletak_doc::PAGE_BREAK => chunk.push(craft_wordmodel::para::PAGE_BREAK),
                        tataletak_doc::COLUMN_BREAK => chunk.push(craft_wordmodel::para::COLUMN_BREAK),
                        '\n' | '\r' => {}
                        c if ('\u{E000}'..='\u{F8FF}').contains(&c) => {}
                        c => chunk.push(c),
                    }
                }
                flush(&mut chunk, &mut wp);
            }
            wp.mark = WChar::default();
            body.push(Arc::new(Block::Para(wp)));
            body_pages.push(page);
            stats.paragraphs += 1;
        }
        if let Some(part) = textbox_parts.get(&sid) {
            w.parts.get_mut(part).expect("textbox content").blocks = body.drain(block_start..).collect();
            body_pages.truncate(block_start);
            let (item, floating) = textboxes[&sid];
            if floating {
                let (b, _) = textbox_geometry(item);
                let loc = doc.find(item.id).expect("page textbox");
                if let SpreadRef::Doc(si) = loc.spread {
                    let px = doc.spreads[si].pages.iter().find(|p| b.center().x >= p.x && b.center().x < p.x + p.width).map_or(0.0, |p| p.x);
                    let float = Float {
                        wrap: if item.wrap.mode == tataletak_doc::WrapMode::None { Wrap::InFrontOfText } else { Wrap::Square },
                        h_rel: Anchor::Page,
                        v_rel: Anchor::Page,
                        x: (b.x0 - px) as f32,
                        y: b.y0 as f32,
                        ..Default::default()
                    };
                    floating_boxes.push((story_page, textbox_shape(doc, item, *part, float)));
                }
            }
            last_page = previous_page;
        }
    }
    // Gambar di halaman tanpa teks sama sekali (mis. kover): paragraf kosong pembawanya.
    let mut rest: Vec<_> = page_images.into_iter().collect();
    rest.sort_by_key(|(p, _)| *p);
    for (page, imgs) in rest {
        let wp = page_carrier(&mut body, &mut body_pages, page);
        for (bytes, ext, x, y, iw, ih, wrap) in imgs {
            let media = w.add_media(bytes, ext);
            wp.text.push(craft_wordmodel::para::OBJ);
            wp.runs.push(Run { len: craft_wordmodel::para::OBJ.len_utf8(), props: WChar::default() });
            wp.objects.push(InlineObject::Image {
                media,
                w: iw as f32,
                h: ih as f32,
                alt: String::new(),
                float: Float { wrap, h_rel: Anchor::Page, v_rel: Anchor::Page, x: x as f32, y: y as f32, ..Default::default() },
                crop: [0.0; 4],
                fx: Default::default(),
                ole: None,
            });
            stats.images += 1;
        }
    }
    floating_boxes.sort_by_key(|(page, _)| *page);
    for (page, textbox) in floating_boxes {
        push_object(page_carrier(&mut body, &mut body_pages, page), textbox, WChar::default());
    }
    if body.is_empty() {
        body.push(Arc::new(Block::Para(Paragraph::new())));
    }
    w.body = body;
    w.styles = Arc::new(sheet);
    w.core.title = doc.title.clone();
    let word = craft_docx::write(&w).map_err(|e| format!("Word tidak dapat ditulis: {e}"))?;
    let bytes = crate::docx_layout::embed(&word, doc)?;
    tataletak_engine::io::write_file(path, &bytes).map_err(|e| format!("Tidak dapat menyimpan {}: {e}", path.display()))?;
    Ok(stats)
}

#[cfg(test)]
mod textbox_tests {
    use super::*;
    use serde_json::{Value, json};

    fn run(s: &mut Session, id: &str, p: Value) -> Value { s.execute(id, &p).unwrap() }

    fn session(pages: usize) -> Session {
        let mut s = Session::new();
        run(&mut s, "file.new", json!({ "width": 400, "height": 600, "pages": pages, "facingPages": true, "margins": { "top": 40, "bottom": 40, "inside": 40, "outside": 40 } }));
        s
    }

    fn export_test(s: &Session, name: &str) -> WDoc {
        let path = std::env::temp_dir().join(format!("pubstat-textbox-{name}-{}.docx", std::process::id()));
        export(s, &path).unwrap();
        let doc = craft_docx::read(&std::fs::read(&path).unwrap()).unwrap();
        if let Some(qa) = std::env::var_os("PUBSTAT_TEXTBOX_QA_DOCX") {
            std::fs::copy(&path, qa).unwrap();
        }
        std::fs::remove_file(path).unwrap();
        doc
    }

    fn text(blocks: &[Arc<Block>]) -> String {
        blocks.iter().filter_map(|b| match &**b { Block::Para(p) => Some(p.text.as_str()), _ => None }).collect::<Vec<_>>().join("\n")
    }

    fn objects(doc: &WDoc) -> Vec<&InlineObject> {
        doc.body.iter().filter_map(|b| match &**b { Block::Para(p) => Some(&p.objects), _ => None }).flatten().collect()
    }

    #[test]
    fn standalone_textbox_keeps_editable_text_geometry_and_format() {
        let mut s = session(1);
        run(&mut s, "frame.create", json!({ "rect": [40, 40, 360, 560], "content": "text", "text": "Naskah utama", "label": "pubstat:word-body" }));
        let frame = run(&mut s, "frame.create", json!({ "rect": [190, 120, 370, 170], "content": "text", "text": "ISSN 3090-4161", "label": "pubstat:textbox" }));
        assert_eq!(s.active().unwrap().doc.item(ItemId(frame["id"].as_u64().unwrap())).unwrap().label, "pubstat:textbox");
        run(&mut s, "text.select", json!({ "story": frame["story"], "anchor": 0, "focus": 14 }));
        run(&mut s, "type.char", json!({ "attrs": { "fontFamily": "Lato", "fontStyle": "Bold", "size": 14 } }));
        run(&mut s, "type.para", json!({ "attrs": { "align": "right", "leftIndent": 7 } }));
        run(&mut s, "object.textFrameOptions", json!({ "ids": [frame["id"]], "inset": [2, 3, 4, 5], "verticalJustification": "center" }));
        let doc = export_test(&s, "standalone");
        assert!(text(&doc.body).contains("Naskah utama"));
        assert!(!text(&doc.body).contains("ISSN"), "textbox tidak diratakan ke naskah");
        let shape = objects(&doc).into_iter().find(|o| matches!(o, InlineObject::Shape { kind: ShapeKind::TextBox, .. })).expect("textbox Word");
        let InlineObject::Shape { story: Some(id), w, h, float, .. } = shape else { panic!("textbox tanpa isi") };
        assert!((*w - 180.0).abs() < 0.1 && (*h - 50.0).abs() < 0.1);
        assert!((float.x - 190.0).abs() < 0.1 && (float.y - 120.0).abs() < 0.1);
        assert_eq!((float.h_rel, float.v_rel), (Anchor::Page, Anchor::Page));
        let part = &doc.parts[id];
        assert_eq!(part.kind, craft_wordmodel::PartKind::TextBox);
        assert_eq!(text(&part.blocks), "ISSN 3090-4161");
        assert_eq!(part.body.anchor, craft_wordmodel::props::VAlign::Center);
        assert_eq!(part.body.insets_pt(), [3.0, 2.0, 5.0, 4.0]);
        let Block::Para(p) = &*part.blocks[0] else { panic!("paragraf textbox") };
        assert_eq!(p.props.align, Some(WAlign::Right));
        assert_eq!(p.props.indent_left, Some(7.0));
        assert!(p.runs.iter().any(|r| r.props.bold == Some(true) && r.props.size == Some(14.0)));
        // Jalur Simpan DOCX sumber juga harus mempertahankan textbox sesudah dibuka ulang.
        let path = std::env::temp_dir().join(format!("pubstat-textbox-source-{}.docx", std::process::id()));
        std::fs::write(&path, craft_docx::write(&doc).unwrap()).unwrap();
        let mut reopened = Session::new();
        crate::word::open(&mut reopened, &path).unwrap();
        let sid = reopened.active().unwrap().doc.stories.values().find(|s| s.text.contains("ISSN 3090-4161")).unwrap().id;
        let native = &reopened.active().unwrap().doc;
        let frame_id = native.stories[&sid].frames[0];
        let frame = native.item(frame_id).expect("textbox bebas harus tetap dapat dipilih sebagai bingkai mandiri setelah dibuka ulang");
        let b = frame.bounds();
        for (actual, expected) in [b.x0, b.y0, b.width(), b.height()].into_iter().zip([190.0, 120.0, 180.0, 50.0]) {
            assert!((actual - expected).abs() < 0.1, "geometri textbox berubah: {b:?}");
        }
        let n = reopened.active().unwrap().doc.stories[&sid].text.trim_end_matches('\n').len();
        run(&mut reopened, "text.select", json!({ "story": sid.0, "anchor": n, "focus": n }));
        run(&mut reopened, "text.insert", json!({ "text": " revisi", "raw": true }));
        crate::word::save(&mut reopened, &path).unwrap();
        let saved = craft_docx::read(&std::fs::read(&path).unwrap()).unwrap();
        let shapes: Vec<_> = objects(&saved).into_iter().filter(|o| matches!(o, InlineObject::Shape { kind: ShapeKind::TextBox, .. })).collect();
        assert_eq!(shapes.len(), 1);
        let InlineObject::Shape { story: Some(id), .. } = shapes[0] else { unreachable!() };
        assert!(text(&saved.parts[id].blocks).contains("ISSN 3090-4161 revisi"));
        assert!(!text(&saved.body).contains("ISSN"));
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(path.with_extension("docx.bak")).unwrap();
    }

    #[test]
    fn old_textboxes_keep_page_coordinates_rotation_and_body_flow() {
        let mut s = session(3);
        let st = s.active().unwrap();
        let (si, pg) = st.doc.spreads.iter().enumerate().flat_map(|(i, sp)| sp.pages.iter().map(move |pg| (i, pg))).nth(2).unwrap();
        let (si, px) = (si, pg.x);
        let frame = run(&mut s, "frame.create", json!({ "spread": si, "rect": [px + 80.0, 100, px + 240.0, 140], "content": "text", "text": "Kotak halaman tiga" }));
        run(&mut s, "transform.rotate", json!({ "ids": [frame["id"]], "angle": 15 }));
        let doc = export_test(&s, "old");
        let InlineObject::Shape { story: Some(id), float, w, h, .. } = objects(&doc)[0] else { panic!("textbox lama") };
        assert_eq!(text(&doc.parts[id].blocks), "Kotak halaman tiga");
        assert!((*w - 160.0).abs() < 0.1 && (*h - 40.0).abs() < 0.1);
        assert!((float.x - 80.0).abs() < 0.1 && (float.y - 100.0).abs() < 0.1);
        assert!((float.rot - 345.0).abs() < 0.1, "rotasi Word: {}", float.rot);
        assert_eq!(doc.body.len(), 3, "halaman kosong sebelum textbox dipertahankan");
    }

    #[test]
    fn anchored_textbox_is_not_lost_or_duplicated() {
        let mut s = session(1);
        let main = run(&mut s, "frame.create", json!({ "rect": [40, 40, 360, 560], "content": "text", "text": "Isi naskah", "label": "pubstat:word-body" }));
        let frame = run(&mut s, "frame.create", json!({ "rect": [60, 80, 240, 130], "content": "text", "text": "Catatan dalam textbox" }));
        run(&mut s, "anchored.insert", json!({ "ids": [frame["id"]], "story": main["story"], "pos": 3, "position": "custom", "xRelative": "pageEdge", "yRelative": "pageEdge", "xOffset": 60, "yOffset": 80 }));
        let doc = export_test(&s, "anchored");
        let shapes: Vec<_> = objects(&doc).into_iter().filter(|o| matches!(o, InlineObject::Shape { .. })).collect();
        assert_eq!(shapes.len(), 1);
        let InlineObject::Shape { story: Some(id), float, .. } = shapes[0] else { panic!("textbox tertambat") };
        assert_eq!(text(&doc.parts[id].blocks), "Catatan dalam textbox");
        assert!((float.x - 60.0).abs() < 0.1 && (float.y - 80.0).abs() < 0.1);
        assert!(!text(&doc.body).contains("Catatan dalam textbox"));
    }
}
