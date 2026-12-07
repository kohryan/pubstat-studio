//! Tabel: sisip, baris & kolom, sel, struktur, konversi. Tombol aktif sesuai posisi kursor.

use egui::Ui;
use serde_json::json;

use crate::app::Studio;
use crate::icons::Icon;
use crate::kit::{self, Seg};

thread_local! {
    static SPEC: std::cell::RefCell<crate::bpstable::Spec> = std::cell::RefCell::new(crate::bpstable::Spec::default());
}

pub fn show(app: &mut Studio, ui: &mut Ui) {
    let (has_caret, in_table) = app
        .session
        .active()
        .map(|d| {
            let t = d.selection.text;
            (t.is_some(), d.selection.cells.is_some() || t.and_then(|t| t.cell).is_some())
        })
        .unwrap_or((false, false));

    caption_settings(app, ui, crate::captions::Kind::Table);

    kit::card(ui, "Tabel BPS baru", Some(Icon::Table), |ui| {
        kit::hint(ui, "Sesuai pedoman 4.4.2: nomor & judul tabel, judul kolom, nomor kolom (1)(2)…, isi, sumber.");
        ui.add_space(6.0);
        SPEC.with(|cell| {
            let spec = &mut *cell.borrow_mut();
            spec_form(ui, spec, "tbl-bps");
            ui.add_space(8.0);
            let btn = egui::Button::new(egui::RichText::new("Sisipkan tabel BPS").strong().family(crate::theme::bold()).color(egui::Color32::WHITE)).fill(crate::theme::ACCENT).min_size(egui::vec2(ui.available_width(), 30.0)).corner_radius(2);
            if ui.add_enabled(app.session.active().is_some(), btn).on_hover_text("Di titik sisip teks; tanpa titik sisip, dibuat bingkai teks baru di halaman yang tampil").clicked() {
                // Panel Tabel selalu tabel isi; lampiran lewat panel/menu Lampiran.
                let spec = crate::bpstable::Spec { appendix: false, ..spec.clone() };
                crate::bpstable::insert(app, &spec);
            }
        });
        if !has_caret {
            ui.add_space(4.0);
            kit::hint(ui, "Tip: klik dulu di dalam teks (alat T) agar tabel muncul tepat di posisi itu.");
        }
    });

    kit::card(ui, "Warna tabel BPS", Some(Icon::Swatch), |ui| {
        kit::hint(ui, "Mengubah warna di sini mengubah semua tabel BPS di dokumen.");
        ui.add_space(4.0);
        kit::grid(ui, "tbl-colors", |ui| {
            for (name, _, label) in crate::bpstable::SWATCHES {
                kit::label(ui, label);
                let mut rgb = crate::bpstable::swatch_color(&app.session, name).unwrap_or_else(|| crate::bpstable::default_color(name));
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    crate::bpstable::set_color(app, name, rgb);
                }
                ui.end_row();
            }
        });
        ui.add_space(4.0);
        kit::hint(ui, "Warna satu sel saja: pilih selnya, lalu klik swatch di panel Warna.");
    });

    kit::card(ui, "Baris & kolom", Some(Icon::RowAdd), |ui| {
        if !in_table {
            kit::hint(ui, "Klik di dalam sel tabel untuk mengubah baris, kolom, dan sel.");
        }
        let mut act = |ui: &mut Ui, icon: Icon, text: &str, id: &str| {
            if kit::action(ui, icon, text, text, in_table).clicked() {
                app.run(id, json!({}));
            }
            ui.add_space(3.0);
        };
        act(ui, Icon::RowAdd, "Baris di atas", "table.insertRowAbove");
        act(ui, Icon::RowAdd, "Baris di bawah", "table.insertRowBelow");
        act(ui, Icon::ColAdd, "Kolom di kiri", "table.insertColumnLeft");
        act(ui, Icon::ColAdd, "Kolom di kanan", "table.insertColumnRight");
        act(ui, Icon::Trash, "Hapus baris", "table.deleteRow");
        act(ui, Icon::Trash, "Hapus kolom", "table.deleteColumn");
    });

    kit::card(ui, "Sel & struktur", Some(Icon::Merge), |ui| {
        let mut act = |ui: &mut Ui, icon: Icon, text: &str, tip: &str, id: &str| {
            if kit::action(ui, icon, text, tip, in_table).clicked() {
                app.run(id, json!({}));
            }
            ui.add_space(3.0);
        };
        act(ui, Icon::Merge, "Gabungkan sel", "Gabungkan sel yang dipilih", "table.merge");
        act(ui, Icon::Split, "Pisah sel mendatar", "Bagi sel menjadi dua baris", "table.splitHorizontally");
        act(ui, Icon::Split, "Pisah sel tegak", "Bagi sel menjadi dua kolom", "table.splitVertically");
        act(ui, Icon::Table, "Jadikan judul kolom", "Baris berulang di setiap halaman", "table.convertRowsToHeader");
        act(ui, Icon::Table, "Jadikan baris isi", "", "table.convertRowsToBody");
        act(ui, Icon::Trash, "Hapus tabel", "", "table.delete");
    });

    kit::card(ui, "Konversi", Some(Icon::Text), |ui| {
        if kit::action(ui, Icon::Table, "Teks terpilih → tabel", "Tab memisahkan kolom, paragraf memisahkan baris", has_caret).clicked() {
            app.run("table.convertFromText", json!({}));
        }
        ui.add_space(3.0);
        if kit::action(ui, Icon::Text, "Tabel → teks", "", in_table).clicked() {
            app.run("table.convertToText", json!({}));
        }
    });
}

