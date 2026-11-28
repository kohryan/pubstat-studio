//! Beranda: mulai publikasi baru dari layout sesuai pedoman, atau lanjutkan dokumen terbaru.

use std::path::PathBuf;
use std::time::SystemTime;

use bps_pedoman::{
    Category, Check, Identity, Level, Orientation, PageLayout, PageNumberPos, Paper, RunningTitlePos, TEMPLATES, Template, cm, layout_checks,
    structure_checks,
};
use egui::{Color32, CornerRadius, Frame, Margin, Rect, RichText, Sense, Stroke, TextureHandle, Ui, pos2, vec2};

use crate::app::Studio;
use crate::icons::{self, Icon};
use crate::kit::{self, Seg};
use crate::theme;

pub enum Action {
    Open(PathBuf),
    /// Tampilkan berkas di Finder.
    Reveal(PathBuf),
    /// Pindahkan berkas ke Tempat Sampah (sudah dikonfirmasi).
    Delete(PathBuf),
    Create(&'static Template, Identity, PageLayout),
}

struct Recent {
    path: PathBuf,
    name: String,
    modified: SystemTime,
    thumb: Option<Option<TextureHandle>>,
}

struct NewDialog {
    template: &'static Template,
    identity: Identity,
    layout: PageLayout,
}

impl NewDialog {
    fn from(t: &'static Template) -> Self {
        Self { template: t, identity: Identity::new_for_current_year(), layout: t.layout() }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Book,
    NonBook,
}

pub struct Home {
    pub visible: bool,
    recent: Vec<Recent>,
    /// Berkas yang menunggu konfirmasi hapus.
    confirm_delete: Option<PathBuf>,
    dialog: Option<NewDialog>,
    filter: Filter,
}

impl Home {
    pub fn new() -> Self {
        let mut h = Self { visible: true, recent: Vec::new(), confirm_delete: None, dialog: None, filter: Filter::All };
        h.refresh();
        h
    }

    pub fn open_new(&mut self) {
        self.visible = true;
        self.dialog = Some(NewDialog::from(&TEMPLATES[0]));
    }

