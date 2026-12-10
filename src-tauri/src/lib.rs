mod commands;
mod models;
mod services;
mod state;
mod storage;

use std::sync::Arc;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    register_commands(tauri::Builder::default())
        .manage(Arc::new(commands::AppContext::default()))
        .run(tauri::generate_context!())
        .expect("failed to start the keyword manager");
}

fn register_commands<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        commands::initialize,
        commands::scan_path,
        commands::get_scan_status,
        commands::get_scan_progress,
        commands::cancel_scan,
        commands::get_keyword_report,
        commands::get_keywords,
        commands::get_sessions,
        commands::get_session_keywords,
        commands::select_folder,
        commands::clear_all_data,
    ])
}
