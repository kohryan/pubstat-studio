//! Bilah menu: perintah mesin dikelompokkan per fungsi dengan nama berbahasa Indonesia.

use egui::Ui;
use serde_json::{Value, json};

use crate::app::Studio;
use crate::panels::Panel;

/// Label Indonesia untuk perintah yang sering muncul di pesan status.
pub fn label_of(id: &str) -> String {
    let known: &[(&str, &str)] = &[
        ("file.open", "Buka"),
        ("file.save", "Simpan"),
        ("file.saveAs", "Simpan sebagai"),
        ("file.exportPdf", "Ekspor PDF"),
        ("file.place", "Tempatkan"),
        ("file.new", "Dokumen baru"),
        ("text.insert", "Ketik"),
        ("table.insert", "Sisipkan tabel"),
        ("edit.undo", "Urungkan"),
        ("edit.redo", "Ulangi"),
        ("edit.clear", "Hapus"),
        ("type.char", "Format karakter"),
        ("type.para", "Format paragraf"),
    ];
    known.iter().find(|(k, _)| *k == id).map(|(_, v)| v.to_string()).unwrap_or_else(|| id.to_string())
}

pub fn tool_label(id: &str) -> &'static str {
    crate::tools::TOOLS.iter().find(|t| t.0 == id).map(|t| t.2).unwrap_or("Lainnya")
}

fn item(ui: &mut Ui, label: &str, key: &str) -> bool {
    let text = label.to_string();
    ui.add(egui::Button::new(text).shortcut_text(key).frame(false).min_size(egui::vec2(220.0, 0.0))).clicked()
}

/// Item menu yang menjalankan satu perintah mesin.
fn cmd(app: &mut Studio, ui: &mut Ui, label: &str, key: &str, id: &str, params: Value) {
    if item(ui, label, key) {
        app.run(id, params);
        ui.close();
    }
}