    pub fn refresh(&mut self) {
        let mut v: Vec<Recent> = std::fs::read_dir(crate::paths::documents_dir())
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter_map(|e| {
                let path = e.path();
                let ext = path.extension()?.to_str()?.to_ascii_lowercase();
                if !matches!(ext.as_str(), "pubstat" | "designcraft" | "idml") {
                    return None;
                }
                let modified = e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
                Some(Recent { name: path.file_stem()?.to_string_lossy().into_owned(), path, modified, thumb: None })
            })
            .collect();
        v.sort_by(|a, b| b.modified.cmp(&a.modified));
        self.recent = v;
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut out = None;
        egui::Panel::left("home-side")
            .exact_size(252.0)
            .resizable(false)
            .frame(Frame::new().fill(theme::BG_BAR).inner_margin(Margin::symmetric(16, 20)))
            .show(ui, |ui| {
                if let Some(a) = self.sidebar(ui) {
                    out = Some(a);
                }
            });
        egui::CentralPanel::no_frame().frame(Frame::new().fill(theme::BG_APP).inner_margin(Margin { left: 40, right: 40, top: 32, bottom: 24 })).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                if let Some(a) = self.main(ui) {
                    out = Some(a);
                }
            });
        });
        if self.confirm_delete.is_some()
            && let Some(a) = self.delete_dialog(ui.ctx())
        {
            out = Some(a);
        }
        if self.dialog.is_some()
            && let Some(a) = self.new_dialog(ui.ctx())
        {
            out = Some(a);
        }
        out
    }

    fn sidebar(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut out = None;
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
            crate::logo::paint(ui, r);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("Pubstat Studio").strong().size(15.0));
                ui.label(RichText::new("Pedoman Publikasi BPS 2023").size(11.0).color(theme::TEXT_DIM));
            });
        });
        ui.add_space(22.0);
        if primary(ui, Icon::Plus, "Publikasi baru") {
            self.dialog = Some(NewDialog::from(&TEMPLATES[0]));
        }
        ui.add_space(6.0);
        if kit::action(ui, Icon::Export, "Buka berkas…", "Buka .pubstat, .idml, atau .indd", true).clicked()
            && let Some(p) = rfd::FileDialog::new().add_filter("Publikasi", &["pubstat", "designcraft", "idml", "indd"]).set_directory(crate::paths::documents_dir()).pick_file()
        {
            out = Some(Action::Open(p));
        }
        ui.add_space(22.0);
        ui.label(RichText::new("TERBARU").size(10.5).strong().color(theme::TEXT_DIM));
        ui.add_space(6.0);
        if self.recent.is_empty() {
            ui.label(RichText::new("Belum ada dokumen.").size(12.0).color(theme::TEXT_DIM));
        }
        for r in self.recent.iter().take(8) {
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(rect, 6.0, theme::BG_HOVER);
            }
            icons::paint(ui.painter(), Rect::from_center_size(rect.left_center() + vec2(14.0, 0.0), vec2(15.0, 15.0)), Icon::Page, theme::TEXT_DIM);
            let name = ellipsize(&r.name, 26);
            ui.painter().text(rect.left_center() + vec2(30.0, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(12.5), theme::TEXT);
            let resp = resp.on_hover_text(r.path.display().to_string());
            if resp.clicked() {
                out = Some(Action::Open(r.path.clone()));
            }
            resp.context_menu(|ui| {
                if let Some(a) = file_menu(ui, &r.path, &mut self.confirm_delete) {
                    out = Some(a);
                }
            });
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            let dir = crate::paths::documents_dir().display().to_string();
            let short = std::env::var("HOME").ok().and_then(|h| dir.strip_prefix(&h).map(|r| format!("~{r}"))).unwrap_or(dir.clone());
            ui.add(egui::Label::new(RichText::new(short).size(10.5).color(theme::TEXT_DIM)).wrap()).on_hover_text(dir);
            ui.horizontal(|ui| {
                icons::small(ui, Icon::Info, theme::TEXT_DIM);
                ui.label(RichText::new("Disimpan lokal di perangkat ini").size(11.0).color(theme::TEXT_DIM));
            });
        });
        out
    }

    fn main(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut out = None;
        ui.label(RichText::new("Mulai publikasi").size(26.0).strong());
        ui.add_space(2.0);
        ui.label(RichText::new("Pilih layout sesuai Pedoman Pembuatan Publikasi BPS. Kover dan pembatas bab diimpor sebagai gambar setelah dokumen dibuat.").color(theme::TEXT_DIM));
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Layout").size(15.0).strong());
            ui.add_space(12.0);
            if let Some(i) = kit::segmented(ui, &[(Seg::Text("Semua"), "Semua layout", self.filter == Filter::All), (Seg::Text("Buku"), "Publikasi buku (Bab 4)", self.filter == Filter::Book), (Seg::Text("Nonbuku"), "Publikasi nonbuku (Bab 5)", self.filter == Filter::NonBook)]) {
                self.filter = [Filter::All, Filter::Book, Filter::NonBook][i];
            }
        });
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
            for t in TEMPLATES.iter().filter(|t| match self.filter {
                Filter::All => true,
                Filter::Book => t.category == Category::Buku,
                Filter::NonBook => t.category == Category::NonBuku,
            }) {
                if template_card(ui, t).clicked() {
                    self.dialog = Some(NewDialog::from(t));
                }
            }
        });
        ui.add_space(28.0);
        ui.label(RichText::new("Dokumen terbaru").size(15.0).strong());
        ui.add_space(12.0);
        if self.recent.is_empty() {
            Frame::new().fill(theme::BG_PANEL).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(20)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    icons::small(ui, Icon::Info, theme::TEXT_DIM);
                    ui.label(RichText::new("Dokumen yang Anda buat akan tampil di sini.").color(theme::TEXT_DIM));
                });
            });
        }
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
            for r in self.recent.iter_mut().take(12) {
                if r.thumb.is_none() {
                    r.thumb = Some(load_thumb(&ctx, &r.path));
                }
                let resp = recent_card(ui, r);
                // Tombol cepat di pojok kartu: tampilkan di Finder & hapus.
                let hovering = ui.rect_contains_pointer(resp.rect);
                let mut on_button = false;
                if hovering {
                    let b1 = Rect::from_min_size(resp.rect.right_top() + vec2(-62.0, 14.0), vec2(24.0, 24.0));
                    let b2 = Rect::from_min_size(resp.rect.right_top() + vec2(-34.0, 14.0), vec2(24.0, 24.0));
                    if ui.put(b1, egui::Button::new(RichText::new(icons::glyph(Icon::Folder)).size(14.0)).fill(theme::BG_BUTTON)).on_hover_text("Tampilkan di Finder").clicked() {
                        out = Some(Action::Reveal(r.path.clone()));
                        on_button = true;
                    }
                    if ui.put(b2, egui::Button::new(RichText::new(icons::glyph(Icon::Trash)).size(14.0).color(theme::ERR)).fill(theme::BG_BUTTON)).on_hover_text("Hapus (pindahkan ke Tempat Sampah)").clicked() {
                        self.confirm_delete = Some(r.path.clone());
                        on_button = true;
                    }
                }
                if resp.clicked() && !on_button {
                    out = Some(Action::Open(r.path.clone()));
                }
                resp.context_menu(|ui| {
                    if let Some(a) = file_menu(ui, &r.path, &mut self.confirm_delete) {
                        out = Some(a);
                    }
                });
            }
        });
        out
    }

    /// Konfirmasi hapus berkas (dipindah ke Tempat Sampah, masih bisa dikembalikan).
    fn delete_dialog(&mut self, ctx: &egui::Context) -> Option<Action> {
        let path = self.confirm_delete.clone()?;
        let mut out = None;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        egui::Modal::new(egui::Id::new("ps-delete-file"))
            .backdrop_color(Color32::from_black_alpha(150))
            .frame(Frame::new().fill(theme::BG_PANEL).corner_radius(CornerRadius::same(12)).stroke(Stroke::new(1.0, theme::LINE)).inner_margin(Margin::same(20)))
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(RichText::new("Hapus dokumen?").size(16.0).strong());
                ui.add_space(8.0);
                ui.label(RichText::new(format!("\"{name}\" akan dipindahkan ke Tempat Sampah. Anda masih bisa mengembalikannya dari Finder.")).color(theme::TEXT_DIM));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let del = egui::Button::new(RichText::new("Pindahkan ke Tempat Sampah").strong().color(Color32::WHITE)).fill(theme::ERR).min_size(vec2(200.0, 30.0)).corner_radius(CornerRadius::same(7));
                    if ui.add(del).clicked() {
                        out = Some(Action::Delete(path.clone()));
                        self.confirm_delete = None;
                    }
                    if ui.button("Batal").clicked() {
                        self.confirm_delete = None;
                    }
                });
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.confirm_delete = None;
        }
        out
    }

    fn new_dialog(&mut self, ctx: &egui::Context) -> Option<Action> {
        let mut close = false;
        let mut create = false;
        let d = self.dialog.as_mut()?;
        let modal = egui::Modal::new(egui::Id::new("ps-new-publication"))
            .backdrop_color(Color32::from_black_alpha(150))
            .frame(Frame::new().fill(theme::BG_PANEL).corner_radius(CornerRadius::same(14)).stroke(Stroke::new(1.0, theme::LINE)).inner_margin(Margin::same(0)))
            .show(ctx, |ui| {
                let size = vec2(1040.0f32.min(ctx.content_rect().width() - 60.0), 640.0f32.min(ctx.content_rect().height() - 60.0));
                ui.set_width(size.x);
                ui.set_height(size.y);
                // Kepala
                Frame::new().inner_margin(Margin { left: 22, right: 16, top: 16, bottom: 12 }).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Publikasi baru").size(18.0).strong());
                            ui.label(RichText::new(d.template.description).color(theme::TEXT_DIM));
                        });
                        kit::right(ui, |ui| {
                            if icons::button(ui, Icon::Close, 28.0, false, "Tutup").clicked() {
                                close = true;
                            }
                        });
                    });
                });
                let (sep, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(sep, 0.0, theme::LINE);
                let body_h = ui.available_height() - 62.0;
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    // Kolom 1: daftar layout
                    Frame::new().fill(theme::BG_BAR).inner_margin(Margin::same(10)).show(ui, |ui| {
                        ui.set_width(230.0);
                        ui.set_height(body_h);
                        egui::ScrollArea::vertical().id_salt("nd-list").show(ui, |ui| ui.vertical(|ui| {
                            for (cat, title) in [(Category::Buku, "BUKU"), (Category::NonBuku, "NONBUKU")] {
                                ui.label(RichText::new(title).size(10.5).strong().color(theme::TEXT_DIM));
                                ui.add_space(4.0);
                                for t in TEMPLATES.iter().filter(|t| t.category == cat) {
                                    let on = std::ptr::eq(d.template, t);
                                    if layout_row(ui, t, on).clicked() && !on {
                                        let identity = d.identity.clone();
                                        *d = NewDialog { identity, ..NewDialog::from(t) };
                                    }
                                }
                                ui.add_space(10.0);
                            }
                        }));
                    });
                    // Kolom 2: formulir
                    Frame::new().inner_margin(Margin { left: 18, right: 10, top: 14, bottom: 6 }).show(ui, |ui| {
                        ui.set_width(400.0);
                        ui.set_height(body_h - 20.0);
                        egui::ScrollArea::vertical().id_salt("nd-form").show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(380.0);
                                form(ui, d);
                            });
                        });
                    });
                    // Kolom 3: pratinjau & cek pedoman
                    Frame::new().inner_margin(Margin { left: 10, right: 20, top: 14, bottom: 6 }).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.set_height(body_h - 20.0);
                        ui.vertical(|ui| preview(ui, d));
                    });
                });
                // Kaki
                let (sep, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(sep, 0.0, theme::LINE);
                Frame::new().inner_margin(Margin::symmetric(20, 12)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        icons::small(ui, Icon::Info, theme::TEXT_DIM);
                        ui.label(RichText::new("Dokumen disusun lengkap: halaman induk, penomoran, katalog, dan ISSN sesuai pedoman.").size(12.0).color(theme::TEXT_DIM));
                        kit::right(ui, |ui| {
                            let id_error = bps_pedoman::identity_checks(&d.identity, bps_pedoman::current_year(), d.template.category == Category::Buku)
                                .into_iter()
                                .find(|c| c.level == Level::Error)
                                .map(|c| c.text);
                            let ready = !d.identity.title.trim().is_empty() && id_error.is_none();
                            let btn = egui::Button::new(RichText::new("Buat publikasi").strong().color(Color32::WHITE)).fill(if ready { theme::ACCENT } else { theme::BG_BUTTON }).min_size(vec2(132.0, 32.0)).corner_radius(CornerRadius::same(8));
                            if ui.add_enabled(ready, btn).on_disabled_hover_text(id_error.clone().unwrap_or_else(|| "Isi judul publikasi dahulu".into())).clicked() {
                                create = true;
                            }
                            if ui.add(egui::Button::new("Batal").fill(theme::BG_BUTTON).min_size(vec2(80.0, 32.0)).corner_radius(CornerRadius::same(8))).clicked() {
                                close = true;
                            }
                        });
                    });
                });
            });
        if modal.should_close() {
            close = true;
        }
        if create {
            let d = self.dialog.take()?;
            return Some(Action::Create(d.template, d.identity, d.layout));
        }
        if close {
            self.dialog = None;
        }
        None
    }
}

