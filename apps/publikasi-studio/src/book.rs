//! Buku: beberapa dokumen (bab) disatukan seperti Book di InDesign — urutan bab, penomoran
//! halaman bersambung, gaya dan warna diselaraskan dari satu bab sumber, serta satu PDF utuh.
//!
//! Berkas buku `.pubbook` berisi daftar bab (nama berkas relatif terhadap buku). Buku InDesign
//! (`.indb`) dibaca urutan babnya, lalu setiap bab `.indd` diubah ke dokumen Pusaka Studio
//! (lewat `.idml` pendampingnya, atau lewat InDesign bila terpasang).

use std::path::{Path, PathBuf};

use serde_json::json;
use tataletak_engine::Session;

pub const EXT: &str = "pubbook";

/// Nama berkas bab di buku InDesign (`.indb`), berurutan seperti panel Book.
///
/// Format `.indb` tertutup; setiap bab tercatat sebagai URL `file:` diikuti rekaman
/// `@file <id> <ukuran>`. Daftar pertama yang lengkap dengan rekaman itu adalah urutan bab;
/// salinan lain di berkas (riwayat, sinkronisasi) diabaikan.
pub fn indb_chapters(bytes: &[u8]) -> Vec<String> {
    // (posisi, nama) setiap URL bab yang diikuti rekaman "@file <id> <ukuran>".
    let mut found: Vec<(usize, String)> = Vec::new();
    let mut i = 0;
    let pat = b"file:";
    while i + pat.len() < bytes.len() {
        if &bytes[i..i + pat.len()] != pat {
            i += 1;
            continue;
        }
        let start = i + pat.len();
        let mut end = start;
        while end < bytes.len() && (0x20..0x7f).contains(&bytes[end]) {
            end += 1;
        }
        let url = String::from_utf8_lossy(&bytes[start..end]).to_string();
        i = end;
        if !url.to_ascii_lowercase().ends_with(".indd") {
            continue;
        }
        let tail = String::from_utf8_lossy(&bytes[end..(end + 160).min(bytes.len())]).into_owned();
        let recorded = tail.find("@file ").is_some_and(|k| tail[k + 6..].chars().next().is_some_and(|c| c.is_ascii_digit()));
        if recorded {
            found.push((start, percent_decode(url.rsplit(['/', '\\']).next().unwrap_or(&url))));
        }
    }
    // Daftar bab = rangkaian rekaman berdekatan terpanjang (InDesign juga menyimpan salinan bab
    // satu per satu di bagian lain berkas).
    let mut best: Vec<String> = Vec::new();
    let mut run: Vec<String> = Vec::new();
    let mut last = 0usize;
    for (pos, name) in found {
        if run.is_empty() || pos - last > 2048 || run.contains(&name) {
            if run.len() > best.len() {
                best = std::mem::take(&mut run);
            }
            run.clear();
        }
        run.push(name);
        last = pos;
    }
    if run.len() > best.len() {
        best = run;
    }
    best
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or(""), 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Sumber `.idml` untuk bab `.indd`: berkas `.idml` bernama sama di sebelahnya, atau hasil
/// ekspor InDesign (bila terpasang) ke folder sementara.
pub fn idml_for_indd(indd: &Path) -> Result<PathBuf, String> {
    let sibling = indd.with_extension("idml");
    if sibling.is_file() {
        return Ok(sibling);
    }
    let alt = indd.with_extension("IDML");
    if alt.is_file() {
        return Ok(alt);
    }
    if !indd.is_file() {
        return Err(format!("{} tidak ditemukan.", indd.display()));
    }
    let out = std::env::temp_dir().join(format!("pubstat-indd-{}-{}.idml", std::process::id(), indd.file_stem().and_then(|s| s.to_str()).unwrap_or("bab")));
    indesign_export(indd, &out)?;
    Ok(out)
}

/// Ubah `.indd` ke `.idml` dengan Adobe InDesign yang terpasang di komputer ini.
fn indesign_script(indd: &Path, out: &Path) -> String {
    format!(
        "(function () {{ \
         var previous = app.scriptPreferences.userInteractionLevel, existing = {{}}, d = null; \
         for (var i = 0; i < app.documents.length; i++) existing[app.documents[i].id] = true; \
         try {{ \
           app.scriptPreferences.userInteractionLevel = UserInteractionLevels.NEVER_INTERACT; \
           d = app.open(File({src}), false); \
           d.exportFile(ExportFormat.INDESIGN_MARKUP, File({dst})); \
         }} finally {{ \
           try {{ if (d && d.isValid && !existing[d.id]) d.close(SaveOptions.NO); }} \
           finally {{ app.scriptPreferences.userInteractionLevel = previous; }} \
         }} \
         }})();",
        src = serde_json::to_string(&indd.to_string_lossy()).unwrap_or_default(),
        dst = serde_json::to_string(&out.to_string_lossy()).unwrap_or_default(),
    )
}

fn indesign_export(indd: &Path, out: &Path) -> Result<(), String> {
    let js = indesign_script(indd, out);
    let _ = std::fs::remove_file(out);
    let status = if cfg!(target_os = "macos") {
        if !indesign_installed() {
            return Err(no_indesign(indd));
        }
        if !indesign_running() {
            LAUNCHED.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        let script = format!("tell application id \"com.adobe.InDesign\" to do script {} language javascript", applescript_str(&js));
        std::process::Command::new("osascript").arg("-e").arg(script).output()
    } else if cfg!(target_os = "windows") {
        let ps = format!(
            "$ErrorActionPreference='Stop'; $id = New-Object -ComObject InDesign.Application; $id.DoScript({}, 1246973031)",
            powershell_str(&js)
        );
        std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &ps]).output()
    } else {
        return Err(no_indesign(indd));
    };
    match status {
        Ok(o) if out.is_file() => {
            let _ = o;
            Ok(())
        }
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
            if err.is_empty() { Err(no_indesign(indd)) } else { Err(format!("{}: InDesign gagal mengekspor IDML ({err}). {}", indd.display(), hint())) }
        }
        Err(_) => Err(no_indesign(indd)),
    }
}

