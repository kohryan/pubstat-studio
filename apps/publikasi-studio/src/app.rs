//! Jendela Pusaka Studio: bilah menu, bilah kontrol, kotak alat, kanvas, panel, bilah status.

use std::path::{Path, PathBuf};

use egui::{Frame, Margin, RichText};
use serde_json::{Value, json};
use tataletak_engine::{Session, UiRequest};

use crate::canvas::Canvas;
use crate::home::Home;
use crate::icons::{self, Icon};
use crate::panels::{self, Panel};
use crate::theme;
use crate::{controlbar, menus};

pub(crate) const OPEN_FILE_EXTENSIONS: &[&str] = &["pubstat", "designcraft", crate::book::EXT, "idml", "indd", "indb", "docx", "doc", "pdf"];

fn supports_file_drop(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| {
        let ext = ext.to_ascii_lowercase();
        OPEN_FILE_EXTENSIONS.contains(&ext.as_str()) || crate::word::is_word(&ext)
    })
}

fn import_message(mut message: String, opened: &Value) -> String {
    let warnings: Vec<_> = opened["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if !warnings.is_empty() {
        message.push_str(&format!(" Catatan impor: {}", warnings.join(" · ")));
    }
    message
}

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
    /// Buku yang terbuka (jendela Buku) dan pekerjaan latar belakangnya.
    pub book: crate::bookui::BookUi,
}

impl Studio {
    pub fn new(ctx: &egui::Context, files: Vec<PathBuf>) -> Self {
        theme::apply(ctx);
        crate::welcome::open(ctx);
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
            book: crate::bookui::BookUi::default(),
        };
        for f in files {
            s.open(&f);
        }
        // Uji tampilan: kursor teks di cerita terpanjang (PUBSTAT_UJI_TEKS=1).
        if std::env::var_os("PUBSTAT_UJI_TEKS").is_some()
            && let Some(sid) = s.session.active().and_then(|st| st.doc.stories.iter().max_by_key(|(_, v)| v.text.len()).map(|(k, _)| k.0))
        {
            s.session.set_tool("type");
            s.run("text.select", json!({ "story": sid, "anchor": 0, "focus": 6 }));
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
        if ext == crate::book::EXT {
            crate::bookui::open_book(self, path);
            return;
        }
        if ext == "indb" {
            crate::bookui::open_indb(self, path);
            return;
        }
        if ext == "indd" {
            // InDesign: pembaca .indd bawaan, lalu .idml pendamping, lalu Adobe InDesign.
            match crate::book::open_indd(&mut self.session, path) {
                Ok((how, opened)) => {
                    self.status = Some((true, import_message(format!("InDesign dibuka ({how}): {}. Hasil konversi dapat berbeda dari asli; Simpan menjadi .pubstat.", path.display()), &opened)));
                    self.canvas.fit_pending = true;
                    self.home.visible = false;
                    self.identity = crate::bps::read_identity(self);
                }
                Err(e) => self.status = Some((false, e)),
            }
            return;
        }
        if ext == "pdf" {
            match crate::pdf::open(&mut self.session, path) {
                Ok(o) => {
                    let mut msg = format!("PDF dibuka: {} halaman, {} paragraf bisa diedit. Latar halaman terkunci di lapisan \"Halaman PDF\".", o.pages, o.paragraphs);
                    if !o.warnings.is_empty() {
                        msg.push_str(&format!(" Catatan: {}", o.warnings.join(" · ")));
                    }
                    self.status = Some((true, msg));
                    self.canvas.fit_pending = true;
                    self.home.visible = false;
                    self.identity = crate::bps::read_identity(self);
                }
                Err(e) => self.status = Some((false, e)),
            }
            return;
        }
        if crate::word::is_word(&ext) {
            match crate::word::open(&mut self.session, path) {
                Ok(o) => {
                    let mut msg = format!("Dokumen Word dibuka: {} ({} gambar).", path.display(), o.images);
                    if !o.warnings.is_empty() {
                        msg.push_str(&format!(" Catatan: {}", o.warnings.join(" · ")));
                    }
                    self.status = Some((true, msg));
                    self.canvas.fit_pending = true;
                    self.home.visible = false;
                    self.identity = crate::bps::read_identity(self);
                }
                Err(e) => self.status = Some((false, e)),
            }
            return;
        }
        let cmd = match ext.as_str() {
            "idml" => "file.openIdml",
            _ => "file.open",
        };
        if let Some(opened) = self.run(cmd, json!({ "path": p })) {
            self.status = Some((true, import_message(format!("Dibuka: {}", path.display()), &opened)));
            self.canvas.fit_pending = true;
            self.home.visible = false;
            self.identity = crate::bps::read_identity(self);
        }
    }