fn primary(ui: &mut Ui, icon: Icon, text: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let bg = if resp.hovered() { theme::ACCENT.gamma_multiply(1.15) } else { theme::ACCENT };
    ui.painter().rect_filled(r, 8.0, bg);
    icons::paint_with(ui.painter(), Rect::from_center_size(r.left_center() + vec2(20.0, 0.0), vec2(16.0, 16.0)), icon, Color32::WHITE, true);
    ui.painter().text(r.left_center() + vec2(36.0, 0.0), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(13.0), Color32::WHITE);
    resp.clicked()
}

fn ellipsize(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n - 1).collect::<String>()) }
}

fn meta_line(l: &PageLayout) -> String {
    let (w, h) = l.size_mm();
    let paper = match l.paper {
        Paper::A4 => "A4",
        Paper::A5 => "A5",
        Paper::B5Jis => "B5 JIS",
        Paper::B5Iso => "B5 ISO",
        Paper::A3 => "A3",
        Paper::Custom { .. } => "Kustom",
    };
    format!("{paper} · {} × {} cm{}", cm(w), cm(h), if l.facing_pages { " · bolak-balik" } else { "" })
}

/// Pratinjau halaman/spread dengan bidang cetak.
fn draw_spread(p: &egui::Painter, area: Rect, l: &PageLayout, strong: bool) {
    let (w, h) = l.size_mm();
    let pages = if l.facing_pages { 2.0 } else { 1.0 };
    let scale = (area.width() / (w * pages)).min(area.height() / h);
    let total = vec2(w * pages * scale, h * scale);
    let origin = area.center() - total / 2.0;
    p.rect_filled(Rect::from_min_size(origin + vec2(2.0, 3.0), total), 3.0, Color32::from_black_alpha(70));
    for i in 0..pages as usize {
        let left_page = l.facing_pages && i == 0;
        let page = Rect::from_min_size(origin + vec2(i as f32 * w * scale, 0.0), vec2(w * scale, h * scale));
        p.rect_filled(page, 1.0, Color32::WHITE);
        let m = l.margins;
        let (ml, mr) = if left_page { (m.outside, m.inside) } else { (m.inside, m.outside) };
        let body = Rect::from_min_max(page.min + vec2(ml * scale, m.top * scale), page.max - vec2(mr * scale, m.bottom * scale));
        let cols = l.columns.max(1) as f32;
        let gap = l.column_gap_mm * scale;
        let cw = (body.width() - gap * (cols - 1.0)) / cols;
        for c in 0..l.columns.max(1) {
            let r = Rect::from_min_size(body.min + vec2(c as f32 * (cw + gap), 0.0), vec2(cw, body.height()));
            p.rect_stroke(r, 0.0, Stroke::new(if strong { 1.0 } else { 0.7 }, Color32::from_rgb(0xc0, 0x6a, 0xe0)), egui::StrokeKind::Inside);
            // Garis teks tiruan
            let lines = ((r.height() / 5.0) as usize).min(30);
            for k in 1..lines {
                let y = r.top() + k as f32 * (r.height() / lines as f32);
                if k % 7 == 0 {
                    continue;
                }
                let x1 = if k % 7 == 6 { r.left() + r.width() * 0.6 } else { r.right() - 2.0 };
                p.line_segment([pos2(r.left() + 2.0, y), pos2(x1, y)], Stroke::new(0.6, Color32::from_gray(214)));
            }
        }
    }
    if l.facing_pages {
        let x = origin.x + w * scale;
        p.line_segment([pos2(x, origin.y), pos2(x, origin.y + total.y)], Stroke::new(1.0, Color32::from_gray(190)));
    }
}

