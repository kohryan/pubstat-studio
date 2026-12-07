//! Pusaka Studio — aplikasi tata letak publikasi BPS.
//!
//! Satu jendela: bilah menu, bilah kontrol kontekstual, kotak alat, kanvas spread, panel per
//! fungsi (Halaman, Teks, Gaya, Tabel, Objek, Warna, Publikasi) dan bilah status. Mesin tata
//! letak (model dokumen, penyusun teks, render, PDF/IDML/DOCX) bekerja di balik layar.
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod book;
mod bookui;
mod preset;
mod audit_tests;
#[cfg(test)]
mod interchange_tests;
mod bps;
mod bpstable;
mod canvas;
mod captions;
mod components;
mod controlbar;
mod design;
mod docx_export;
mod docx_layout;
mod folio;
mod fonts;
mod home;
mod lists;
mod logo;
mod icons;
mod kit;
mod menus;
mod panels;
mod paths;
mod pdf;
mod proof;
mod regions;
mod selinfo;
mod tabs;
mod theme;
mod tools;
mod units;
mod word;
mod welcome;

use std::path::PathBuf;

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    fonts::register();
    // Bab Word/InDesign/PDF di buku dibaca langsung dari berkas aslinya (tanpa diubah).
    tataletak_engine::cmd::book::set_external_reader(book::read_external);
    if args.first().map(String::as_str) == Some("--uji-docx") {
        // Uji: buka berkas (.pubstat/.idml/.docx/.pdf) lalu ekspor ke Word.
        fonts::register();
        let (Some(src), Some(out)) = (args.get(1), args.get(2)) else { return std::process::ExitCode::FAILURE };
        let mut s = tataletak_engine::Session::new();
        let p = std::path::Path::new(src);
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let opened = if ext == "pdf" {
            pdf::open(&mut s, p).map(|_| ())
        } else if word::is_word(&ext) {
            word::open(&mut s, p).map(|_| ())
        } else {
            let cmd = if ext == "idml" { "file.openIdml" } else { "file.open" };
            s.execute(cmd, &serde_json::json!({ "path": src })).map(|_| ()).map_err(|e| e.to_string())
        };
        if let Err(e) = opened {
            eprintln!("buka: {e}");
            return std::process::ExitCode::FAILURE;
        }
        let t = std::time::Instant::now();
        match docx_export::export(&s, std::path::Path::new(out)) {
            Ok(x) => eprintln!("Word diekspor: {} paragraf, {} tabel, {} gambar, {:.1} dtk", x.paragraphs, x.tables, x.images, t.elapsed().as_secs_f32()),
            Err(e) => {
                eprintln!("ekspor: {e}");
                return std::process::ExitCode::FAILURE;
            }
        }
        return std::process::ExitCode::SUCCESS;
    }
    if args.first().map(String::as_str) == Some("--uji-pdf") {
        // Uji: buka PDF dengan teks yang bisa diedit lalu ekspor PDF lagi.
        fonts::register();
        let (Some(src), Some(out)) = (args.get(1), args.get(2)) else { return std::process::ExitCode::FAILURE };
        let mut s = tataletak_engine::Session::new();
        let t = std::time::Instant::now();
        match pdf::open(&mut s, std::path::Path::new(src)) {
            Ok(o) => {
                eprintln!("PDF dibuka: {} halaman, {} paragraf, {:.1} dtk", o.pages, o.paragraphs, t.elapsed().as_secs_f32());
                for w in o.warnings.iter().take(20) {
                    eprintln!("  catatan: {w}");
                }
            }
            Err(e) => {
                eprintln!("buka: {e}");
                return std::process::ExitCode::FAILURE;
            }
        }
        if let Err(e) = s.execute("file.exportPdf", &serde_json::json!({ "path": out })) {
            eprintln!("ekspor: {e}");
            return std::process::ExitCode::FAILURE;
        }
        return std::process::ExitCode::SUCCESS;
    }
    if args.first().map(String::as_str) == Some("--uji-word") {
        // Uji: buka dokumen Word (.docx/.doc) sebagai tata letak lalu ekspor PDF.
        fonts::register();
        let (Some(src), Some(out)) = (args.get(1), args.get(2)) else { return std::process::ExitCode::FAILURE };
        let mut s = tataletak_engine::Session::new();
        let t = std::time::Instant::now();
        match word::open(&mut s, std::path::Path::new(src)) {
            Ok(o) => {
                let pages = s.active().map(|d| d.doc.page_count()).unwrap_or(0);
                eprintln!("Word dibuka: {pages} halaman, {} gambar, {:.1} dtk", o.images, t.elapsed().as_secs_f32());
                for w in o.warnings {
                    eprintln!("  catatan: {w}");
                }
            }
            Err(e) => {
                eprintln!("buka: {e}");
                return std::process::ExitCode::FAILURE;
            }
        }
        if let Err(e) = s.execute("file.exportPdf", &serde_json::json!({ "path": out })) {
            eprintln!("ekspor: {e}");
            return std::process::ExitCode::FAILURE;
        }
        return std::process::ExitCode::SUCCESS;
    }
    if args.first().map(String::as_str) == Some("--uji-dump") {
        // Diagnosis: buka berkas lalu cetak paragraf yang memuat `cari` beserta formatnya.
        let (Some(src), Some(find)) = (args.get(1), args.get(2)) else { return std::process::ExitCode::FAILURE };
        let mut s = tataletak_engine::Session::new();
        if let Err(e) = word::open(&mut s, std::path::Path::new(src)) {
            eprintln!("{e}");
            return std::process::ExitCode::FAILURE;
        }
        let st = s.active().unwrap();
        if std::env::var_os("PUBSTAT_DUMP_PAGES").is_some() {
            for (si, sp) in st.doc.spreads.iter().enumerate().take(6) {
                for pg in &sp.pages {
                    eprintln!("spread {si} page h={} margins top={} bottom={}", pg.height, pg.margins.top, pg.margins.bottom);
                }
                for it in &sp.items {
                    if it.text_frame().is_some() {
                        let b = it.bounds();
                        eprintln!("  frame y0={:.2} y1={:.2}", b.y0, b.y1);
                    }
                }
            }
        }
        for (sid, story) in &st.doc.stories {
            let Some(at) = story.text.find(find.as_str()) else { continue };
            let pi = story.para_at(at);
            for k in pi.saturating_sub(3)..(pi + 4).min(story.paras.len()) {
                let start = story.text.match_indices('\n').nth(k.wrapping_sub(1)).map_or(0, |(i, _)| if k == 0 { 0 } else { i + 1 });
                let start = if k == 0 { 0 } else { start };
                let end = story.text[start..].find('\n').map_or(story.text.len(), |e| start + e);
                let pf = &story.paras[k];
                let cf = story.char_format_at(start);
                let (pp, _) = st.doc.styles.resolve_para(pf);
                let ch = st.doc.styles.resolve_char(&st.doc.styles.resolve_para(pf).1, cf);
                eprintln!("story {} p{k} {:?} style={} sb={} sa={} size={} lead={:?} start={:?} keep={}/{}/{} next={}", sid.0, &story.text[start..end.min(start + 30)], pf.style, pp.space_before, pp.space_after, ch.size, ch.leading, pp.start_paragraph, pp.keep_lines_together, pp.keep_first, pp.keep_last, pp.keep_with_next);
            }
        }
        return std::process::ExitCode::SUCCESS;
    }
    if args.first().map(String::as_str) == Some("--uji-buku") {
        // Uji: buku dari berkas asli (Word/InDesign/PDF) apa adanya → daftar bab, nomor, PDF.
        let (Some(bookp), Some(pdf)) = (args.get(1), args.get(2)) else { return std::process::ExitCode::FAILURE };
        let t = std::time::Instant::now();
        let mut s = tataletak_engine::Session::new();
        s.execute("book.new", &serde_json::json!({ "path": bookp })).unwrap();
        for f in &args[3..] {
            if let Err(e) = s.execute("book.add", &serde_json::json!({ "path": f })) {
                eprintln!("tambah {f}: {e}");
            }
        }
        eprintln!("paginate: {:?}", s.execute("book.paginate", &serde_json::json!({})).map(|v| v["pages"].clone()));
        let l = s.execute("book.list", &serde_json::json!({})).unwrap();
        for d in l["documents"].as_array().unwrap() {
            eprintln!("{:>6}–{:<6} {:>4} hlm  {}", d["firstName"].as_str().unwrap_or(""), d["lastName"].as_str().unwrap_or(""), d["pages"], d["path"]);
        }
        let r = s.execute("book.exportPdf", &serde_json::json!({ "path": pdf }));
        eprintln!("pdf: {:?} ({:.1} dtk)", r.map(|v| v["pages"].clone()), t.elapsed().as_secs_f32());
        return std::process::ExitCode::SUCCESS;
    }
    if args.first().map(String::as_str) == Some("--uji-preset") {
        // Uji: buat publikasi dari preset (folder preset, tahun, folder tujuan).
        let (Some(dir), Some(year), Some(out)) = (args.get(1), args.get(2), args.get(3)) else { return std::process::ExitCode::FAILURE };
        let t = std::time::Instant::now();
        let Some(p) = preset::presets().into_iter().find(|p| p.dir.ends_with(dir.as_str()) || p.name == *dir) else {
            eprintln!("preset tidak ditemukan");
            return std::process::ExitCode::FAILURE;
        };
        let year: i32 = year.parse().unwrap_or(p.year + 1);
        let volume = p.volume + (year - p.year);
        let progress = book::Shared::default();
        let title = format!("{} {year}", p.name);
        let r = preset::create_from(&p, year, volume, std::path::Path::new(out), &title, &progress);
        for e in &progress.lock().unwrap().errors {
            eprintln!("galat: {e}");
        }
        match r {
            Ok(b) => eprintln!("buku: {} ({:.1} dtk)", b.display(), t.elapsed().as_secs_f32()),
            Err(e) => {
                eprintln!("{e}");
                return std::process::ExitCode::FAILURE;
            }
        }
        let mut s = tataletak_engine::Session::new();
        let b = std::path::Path::new(out).join(format!("{title}.pubbook"));
        s.execute("book.open", &serde_json::json!({ "path": b.to_string_lossy() })).unwrap();
        let l = s.execute("book.list", &serde_json::json!({})).unwrap();
        for d in l["documents"].as_array().unwrap() {
            eprintln!("{:>6}–{:<6} {:>4} hlm  {}", d["firstName"].as_str().unwrap_or(""), d["lastName"].as_str().unwrap_or(""), d["pages"], d["path"]);
        }
        if let Some(pdf) = args.get(4) {
            let r = s.execute("book.exportPdf", &serde_json::json!({ "path": pdf }));
            eprintln!("pdf: {:?} ({:.1} dtk)", r.map(|v| v["pages"].clone()), t.elapsed().as_secs_f32());
        }
        return std::process::ExitCode::SUCCESS;
    }
    if args.first().map(String::as_str) == Some("--uji-indb") {
        // Uji: ubah buku InDesign (.indb) ke buku Pusaka Studio, lalu cetak daftar bab.
        let (Some(src), Some(out)) = (args.get(1), args.get(2)) else { return std::process::ExitCode::FAILURE };
        let t = std::time::Instant::now();
        let sources = match book::indb_sources(std::path::Path::new(src)) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("{e}");
                return std::process::ExitCode::FAILURE;
            }
        };
        let progress = book::Shared::default();
        let r = book::convert_book("Buku", &sources, std::path::Path::new(out), &progress);
        for e in &progress.lock().unwrap().errors {
            eprintln!("galat: {e}");
        }
        let Ok(path) = r else { return std::process::ExitCode::FAILURE };
        eprintln!("konversi {} bab: {:.1} dtk", sources.len(), t.elapsed().as_secs_f32());
        let mut s = tataletak_engine::Session::new();
        s.execute("book.open", &serde_json::json!({ "path": path.to_string_lossy() })).unwrap();
        let l = s.execute("book.list", &serde_json::json!({})).unwrap();
        for d in l["documents"].as_array().unwrap() {
            eprintln!("{:>4} +{:<4} {}", d["firstPage"], d["pages"], d["path"]);
        }
        eprintln!("total {:.1} dtk", t.elapsed().as_secs_f32());
        return std::process::ExitCode::SUCCESS;
    }
    if args.first().map(String::as_str) == Some("--uji-idml") {
        // Uji impor IDML tanpa Adobe: ekspor PDF, atau simpan .pubstat untuk preset bawaan.
        fonts::register();
        let (Some(src), Some(out)) = (args.get(1), args.get(2)) else { return std::process::ExitCode::FAILURE };
        let mut s = tataletak_engine::Session::new();
        let opened = if src.to_ascii_lowercase().ends_with(".indd") {
            book::open_indd(&mut s, std::path::Path::new(src)).map(|(how, opened)| eprintln!("indd: {how}; catatan: {}", opened["warnings"])).map_err(|e| e.to_string())
        } else {
            s.execute("file.openIdml", &serde_json::json!({ "path": src })).map(|v| eprintln!("IDML: {}", v["warnings"])).map_err(|e| e.to_string())
        };
        if let Err(e) = opened {
            eprintln!("buka: {e}");
            return std::process::ExitCode::FAILURE;
        }
        if std::env::var("PUBLIKASI_PERIKSA").is_ok() {
            let o = proof::Options { english: true, ..Default::default() };
            let found = proof::check(&mut s, o);
            eprintln!("Periksa: {} temuan", found.len());
            for c in proof::Category::ALL {
                let n = found.iter().filter(|i| i.category == c).count();
                if n > 0 {
                    eprintln!("  {}: {n}", c.label());
                }
            }
            for i in found.iter().take(25) {
                eprintln!("  hlm {:>4} · {} · \"{}\"", i.page, i.message, i.found.replace(['\n', '\t'], " "));
            }
        }
        let command = if out.to_ascii_lowercase().ends_with(".pubstat") { "file.saveAs" } else { "file.exportPdf" };
        if let Err(e) = s.execute(command, &serde_json::json!({ "path": out })) {
            eprintln!("ekspor: {e}");
            return std::process::ExitCode::FAILURE;
        }
        return std::process::ExitCode::SUCCESS;
    }
    if args.first().map(String::as_str) == Some("--buat") {
        return buat(&args[1..]);
    }
    let files: Vec<PathBuf> = args.iter().filter(|a| !a.starts_with('-')).map(PathBuf::from).collect();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Pusaka Studio")
            .with_icon(std::sync::Arc::new(logo::window_icon()))
            .with_app_id("id.publikasi.studio")
            .with_inner_size([1480.0, 920.0])
            .with_min_inner_size([1000.0, 640.0])
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
            .with_drag_and_drop(true),
        ..Default::default()
    };
    match eframe::run_native("Pusaka Studio", options, Box::new(move |cc| Ok(Box::new(app::Studio::new(&cc.egui_ctx, files))))) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Pusaka Studio: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// `publikasi-studio --buat <id-layout> <judul> [berkas.pdf]`: susun publikasi tanpa jendela,
