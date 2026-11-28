//! Jendela Publikasi Studio: bilah menu, bilah kontrol, kotak alat, kanvas, panel, bilah status.

use std::path::PathBuf;

use egui::{Frame, Margin, RichText};
use serde_json::{Value, json};
use tataletak_engine::{Session, UiRequest};

use crate::canvas::Canvas;
use crate::home::Home;
use crate::icons::{self, Icon};
use crate::panels::{self, Panel};
use crate::theme;
use crate::{controlbar, menus};

pub struct Studio {
    pub session: Session,
    pub canvas: Canvas,
    pub home: Home,
    pub panel: Panel,
    pub fonts: Vec<String>,
    /// Pesan di bilah status: (berhasil?, teks).
    pub status: Option<(bool, String)>,
    /// Identitas publikasi dokumen aktif (untuk panel Publikasi).
    pub identity: bps_pedoman::Identity,
    /// Tab dokumen yang terbuka.
    pub tabs: crate::tabs::Tabs,
}

impl Studio {
    pub fn new(ctx: &egui::Context, files: Vec<PathBuf>) -> Self {
        theme::apply(ctx);
        tataletak_fonts::FontDb::global().scan_in_background();
        let mut session = Session::new();
        session.recovery_dir = Some(crate::paths::recovery_dir());
        let mut s = Self {
            session,
            canvas: Canvas::default(),
            home: Home::new(),
            panel: Panel::Text,
            fonts: Vec::new(),
            status: None,
            identity: bps_pedoman::Identity::default(),
            tabs: crate::tabs::Tabs::default(),
        };
        for f in files {
            s.open(&f);
        }
        s
    }

    pub fn has_doc(&self) -> bool {
        self.session.active().is_some()
    }

    /// Jalankan perintah mesin; kegagalan tampil di bilah status.
    pub fn run(&mut self, id: &str, params: Value) -> Option<Value> {
        match self.session.execute(id, &params) {
            Ok(v) => Some(v),
            Err(e) => {
                self.status = Some((false, format!("{}: {e}", menus::label_of(id))));
                None
            }
        }
    }

    pub fn open(&mut self, path: &std::path::Path) {
        let p = path.to_string_lossy().to_string();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let cmd = match ext.as_str() {
            "idml" => "file.openIdml",
            _ => "file.open",
        };
        if self.run(cmd, json!({ "path": p })).is_some() {
            self.status = Some((true, format!("Dibuka: {}", path.display())));
            self.canvas.fit_pending = true;
            self.home.visible = false;
            self.identity = crate::bps::read_identity(self);
        }
    }

    /// Perbarui Daftar Isi/Tabel/Gambar diam-diam (bila dokumen punya halaman Daftar Isi).
    pub fn refresh_lists(&mut self) {
        let _ = crate::lists::update_all(&mut self.session);
        crate::bps::update_page_count(&mut self.session);
        crate::bps::ensure_keeps(&mut self.session);
    }

    pub fn save(&mut self, as_new: bool) {
        self.refresh_lists();
        let path = self.session.active().and_then(|d| d.path.clone());
        match path {
            Some(p) if !as_new => {
                if self.run("file.save", json!({ "path": p })).is_some() {
                    self.status = Some((true, "Tersimpan.".into()));
                }
            }
            _ => {
                let title = self.session.active().map(|d| d.title()).unwrap_or_else(|| "Publikasi".into());
                let picked = rfd::FileDialog::new()
                    .set_directory(crate::paths::documents_dir())
                    .set_file_name(format!("{title}.pubstat"))
                    .add_filter("Pubstat Studio", &["pubstat"])
                    .add_filter("IDML", &["idml"])
                    .save_file();
                if let Some(p) = picked
                    && self.run("file.saveAs", json!({ "path": p.to_string_lossy() })).is_some()
                {
                    self.status = Some((true, format!("Tersimpan: {}", p.display())));
                }
            }
        }
    }