fn template_card(ui: &mut Ui, t: &Template) -> egui::Response {
    let size = vec2(214.0, 236.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter_at(rect.expand(4.0));
    let hover = resp.hovered();
    p.rect(rect, 12.0, if hover { theme::BG_HOVER } else { theme::BG_PANEL }, Stroke::new(1.0, if hover { theme::ACCENT } else { theme::LINE }), egui::StrokeKind::Inside);
    let thumb = Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(size.x - 20.0, 140.0));
    p.rect_filled(thumb, 8.0, theme::PASTEBOARD);
    let l = t.layout();
    draw_spread(&p, thumb.shrink(14.0), &l, false);
    let x = rect.left() + 14.0;
    p.text(pos2(x, thumb.bottom() + 12.0), egui::Align2::LEFT_TOP, t.name, egui::FontId::proportional(14.0), theme::TEXT);
    p.text(pos2(x, thumb.bottom() + 32.0), egui::Align2::LEFT_TOP, meta_line(&l), egui::FontId::proportional(11.5), theme::TEXT_DIM);
    let chip = if t.category == Category::Buku { "Buku" } else { "Nonbuku" };
    let galley = ui.painter().layout_no_wrap(chip.into(), egui::FontId::proportional(10.5), theme::ACCENT);
    let chip_r = Rect::from_min_size(pos2(x, rect.bottom() - 30.0), galley.size() + vec2(14.0, 6.0));
    p.rect_filled(chip_r, 10.0, theme::ACCENT_SOFT);
    p.galley(chip_r.min + vec2(7.0, 3.0), galley, theme::ACCENT);
    resp.on_hover_text(format!("{}\nContoh: {}", t.description, t.example))
}

