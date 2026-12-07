//! Jendela Buku: daftar bab berurutan, penomoran halaman bersambung, sinkronisasi gaya, dan
//! ekspor PDF satu buku. Pekerjaan berat (membaca semua bab, mengubah buku InDesign, ekspor)
//! berjalan di latar belakang dengan sesi mesin tersendiri.

use std::path::{Path, PathBuf};

use egui::{Color32, Rect, RichText, Sense, Stroke, vec2};
use serde_json::{Value, json};
use tataletak_engine::Session;

use crate::app::Studio;
use crate::book::{self, Progress, Shared};
use crate::theme;

#[derive(Clone)]
struct Entry {
    path: String,
    pages: usize,
    first: String,
    last: String,
    missing: bool,
}

enum Kind {
    List,
    /// Buku InDesign diubah; hasilnya dibuka.
    OpenBook,
    /// Jalur bab baru disisipkan pada indeks ini.
    Add(usize),
    Paginate,
    Sync,
    Export(PathBuf),
    /// Publikasi baru dari preset; hasilnya (berkas buku) dibuka.
    Preset,
}

struct Job {
    label: String,
    kind: Kind,
    progress: Shared,
    /// Bab yang ditutup sebelum pekerjaan dan dibuka lagi sesudahnya.
    reopen: Vec<PathBuf>,
}

#[derive(Default)]
pub struct BookUi {
    pub shown: bool,
    entries: Option<Vec<Entry>>,
    /// Daftar perlu dibaca ulang (urutan berubah sejak penomoran terakhir).
    renumber_hint: bool,
    selected: Option<usize>,
    job: Option<Job>,
    pub preset: Option<crate::preset::Dialog>,
    /// Buka (`true`) / perkecil jendela pada bingkai berikutnya (sebelum jendela digambar).
    pub expand: Option<bool>,
}

impl BookUi {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
}

fn spawn(label: impl Into<String>, kind: Kind, reopen: Vec<PathBuf>, f: impl FnOnce(&Shared) -> Result<Value, String> + Send + 'static) -> Job {
    let progress = Shared::default();
    let p = progress.clone();
    std::thread::spawn(move || {
        let r = f(&p);
        if let Ok(mut g) = p.lock() {
            g.finished = Some(r);
        }
    });
    Job { label: label.into(), kind, progress, reopen }
}

/// Sesi baru dengan buku `path` terbuka (untuk pekerjaan latar belakang).
fn book_session(path: &str) -> Result<Session, String> {
    let mut s = Session::new();
    s.execute("book.open", &json!({ "path": path })).map_err(|e| e.to_string())?;
    Ok(s)
}

pub fn book_path(app: &Studio) -> Option<String> {
    app.session.book.as_ref().map(|b| b.path.clone())
}

fn book_name(app: &Studio) -> String {
    book_path(app).and_then(|p| Path::new(&p).file_stem().map(|s| s.to_string_lossy().into_owned())).unwrap_or_else(|| "Buku".into())
}

/// Jalur lengkap bab `stored` (nama relatif terhadap folder buku).
fn resolve(book: &str, stored: &str) -> PathBuf {
    let p = Path::new(stored);
    if p.is_absolute() { p.to_path_buf() } else { Path::new(book).parent().unwrap_or(Path::new(".")).join(p) }
}

