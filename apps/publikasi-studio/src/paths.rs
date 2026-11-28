//! Lokasi penyimpanan lokal pengguna.

use std::path::PathBuf;

fn home() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// Folder bernama `name` di bawah `parent`; bila belum ada tetapi folder lama dari sebelum
/// aplikasi berganti nama (`legacy`) ada, folder lama itu yang dipakai agar dokumen yang sudah
/// ada tetap muncul.
fn named_dir(parent: PathBuf, name: &str, legacy: &str) -> PathBuf {
    let d = parent.join(name);
    let old = parent.join(legacy);
    if !d.exists() && old.is_dir() { old } else { d }
}

/// Folder dokumen bawaan: `~/Documents/Pubstat Studio` (atau `Publikasi Studio` lama bila ada).
pub fn documents_dir() -> PathBuf {
    let d = named_dir(home().join("Documents"), "Pubstat Studio", "Publikasi Studio");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Folder pemulihan dokumen yang belum tersimpan.
pub fn recovery_dir() -> PathBuf {
    let base = if cfg!(target_os = "macos") {
        named_dir(home().join("Library/Application Support"), "Pubstat Studio", "Publikasi Studio")
    } else if cfg!(target_os = "windows") {
        // %APPDATA%\Pubstat Studio
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| home().join("AppData").join("Roaming")).join("Pubstat Studio")
    } else {
        home().join(".local/share/publikasi-studio")
    };
    let d = base.join("recovery");
    let _ = std::fs::create_dir_all(&d);
    d
}