fn layout_row(ui: &mut Ui, t: &Template, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    let bg = if on {
        theme::ACCENT_SOFT
    } else if resp.hovered() {
        theme::BG_HOVER
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(r, 8.0, bg);
    if on {
        ui.painter().rect_stroke(r, 8.0, Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
    }
    let l = t.layout();
    let thumb = Rect::from_min_size(r.min + vec2(6.0, 6.0), vec2(52.0, 40.0));
    ui.painter().rect_filled(thumb, 6.0, theme::PASTEBOARD);
    draw_spread(ui.painter(), thumb.shrink(5.0), &l, false);
    ui.painter().text(r.min + vec2(66.0, 10.0), egui::Align2::LEFT_TOP, t.name, egui::FontId::proportional(12.5), theme::TEXT);
    let (w, h) = l.size_mm();
    ui.painter().text(r.min + vec2(66.0, 28.0), egui::Align2::LEFT_TOP, format!("{} × {} cm", cm(w), cm(h)), egui::FontId::proportional(11.0), theme::TEXT_DIM);
    resp
}

fn form(ui: &mut Ui, d: &mut NewDialog) {
    let is_book = d.template.category == Category::Buku;
    kit::card(ui, "Identitas publikasi", Some(Icon::Publication), |ui| {
        kit::hint(ui, "Untuk katalog, ISSN, dan running title — kover diimpor sebagai gambar.");
        ui.add_space(6.0);
        let id = &mut d.identity;
        kit::grid(ui, "nd-id", |ui| {
            let mut row = |ui: &mut Ui, label: &str, v: &mut String, hint: &str| {
                kit::label(ui, label);
                ui.add(egui::TextEdit::singleline(v).hint_text(hint).desired_width(250.0).margin(vec2(8.0, 5.0)));
                ui.end_row();
            };
            row(ui, "Judul *", &mut id.title, "mis. Statistik Daerah Kota Contoh");
            row(ui, "Anak judul", &mut id.subtitle, "opsional");
            kit::label(ui, "Volume");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut id.volume).hint_text("1").desired_width(60.0).margin(vec2(8.0, 5.0)));
                ui.label(RichText::new("tahun").color(theme::TEXT_DIM));
                ui.add(egui::TextEdit::singleline(&mut id.year).hint_text(bps_pedoman::current_year().to_string()).desired_width(80.0).margin(vec2(8.0, 5.0)));
                let v = id.volume_text();
                if !v.is_empty() {
                    ui.label(RichText::new(v).size(11.5).color(theme::TEXT_DIM));
                }
            });
            ui.end_row();
            row(ui, "Wilayah BPS", &mut id.region, "mis. Provinsi Jawa Timur (kosong = BPS pusat)");
            if is_book {
                row(ui, "Nomor katalog", &mut id.catalog_no, "1102001.3500");
                row(ui, "Nomor publikasi", &mut id.publication_no, &format!("xxxx.{:02}xx", bps_pedoman::current_year() % 100));
            }
            row(ui, "ISSN", &mut id.issn, "opsional, mis. 0215-2010");
            row(ui, "Kota (kata pengantar)", &mut id.city, "mis. Surabaya");
            row(ui, "Penanda tangan", &mut id.signer, "nama jelas kepala BPS (dicetak tebal)");
            row(ui, "Jabatan", &mut id.signer_title, "kosong = Kepala Badan Pusat Statistik …");
        });
    });
    let l = &mut d.layout;
    kit::card(ui, "Kertas", Some(Icon::Page), |ui| {
        kit::grid(ui, "nd-paper", |ui| {
            kit::label(ui, "Ukuran");
            let current = l.paper.label();
            egui::ComboBox::from_id_salt("nd-paper-cb").selected_text(current).width(250.0).show_ui(ui, |ui| {
                for p in Paper::STANDARD {
                    ui.selectable_value(&mut l.paper, p, p.label());
                }
                let (w, h) = l.size_mm();
                ui.selectable_value(&mut l.paper, Paper::Custom { width_mm: w as u32, height_mm: h as u32 }, "Kustom…");
            });
            ui.end_row();
            if let Paper::Custom { width_mm, height_mm } = &mut l.paper {
                kit::label(ui, "Lebar × tinggi");
                ui.horizontal(|ui| {
                    let (mut w, mut h) = (*width_mm as f64 / 10.0, *height_mm as f64 / 10.0);
                    if kit::num(ui, &mut w, "cm", 5.0..=120.0, 0.1) {
                        *width_mm = (w * 10.0) as u32;
                    }
                    if kit::num(ui, &mut h, "cm", 5.0..=120.0, 0.1) {
                        *height_mm = (h * 10.0) as u32;
                    }
                });
                ui.end_row();
            }
            kit::label(ui, "Orientasi");
            if let Some(i) = kit::segmented(ui, &[(Seg::Text("Portrait"), "Tegak", l.orientation == Orientation::Portrait), (Seg::Text("Landscape"), "Mendatar", l.orientation == Orientation::Landscape)]) {
                l.orientation = [Orientation::Portrait, Orientation::Landscape][i];
            }
            ui.end_row();
            kit::label(ui, "Halaman");
            if let Some(i) = kit::segmented(ui, &[(Seg::Text("Bolak-balik"), "Halaman berhadapan (wajib untuk buku)", l.facing_pages), (Seg::Text("Tunggal"), "Satu sisi", !l.facing_pages)]) {
                l.facing_pages = i == 0;
            }
            ui.end_row();
            kit::label(ui, "Kolom");
            let mut cols = l.columns as f64;
            if kit::num(ui, &mut cols, "", 1.0..=3.0, 0.05) {
                l.columns = cols.round() as u8;
            }
            ui.end_row();
        });
    });
    kit::card(ui, "Margin", Some(Icon::FrameRect), |ui| {
        kit::grid(ui, "nd-margin", |ui| {
            let mut m = |ui: &mut Ui, label: &str, v: &mut f32| {
                kit::label(ui, label);
                let mut c = *v as f64 / 10.0;
                if kit::num(ui, &mut c, "cm", 0.0..=10.0, 0.02) {
                    *v = (c * 10.0) as f32;
                }
                ui.end_row();
            };
            m(ui, "Atas", &mut l.margins.top);
            m(ui, "Bawah", &mut l.margins.bottom);
            m(ui, if l.facing_pages { "Dalam (jilid)" } else { "Kiri" }, &mut l.margins.inside);
            m(ui, if l.facing_pages { "Luar" } else { "Kanan" }, &mut l.margins.outside);
        });
    });
    kit::card(ui, "Penomoran & teks", Some(Icon::PageNumber), |ui| {
        kit::grid(ui, "nd-num", |ui| {
            kit::label(ui, "Nomor halaman");
            egui::ComboBox::from_id_salt("nd-pn").selected_text(number_label(l.page_number)).width(250.0).show_ui(ui, |ui| {
                for p in [PageNumberPos::FooterOutside, PageNumberPos::FooterCenter, PageNumberPos::OutsideMargin, PageNumberPos::HeaderOutside] {
                    ui.selectable_value(&mut l.page_number, p, number_label(p));
                }
            });
            ui.end_row();
            kit::label(ui, "Running title");
            egui::ComboBox::from_id_salt("nd-rt").selected_text(rt_label(l.running_title)).width(250.0).show_ui(ui, |ui| {
                for p in [RunningTitlePos::Footer, RunningTitlePos::OutsideMargin, RunningTitlePos::Header, RunningTitlePos::None] {
                    ui.selectable_value(&mut l.running_title, p, rt_label(p));
                }
            });
            ui.end_row();
            kit::label(ui, "Huruf dasar");
            egui::ComboBox::from_id_salt("nd-font").selected_text(&l.base_font).width(250.0).show_ui(ui, |ui| {
                for f in ["Lato", "Arial", "Calibri", "Cambria", "Georgia", "Helvetica", "Segoe UI", "Times New Roman", "Verdana"] {
                    ui.selectable_value(&mut l.base_font, f.to_string(), f);
                }
            });
            ui.end_row();
            kit::label(ui, "Ukuran huruf");
            let mut s = l.base_size_pt as f64;
            if kit::num(ui, &mut s, "pt", 6.0..=72.0, 0.1) {
                l.base_size_pt = s as f32;
            }
            ui.end_row();
        });
        let mut num = l.chapter_numbering;
        if ui.checkbox(&mut num, "Penomoran bab & subbab (1.1, 1.1.1, 1.1.1.1)").changed() {
            l.chapter_numbering = num;
        }
    });
}

