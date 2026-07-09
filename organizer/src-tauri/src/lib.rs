use std::collections::HashSet;
use std::path::PathBuf;

use tauri::{AppHandle, Emitter, Manager};
use tidydesk_core::{
    build_plan, execute_plan as core_execute, list_runs as core_list_runs,
    scan, undo_run as core_undo, AppSettings, ExecutionReport, MovePlan, RunSummary,
    ScanOptions, UndoReport,
};

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|d| d.join("settings.json"))
        .map_err(|e| e.to_string())
}

fn journal_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|d| d.join("journals"))
        .map_err(|e| e.to_string())
}

/// Folders offered on first run: the classic clutter magnets that exist
/// on this machine.
fn default_roots() -> Vec<PathBuf> {
    [
        dirs::desktop_dir(),
        dirs::download_dir(),
        dirs::document_dir(),
    ]
    .into_iter()
    .flatten()
    .filter(|p| p.is_dir())
    .collect()
}

#[tauri::command]
fn load_settings(app: AppHandle) -> Result<AppSettings, String> {
    let mut settings = AppSettings::load(&settings_path(&app)?);
    if settings.roots.is_empty() {
        settings.roots = default_roots();
    }
    Ok(settings)
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: AppSettings) -> Result<(), String> {
    settings
        .save(&settings_path(&app)?)
        .map_err(|e| e.to_string())
}

/// Audit: scan the configured folders and return a reviewable plan.
/// Read-only — this command never modifies the filesystem.
#[tauri::command]
async fn scan_and_plan(app: AppHandle) -> Result<MovePlan, String> {
    let settings = load_settings(app.clone())?;
    tauri::async_runtime::spawn_blocking(move || {
        let options = ScanOptions {
            roots: settings.roots.clone(),
            excludes: settings.excludes.clone(),
            detect_duplicates: settings.detect_duplicates,
        };
        let scan_result = scan(&options, |p| {
            let _ = app.emit("scan_progress", &p);
        })
        .map_err(|e| e.to_string())?;
        build_plan(&scan_result, &settings.rules).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Action: apply the selected subset of a reviewed plan.
#[tauri::command]
async fn execute_plan(
    app: AppHandle,
    plan: MovePlan,
    selected: Vec<usize>,
) -> Result<ExecutionReport, String> {
    let journals = journal_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let selected: HashSet<usize> = selected.into_iter().collect();
        core_execute(&plan, Some(&selected), &journals, |p| {
            let _ = app.emit("execute_progress", &p);
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn list_runs(app: AppHandle) -> Result<Vec<RunSummary>, String> {
    core_list_runs(&journal_dir(&app)?).map_err(|e| e.to_string())
}

#[tauri::command]
async fn undo_run(app: AppHandle, run_id: String) -> Result<UndoReport, String> {
    let journals = journal_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        core_undo(&journals, &run_id, |done, total| {
            let _ = app.emit("undo_progress", &(done, total));
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            load_settings,
            save_settings,
            scan_and_plan,
            execute_plan,
            list_runs,
            undo_run
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
