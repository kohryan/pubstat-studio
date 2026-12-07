//! Tab dokumen: beberapa berkas terbuka sekaligus, seperti tab di InDesign.
//! Tiap tab mengingat zoom dan posisi gulirnya sendiri.

use std::collections::HashMap;

use egui::{Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, vec2};

use crate::app::Studio;
use crate::icons::{self, Icon};
use crate::theme;

#[derive(Default)]
pub struct Tabs {
    /// Zoom dan geser kanvas per dokumen (kunci: `DocState::uid`).
    views: HashMap<u64, (f64, egui::Vec2)>,
    /// Dokumen yang tampil di kanvas pada bingkai sebelumnya.
    shown: Option<u64>,
    /// Indeks dokumen yang menunggu konfirmasi tutup (ada perubahan belum tersimpan).
    confirm_close: Option<usize>,
}

fn active_uid(app: &Studio) -> Option<u64> {
    app.session.active().map(|d| d.uid)
}

/// Saat dokumen aktif berganti (klik tab, buka, tutup): simpan tampilan dokumen lama, pulihkan
/// tampilan dokumen baru (atau paskan halaman bila baru dibuka), dan baca identitasnya.
pub fn sync(app: &mut Studio) {
    let cur = active_uid(app);
    if cur == app.tabs.shown {
        return;
    }
    if let Some(prev) = app.tabs.shown
        && app.session.documents().iter().any(|d| d.uid == prev)
    {
        app.tabs.views.insert(prev, (app.canvas.zoom, app.canvas.pan));
    }
    let live: Vec<u64> = app.session.documents().iter().map(|d| d.uid).collect();
    app.tabs.views.retain(|k, _| live.contains(k));
    app.tabs.shown = cur;
    if let Some(uid) = cur {
        match app.tabs.views.get(&uid) {
            Some(&(zoom, pan)) => {
                app.canvas.zoom = zoom;
                app.canvas.pan = pan;
                app.canvas.fit_pending = false;
            }
            None => app.canvas.fit_pending = true,
        }
        app.identity = crate::bps::read_identity(app);
    }
}

pub fn switch_to(app: &mut Studio, i: usize) {
    app.session.set_active(i);
    app.home.visible = false;
    sync(app);
}

/// Tutup tab `i`; bila ada perubahan belum tersimpan, tanyakan dulu.
pub fn request_close(app: &mut Studio, i: usize) {
    let dirty = app.session.documents().get(i).is_some_and(|d| d.is_dirty());
    if dirty {
        app.tabs.confirm_close = Some(i);
    } else {
        close_now(app, i);
    }
}

fn close_now(app: &mut Studio, i: usize) {
    if i < app.session.documents().len() {
        app.session.close_document(i);
        sync(app);
    }
}

/// Tutup dokumen aktif (menu Berkas › Tutup dokumen, ⌘W).
pub fn close_active(app: &mut Studio) {
    if let Some(i) = app.session.active_index() {
        request_close(app, i);
    }
}

/// Pindah ke tab berikut/sebelumnya (⌃Tab / ⌃⇧Tab).
pub fn cycle(app: &mut Studio, step: isize) {
    let n = app.session.documents().len() as isize;
    if n < 2 {
        return;
    }
    let i = app.session.active_index().unwrap_or(0) as isize;
    switch_to(app, (i + step).rem_euclid(n) as usize);
}

/// Bilah tab di bawah bilah menu.
pub fn bar(app: &mut Studio, ui: &mut egui::Ui) {
    if app.session.documents().is_empty() {
        return;
    }
    egui::Panel::top("ps-tabs")
        .exact_size(26.0)
        .frame(Frame::new().fill(theme::BG_APP).inner_margin(Margin { left: 8, right: 8, top: 2, bottom: 0 }))
        .show(ui, |ui| {
            egui::ScrollArea::horizontal().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let docs: Vec<(String, bool, Option<String>)> =
                        app.session.documents().iter().map(|d| (d.title(), d.is_dirty(), d.path.clone())).collect();
                    let active = if app.home.visible { None } else { app.session.active_index() };
                    let mut switch = None;
                    let mut close = None;
                    for (i, (title, dirty, path)) in docs.iter().enumerate() {
                        let (sw, cl) = tab(ui, i, title, *dirty, active == Some(i), path.as_deref());
                        if sw {
                            switch = Some(i);
                        }
                        if cl {
                            close = Some(i);
                        }
                    }
                    ui.add_space(4.0);
                    if icons::button(ui, Icon::Plus, 22.0, false, "Buka atau buat dokumen (Beranda)").clicked() {
                        app.home.visible = true;
                    }
                    if let Some(i) = close {
                        request_close(app, i);
                    } else if let Some(i) = switch {
                        switch_to(app, i);
                    }
                });
            });
        });
}

