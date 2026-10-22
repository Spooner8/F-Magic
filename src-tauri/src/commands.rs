use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;

use crate::config::{self, AppConfig};
use crate::conversion::{engine, registry::{self, FormatTarget}, tools::{self, ToolStatus}};
use crate::file_tools::{self, FileTool};

#[derive(Debug, Serialize)]
pub struct ConvertResult {
    pub output_path: String,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    Convert { extension: String, label: String },
    Tool { tool: FileTool, label: String },
}

#[tauri::command]
pub fn list_formats(input_path: String) -> Vec<FormatTarget> {
    let ext = PathBuf::from(&input_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_string();
    registry::targets_for(&ext)
}

/// Unified action list for the pie menu: per-file format conversions (only
/// offered for a single dropped file) plus whatever multi- or single-file
/// tools apply to the exact selection (PDF merge, images-to-PDF, ...).
#[tauri::command]
pub fn list_actions(paths: Vec<String>) -> Vec<Action> {
    let path_bufs: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    let mut actions = Vec::new();

    if let [single] = path_bufs.as_slice() {
        let ext = single
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_string();
        actions.extend(registry::targets_for(&ext).into_iter().map(|t| Action::Convert {
            extension: t.extension.to_string(),
            label: t.label.to_string(),
        }));
    }

    actions.extend(
        file_tools::tools_for(&path_bufs)
            .into_iter()
            .map(|t| Action::Tool { tool: t.tool, label: t.label.to_string() }),
    );

    actions
}

#[tauri::command]
pub async fn run_tool(
    paths: Vec<String>,
    tool: FileTool,
    param: Option<String>,
) -> Result<ConvertResult, String> {
    let path_bufs: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    tauri::async_runtime::spawn_blocking(move || file_tools::run(tool, &path_bufs, param.as_deref()))
        .await
        .map_err(|e| e.to_string())?
        .map(|p| ConvertResult { output_path: p.to_string_lossy().to_string() })
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn convert_file(
    app: AppHandle,
    input_path: String,
    output_ext: String,
) -> Result<ConvertResult, String> {
    let input = PathBuf::from(input_path);
    engine::convert_file(&app, &input, &output_ext)
        .await
        .map(|p| ConvertResult {
            output_path: p.to_string_lossy().to_string(),
        })
        .map_err(|e| e.to_string())
}

/// Tells the global drag watcher whether the pie menu is currently showing,
/// so it knows not to park the overlay window out from under the user while
/// they're still picking a format.
#[tauri::command]
pub fn set_menu_active(state: State<'_, Arc<AtomicBool>>, active: bool) {
    state.store(active, Ordering::SeqCst);
}

/// Focuses the overlay window. Must only be called *after* the OS drag has
/// actually completed (i.e. from the Drop event, never from Enter/Over) -
/// stealing focus while Explorer's drag loop is still running breaks the
/// drop entirely.
#[tauri::command]
pub fn focus_overlay(app: AppHandle) {
    if let Some(window) = app.get_webview_window(crate::overlay::OVERLAY_LABEL) {
        let _ = window.set_focus();
    }
}

#[tauri::command]
pub fn tool_status() -> ToolStatus {
    tools::status()
}

#[tauri::command]
pub fn get_config(app: AppHandle) -> AppConfig {
    config::load(&app)
}

#[tauri::command]
pub fn set_config(app: AppHandle, config: AppConfig) -> Result<(), String> {
    config::save(&app, &config).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_settings(app: AppHandle) -> Result<(), String> {
    crate::settings_window::open_or_focus(&app).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_autostart_enabled(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
pub fn set_autostart_enabled(app: AppHandle, enabled: bool) -> Result<(), String> {
    let autolaunch = app.autolaunch();
    if enabled {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    }
    .map_err(|e| e.to_string())
}
