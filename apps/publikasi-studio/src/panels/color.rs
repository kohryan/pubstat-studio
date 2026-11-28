//! Warna: swatch dokumen dan warna baru, diterapkan ke isi atau garis objek / teks terpilih.

use egui::{Color32, RichText, Sense, Ui, vec2};
use serde_json::json;

use crate::app::Studio;
use crate::icons::Icon;
use crate::kit::{self, Seg};
use crate::theme;

thread_local! {
    static STATE: std::cell::RefCell<(bool, [u8; 3])> = const { std::cell::RefCell::new((false, [0, 174, 239])) };
    /// Nilai CMYK (0–100) dan apakah terakhir diubah lewat CMYK (warna proses cetak).
    static CMYK: std::cell::RefCell<([f64; 4], bool, String)> = std::cell::RefCell::new((rgb_to_cmyk([0, 174, 239]), false, "#00AEEF".into()));
}

pub fn show(app: &mut Studio, ui: &mut Ui) {
    let Some(st) = app.session.active() else { return };
    let cells = st.selection.cells.is_some();
    let text = st.selection.text.is_some() && !cells;
    let swatches: Vec<(String, Option<Color32>)> = st
        .doc
        .swatches
        .iter()
        .map(|s| {
            let c = match &s.value {
                tataletak_color::SwatchValue::Color { color, .. } | tataletak_color::SwatchValue::Paper { color } => {
                    let c = color.to_rgba8(1.0);
                    Some(Color32::from_rgb(c[0], c[1], c[2]))
                }
                tataletak_color::SwatchValue::Registration => Some(Color32::BLACK),
                _ => None,
            };
            (s.name.clone(), c)
        })
        .collect();
    STATE.with(|state| {
        let (stroke, rgb) = &mut *state.borrow_mut();
        kit::card(ui, "Terapkan ke", Some(Icon::Swatch), |ui| {
            if let Some(i) = kit::segmented(ui, &[(Seg::Icon(Icon::Fill), "Isi", !*stroke), (Seg::Icon(Icon::Stroke), "Garis", *stroke)]) {
                *stroke = i == 1;
            }
            kit::hint(ui, if cells { "Sel tabel terpilih: warna diterapkan ke latar sel." } else if text { "Teks terpilih: warna diterapkan ke huruf." } else { "Objek terpilih: warna diterapkan ke isi atau garis bingkai." });
        });
        kit::card(ui, "Swatch dokumen", Some(Icon::Swatch), |ui| {
            for (name, c) in &swatches {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 5.0, theme::BG_HOVER);
                }
                let chip = egui::Rect::from_min_size(r.left_top() + vec2(4.0, 4.0), vec2(18.0, 18.0));
                match c {
                    Some(c) => {
                        ui.painter().rect_filled(chip, 4.0, *c);
                    }
                    None => {
                        ui.painter().rect_stroke(chip, 4.0, egui::Stroke::new(1.0, theme::LINE), egui::StrokeKind::Inside);
                        ui.painter().line_segment([chip.left_bottom(), chip.right_top()], egui::Stroke::new(1.5, theme::ERR));
                    }
                }
                ui.painter().rect_stroke(chip, 4.0, egui::Stroke::new(1.0, theme::LINE), egui::StrokeKind::Inside);
                ui.painter().text(r.left_center() + vec2(30.0, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(12.5), theme::TEXT);
                // Ubah warna swatch: semua objek, teks, sel, dan desain yang memakainya ikut berubah.
                if let Some(col) = c
                    && !name.starts_with('[')
                {
                    let mut rgb = [col.r(), col.g(), col.b()];
                    // Tombol warna egui selebar `interact_size.x` minimal: slotnya harus selebar itu,
                    // kalau tidak tombolnya meluber dan baris (serta panel) melebar terus.
                    let bw = ui.spacing().interact_size.x;
                    let er = egui::Rect::from_min_size(egui::pos2(r.right() - bw - 2.0, r.top() + 3.0), vec2(bw, 20.0));
                    let edited = ui
                        .scope_builder(egui::UiBuilder::new().max_rect(er), |ui| {
                            ui.spacing_mut().interact_size = vec2(bw, 20.0);
                            ui.color_edit_button_srgb(&mut rgb)
                        })
                        .inner;
                    if edited.on_hover_text("Ubah warna swatch ini di seluruh dokumen").changed() {
                        app.run("swatch.options", json!({ "name": name, "color": format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]) }));
                    }
                }
                if resp.clicked() {
                    if cells && !*stroke {
                        app.run("table.setCell", json!({ "fill": name }));
                    } else if text {
                        let key = if *stroke { "stroke" } else { "fill" };
                        app.run("type.char", json!({ "attrs": { key: name } }));
                    } else {
                        let id = if *stroke { "object.stroke" } else { "object.fill" };
                        app.run(id, json!({ "swatch": name }));
                    }
                }
            }
        });
        kit::card(ui, "Warna baru", Some(Icon::Plus), |ui| {
            CMYK.with(|cm| {
                let (cmyk, use_cmyk, hex) = &mut *cm.borrow_mut();
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
                    ui.painter().rect_filled(r, 8.0, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                    ui.painter().rect_stroke(r, 8.0, egui::Stroke::new(1.0, theme::LINE), egui::StrokeKind::Inside);
                    ui.vertical(|ui| {
                        if ui.color_edit_button_srgb(rgb).on_hover_text("Pemilih warna").changed() {
                            *cmyk = rgb_to_cmyk(*rgb);
                            *hex = to_hex(*rgb);
                            *use_cmyk = false;
                        }
                        let picking = app.canvas.pick_color;
                        let label = if picking { "Klik di halaman…" } else { "Pipet" };
                        if ui.add(egui::Button::new(RichText::new(format!("{}  {label}", crate::icons::glyph(crate::icons::Icon::Eyedropper))).size(12.0)).selected(picking)).on_hover_text("Ambil warna dari titik mana pun di halaman").clicked() {
                            app.canvas.pick_color = !picking;
                        }
                    });
                });
                ui.add_space(6.0);
                // HEX di grid; RGB dan CMYK di baris sendiri selebar panel agar angkanya tidak terpotong.
                let gap = ui.spacing().item_spacing.x;
                kit::grid(ui, "col-codes", |ui| {
                    kit::label(ui, "HEX");
                    let resp = ui.add(egui::TextEdit::singleline(hex).desired_width(kit::field_w(ui).min(120.0)).char_limit(7));
                    if resp.changed()
                        && let Some(c) = parse_hex(hex)
                    {
                        *rgb = c;
                        *cmyk = rgb_to_cmyk(c);
                        *use_cmyk = false;
                    }
                    ui.end_row();
                });
                let full = ui.available_width();
                ui.add_space(4.0);
                kit::label(ui, "RGB");
                ui.horizontal(|ui| {
                    let w = ((full - 2.0 * gap) / 3.0).floor();
                    let mut changed = false;
                    for (v, l) in rgb.iter_mut().zip(["R", "G", "B"]) {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(egui::RichText::new(l).size(10.5).color(theme::TEXT_DIM));
                            let mut f = *v as f64;
                            if kit::int(ui, &mut f, "", 0.0..=255.0, w) {
                                *v = f.round() as u8;
                                changed = true;
                            }
                        });
                    }
                    if changed {
                        *cmyk = rgb_to_cmyk(*rgb);
                        *hex = to_hex(*rgb);
                        *use_cmyk = false;
                    }
                });
                ui.add_space(4.0);
                kit::label(ui, "CMYK (%)");
                ui.horizontal(|ui| {
                    let w = ((full - 3.0 * gap) / 4.0).floor();
                    let mut changed = false;
                    for (v, l) in cmyk.iter_mut().zip(["C", "M", "Y", "K"]) {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(egui::RichText::new(l).size(10.5).color(theme::TEXT_DIM));
                            changed |= kit::int(ui, v, "", 0.0..=100.0, w);
                        });
                    }
                    if changed {
                        *rgb = cmyk_to_rgb(*cmyk);
                        *hex = to_hex(*rgb);
                        *use_cmyk = true;
                    }
                });
                if let Some(picked) = take_picked() {
                    *rgb = picked;
                    *cmyk = rgb_to_cmyk(picked);
                    *hex = to_hex(picked);
                    *use_cmyk = false;
                }
                let color = if *use_cmyk { json!({ "c": cmyk[0], "m": cmyk[1], "y": cmyk[2], "k": cmyk[3] }) } else { json!(to_hex(*rgb)) };
                ui.add_space(6.0);
                let apply = kit::action(ui, Icon::Fill, "Terapkan warna ini", if *use_cmyk { "Sebagai warna proses CMYK" } else { "Sebagai warna RGB" }, true).clicked();
                if apply && cells {
                    if let Some(v) = app.run("swatch.create", json!({ "color": color })) {
                        let name = v.get("name").and_then(|n| n.as_str()).unwrap_or_default().to_string();
                        app.run("table.setCell", json!({ "fill": name }));
                    }
                } else if apply {
                    app.run("object.color", json!({ "color": color, "target": if *stroke { "stroke" } else { "fill" }, "text": text }));
                }
                ui.add_space(3.0);
                if kit::action(ui, Icon::Plus, "Simpan sebagai swatch", "Tambahkan warna ini ke swatch dokumen", true).clicked() {
                    app.run("swatch.create", json!({ "color": color }));
                }
                kit::hint(ui, "Biru BPS: C=100 M=0 Y=0 K=0 (#00AEEF). Alat Pipet (I) di kotak alat menyalin warna dari objek lain ke objek terpilih.");
            });
        });
    });
}