fn preview(ui: &mut Ui, d: &NewDialog) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 230.0), Sense::hover());
    ui.painter().rect_filled(r, 12.0, theme::PASTEBOARD);
    draw_spread(ui.painter(), r.shrink(22.0), &d.layout, true);
    ui.add_space(8.0);
    ui.vertical_centered(|ui| ui.label(RichText::new(meta_line(&d.layout)).color(theme::TEXT_DIM)));
    ui.add_space(12.0);
    let is_book = d.template.category == Category::Buku;
    let mut checks: Vec<Check> = structure_checks(&d.identity, d.template.sections, is_book);
    checks.extend(layout_checks(&d.layout, is_book));
    checks.sort_by_key(|c| c.level);
    ui.label(RichText::new("Cek pedoman").strong());
    ui.add_space(6.0);
    egui::ScrollArea::vertical().id_salt("nd-checks").show(ui, |ui| {
        for c in &checks {
            let (icon, color) = match c.level {
                Level::Error => (Icon::Warn, theme::ERR),
                Level::Warn => (Icon::Warn, theme::WARN),
                Level::Info => (Icon::Info, theme::TEXT_DIM),
                Level::Ok => (Icon::Check, theme::OK),
            };
            ui.horizontal_wrapped(|ui| {
                icons::small(ui, icon, color);
                ui.label(RichText::new(&c.text).size(12.0));
                ui.label(RichText::new(format!("  {}", c.reference)).size(11.0).color(theme::TEXT_DIM));
            });
            ui.add_space(2.0);
        }
    });
}

