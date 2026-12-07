//! Composition of unchanged text imported with source glyph positions.

use std::collections::HashMap;

use tataletak_doc::{Document, Story, VerticalJustification};
use tataletak_fonts::{FaceRef, ScopedFonts};

use crate::{ComposedStory, FrameSpec, FrameText, Line, PlacedGlyph, shape::StyleTable};

pub(super) fn compose(doc: &Document, story: &Story, frames: &[FrameSpec], db: &ScopedFonts<'_>) -> Option<ComposedStory> {
    let source = story.positioned_text.as_ref()?;
    let [frame] = frames else { return None };
    if source.revision != story.rev
        || story.paras.len() != 1
        || frame.vertical
        || frame.outline.is_some()
        || frame.opts.path.is_some()
        || !frame.exclusions.is_empty()
        || frame.opts.columns != 1
        || frame.opts.vertical_justification != VerticalJustification::Top
        || (frame.area.width() - source.width).abs() > 0.01
        || (frame.area.height() - source.height).abs() > 0.01
    {
        return None;
    }

    let mut styles = Vec::new();
    let mut missing = HashMap::new();
    let mut table = StyleTable { styles: &mut styles, missing: &mut missing };
    let (_, base) = doc.styles.resolve_para(&story.paras[0]);
    let mut formats = story.runs().map(|(range, format)| {
        let props = doc.styles.resolve_char(&base, format);
        let face = FaceRef::of(&db.face(&props.font_family, &props.font_style));
        let style = table.intern(db, &props);
        (range, props.size, face, style)
    });
    let mut current = formats.next()?;
    let mut lines: Vec<Line> = Vec::with_capacity(source.lines.len());
    let mut start = 0;
    for line in &source.lines {
        if line.range.start != start || story.text.get(line.range.clone()).is_none() || !line.baseline.is_finite() {
            return None;
        }
        start = line.range.end;
        let mut glyphs = Vec::with_capacity(line.glyphs.len());
        let mut ascent: f64 = 0.0;
        let mut descent: f64 = 0.0;
        let baseline = frame.area.y0 + line.baseline;
        let mut next_byte = line.range.start;
        for glyph in &line.glyphs {
            let end = glyph.byte.checked_add(glyph.len)?;
            if glyph.byte != next_byte || end > start || ![glyph.x, glyph.y, glyph.advance, glyph.horizontal_scale].iter().all(|n| n.is_finite()) {
                return None;
            }
            next_byte = end;
            while glyph.byte >= current.0.end {
                current = formats.next()?;
            }
            let (_, size, face, style) = &current;
            let text = story.text.get(glyph.byte..end)?;
            let ch = text.chars().next()?;
            let sy = size / face.upem;
            let sx = sy * glyph.horizontal_scale;
            let x = frame.area.x0 + glyph.x;
            let y = glyph.y - line.baseline;
            ascent = ascent.max(face.ascent * sy - y);
            descent = descent.max(face.descent * sy + y);
            if !ch.is_whitespace() && ch.len_utf8() < text.len() {
                let mut pen = 0.0;
                let shaped = tataletak_fonts::shape(face, text, &[], |c| c);
                for (index, shaped) in shaped.iter().enumerate() {
                    glyphs.push(PlacedGlyph {
                        rendered_char: ch,
                        face: *face,
                        gid: shaped.gid,
                        x: x + pen + f64::from(shaped.x_offset) * sx,
                        y: y - f64::from(shaped.y_offset) * sy,
                        adv: if index == 0 { glyph.advance } else { 0.0 },
                        sx,
                        sy,
                        style: *style,
                        byte: glyph.byte,
                        len: if index == 0 { glyph.len } else { 0 },
                        generated_text: None,
                        visible: true,
                        upright: false,
                        tcy: None,
                        rtl: false,
                        dx: 0.0,
                        list_label: false,
                    });
                    pen += f64::from(shaped.x_advance) * sx;
                }
            } else {
                glyphs.push(PlacedGlyph {
                    rendered_char: ch,
                    face: *face,
                    gid: face.glyph_for(ch),
                    x,
                    y,
                    adv: glyph.advance,
                    sx,
                    sy,
                    style: *style,
                    byte: glyph.byte,
                    len: glyph.len,
                    generated_text: None,
                    visible: !ch.is_whitespace(),
                    upright: false,
                    tcy: None,
                    rtl: false,
                    dx: 0.0,
                    list_label: false,
                });
            }
        }
        if next_byte != start {
            return None;
        }
        let first = glyphs.first()?;
        let end_x = glyphs.iter().map(|g| g.x + g.adv).fold(first.x, f64::max);
        lines.push(Line {
            column: 0,
            baseline,
            x0: first.x,
            x1: frame.area.x1.max(end_x),
            ascent,
            descent,
            leading: lines.last().map_or(ascent + descent, |prev| baseline - prev.baseline),
            range: line.range.clone(),
            para: 0,
            glyphs,
            hyphenated: false,
            first_in_para: lines.is_empty(),
            last_in_para: start == story.text.len(),
            end_x,
            spacing: 1.0,
            hj: 0,
            keep_violation: false,
            drop_cap: None,
        });
    }
    if start != story.text.len() {
        return None;
    }
    let last = lines.last()?;
    let ft = FrameText {
        frame: frame.id,
        content_height: last.baseline + last.descent - frame.area.y0,
        lines,
        range: 0..start,
        columns: vec![frame.area],
        ..FrameText::default()
    };
    drop(formats);
    Some(ComposedStory { story: story.id, rev: story.rev, text_len: start, frames: vec![ft], styles, overset_at: None })
}