pub fn menu_bar(app: &mut Studio, ui: &mut Ui) {
    egui::MenuBar::new().ui(ui, |ui| {
        ui.menu_button(egui::RichText::new("Berkas").color(crate::theme::TEXT), |ui| {
            if item(ui, "Publikasi baru…", "⌘N") {
                app.home.open_new();
                ui.close();
            }
            if item(ui, "Buka…", "⌘O") {
                if let Some(p) = rfd::FileDialog::new().add_filter("Publikasi", crate::app::OPEN_FILE_EXTENSIONS).pick_file() {
                    app.open(&p);
                }
                ui.close();
            }
            ui.separator();
            if item(ui, "Buku baru…", "") {
                crate::bookui::new_book(app);
                ui.close();
            }
            if item(ui, "Buka buku… (.pubbook, .indb)", "") {
                crate::bookui::pick_and_open(app);
                ui.close();
            }
            if app.session.book.is_some() && item(ui, "Tampilkan panel Buku", "") {
                app.book.shown = true;
                app.book.expand = Some(true);
                ui.close();
            }
            ui.separator();
            if item(ui, "Simpan", "⌘S") {
                app.save(false);
                ui.close();
            }
            if item(ui, "Simpan sebagai…", "⇧⌘S") {
                app.save(true);
                ui.close();
            }
            ui.separator();
            if item(ui, "Impor gambar…", "⌘D") {
                app.panel = Panel::Image;
                app.place_image();
                ui.close();
            }
            if item(ui, "Ekspor PDF…", "⌘E") {
                app.export_pdf();
                ui.close();
            }
            if item(ui, "Ekspor Word (.docx)…", "") {
                app.export_docx();
                ui.close();
            }
            ui.separator();
            cmd(app, ui, "Pengaturan dokumen…", "", "layout.documentSetup", json!({}));
            if item(ui, "Tutup dokumen", "⌘W") {
                crate::tabs::close_active(app);
                ui.close();
            }
            ui.separator();
            if item(ui, "Tentang Pusaka Studio & yang baru…", "") {
                crate::welcome::open(ui.ctx());
                ui.close();
            }
        });
        ui.menu_button(egui::RichText::new("Edit").color(crate::theme::TEXT), |ui| {
            cmd(app, ui, "Urungkan", "⌘Z", "edit.undo", json!({}));
            cmd(app, ui, "Ulangi", "⇧⌘Z", "edit.redo", json!({}));
            ui.separator();
            if item(ui, "Potong", "⌘X") {
                app.copy(ui.ctx(), true);
                ui.close();
            }
            if item(ui, "Salin", "⌘C") {
                app.copy(ui.ctx(), false);
                ui.close();
            }
            if item(ui, "Tempel", "⌘V") {
                app.request_paste(ui.ctx());
                ui.close();
            }
            cmd(app, ui, "Tempel di tempat", "", "edit.pasteInPlace", json!({}));
            cmd(app, ui, "Duplikat", "", "edit.duplicate", json!({}));
            cmd(app, ui, "Hapus", "⌫", "edit.clear", json!({}));
            ui.separator();
            cmd(app, ui, "Pilih semua", "⌘A", "edit.selectAll", json!({}));
            cmd(app, ui, "Batal pilih", "⇧⌘A", "edit.deselectAll", json!({}));
        });
        ui.menu_button(egui::RichText::new("Teks").color(crate::theme::TEXT), |ui| {
            if item(ui, "Karakter & paragraf…", "") {
                app.panel = Panel::Text;
                ui.close();
            }
            if item(ui, "Gaya paragraf & karakter…", "") {
                app.panel = Panel::Styles;
                ui.close();
            }
            ui.separator();
            cmd(app, ui, "Huruf kapital semua", "", "type.allCaps", json!({}));
            cmd(app, ui, "Garis bawah", "", "type.underline", json!({}));
            cmd(app, ui, "Perbesar huruf", "⇧⌘>", "type.sizeUp", json!({}));
            cmd(app, ui, "Perkecil huruf", "⇧⌘<", "type.sizeDown", json!({}));
            ui.separator();
            cmd(app, ui, "Isi dengan teks contoh", "", "type.fillWithPlaceholder", json!({}));
        });
        ui.menu_button(egui::RichText::new("Objek").color(crate::theme::TEXT), |ui| {
            if item(ui, "Posisi, ukuran & warna…", "") {
                app.panel = Panel::Object;
                ui.close();
            }
            ui.separator();
            cmd(app, ui, "Bawa ke depan", "", "object.arrange", json!({ "to": "front" }));
            cmd(app, ui, "Kirim ke belakang", "", "object.arrange", json!({ "to": "back" }));
            cmd(app, ui, "Kelompokkan", "⌘G", "object.group", json!({}));
            cmd(app, ui, "Pisahkan kelompok", "⇧⌘G", "object.ungroup", json!({}));
            cmd(app, ui, "Kunci", "⌘L", "object.lock", json!({}));
        });
        ui.menu_button(egui::RichText::new("Tabel").color(crate::theme::TEXT), |ui| {
            if item(ui, "Tabel BPS baru…", "") {
                crate::panels::open_table_dialog();
                ui.close();
            }
            if item(ui, "Sisipkan tabel BPS bergaris (hitam-putih)", "") {
                let spec = crate::bpstable::Spec { colored: false, ..crate::panels::current_table_spec() };
                crate::bpstable::insert(app, &spec);
                app.panel = Panel::Table;
                ui.close();
            }
            ui.separator();
            cmd(app, ui, "Sisipkan baris di atas", "", "table.insertRowAbove", json!({}));
            cmd(app, ui, "Sisipkan baris di bawah", "", "table.insertRowBelow", json!({}));
            cmd(app, ui, "Sisipkan kolom di kiri", "", "table.insertColumnLeft", json!({}));
            cmd(app, ui, "Sisipkan kolom di kanan", "", "table.insertColumnRight", json!({}));
            ui.separator();
            cmd(app, ui, "Gabungkan sel", "", "table.merge", json!({}));
            cmd(app, ui, "Pisah sel mendatar", "", "table.splitHorizontally", json!({}));
            cmd(app, ui, "Pisah sel tegak", "", "table.splitVertically", json!({}));
            ui.separator();
            cmd(app, ui, "Jadikan baris judul kolom", "", "table.convertRowsToHeader", json!({}));
            cmd(app, ui, "Hapus baris", "", "table.deleteRow", json!({}));
            cmd(app, ui, "Hapus kolom", "", "table.deleteColumn", json!({}));
            cmd(app, ui, "Hapus tabel", "", "table.delete", json!({}));
            ui.separator();
            cmd(app, ui, "Teks → tabel", "", "table.convertFromText", json!({}));
            cmd(app, ui, "Tabel → teks", "", "table.convertToText", json!({}));
        });
        ui.menu_button(egui::RichText::new("Gambar").color(crate::theme::TEXT), |ui| {
            if item(ui, "Impor gambar konten…", "⌘D") {
                app.place_image();
                ui.close();
            }
            if item(ui, "Gambar bebas (tanpa keterangan)…", "") {
                app.place_free_image();
                ui.close();
            }
            if item(ui, "Ganti gambar terpilih…", "") {
                crate::panels::replace_image(app);
                ui.close();
            }
            ui.separator();
            if item(ui, "Impor kover depan…", "") {
                crate::bps::import_cover(app, crate::bps::Cover::Front);
                ui.close();
            }
            if item(ui, "Impor kover dalam…", "") {
                crate::bps::import_cover(app, crate::bps::Cover::Inner);
                ui.close();
            }
            if item(ui, "Impor kover belakang…", "") {
                crate::bps::import_cover(app, crate::bps::Cover::Back);
                ui.close();
            }
            if item(ui, "Sisipkan pembatas bab…", "") {
                crate::bps::insert_divider(app);
                ui.close();
            }
            ui.separator();
            if item(ui, "Pengaturan nomor, judul & sumber gambar…", "") {
                app.panel = Panel::Image;
                ui.close();
            }
        });
        ui.menu_button(egui::RichText::new("Lampiran").color(crate::theme::TEXT), |ui| {
            if item(ui, "Lampiran tabel…", "") {
                app.panel = Panel::Appendix;
                crate::panels::open_appendix(false);
                ui.close();
            }
            if item(ui, "Lampiran gambar…", "") {
                app.panel = Panel::Appendix;
                crate::panels::open_appendix(true);
                ui.close();
            }
            ui.separator();
            if item(ui, "Perbarui Daftar Lampiran & Daftar Isi", "") {
                let r = crate::lists::update_all(&mut app.session);
                app.status = Some(match r { Ok(m) => (true, m), Err(e) => (false, e) });
                ui.close();
            }
        });
        ui.menu_button(egui::RichText::new("Tata Letak").color(crate::theme::TEXT), |ui| {
            if item(ui, "Halaman & halaman induk…", "") {
                app.panel = Panel::Pages;
                ui.close();
            }
            if item(ui, "Sisipkan halaman", "") {
                crate::panels::insert_pages(app, ui.ctx(), false, None);
                ui.close();
            }
            cmd(app, ui, "Margin & kolom…", "", "layout.marginsAndColumns", json!({}));
            ui.separator();
            if item(ui, "Perbarui daftar isi, tabel & gambar", "") {
                let r = crate::lists::update_all(&mut app.session);
                app.status = Some(match r { Ok(m) => (true, m), Err(e) => (false, e) });
                ui.close();
            }
        });
        ui.menu_button(egui::RichText::new("Desain").color(crate::theme::TEXT), |ui| {
            if item(ui, "Pustaka desain…", "") {
                app.panel = Panel::Design;
                ui.close();
            }
            ui.separator();
            if item(ui, "Terapkan desain terpilih", "") {
                let d = crate::panels::current_design();
                crate::design::apply(app, &d);
                ui.close();
            }
            if item(ui, "Hapus desain header/footer", "") {
                crate::design::clear(app);
                ui.close();
            }
            ui.separator();
            ui.menu_button("Gaya nomor halaman & running title", |ui| {
                for p in crate::folio::Preset::ALL {
                    if item(ui, p.label(), "") {
                        crate::panels::apply_folio(app, p);
                        ui.close();
                    }
                }
            });
            ui.menu_button("Sisipkan elemen grafis", |ui| {
                for e in crate::design::Element::ALL {
                    if item(ui, e.label(), "") {
                        let d = crate::panels::current_design();
                        crate::design::insert_element(app, e, &d.palette);
                        ui.close();
                    }
                }
            });
            if item(ui, "Impor grafik SVG…", "") {
                crate::design::import_svg(app);
                ui.close();
            }
        });
        ui.menu_button(egui::RichText::new("Tampilan").color(crate::theme::TEXT), |ui| {
            if item(ui, "Sesuaikan spread", "⌘0") {
                app.canvas.fit_pending = true;
                ui.close();
            }
            if item(ui, "Ukuran sebenarnya", "⌘1") {
                let z = crate::canvas::actual_size(ui.ctx());
                app.canvas.set_zoom_centered(z);
                ui.close();
            }
            if item(ui, "Perbesar", "⌘+") {
                let z = app.canvas.zoom * 1.25;
                app.canvas.set_zoom_centered(z);
                ui.close();
            }
            if item(ui, "Perkecil", "⌘−") {
                let z = app.canvas.zoom / 1.25;
                app.canvas.set_zoom_centered(z);
                ui.close();
            }
            ui.menu_button("Ukuran antarmuka", |ui| {
                let now = ui.ctx().zoom_factor();
                for (label, k) in crate::theme::UI_SIZES {
                    let z = crate::theme::UI_SCALE * k;
                    if ui.radio((now - z).abs() < 0.01, label).clicked() {
                        ui.ctx().set_zoom_factor(z);
                        ui.close();
                    }
                }
            });
            ui.separator();
            let sn = &mut app.canvas.snap;
            ui.checkbox(&mut sn.snap_to_guides, "Snap ke tepi halaman, margin & panduan");
            ui.checkbox(&mut sn.snap_to_document_grid, "Snap ke grid dokumen");
            ui.checkbox(&mut app.canvas.show_rulers, "Tampilkan penggaris (⌘R)");
            ui.checkbox(&mut app.canvas.show_grid, "Tampilkan grid dokumen");
            ui.separator();
            let sn = &mut app.canvas.snap;
            ui.checkbox(&mut sn.smart_guides, "Panduan cerdas (perataan antar objek)");
            ui.checkbox(&mut sn.smart_dimensions, "Ukuran cerdas (samakan ukuran)");
            ui.checkbox(&mut sn.smart_spacing, "Jarak cerdas (samakan jarak)");
        });
        ui.menu_button(egui::RichText::new("Publikasi").color(crate::theme::TEXT), |ui| {
            if item(ui, "Periksa ejaan, EYD & standar BPS…", "") {
                app.panel = Panel::Proof;
                ui.close();
            }
            if item(ui, "Identitas publikasi…", "") {
                app.panel = Panel::Publication;
                ui.close();
            }
            if item(ui, "Impor kover depan…", "") {
                crate::bps::import_cover(app, crate::bps::Cover::Front);
                ui.close();
            }
            if item(ui, "Impor kover dalam…", "") {
                crate::bps::import_cover(app, crate::bps::Cover::Inner);
                ui.close();
            }
            if item(ui, "Impor kover belakang…", "") {
                crate::bps::import_cover(app, crate::bps::Cover::Back);
                ui.close();
            }
            if item(ui, "Sisipkan pembatas bab…", "") {
                crate::bps::insert_divider(app);
                ui.close();
            }
            ui.separator();
            if item(ui, "Cek pedoman & preflight", "") {
                app.panel = Panel::Publication;
                ui.close();
            }
        });
    });
}
