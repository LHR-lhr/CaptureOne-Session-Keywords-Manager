use crate::models::{AppError, ErrorCode, KeywordReport, Snapshot};
use crate::services::{scan_directory, ScanProgress};
use crate::storage::StorageManager;
use parking_lot::{Mutex, MutexGuard, RwLock};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

pub struct Library {
    pub snapshot: Snapshot,
    pub report: Arc<KeywordReport>,
    pub recovered: bool,
}

impl Library {
    fn new(mut snapshot: Snapshot, recovered: bool) -> Self {
        // Older snapshots indexed empty sidecars as photos. Apply the same rule on load as on scan.
        Arc::make_mut(&mut snapshot.photos).retain(|_, photo| !photo.keywords.is_empty());
        let report = Arc::new(KeywordReport::from_snapshot(&snapshot));
        Self {
            snapshot,
            report,
            recovered,
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ScanStatus {
    #[default]
    Idle,
    Scanning,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Default, Clone, Serialize)]
pub struct ScanActivity {
    pub status: ScanStatus,
    #[serde(flatten)]
    pub progress: ScanProgress,
}

#[derive(Debug, Serialize)]
pub struct ScanResult {
    pub total_photos: usize,
    pub total_keywords: usize,
    pub total_sessions: usize,
    #[serde(flatten)]
    pub progress: ScanProgress,
}

pub struct AppState {
    storage: StorageManager,
    current: RwLock<Arc<Library>>,
    writer: Mutex<()>,
    activity: Mutex<ScanActivity>,
    cancelled: AtomicBool,
}

impl AppState {
    pub fn open(directory: PathBuf) -> Result<Self, AppError> {
        let storage = StorageManager::open(directory)?;
        let (snapshot, recovered) = storage.load()?;
        Ok(Self {
            storage,
            current: RwLock::new(Arc::new(Library::new(snapshot, recovered))),
            writer: Mutex::new(()),
            activity: Mutex::default(),
            cancelled: AtomicBool::new(false),
        })
    }

    pub fn library(&self) -> Arc<Library> {
        self.current.read().clone()
    }

    fn begin_write(&self) -> Result<MutexGuard<'_, ()>, AppError> {
        self.writer
            .try_lock()
            .ok_or_else(|| AppError::new(ErrorCode::ScanInProgress))
    }

    // Readers keep their last complete generation while a writer builds and persists the next.
    fn publish(&self, snapshot: Snapshot) -> Result<Arc<Library>, AppError> {
        let next = Arc::new(Library::new(snapshot, false));
        self.storage
            .save(&next.snapshot, self.library().recovered)?;
        *self.current.write() = next.clone();
        Ok(next)
    }

    pub fn scan(&self, path: &Path, force: bool) -> Result<ScanResult, AppError> {
        let _writer = self.begin_write()?;
        self.cancelled.store(false, Ordering::Release);
        *self.activity.lock() = ScanActivity {
            status: ScanStatus::Scanning,
            ..Default::default()
        };
        let result = self.scan_and_commit(path, force);
        self.activity.lock().status = match &result {
            Ok(_) => ScanStatus::Completed,
            Err(e) if e.code == ErrorCode::ScanCancelled => ScanStatus::Cancelled,
            Err(_) => ScanStatus::Failed,
        };
        result
    }

    fn scan_and_commit(&self, path: &Path, force: bool) -> Result<ScanResult, AppError> {
        let previous = self.library();
        let report = scan_directory(path, &previous.snapshot, force, |progress| {
            if self.cancelled.load(Ordering::Acquire) {
                return Err(AppError::new(ErrorCode::ScanCancelled));
            }
            if progress.examined % 64 == 0 && progress.examined > 0 {
                self.activity.lock().progress = progress.clone();
            }
            Ok(())
        })?;
        self.activity.lock().progress = report.progress.clone();
        let mut config = previous.snapshot.config.clone();
        config.recent_paths.retain(|p| p != &report.root);
        config.recent_paths.insert(0, report.root.clone());
        config.recent_paths.truncate(10);
        config.last_scan_path = Some(report.root);
        let library = self.publish(Snapshot {
            photos: Arc::new(report.photos),
            sessions: report.sessions,
            config,
            legacy_edits: previous.snapshot.legacy_edits.clone(),
        })?;
        Ok(ScanResult {
            total_photos: library.snapshot.photos.len(),
            total_sessions: library.snapshot.sessions.len(),
            total_keywords: library.report.keywords.len(),
            progress: report.progress,
        })
    }

    pub fn activity(&self) -> ScanActivity {
        self.activity.lock().clone()
    }
    pub fn cancel(&self) {
        if self.activity.lock().status == ScanStatus::Scanning {
            self.cancelled.store(true, Ordering::Release);
        }
    }

    pub fn clear(&self) -> Result<(), AppError> {
        let _writer = self.begin_write()?;
        self.storage.request_clear()?;
        *self.current.write() = Arc::new(Library::new(Snapshot::default(), false));
        *self.activity.lock() = ScanActivity::default();
        self.storage.finish_requested_clear()
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
