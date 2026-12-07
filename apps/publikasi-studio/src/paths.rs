//! Lokasi penyimpanan lokal pengguna.

use std::path::PathBuf;

fn home() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// Folder bernama `name` di bawah `parent`; bila belum ada tetapi folder lama dari sebelum
/// aplikasi berganti nama (`legacy`) ada, folder lama itu yang dipakai agar dokumen yang sudah
/// ada tetap muncul.
fn named_dir(parent: PathBuf, names: &[&str]) -> PathBuf {
    names.iter().map(|name| parent.join(name)).find(|p| p.is_dir()).unwrap_or_else(|| parent.join(names[0]))
}

/// Folder dokumen bawaan: `~/Documents/Pubstat Studio` (atau `Publikasi Studio` lama bila ada).
pub fn documents_dir() -> PathBuf {
    let d = named_dir(home().join("Documents"), &["Pusaka Studio", "Pubstat Studio", "Publikasi Studio"]);
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Folder pemulihan dokumen yang belum tersimpan.
pub fn recovery_dir() -> PathBuf {
    let base = if cfg!(target_os = "macos") {
        named_dir(home().join("Library/Application Support"), &["Pusaka Studio", "Pubstat Studio", "Publikasi Studio"])
    } else if cfg!(target_os = "windows") {
        // %APPDATA%\Pubstat Studio
        named_dir(std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| home().join("AppData").join("Roaming")), &["Pusaka Studio", "Pubstat Studio"])
    } else {
        named_dir(home().join(".local/share"), &["pusaka-studio", "publikasi-studio"])
    };
    let d = base.join("recovery");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Folder preset publikasi: bawaan aplikasi (Resources/templates di macOS, templates di sebelah
/// program di Windows, atau packaging/templates saat pengembangan) lalu milik pengguna
/// (`Dokumen/Pubstat Studio/Template`).
pub fn template_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        v.push(dir.join("../Resources/templates"));
        v.push(dir.join("templates"));
    }
    v.push(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../packaging/templates")));
    v.push(documents_dir().join("Template"));
    let mut out: Vec<PathBuf> = Vec::new();
    for d in v {
        if let Ok(c) = d.canonicalize()
            && c.is_dir()
            && !out.contains(&c)
        {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn rebrand_keeps_existing_documents_and_recovery_folders() {
        let dir = crate::word::temp_dir("rebrand-paths");
        std::fs::create_dir_all(dir.join("Publikasi Studio")).unwrap();
        let names = ["Pusaka Studio", "Pubstat Studio", "Publikasi Studio"];
        assert_eq!(super::named_dir(dir.clone(), &names), dir.join("Publikasi Studio"));
        std::fs::create_dir(dir.join("Pubstat Studio")).unwrap();
        assert_eq!(super::named_dir(dir.clone(), &names), dir.join("Pubstat Studio"));
        std::fs::create_dir(dir.join("Pusaka Studio")).unwrap();
        assert_eq!(super::named_dir(dir.clone(), &names), dir.join("Pusaka Studio"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