/// Spesifikasi tabel BPS yang sedang diatur di panel (dipakai tombol Tabel di kotak alat).
pub fn current_spec() -> crate::bpstable::Spec {
    SPEC.with(|c| crate::bpstable::Spec { appendix: false, ..c.borrow().clone() })
}

/// Pengaturan nomor, judul, dan sumber — hanya opsi yang relevan untuk `kind` (tabel atau
/// gambar). Penomoran dan letak nomor dipakai bersama agar konsisten sepanjang buku.
pub fn caption_settings(app: &mut Studio, ui: &mut Ui, kind: crate::captions::Kind) {
    use crate::captions::{self, Kind, Layout};
    let Some(_) = app.session.active() else { return };
    let mut cfg = captions::load(&app.session);
    let before = cfg.clone();
    let word = kind.word();
    let (title, pedoman) = match kind {
        Kind::Table | Kind::Appendix => ("Nomor, judul & sumber tabel", "pedoman 4.4.2"),
        Kind::Figure => ("Nomor, judul & sumber gambar", "pedoman 4.4.3"),
    };
    kit::card(ui, title, Some(Icon::Text), |ui| {
        kit::hint(ui, &format!("Berlaku untuk setiap {} baru ({pedoman}).", word.to_lowercase()));
        ui.add_space(4.0);
        kit::grid(ui, &format!("cap-set-{word}"), |ui| {
            kit::label(ui, "Penomoran");
            if let Some(i) = kit::segmented(ui, &[(Seg::Text("1 level"), "1, 2, … urut dari awal buku", !cfg.two_level), (Seg::Text("2 level"), "2.1 = bab 2, urutan 1", cfg.two_level)]) {
                cfg.two_level = i == 1;
            }
            ui.end_row();
            kit::label(ui, "Letak nomor");
            egui::ComboBox::from_id_salt(format!("cap-layout-{word}")).selected_text(cfg.layout.label()).width(kit::field_w(ui)).show_ui(ui, |ui| {
                for l in Layout::ALL {
                    if ui.selectable_label(cfg.layout == l, l.label()).on_hover_text(l.tip()).clicked() {
                        cfg.layout = l;
                    }
                }
            });
            ui.end_row();
            if kind == Kind::Figure {
                kit::label(ui, "Letak judul");
                if let Some(i) = kit::segmented(ui, &[(Seg::Text("Di bawah"), "Di bawah gambar; catatan & sumber sebelum judul", cfg.figure_title_below), (Seg::Text("Di atas"), "Di atas gambar", !cfg.figure_title_below)]) {
                    cfg.figure_title_below = i == 0;
                }
                ui.end_row();
            }
            kit::label(ui, "Sumber otomatis");
            match kind {
                Kind::Table | Kind::Appendix => ui.checkbox(&mut cfg.table_source, "Di bawah tabel"),
                Kind::Figure => ui.checkbox(&mut cfg.figure_source, "Di bawah gambar"),
            };
            ui.end_row();
            kit::label(ui, "Sumber bawaan");
            ui.add(egui::TextEdit::multiline(&mut cfg.default_source).desired_rows(2).desired_width(kit::field_w(ui)));
            ui.end_row();
        });
        let n = if cfg.two_level { "2.1" } else { "1" };
        let preview = match cfg.layout {
            Layout::Inline => format!("{word} {n}  Judul {word} …"),
            _ => format!("{word} {n}\nJudul {word} …"),
        };
        ui.add_space(4.0);
        ui.label(egui::RichText::new(preview).size(11.5).color(crate::theme::TEXT_DIM));
        kit::hint(ui, "Penomoran & letak nomor sama untuk tabel dan gambar. Baris Sumber bisa dihapus seperti teks biasa.");
    });
    if cfg != before {
        captions::save(&mut app.session, &cfg);
    }
}

