//! Periksa: proofing EYD, istilah asing, bahasa Inggris, isi tabel, dan standar BPS, dengan
//! perbaikan sekali klik. Aturan diturunkan dari catatan pemeriksaan publikasi BPS.

use std::cell::RefCell;

use egui::{Color32, RichText, Ui, vec2};

use crate::app::Studio;
use crate::icons::Icon;
use crate::kit;
use crate::proof::{self, Category, Issue, Options};
use crate::theme;

thread_local! {
    static STATE: RefCell<(Options, Option<Vec<Issue>>, Option<Category>)> = RefCell::new((Options::default(), None, None));
}

/// Publikasi dwibahasa (variabel "Bahasa Publikasi" atau judul berbahasa Inggris).
fn bilingual(app: &Studio) -> bool {
    app.session.active().is_some_and(|st| {
        st.doc.text_variables.iter().any(|v| v.name == crate::bps::VAR_LANGUAGE && matches!(&v.kind, tataletak_doc::vars::VarKind::Custom { text } if text.contains("Inggris")))
    })
}

pub fn show(app: &mut Studio, ui: &mut Ui) {
    let two = bilingual(app);
    STATE.with(|cell| {
        let (opts, result, filter) = &mut *cell.borrow_mut();
        if two && result.is_none() {
            opts.english = true;
        }
        kit::card(ui, "Pemeriksaan", Some(Icon::Check), |ui| {
            kit::hint(ui, "Dibangun dari kesalahan yang paling sering ditemukan pada pemeriksaan publikasi BPS dan Pedoman Publikasi 2023.");
            ui.add_space(4.0);
            ui.checkbox(&mut opts.indonesian, "EYD: judul, ejaan & tanda baca");
            ui.checkbox(&mut opts.foreign, "Istilah asing dicetak miring");
            ui.checkbox(&mut opts.english, if two { "Bahasa Inggris (publikasi dwibahasa)" } else { "Bahasa Inggris" });
            ui.checkbox(&mut opts.tables, "Isi tabel (–, ~0, rata kanan)");
            ui.checkbox(&mut opts.standard, "Standar BPS (katalog, catatan, sumber)");
            ui.add_space(8.0);
            let btn = egui::Button::new(RichText::new("Periksa dokumen").strong().color(Color32::WHITE)).fill(theme::ACCENT).min_size(vec2(ui.available_width(), 30.0)).corner_radius(7);
            if ui.add_enabled(app.session.active().is_some(), btn).clicked() {
                *result = Some(proof::check(&mut app.session, *opts));
                *filter = None;
            }
        });

        let Some(issues) = result.clone() else {
            return;
        };
        let fixable = issues.iter().filter(|i| i.fix.is_some()).count();
        kit::card(ui, &format!("Temuan ({})", issues.len()), Some(Icon::Warn), |ui| {
            if issues.is_empty() {
                ui.horizontal(|ui| {
                    crate::icons::small(ui, Icon::Check, theme::OK);
                    ui.label("Tidak ada temuan. Rapi!");
                });
                return;
            }
            // Ringkasan per kategori (klik untuk menyaring).
            ui.horizontal_wrapped(|ui| {
                if ui.selectable_label(filter.is_none(), format!("Semua {}", issues.len())).clicked() {
                    *filter = None;
                }
                for c in Category::ALL {
                    let n = issues.iter().filter(|i| i.category == c).count();
                    if n > 0 && ui.selectable_label(*filter == Some(c), format!("{} {n}", c.label())).clicked() {
                        *filter = Some(c);
                    }
                }
            });
            ui.add_space(6.0);
            let all = egui::Button::new(RichText::new(format!("Perbaiki semua yang bisa otomatis ({fixable})")).color(Color32::WHITE)).fill(theme::OK).min_size(vec2(ui.available_width(), 28.0)).corner_radius(7);
            if ui.add_enabled(fixable > 0, all).clicked() {
                let n = proof::apply_all(&mut app.session, &issues);
                *result = Some(proof::check(&mut app.session, *opts));
                app.status = Some((true, format!("{n} temuan diperbaiki. Periksa ulang sisanya.")));
            }
            ui.add_space(6.0);
            let mut fixed_one = None;
            for (k, i) in issues.iter().enumerate().filter(|(_, i)| filter.is_none_or(|f| i.category == f)).take(300) {
                egui::Frame::new().fill(theme::BG_FIELD).corner_radius(6).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(i.category.label()).size(10.5).color(theme::TEXT_DIM));
                        kit::right(ui, |ui| {
                            ui.label(RichText::new(format!("hlm. {}", i.page)).size(10.5).color(theme::TEXT_DIM));
                        });
                    });
                    ui.label(RichText::new(&i.message).size(12.0));
                    let after = match &i.fix {
                        Some(proof::Fix::Replace(t)) => format!("→ \"{t}\""),
                        Some(proof::Fix::Italic) => "→ cetak miring".into(),
                        Some(proof::Fix::AlignRight) => "→ rata kanan".into(),
                        None => "(perbaiki manual)".into(),
                    };
                    ui.label(RichText::new(format!("\"{}\"  {after}", i.found.replace('\t', "⇥"))).size(11.5).color(theme::TEXT_DIM));
                    if i.fix.is_some() && ui.small_button("Perbaiki").clicked() {
                        fixed_one = Some(k);
                    }
                });
                ui.add_space(4.0);
            }
            if let Some(k) = fixed_one {
                match proof::apply(&mut app.session, &issues[k]) {
                    Ok(()) => {
                        *result = Some(proof::check(&mut app.session, *opts));
                        app.status = Some((true, "Diperbaiki.".into()));
                    }
                    Err(e) => app.status = Some((false, e)),
                }
            }
        });
    });
}
