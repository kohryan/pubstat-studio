//! Backend desktop Publikasi Studio.
//!
//! Dokumen disimpan sebagai berkas JSON di folder data aplikasi milik pengguna
//! (mis. `~/Library/Application Support/id.publikasi.studio/documents` di macOS).
//! Tidak ada data yang dikirim ke server.

use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DocSummary {
    id: String,
    title: String,
    template_id: String,
    updated_at: String,
}

fn docs_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Folder data aplikasi tidak ditemukan: {e}"))?
        .join("documents");
    fs::create_dir_all(&dir).map_err(|e| format!("Gagal membuat folder {}: {e}", dir.display()))?;
    Ok(dir)
}

/// Hanya izinkan id alfanumerik dan tanda hubung agar tidak bisa keluar dari folder dokumen.
fn doc_path(app: &AppHandle, id: &str) -> Result<PathBuf, String> {
    let valid = !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !valid {
        return Err("ID dokumen tidak valid".into());
    }
    Ok(docs_dir(app)?.join(format!("{id}.json")))
}

fn summarize(v: &Value) -> Option<DocSummary> {
    let s = |p: &str| v.pointer(p).and_then(Value::as_str).map(str::to_owned);
    Some(DocSummary {
        id: s("/id")?,
        title: s("/meta/title").filter(|t| !t.trim().is_empty()).unwrap_or_else(|| "Tanpa judul".into()),
        template_id: s("/templateId").unwrap_or_default(),
        updated_at: s("/updatedAt").unwrap_or_default(),
    })
}

#[tauri::command]
fn list_documents(app: AppHandle) -> Result<Vec<DocSummary>, String> {
    let mut out: Vec<DocSummary> = fs::read_dir(docs_dir(&app)?)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| fs::read(e.path()).ok())
        .filter_map(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .filter_map(|v| summarize(&v))
        .collect();
    out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(out)
}

#[tauri::command]
fn load_document(app: AppHandle, id: String) -> Result<Option<Value>, String> {
    let path = doc_path(&app, &id)?;
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map(Some).map_err(|e| format!("Dokumen rusak: {e}"))
}

#[tauri::command]
fn save_document(app: AppHandle, id: String, document: Value) -> Result<(), String> {
    if document.get("id").and_then(Value::as_str) != Some(id.as_str()) {
        return Err("ID dokumen tidak cocok".into());
    }
    let path = doc_path(&app, &id)?;
    // Tulis ke berkas sementara lalu ganti nama: penyimpanan atomik, dokumen lama tidak rusak bila gagal.
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec(&document).map_err(|e| e.to_string())?;
    fs::write(&tmp, bytes).map_err(|e| format!("Gagal menyimpan: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("Gagal menyimpan: {e}"))
}

#[tauri::command]
fn delete_document(app: AppHandle, id: String) -> Result<(), String> {
    let path = doc_path(&app, &id)?;
    if path.exists() {
        fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn storage_location(app: AppHandle) -> Result<String, String> {
    Ok(docs_dir(&app)?.display().to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            list_documents,
            load_document,
            save_document,
            delete_document,
            storage_location
        ])
        .run(tauri::generate_context!())
        .expect("gagal menjalankan Publikasi Studio");
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn summary_reads_fields_and_defaults_title() {
        let v = json!({"id": "abc-1", "meta": {"title": "  "}, "templateId": "buku-b5", "updatedAt": "2026-11-27"});
        let s = summarize(&v).unwrap();
        assert_eq!(s.title, "Tanpa judul");
        assert_eq!(s.template_id, "buku-b5");
        assert!(summarize(&json!({"meta": {}})).is_none());
    }
}