    pub fn export_pdf(&mut self) {
        self.refresh_lists();
        let title = self.session.active().map(|d| d.title()).unwrap_or_else(|| "Publikasi".into());
        if let Some(p) = rfd::FileDialog::new().set_directory(crate::paths::documents_dir()).set_file_name(format!("{title}.pdf")).add_filter("PDF", &["pdf"]).save_file()
            && self.run("file.exportPdf", json!({ "path": p.to_string_lossy() })).is_some()
        {
            self.status = Some((true, format!("PDF diekspor: {}", p.display())));
        }
    }

    /// Tempatkan gambar seperti di Word: ke bingkai terpilih bila ada, jika tidak di tengah
    /// halaman yang tampil (lebar ±60% area isi) dengan lilit teks kotak.
    pub fn place_image(&mut self) {
        let Some(p) = pick_image("Tempatkan gambar") else { return };
        let into_frame = self.session.active().and_then(|d| {
            let id = *d.selection.items.first()?;
            (d.selection.items.len() == 1 && d.selection.text.is_none() && d.doc.item(id)?.text_frame().is_none()).then_some(id.0)
        });
        if let Some(frame) = into_frame {
            if self.run("file.place", json!({ "path": p, "frame": frame })).is_some() {
                let _ = self.session.execute("object.fit", &json!({ "mode": "fitProportionally" }));
            }
            return;
        }
        // Gambar konten: tertambat di alur teks dengan nomor, judul, dan sumber (pedoman 4.4.3).
        let fig = crate::panels::current_figure();
        crate::components::insert_figure(self, &p, &fig);
        let status = self.status.take();
        self.refresh_lists();
        self.status = status;
    }

    /// Gambar bebas (dekorasi, ilustrasi tanpa keterangan): di tengah halaman, lilit teks kotak.
    pub fn place_free_image(&mut self) {
        let Some(p) = pick_image("Tempatkan gambar bebas") else { return };
        let target = crate::bps::page_in_view(self).and_then(|abs| {
            let st = self.session.active()?;
            let mut n = 0;
            for (si, sp) in st.doc.spreads.iter().enumerate() {
                for pg in &sp.pages {
                    if n == abs {
                        let body = pg.width - pg.margins.inside - pg.margins.outside;
                        let w = (body * 0.6).max(60.0);
                        return Some((si, pg.x + (pg.width - w) / 2.0, pg.height * 0.3, w));
                    }
                    n += 1;
                }
            }
            None
        });
        let params = match target {
            Some((si, x, y, w)) => json!({ "path": p, "spread": si, "x": x, "y": y, "width": w }),
            None => json!({ "path": p }),
        };
        if self.run("file.place", params).is_some() && target.is_some() {
            let _ = self.session.execute("object.textWrap", &json!({ "mode": "boundingBox", "offset": 6 }));
            self.status = Some((true, "Gambar ditempatkan dengan lilit teks Kotak. Seret untuk memindah, tarik pegangan untuk mengubah ukuran (⇧ = proporsional).".into()));
        }
    }

    /// Permintaan dialog/berkas dari alat dan perintah mesin.
    fn handle_requests(&mut self) {
        let reqs = std::mem::take(&mut self.session.ui_requests);
        for r in reqs {
            match r {
                UiRequest::Pick { purpose, params } => match purpose.as_str() {
                    "place" => {
                        if let Some(p) = pick_image("Tempatkan gambar") {
                            let mut params = params;
                            params["path"] = json!(p);
                            self.run("file.place", params);
                        }
                    }
                    "open" => {
                        if let Some(p) = rfd::FileDialog::new().pick_file() {
                            self.open(&p);
                        }
                    }
                    "saveAs" => self.save(true),
                    "export" => self.export_pdf(),
                    _ => {}
                },
                UiRequest::Dialog { id, .. } => {
                    // Dialog yang belum punya tampilan sendiri: arahkan ke panel yang sesuai.
                    self.status = Some((true, format!("Gunakan panel di kanan untuk: {id}")));
                }
                UiRequest::View { params } => {
                    if let Some(z) = params.get("zoom").and_then(Value::as_f64) {
                        self.canvas.zoom = z;
                    }
                }
            }
        }
    }

