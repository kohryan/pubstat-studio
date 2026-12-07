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
use crate::icons::{self, Icon};

use crate::app::Studio;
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
    #[cfg(test)]
    const ALL: [Panel; 11] = [Panel::Pages, Panel::Text, Panel::Styles, Panel::Table, Panel::Image, Panel::Appendix, Panel::Object, Panel::Color, Panel::Design, Panel::Proof, Panel::Publication];

    fn icon(self) -> Icon {
        match self {
            Self::Pages => Icon::Pages, Self::Text => Icon::Text, Self::Styles => Icon::Styles,
            Self::Table => Icon::Table, Self::Image => Icon::Image, Self::Appendix => Icon::Paperclip,
            Self::Object => Icon::Object, Self::Color => Icon::Swatch, Self::Design => Icon::Design,
            Self::Proof => Icon::Check, Self::Publication => Icon::Publication,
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
pub(crate) use pages::insert as insert_pages;

/// Kelompok ikon dock: dokumen, konten, dan produksi.
const GROUPS: [(&str, &[Panel]); 3] = [
    ("Dokumen", &[Panel::Pages, Panel::Styles, Panel::Object, Panel::Color]),
    ("Konten", &[Panel::Text, Panel::Table, Panel::Image, Panel::Appendix]),
    ("Produksi", &[Panel::Design, Panel::Proof, Panel::Publication]),
];

pub fn show(app: &mut Studio, ui: &mut Ui) {
    egui::Panel::left("ps-panel-icons").exact_size(36.0).resizable(false)
        .frame(Frame::new().fill(theme::BG_BAR).inner_margin(Margin::symmetric(4, 8)))
        .show(ui, |ui| {
            for (group, panels) in GROUPS {
                ui.push_id(group, |ui| {
                    for p in panels {
                        if icons::button(ui, p.icon(), 28.0, app.panel == *p, p.title()).clicked() { app.panel = *p; }
                    }
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(4.0);
                });
            }
        });
    if app.panel == Panel::Pages && app.has_doc() {
        egui::Panel::bottom("ps-pages-footer").exact_size(34.0)
            .frame(Frame::new().fill(theme::BG_BAR).inner_margin(Margin::symmetric(12, 6)))
            .show(ui, |ui| pages::footer(app, ui));
    }
    egui::CentralPanel::no_frame()
        .frame(Frame::new().fill(theme::BG_PANEL).inner_margin(Margin::same(12)))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                icons::small(ui, app.panel.icon(), theme::TEXT_DIM);
                ui.label(RichText::new(app.panel.title()).family(theme::medium()).size(12.0));
            });
            ui.add_space(8.0);
            egui::ScrollArea::vertical().id_salt(("inspector", app.panel.title())).auto_shrink(false).show(ui, |ui| {
                ui.set_width(ui.available_width());
                panel_body(app, ui);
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


#[cfg(test)]
mod layout_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pages_footer_stays_visible_and_inserts_after_the_clicked_thumbnail() {
        use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape};
        let ctx = egui::Context::default();
        let mut app = Studio::new(&ctx, vec![]);
        app.panel = Panel::Pages;
        app.session.execute("file.new", &json!({"pages": 40, "facingPages": true})).unwrap();
        app.session.execute("layout.parents.edit", &json!({"on": true})).unwrap();
        let page_ids = |app: &Studio| app.session.active().unwrap().doc.pages().map(|(_, _, p)| p.id).collect::<Vec<_>>();
        let original = page_ids(&app);
        let frame = |app: &mut Studio, events| {
            let mut output = ctx.run_ui(RawInput {
                events, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 800.0))), ..Default::default()
            }, |ui| {
                egui::Panel::right("test-pages").exact_size(344.0).show(ui, |ui| show(app, ui));
            });
            output.textures_delta.clear();
            output.shapes
        };
        let label_pos = |shapes: &[egui::epaint::ClippedShape], label: &str| shapes.iter().find_map(|shape| {
            let Shape::Text(text) = &shape.shape else { return None };
            let center = text.pos + text.galley.rect.center().to_vec2();
            (text.galley.text() == label && shape.clip_rect.contains(center)).then_some(center)
        }).expect("label terlihat di panel Halaman");
        let click = |app: &mut Studio, pos| {
            for pressed in [true, false] {
                frame(app, vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
            }
        };
        frame(&mut app, vec![]);
        let shapes = frame(&mut app, vec![]);
        let page = label_pos(&shapes, "2");
        let add = label_pos(&shapes, "+ 1 halaman");
        let add_spread = label_pos(&shapes, "+ 1 spread");
        assert!(add.y > 750.0 && add_spread.y == add.y);
        click(&mut app, page);
        assert!(!app.session.active().unwrap().editing_parents);
        for _ in 0..8 {
            frame(&mut app, vec![Event::PointerMoved(page), Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, -20.0),
                phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE,
            }]);
        }
        let scrolled = frame(&mut app, vec![]);
        assert_eq!(label_pos(&scrolled, "+ 1 halaman"), add);
        assert_eq!(label_pos(&scrolled, "+ 1 spread"), add_spread);
        assert!(!scrolled.iter().any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text() == "2" && s.clip_rect.contains(t.pos))));
        click(&mut app, add);
        let with_page = page_ids(&app);
        assert_eq!(&with_page[..2], &original[..2]);
        assert_eq!(&with_page[3..], &original[2..]);
        click(&mut app, add_spread);
        let with_spread = page_ids(&app);
        assert_eq!(&with_spread[..3], &with_page[..3]);
        assert_eq!(&with_spread[5..], &with_page[3..]);
    }

    #[test]
    fn every_feature_is_reachable_once_and_panels_fit_the_dock() {
        let grouped: Vec<_> = GROUPS.iter().flat_map(|(_, panels)| panels.iter().copied()).collect();
        for p in Panel::ALL { assert_eq!(grouped.iter().filter(|v| **v == p).count(), 1); }
        assert_eq!(grouped.len(), Panel::ALL.len());
        let ctx = egui::Context::default();
        let mut app = Studio::new(&ctx, vec![]);
        app.session.execute("file.new", &json!({"width": 500, "height": 700})).unwrap();
        let frame = app.session.execute("frame.create", &json!({"rect": [40,40,460,600], "content": "text", "text": "Naskah publikasi untuk uji panel"})).unwrap();
        app.session.execute("text.select", &json!({"story": frame["story"], "anchor": 0, "focus": 6})).unwrap();
        let mut overflow = Vec::new();
        for width in [308.0, 344.0, 420.0] {
            for panel in Panel::ALL {
                app.panel = panel;
                for pass in 0..3 {
                    let mut output = ctx.run_ui(egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 800.0))), ..Default::default()
                    }, |ui| {
                        egui::Panel::right("test-dock").exact_size(width).show(ui, |ui| show(&mut app, ui));
                    });
                    if pass == 2 {
                        for shape in &output.shapes {
                            if let egui::epaint::Shape::Text(text) = &shape.shape {
                                if text.pos.x + text.galley.rect.right() > shape.clip_rect.right() + 2.0 && !text.galley.text().trim().is_empty() {
                                    overflow.push(format!("{panel:?} @ {width}: {}", text.galley.text()));
                                }
                            }
                        }
                    }
                    output.textures_delta.clear();
                }
            }
        }
        assert!(overflow.is_empty(), "Kontrol terpotong di tepi dock: {overflow:#?}");
    }
}