/// Satu tab: (diklik untuk pindah, diklik untuk tutup).
fn tab(ui: &mut egui::Ui, i: usize, title: &str, dirty: bool, active: bool, path: Option<&str>) -> (bool, bool) {
    let font = egui::FontId::proportional(11.5);
    let label = if title.chars().count() > 32 { format!("{}…", title.chars().take(31).collect::<String>()) } else { title.to_string() };
    let galley = ui.painter().layout_no_wrap(label, font, if active { theme::TEXT } else { theme::TEXT_DIM });
    let w = (galley.size().x + 44.0).max(110.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
    let resp = resp.on_hover_text(path.unwrap_or(title));
    let hovered = resp.hovered();
    let p = ui.painter();
    let fill = if active {
        theme::BG_BAR
    } else if hovered {
        theme::BG_HOVER
    } else {
        Color32::TRANSPARENT
    };
    p.rect(rect, CornerRadius::ZERO, fill, Stroke::NONE, egui::StrokeKind::Inside);
    if active {
        p.line_segment([rect.left_top() + vec2(6.0, 0.5), rect.right_top() + vec2(-6.0, 0.5)], Stroke::new(2.0, theme::ACCENT));
    }
    p.galley(egui::pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0), galley, theme::TEXT);
    // Tombol tutup: titik bila belum tersimpan, × saat kursor di atas tab.
    let close_rect = egui::Rect::from_center_size(egui::pos2(rect.right() - 15.0, rect.center().y), vec2(16.0, 16.0));
    let close = ui.interact(close_rect, ui.scope_id().with(("ps-tab-close", i)), Sense::click()).on_hover_text("Tutup (⌘W)");
    let p = ui.painter();
    if hovered || close.hovered() || active && !dirty {
        if close.hovered() {
            p.rect_filled(close_rect, 4.0, theme::BG_BUTTON);
        }
        icons::paint(p, close_rect.shrink(4.0), Icon::Close, if close.hovered() { theme::TEXT } else { theme::TEXT_DIM });
    } else if dirty {
        p.circle_filled(close_rect.center(), 3.5, theme::TEXT_DIM);
    }
    let middle = resp.middle_clicked();
    (resp.clicked() && !close.clicked(), close.clicked() || middle)
}

/// Dialog "Simpan perubahan?" sebelum menutup tab yang belum tersimpan.
pub fn confirm_dialog(app: &mut Studio, ctx: &egui::Context) {
    let Some(i) = app.tabs.confirm_close else { return };
    let Some(title) = app.session.documents().get(i).map(|d| d.title()) else {
        app.tabs.confirm_close = None;
        return;
    };
    #[derive(PartialEq)]
    enum Choice {
        Save,
        Discard,
        Cancel,
    }
    let mut choice = None;
    egui::Modal::new(egui::Id::new("ps-close-tab"))
        .backdrop_color(Color32::from_black_alpha(150))
        .frame(Frame::new().fill(theme::BG_PANEL).corner_radius(CornerRadius::same(3)).stroke(Stroke::new(1.0, theme::LINE)).inner_margin(Margin::same(20)))
        .show(ctx, |ui| {
            ui.set_width(400.0);
            ui.label(RichText::new("Simpan perubahan?").size(16.0).strong().family(crate::theme::bold()));
            ui.add_space(8.0);
            ui.label(RichText::new(format!("\"{title}\" punya perubahan yang belum disimpan. Perubahan akan hilang bila tidak disimpan.")).color(theme::TEXT_DIM));
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                let save = egui::Button::new(RichText::new("Simpan").strong().family(crate::theme::bold()).color(Color32::WHITE)).fill(theme::ACCENT).min_size(vec2(90.0, 30.0)).corner_radius(CornerRadius::same(3));
                if ui.add(save).clicked() {
                    choice = Some(Choice::Save);
                }
                if ui.add(egui::Button::new("Jangan simpan").min_size(vec2(110.0, 30.0))).clicked() {
                    choice = Some(Choice::Discard);
                }
                if ui.add(egui::Button::new("Batal").min_size(vec2(70.0, 30.0))).clicked() {
                    choice = Some(Choice::Cancel);
                }
            });
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        choice = Some(Choice::Cancel);
    }
    let Some(choice) = choice else { return };
    app.tabs.confirm_close = None;
    match choice {
        Choice::Cancel => {}
        Choice::Discard => close_now(app, i),
        Choice::Save => {
            switch_to(app, i);
            app.save(false);
            // Tutup hanya bila benar-benar tersimpan (dialog Simpan Sebagai bisa dibatalkan).
            if app.session.documents().get(i).is_some_and(|d| !d.is_dirty()) {
                close_now(app, i);
            }
        }
    }
}
