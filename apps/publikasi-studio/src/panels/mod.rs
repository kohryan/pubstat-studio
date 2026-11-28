//! Panel kanan: satu tempat untuk tiap kelompok fungsi.

mod appendix;
pub mod color;
mod design;
mod image;
mod proof;
mod object;
mod pages;
mod publication;
mod styles;
pub mod table;
mod text;

use egui::{Frame, Margin, RichText, Ui};

use crate::app::Studio;
use crate::icons::{self, Icon};
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Pages,
    Text,
    Styles,
    Table,
    Image,
    Appendix,
    Object,
    Color,
    Design,
    Proof,
    Publication,
}

impl Panel {
    const ALL: [Panel; 11] = [Panel::Pages, Panel::Text, Panel::Styles, Panel::Table, Panel::Image, Panel::Appendix, Panel::Object, Panel::Color, Panel::Design, Panel::Proof, Panel::Publication];

    fn icon(self) -> Icon {
        match self {
            Panel::Pages => Icon::Pages,
            Panel::Text => Icon::Text,
            Panel::Styles => Icon::Styles,
            Panel::Table => Icon::Table,
            Panel::Image => Icon::Image,
            Panel::Appendix => Icon::Paperclip,
            Panel::Object => Icon::Object,
            Panel::Color => Icon::Swatch,
            Panel::Design => Icon::Design,
            Panel::Proof => Icon::Check,
            Panel::Publication => Icon::Publication,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Panel::Pages => "Halaman",
            Panel::Text => "Teks",
            Panel::Styles => "Gaya",
            Panel::Table => "Tabel",
            Panel::Image => "Gambar",
            Panel::Appendix => "Lampiran",
            Panel::Object => "Objek",
            Panel::Color => "Warna",
            Panel::Design => "Desain",
            Panel::Proof => "Periksa",
            Panel::Publication => "Publikasi BPS",
        }
    }
}

pub use design::{apply_folio, current as current_design};
pub use appendix::{dialog as appendix_dialog, open as open_appendix};
pub use image::{current_figure, replace_image};
pub use table::{caption_settings, current_spec as current_table_spec, dialog as table_dialog, open_dialog as open_table_dialog};

pub fn show(app: &mut Studio, ui: &mut Ui) {
    egui::Panel::left("ps-panel-tabs")
        .exact_size(48.0)
        .resizable(false)
        .frame(Frame::new().fill(theme::BG_BAR).inner_margin(Margin::symmetric(5, 8)))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                for p in Panel::ALL {
                    let on = app.panel == p;
                    let resp = icons::button(ui, p.icon(), 34.0, on, p.title());
                    if on {
                        let r = resp.rect;
                        ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(r.left() - 5.0, r.top() + 8.0), egui::vec2(3.0, r.height() - 16.0)), 2.0, theme::ACCENT);
                    }
                    if resp.clicked() {
                        app.panel = p;
                    }
                }
            });
        });
    egui::CentralPanel::no_frame().frame(Frame::new().fill(theme::BG_PANEL).inner_margin(Margin { left: 18, right: 6, top: 16, bottom: 0 })).show(ui, |ui| {
        ui.label(RichText::new(app.panel.title()).strong().size(16.0));
        ui.add_space(14.0);
        // Lebar tetap selebar panel: baris yang terlalu lebar terpotong, bukan melebarkan panel
        // hingga keluar jendela.
        let max_w = ui.available_width();
        egui::ScrollArea::vertical().auto_shrink(false).max_width(max_w).show(ui, |ui| {
            // Ruang kanan untuk bilah gulir agar kontrol tidak menempel di tepi panel.
            Frame::new().inner_margin(Margin { left: 0, right: 14, top: 0, bottom: 20 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                // Batas atas = lebar isi panel terlebar (460 − strip ikon − margin), agar baris
                // yang sedikit meluber tidak memperlebar panel dari bingkai ke bingkai.
                let w = ui.available_width().min(460.0 - 48.0 - 24.0 - 14.0);
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("ps-panel-content-w"), w));
                panel_body(app, ui);
            });
        });
    });
}

fn panel_body(app: &mut Studio, ui: &mut Ui) {
    match app.panel {
            Panel::Pages => pages::show(app, ui),
            Panel::Text => text::show(app, ui),
            Panel::Styles => styles::show(app, ui),
            Panel::Table => table::show(app, ui),
            Panel::Image => image::show(app, ui),
            Panel::Appendix => appendix::show(app, ui),
            Panel::Object => object::show(app, ui),
            Panel::Color => color::show(app, ui),
            Panel::Design => design::show(app, ui),
            Panel::Proof => proof::show(app, ui),
            Panel::Publication => publication::show(app, ui),
    }
}