fn chapter_paths(app: &Studio) -> Vec<PathBuf> {
    let Some(b) = app.session.book.as_ref() else { return Vec::new() };
    b.documents.iter().map(|d| resolve(&b.path, d)).collect()
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Buka buku `.pubbook` dan tampilkan jendelanya.
pub fn open_book(app: &mut Studio, path: &Path) {
    if app.run("book.open", json!({ "path": path.to_string_lossy() })).is_some() {
        app.book.shown = true;
        app.book.expand = Some(true);
        app.book.entries = None;
        app.book.selected = None;
        app.status = Some((true, format!("Buku dibuka: {}", path.display())));
        refresh(app);
    }
}

/// Buku baru (kosong) di lokasi pilihan pengguna.
pub fn new_book(app: &mut Studio) {
    let Some(p) = rfd::FileDialog::new()
        .set_directory(crate::paths::documents_dir())
        .set_file_name(format!("Buku.{}", book::EXT))
        .add_filter("Buku Pusaka Studio", &[book::EXT])
        .save_file()
    else {
        return;
    };
    if app.run("book.new", json!({ "path": p.to_string_lossy() })).is_some() {
        app.book.shown = true;
        app.book.entries = Some(Vec::new());
        app.book.selected = None;
        app.status = Some((true, format!("Buku baru: {}. Tambahkan bab dengan tombol Tambah bab.", p.display())));
    }
}

pub fn pick_and_open(app: &mut Studio) {
    if let Some(p) = rfd::FileDialog::new().add_filter("Buku", &[book::EXT, "indb"]).set_directory(crate::paths::documents_dir()).pick_file() {
        app.open(&p);
    }
}

/// Buka buku InDesign: bab-babnya diubah ke dokumen Pusaka Studio di folder
/// `<buku> (Pubstat)` (sekali saja; bila folder itu sudah berisi buku, buku itu yang dibuka).
pub fn open_indb(app: &mut Studio, indb: &Path) {
    let dir = book::converted_dir(indb);
    let name = indb.file_stem().and_then(|s| s.to_str()).unwrap_or("Buku").to_string();
    let target = dir.join(format!("{name}.{}", book::EXT));
    if target.is_file() {
        open_book(app, &target);
        app.status = Some((true, format!("Membuka buku hasil konversi: {}. Untuk konversi ulang, pindahkan folder hasil lama agar perubahan bab tetap tersimpan.", target.display())));
        return;
    }
    let sources = match book::indb_sources(indb) {
        Ok(v) => v,
        Err(e) => {
            app.status = Some((false, e));
            return;
        }
    };
    if app.book.busy() {
        app.status = Some((false, "Tunggu pekerjaan buku yang sedang berjalan selesai.".into()));
        return;
    }
    app.book.shown = true;
    app.book.job = Some(spawn(format!("Mengubah buku InDesign ({} bab)", sources.len()), Kind::OpenBook, Vec::new(), move |p| {
        book::convert_book(&name, &sources, &dir, p).map(|b| json!(b.to_string_lossy()))
    }));
}

/// Jalankan pembuatan publikasi dari preset di latar belakang (`f` mengembalikan jalur buku).
pub fn start_preset(app: &mut Studio, label: String, f: impl FnOnce(&Shared) -> Result<Value, String> + Send + 'static) {
    if app.book.busy() {
        app.status = Some((false, "Tunggu pekerjaan buku yang sedang berjalan selesai.".into()));
        return;
    }
    app.book.shown = true;
    app.book.job = Some(spawn(label, Kind::Preset, Vec::new(), f));
}

/// Baca ulang daftar bab (jumlah dan nomor halaman) di latar belakang.
pub fn refresh(app: &mut Studio) {
    let Some(path) = book_path(app) else { return };
    if app.book.busy() {
        return;
    }
    app.book.job = Some(spawn("Membaca bab", Kind::List, Vec::new(), move |_| book_session(&path)?.execute("book.list", &json!({})).map_err(|e| e.to_string())));
}

/// Simpan bab yang terbuka dan punya perubahan; bila `close`, tutup juga (pembaruan buku hanya
/// menulis bab yang tertutup). Mengembalikan bab yang ditutup.
fn prepare(app: &mut Studio, close: bool) -> Result<Vec<PathBuf>, String> {
    let chapters = chapter_paths(app);
    let active = app.session.active_index();
    let open: Vec<_> = app.session.documents().iter().enumerate().filter_map(|(i, d)| {
        let path = d.path.as_ref().map(PathBuf::from)?;
        chapters.iter().any(|c| same_file(c, &path)).then_some((i, path, d.is_dirty()))
    }).collect();
    let saved: Result<(), String> = (|| {
        for (i, path, dirty) in &open {
            if !dirty {
                continue;
            }
            app.session.set_active(*i);
            app.save_to_path(path)?;
        }
        Ok(())
    })();
    if let Some(a) = active {
        app.session.set_active(a);
    }
    crate::tabs::sync(app);
    saved?;
    let mut closed = Vec::new();
    // Jangan tutup bab apa pun bila ada penyimpanan yang gagal.
    if close {
        for (i, path, _) in open.into_iter().rev() {
            app.session.close_document(i);
            closed.push(path);
        }
        closed.reverse();
    }
    crate::tabs::sync(app);
    Ok(closed)
}

fn run_book_job(app: &mut Studio, label: &str, kind: Kind, cmd: &'static str, params: Value, close: bool) {
    let Some(path) = book_path(app) else { return };
    if app.book.busy() {
        return;
    }
    let reopen = match prepare(app, close) {
        Ok(v) => v,
        Err(e) => {
            app.status = Some((false, e));
            return;
        }
    };
    app.book.job = Some(spawn(label, kind, reopen, move |_| book_session(&path)?.execute(cmd, &params).map_err(|e| e.to_string())));
}

fn paginate(app: &mut Studio) {
    run_book_job(app, "Memperbarui nomor halaman", Kind::Paginate, "book.paginate", json!({}), true);
}

fn sync_styles(app: &mut Studio) {
    run_book_job(app, "Menyelaraskan gaya", Kind::Sync, "book.syncStyles", json!({}), true);
}

fn export_pdf(app: &mut Studio) {
    let Some(p) = rfd::FileDialog::new().set_directory(crate::paths::documents_dir()).set_file_name(format!("{}.pdf", book_name(app))).add_filter("PDF", &["pdf"]).save_file() else {
        return;
    };
    let params = json!({ "path": p.to_string_lossy() });
    run_book_job(app, "Mengekspor PDF buku", Kind::Export(p), "book.exportPdf", params, false);
}

/// Tambah bab dengan merujuk berkas sumbernya langsung.
fn add_chapters(app: &mut Studio) {
    let Some(path) = book_path(app) else { return };
    if app.book.busy() {
        return;
    }
    let Some(files) = rfd::FileDialog::new()
        .add_filter("Dokumen", &["pubstat", "designcraft", "idml", "indd", "docx", "doc", "pdf"])
        .set_directory(Path::new(&path).parent().unwrap_or(Path::new(".")))
        .pick_files()
    else {
        return;
    };
    let at = app.book.selected.map_or(app.session.book.as_ref().map_or(0, |b| b.documents.len()), |i| i + 1);
    let dir = Path::new(&path).parent().unwrap_or(Path::new(".")).to_path_buf();
    app.book.job = Some(spawn(format!("Menambahkan {} bab", files.len()), Kind::Add(at), Vec::new(), move |p| {
        if let Ok(mut g) = p.lock() {
            g.total = files.len();
        }
        let mut names = Vec::new();
        for f in &files {
            let ext = f.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            let native = matches!(ext.as_str(), "pubstat" | "designcraft");
            if let Ok(mut g) = p.lock() {
                g.current = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            }
            // Berkas asli (Word, InDesign, IDML, PDF) dirujuk apa adanya, tidak diubah atau
            // disalin; dibaca sekarang agar tersimpan di tembolok dan isinya bisa diperiksa.
            if !native && let Err(e) = book::read_external_cached(f) {
                if let Ok(mut g) = p.lock() {
                    g.errors.push(e);
                    g.done += 1;
                }
                continue;
            }
            // Di folder buku: nama relatif; di tempat lain: jalur lengkap.
            let name = match f.strip_prefix(&dir) {
                Ok(rel) => rel.to_string_lossy().into_owned(),
                Err(_) => f.to_string_lossy().into_owned(),
            };
            names.push(name);
            if let Ok(mut g) = p.lock() {
                g.done += 1;
            }
        }
        book::indesign_done();
        Ok(json!(names))
    }));
}

fn remove(app: &mut Studio, i: usize) {
    if app.run("book.remove", json!({ "index": i })).is_some() {
        if let Some(e) = app.book.entries.as_mut()
            && i < e.len()
        {
            e.remove(i);
        }
        app.book.selected = None;
        app.book.renumber_hint = true;
    }
}

fn move_chapter(app: &mut Studio, from: usize, to: usize) {
    if app.run("book.move", json!({ "from": from, "to": to })).is_some() {
        if let Some(e) = app.book.entries.as_mut()
            && from < e.len()
            && to < e.len()
        {
            let x = e.remove(from);
            e.insert(to, x);
        }
        app.book.selected = Some(to);
        app.book.renumber_hint = true;
    }
}

fn open_chapter(app: &mut Studio, i: usize) {
    let Some(p) = chapter_paths(app).get(i).cloned() else { return };
    // Sudah terbuka: pindah ke tabnya.
    if let Some(t) = app.session.documents().iter().position(|d| d.path.as_ref().is_some_and(|q| same_file(Path::new(q), &p))) {
        crate::tabs::switch_to(app, t);
        return;
    }
    app.open(&p);
}

fn close_book(app: &mut Studio) {
    app.run("book.close", json!({}));
    app.book.shown = false;
    app.book.entries = None;
    app.book.selected = None;
}

/// Selesaikan pekerjaan latar belakang yang sudah rampung.
fn poll(app: &mut Studio, ctx: &egui::Context) {
    let Some(job) = app.book.job.as_ref() else { return };
    let finished = job.progress.lock().ok().and_then(|mut g| g.finished.take());
    let Some(result) = finished else {
        ctx.request_repaint_after(std::time::Duration::from_millis(150));
        return;
    };
    let job = app.book.job.take().expect("job");
    let errors = job.progress.lock().map(|g| g.errors.clone()).unwrap_or_default();
    for p in &job.reopen {
        app.open(p);
    }
    let note = if errors.is_empty() { String::new() } else { format!(" {} bab gagal: {}", errors.len(), errors.join(" · ")) };
    match (job.kind, result) {
        (Kind::List, Ok(v)) => {
            app.book.entries = Some(
                v["documents"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|d| Entry {
                        path: d["path"].as_str().unwrap_or("").to_string(),
                        pages: d["pages"].as_u64().unwrap_or(0) as usize,
                        first: d["firstName"].as_str().unwrap_or("").to_string(),
                        last: d["lastName"].as_str().unwrap_or("").to_string(),
                        missing: d["missing"].as_bool().unwrap_or(false),
                    })
                    .collect(),
            );
        }
        (Kind::OpenBook, Ok(v)) => {
            let path = PathBuf::from(v.as_str().unwrap_or(""));
            open_book(app, &path);
            app.status = Some((errors.is_empty(), format!("Buku InDesign diubah ke {}.{note}", path.display())));
        }
        (Kind::Preset, Ok(v)) => {
            let path = PathBuf::from(v.as_str().unwrap_or(""));
            open_book(app, &path);
            app.home.refresh();
            app.status = Some((errors.is_empty(), format!("Publikasi dibuat dari preset: {}. Perbarui data tiap bab, lalu Ekspor PDF buku.{note}", path.display())));
        }
        (Kind::Add(at), Ok(v)) => {
            let mut at = at;
            let mut added = 0;
            for name in v.as_array().into_iter().flatten().filter_map(Value::as_str) {
                if app.run("book.add", json!({ "path": name, "at": at })).is_some() {
                    at += 1;
                    added += 1;
                }
            }
            app.status = Some((errors.is_empty(), format!("{added} bab ditambahkan.{note}")));
            app.book.renumber_hint = true;
            refresh(app);
        }
        (Kind::Paginate, Ok(v)) => {
            app.status = Some((true, format!("Nomor halaman diperbarui: {} halaman.", v["pages"])));
            app.book.renumber_hint = false;
            refresh(app);
        }
        (Kind::Sync, Ok(v)) => {
            app.status = Some((true, format!("Gaya dan warna diselaraskan ke {} bab.", v["synced"])));
        }
        (Kind::Export(p), Ok(v)) => {
            app.status = Some((true, format!("PDF buku diekspor: {} ({} halaman).", p.display(), v["pages"])));
        }
        (Kind::List, Err(e)) => {
            app.book.entries = Some(Vec::new());
            app.status = Some((false, e));
        }
        (_, Err(e)) => app.status = Some((false, format!("{}: {e}{note}", job.label))),
    }
}

pub fn window(app: &mut Studio, ctx: &egui::Context) {
    poll(app, ctx);
    crate::preset::dialog(app, ctx);
    let has_book = app.session.book.is_some();
    // Konversi buku InDesign berjalan sebelum ada buku: tampilkan kemajuannya saja.
    if !app.book.shown || (!has_book && app.book.job.is_none()) {
        return;
    }
    if let Some(open) = app.book.expand.take() {
        set_expanded(ctx, open);
    }
    let title = if has_book { format!("Buku · {}", book_name(app)) } else { "Buku".into() };
    // Tanpa `open(&mut …)`: penutupan dikelola sendiri (tombol Sembunyikan / menu Berkas), agar
    // sinyal tutup internal egui tidak menyembunyikan jendela tanpa sengaja.
    egui::Window::new(RichText::new(title).size(11.5).strong().family(crate::theme::bold()))
        .id(egui::Id::new("ps-book"))
        .default_size([410.0, 520.0])
        .default_pos(egui::pos2((ctx.content_rect().right() - 680.0).max(80.0), 110.0))
        .min_width(360.0)
        .resizable(true)
        // Tombol ▾ di bilah judul (atau klik dua kali judul) memperkecil jendela menjadi tab
        // judulnya saja, seperti panel InDesign; klik lagi untuk membukanya.
        .collapsible(true)
        .show(ctx, |ui| body(app, ui));
}

fn progress_line(ui: &mut egui::Ui, job: &Job) {
    let (done, total, current) = job.progress.lock().map(|g: std::sync::MutexGuard<'_, Progress>| (g.done, g.total, g.current.clone())).unwrap_or((0, 0, String::new()));
    ui.horizontal(|ui| {
        ui.add(egui::Spinner::new().size(14.0));
        let mut t = job.label.clone();
        if total > 0 {
            t.push_str(&format!(" · {done}/{total}"));
        }
        if !current.is_empty() {
            t.push_str(&format!(" · {current}"));
        }
        ui.label(RichText::new(t).size(12.0).color(theme::TEXT_DIM));
    });
    if total > 0 {
        ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32).desired_height(6.0));
    }
}

