//! Dialog Lampiran: lampiran berupa tabel atau gambar (pedoman 4.5.4). Nomor & judul mengikuti
//! aturan tabel ("Lampiran 1", judul di atas); lampiran gambar tanpa sumber. Semua lampiran
//! masuk Daftar Lampiran, dan Daftar Lampiran masuk Daftar Isi.

use std::cell::RefCell;

use egui::{Color32, RichText, vec2};

use crate::app::Studio;
use crate::bpstable::Spec;
use crate::captions::{Figure, Kind};
use crate::kit::{self, Seg};
use crate::theme;

struct State {
    open: bool,
    image: bool,
    spec: Spec,
    fig: Figure,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        open: false,
        image: false,
        spec: Spec { appendix: true, title: "Judul Lampiran Menurut Kabupaten/Kota (satuan), 2026".into(), ..Spec::default() },
        fig: Figure { title: "Judul Lampiran".into(), ..Figure::default() },
    });
}

/// Buka dialog Lampiran; `image` memilih jenis gambar.
pub fn open(image: bool) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.open = true;
        s.image = image;
    });
}

pub fn dialog(app: &mut Studio, ctx: &egui::Context) {
    if !STATE.with(|s| s.borrow().open) {
        return;
    }
    let mut open = true;
    let mut action: Option<bool> = None; // Some(image?)
    egui::Window::new("Lampiran baru")
        .collapsible(false)
        .resizable(false)
        .default_width(440.0)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .open(&mut open)
        .show(ctx, |ui| {
            STATE.with(|cell| {
                let st = &mut *cell.borrow_mut();
                kit::hint(ui, "Lampiran diberi judul di atas, diawali \"Lampiran\" dan nomor urut (pedoman 4.5.4); otomatis masuk Daftar Lampiran dan Daftar Isi.");
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    kit::label(ui, "Bentuk lampiran");
                    if let Some(i) = kit::segmented(ui, &[(Seg::Text("Tabel"), "Lampiran berupa tabel", !st.image), (Seg::Text("Gambar"), "Lampiran berupa gambar/dokumen/kuesioner (judul di atas, tanpa sumber)", st.image)]) {
                        st.image = i == 1;
                    }
                });
                ui.add_space(6.0);
                egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                    if st.image {
                        kit::grid(ui, "app-fig", |ui| {
                            kit::label(ui, "Judul lampiran");
                            ui.add(egui::TextEdit::multiline(&mut st.fig.title).desired_rows(2).desired_width(kit::field_w(ui)));
                            ui.end_row();
                            kit::label(ui, "Catatan");
                            ui.add(egui::TextEdit::singleline(&mut st.fig.note).hint_text("opsional").desired_width(kit::field_w(ui)));
                            ui.end_row();
                        });
                        kit::hint(ui, "Lampiran gambar tidak memuat sumber.");
                    } else {
                        st.spec.appendix = true;
                        crate::panels::table::spec_form(ui, &mut st.spec, "app-tbl");
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let label = if st.image { "Pilih gambar & sisipkan" } else { "Sisipkan lampiran tabel" };
                    let btn = egui::Button::new(RichText::new(label).strong().family(crate::theme::bold()).color(Color32::WHITE)).fill(theme::ACCENT).min_size(vec2(170.0, 30.0)).corner_radius(2);
                    if ui.add(btn).clicked() {
                        action = Some(st.image);
                    }
                    if ui.button("Batal").clicked() {
                        st.open = false;
                    }
                });
            });
        });
    if !open {
        STATE.with(|s| s.borrow_mut().open = false);
    }
    let Some(image) = action else { return };
    STATE.with(|s| s.borrow_mut().open = false);
    if image {
        let fig = STATE.with(|s| s.borrow().fig.clone());
        if let Some(path) = crate::app::pick_image("Pilih gambar lampiran") {
            crate::components::insert_figure_kind(app, &path, &fig, Kind::Appendix);
            let status = app.status.take();
            app.refresh_lists();
            app.status = status;
        }
    } else {
        let spec = STATE.with(|s| s.borrow().spec.clone());
        crate::bpstable::insert(app, &spec);
    }
}

/// Panel Lampiran: buat lampiran tabel/gambar dan lihat Daftar Lampiran.
pub fn show(app: &mut Studio, ui: &mut egui::Ui) {
    let has_doc = app.session.active().is_some();
    kit::card(ui, "Lampiran baru", Some(crate::icons::Icon::Paperclip), |ui| {
        kit::hint(ui, "Lampiran punya penomoran sendiri (Lampiran 1, 2, …), judul di atas, dan Daftar Lampiran sendiri (pedoman 4.5.4).");
        ui.add_space(6.0);
        let big = |ui: &mut egui::Ui, label: &str| {
            ui.add_enabled(has_doc, egui::Button::new(RichText::new(label).strong().family(crate::theme::bold()).color(Color32::WHITE)).fill(theme::ACCENT).min_size(vec2(ui.available_width(), 30.0)).corner_radius(2))
        };
        if big(ui, "Lampiran tabel…").on_hover_text("Tabel BPS (preset wilayah, subjudul, nomor kolom); lanjutan halaman berjudul \"Lanjutan Lampiran n\"").clicked() {
            open(false);
        }
        ui.add_space(4.0);
        if big(ui, "Lampiran gambar…").on_hover_text("Gambar, dokumen, kuesioner: judul di atas, tanpa sumber").clicked() {
            open(true);
        }
    });
    let entries = if has_doc { crate::lists::appendix_entries(&mut app.session) } else { vec![] };
    kit::card(ui, &format!("Daftar Lampiran ({})", entries.len()), Some(crate::icons::Icon::Styles), |ui| {
        if entries.is_empty() {
            kit::hint(ui, "Belum ada lampiran.");
        }
        for (n, t, p) in &entries {
            ui.horizontal(|ui| {
                ui.label(RichText::new(n).strong().family(crate::theme::bold()).size(12.0));
                ui.label(RichText::new(t).size(12.0));
                kit::right(ui, |ui| {
                    ui.label(RichText::new(p).size(11.0).color(theme::TEXT_DIM));
                });
            });
        }
        ui.add_space(6.0);
        if kit::action(ui, crate::icons::Icon::Styles, "Perbarui Daftar Lampiran & Daftar Isi", "Juga otomatis saat menyimpan dan mengekspor PDF", has_doc).clicked() {
            let r = crate::lists::update_all(&mut app.session);
            app.status = Some(match r { Ok(m) => (true, m), Err(e) => (false, e) });
        }
    });
}
