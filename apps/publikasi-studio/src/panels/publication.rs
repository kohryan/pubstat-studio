//! Publikasi BPS: identitas (variabel teks), kover & pembatas bab dari gambar, cek pedoman,
//! daftar isi, preflight, ekspor.

use egui::Ui;
use serde_json::{Value, json};

use crate::app::Studio;
use crate::bps::{self, Cover};
use crate::icons::{self, Icon};
use crate::kit;
use crate::theme;

thread_local! {
    static PREFLIGHT: std::cell::RefCell<Option<Vec<(String, String)>>> = const { std::cell::RefCell::new(None) };
}

pub fn show(app: &mut Studio, ui: &mut Ui) {
    kit::card(ui, "Identitas publikasi", Some(Icon::Publication), |ui| {
        kit::hint(ui, "Dipakai untuk halaman katalog, ISSN pojok kanan atas, dan running title — bukan untuk kover.");
        ui.add_space(4.0);
        let id = &mut app.identity;
        let mut changed = false;
        kit::grid(ui, "pub-id", |ui| {
            for (label, v) in [
                ("Judul", &mut id.title),
                ("Volume", &mut id.volume),
                ("Tahun volume", &mut id.year),
                ("Nomor katalog", &mut id.catalog_no),
                ("ISSN", &mut id.issn),
                ("Nomor publikasi", &mut id.publication_no),
                ("Wilayah BPS", &mut id.region),
                ("Kota pengantar", &mut id.city),
                ("Penanda tangan", &mut id.signer),
                ("Jabatan", &mut id.signer_title),
            ] {
                kit::label(ui, label);
                changed |= ui.add(egui::TextEdit::singleline(v).desired_width(kit::field_w(ui))).lost_focus();
                ui.end_row();
            }
        });
        if changed {
            let id = app.identity.clone();
            app.status = Some(match bps::define_identity(&mut app.session, &id) {
                Ok(()) => (true, "Identitas diperbarui di seluruh dokumen.".into()),
                Err(e) => (false, e),
            });
        }
    });

    kit::card(ui, "Kover & pembatas bab", Some(Icon::Cover), |ui| {
        kit::hint(ui, "Gambar dibuat di luar aplikasi, lalu diimpor penuh satu halaman sampai bleed.");
        ui.add_space(4.0);
        for (cover, label, tip) in [
            (Cover::Front, "Impor kover depan", "Halaman 1"),
            (Cover::Inner, "Impor kover dalam", "Halaman judul utama"),
            (Cover::Back, "Impor kover belakang", "Halaman terakhir"),
        ] {
            if kit::action(ui, Icon::Cover, label, tip, true).clicked() {
                bps::import_cover(app, cover);
            }
            ui.add_space(3.0);
        }
        if kit::action(ui, Icon::Divider, "Sisipkan pembatas bab", "Sebelum halaman yang tampil di tengah kanvas; halaman ganjil, tanpa nomor & running title", true).clicked() {
            bps::insert_divider(app);
        }
    });

    kit::card(ui, "Cek pedoman", Some(Icon::Check), |ui| {
        let Some(st) = app.session.active() else { return };
        let doc = &st.doc;
        let Some(p) = doc.spreads.first().and_then(|s| s.pages.first()) else { return };
        let mm = |v: f64| (v / 72.0 * 25.4) as f32;
        let layout = bps_pedoman::PageLayout {
            margins: bps_pedoman::Margins { top: mm(p.margins.top), bottom: mm(p.margins.bottom), inside: mm(p.margins.inside), outside: mm(p.margins.outside) },
            facing_pages: doc.settings.facing_pages,
            ..bps_pedoman::PageLayout::default()
        };
        let mut checks = bps_pedoman::layout_checks(&layout, true);
        if doc.settings.facing_pages {
            let n = doc.page_count();
            checks.push(if n % 2 == 1 {
                bps_pedoman::Check { level: bps_pedoman::Level::Warn, text: format!("Jumlah halaman {n} (ganjil); buku harus genap."), reference: "4.1.2" }
            } else {
                bps_pedoman::Check { level: bps_pedoman::Level::Ok, text: format!("Jumlah halaman {n}, genap."), reference: "4.1.2" }
            });
        }
        if app.identity.catalog_no.trim().is_empty() {
            checks.push(bps_pedoman::Check { level: bps_pedoman::Level::Warn, text: "Nomor katalog belum diisi.".into(), reference: "3.2" });
        }
        checks.extend(bps_pedoman::identity_checks(&app.identity, bps_pedoman::current_year(), true));
        checks.sort_by_key(|c| c.level);
        for c in checks {
            ui.horizontal_wrapped(|ui| {
                let (icon, color) = match c.level {
                    bps_pedoman::Level::Ok => (Icon::Check, theme::OK),
                    bps_pedoman::Level::Error => (Icon::Warn, theme::ERR),
                    bps_pedoman::Level::Warn => (Icon::Warn, theme::WARN),
                    bps_pedoman::Level::Info => (Icon::Info, theme::TEXT_DIM),
                };
                icons::small(ui, icon, color);
                ui.label(egui::RichText::new(format!("{}  ·  {}", c.text, c.reference)).size(12.0));
            });
        }
    });

    kit::card(ui, "Periksa & ekspor", Some(Icon::Export), |ui| {
        if kit::action(ui, Icon::Styles, "Perbarui daftar isi, tabel & gambar", "Juga otomatis saat menyimpan, mengekspor PDF, dan menyisipkan tabel/gambar", true).clicked() {
            let r = crate::lists::update_all(&mut app.session);
            app.status = Some(match r { Ok(m) => (true, m), Err(e) => (false, e) });
        }
        ui.add_space(3.0);
        if kit::action(ui, Icon::Check, "Jalankan preflight", "Gambar resolusi rendah, font hilang, teks meluap, tautan rusak", true).clicked() {
            let list = app
                .run("preflight.run", json!({ "minPpi": 300 }))
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
                .iter()
                .map(|i: &Value| {
                    (i.get("severity").and_then(Value::as_str).unwrap_or("info").to_string(), i.get("message").and_then(Value::as_str).unwrap_or_default().to_string())
                })
                .collect();
            PREFLIGHT.with(|p| *p.borrow_mut() = Some(list));
        }
        ui.add_space(3.0);
        if kit::action(ui, Icon::Export, "Ekspor PDF…", "⌘E", true).clicked() {
            app.export_pdf();
        }
        PREFLIGHT.with(|p| {
            if let Some(list) = &*p.borrow() {
                ui.add_space(6.0);
                if list.is_empty() {
                    ui.horizontal(|ui| {
                        icons::small(ui, Icon::Check, theme::OK);
                        ui.label("Tidak ada masalah preflight.");
                    });
                }
                for (sev, msg) in list.iter().take(40) {
                    ui.horizontal_wrapped(|ui| {
                        icons::small(ui, Icon::Warn, if sev == "error" { theme::ERR } else { theme::WARN });
                        ui.label(egui::RichText::new(msg).size(12.0));
                    });
                }
            }
        });
    });
}