fn body(app: &mut Studio, ui: &mut egui::Ui) {
    let busy = app.book.busy();
    if app.session.book.is_none() {
        if let Some(job) = app.book.job.as_ref() {
            progress_line(ui, job);
        }
        return;
    }
    let n = app.session.book.as_ref().map_or(0, |b| b.documents.len());
    let source = app.session.book.as_ref().map_or(0, |b| b.style_source);
    let sel = app.book.selected.filter(|&i| i < n);
    ui.horizontal(|ui| {
        if ui.add_enabled(!busy, egui::Button::new("+ Tambah bab…")).on_hover_text("Tambahkan bab .pubstat, InDesign (.indd/.idml), Word (.docx/.doc), atau PDF sesudah bab terpilih. Perubahan bab DOCX disimpan ke berkas Word sumber.").clicked() {
            add_chapters(app);
        }
        if ui.add_enabled(sel.is_some(), egui::Button::new("Buka")).on_hover_text("Buka bab terpilih di tab (atau klik dua kali bab)").clicked()
            && let Some(i) = sel
        {
            open_chapter(app, i);
        }
        if ui.add_enabled(!busy && sel.is_some_and(|i| i > 0), egui::Button::new("↑")).on_hover_text("Naikkan bab").clicked()
            && let Some(i) = sel
        {
            move_chapter(app, i, i - 1);
        }
        if ui.add_enabled(!busy && sel.is_some_and(|i| i + 1 < n), egui::Button::new("↓")).on_hover_text("Turunkan bab").clicked()
            && let Some(i) = sel
        {
            move_chapter(app, i, i + 1);
        }
        if ui.add_enabled(!busy && sel.is_some(), egui::Button::new(RichText::new("Hapus").color(theme::ERR))).on_hover_text("Keluarkan bab dari buku (berkasnya tetap ada)").clicked()
            && let Some(i) = sel
        {
            remove(app, i);
        }
        crate::kit::right(ui, |ui| {
            if ui.add_enabled(!busy, egui::Button::new("Muat ulang")).on_hover_text("Baca ulang daftar bab").clicked() {
                refresh(app);
            }
        });
    });
    ui.add_space(6.0);
    let entries = app.book.entries.clone();
    let names: Vec<String> = app.session.book.as_ref().map(|b| b.documents.clone()).unwrap_or_default();
    let footer_h = 120.0;
    let mut action: Option<(usize, &'static str)> = None;
    egui::Frame::new().fill(theme::BG_APP).corner_radius(2.0).inner_margin(4.0).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, true]).max_height((ui.available_height() - footer_h).clamp(160.0, 360.0)).show(ui, |ui| {
            if names.is_empty() {
                ui.add_space(16.0);
                ui.vertical_centered(|ui| ui.label(RichText::new("Buku masih kosong. Tambahkan bab untuk mulai.").color(theme::TEXT_DIM)));
                return;
            }
            ui.spacing_mut().item_spacing.y = 1.0;
            for (i, stored) in names.iter().enumerate() {
                let e = entries.as_ref().and_then(|v| v.get(i)).filter(|e| e.path == *stored);
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
                let on = sel == Some(i);
                let bg = if on {
                    theme::ACCENT_SOFT
                } else if resp.hovered() {
                    theme::BG_HOVER
                } else if i % 2 == 1 {
                    Color32::from_white_alpha(4)
                } else {
                    Color32::TRANSPARENT
                };
                let p = ui.painter();
                p.rect_filled(r, 3.0, bg);
                if on {
                    p.rect_stroke(r, 3.0, Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
                }
                let font = egui::FontId::proportional(11.5);
                p.text(r.left_center() + vec2(10.0, 0.0), egui::Align2::LEFT_CENTER, format!("{}", i + 1), egui::FontId::proportional(11.0), theme::TEXT_DIM);
                // Penanda sumber gaya.
                let dot = Rect::from_center_size(r.left_center() + vec2(32.0, 0.0), vec2(12.0, 12.0));
                let src = i == source;
                p.circle(dot.center(), 4.0, if src { theme::ACCENT } else { Color32::TRANSPARENT }, Stroke::new(1.0, if src { theme::ACCENT } else { theme::LINE }));
                let stem = Path::new(stored).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| stored.clone());
                let missing = e.is_some_and(|e| e.missing);
                p.text(r.left_center() + vec2(46.0, 0.0), egui::Align2::LEFT_CENTER, &stem, font.clone(), if missing { theme::ERR } else { theme::TEXT });
                let right = match e {
                    Some(e) if e.missing => "tidak ditemukan".to_string(),
                    Some(e) if e.pages == 0 => "0 hlm".to_string(),
                    Some(e) if e.first == e.last => format!("{} · 1 hlm", e.first),
                    Some(e) => format!("{}–{} · {} hlm", e.first, e.last, e.pages),
                    None => "…".to_string(),
                };
                p.text(r.right_center() - vec2(10.0, 0.0), egui::Align2::RIGHT_CENTER, right, egui::FontId::proportional(10.5), if missing { theme::ERR } else { theme::TEXT_DIM });
                let dot_hit = ui.interact(dot.expand(3.0), ui.id().with(("src", i)), Sense::click()).on_hover_text(if src { "Sumber gaya buku" } else { "Jadikan sumber gaya" });
                if dot_hit.clicked() && !busy {
                    action = Some((i, "source"));
                } else if resp.double_clicked() {
                    action = Some((i, "open"));
                } else if resp.clicked() {
                    action = Some((i, "select"));
                }
                let resp = resp.on_hover_text(resolve(&book_path(app).unwrap_or_default(), stored).display().to_string());
                resp.context_menu(|ui| {
                    if ui.button("Buka").clicked() {
                        action = Some((i, "open"));
                        ui.close();
                    }
                    if ui.add_enabled(!busy, egui::Button::new("Jadikan sumber gaya")).clicked() {
                        action = Some((i, "source"));
                        ui.close();
                    }
                    if ui.button("Tampilkan di Finder").clicked() {
                        action = Some((i, "reveal"));
                        ui.close();
                    }
                    ui.separator();
                    if ui.add_enabled(!busy, egui::Button::new("Keluarkan dari buku")).clicked() {
                        action = Some((i, "remove"));
                        ui.close();
                    }
                });
            }
        });
    });
    if let Some((i, what)) = action {
        match what {
            "open" => open_chapter(app, i),
            "select" => app.book.selected = Some(i),
            "source" => {
                app.run("book.styleSource", json!({ "index": i }));
            }
            "reveal" => {
                if let Some(p) = chapter_paths(app).get(i) {
                    crate::home::reveal_in_finder(p);
                }
            }
            "remove" => remove(app, i),
            _ => {}
        }
    }
    ui.add_space(8.0);
    let total: usize = app.book.entries.as_ref().map_or(0, |v| v.iter().map(|e| e.pages).sum());
    let src_name = names.get(source).map(|s| Path::new(s).file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default()).unwrap_or_default();
    ui.label(RichText::new(format!("{n} bab · {total} halaman · sumber gaya: {src_name}")).size(10.5).color(theme::TEXT_DIM));
    if app.book.renumber_hint {
        ui.label(RichText::new("Urutan berubah: klik Perbarui nomor halaman.").size(11.5).color(theme::WARN));
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(!busy && n > 0, egui::Button::new("Perbarui nomor halaman")).on_hover_text("Nomor halaman tiap bab melanjutkan bab sebelumnya (bab yang memulai nomor sendiri, mis. romawi atau 1, tetap)").clicked() {
            paginate(app);
        }
        if ui.add_enabled(!busy && n > 1, egui::Button::new("Selaraskan gaya")).on_hover_text("Gaya paragraf, gaya karakter, dan warna dari bab sumber gaya disalin ke semua bab").clicked() {
            sync_styles(app);
        }
        if ui.add_enabled(!busy && n > 0, egui::Button::new(RichText::new("Ekspor PDF buku…").strong().family(crate::theme::bold())).fill(theme::ACCENT)).on_hover_text("Semua bab berurutan dalam satu PDF").clicked() {
            export_pdf(app);
        }
    });
    ui.add_space(4.0);
    if let Some(job) = app.book.job.as_ref() {
        progress_line(ui, job);
    } else {
        crate::kit::hint(ui, "Klik dua kali bab untuk membukanya. Titik biru menandai sumber gaya.");
        ui.horizontal(|ui| {
            crate::kit::right(ui, |ui| {
                if ui.small_button("Tutup buku").on_hover_text("Tutup buku (bab yang terbuka tetap terbuka)").clicked() {
                    close_book(app);
                }
                if ui.small_button("Perkecil").on_hover_text("Perkecil menjadi tab judul (klik ▸ di tab untuk membuka lagi)").clicked() {
                    app.book.expand = Some(false);
                }
            });
        });
    }
}

