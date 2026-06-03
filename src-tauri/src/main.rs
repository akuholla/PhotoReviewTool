#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::Command;
use serde::{Deserialize, Serialize};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rfd;

// ── Types ─────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone)]
pub struct FolderNode {
    pub name: String,
    pub path: String,
    pub depth: u32,
    pub photo_count: u32,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct PhotoInfo {
    pub name: String,
    pub path: String,
}

#[derive(Serialize, Deserialize)]
pub struct DeleteResult {
    pub deleted: u32,
    pub failed: Vec<String>,
}

// ── Helpers ───────────────────────────────────────────────────────

const IMAGE_EXTS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "tiff", "tif",
    "heic", "heif", "avif", "svg",
];

fn is_image(name: &str) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    IMAGE_EXTS.contains(&ext.as_str())
}

fn is_heic(name: &str) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    ext == "heic" || ext == "heif"
}

fn mime_from_name(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "tiff" | "tif" => "image/tiff",
        _ => "image/jpeg",
    }
}

// ── Commands ──────────────────────────────────────────────────────

#[tauri::command]
async fn pick_folder() -> Result<Option<String>, String> {
    let handle = rfd::AsyncFileDialog::new()
        .set_title("Select Photo Folder")
        .pick_folder()
        .await;
    Ok(handle.map(|h| h.path().to_string_lossy().to_string()))
}

#[tauri::command]
async fn list_directory(root: String) -> Result<Vec<FolderNode>, String> {
    let root_path = PathBuf::from(&root);
    if !root_path.is_dir() {
        return Err(format!("Not a directory: {}", root));
    }
    let mut nodes: Vec<FolderNode> = Vec::new();
    collect_dirs(&root_path, 0, &mut nodes).map_err(|e| e.to_string())?;
    Ok(nodes)
}

fn collect_dirs(dir: &std::path::Path, depth: u32, out: &mut Vec<FolderNode>) -> std::io::Result<()> {
    let mut photo_count = 0u32;
    let mut subdirs: Vec<PathBuf> = Vec::new();

    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let ft = entry.file_type()?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') { continue; }
        if ft.is_dir() {
            subdirs.push(entry.path());
        } else if ft.is_file() && is_image(&name) {
            photo_count += 1;
        }
    }

    let path_str = dir.to_string_lossy().to_string();
    let name = dir.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path_str.clone());

    out.push(FolderNode { name, path: path_str, depth, photo_count });
    subdirs.sort();
    for sub in subdirs {
        collect_dirs(&sub, depth + 1, out)?;
    }
    Ok(())
}

#[tauri::command]
async fn list_photos(dir: String) -> Result<Vec<PhotoInfo>, String> {
    let dir_path = PathBuf::from(&dir);
    let mut photos: Vec<PhotoInfo> = Vec::new();

    for entry in std::fs::read_dir(&dir_path).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let ft = entry.file_type().map_err(|e| e.to_string())?;
        if !ft.is_file() { continue; }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || !is_image(&name) { continue; }
        photos.push(PhotoInfo { name, path: entry.path().to_string_lossy().to_string() });
    }
    photos.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(photos)
}

#[tauri::command]
async fn get_thumbnail(path: String, size: u32) -> Result<String, String> {
    let p = PathBuf::from(&path);
    let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
    let bytes = if is_heic(&name) {
        decode_heic_jpeg(&path, size)?
    } else {
        decode_image_jpeg(&path, size)?
    };
    Ok(format!("data:image/jpeg;base64,{}", B64.encode(&bytes)))
}

#[tauri::command]
async fn get_full_image(path: String) -> Result<String, String> {
    let p = PathBuf::from(&path);
    let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
    if is_heic(&name) {
        let bytes = decode_heic_jpeg(&path, 4096)?;
        Ok(format!("data:image/jpeg;base64,{}", B64.encode(&bytes)))
    } else {
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let mime = mime_from_name(&name);
        Ok(format!("data:{};base64,{}", mime, B64.encode(&bytes)))
    }
}

fn decode_image_jpeg(path: &str, max_size: u32) -> Result<Vec<u8>, String> {
    let img = image::open(path).map_err(|e| format!("open failed: {}", e))?;
    let thumb = img.thumbnail(max_size, max_size);
    let mut buf = Vec::new();
    thumb.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Jpeg)
        .map_err(|e| e.to_string())?;
    Ok(buf)
}

#[cfg(target_os = "macos")]
fn decode_heic_jpeg(path: &str, max_size: u32) -> Result<Vec<u8>, String> {
    let tmp = std::env::temp_dir().join(format!(
        "pv_{}.jpg",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos()
    ));
    let out = Command::new("sips")
        .args(["-s", "format", "jpeg", "-Z", &max_size.to_string(), path, "--out", tmp.to_str().unwrap()])
        .output()
        .map_err(|e| format!("sips: {}", e))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).to_string());
    }
    let bytes = std::fs::read(&tmp).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&tmp);
    Ok(bytes)
}

#[cfg(not(target_os = "macos"))]
fn decode_heic_jpeg(_path: &str, _max_size: u32) -> Result<Vec<u8>, String> {
    Err("HEIC decoding requires macOS".to_string())
}

#[tauri::command]
async fn delete_files(paths: Vec<String>) -> Result<DeleteResult, String> {
    let mut deleted = 0u32;
    let mut failed: Vec<String> = Vec::new();
    for path in &paths {
        match std::fs::remove_file(path) {
            Ok(_) => deleted += 1,
            Err(e) => failed.push(format!("{}: {}", path, e)),
        }
    }
    Ok(DeleteResult { deleted, failed })
}

// ── Entry ─────────────────────────────────────────────────────────

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            pick_folder,
            list_directory,
            list_photos,
            get_thumbnail,
            get_full_image,
            delete_files,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
