//! Pubstat Studio — aplikasi tata letak publikasi BPS.
//!
//! Satu jendela: bilah menu, bilah kontrol kontekstual, kotak alat, kanvas spread, panel per
//! fungsi (Halaman, Teks, Gaya, Tabel, Objek, Warna, Publikasi) dan bilah status. Mesin tata
//! letak (model dokumen, penyusun teks, render, PDF/IDML/DOCX) bekerja di balik layar.
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod audit_tests;
mod bps;
mod bpstable;
mod canvas;
mod captions;
mod components;
mod controlbar;
mod design;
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
mod proof;
mod regions;
mod selinfo;
mod tabs;
mod theme;
mod tools;
mod units;

use std::path::PathBuf;

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    fonts::register();
    if args.first().map(String::as_str) == Some("--uji-idml") {
        // Uji: buka IDML lalu ekspor PDF (diagnosis impor).
        fonts::register();
        let (Some(src), Some(out)) = (args.get(1), args.get(2)) else { return std::process::ExitCode::FAILURE };
        let mut s = tataletak_engine::Session::new();
        if let Err(e) = s.execute("file.openIdml", &serde_json::json!({ "path": src })) {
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
        if let Err(e) = s.execute("file.exportPdf", &serde_json::json!({ "path": out })) {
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
            .with_title("Pubstat Studio")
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
    match eframe::run_native("Pubstat Studio", options, Box::new(move |cc| Ok(Box::new(app::Studio::new(&cc.egui_ctx, files))))) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Pubstat Studio: {e}");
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