thread_local! {
    static PICKED: std::cell::Cell<Option<[u8; 3]>> = const { std::cell::Cell::new(None) };
}

/// Warna yang diambil pipet dari kanvas.
pub fn set_picked(rgb: [u8; 3]) {
    PICKED.with(|p| p.set(Some(rgb)));
}

fn take_picked() -> Option<[u8; 3]> {
    PICKED.with(|p| p.take())
}

fn to_hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().trim_start_matches('#');
    let h = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect::<String>() } else { h.to_string() };
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(&h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// Konversi sederhana RGB ↔ CMYK (tanpa profil warna), cukup untuk mengisi kolom.
fn rgb_to_cmyk(c: [u8; 3]) -> [f64; 4] {
    let [r, g, b] = c.map(|v| v as f64 / 255.0);
    let k = 1.0 - r.max(g).max(b);
    if k >= 1.0 {
        return [0.0, 0.0, 0.0, 100.0];
    }
    let f = |x: f64| ((1.0 - x - k) / (1.0 - k) * 100.0).round();
    [f(r), f(g), f(b), (k * 100.0).round()]
}

fn cmyk_to_rgb(c: [f64; 4]) -> [u8; 3] {
    let k = c[3] / 100.0;
    let f = |x: f64| (255.0 * (1.0 - x / 100.0) * (1.0 - k)).round().clamp(0.0, 255.0) as u8;
    [f(c[0]), f(c[1]), f(c[2])]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_codes_round_trip() {
        assert_eq!(parse_hex("#00aeef"), Some([0, 174, 239]));
        assert_eq!(parse_hex("fff"), Some([255, 255, 255]));
        assert_eq!(rgb_to_cmyk([0, 174, 239]), [100.0, 27.0, 0.0, 6.0]);
        assert_eq!(cmyk_to_rgb([0.0, 0.0, 0.0, 100.0]), [0, 0, 0]);
        // CMYK dibulatkan ke persen bulat: selisih ±2 per kanal masih wajar.
        let back = cmyk_to_rgb(rgb_to_cmyk([15, 76, 154]));
        assert!(back.iter().zip([15u8, 76, 154]).all(|(a, b)| a.abs_diff(b) <= 2), "{back:?}");
    }
}