    /// Salin/potong pilihan (teks berformat atau objek) ke papan klip aplikasi dan sistem.
    pub fn copy(&mut self, ctx: &egui::Context, cut: bool) {
        let id = if cut { "edit.cut" } else { "edit.copy" };
        let Some(v) = self.run(id, json!({})) else { return };
        let text = v.get("text").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| tataletak_engine::cmd::copied_objects_text(&self.session));
        ctx.copy_text(text);
        self.status = Some((true, if cut { "Dipotong ke papan klip." } else { "Disalin ke papan klip." }.into()));
    }

    /// Tempel: teks/objek yang disalin di sini (dengan format), teks dari aplikasi lain, atau
    /// markup SVG (dari Illustrator/Figma/peramban) sebagai objek vektor yang bisa diedit.
    pub fn paste(&mut self, text: Option<String>) {
        let typing = self.session.wants_text();
        let spread = crate::bps::page_in_view(self).and_then(|abs| {
            let st = self.session.active()?;
            let mut n = 0;
            st.doc.spreads.iter().position(|sp| {
                n += sp.pages.len();
                abs < n
            })
        });
        let spread = spread.unwrap_or(0);
        match text {
            Some(t) if !typing && tataletak_engine::cmd::is_svg_markup(&t) => {
                if self.run("edit.pasteSvg", json!({ "svg": t, "spread": spread })).is_some() {
                    self.status = Some((true, "Grafik SVG ditempel sebagai objek vektor.".into()));
                }
            }
            Some(t) => {
                self.run("edit.paste", json!({ "text": t, "spread": spread }));
            }
            None => {
                self.run("edit.paste", json!({ "spread": spread }));
            }
        }
    }

    /// ⌘C/⌘X/⌘V tiba sebagai event Copy/Cut/Paste. Saat kolom isian (bukan kanvas) yang fokus,
    /// biarkan kolom itu yang menanganinya.
    fn clipboard(&mut self, ctx: &egui::Context) {
        let focused = ctx.memory(|m| m.focused());
        let field = focused.is_some() && focused != self.canvas.widget_id;
        if field || !self.has_doc() {
            return;
        }
        let events = ctx.input_mut(|i| {
            let (clip, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut i.events).into_iter().partition(|e| matches!(e, egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_)));
            i.events = rest;
            clip
        });
        for e in events {
            match e {
                egui::Event::Copy => self.copy(ctx, false),
                egui::Event::Cut => self.copy(ctx, true),
                egui::Event::Paste(t) => self.paste(Some(t)),
                _ => {}
            }
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        self.clipboard(ctx);
        // Fokus di kanvas bukan "mengetik"; hanya kolom isian atau alat teks yang aktif.
        let focused = ctx.memory(|m| m.focused());
        let field = focused.is_some() && focused != self.canvas.widget_id;
        let typing = field || self.canvas.text_mode;
        let cmd = |k: egui::Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, k));
        let cmd_shift = |k: egui::Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, k));
        if cmd_shift(egui::Key::Z) {
            self.run("edit.redo", json!({}));
        } else if cmd(egui::Key::Z) {
            self.run("edit.undo", json!({}));
        }
        if cmd_shift(egui::Key::S) {
            self.save(true);
        } else if cmd(egui::Key::S) {
            self.save(false);
        }
        if cmd(egui::Key::W) {
            crate::tabs::close_active(self);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::Tab)) {
            crate::tabs::cycle(self, -1);
        } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Tab)) {
            crate::tabs::cycle(self, 1);
        }
        if cmd(egui::Key::N) {
            self.home.open_new();
        }
        if cmd(egui::Key::O)
            && let Some(p) = rfd::FileDialog::new().add_filter("Publikasi", &["pubstat", "designcraft", "idml", "indd"]).pick_file()
        {
            self.open(&p);
        }
        if cmd(egui::Key::D) {
            self.place_image();
        }
        if cmd(egui::Key::E) {
            self.export_pdf();
        }
        // Format teks ala Word (alat Teks aktif): tebal, miring, garis bawah; ⌘A pilih semua.
        if !field && self.has_doc() {
            if cmd(egui::Key::A) {
                self.run("edit.selectAll", json!({}));
            }
            if self.canvas.text_mode
                && let Some(ts) = crate::selinfo::text_state(self)
            {
                let (b, i) = (crate::selinfo::is_bold(&ts.style), crate::selinfo::is_italic(&ts.style));
                if cmd(egui::Key::B) {
                    self.run("type.char", json!({ "attrs": { "fontStyle": crate::selinfo::with_flags(!b, i) } }));
                }
                if cmd(egui::Key::I) {
                    self.run("type.char", json!({ "attrs": { "fontStyle": crate::selinfo::with_flags(b, !i) } }));
                }
                if cmd(egui::Key::U) {
                    self.run("type.char", json!({ "attrs": { "underline": !ts.underline } }));
                }
            }
        }
        if !typing && self.has_doc() {
            for (key, tool) in [
                (egui::Key::V, "selection"),
                (egui::Key::A, "directSelection"),
                (egui::Key::T, "type"),
                (egui::Key::F, "rectangleFrame"),
                (egui::Key::M, "rectangle"),
                (egui::Key::L, "ellipse"),
                (egui::Key::P, "pen"),
                (egui::Key::H, "hand"),
                (egui::Key::Z, "zoom"),
                (egui::Key::I, "eyedropper"),
            ] {
                if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key)) {
                    self.canvas.textbox = false;
                    self.session.set_tool(tool);
                }
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::T)) {
                self.canvas.textbox = true;
                self.session.set_tool("selection");
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete) || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)) {
                self.run("edit.clear", json!({}));
            }
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("ps-menu")
            .exact_size(42.0)
            .frame(Frame::new().fill(theme::BG_APP).inner_margin(Margin::symmetric(10, 4)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if cfg!(target_os = "macos") {
                        // Tombol jendela macOS berukuran tetap (±72 pt dari tepi), tidak ikut
                        // zoom antarmuka (⌘−/⌘+): ruang kosongnya dihitung ulang per zoom.
                        let zoom = ui.ctx().zoom_factor().max(0.3);
                        ui.add_space((86.0 / zoom - 10.0).max(0.0));
                    }
                    let (r, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
                    crate::logo::paint(ui, r);
                    ui.add_space(4.0);
                    menus::menu_bar(self, ui);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.has_doc() && ui.add(egui::Button::new(RichText::new("Ekspor PDF").strong()).fill(theme::ACCENT)).on_hover_text("Ekspor publikasi ke PDF (⌘E)").clicked() {
                            self.export_pdf();
                        }
                        if icons::button(ui, Icon::Home, 26.0, self.home.visible, "Beranda").clicked() {
                            self.home.visible = !self.home.visible;
                        }
                        if self.has_doc() {
                            if icons::button(ui, Icon::Redo, 26.0, false, "Ulangi (⇧⌘Z)").clicked() {
                                self.run("edit.redo", json!({}));
                            }
                            if icons::button(ui, Icon::Undo, 26.0, false, "Urungkan (⌘Z)").clicked() {
                                self.run("edit.undo", json!({}));
                            }
                        }
                        if let Some(d) = self.session.active() {
                            let dirty = d.is_dirty();
                            ui.label(RichText::new(format!("{}{}", d.title(), if dirty { " •" } else { "" })).color(theme::TEXT_DIM));
                        }
                    });
                });
            });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("ps-status")
            .exact_size(26.0)
            .frame(Frame::new().fill(theme::BG_APP).inner_margin(Margin::symmetric(12, 3)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if let Some(d) = self.session.active() {
                        let pages = d.doc.page_count();
                        let size = d.doc.spreads.first().and_then(|s| s.pages.first()).map(|p| format!(" · {} × {} cm", crate::units::cm(p.width), crate::units::cm(p.height))).unwrap_or_default();
                        ui.label(RichText::new(format!("{pages} halaman{size}")).color(theme::TEXT_DIM));
                        ui.separator();
                        ui.label(RichText::new(format!("Alat: {}", menus::tool_label(self.session.tool_id()))).color(theme::TEXT_DIM));
                    }
                    // Pesan status hilang sendiri setelah 6 detik.
                    let now = ui.input(|i| i.time);
                    let key = ui.make_persistent_id("ps-status-msg");
                    if let Some((ok, msg)) = self.status.clone() {
                        let (last, since) = ui.data(|d| d.get_temp::<(String, f64)>(key)).unwrap_or_default();
                        let since = if last == msg { since } else { now };
                        ui.data_mut(|d| d.insert_temp(key, (msg.clone(), since)));
                        if now - since > 6.0 {
                            self.status = None;
                        } else {
                            ui.separator();
                            crate::icons::small(ui, if ok { Icon::Check } else { Icon::Warn }, if ok { theme::OK } else { theme::ERR });
                            ui.label(RichText::new(msg).color(if ok { theme::TEXT } else { theme::ERR }));
                            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.has_doc() {
                            if ui.small_button("Sesuaikan").on_hover_text("Tampilkan spread utuh").clicked() {
                                self.canvas.fit_pending = true;
                            }
                            ui.separator();
                            let g = self.canvas.show_grid;
                            if crate::icons::button(ui, Icon::Grid, 20.0, g, "Grid dokumen: tampilkan & snap ke grid").clicked() {
                                self.canvas.show_grid = !g;
                                self.canvas.snap.snap_to_document_grid = !g;
                            }
                            let on = self.canvas.snap.snap_to_guides && self.canvas.snap.smart_guides;
                            if crate::icons::button(ui, Icon::Magnet, 20.0, on, "Snap ke tepi halaman/margin/panduan + panduan cerdas").clicked() {
                                self.canvas.snap.snap_to_guides = !on;
                                self.canvas.snap.smart_guides = !on;
                                self.canvas.snap.align_edges = !on;
                                self.canvas.snap.align_centers = !on;
                            }
                            let mut pct = (self.canvas.zoom * 100.0).round();
                            if crate::kit::number(ui, &mut pct, "%", 5.0..=4000.0, 10.0, 0, 64.0) {
                                self.canvas.set_zoom_centered(pct / 100.0);
                            }
                        }
                    });
                });
            });
    }
}