    fn handle_file_drop(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input_mut(|input| std::mem::take(&mut input.raw.dropped_files));
        if dropped.is_empty() {
            let hover = ctx.input(|input| {
                let files = &input.raw.hovered_files;
                (!files.is_empty()).then(|| files.iter().any(|file| file.path.as_deref().is_none_or(supports_file_drop)))
            });
            if let Some(supported) = hover {
                let rect = ctx.content_rect();
                let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("ps-file-drop")));
                let (label, accent) = if supported {
                    ("Lepas untuk membuka berkas", theme::ACCENT)
                } else {
                    ("Format berkas tidak didukung", theme::ERR)
                };
                painter.rect_filled(rect, 0.0, theme::BG_APP.gamma_multiply(0.88));
                painter.rect_stroke(rect.shrink(6.0), 4.0, egui::Stroke::new(2.0, accent), egui::StrokeKind::Inside);
                painter.text(rect.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::new(20.0, theme::medium()), theme::TEXT);
            }
            return;
        }

        let mut accepted = false;
        let mut failures = Vec::new();
        for file in dropped {
            let path = file.path();
            if !supports_file_drop(path) || path.is_dir() {
                let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
                failures.push(format!("Format berkas {name} tidak didukung."));
                continue;
            }
            self.status = None;
            self.open(path);
            if let Some((false, error)) = &self.status {
                failures.push(error.clone());
            } else {
                accepted = true;
            }
        }
        if accepted {
            crate::welcome::dismiss(ctx);
        }
        if !failures.is_empty() {
            self.status = Some((false, failures.join(" · ")));
        }
    }

    /// Perbarui Daftar Isi/Tabel/Gambar diam-diam (bila dokumen punya halaman Daftar Isi).
    pub fn refresh_lists(&mut self) {
        let _ = crate::lists::update_all(&mut self.session);
        crate::bps::update_page_count(&mut self.session);
        crate::bps::ensure_keeps(&mut self.session);
    }

    pub fn save(&mut self, as_new: bool) {
        let source = self.session.active().and_then(|d| d.path.clone());
        let word = source.as_ref().is_some_and(|p| std::path::Path::new(p).extension().is_some_and(|e| e.eq_ignore_ascii_case("docx")));
        let path = source.filter(|p| word || tataletak_engine::cmd::book::is_native_chapter(p));
        match path {
            Some(p) if !as_new => {
                match self.save_to_path(std::path::Path::new(&p)) {
                    Ok(saved) => self.status = Some((true, import_message(format!("Tersimpan: {}", saved["path"].as_str().unwrap_or(&p)), &saved))),
                    Err(e) => self.status = Some((false, e)),
                }
            }
            _ => {
                let title = self.session.active().map(|d| d.title()).unwrap_or_else(|| "Publikasi".into());
                // Nama dari berkas asli tanpa ekstensinya ("Bab01.idml" → "Bab01.pubstat"),
                // disimpan di folder berkas aslinya bila ada.
                let title = ["idml", "indd", "docx", "doc", "pdf", "pubstat"].iter().fold(title, |t, e| t.strip_suffix(&format!(".{e}")).map(str::to_string).unwrap_or(t));
                let folder = self
                    .session
                    .active()
                    .and_then(|d| d.path.clone())
                    .and_then(|p| std::path::Path::new(&p).parent().map(|x| x.to_path_buf()))
                    .unwrap_or_else(crate::paths::documents_dir);
                let dialog = rfd::FileDialog::new()
                    .set_directory(folder)
                    .set_file_name(format!("{title}.{}", if word { "docx" } else { "pubstat" }));
                let dialog = if word {
                    dialog.add_filter("Word", &["docx"]).add_filter("Pusaka Studio", &["pubstat"])
                } else {
                    dialog.add_filter("Pusaka Studio", &["pubstat"]).add_filter("Word", &["docx"])
                };
                if let Some(p) = dialog.add_filter("IDML", &["idml"]).save_file() {
                    match self.save_to_path(&p) {
                        Ok(saved) => self.status = Some((true, import_message(format!("Tersimpan: {}", saved["path"].as_str().unwrap_or_default()), &saved))),
                        Err(e) => self.status = Some((false, e)),
                    }
                }
            }
        }
    }

    /// Jalur simpan bersama untuk editor dan bab yang disimpan otomatis oleh Book.
    pub(crate) fn save_to_path(&mut self, path: &std::path::Path) -> Result<Value, String> {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if !matches!(ext.as_str(), "docx" | "pubstat" | "designcraft" | "idml" | "") {
            return Err(format!("Simpan {} sebagai .docx atau .pubstat terlebih dahulu.", path.display()));
        }
        self.refresh_lists();
        match ext.as_str() {
            "docx" => crate::word::save(&mut self.session, path).map(|()| json!({"path": path.to_string_lossy()})),
            _ => self.session.execute("file.save", &json!({ "path": path.to_string_lossy() })).map_err(|e| e.to_string()),
        }
    }

    pub fn export_pdf(&mut self) {
        self.refresh_lists();
        let title = self.session.active().map(|d| d.title()).unwrap_or_else(|| "Publikasi".into());
        if let Some(p) = rfd::FileDialog::new().set_directory(crate::paths::documents_dir()).set_file_name(format!("{title}.pdf")).add_filter("PDF", &["pdf"]).save_file()
            && let Some(exported) = self.run("file.exportPdf", json!({ "path": p.to_string_lossy() }))
        {
            self.status = Some((true, import_message(format!("PDF diekspor: {}", p.display()), &exported)));
        }
    }

    /// Ekspor ke Word (.docx): teks, gaya, tabel, dan gambar.
    pub fn export_docx(&mut self) {
        self.refresh_lists();
        let title = self.session.active().map(|d| d.title()).unwrap_or_else(|| "Publikasi".into());
        let title = title.trim_end_matches(".pubstat").trim_end_matches(".docx").to_string();
        let Some(p) = rfd::FileDialog::new().set_directory(crate::paths::documents_dir()).set_file_name(format!("{title}.docx")).add_filter("Word", &["docx"]).save_file() else {
            return;
        };
        match crate::docx_export::export(&self.session, &p) {
            Ok(x) => self.status = Some((true, format!("Word diekspor: {} ({} paragraf, {} tabel, {} gambar)", p.display(), x.paragraphs, x.tables, x.images))),
            Err(e) => self.status = Some((false, e)),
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

    /// Menu Tempel membaca clipboard sistem melalui event yang sama dengan ⌘V.
    pub fn request_paste(&self, ctx: &egui::Context) {
        if let Some(id) = self.canvas.widget_id {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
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
        if !field {
            if cmd_shift(egui::Key::Z) {
                self.run("edit.redo", json!({}));
            } else if cmd(egui::Key::Z) {
                self.run("edit.undo", json!({}));
            }
        }
        if cmd_shift(egui::Key::S) {
            self.save(true);
        } else if cmd(egui::Key::S) {
            self.save(false);
        }
        if cmd(egui::Key::W) {
            crate::tabs::close_active(self);
        }
        if cmd(egui::Key::R) {
            self.canvas.show_rulers = !self.canvas.show_rulers;
        }
        // Zoom dokumen seperti InDesign: ⌘+ / ⌘− / ⌘0 sesuaikan spread / ⌘1 ukuran sebenarnya.
        if self.has_doc() {
            if cmd(egui::Key::Plus) || cmd(egui::Key::Equals) {
                let z = self.canvas.zoom * 1.25;
                self.canvas.set_zoom_centered(z);
            }
            if cmd(egui::Key::Minus) {
                let z = self.canvas.zoom / 1.25;
                self.canvas.set_zoom_centered(z);
            }
            if cmd(egui::Key::Num0) {
                self.canvas.fit_pending = true;
            }
            if cmd(egui::Key::Num1) {
                let z = crate::canvas::actual_size(ctx);
                self.canvas.set_zoom_centered(z);
            }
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
            && let Some(p) = rfd::FileDialog::new().add_filter("Dokumen", OPEN_FILE_EXTENSIONS).pick_file()
        {
            self.open(&p);
        }
        if cmd(egui::Key::D) {
            self.place_image();
        }
        if cmd(egui::Key::E) {
            self.export_pdf();
        }
        // Format teks ala Word (alat Teks aktif): tebal, miring, garis bawah.
        if !field && self.has_doc() {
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
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("ps-menu")
            .exact_size(34.0)
            .frame(Frame::new().fill(theme::BG_APP).inner_margin(Margin::symmetric(8, 3)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if cfg!(target_os = "macos") {
                        // Tombol jendela macOS berukuran tetap (±72 pt dari tepi), tidak ikut
                        // zoom antarmuka (⌘−/⌘+): ruang kosongnya dihitung ulang per zoom.
                        let zoom = ui.ctx().zoom_factor().max(0.3);
                        ui.add_space((86.0 / zoom - 10.0).max(0.0));
                    }
                    let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                    crate::logo::paint(ui, r);
                    ui.add_space(4.0);
                    menus::menu_bar(self, ui);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.has_doc() && ui.add(egui::Button::new(RichText::new("Ekspor PDF").strong().family(crate::theme::bold())).fill(theme::ACCENT)).on_hover_text("Ekspor publikasi ke PDF (⌘E)").clicked() {
                            self.export_pdf();
                        }
                        if icons::button(ui, Icon::Home, 22.0, self.home.visible, "Beranda").clicked() {
                            self.home.visible = !self.home.visible;
                        }
                        if self.has_doc() {
                            if icons::button(ui, Icon::Redo, 22.0, false, "Ulangi (⇧⌘Z)").clicked() {
                                self.run("edit.redo", json!({}));
                            }
                            if icons::button(ui, Icon::Undo, 22.0, false, "Urungkan (⌘Z)").clicked() {
                                self.run("edit.undo", json!({}));
                            }
                        }

                    });
                });
            });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("ps-status")
            .exact_size(22.0)
            .frame(Frame::new().fill(theme::BG_APP).inner_margin(Margin::symmetric(10, 2)))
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
                            // Persen = ukuran tampil sebenarnya (zoom dokumen × skala antarmuka).
                            let ui_zoom = ui.ctx().zoom_factor() as f64;
                            let mut pct = (self.canvas.zoom * ui_zoom * 100.0).round();
                            if crate::kit::number(ui, &mut pct, "%", 5.0..=4000.0, 10.0, 0, 64.0) {
                                self.canvas.set_zoom_centered(pct / 100.0 / ui_zoom);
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
        self.handle_file_drop(&ctx);
        if self.fonts.is_empty() && tataletak_fonts::FontDb::global().families().len() > 1 {
            self.fonts = tataletak_fonts::FontDb::global().families();
        }
        self.handle_requests();
        if !crate::welcome::is_open(&ctx) { self.shortcuts(&ctx); }
        crate::tabs::sync(self);
        self.top_bar(ui);
        crate::tabs::bar(self, ui);
        crate::tabs::confirm_dialog(self, &ctx);
        crate::bookui::window(self, &ctx);
        crate::tabs::sync(self);
        if !self.has_doc() || self.home.visible {
            self.status_bar(ui);
            if let Some(action) = self.home.ui(ui) {
                crate::home::apply(self, action);
            }
            crate::welcome::show(&ctx);
            return;
        }
        // Bilah Kontrol: dua baris saat menyunting teks (karakter + paragraf), satu baris lainnya.
        let control_h = if matches!(controlbar::context(self), controlbar::Context::Text) { 60.0 } else { 34.0 };
        egui::Panel::top("ps-control")
            .exact_size(control_h)
            .frame(Frame::new().fill(theme::BG_BAR).inner_margin(Margin::symmetric(10, 4)))
            .show(ui, |ui| controlbar::show(self, ui));
        self.status_bar(ui);
        egui::Panel::left("ps-tools")
            .exact_size(40.0)
            .resizable(false)
            .frame(Frame::new().fill(theme::BG_APP).inner_margin(Margin::symmetric(4, 6)))
            .show(ui, |ui| crate::tools::show(self, ui));
        egui::Panel::right("ps-panels")
            .default_size(344.0)
            .size_range(308.0..=460.0)
            .resizable(true)
            .frame(Frame::new().fill(theme::BG_PANEL))
            .show(ui, |ui| panels::show(self, ui));
        egui::CentralPanel::no_frame().frame(Frame::new().fill(theme::PASTEBOARD)).show(ui, |ui| {
            crate::canvas::show(self, ui);
            let ctx = ui.ctx().clone();
            crate::panels::table_dialog(self, &ctx);
            crate::panels::appendix_dialog(self, &ctx);
        });
        crate::welcome::show(&ctx);
    }

    fn on_exit(&mut self) {
        // Dokumen yang belum tersimpan tetap ada di folder pemulihan untuk dibuka lagi.
        let _ = self.session.execute("file.recovery.save", &json!({}));
    }
}

#[cfg(test)]
mod clipboard_tests {
    use super::*;
    use egui::{Event, RawInput};

    fn app() -> Studio {
        let mut session = Session::new();
        session.execute("file.new", &json!({ "width": 500, "height": 700, "pages": 1 })).unwrap();
        let frame = session.execute("frame.create", &json!({ "spread": 0, "rect": [40, 40, 460, 600], "content": "text" })).unwrap();
        session.set_tool("type");
        session.execute("text.placeCaret", &json!({ "frame": frame["id"], "point": [45, 45] })).unwrap();
        session.execute("text.insert", &json!({ "text": "Naskah", "raw": true })).unwrap();
        Studio {
            session,
            canvas: Canvas::default(),
            home: Home::new(),
            panel: Panel::Text,
            fonts: vec![],
            status: None,
            identity: Default::default(),
            tabs: Default::default(),
            book: Default::default(),
        }
    }

    fn text(app: &Studio) -> &str {
        let st = app.session.active().unwrap();
        &st.doc.stories[&st.selection.text.unwrap().story].text
    }

    #[test]
    fn file_drop_opens_supported_documents_once_and_keeps_failures_visible() {
        #[derive(Debug)]
        struct DroppedPath(PathBuf);
        impl egui::DroppedFile for DroppedPath {
            fn path(&self) -> &Path {
                &self.0
            }

            fn bytes(&self) -> Result<Vec<u8>, String> {
                panic!("native file drops should use the existing path-based opener");
            }
        }

        let dir = crate::word::temp_dir("file-drop");
        std::fs::create_dir_all(&dir).unwrap();
        let first = dir.join("Naskah Awal.pubstat");
        let second = dir.join("Naskah Lanjutan.PUBSTAT");
        let mut source = Session::new();
        source.execute("file.new", &json!({})).unwrap();
        source.execute("file.saveAs", &json!({"path": first})).unwrap();
        source.execute("file.saveAs", &json!({"path": second})).unwrap();

        let mut studio = app();
        let original = studio.session.active().unwrap().uid;
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        crate::welcome::open(&ctx);

        let mut hover = ctx.run_ui(
            RawInput { hovered_files: vec![egui::HoveredFile { path: Some(first.clone()), ..Default::default() }], ..Default::default() },
            |ui| studio.handle_file_drop(ui.ctx()),
        );
        hover.textures_delta.clear();
        assert!(hover.shapes.iter().any(|item| {
            matches!(&item.shape, egui::Shape::Text(text) if text.galley.text() == "Lepas untuk membuka berkas")
        }));
        assert_eq!(studio.session.documents().len(), 1);
        assert!(crate::welcome::is_open(&ctx));

        let dropped_files = [first, dir.join("rusak.pubstat"), dir.join("gambar.png"), second.clone()]
            .into_iter()
            .map(|path| std::sync::Arc::new(DroppedPath(path)) as egui::DroppedFileHandle)
            .collect();
        let mut drop = ctx.run_ui(RawInput { dropped_files, ..Default::default() }, |ui| {
            studio.handle_file_drop(ui.ctx());
            studio.handle_file_drop(ui.ctx());
        });
        drop.textures_delta.clear();
        assert_eq!(studio.session.documents().len(), 3);
        assert_eq!(studio.session.documents()[0].uid, original);
        assert!(studio.session.documents()[0].is_dirty());
        assert_eq!(studio.session.active().unwrap().path.as_deref(), second.to_str());
        assert!(!crate::welcome::is_open(&ctx));
        let (ok, error) = studio.status.unwrap();
        assert!(!ok);
        assert!(error.contains("rusak.pubstat") && error.contains("gambar.png"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn external_text_replaces_selection_after_internal_copy() {
        let ctx = egui::Context::default();
        let mut app = app();
        let story = app.session.active().unwrap().selection.text.unwrap().story;
        app.run("text.select", json!({ "story": story.0, "anchor": 0, "focus": 6 }));
        let mut output = ctx.run_ui(RawInput { events: vec![Event::Copy], ..Default::default() }, |ui| app.clipboard(ui.ctx()));
        assert!(output.platform_output.commands.iter().any(|cmd| matches!(cmd, egui::OutputCommand::CopyText(t) if t == "Naskah")));
        output.textures_delta.clear();
        let mut output = ctx.run_ui(RawInput { events: vec![Event::Paste("Dari luar\r\nStatistik Indonesia".into())], ..Default::default() }, |ui| app.clipboard(ui.ctx()));
        output.textures_delta.clear();
        assert_eq!(text(&app), "Dari luar\nStatistik Indonesia");
    }

    #[test]
    fn external_paste_goes_to_focused_form() {
        let ctx = egui::Context::default();
        let mut app = app();
        let field = egui::Id::unique("clipboard-field");
        let mut value = String::new();
        for events in [vec![], vec![Event::Paste("Sumber eksternal".into())]] {
            let mut output = ctx.run_ui(RawInput { events, ..Default::default() }, |ui| {
                ui.memory_mut(|m| m.request_focus(field));
                app.clipboard(ui.ctx());
                ui.add(egui::TextEdit::singleline(&mut value).id(field));
            });
            output.textures_delta.clear();
        }
        assert_eq!(value, "Sumber eksternal");
        assert_eq!(text(&app), "Naskah");
    }

    #[test]
    fn paste_menu_requests_system_clipboard_and_targets_canvas() {
        let ctx = egui::Context::default();
        let mut app = app();
        let canvas = egui::Id::unique("clipboard-canvas");
        app.canvas.widget_id = Some(canvas);
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            ui.memory_mut(|m| m.request_focus(egui::Id::unique("paste-menu")));
            app.request_paste(ui.ctx());
            assert_eq!(ui.memory(|m| m.focused()), Some(canvas));
        });
        assert!(output.viewport_output.values().flat_map(|v| &v.commands).any(|cmd| matches!(cmd, egui::ViewportCommand::RequestPaste)));
        output.textures_delta.clear();
        assert_eq!(text(&app), "Naskah");
        let mut output = ctx.run_ui(RawInput { events: vec![Event::Paste(" dari aplikasi lain".into())], ..Default::default() }, |ui| app.clipboard(ui.ctx()));
        output.textures_delta.clear();
        assert_eq!(text(&app), "Naskah dari aplikasi lain");
    }
}
