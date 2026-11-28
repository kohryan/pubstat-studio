//! Halaman: miniatur spread, halaman induk, penomoran per bagian.

use egui::{Color32, CornerRadius, RichText, Sense, Stroke, Ui, vec2};
use serde_json::json;

use crate::app::Studio;
use crate::icons::Icon;
use crate::kit;
use crate::theme;

pub fn show(app: &mut Studio, ui: &mut Ui) {
    let Some(st) = app.session.active() else { return };
    let doc = st.doc.clone();
    let parents: Vec<(String, String)> = doc.parents.iter().filter_map(|s| s.parent.as_ref().map(|p| (p.prefix.clone(), p.name.clone()))).collect();
    let current = crate::bps::page_in_view(app);

    kit::card(ui, "Halaman induk", Some(Icon::Layers), |ui| {
        kit::hint(ui, "Tiap jenis halaman punya induknya sendiri. Edit induk untuk mengubah gaya semua halaman yang memakainya.");
        ui.add_space(4.0);
        let editing = app.session.active().is_some_and(|st| st.editing_parents);
        for (pi, (prefix, name)) in parents.iter().enumerate() {
            let pid = doc.parents[pi].id;
            let used = doc.spreads.iter().flat_map(|sp| sp.pages.iter()).filter(|p| p.parent == Some(pid)).count();
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                ui.painter().rect_filled(r, 4.0, theme::ACCENT_SOFT);
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, prefix, egui::FontId::proportional(12.0), Color32::WHITE);
                ui.vertical(|ui| {
                    ui.label(RichText::new(name).size(12.5));
                    ui.label(RichText::new(format!("{used} halaman")).size(10.5).color(theme::TEXT_DIM));
                });
                kit::right(ui, |ui| {
                    if crate::icons::button(ui, Icon::Pages, 24.0, false, "Terapkan ke halaman yang tampil").clicked()
                        && let Some(cur) = current
                    {
                        app.run("layout.pages.applyParent", json!({ "pages": [cur], "parent": prefix }));
                    }
                    if crate::icons::button(ui, Icon::Direct, 24.0, false, "Edit halaman induk ini (folio, running title, desain)").clicked() {
                        crate::design::edit_parent(app, Some(prefix));
                    }
                });
            });
            ui.add_space(2.0);
        }
        if parents.is_empty() {
            kit::hint(ui, "Belum ada halaman induk.");
        }
        ui.add_space(4.0);
        if editing && kit::action(ui, Icon::Close, "Selesai mengedit halaman induk", "Kembali ke halaman dokumen", true).clicked() {
            crate::design::edit_parent(app, None);
        }
        if kit::action(ui, Icon::Plus, "Halaman induk baru", "Buat halaman induk baru (folio, running title)", true).clicked() {
            app.run("layout.parents.new", json!({}));
        }
    });

    let total = doc.page_count();
    kit::card(ui, &format!("Halaman dokumen ({total})"), Some(Icon::Pages), |ui| {
        kit::hint(ui, "Klik miniatur untuk menuju halaman; klik kanan untuk halaman induk dan penomoran.");
        ui.add_space(6.0);
        let layout = app.session.layout();
        let facing = doc.settings.facing_pages;
        let mut abs = 0usize;
        let mut go = None;
        let mut act: Option<(usize, String, serde_json::Value)> = None;
        for spread in doc.spreads.iter() {
            ui.horizontal(|ui| {
                // Halaman tunggal pertama berada di kanan spine.
                if facing && spread.pages.len() == 1 && abs == 0 {
                    ui.add_space(52.0);
                }
                for page in &spread.pages {
                    let i = abs;
                    abs += 1;
                    let label = app.session.page_label(i);
                    let ratio = (page.height / page.width.max(1.0)) as f32;
                    let w = 48.0;
                    let (r, resp) = ui.allocate_exact_size(vec2(w, w * ratio + 16.0), Sense::click());
                    let page_r = egui::Rect::from_min_size(r.min, vec2(w, w * ratio));
                    let on = current == Some(i);
                    ui.painter().rect(page_r, CornerRadius::same(2), Color32::WHITE, Stroke::new(if on { 2.0 } else { 1.0 }, if on { theme::ACCENT } else { theme::LINE }), egui::StrokeKind::Outside);
                    let parent = page.parent.and_then(|pid| doc.parents.iter().find(|p| p.id == pid)).and_then(|p| p.parent.as_ref()).map(|p| p.prefix.clone());
                    if let Some(prefix) = parent {
                        ui.painter().text(page_r.left_top() + vec2(4.0, 3.0), egui::Align2::LEFT_TOP, prefix, egui::FontId::proportional(9.0), Color32::from_gray(120));
                    }
                    ui.painter().text(egui::pos2(page_r.center().x, page_r.bottom() + 8.0), egui::Align2::CENTER_CENTER, &label, egui::FontId::proportional(10.5), if on { theme::TEXT } else { theme::TEXT_DIM });
                    if resp.clicked() {
                        go = Some(i);
                    }
                    resp.on_hover_text(format!("Halaman {label}")).context_menu(|ui| {
                        ui.label(RichText::new(format!("Halaman {label}")).strong());
                        ui.separator();
                        for (prefix, name) in &parents {
                            if ui.button(format!("Pakai induk {prefix} — {name}")).clicked() {
                                act = Some((i, "layout.pages.applyParent".into(), json!({ "pages": [i], "parent": prefix })));
                                ui.close();
                            }
                        }
                        if ui.button("Tanpa halaman induk (tanpa nomor)").clicked() {
                            act = Some((i, "layout.pages.applyParent".into(), json!({ "pages": [i], "parent": null })));
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Mulai penomoran romawi (i, ii, …)").clicked() {
                            act = Some((i, "layout.section".into(), json!({ "page": i + 1, "startNumber": 1, "style": "lowerRoman" })));
                            ui.close();
                        }
                        if ui.button("Mulai penomoran angka (1, 2, …)").clicked() {
                            act = Some((i, "layout.section".into(), json!({ "page": i + 1, "startNumber": 1, "style": "arabic" })));
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Sisipkan halaman sesudahnya").clicked() {
                            act = Some((i, "layout.pages.insert".into(), json!({ "count": 1, "after": i })));
                            ui.close();
                        }
                        if ui.button("Hapus halaman").clicked() {
                            act = Some((i, "layout.pages.delete".into(), json!({ "pages": [i] })));
                            ui.close();
                        }
                    });
                }
            });
            ui.add_space(4.0);
        }
        if let Some(i) = go
            && let Some(r) = layout.page_rect(&doc, i)
        {
            app.canvas.show_rect(r);
        }
        if let Some((_, id, p)) = act {
            app.run(&id, p);
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if kit::button(ui, "+ 1 halaman", "Tambahkan halaman di akhir") {
                app.run("layout.pages.insert", json!({ "count": 1 }));
            }
            if kit::button(ui, "+ 1 spread", "Tambahkan dua halaman di akhir") {
                app.run("layout.pages.insert", json!({ "count": 2 }));
            }
        });
    });
}