/// simpan ke folder dokumen (dan PDF bila diminta). ISSN/katalog dari `PUBLIKASI_ISSN`,
/// `PUBLIKASI_KATALOG`, `PUBLIKASI_NOMOR`.
fn buat(args: &[String]) -> std::process::ExitCode {
    let (Some(id), Some(title)) = (args.first(), args.get(1)) else {
        eprintln!("pemakaian: publikasi-studio --buat <id-layout> <judul> [berkas.pdf]");
        eprintln!("id-layout: {}", bps_pedoman::TEMPLATES.iter().map(|t| t.id).collect::<Vec<_>>().join(", "));
        return std::process::ExitCode::FAILURE;
    };
    let Some(t) = bps_pedoman::template(id) else {
        eprintln!("Layout tidak dikenal: {id}");
        return std::process::ExitCode::FAILURE;
    };
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let identity = bps_pedoman::Identity {
        title: title.clone(),
        volume: std::env::var("PUBLIKASI_VOLUME").unwrap_or_else(|_| "1".into()),
        year: bps_pedoman::current_year().to_string(),
        issn: env("PUBLIKASI_ISSN"),
        catalog_no: env("PUBLIKASI_KATALOG"),
        publication_no: env("PUBLIKASI_NOMOR"),
        region: env("PUBLIKASI_WILAYAH"),
        city: env("PUBLIKASI_KOTA"),
        signer: env("PUBLIKASI_KEPALA"),
        ..Default::default()
    };
    let mut s = tataletak_engine::Session::new();
    match bps::create(&mut s, t, &identity, &t.layout()) {
        Ok(warn) => {
            for w in warn {
                eprintln!("catatan: {w}");
            }
        }
        Err(e) => {
            eprintln!("{e}");
            return std::process::ExitCode::FAILURE;
        }
    }
    if std::env::var("PUBLIKASI_KET").as_deref() == Ok("sebaris") {
        let cfg = captions::Settings { two_level: false, layout: captions::Layout::Inline, ..Default::default() };
        captions::save(&mut s, &cfg);
    }
    if let Ok(n) = std::env::var("PUBLIKASI_NASKAH") {
        let target = s.active().and_then(|st| st.doc.stories.iter().find(|(_, x)| x.text.contains("Latar Belakang")).map(|(id, x)| (id.0, x.text.len())));
        if let Some((story, end)) = target {
            let _ = s.execute("text.select", &serde_json::json!({ "story": story, "anchor": end, "focus": end }));
            let para = "\nPembangunan daerah memerlukan data statistik yang akurat, mutakhir, dan mudah diakses oleh semua pihak sebagai dasar perencanaan dan evaluasi kebijakan.";
            let _ = s.execute("text.insert", &serde_json::json!({ "text": para.repeat(n.parse().unwrap_or(12)), "raw": true }));
            let _ = s.execute("edit.deselectAll", &serde_json::json!({}));
        }
    }
    // Uji: komponen tabel dan gambar di halaman bab pertama, di bawah judul subbab.
    let bab_spot = s.active().and_then(|st| {
        let (si, it) = st.doc.spreads.iter().enumerate().flat_map(|(si, sp)| sp.items.iter().map(move |it| (si, it))).find(|(_, it)| it.text_frame().is_some_and(|tf| st.doc.stories.get(&tf.story).is_some_and(|x| x.text.contains("Latar Belakang"))))?;
        let b = it.bounds();
        let page = st.doc.spreads[si].pages.iter().find(|p| b.center().x >= p.x && b.center().x < p.x + p.width)?.clone();
        Some(components::Spot { spread: si, page, y: b.y0 + 110.0 })
    });
    if let (Ok(v), Some(sp)) = (std::env::var("PUBLIKASI_TABEL"), bab_spot.as_ref()) {
        let spec = match v.as_str() {
            "prov" => bpstable::Spec { preset: bpstable::StubPreset::Provinces, stub: "Provinsi".into(), total_row: true, two_level: true, groups: vec![3, 4], ..Default::default() },
            "kab" => bpstable::Spec { preset: bpstable::StubPreset::Regencies("35".into()), total_row: true, ..Default::default() },
            _ => bpstable::Spec { two_level: v == "2", ..Default::default() },
        };
        match components::insert_table_at(&mut s, sp, &spec) {
            Ok(m) => eprintln!("{m}"),
            Err(e) => eprintln!("tabel: {e}"),
        }
    }
    if let (Ok(img), Some(sp)) = (std::env::var("PUBLIKASI_GAMBAR"), bab_spot.as_ref()) {
        let sp = components::Spot { y: sp.y + 230.0, page: sp.page.clone(), spread: sp.spread };
        match components::insert_figure_at(&mut s, &sp, &img, &captions::Figure::default()) {
            Ok(m) => eprintln!("{m}"),
            Err(e) => eprintln!("gambar: {e}"),
        }
    }
    if let Ok(pg) = std::env::var("PUBLIKASI_UJI_INDUK_A")
        && let Ok(pg) = pg.parse::<usize>()
    {
        let _ = s.execute("layout.pages.applyParent", &serde_json::json!({ "pages": [pg], "parent": "A" }));
    }
    if let Ok(v) = std::env::var("PUBLIKASI_FOLIO")
        && let Some(p) = v.parse::<usize>().ok().and_then(|i| folio::Preset::ALL.get(i))
        && let Err(e) = folio::apply(&mut s, *p)
    {
        eprintln!("folio: {e}");
    }
    match lists::update_all(&mut s) {
        Ok(m) => eprintln!("{m}"),
        Err(e) => eprintln!("daftar: {e}"),
    }
    bps::update_page_count(&mut s);
    if let Ok(m) = std::env::var("PUBLIKASI_DESAIN")
        && let Some(motif) = design::Motif::ALL.iter().find(|x| format!("{x:?}").eq_ignore_ascii_case(&m))
    {
        let d = design::Design { motif: *motif, kosong: true, ..Default::default() };
        match design::apply_to(&mut s, &d) {
            Ok(m) => eprintln!("{m}"),
            Err(e) => eprintln!("desain: {e}"),
        }
    }
    let path = paths::documents_dir().join(format!("{title}.pubstat"));
    if let Err(e) = s.execute("file.saveAs", &serde_json::json!({ "path": path.to_string_lossy() })) {
        eprintln!("simpan: {e}");
        return std::process::ExitCode::FAILURE;
    }
    println!("{}", path.display());
    if let Some(pdf) = args.get(2) {
        match s.execute("file.exportPdf", &serde_json::json!({ "path": pdf })) {
            Ok(_) => println!("{pdf}"),
            Err(e) => eprintln!("PDF: {e}"),
        }
    }
    std::process::ExitCode::SUCCESS
}