/// Formulir tabel BPS (dipakai panel Tabel dan dialog Tabel › Tabel BPS baru).
pub fn spec_form(ui: &mut Ui, spec: &mut crate::bpstable::Spec, id: &str) {
    use crate::bpstable::StubPreset;
    kit::grid(ui, id, |ui| {
        kit::label(ui, if spec.appendix { "Judul lampiran" } else { "Judul tabel" });
        ui.add(egui::TextEdit::multiline(&mut spec.title).desired_rows(2).desired_width(kit::field_w(ui)));
        ui.end_row();

        // --- Baris (stub)
        kit::label(ui, "Isi stub");
        let current = match &spec.preset {
            StubPreset::Custom => "Isian bebas".to_string(),
            StubPreset::Provinces => "Provinsi (38)".to_string(),
            StubPreset::Regencies(_) => "Kabupaten/Kota".to_string(),
        };
        egui::ComboBox::from_id_salt(format!("{id}-preset")).selected_text(current).width(kit::field_w(ui)).show_ui(ui, |ui| {
            if ui.selectable_label(spec.preset == StubPreset::Custom, "Isian bebas").clicked() {
                spec.preset = StubPreset::Custom;
            }
            if ui.selectable_label(spec.preset == StubPreset::Provinces, "Provinsi (Aceh … Papua Pegunungan)").clicked() {
                spec.preset = StubPreset::Provinces;
                spec.stub = "Provinsi".into();
                spec.total_row = true;
            }
            if ui.selectable_label(matches!(spec.preset, StubPreset::Regencies(_)), "Kabupaten/Kota satu provinsi").clicked() {
                spec.preset = StubPreset::Regencies("35".into());
                spec.stub = "Kabupaten/Kota".into();
                spec.total_row = true;
            }
        });
        ui.end_row();
        if let StubPreset::Regencies(code) = &mut spec.preset {
            kit::label(ui, "Provinsi");
            let name = crate::regions::PROVINCES.iter().find(|(c, _)| c == code).map_or("", |(_, n)| *n);
            egui::ComboBox::from_id_salt(format!("{id}-prov")).selected_text(format!("{code} {name}")).width(kit::field_w(ui)).height(360.0).show_ui(ui, |ui| {
                for (c, n) in crate::regions::PROVINCES {
                    if ui.selectable_label(code == c, format!("{c}  {n}")).clicked() {
                        *code = c.to_string();
                    }
                }
            });
            ui.end_row();
        }
        kit::label(ui, "Judul stub");
        ui.add(egui::TextEdit::singleline(&mut spec.stub).desired_width(kit::field_w(ui)));
        ui.end_row();
        if spec.preset == StubPreset::Custom {
            let mut r = spec.rows as f64;
            kit::label(ui, "Baris data");
            if kit::num(ui, &mut r, "", 1.0..=500.0, 0.1) {
                spec.rows = r.round() as u32;
            }
            ui.end_row();
        } else {
            kit::label(ui, "Baris data");
            ui.label(egui::RichText::new(format!("{} wilayah, urut kode BPS", spec.stub_rows().len())).color(crate::theme::TEXT_DIM));
            ui.end_row();
        }
        if matches!(spec.preset, StubPreset::Regencies(_)) {
            kit::label(ui, "Nama wilayah");
            ui.checkbox(&mut spec.admin_names, "Administratif (Kabupaten Pacitan, Kota Batu)");
            ui.end_row();
        }
        kit::label(ui, "Baris jumlah");
        let total = match &spec.preset {
            StubPreset::Provinces => "Indonesia".to_string(),
            StubPreset::Regencies(_) | StubPreset::Custom => spec.total_label().unwrap_or_else(|| {
                let mut s2 = spec.clone();
                s2.total_row = true;
                s2.total_label().unwrap_or_default()
            }),
        };
        ui.checkbox(&mut spec.total_row, format!("Tambahkan \"{total}\""));
        ui.end_row();

        // --- Kolom
        kit::label(ui, "Judul kolom");
        if let Some(i) = kit::segmented(ui, &[(Seg::Text("1 tingkat"), "Satu baris judul kolom", !spec.two_level), (Seg::Text("Dengan subjudul"), "Judul kolom + subjudul, dipisah garis horizontal", spec.two_level)]) {
            spec.two_level = i == 1;
        }
        ui.end_row();
        if spec.two_level {
            kit::label(ui, "Jumlah judul");
            let mut n = spec.groups.len() as f64;
            if kit::num(ui, &mut n, "", 1.0..=10.0, 0.05) {
                let n = n.round().max(1.0) as usize;
                let last = spec.groups.last().copied().unwrap_or(2);
                spec.groups.resize(n, last);
            }
            ui.end_row();
            kit::label(ui, "Subjudul");
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Semua:").size(11.5).color(crate::theme::TEXT_DIM));
                    for k in [2u32, 3, 4] {
                        if ui.small_button(format!("{k}")).on_hover_text(format!("{k} subjudul untuk setiap judul kolom")).clicked() {
                            spec.groups.iter_mut().for_each(|g| *g = k);
                        }
                    }
                });
                for (i, g) in spec.groups.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("Judul {}", i + 1)).size(11.5));
                        let mut v = *g as f64;
                        if kit::int(ui, &mut v, "sub", 1.0..=12.0, 70.0) {
                            *g = v.round().max(1.0) as u32;
                        }
                    });
                }
            });
            ui.end_row();
        } else {
            let mut c = spec.cols as f64;
            kit::label(ui, "Kolom data");
            if kit::num(ui, &mut c, "", 1.0..=40.0, 0.05) {
                spec.cols = c.round() as u32;
            }
            ui.end_row();
        }

        // --- Tampilan & keterangan
        kit::label(ui, "Gaya");
        if let Some(i) = kit::segmented(ui, &[(Seg::Text("Berwarna"), "Judul kolom, nomor kolom, dan isi dibedakan warna", spec.colored), (Seg::Text("Bergaris"), "Hitam-putih: garis di atas judul kolom, pengapit nomor kolom, dan di bawah tabel", !spec.colored)]) {
            spec.colored = i == 0;
        }
        ui.end_row();
        if spec.colored {
            kit::label(ui, "Baris selang");
            ui.checkbox(&mut spec.zebra, "Warna baris berselang");
            ui.end_row();
        }
        kit::label(ui, "Catatan");
        ui.add(egui::TextEdit::singleline(&mut spec.note).hint_text("opsional").desired_width(kit::field_w(ui)));
        ui.end_row();
        kit::label(ui, "Sumber");
        ui.add(egui::TextEdit::multiline(&mut spec.source).hint_text("kosong = sumber bawaan").desired_rows(2).desired_width(kit::field_w(ui)));
        ui.end_row();
    });
}