fn load_thumb(ctx: &egui::Context, path: &std::path::Path) -> Option<TextureHandle> {
    let f = std::fs::File::open(path).ok()?;
    let png = tataletak_format::read_preview(std::io::BufReader::new(f))?;
    let pm = tataletak_render::decode_pixmap(&png)?;
    let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data_as_u8_slice());
    Some(ctx.load_texture(format!("thumb-{}", path.display()), img, egui::TextureOptions::LINEAR))
}

fn recent_card(ui: &mut Ui, r: &Recent) -> egui::Response {
    let size = vec2(176.0, 228.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover = resp.hovered();
    let p = ui.painter_at(rect.expand(2.0));
    p.rect(rect, 12.0, if hover { theme::BG_HOVER } else { theme::BG_PANEL }, Stroke::new(1.0, if hover { theme::ACCENT } else { theme::LINE }), egui::StrokeKind::Inside);
    let area = Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(size.x - 20.0, 160.0));
    p.rect_filled(area, 8.0, theme::PASTEBOARD);
    match r.thumb.as_ref().and_then(|t| t.as_ref()) {
        Some(tex) => {
            let ts = tex.size_vec2();
            let s = (area.width() - 20.0) / ts.x;
            let s = s.min((area.height() - 20.0) / ts.y);
            let img = Rect::from_center_size(area.center(), ts * s);
            p.rect_filled(img.translate(vec2(2.0, 3.0)), 2.0, Color32::from_black_alpha(70));
            p.image(tex.id(), img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        None => icons::paint(&p, Rect::from_center_size(area.center(), vec2(36.0, 36.0)), Icon::Page, theme::TEXT_DIM),
    }
    p.text(pos2(rect.left() + 12.0, area.bottom() + 12.0), egui::Align2::LEFT_TOP, ellipsize(&r.name, 22), egui::FontId::proportional(13.0), theme::TEXT);
    p.text(pos2(rect.left() + 12.0, area.bottom() + 31.0), egui::Align2::LEFT_TOP, relative(r.modified), egui::FontId::proportional(11.0), theme::TEXT_DIM);
    resp.on_hover_text(r.path.display().to_string())
}

fn relative(t: SystemTime) -> String {
    let secs = SystemTime::now().duration_since(t).map(|d| d.as_secs()).unwrap_or(0);
    match secs {
        0..=59 => "baru saja".into(),
        60..=3599 => format!("{} menit lalu", secs / 60),
        3600..=86_399 => format!("{} jam lalu", secs / 3600),
        86_400..=2_592_000 => format!("{} hari lalu", secs / 86_400),
        _ => "lebih dari sebulan lalu".into(),
    }
}

fn number_label(p: PageNumberPos) -> &'static str {
    match p {
        PageNumberPos::FooterOutside => "Footer, sisi luar",
        PageNumberPos::FooterCenter => "Footer, tengah",
        PageNumberPos::OutsideMargin => "Samping luar bidang cetak",
        PageNumberPos::HeaderOutside => "Header (tidak lazim)",
    }
}

fn rt_label(p: RunningTitlePos) -> &'static str {
    match p {
        RunningTitlePos::Footer => "Footer",
        RunningTitlePos::OutsideMargin => "Samping luar bidang cetak",
        RunningTitlePos::Header => "Header (tidak lazim)",
        RunningTitlePos::None => "Tidak ada",
    }
}