/// InDesign dijalankan oleh aplikasi ini (ditutup lagi oleh [`indesign_done`]).
static LAUNCHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn indesign_running() -> bool {
    std::process::Command::new("osascript")
        .args(["-e", "application id \"com.adobe.InDesign\" is running"])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "true")
}

/// Tutup InDesign bila tadi dijalankan oleh aplikasi ini untuk mengubah `.indd`.
pub fn indesign_done() {
    if LAUNCHED.swap(false, std::sync::atomic::Ordering::SeqCst) && cfg!(target_os = "macos") {
        // Jangan menutup dokumen pengguna yang dibuka selama proses konversi.
        let _ = std::process::Command::new("osascript").args(["-e", "tell application id \"com.adobe.InDesign\"\nif (count of documents) is 0 and (count of books) is 0 then quit\nend tell"]).output();
    }
}

/// Hapus `.idml` sementara hasil ekspor InDesign (bukan pendamping milik pengguna).
pub fn forget_temp_idml(idml: &Path) {
    if idml.starts_with(std::env::temp_dir()) && idml.file_name().is_some_and(|n| n.to_string_lossy().starts_with("pubstat-indd-")) {
        let _ = std::fs::remove_file(idml);
    }
}

#[cfg(target_os = "macos")]
fn indesign_installed() -> bool {
    std::fs::read_dir("/Applications").into_iter().flatten().filter_map(Result::ok).any(|e| e.file_name().to_string_lossy().starts_with("Adobe InDesign"))
}

#[cfg(not(target_os = "macos"))]
fn indesign_installed() -> bool {
    false
}

fn hint() -> &'static str {
    "Di InDesign, simpan bab sebagai IDML (File › Save As › InDesign Markup) di folder yang sama, lalu buka lagi."
}

fn no_indesign(indd: &Path) -> String {
    format!("{} adalah berkas InDesign (.indd) tanpa pasangan .idml, dan Adobe InDesign tidak tersedia untuk mengubahnya. {}", indd.display(), hint())
}

