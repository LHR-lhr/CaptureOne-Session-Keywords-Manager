use crate::models::{AppError, ErrorCode, KeywordInfo, KeywordReport, SessionInfo};
use crate::state::{AppState, ScanActivity, ScanResult, ScanStatus};
use parking_lot::Mutex;
use serde::Serialize;
use std::{path::Path, sync::Arc};
use tauri::State;

#[derive(Default)]
pub struct AppContext(Mutex<Option<Arc<AppState>>>);

impl AppContext {
    #[cfg(test)]
    pub(crate) fn with_library(library: AppState) -> Self {
        Self(Mutex::new(Some(Arc::new(library))))
    }

    #[cfg(test)]
    pub(crate) fn close_library(&self) {
        self.0.lock().take();
    }

    fn open(&self) -> Result<Arc<AppState>, AppError> {
        let mut state = self.0.lock();
        if let Some(app) = &*state {
            return Ok(app.clone());
        }
        let home = dirs::home_dir().ok_or_else(|| AppError::new(ErrorCode::PathNotAccessible))?;
        let app = Arc::new(AppState::open(home.join(".photo-manager"))?);
        *state = Some(app.clone());
        Ok(app)
    }
}

type Context<'a> = State<'a, Arc<AppContext>>;

// Keep filesystem traversal, serialization and larger queries off the UI and async executor threads.
async fn with_library<T: Send + 'static>(
    context: Context<'_>,
    action: impl FnOnce(&AppState) -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    let context = context.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = context.open()?;
        action(&state)
    })
    .await
    .map_err(|_| AppError::new(ErrorCode::Unknown))?
}

#[derive(Serialize)]
pub struct InitResult {
    last_path: Option<String>,
    recent_paths: Vec<String>,
    has_existing_data: bool,
    recovered: bool,
}

#[tauri::command]
pub async fn initialize(state: Context<'_>) -> Result<InitResult, AppError> {
    with_library(state, |app| {
        let lib = app.library();
        Ok(InitResult {
            last_path: lib.snapshot.config.last_scan_path.clone(),
            recent_paths: lib.snapshot.config.recent_paths.clone(),
            has_existing_data: !lib.snapshot.photos.is_empty(),
            recovered: lib.recovered,
        })
    })
    .await
}

#[tauri::command]
pub async fn scan_path(
    state: Context<'_>,
    path: String,
    force_refresh: bool,
) -> Result<ScanResult, AppError> {
    with_library(state, move |app| app.scan(Path::new(&path), force_refresh)).await
}

#[tauri::command]
pub async fn get_keyword_report(state: Context<'_>) -> Result<Arc<KeywordReport>, AppError> {
    with_library(state, |app| Ok(app.library().report.clone())).await
}

#[tauri::command]
pub async fn get_keywords(
    state: Context<'_>,
    sort_by_usage: Option<bool>,
) -> Result<Vec<KeywordInfo>, AppError> {
    with_library(state, move |app| {
        let mut keywords = app.library().report.keywords.clone();
        if sort_by_usage == Some(false) {
            keywords.sort_by(|a, b| a.id.cmp(&b.id));
        }
        Ok(keywords)
    })
    .await
}

#[tauri::command]
pub async fn get_sessions(state: Context<'_>) -> Result<Vec<SessionInfo>, AppError> {
    with_library(state, |app| {
        Ok(app
            .library()
            .report
            .sessions
            .iter()
            .map(|row| row.session.clone())
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn get_session_keywords(
    state: Context<'_>,
    session_name: String,
) -> Result<Vec<(String, usize)>, AppError> {
    with_library(state, move |app| {
        let library = app.library();
        let sessions = &library.report.sessions;
        let selected = if let Some(row) = sessions.iter().find(|s| s.session.path == session_name) {
            Some(row)
        } else {
            let mut matches = sessions.iter().filter(|s| s.session.name == session_name);
            let first = matches.next();
            if matches.next().is_some() {
                return Err(AppError::new(ErrorCode::InvalidParams));
            }
            first
        };
        Ok(selected
            .into_iter()
            .flat_map(|s| &s.keywords)
            .map(|k| (k.display_name.clone(), k.photo_count))
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn get_scan_status(state: Context<'_>) -> Result<ScanStatus, AppError> {
    with_library(state, |app| Ok(app.activity().status)).await
}

#[tauri::command]
pub async fn get_scan_progress(state: Context<'_>) -> Result<ScanActivity, AppError> {
    with_library(state, |app| Ok(app.activity())).await
}

#[tauri::command]
pub async fn cancel_scan(state: Context<'_>) -> Result<(), AppError> {
    with_library(state, |app| {
        app.cancel();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn clear_all_data(state: Context<'_>) -> Result<(), AppError> {
    with_library(state, |app| app.clear()).await
}
