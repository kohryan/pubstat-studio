//! Preset publikasi: satu buku lengkap (bab berurutan dari cover depan hingga cover belakang)
//! sebagai dasar edisi berikutnya, mis. Provinsi Jawa Timur Dalam Angka.
//!
//! Sebuah preset adalah folder berisi `preset.json`, dokumen bab `.pubstat`, dan folder `Links`.
//! Preset bawaan ikut terpasang bersama aplikasi; preset pengguna ada di
//! `Dokumen/Pusaka Studio/Template`.

use std::path::{Path, PathBuf};

use egui::{Color32, RichText};
use serde::Deserialize;
use serde_json::json;
use tataletak_engine::Session;

use crate::app::Studio;
use crate::book::{self, Shared};
use crate::theme;

#[derive(Clone, Debug, Deserialize)]
pub struct Chapter {
    pub file: String,
    pub title: String,
}

/// Ganti teks di setiap bab saat membuat edisi baru. `{tahun}`/`{volume}` = edisi preset,
/// `{tahun_baru}`/`{volume_baru}` = edisi baru; `find` berupa GREP.
#[derive(Clone, Debug, Deserialize)]
pub struct Replace {
    pub find: String,
    pub change: String,
    /// Hanya di berkas-berkas ini (kosong: semua bab).
    #[serde(default)]
    pub files: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    #[serde(skip)]
    pub dir: PathBuf,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub publisher: String,
    pub year: i32,
    #[serde(default)]
    pub volume: i32,
    pub chapters: Vec<Chapter>,
    #[serde(default)]
    pub replace: Vec<Replace>,
    #[serde(default)]
    pub notes: Vec<String>,
}

/// Semua preset yang tersedia (bawaan lalu milik pengguna).
pub fn presets() -> Vec<Preset> {
    let mut out: Vec<Preset> = Vec::new();
    for root in crate::paths::template_dirs() {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        let mut dirs: Vec<PathBuf> = rd.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.join("preset.json").is_file()).collect();
        dirs.sort();
        for dir in dirs {
            let Ok(text) = std::fs::read_to_string(dir.join("preset.json")) else { continue };
            let Ok(mut p) = serde_json::from_str::<Preset>(&text) else { continue };
            if out.iter().any(|q| q.name == p.name) {
                continue;
            }
            p.dir = dir;
            out.push(p);
        }
    }
    out
}

pub struct Dialog {
    preset: Preset,
    year: i32,
    volume: i32,
    folder: String,
    folder_edited: bool,
}

fn title_of(p: &Preset, year: i32) -> String {
    format!("{} {year}", p.name)
}

fn default_folder(p: &Preset, year: i32) -> String {
    crate::paths::documents_dir().join(title_of(p, year)).to_string_lossy().into_owned()
}

pub fn open(app: &mut Studio, p: Preset) {
    let this_year = chrono_year();
    let year = this_year;
    let volume = p.volume;
    let folder = default_folder(&p, year);
    app.book.preset = Some(Dialog { preset: p, year, volume, folder, folder_edited: false });
}

fn chrono_year() -> i32 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    // Cukup untuk tahun berjalan (tanpa zona waktu).
    1970 + (secs as f64 / 31_556_952.0) as i32
}