thread_local! {
    static DIALOG: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Buka dialog Tabel BPS baru (menu Tabel).
pub fn open_dialog() {
    DIALOG.with(|d| d.set(true));
}

/// Dialog Tabel BPS baru: preset wilayah, kolom, subjudul, gaya, lalu sisipkan.
pub fn dialog(app: &mut Studio, ctx: &egui::Context) {
    if !DIALOG.with(|d| d.get()) {
        return;
    }
    let mut open = true;
    let mut insert = false;
    egui::Window::new("Tabel BPS baru")
        .collapsible(false)
        .resizable(false)
        .default_width(420.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .open(&mut open)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| {
                SPEC.with(|cell| spec_form(ui, &mut cell.borrow_mut(), "tbl-dlg"));
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let btn = egui::Button::new(egui::RichText::new("Sisipkan tabel").strong().family(crate::theme::bold()).color(egui::Color32::WHITE)).fill(crate::theme::ACCENT).min_size(egui::vec2(140.0, 30.0)).corner_radius(2);
                if ui.add(btn).clicked() {
                    insert = true;
                }
                if ui.button("Batal").clicked() {
                    DIALOG.with(|d| d.set(false));
                }
            });
        });
    if !open {
        DIALOG.with(|d| d.set(false));
    }
    if insert {
        DIALOG.with(|d| d.set(false));
        let spec = crate::bpstable::Spec { appendix: false, ..current_spec() };
        crate::bpstable::insert(app, &spec);
        app.panel = crate::panels::Panel::Table;
    }
}
