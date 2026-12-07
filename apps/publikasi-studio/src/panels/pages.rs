//! Halaman: miniatur spread, halaman induk, penomoran per bagian.

use egui::{Color32, Context, CornerRadius, Id, RichText, Sense, Stroke, Ui, vec2};
use serde_json::json;
use tataletak_doc::ids::PageId;
use tataletak_engine::DocState;

use crate::app::Studio;
use crate::icons::Icon;
use crate::kit;
use crate::theme;

fn selection_key(st: &DocState) -> Id {
    Id::unique(("ps-pages-selected", st.uid, st.identity_epoch))
}

fn activate_page(app: &mut Studio, ctx: &Context, id: PageId, reveal: bool) {
    let Some(st) = app.session.active() else { return };
    let Some((abs, _, _)) = st.doc.pages().find(|(_, _, p)| p.id == id) else { return };
    let key = selection_key(st);
    let doc = st.doc.clone();
    if st.editing_parents {
        crate::design::edit_parent(app, None);
    }
    if let Some(rect) = app.session.layout().page_rect(&doc, abs) {
        app.canvas.show_rect(rect);
    }
    ctx.data_mut(|data| data.insert_temp(key, (id, reveal)));
    ctx.request_repaint();
}

pub(crate) fn insert(app: &mut Studio, ctx: &Context, as_spread: bool, after: Option<usize>) {
    let Some(st) = app.session.active() else { return };
    let selected = ctx.data(|data| data.get_temp::<(PageId, bool)>(selection_key(st)));
    let selected = selected.and_then(|(id, _)| st.doc.pages().position(|(_, _, p)| p.id == id));
    let last = st.doc.page_count().saturating_sub(1);
    let after = after.or(selected).or_else(|| crate::bps::page_in_view(app)).unwrap_or(last);
    let count = if as_spread { 2 } else { 1 };
    if let Some(result) = app.run("layout.pages.insert", json!({ "count": count, "after": after, "asSpread": as_spread }))
        && let Some(id) = result["firstPageId"].as_u64()
    {
        activate_page(app, ctx, PageId(id), true);
    }
}

pub(super) fn footer(app: &mut Studio, ui: &mut Ui) {
    ui.horizontal(|ui| {
        if kit::button(ui, "+ 1 halaman", "Sisipkan satu halaman sesudah halaman terpilih") {
            insert(app, ui.ctx(), false, None);
        }
        if kit::button(ui, "+ 1 spread", "Sisipkan spread dua halaman sesudah spread terpilih") {
            insert(app, ui.ctx(), true, None);
        }
    });
}

pub fn show(app: &mut Studio, ui: &mut Ui) {
    let Some(st) = app.session.active() else { return };
    let doc = st.doc.clone();
    let key = selection_key(st);
    let selected = ui.data(|data| data.get_temp::<(PageId, bool)>(key))
        .filter(|(id, _)| doc.pages().any(|(_, _, p)| p.id == *id));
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
        let facing = doc.settings.facing_pages;
        let mut abs = 0usize;
        let mut go = None;
        let mut insert_after = None;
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
                    let on = selected.map_or(current == Some(i), |(id, _)| id == page.id);
                    ui.painter().rect(page_r, CornerRadius::same(2), Color32::WHITE, Stroke::new(if on { 2.0 } else { 1.0 }, if on { theme::ACCENT } else { theme::LINE }), egui::StrokeKind::Outside);
                    let parent = page.parent.and_then(|pid| doc.parents.iter().find(|p| p.id == pid)).and_then(|p| p.parent.as_ref()).map(|p| p.prefix.clone());
                    if let Some(prefix) = parent {
                        ui.painter().text(page_r.left_top() + vec2(4.0, 3.0), egui::Align2::LEFT_TOP, prefix, egui::FontId::proportional(9.0), Color32::from_gray(120));
                    }
                    ui.painter().text(egui::pos2(page_r.center().x, page_r.bottom() + 8.0), egui::Align2::CENTER_CENTER, &label, egui::FontId::proportional(10.5), if on { theme::TEXT } else { theme::TEXT_DIM });
                    if resp.clicked() {
                        go = Some(page.id);
                    }
                    if selected == Some((page.id, true)) {
                        resp.scroll_to_me(Some(egui::Align::Center));
                        ui.data_mut(|data| data.insert_temp(key, (page.id, false)));
                    }
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Halaman {label}")));
                    resp.on_hover_text(format!("Halaman {label}")).context_menu(|ui| {
                        ui.label(RichText::new(format!("Halaman {label}")).strong().family(crate::theme::bold()));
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
                            insert_after = Some((i, false));
                            ui.close();
                        }
                        if ui.button("Sisipkan spread sesudahnya").clicked() {
                            insert_after = Some((i, true));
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
        if let Some(id) = go {
            activate_page(app, ui.ctx(), id, false);
        }
        if let Some((_, id, p)) = act {
            app.run(&id, p);
        }
        if let Some((i, as_spread)) = insert_after {
            insert(app, ui.ctx(), as_spread, Some(i));
        }
    });
}
