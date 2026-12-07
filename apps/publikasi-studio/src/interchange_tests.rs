//! Keamanan sumber dan buka–edit–simpan–buka ulang untuk format pertukaran.
use serde_json::json;
use std::path::{Path, PathBuf};
use tataletak_engine::Session;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../template")
        .join(name)
}

fn text(s: &Session) -> String {
    s.doc()
        .unwrap()
        .doc
        .stories
        .values()
        .map(|st| st.text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn edit(s: &mut Session) {
    let sid = s
        .doc()
        .unwrap()
        .doc
        .stories
        .values()
        .find(|st| !st.text.is_empty())
        .unwrap()
        .id;
    s.execute(
        "text.select",
        &json!({"story": sid.0, "anchor": 0, "focus": 0}),
    )
    .unwrap();
    s.execute(
        "text.insert",
        &json!({"text": "PUBSTAT REVISI ", "raw": true}),
    )
    .unwrap();
}

#[test]
fn idml_edit_reopens_and_keeps_source_package() {
    let path = fixture("DDA 2026/Bab01.idml");
    if !path.exists() {
        eprintln!("Fixture IDML lokal tidak tersedia");
        return;
    }
    let original = std::fs::read(&path).expect("fixture IDML");
    let dir = crate::word::temp_dir("idml-roundtrip");
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("revisi.idml");
    let mut s = Session::new();
    let opened = s.execute("file.openIdml", &json!({"path": path})).unwrap();
    eprintln!("IDML warnings: {}", opened["warnings"]);
    let pages = s.doc().unwrap().doc.page_count();
    edit(&mut s);
    s.execute("file.saveAs", &json!({"path": out})).unwrap();
    let mut reopened = Session::new();
    reopened
        .execute("file.openIdml", &json!({"path": out}))
        .unwrap();
    assert!(text(&reopened).contains("PUBSTAT REVISI"));
    assert_eq!(reopened.doc().unwrap().doc.page_count(), pages);
    assert_eq!(std::fs::read(&path).unwrap(), original);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn word_edit_reopens_with_native_layout_and_original_backup() {
    let path = fixture("Indeks Harga Konsumen Jawa Timur 2025/4. DAFTAR PUSTAKA.docx");
    if !path.exists() {
        eprintln!("Fixture Word lokal tidak tersedia");
        return;
    }
    let original = std::fs::read(&path).expect("fixture Word");
    let dir = crate::word::temp_dir("word-roundtrip");
    std::fs::create_dir_all(&dir).unwrap();
    let copy = dir.join("revisi.docx");
    std::fs::write(&copy, &original).unwrap();
    let mut s = Session::new();
    crate::word::open(&mut s, &copy).unwrap();
    edit(&mut s);
    let layout = serde_json::to_value(&s.doc().unwrap().doc).unwrap();
    crate::word::save(&mut s, &copy).unwrap();
    let mut reopened = Session::new();
    crate::word::open(&mut reopened, &copy).unwrap();
    assert!(text(&reopened).contains("PUBSTAT REVISI"));
    assert_eq!(
        serde_json::to_value(&reopened.doc().unwrap().doc).unwrap(),
        layout
    );
    assert_eq!(
        std::fs::read(copy.with_extension("docx.bak")).unwrap(),
        original
    );
    assert_eq!(std::fs::read(&path).unwrap(), original);
    let saved = std::fs::read(&copy).unwrap();
    craft_docx::read(&saved).expect("paket Word tetap valid");
    let (word, _, _) = tataletak_textimport::import_word(&saved, true).unwrap();
    assert!(
        word.story.text.contains("PUBSTAT REVISI"),
        "perubahan harus ada juga pada isi Word, bukan hanya snapshot Pubstat"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn pdf_mixed_page_sizes_survive_edit_and_export() {
    crate::fonts::register();
    let dir = crate::word::temp_dir("pdf-roundtrip");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("asli.pdf");
    let out = dir.join("revisi.pdf");
    let mut source = Session::new();
    source
        .execute(
            "file.new",
            &json!({"width": 300, "height": 400, "pages": 2, "facingPages": false}),
        )
        .unwrap();
    source
        .execute(
            "layout.pageSize",
            &json!({"pages": [2], "width": 500, "height": 250}),
        )
        .unwrap();
    for spread in 0..2 {
        source.execute("frame.create", &json!({"spread": spread, "rect": [40, 50, 260, 100], "content": "text", "text": "Naskah asli PDF"})).unwrap();
    }
    source
        .execute("file.exportPdf", &json!({"path": path}))
        .unwrap();
    let original = std::fs::read(&path).unwrap();
    let mut s = Session::new();
    let opened = crate::pdf::open(&mut s, &path).unwrap();
    assert_eq!(opened.pages, 2);
    assert!(opened.paragraphs >= 2, "teks harus tetap bisa diedit");
    edit(&mut s);
    s.execute("file.exportPdf", &json!({"path": out})).unwrap();
    let sizes = tataletak_render::pdf_page_sizes(&std::fs::read(&out).unwrap()).unwrap();
    assert_eq!(sizes.len(), 2);
    for ((w, h), (ew, eh)) in sizes.into_iter().zip([(300.0, 400.0), (500.0, 250.0)]) {
        assert!(
            (w - ew).abs() < 0.01 && (h - eh).abs() < 0.01,
            "ukuran berubah: {w} x {h}"
        );
    }
    let mut reopened = Session::new();
    crate::pdf::open(&mut reopened, &out).unwrap();
    assert!(text(&reopened).contains("PUBSTAT REVISI"));
    assert_eq!(std::fs::read(&path).unwrap(), original);
    let mut protected = Session::new();
    protected.execute("file.new", &json!({})).unwrap();
    protected.execute("file.new", &json!({})).unwrap();
    protected.set_active(0);
    let before = serde_json::to_value(&protected.doc().unwrap().doc).unwrap();
    // Blokir pembacaan latar sementara agar impor gagal setelah dokumen baru dibuat.
    let roots = tataletak_engine::file_access::AutomationRoots::new(&[&dir], &[&dir]).unwrap();
    let failed = tataletak_engine::file_access::confine(roots.as_ref(), || {
        crate::pdf::open(&mut protected, &path)
    });
    assert!(failed.is_err());
    assert_eq!(protected.documents().len(), 2);
    assert_eq!(protected.active_index(), Some(0));
    assert_eq!(
        serde_json::to_value(&protected.doc().unwrap().doc).unwrap(),
        before
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn pdf_paragraph_retains_mixed_faces_and_source_spacing_until_edited() {
    crate::fonts::register();
    let dir = crate::word::temp_dir("pdf-paragraph");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("berformat.pdf");
    let saved = dir.join("tersimpan.pubstat");
    let mut source = Session::new();
    source
        .execute(
            "file.new",
            &json!({"width": 360, "height": 300, "facingPages": false}),
        )
        .unwrap();
    let text = format!(
        "Awal paragraf dengan gaya campuran.{}Lanjutan satu paragraf.",
        tataletak_doc::FORCED_LINE_BREAK
    );
    let mut sid = None;
    source
        .edit(|doc, _| {
            let rect = tataletak_geom::Rect::new(30.0, 40.0, 320.0, 130.0);
            let (_, id) = doc.add_text_frame(
                tataletak_doc::SpreadRef::Doc(0),
                rect,
                doc.default_layer(),
                &text,
                Default::default(),
            )?;
            doc.swatches.push(tataletak_color::swatch::Swatch::color(
                "Sorot PDF",
                tataletak_color::Color::rgb8(180, 48, 24),
            ));
            let story = doc.story_mut(id).unwrap();
            story.format_chars(0..text.len(), |f| {
                f.over.font_family = Some("Lato".into());
                f.over.font_style = Some("Regular".into());
                f.over.size = Some(12.0);
                f.over.leading = Some(tataletak_doc::Leading::Points(17.0));
                f.over.tracking = Some(35.0);
            });
            let start = text.find("gaya").unwrap();
            story.format_chars(start..start + 4, |f| {
                f.over.font_style = Some("Bold Italic".into());
                f.over.fill = Some("Sorot PDF".into());
            });
            sid = Some(id);
            Ok(())
        })
        .unwrap();
    let original = tataletak_compose::compose_story(
        &source.doc().unwrap().doc,
        sid.unwrap(),
        &Default::default(),
    );
    source
        .execute("file.exportPdf", &json!({"path": path}))
        .unwrap();

    let mut imported = Session::new();
    let opened = crate::pdf::open(&mut imported, &path).unwrap();
    assert_eq!(opened.paragraphs, 1);
    let doc = &imported.doc().unwrap().doc;
    let story = doc.stories.values().next().unwrap();
    assert_eq!(
        story.text,
        text.replace(tataletak_doc::FORCED_LINE_BREAK, " ")
    );
    assert_eq!(story.paras.len(), 1);
    let formatted = &story.char_format_of(story.text.find("gaya").unwrap()).over;
    assert_eq!(formatted.font_family.as_deref(), Some("Lato"));
    assert_eq!(formatted.font_style.as_deref(), Some("Bold Italic"));
    assert!(doc.swatch(formatted.fill.as_deref().unwrap()).is_some());
    let composed = tataletak_compose::compose_story(doc, story.id, &Default::default());
    let lines = &composed.frames[0].lines;
    let orig_lines = &original.frames[0].lines;
    assert_eq!(lines.len(), 2);
    assert!(
        ((lines[1].baseline - lines[0].baseline)
            - (orig_lines[1].baseline - orig_lines[0].baseline))
            .abs()
            < 0.03
    );
    let visible_offsets = |line: &tataletak_compose::Line| {
        line.glyphs
            .iter()
            .filter(|g| g.visible && !g.rendered_char.is_whitespace())
            .map(|g| g.x - line.glyphs[0].x)
            .collect::<Vec<_>>()
    };
    let offsets = visible_offsets(&lines[0]);
    let orig_offsets = visible_offsets(&orig_lines[0]);
    assert_eq!(offsets.len(), orig_offsets.len());
    assert!(
        offsets
            .iter()
            .zip(orig_offsets)
            .all(|(x, source_x)| (x - source_x).abs() < 0.05)
    );
    imported
        .execute("file.saveAs", &json!({"path": saved}))
        .unwrap();
    let mut reopened = Session::new();
    reopened
        .execute("file.open", &json!({"path": saved}))
        .unwrap();
    let doc = &reopened.doc().unwrap().doc;
    let story = doc.stories.values().next().unwrap();
    let composed = tataletak_compose::compose_story(doc, story.id, &Default::default());
    assert_eq!(visible_offsets(&composed.frames[0].lines[0]), offsets);
    let sid = story.id;
    reopened
        .execute(
            "text.select",
            &json!({"story": sid.0, "anchor": 0, "focus": 0}),
        )
        .unwrap();
    reopened
        .execute("text.insert", &json!({"text": "X ", "raw": true}))
        .unwrap();
    let doc = &reopened.doc().unwrap().doc;
    let story = doc.stories.values().next().unwrap();
    let composed = tataletak_compose::compose_story(doc, story.id, &Default::default());
    assert!(story.text.starts_with("X "));
    assert_eq!(composed.text_len, story.text.len());
    assert_eq!(composed.overset_at, None);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn indesign_sidecar_edit_keeps_indd_and_idml_originals() {
    let path = fixture("DDA 2026/Bab01.indd");
    if !path.exists() {
        eprintln!("Fixture INDD lokal tidak tersedia");
        return;
    }
    let original = std::fs::read(&path).expect("fixture INDD");
    let sidecar = std::fs::read(path.with_extension("idml")).unwrap();
    let dir = crate::word::temp_dir("indd-roundtrip");
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("revisi.pubstat");
    let mut s = Session::new();
    let (how, _) = crate::book::open_indd(&mut s, &path).unwrap();
    assert_eq!(how, "IDML pendamping");
    edit(&mut s);
    s.execute("file.saveAs", &json!({"path": out})).unwrap();
    let mut reopened = Session::new();
    reopened
        .execute("file.open", &json!({"path": out}))
        .unwrap();
    assert!(text(&reopened).contains("PUBSTAT REVISI"));
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert_eq!(std::fs::read(path.with_extension("idml")).unwrap(), sidecar);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn indb_conversion_refuses_existing_or_colliding_chapters() {
    let path = fixture("DDA 2026/DDA2026.indb");
    if !path.exists() {
        eprintln!("Fixture INDB lokal tidak tersedia");
        return;
    }
    let original = std::fs::read(&path).expect("fixture INDB");
    let sources = crate::book::indb_sources(&path).unwrap();
    assert_eq!(sources.len(), 24);
    let dir = crate::word::temp_dir("indb-safe");
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir
        .join(sources[0].file_stem().unwrap())
        .with_extension("pubstat");
    std::fs::write(&target, b"bab yang sudah diedit").unwrap();
    let progress = Default::default();
    assert!(crate::book::convert_book("Buku", &sources, &dir, &progress).is_err());
    assert_eq!(std::fs::read(&target).unwrap(), b"bab yang sudah diedit");
    std::fs::remove_file(&target).unwrap();
    assert!(
        crate::book::convert_book(
            "Buku",
            &[sources[0].clone(), sources[0].clone()],
            &dir,
            &progress
        )
        .is_err()
    );
    let converted = crate::book::convert_book("Buku", &sources[..2], &dir, &progress).unwrap();
    assert!(progress.lock().unwrap().errors.is_empty());
    let mut book_session = Session::new();
    book_session
        .execute("book.open", &json!({"path": converted}))
        .unwrap();
    let expected: Vec<_> = sources[..2]
        .iter()
        .map(|p| format!("{}.pubstat", p.file_stem().unwrap().to_string_lossy()))
        .collect();
    assert_eq!(book_session.book.as_ref().unwrap().documents, expected);
    assert_eq!(std::fs::read(&path).unwrap(), original);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn binary_indd_reader_opens_without_sidecar_and_keeps_original() {
    let path = fixture("DDA 2026/01 Cover Depan.indd");
    if !path.exists() {
        eprintln!("Fixture INDD lokal tidak tersedia");
        return;
    }
    let original = std::fs::read(&path).unwrap();
    let dir = crate::word::temp_dir("indd-binary");
    std::fs::create_dir_all(&dir).unwrap();
    let copy = dir.join("sumber.indd");
    let out = dir.join("revisi.pubstat");
    std::fs::write(&copy, &original).unwrap();
    let mut s = Session::new();
    let opened = s.execute("file.openIdml", &json!({"path": copy})).unwrap();
    eprintln!("Binary INDD warnings: {}", opened["warnings"]);
    assert!(s.doc().unwrap().doc.page_count() > 0);
    s.execute(
        "frame.create",
        &json!({"rect": [40, 40, 300, 100], "content": "text", "text": "PUBSTAT REVISI"}),
    )
    .unwrap();
    s.execute("file.saveAs", &json!({"path": out})).unwrap();
    let mut reopened = Session::new();
    reopened
        .execute("file.open", &json!({"path": out}))
        .unwrap();
    assert!(text(&reopened).contains("PUBSTAT REVISI"));
    assert_eq!(std::fs::read(&copy).unwrap(), original);
    assert_eq!(std::fs::read(&path).unwrap(), original);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn command_click_selects_objects_behind_text_frames() {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 400, "height": 600}))
        .unwrap();
    let back = s
        .execute(
            "frame.create",
            &json!({"rect": [40,40,300,400],"fill": "[Black]"}),
        )
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    let front = s
        .execute(
            "frame.create",
            &json!({"rect": [40,40,300,400],"content":"text","text":"Naskah"}),
        )
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    s.execute("selection.set", &json!({"ids":[front]})).unwrap();
    s.set_tool("selection");
    let p =
        s.layout().xf(tataletak_doc::SpreadRef::Doc(0)) * tataletak_geom::Point::new(100.0, 150.0);
    for expected in [back, front, back] {
        for kind in [
            tataletak_tools::PointerKind::Down,
            tataletak_tools::PointerKind::Up,
        ] {
            s.pointer(
                &tataletak_tools::PointerEvent {
                    kind,
                    pos: p,
                    mods: tataletak_tools::Mods {
                        cmd: true,
                        ..Default::default()
                    },
                    clicks: 1,
                },
                tataletak_engine::ViewInfo::at_zoom(1.0),
            )
            .unwrap();
        }
        assert_eq!(
            s.doc().unwrap().selection.items,
            vec![tataletak_doc::ItemId(expected)]
        );
    }
}

#[test]
fn floating_word_images_import_as_independent_objects_and_stay_floating() {
    use craft_wordmodel::{
        Block,
        para::{Anchor, InlineObject, Wrap},
    };
    let dir = crate::word::temp_dir("floating-image");
    std::fs::create_dir_all(&dir).unwrap();
    let png = dir.join("foto.png");
    std::fs::write(
        &png,
        tataletak_images::png_from_rgba(40, 30, [30, 100, 180, 255].repeat(1200)).unwrap(),
    )
    .unwrap();
    let mut source = Session::new();
    source
        .execute("file.new", &json!({"width":400,"height":600}))
        .unwrap();
    source
        .execute(
            "frame.create",
            &json!({"rect":[40,40,360,550],"content":"text","text":"Naskah dengan gambar"}),
        )
        .unwrap();
    source
        .execute(
            "file.place",
            &json!({"path":png,"x":80,"y":140,"width":100}),
        )
        .unwrap();
    let word = dir.join("sumber.docx");
    crate::docx_export::export(&source, &word).unwrap();
    let mut model = craft_docx::read(&std::fs::read(&word).unwrap()).unwrap();
    crate::docx_layout::strip_template(&mut model);
    for block in &mut model.body {
        if let Block::Para(p) = std::sync::Arc::make_mut(block) {
            for obj in &mut p.objects {
                if let InlineObject::Image { float, .. } = obj {
                    float.wrap = Wrap::Square;
                    float.h_rel = Anchor::Column;
                    float.v_rel = Anchor::Paragraph;
                }
            }
        }
    }
    std::fs::write(&word, craft_docx::write(&model).unwrap()).unwrap();
    let original = std::fs::read(&word).unwrap();
    let mut imported = Session::new();
    crate::word::open(&mut imported, &word).unwrap();
    let doc = &imported.doc().unwrap().doc;
    assert!(
        doc.spreads
            .iter()
            .flat_map(|sp| &sp.items)
            .any(|it| it.graphic().is_some()),
        "gambar mengambang harus menjadi objek halaman"
    );
    assert!(
        !doc.stories
            .values()
            .flat_map(|st| &st.objects)
            .any(|o| o.item.graphic().is_some()),
        "gambar mengambang tidak boleh masuk paragraf"
    );
    let out = dir.join("hasil.docx");
    crate::word::save(&mut imported, &out).unwrap();
    let saved = craft_docx::read(&std::fs::read(&out).unwrap()).unwrap();
    let images: Vec<_> = saved
        .body
        .iter()
        .filter_map(|b| match &**b {
            Block::Para(p) => Some(&p.objects),
            _ => None,
        })
        .flatten()
        .filter_map(|o| match o {
            InlineObject::Image { float, .. } => Some(float),
            _ => None,
        })
        .collect();
    assert!(!images.is_empty());
    assert!(images.iter().all(|f| f.wrap == Wrap::Square));
    assert_eq!(std::fs::read(&word).unwrap(), original);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn real_cover_word_keeps_its_background_image_independent() {
    let path = std::path::Path::new("/Users/kohryan/Documents/BPS/word/1. cover.docx");
    if !path.exists() {
        return;
    }
    let bytes = std::fs::read(path).unwrap();
    let dir = crate::word::temp_dir("cover-objects");
    std::fs::create_dir_all(&dir).unwrap();
    let copy = dir.join("cover.docx");
    std::fs::write(&copy, &bytes).unwrap();
    let mut s = Session::new();
    crate::word::open(&mut s, &copy).unwrap();
    let doc = &s.doc().unwrap().doc;
    assert!(
        doc.spreads
            .iter()
            .flat_map(|sp| &sp.items)
            .any(|it| it.graphic().is_some())
    );
    assert!(
        doc.stories.values().all(|st| st.objects.is_empty()),
        "objek mengambang kover masih tertanam di paragraf"
    );
    assert_eq!(std::fs::read(copy).unwrap(), bytes);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn dda_continued_chapter_keeps_original_folios_and_cached_fonts() {
    let path = fixture("DDA 2026/Bab01.idml");
    if !path.exists() {
        return;
    }
    let doc = crate::book::read_external_cached(&path).unwrap();
    assert_eq!(doc.sections[0].start_number, Some(3));
    assert!(
        !doc.settings.book_restart,
        "folio tetap mengikuti buku ketika dipaginasi ulang"
    );
    assert_ne!(doc.font_scope, 0);
    let fonts = tataletak_fonts::FontDb::global().scoped(doc.font_scope);
    let face = fonts.face("Myriad Pro", "Condensed");
    assert!(
        matches!(face.source, tataletak_fonts::FontSource::Document(_)),
        "font paket harus tetap aktif setelah Session pembaca ditutup: {face:?}"
    );
    let page = &doc.spreads[0].pages[0];
    assert!((page.margins.top - 56.692913386).abs() < 0.01);
    assert!((page.margins.inside - 42.519685039).abs() < 0.01);
    assert!((page.height - 595.275590551).abs() < 0.01);
}

#[test]
fn word_shapes_keep_their_outlines_and_positions_without_changing_body_text() {
    use craft_wordmodel::{
        Block,
        para::{Anchor, Float, InlineObject, Paragraph, ShapeKind, Wrap},
    };
    let dir = crate::word::temp_dir("shape-geometry");
    std::fs::create_dir_all(&dir).unwrap();
    let mut model = craft_wordmodel::Document::default();
    let mut p = Paragraph::with_text("Naskah tetap utuh", Default::default());
    for (i, kind) in [
        ShapeKind::Triangle,
        ShapeKind::Diamond,
        ShapeKind::Arrow,
        ShapeKind::Line,
    ]
    .into_iter()
    .enumerate()
    {
        p.push_object(
            InlineObject::Shape {
                kind,
                w: 80.0,
                h: 40.0,
                fill: Some(craft_wordmodel::fill::Fill::Solid {
                    color: craft_wordmodel::props::Rgb(20, 90, 180),
                    transparency: if i == 0 { 50.0 } else { 0.0 },
                }),
                stroke: Some(craft_wordmodel::props::Rgb(200, 150, 20)),
                stroke_width: 2.0,
                float: Float {
                    wrap: Wrap::InFrontOfText,
                    h_rel: Anchor::Page,
                    v_rel: Anchor::Page,
                    x: 60.0,
                    y: 100.0 + i as f32 * 70.0,
                    ..Default::default()
                },
                story: None,
                freeform: None,
                effects: Default::default(),
                extra: Default::default(),
            },
            &Default::default(),
        );
    }
    model.body.push(std::sync::Arc::new(Block::Para(p)));
    let file = dir.join("shapes.docx");
    std::fs::write(&file, craft_docx::write(&model).unwrap()).unwrap();
    let mut s = Session::new();
    crate::word::open(&mut s, &file).unwrap();
    let doc = &s.doc().unwrap().doc;
    assert!(
        doc.stories
            .values()
            .any(|st| st.text.contains("Naskah tetap utuh"))
    );
    let mut shapes: Vec<_> = doc
        .spreads
        .iter()
        .flat_map(|sp| &sp.items)
        .filter(|it| {
            matches!(
                it.shape,
                tataletak_doc::Shape::Polygon | tataletak_doc::Shape::GraphicLine
            )
        })
        .collect();
    shapes.sort_by(|a, b| a.bounds().y0.total_cmp(&b.bounds().y0));
    assert_eq!(shapes.len(), 4);
    for (it, count) in shapes.iter().zip([3, 4, 7, 2]) {
        assert_eq!(it.path.anchor_count(), count);
        assert!((it.bounds().x0 - 60.0).abs() < 0.1);
        assert_eq!(it.stroke.weight, 2.0);
    }
    let tataletak_color::SwatchValue::Gradient { gradient } = &doc
        .swatches
        .iter()
        .find(|sw| sw.name == shapes[0].fill.swatch)
        .unwrap()
        .value
    else {
        panic!("transparent fill must preserve opacity independently from its stroke")
    };
    assert!(
        gradient
            .stops
            .iter()
            .all(|stop| (stop.opacity - 0.5).abs() < 0.001)
    );
    assert_eq!(shapes[0].opacity, 1.0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn dda_idml_pages_keep_source_sizes_margins_and_folios() {
    let root = fixture("DDA 2026");
    let audit = fixture("../tmp/indesign-audit/idml-pages.tsv");
    let Ok(reference) = std::fs::read_to_string(audit) else {
        return;
    };
    let reference = reference.replace('\r', "\n");
    let mut checked = 0;
    let mut report = String::from("chapter\tpages\tfirst_folio\twarnings\n");
    for line in reference.lines().filter(|l| l.starts_with("DOCUMENT\t")) {
        let cols: Vec<_> = line.split('\t').collect();
        let name = cols[1];
        if !reference.lines().any(|l| l == format!("OK\t{name}")) {
            continue;
        }
        let mut s = Session::new();
        let opened = s
            .execute(
                "file.openIdml",
                &json!({"path":root.join(format!("{name}.idml"))}),
            )
            .unwrap();
        let doc = &s.doc().unwrap().doc;
        assert_eq!(
            doc.page_count(),
            cols[2].parse::<usize>().unwrap(),
            "jumlah halaman {name}"
        );
        let pages: Vec<_> = doc.spreads.iter().flat_map(|sp| &sp.pages).collect();
        let source_pages: Vec<_> = reference
            .lines()
            .filter(|l| l.starts_with(&format!("PAGE\t{name}\t")))
            .collect();
        assert_eq!(pages.len(), source_pages.len());
        for (i, (page, source)) in pages.iter().zip(source_pages).enumerate() {
            let fields: Vec<_> = source.split('\t').collect();
            let b: Vec<f64> = fields[3].split(',').map(|s| s.parse().unwrap()).collect();
            let m: Vec<f64> = fields[4].split(',').map(|s| s.parse().unwrap()).collect();
            let pt = 72.0 / 25.4;
            for (actual, expected) in [
                (page.width, (b[3] - b[1]) * pt),
                (page.height, (b[2] - b[0]) * pt),
                (page.margins.top, m[0] * pt),
                (page.margins.inside, m[1] * pt),
                (page.margins.bottom, m[2] * pt),
                (page.margins.outside, m[3] * pt),
            ] {
                assert!(
                    (actual - expected).abs() < 0.01,
                    "{name} page {i}: {actual} != {expected}"
                );
            }
            assert_eq!(page.columns.count, m[4] as u32, "kolom {name} page {i}");
            assert_eq!(doc.page_name(i), fields[2], "folio {name} page {i}");
        }
        report.push_str(&format!(
            "{name}\t{}\t{}\t{}\n",
            doc.page_count(),
            doc.page_name(0),
            opened["warnings"]
        ));
        checked += 1;
    }
    assert_eq!(checked, 24, "seluruh bab IDML harus diperiksa");
    eprintln!("Compared {checked} chapters from local IDML files; no Adobe process was started");
    std::fs::write(fixture("../tmp/indesign-audit/pusaka-model.tsv"), report).unwrap();
}
