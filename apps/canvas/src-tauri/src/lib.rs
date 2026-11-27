use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use astahrust_model::ProjectFile;
use astahrust_project::{load_project, save_project};
use tauri::Manager;

fn apply_env_file() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.env");
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() || std::env::var_os(key).is_some() {
            continue;
        }
        std::env::set_var(key, value.trim());
    }
}

fn display_path(path: PathBuf) -> String {
    let text = path.to_string_lossy().to_string();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

#[tauri::command]
fn read_project_file(path: String) -> Result<ProjectFile, String> {
    load_project(Path::new(&path)).map_err(|err| err.message)
}

#[tauri::command]
fn write_project_file(path: String, project: ProjectFile) -> Result<(), String> {
    save_project(Path::new(&path), &project).map_err(|err| err.message)
}

#[tauri::command]
fn project_file_stamp(path: String) -> Result<String, String> {
    let meta = fs::metadata(&path).map_err(|err| format!("无法读取文件信息 {path}：{err}"))?;
    let modified = meta
        .modified()
        .map_err(|err| format!("无法读取修改时间：{err}"))?
        .duration_since(UNIX_EPOCH)
        .map_err(|err| err.to_string())?
        .as_millis();
    Ok(format!("{modified}:{}", meta.len()))
}

#[tauri::command]
fn default_project_path() -> Result<String, String> {
    let raw = std::env::var("ASTAHRUST_PROJECT").map_err(|_| "未在 .env 设置 ASTAHRUST_PROJECT".to_string())?;
    let path = PathBuf::from(raw.trim());
    Ok(display_path(path.canonicalize().unwrap_or(path)))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    apply_env_file();
    let width = std::env::var("ASTAHRUST_WINDOW_WIDTH").ok().and_then(|value| value.parse().ok()).unwrap_or(1280.0);
    let height = std::env::var("ASTAHRUST_WINDOW_HEIGHT").ok().and_then(|value| value.parse().ok()).unwrap_or(800.0);
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_size(tauri::Size::Logical(tauri::LogicalSize::new(width, height)));
                let _ = window.set_title("建模");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            read_project_file,
            write_project_file,
            project_file_stamp,
            default_project_path
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