pub fn apply(app: &mut Studio, action: Action) {
    match action {
        Action::Open(p) => app.open(&p),
        Action::Reveal(p) => reveal_in_finder(&p),
        Action::Delete(p) => {
            // Dokumen yang sedang terbuka tidak dihapus.
            let open = app.session.active().and_then(|d| d.path.clone()).is_some_and(|q| std::path::Path::new(&q) == p);
            if open {
                app.status = Some((false, "Tutup dokumen ini dulu sebelum menghapusnya.".into()));
                return;
            }
            app.status = Some(match move_to_trash(&p) {
                Ok(()) => (true, format!("\"{}\" dipindahkan ke Tempat Sampah.", p.file_name().map(|n| n.to_string_lossy()).unwrap_or_default())),
                Err(e) => (false, format!("Gagal menghapus: {e}")),
            });
            app.home.refresh();
        }
        Action::Create(t, id, l) => match crate::bps::create(&mut app.session, t, &id, &l) {
            Ok(warn) => {
                app.identity = id;
                app.home.visible = false;
                app.canvas.fit_pending = true;
                app.status = Some(if warn.is_empty() { (true, "Publikasi dibuat sesuai pedoman.".into()) } else { (false, format!("Dibuat dengan catatan: {}", warn.join("; "))) });
                let path = crate::paths::documents_dir().join(format!("{}.pubstat", safe_name(&app.identity.title)));
                if app.run("file.saveAs", serde_json::json!({ "path": path.to_string_lossy() })).is_some() {
                    app.home.refresh();
                }
            }
            Err(e) => app.status = Some((false, e)),
        },
    }
}

/// Menu klik kanan untuk sebuah dokumen.
fn file_menu(ui: &mut Ui, path: &std::path::Path, confirm: &mut Option<PathBuf>) -> Option<Action> {
    let mut out = None;
    if ui.button("Buka").clicked() {
        out = Some(Action::Open(path.to_path_buf()));
        ui.close();
    }
    if ui.button(if cfg!(target_os = "macos") { "Tampilkan di Finder" } else { "Tampilkan di folder" }).clicked() {
        out = Some(Action::Reveal(path.to_path_buf()));
        ui.close();
    }
    ui.separator();
    if ui.button(RichText::new("Hapus…").color(theme::ERR)).clicked() {
        *confirm = Some(path.to_path_buf());
        ui.close();
    }
    out
}

/// Buka Finder dengan berkas terpilih.
pub fn reveal_in_finder(p: &std::path::Path) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg("-R").arg(p).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = p.parent().map(|d| std::process::Command::new("xdg-open").arg(d).spawn());
}

/// Pindahkan berkas ke Tempat Sampah (macOS: lewat Finder, bisa dikembalikan).
fn move_to_trash(p: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let path = p.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!("tell application \"Finder\" to delete POSIX file \"{path}\"");
        let o = std::process::Command::new("osascript").arg("-e").arg(script).output().map_err(|e| e.to_string())?;
        if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
    }
    // Windows: ke Recycle Bin lewat PowerShell (Microsoft.VisualBasic), bisa dikembalikan.
    #[cfg(target_os = "windows")]
    {
        let path = p.to_string_lossy().replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile('{path}', 'OnlyErrorDialogs', 'SendToRecycleBin')"
        );
        let o = std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script]).output().map_err(|e| e.to_string())?;
        if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        std::fs::remove_file(p).map_err(|e| e.to_string())
    }
}

fn safe_name(title: &str) -> String {
    let s: String = title.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { ' ' }).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() { "Publikasi".into() } else { s.chars().take(80).collect() }
}