fn applescript_str(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn powershell_str(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Buka `.indd` di `s` dengan mesin InDesign: `.idml` pendamping bila ada (ekspor InDesign
/// sendiri, paling setia); bila tidak, pengubah biner InDesign bawaan (tanpa Adobe InDesign,
/// lengkap dengan pratinjau gambar tautannya); terakhir, ekspor IDML oleh Adobe InDesign bila
/// terpasang. Berkas aslinya hanya dibaca.
pub fn open_indd(s: &mut Session, indd: &Path) -> Result<(&'static str, serde_json::Value), String> {
    // IDML pendamping hasil InDesign sendiri paling setia (gaya huruf, komposisi); dipakai
    // lebih dulu bila ada.
    for sib in [indd.with_extension("idml"), indd.with_extension("IDML")] {
        if sib.is_file() && let Ok(opened) = s.execute("file.openIdml", &json!({ "path": sib.to_string_lossy() })) {
            return Ok(("IDML pendamping", opened));
        }
    }
    let native = s.execute("file.openIdml", &json!({ "path": indd.to_string_lossy() }));
    if let Ok(opened) = native.as_ref() {
        return Ok(("pembaca InDesign bawaan", opened.clone()));
    }
    let idml = idml_for_indd(indd);
    indesign_done();
    let idml = idml.map_err(|e| match native {
        Err(n) => format!("{e} (pembaca bawaan: {n})"),
        Ok(_) => e,
    })?;
    let r = s.execute("file.openIdml", &json!({ "path": idml.to_string_lossy() })).map_err(|e| format!("{}: {e}", indd.display()));
    forget_temp_idml(&idml);
    r.map(|opened| ("ekspor Adobe InDesign", opened))
}

/// Ubah satu bab (`.idml`, `.indd`, `.pubstat`) menjadi dokumen Pusaka Studio di `out`.
pub fn convert_chapter(src: &Path, out: &Path) -> Result<(), String> {
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let mut s = Session::new();
    if ext == "pdf" || crate::word::is_word(&ext) {
        if ext == "pdf" { crate::pdf::open(&mut s, src).map(|_| ())? } else { crate::word::open(&mut s, src).map(|_| ())? }
        s.execute("file.saveAs", &json!({ "path": out.to_string_lossy() })).map_err(|e| format!("{}: {e}", out.display()))?;
        return Ok(());
    }
    if ext == "indd" {
        open_indd(&mut s, src)?;
        s.execute("file.saveAs", &json!({ "path": out.to_string_lossy() })).map_err(|e| format!("{}: {e}", out.display()))?;
        return Ok(());
    }
    let (cmd, path) = match ext.as_str() {
        "idml" => ("file.openIdml", src.to_path_buf()),
        _ => ("file.open", src.to_path_buf()),
    };
    let opened = s.execute(cmd, &json!({ "path": path.to_string_lossy() })).map_err(|e| format!("{}: {e}", src.display()));
    forget_temp_idml(&path);
    opened?;
    s.execute("file.saveAs", &json!({ "path": out.to_string_lossy() })).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(())
}

/// Tulis berkas buku berisi `chapters` (nama berkas relatif terhadap folder buku).
pub fn write_book(path: &Path, chapters: &[String], style_source: usize) -> Result<(), String> {
    let v = json!({ "documents": chapters, "styleSource": style_source });
    std::fs::write(path, serde_json::to_vec_pretty(&v).unwrap_or_default()).map_err(|e| format!("{}: {e}", path.display()))
}

/// Folder hasil konversi buku InDesign: `<nama buku> (Pubstat)` di sebelah `.indb`.
pub fn converted_dir(indb: &Path) -> PathBuf {
    let stem = indb.file_stem().and_then(|s| s.to_str()).unwrap_or("Buku");
    indb.with_file_name(format!("{stem} (Pubstat)"))
}

/// Kemajuan konversi buku (dibagi dengan antarmuka).
#[derive(Default)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    pub current: String,
    pub errors: Vec<String>,
    pub finished: Option<Result<serde_json::Value, String>>,
}

pub type Shared = std::sync::Arc<std::sync::Mutex<Progress>>;

/// Ubah buku InDesign `.indb` (atau daftar bab `sources`) ke buku Pusaka Studio di `out_dir`.
/// Bab yang gagal dicatat dan dilewati. Mengembalikan jalur berkas `.pubbook`.
pub fn convert_book(name: &str, sources: &[PathBuf], out_dir: &Path, progress: &Shared) -> Result<PathBuf, String> {
    convert_book_with(name, sources, out_dir, progress, true)
}

/// [`convert_book`]; `fonts`: salin juga folder "Document fonts".
pub fn convert_book_with(name: &str, sources: &[PathBuf], out_dir: &Path, progress: &Shared, fonts: bool) -> Result<PathBuf, String> {
    // Konversi ulang tidak boleh menimpa bab yang mungkin telah diedit pengguna.
    let mut destinations = std::collections::HashSet::new();
    for src in sources {
        let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("Bab");
        let file = format!("{stem}.pubstat");
        if !destinations.insert(file.to_lowercase()) || out_dir.join(&file).try_exists().map_err(|e| e.to_string())? {
            return Err(format!("Tujuan bab {file} sudah ada atau namanya berulang. Pilih folder keluaran baru."));
        }
    }
    if out_dir.join(format!("{name}.{EXT}")).try_exists().map_err(|e| e.to_string())? {
        return Err("Buku keluaran sudah ada. Pilih folder keluaran baru.".into());
    }
    std::fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    if let Ok(mut p) = progress.lock() {
        p.total = sources.len();
    }
    let mut chapters = Vec::new();
    for src in sources {
        let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("Bab").to_string();
        if let Ok(mut p) = progress.lock() {
            p.current = stem.clone();
        }
        let file = format!("{stem}.pubstat");
        let r = convert_chapter(src, &out_dir.join(&file));
        if let Ok(mut p) = progress.lock() {
            p.done += 1;
            if let Err(e) = &r {
                p.errors.push(e.clone());
            }
        }
        if r.is_ok() {
            chapters.push(file);
        }
    }
    indesign_done();
    if chapters.is_empty() {
        return Err("Tidak ada bab yang berhasil dibuka.".into());
    }
    // Salin folder Links agar gambar tertaut tetap ditemukan dari folder baru.
    if let Some(first) = sources.first().and_then(|p| p.parent()) {
        for sub in ["Links", "Document fonts"] {
            if sub == "Document fonts" && !fonts {
                continue;
            }
            let from = first.join(sub);
            if from.is_dir() {
                copy_dir(&from, &out_dir.join(sub)).map_err(|e| format!("Aset {} gagal disalin: {e}", from.display()))?;
            }
        }
    }
    let book = out_dir.join(format!("{name}.{EXT}"));
    write_book(&book, &chapters, 0)?;
    Ok(book)
}

/// Bab buku InDesign, sebagai jalur `.indd` lengkap di folder `.indb`.
pub fn indb_sources(indb: &Path) -> Result<Vec<PathBuf>, String> {
    let bytes = std::fs::read(indb).map_err(|e| format!("{}: {e}", indb.display()))?;
    let names = indb_chapters(&bytes);
    if names.is_empty() {
        return Err(format!("{}: daftar bab tidak terbaca.", indb.display()));
    }
    let dir = indb.parent().unwrap_or(Path::new("."));
    Ok(names.into_iter().map(|n| dir.join(n)).collect())
}

pub fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else if !target.exists() {
            std::fs::copy(e.path(), &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn indesign_bridge_preserves_open_documents_and_preferences() {
        let script = super::indesign_script(std::path::Path::new("/tmp/source.indd"), std::path::Path::new("/tmp/out.idml"));
        let harness = r#"
            const vm = require('node:vm'), assert = require('node:assert/strict');
            for (const existing of [false, true]) for (const failure of ['none', 'open', 'export', 'close']) {
                let closes = 0, exports = 0;
                const doc = {id: 42, isValid: true,
                    exportFile() { exports++; if (failure === 'export') throw Error('export'); },
                    close() { closes++; if (failure === 'close') throw Error('close'); }};
                const app = {documents: existing ? [doc] : [], scriptPreferences: {userInteractionLevel: 99},
                    open() { if (failure === 'open') throw Error('open'); return doc; }};
                try {
                    vm.runInNewContext(process.argv[1], {app, File: x => x,
                        UserInteractionLevels: {NEVER_INTERACT: 0}, ExportFormat: {INDESIGN_MARKUP: 1}, SaveOptions: {NO: 0}});
                } catch (e) { assert(['open', 'export', 'close'].includes(e.message)); }
                assert.equal(app.scriptPreferences.userInteractionLevel, 99);
                assert.equal(closes, existing || failure === 'open' ? 0 : 1);
                assert.equal(exports, failure === 'open' ? 0 : 1);
            }
        "#;
        let output = match std::process::Command::new("node").args(["-e", harness, &script]).output() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => { eprintln!("Node tidak tersedia untuk uji mock bridge InDesign"); return; }
            result => result.unwrap(),
        };
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    }

    #[test]
    fn reads_indb_chapter_order() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../template/DDA 2026/DDA2026.indb");
        let Ok(bytes) = std::fs::read(&p) else { return };
        let v = super::indb_chapters(&bytes);
        assert_eq!(v.len(), 24, "{v:?}");
        assert_eq!(v.first().map(String::as_str), Some("01 Cover Depan.indd"));
        assert_eq!(v.last().map(String::as_str), Some("Cover Belakang.indd"));
        assert_eq!(v[22], "Daftar Pustaka.indd");
    }
}

/// Tembolok dokumen hasil baca berkas eksternal (per jalur + waktu ubah), agar buku tidak
/// membaca ulang Word/InDesign/PDF yang sama berkali-kali.
type ExternalCache = std::collections::HashMap<PathBuf, (std::time::SystemTime, std::sync::Arc<tataletak_doc::Document>, Option<std::sync::Arc<tataletak_engine::FontScope>>)>;
static EXTERNAL: std::sync::LazyLock<std::sync::Mutex<ExternalCache>> = std::sync::LazyLock::new(Default::default);

/// Bab Word yang baru disimpan harus dibaca ulang oleh pekerjaan Book berikutnya.
pub fn invalidate_external(path: &Path) {
    if let Ok(mut cache) = EXTERNAL.lock() {
        cache.remove(path);
    }
}

/// Baca bab eksternal (Word, InDesign, IDML, PDF) menjadi dokumen tanpa mengubah berkas aslinya.
pub fn read_external_cached(path: &Path) -> Result<std::sync::Arc<tataletak_doc::Document>, String> {
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Some((t, d, _fonts)) = EXTERNAL.lock().ok().and_then(|c| c.get(path).cloned())
        && t == modified
    {
        return Ok(d);
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let mut s = Session::new();
    if ext == "pdf" {
        crate::pdf::open(&mut s, path)?;
    } else if crate::word::is_word(&ext) {
        crate::word::open(&mut s, path)?;
    } else {
        if ext == "indd" {
            open_indd(&mut s, path)?;
        } else {
            s.execute("file.openIdml", &json!({ "path": path.to_string_lossy() })).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    let doc = s.active().map(|st| st.doc.clone()).ok_or_else(|| format!("{}: dokumen kosong", path.display()))?;
    // The temporary Session closes its font scope on drop; cached chapters still need it.
    let fonts = s.active().and_then(|st| st.fonts.clone());
    if let Ok(mut c) = EXTERNAL.lock() {
        c.insert(path.to_path_buf(), (modified, doc.clone(), fonts));
    }
    Ok(doc)
}

/// Pembaca bab eksternal untuk mesin buku (didaftarkan saat aplikasi mulai).
pub fn read_external(path: &str) -> Result<tataletak_doc::Document, String> {
    read_external_cached(Path::new(path)).map(|d| (*d).clone())
}