pub fn pick_image(title: &str) -> Option<String> {
    rfd::FileDialog::new()
        .set_title(title)
        .add_filter("Gambar", &["png", "jpg", "jpeg", "tif", "tiff", "psd", "pdf", "webp", "svg", "eps", "ai"])
        .pick_file()
        .map(|p| p.to_string_lossy().into_owned())
}

impl eframe::App for Studio {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.fonts.is_empty() && tataletak_fonts::FontDb::global().families().len() > 1 {
            self.fonts = tataletak_fonts::FontDb::global().families();
        }
        self.handle_requests();
        self.shortcuts(&ctx);
        crate::tabs::sync(self);
        self.top_bar(ui);
        crate::tabs::bar(self, ui);
        crate::tabs::confirm_dialog(self, &ctx);
        crate::tabs::sync(self);
        if !self.has_doc() || self.home.visible {
            self.status_bar(ui);
            if let Some(action) = self.home.ui(ui) {
                crate::home::apply(self, action);
            }
            return;
        }
        egui::Panel::top("ps-control")
            .exact_size(44.0)
            .frame(Frame::new().fill(theme::BG_BAR).inner_margin(Margin::symmetric(12, 6)))
            .show(ui, |ui| controlbar::show(self, ui));
        self.status_bar(ui);
        egui::Panel::left("ps-tools")
            .exact_size(60.0)
            .resizable(false)
            .frame(Frame::new().fill(theme::BG_APP).inner_margin(Margin::symmetric(6, 10)))
            .show(ui, |ui| crate::tools::show(self, ui));
        egui::Panel::right("ps-panels")
            .default_size(350.0)
            .size_range(300.0..=460.0)
            .resizable(true)
            .frame(Frame::new().fill(theme::BG_PANEL))
            .show(ui, |ui| panels::show(self, ui));
        egui::CentralPanel::no_frame().frame(Frame::new().fill(theme::PASTEBOARD)).show(ui, |ui| {
            crate::canvas::show(self, ui);
            let ctx = ui.ctx().clone();
            crate::panels::table_dialog(self, &ctx);
            crate::panels::appendix_dialog(self, &ctx);
        });
    }

    fn on_exit(&mut self) {
        // Dokumen yang belum tersimpan tetap ada di folder pemulihan untuk dibuka lagi.
        let _ = self.session.execute("file.recovery.save", &json!({}));
    }
}