pub fn dialog(app: &mut Studio, ctx: &egui::Context) {
    let Some(d) = app.book.preset.as_mut() else { return };
    let mut create = false;
    let mut cancel = false;
    egui::Modal::new(egui::Id::new("ps-preset")).backdrop_color(Color32::from_black_alpha(150)).show(ctx, |ui| {
        ui.set_width(480.0);
        ui.label(RichText::new(&d.preset.name).size(18.0).strong().family(crate::theme::bold()));
        if !d.preset.description.is_empty() {
            ui.label(RichText::new(&d.preset.description).color(theme::TEXT_DIM));
        }
        ui.add_space(12.0);
        egui::Grid::new("ps-preset-form").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
            ui.label("Tahun publikasi");
            let before = d.year;
            ui.add(egui::DragValue::new(&mut d.year).range(1900..=2100).speed(0.1));
            if d.year != before {
                if !d.folder_edited {
                    d.folder = default_folder(&d.preset, d.year);
                }
            }
            ui.end_row();
            if d.preset.volume > 0 {
                ui.label("Volume");
                ui.add(egui::DragValue::new(&mut d.volume).range(1..=999).speed(0.1));
                ui.end_row();
            }
            ui.label("Folder");
            ui.horizontal(|ui| {
                if ui.add(egui::TextEdit::singleline(&mut d.folder).desired_width(300.0)).changed() {
                    d.folder_edited = true;
                }
                if ui.button("Pilih…").clicked()
                    && let Some(p) = rfd::FileDialog::new().set_directory(crate::paths::documents_dir()).pick_folder()
                {
                    d.folder = p.join(title_of(&d.preset, d.year)).to_string_lossy().into_owned();
                    d.folder_edited = true;
                }
            });
            ui.end_row();
        });
        ui.add_space(12.0);
        ui.label(RichText::new(format!("Urutan berkas ({} bab)", d.preset.chapters.len())).strong().family(crate::theme::bold()));
        ui.add_space(4.0);
        egui::Frame::new().fill(theme::BG_APP).corner_radius(2.0).inner_margin(8.0).show(ui, |ui| {
            egui::ScrollArea::vertical().max_height(260.0).auto_shrink([false, true]).show(ui, |ui| {
                for (i, c) in d.preset.chapters.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.add_sized([22.0, 16.0], egui::Label::new(RichText::new(format!("{}", i + 1)).size(10.5).color(theme::TEXT_DIM)));
                        ui.add(egui::Label::new(RichText::new(&c.title).size(11.5)).truncate()).on_hover_text(&c.file);
                    });
                }
            });
        });
        ui.add_space(8.0);
        crate::kit::hint(ui, &format!("Preset menyiapkan susunan bab, gaya, dan tata letak untuk publikasi tahun {}. Lengkapi identitas, data tabel, dan ilustrasi sebelum publikasi final.", d.year));
        for n in &d.preset.notes {
            crate::kit::hint(ui, n);
        }
        ui.add_space(12.0);
        let exists = Path::new(&d.folder).join(format!("{}.{}", title_of(&d.preset, d.year), book::EXT)).exists();
        if exists {
            ui.label(RichText::new("Folder ini sudah berisi publikasi dengan nama yang sama; buku yang ada akan dibuka.").size(11.5).color(theme::WARN));
        }
        ui.horizontal(|ui| {
            crate::kit::right(ui, |ui| {
                if ui.add(egui::Button::new(RichText::new(if exists { "Buka publikasi" } else { "Buat publikasi" }).strong().family(crate::theme::bold())).fill(theme::ACCENT)).clicked() {
                    create = true;
                }
                if ui.button("Batal").clicked() {
                    cancel = true;
                }
            });
        });
    });
    if cancel {
        app.book.preset = None;
    }
    if create && let Some(d) = app.book.preset.take() {
        let folder = PathBuf::from(&d.folder);
        let title = title_of(&d.preset, d.year);
        let book_file = folder.join(format!("{title}.{}", book::EXT));
        if book_file.exists() {
            crate::bookui::open_book(app, &book_file);
            return;
        }
        let label = format!("Membuat {title}");
        crate::bookui::start_preset(app, label, move |p| create_from(&d.preset, d.year, d.volume, &folder, &title, p).map(|b| json!(b.to_string_lossy())));
    }
}

/// Salin bab-bab preset ke `folder`, ganti judul/tahun edisi, lalu tulis berkas buku.
pub fn create_from(p: &Preset, year: i32, volume: i32, folder: &Path, title: &str, progress: &Shared) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    if let Ok(mut g) = progress.lock() {
        g.total = p.chapters.len();
    }
    for sub in ["Links", "Document fonts"] {
        let from = p.dir.join(sub);
        if from.is_dir() {
            book::copy_dir(&from, &folder.join(sub)).map_err(|e| format!("{sub}: {e}"))?;
        }
    }
    let fill = |s: &str| {
        s.replace("{tahun_baru}", &year.to_string())
            .replace("{volume_baru}", &volume.to_string())
            .replace("{tahun}", &p.year.to_string())
            .replace("{volume}", &p.volume.to_string())
    };
    let mut files = Vec::new();
    for c in &p.chapters {
        if let Ok(mut g) = progress.lock() {
            g.current = c.title.clone();
        }
        let src = p.dir.join(&c.file);
        let dst = folder.join(&c.file);
        let r = (|| -> Result<(), String> {
            let mut s = Session::new();
            s.execute("file.open", &json!({ "path": src.to_string_lossy() })).map_err(|e| format!("{}: {e}", c.file))?;
            for r in p.replace.iter().filter(|r| r.files.is_empty() || r.files.contains(&c.file)) {
                let _ = s.execute("find.change", &json!({ "find": fill(&r.find), "change": fill(&r.change), "grep": true, "caseSensitive": false, "scope": "document" }));
            }
            s.execute("file.saveAs", &json!({ "path": dst.to_string_lossy() })).map_err(|e| format!("{}: {e}", c.file))?;
            Ok(())
        })();
        if let Ok(mut g) = progress.lock() {
            g.done += 1;
            if let Err(e) = &r {
                g.errors.push(e.clone());
            }
        }
        if r.is_ok() {
            files.push(c.file.clone());
        }
    }
    if files.is_empty() {
        return Err("Tidak ada bab yang berhasil disalin.".into());
    }
    let book_file = folder.join(format!("{title}.{}", book::EXT));
    book::write_book(&book_file, &files, 0)?;
    // Nomor halaman bersambung sesuai urutan bab.
    let mut s = Session::new();
    s.execute("book.open", &json!({ "path": book_file.to_string_lossy() })).map_err(|e| e.to_string())?;
    s.execute("book.paginate", &json!({})).map_err(|e| e.to_string())?;
    Ok(book_file)
}