/// Buka (`true`) atau perkecil jendela Buku menjadi tab judulnya.
pub fn set_expanded(ctx: &egui::Context, open: bool) {
    let mut st = egui::collapsing_header::CollapsingState::load_with_default_open(ctx, egui::Id::new("ps-book").with("collapsing"), true);
    st.set_open(open);
    st.store(ctx);
}

#[cfg(test)]
mod word_save_tests {
    use super::*;
    use std::sync::Arc;
    use craft_wordmodel::{Block, Document, PartKind};
    use craft_wordmodel::para::Paragraph;

    struct Fixture(PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
    }

    fn fixture(name: &str) -> (Fixture, Studio, PathBuf, Vec<u8>) {
        let dir = std::env::temp_dir().join(format!("pubstat-docx-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let block = |text| Arc::new(Block::Para(Paragraph::with_text(text, Default::default())));
        let mut word = Document::default();
        word.body = vec![block("Bab sumber")];
        word.last_section.headers.default = Some(word.add_part(PartKind::Header, vec![block("Header BPS")]));
        word.last_section.footers.default = Some(word.add_part(PartKind::Footer, vec![block("Footer BPS")]));
        let original = craft_docx::write(&word).unwrap();
        let path = dir.join("Bab.docx");
        std::fs::write(&path, &original).unwrap();
        let book = dir.join("Buku.pubbook");
        crate::book::write_book(&book, &["Bab.docx".into()], 0).unwrap();
        let mut session = Session::new();
        session.execute("book.open", &json!({ "path": book.to_string_lossy() })).unwrap();
        let mut app = Studio {
            session,
            canvas: Default::default(),
            home: crate::home::Home::new(),
            panel: crate::panels::Panel::Text,
            fonts: vec![], status: None, identity: Default::default(), tabs: Default::default(), book: Default::default(),
        };
        open_chapter(&mut app, 0);
        assert_eq!(app.session.documents().len(), 1);
        assert_eq!(app.session.active().unwrap().path.as_deref(), path.to_str());
        assert!(!app.session.active().unwrap().is_dirty());
        (Fixture(dir), app, path, original)
    }

    fn edit(app: &mut Studio, text: &str) {
        let doc = &app.session.active().unwrap().doc;
        let story = doc.spreads.iter().flat_map(|s| &s.items).find_map(|i| i.text_frame()).unwrap().story;
        let end = doc.stories[&story].text.trim_end_matches('\n').len();
        app.session.execute("text.select", &json!({ "story": story.0, "anchor": end, "focus": end })).unwrap();
        app.session.execute("text.insert", &json!({ "text": text, "raw": true })).unwrap();
    }

    fn body_text(path: &Path) -> String {
        let doc = craft_docx::read(&std::fs::read(path).unwrap()).unwrap();
        doc.body.iter().filter_map(|b| match &**b { Block::Para(p) => Some(p.text.as_str()), _ => None }).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn docx_chapter_saves_to_word_and_book_reloads_it() {
        let (fixture, mut app, path, original) = fixture("roundtrip");
        let before = book::read_external_cached(&path).unwrap();
        open_chapter(&mut app, 0);
        assert_eq!(app.session.documents().len(), 1, "bab yang sama memakai tab yang sama");
        edit(&mut app, " revisi pertama");
        app.save(false);
        assert!(app.status.as_ref().is_some_and(|(ok, _)| *ok), "{:?}", app.status);
        assert!(!app.session.active().unwrap().is_dirty());
        assert_eq!(app.session.active().unwrap().path.as_deref(), path.to_str());
        assert_eq!(std::fs::read(path.with_extension("docx.bak")).unwrap(), original);
        assert!(body_text(&path).contains("Bab sumber revisi pertama"));
        let saved = craft_docx::read(&std::fs::read(&path).unwrap()).unwrap();
        assert!(saved.parts.values().any(|p| p.kind == PartKind::Header && p.blocks.iter().any(|b| matches!(&**b, Block::Para(p) if p.text == "Header BPS"))));
        assert!(saved.parts.values().any(|p| p.kind == PartKind::Footer && p.blocks.iter().any(|b| matches!(&**b, Block::Para(p) if p.text == "Footer BPS"))));
        let after = book::read_external_cached(&path).unwrap();
        assert!(!Arc::ptr_eq(&before, &after));
        assert!(after.stories.values().any(|s| s.text.contains("revisi pertama")));
        edit(&mut app, " revisi kedua");
        assert!(prepare(&mut app, false).unwrap().is_empty());
        assert!(body_text(&path).contains("revisi kedua"), "Book menyimpan otomatis ke DOCX");
        assert_eq!(std::fs::read(path.with_extension("docx.bak")).unwrap(), original, "cadangan pertama tetap utuh");
        assert_eq!(app.session.book.as_ref().unwrap().documents, vec!["Bab.docx"]);
        assert!(!fixture.0.join("Bab.pubstat").exists());
        assert_eq!(prepare(&mut app, true).unwrap(), vec![path]);
        assert!(app.session.documents().is_empty());
        open_chapter(&mut app, 0);
        assert!(app.session.active().unwrap().doc.stories.values().any(|s| s.text.contains("revisi kedua")));
    }

    #[test]
    fn failed_word_save_keeps_source_dirty_tabs_and_active_document() {
        let (fixture, mut app, path, original) = fixture("failure");
        edit(&mut app, " belum tersimpan");
        let invalid = fixture.0.join("missing/Bab.docx");
        assert!(app.save_to_path(&invalid).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(app.session.active().unwrap().is_dirty());
        assert_eq!(app.session.active().unwrap().path.as_deref(), path.to_str());
        app.session.execute("file.new", &json!({})).unwrap();
        app.session.execute("frame.create", &json!({ "spread": 0, "rect": [20, 20, 200, 200], "content": "text" })).unwrap();
        app.session.doc_mut().unwrap().path = Some(invalid.to_string_lossy().into_owned());
        app.session.book.as_mut().unwrap().documents.push("missing/Bab.docx".into());
        assert!(prepare(&mut app, true).is_err());
        assert_eq!(app.session.documents().len(), 2, "tidak menutup bab ketika penyimpanan gagal");
        assert_eq!(app.session.active_index(), Some(1));
        assert!(app.session.active().unwrap().is_dirty());
        assert!(body_text(&path).contains("belum tersimpan"), "bab lain yang berhasil disimpan tetap DOCX");
    }
}
