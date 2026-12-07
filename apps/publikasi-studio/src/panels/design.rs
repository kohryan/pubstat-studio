//! Panel Desain: palet warna, pustaka motif header/footer/halaman kosong, elemen grafis, dan
//! impor SVG sendiri.

use std::cell::RefCell;
use std::collections::HashMap;

use egui::{Color32, ColorImage, RichText, Sense, TextureHandle, TextureOptions, Ui, vec2};

use crate::app::Studio;
use crate::design::{self, Design, Element, Motif, PALETTES, Palette};
use crate::icons::Icon;
use crate::kit::{self, Seg};
use crate::theme;

thread_local! {
    static STATE: RefCell<Design> = RefCell::new(Design::default());
    static PREVIEWS: RefCell<HashMap<String, TextureHandle>> = RefCell::new(HashMap::new());
}

pub fn current() -> Design {
    STATE.with(|s| s.borrow().clone())
}

fn preview(ui: &Ui, motif: Motif, p: &Palette, blank: bool) -> Option<TextureHandle> {
    let key = format!("{motif:?}-{}-{}-{}-{blank}", design::hex_of(p.primary), design::hex_of(p.accent), design::hex_of(p.soft));
    if let Some(t) = PREVIEWS.with(|c| c.borrow().get(&key).cloned()) {
        return Some(t);
    }
    let svg = design::preview_svg(motif, p, blank);
    let (rgba, w, h) = tataletak_images::render_svg(svg.as_bytes(), 220)?;
    let img = ColorImage::from_rgba_premultiplied([w as usize, h as usize], &rgba);
    let tex = ui.ctx().load_texture(key.clone(), img, TextureOptions::LINEAR);
    PREVIEWS.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 200 {
            c.clear();
        }
        c.insert(key, tex.clone());
    });
    Some(tex)
}

fn swatch(ui: &mut Ui, colors: [Color32; 3], on: bool, tip: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(54.0, 26.0), Sense::click());
    let bg = if on { theme::ACCENT } else if resp.hovered() { theme::BG_HOVER } else { theme::BG_FIELD };
    ui.painter().rect_filled(r, 7.0, bg);
    let inner = r.shrink(4.0);
    let cw = inner.width() / 3.0;
    for (i, c) in colors.iter().enumerate() {
        let cr = egui::Rect::from_min_size(egui::pos2(inner.left() + cw * i as f32, inner.top()), vec2(cw, inner.height()));
        let rounding = match i {
            0 => egui::CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 },
            2 => egui::CornerRadius { nw: 0, sw: 0, ne: 4, se: 4 },
            _ => egui::CornerRadius::ZERO,
        };
        ui.painter().rect_filled(cr, rounding, *c);
    }
    resp.on_hover_text(tip).clicked()
}

