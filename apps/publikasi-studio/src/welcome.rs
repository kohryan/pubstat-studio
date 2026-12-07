//! Pengantar dan catatan rilis yang tampil pada awal setiap sesi aplikasi.
use egui::{Color32, Frame, Margin, RichText, Stroke};
use crate::{icons::{self, Icon}, theme};

fn key() -> egui::Id { egui::Id::unique("pusaka-welcome") }
pub fn open(ctx: &egui::Context) { ctx.data_mut(|d| d.insert_temp(key(), true)); }
pub fn is_open(ctx: &egui::Context) -> bool { ctx.data(|d| d.get_temp::<bool>(key())).unwrap_or(false) }
pub fn dismiss(ctx: &egui::Context) { ctx.data_mut(|d| d.remove::<bool>(key())); }

fn entry(ui: &mut egui::Ui, title: &str, detail: &str) {
    ui.label(RichText::new(title).family(theme::medium()).size(12.0));
    ui.add(egui::Label::new(RichText::new(detail).color(theme::TEXT_DIM).size(11.5)).wrap());
    ui.add_space(12.0);
}

pub fn show(ctx: &egui::Context) {
    if !is_open(ctx) { return; }
    let mut close = false;
    let modal = egui::Modal::new(key()).frame(Frame::new().fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0, theme::LINE)).corner_radius(4).inner_margin(Margin::same(0)))
        .show(ctx, |ui| {
            ui.set_width(680.0f32.min(ctx.content_rect().width() - 48.0));
            Frame::new().fill(theme::BG_BAR).inner_margin(Margin::same(24)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(60.0,60.0), egui::Sense::hover());
                    crate::logo::paint(ui, r);
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Pusaka Studio").size(25.0).family(theme::medium()));
                        ui.label(RichText::new("Publikasi Statistik in One App Studio").size(12.0).color(theme::TEXT_DIM));
                        ui.label(RichText::new(format!("Versi {}  /  2 Desember 2026", env!("CARGO_PKG_VERSION"))).size(10.5).color(theme::TEXT_DIM));
                    });
                });
            });
            Frame::new().inner_margin(Margin::same(24)).show(ui, |ui| {
                egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 260.0).max(200.0)).show(ui, |ui| {
                    ui.label(RichText::new("Dari naskah hingga siap terbit.").size(18.0).family(theme::medium()));
                    ui.add(egui::Label::new("Susun naskah, tata halaman, dan kelola publikasi statistik dalam satu ruang kerja.").wrap());
                    ui.add_space(22.0);
                    ui.columns(2, |cols| {
                        cols[0].label(RichText::new("RUANG KERJA").size(10.0).color(theme::ACCENT));
                        cols[0].add_space(12.0);
                        entry(&mut cols[0], "Teks, tabel, dan gambar", "Format karakter, paragraf, gaya, tabel statistik, dan keterangan otomatis.");
                        entry(&mut cols[0], "Tata letak publikasi", "Halaman induk, margin, folio, desain, dan daftar otomatis sesuai alur publikasi BPS.");
                        entry(&mut cols[0], "Buku dan pertukaran dokumen", "Kelola bab, impor Word dan InDesign, lalu ekspor ke PDF, DOCX, atau IDML.");
                        cols[1].label(RichText::new("YANG BARU DI VERSI INI").size(10.0).color(theme::ACCENT));
                        cols[1].add_space(12.0);
                        entry(&mut cols[1], "Identitas Pusaka Studio", "Logo gunungan-buku, tipografi netral, dan antarmuka hitam dengan aksen biru.");
                        entry(&mut cols[1], "Panel yang lebih terarah", "Dock ikon fitur, kolom properti sejajar, serta kontrol yang ringkas dan responsif.");
                        entry(&mut cols[1], "Alur file lebih aman", "Cadangan sebelum penimpaan, perlindungan bab konversi, dan ukuran halaman PDF campuran.");
                    });
                    ui.separator();
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(RichText::new("INDD/INDB dibuka melalui impor atau konversi. Tinjau kembali font dan tata letak hasil konversi sebelum publikasi final.").size(10.5).color(theme::TEXT_DIM)).wrap());
                });
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    icons::small(ui, Icon::Info, theme::TEXT_DIM);
                    ui.label(RichText::new("Dokumen Anda tersimpan secara lokal.").size(10.5).color(theme::TEXT_DIM));
                    crate::kit::right(ui, |ui| {
                        if ui.add(egui::Button::new(RichText::new("Mulai bekerja").family(theme::medium()).color(Color32::WHITE))
                            .fill(theme::ACCENT).min_size(egui::vec2(130.0,30.0))).clicked() { close = true; }
                    });
                });
            });
        });
    if close || modal.should_close() { dismiss(ctx); }
}

#[cfg(test)]
mod tests {
    #[test]
    fn introduction_can_be_dismissed_and_reopened() {
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        super::open(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| super::show(ui.ctx()));
        output.textures_delta.clear();
        assert!(super::is_open(&ctx));
        let mut output = ctx.run_ui(egui::RawInput { events: vec![egui::Event::Key {
            key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE,
        }], ..Default::default() }, |ui| super::show(ui.ctx()));
        output.textures_delta.clear();
        assert!(!super::is_open(&ctx));
        super::open(&ctx);
        assert!(super::is_open(&ctx));
    }
}