pub fn show(app: &mut Studio, ui: &mut Ui) {
    let mut d = current();
    let has_doc = app.session.active().is_some();

    kit::card(ui, "Palet warna", Some(Icon::Swatch), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for p in PALETTES {
                let on = d.palette.primary == p.primary && d.palette.accent == p.accent && d.palette.soft == p.soft;
                if swatch(ui, [p.primary, p.accent, p.soft], on, p.name) {
                    d.palette = p;
                }
            }
        });
        ui.add_space(8.0);
        kit::grid(ui, "ds-colors", |ui| {
            for (label, c) in [("Utama", &mut d.palette.primary), ("Aksen", &mut d.palette.accent), ("Pendamping", &mut d.palette.soft)] {
                kit::label(ui, label);
                ui.horizontal(|ui| {
                    ui.color_edit_button_srgba(c);
                    ui.label(RichText::new(design::hex_of(*c)).size(11.5).color(theme::TEXT_DIM));
                });
                ui.end_row();
            }
        });
    });

    // Warna palet berubah → desain yang sudah diterapkan ikut berubah (lewat swatch desain).
    let before = current().palette;
    if has_doc && before != d.palette && design::has_swatches(&app.session) {
        design::sync_swatches(&mut app.session, &d.palette);
    }

    kit::card(ui, "Pustaka motif", Some(Icon::Styles), |ui| {
        kit::hint(ui, "Motif vektor; setelah diterapkan tetap bisa dipilih dan diganti warnanya.");
        ui.add_space(6.0);
        let blank_view = d.kosong && !d.header && !d.footer;
        let cols = 3;
        let gap = 8.0;
        let cw = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        let ch = cw * 1.4;
        for row in Motif::ALL.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for m in row {
                    let (r, resp) = ui.allocate_exact_size(vec2(cw, ch + 20.0), Sense::click());
                    let on = d.motif == *m;
                    let frame = egui::Rect::from_min_size(r.min, vec2(cw, ch));
                    ui.painter().rect_filled(frame.expand(2.0), 7.0, if on { theme::ACCENT } else if resp.hovered() { theme::BG_HOVER } else { theme::BG_FIELD });
                    if let Some(t) = preview(ui, *m, &d.palette, blank_view) {
                        ui.painter().image(t.id(), frame.shrink(4.0), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    ui.painter().text(egui::pos2(r.center().x, frame.bottom() + 11.0), egui::Align2::CENTER_CENTER, m.label(), egui::FontId::proportional(11.0), if on { theme::TEXT } else { theme::TEXT_DIM });
                    if resp.on_hover_text(m.label()).clicked() {
                        d.motif = *m;
                    }
                }
            });
            ui.add_space(6.0);
        }
    });

    kit::card(ui, "Terapkan ke", Some(Icon::Pages), |ui| {
        kit::grid(ui, "ds-target", |ui| {
            kit::label(ui, "Bagian");
            if let Some(i) = kit::segmented(ui, &[(Seg::Text("Header"), "Pita di tepi atas", d.header), (Seg::Text("Footer"), "Pita di tepi bawah, di bawah nomor halaman", d.footer)]) {
                if i == 0 {
                    d.header = !d.header;
                } else {
                    d.footer = !d.footer;
                }
            }
            ui.end_row();
            kit::label(ui, "Halaman");
            ui.vertical(|ui| {
                ui.checkbox(&mut d.isi, "Isi (halaman induk A)");
                ui.checkbox(&mut d.pendahuluan, "Pendahuluan (halaman induk B)");
                ui.checkbox(&mut d.kosong, "Halaman kosong (induk C)");
            });
            ui.end_row();
            kit::label(ui, "Tinggi pita");
            ui.add(egui::Slider::new(&mut d.height, 0.3..=1.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)).show_value(true));
            ui.end_row();
            kit::label(ui, "Intensitas");
            ui.add(egui::Slider::new(&mut d.opacity, 0.15..=1.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)).show_value(true));
            ui.end_row();
        });
        ui.add_space(8.0);
        let primary = egui::Button::new(RichText::new("Terapkan desain").strong().family(crate::theme::bold()).color(Color32::WHITE)).fill(theme::ACCENT).min_size(vec2(ui.available_width(), 30.0)).corner_radius(2);
        if ui.add_enabled(has_doc, primary).on_hover_text("Mengganti desain sebelumnya pada halaman induk yang dipilih").clicked() {
            design::apply(app, &d);
        }
        ui.add_space(4.0);
        if kit::action(ui, Icon::Close, "Hapus desain header/footer", "Hapus motif dari semua halaman induk", has_doc).clicked() {
            design::clear(app);
        }
        ui.add_space(4.0);
        kit::hint(ui, "Halaman kosong = halaman sisipan agar bagian baru mulai di halaman ganjil.");
    });

    kit::card(ui, "Nomor halaman & running title", Some(Icon::PageNumber), |ui| {
        kit::hint(ui, "Gaya karakter \"Nomor Halaman\" dan \"Running Title\" dipakai di semua halaman induk; ubah di panel Gaya untuk penyesuaian lebih lanjut.");
        ui.add_space(6.0);
        let folio_rgb = crate::bpstable::swatch_color(&app.session, crate::folio::SW_FOLIO).unwrap_or([15, 76, 154]);
        let fc = Color32::from_rgb(folio_rgb[0], folio_rgb[1], folio_rgb[2]);
        for p in crate::folio::Preset::ALL {
            let (rt, sep, num) = p.sample();
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), egui::Sense::click());
            ui.painter().rect_filled(r, 7.0, if resp.hovered() { theme::BG_HOVER } else { theme::BG_FIELD });
            // Pratinjau kaki halaman kanan: putih seperti kertas.
            let paper = egui::Rect::from_min_max(r.left_top() + vec2(8.0, 6.0), r.right_bottom() - vec2(8.0, 6.0));
            ui.painter().rect_filled(paper, 4.0, Color32::WHITE);
            let ink = Color32::from_rgb(30, 30, 30);
            let (num_col, rt_col, num_size, rt_italic) = match p {
                crate::folio::Preset::Sederhana => (ink, ink, 11.0, false),
                crate::folio::Preset::GarisTegak => (ink, ink, 12.0, true),
                crate::folio::Preset::NomorBesar => (fc, fc, 18.0, true),
                crate::folio::Preset::Kapital => (fc, ink, 11.5, false),
                crate::folio::Preset::Kotak => (Color32::WHITE, fc, 11.5, true),
            };
            let num_pos = paper.right_center() - vec2(10.0, 0.0);
            if p == crate::folio::Preset::Kotak {
                ui.painter().rect_filled(egui::Rect::from_center_size(num_pos - vec2(2.0, 0.0), vec2(20.0, 20.0)), 3.0, fc);
            }
            let ng = ui.painter().layout_no_wrap(num.into(), egui::FontId::proportional(num_size), num_col);
            let nx = num_pos.x - ng.size().x / 2.0 - 2.0;
            ui.painter().galley(egui::pos2(nx, num_pos.y - ng.size().y / 2.0), ng.clone(), num_col);
            let label = format!("{rt}{sep}");
            let mut job = egui::text::LayoutJob::default();
            job.append(&label, 0.0, egui::TextFormat { font_id: egui::FontId::proportional(11.0), color: rt_col, italics: rt_italic, ..Default::default() });
            let g = ui.painter().layout_job(job);
            ui.painter().galley(egui::pos2(nx - g.size().x - 4.0, num_pos.y - g.size().y / 2.0), g, rt_col);
            ui.painter().text(paper.left_center() + vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, p.label(), egui::FontId::proportional(11.0), Color32::from_rgb(120, 120, 130));
            if resp.on_hover_text("Terapkan ke semua halaman induk bernomor").clicked() {
                apply_folio(app, p);
            }
            ui.add_space(4.0);
        }
        ui.horizontal(|ui| {
            kit::label(ui, "Warna folio");
            let mut c = folio_rgb;
            if ui.color_edit_button_srgb(&mut c).changed() {
                app.run("swatch.options", serde_json::json!({ "name": crate::folio::SW_FOLIO, "color": format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }));
            }
        });
    });

    kit::card(ui, "Edit desain yang sudah diterapkan", Some(Icon::Direct), |ui| {
        let editing = app.session.active().is_some_and(|st| st.editing_parents);
        if editing {
            let btn = egui::Button::new(RichText::new("Selesai — kembali ke halaman").strong().family(crate::theme::bold()).color(Color32::WHITE)).fill(theme::OK).min_size(vec2(ui.available_width(), 30.0)).corner_radius(2);
            if ui.add(btn).clicked() {
                design::edit_parent(app, None);
            }
        } else {
            for (prefix, label, tip) in [("A", "Edit header/footer halaman isi", "Halaman induk A: berlaku di semua halaman isi"), ("B", "Edit header/footer pendahuluan", "Halaman induk B"), ("C", "Edit desain halaman kosong", "Halaman induk C")] {
                if kit::action(ui, Icon::Pages, label, tip, has_doc).clicked() {
                    design::edit_parent(app, Some(prefix));
                }
                ui.add_space(3.0);
            }
            if kit::action(ui, Icon::Object, "Edit di halaman ini saja", "Salin elemen halaman induk ke halaman yang tampil, lalu edit tanpa mengubah halaman lain", has_doc).clicked() {
                design::override_here(app);
            }
        }
        ui.add_space(4.0);
        kit::hint(ui, "Pilih elemen: ⌫ untuk menghapus, panel Warna untuk mengganti warna, alat Pilih Langsung (A) untuk mengubah bentuk. Palet di atas mengubah warna semua desain sekaligus.");
    });

    kit::card(ui, "Elemen grafis", Some(Icon::Object), |ui| {
        kit::hint(ui, "Disisipkan di tengah halaman yang tampil, memakai palet di atas.");
        ui.add_space(4.0);
        for e in Element::ALL {
            if kit::action(ui, Icon::Rect, e.label(), "Sisipkan sebagai objek vektor", has_doc).clicked() {
                design::insert_element(app, e, &d.palette);
            }
            ui.add_space(3.0);
        }
    });

    kit::card(ui, "Grafik SVG sendiri", Some(Icon::Image), |ui| {
        if kit::action(ui, Icon::Image, "Impor berkas SVG…", "Menjadi objek vektor yang bisa diedit", has_doc).clicked() {
            design::import_svg(app);
        }
        ui.add_space(4.0);
        kit::hint(ui, "Atau salin SVG dari Figma, Illustrator, Haikei, atau peramban, lalu tempel (⌘V) di kanvas.");
    });

    STATE.with(|s| *s.borrow_mut() = d);
}

/// Terapkan preset nomor halaman & running title.
pub fn apply_folio(app: &mut Studio, p: crate::folio::Preset) {
    app.status = Some(match crate::folio::apply(&mut app.session, p) {
        Ok(()) => (true, format!("Nomor halaman & running title: {}.", p.label())),
        Err(e) => (false, e),
    });
}
