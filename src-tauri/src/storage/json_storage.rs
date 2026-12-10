use crate::models::{
    keyword_entries, AppConfig, AppError, ErrorCode, Photo, SessionInfo, Snapshot,
};
use crate::services::logical_photo_path;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

const CURRENT: &str = "library.json";
const PREVIOUS: &str = "library.previous.json";
const PENDING: &str = "library.pending.json";
const CLEAR_REQUEST: &str = "library.clear-request";
const LEGACY: [&str; 4] = [
    "photos.json",
    "sessions.json",
    "keywords.json",
    "config.json",
];

#[derive(Serialize, Deserialize)]
struct StoredLibrary<T> {
    version: u32,
    library: T,
}

pub struct StorageManager {
    directory: PathBuf,
    _exclusive_lock: File,
}

fn write_error(_: io::Error) -> AppError {
    AppError::new(ErrorCode::StorageWriteFailed)
}

impl StorageManager {
    pub fn open(directory: PathBuf) -> Result<Self, AppError> {
        // All mutating filesystem calls live here. No command accepts a destination path.
        // Refuse redirected storage and a home/data directory nested inside a session.
        if fs::symlink_metadata(&directory).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(AppError::new(ErrorCode::StorageWriteFailed));
        }
        let parent = directory
            .parent()
            .ok_or_else(|| AppError::new(ErrorCode::PathNotAccessible))?;
        let parent = dunce::canonicalize(parent)?;
        let directory = parent.join(
            directory
                .file_name()
                .ok_or_else(|| AppError::new(ErrorCode::PathNotAccessible))?,
        );
        Self::ensure_outside_session(&directory)?;
        let mut directories = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            directories.mode(0o700);
        }
        directories
            .recursive(true)
            .create(&directory)
            .map_err(write_error)?;
        Self::verify_location(&directory)?;
        let lock_path = directory.join("library.lock");
        if fs::symlink_metadata(&lock_path).is_ok_and(|m| !m.file_type().is_file()) {
            return Err(AppError::new(ErrorCode::StorageWriteFailed));
        }
        let mut options = OpenOptions::new();
        options.write(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(0);
        }
        let lock = options.open(lock_path).map_err(write_error)?;
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            // SAFETY: the descriptor is valid and owned by this File until the manager drops.
            if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
                return Err(AppError::new(ErrorCode::StorageWriteFailed));
            }
        }
        Ok(Self {
            directory,
            _exclusive_lock: lock,
        })
    }

    // Reject a redirected app directory even if it was replaced after startup.
    // In particular, clearing local data must never follow a link into a session.
    fn verify_location(directory: &Path) -> Result<(), AppError> {
        if dunce::canonicalize(directory).map_err(write_error)? != directory {
            return Err(AppError::new(ErrorCode::StorageWriteFailed));
        }
        Self::ensure_outside_session(directory)
    }

    fn ensure_outside_session(directory: &Path) -> Result<(), AppError> {
        for ancestor in directory.ancestors().filter(|p| p.exists()) {
            for entry in fs::read_dir(ancestor)? {
                if entry?
                    .path()
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("cosessiondb"))
                {
                    return Err(AppError::new(ErrorCode::StorageWriteFailed));
                }
            }
        }
        Ok(())
    }

    fn read<T: serde::de::DeserializeOwned>(&self, name: &str) -> Result<Option<T>, AppError> {
        let path = self.directory.join(name);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if !metadata.file_type().is_file() => {
                return Err(AppError::new(ErrorCode::StorageReadFailed))
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(AppError::new(ErrorCode::StorageReadFailed)),
            _ => {}
        }
        let reader = BufReader::new(
            File::open(path).map_err(|_| AppError::new(ErrorCode::StorageReadFailed))?,
        );
        serde_json::from_reader(reader).map(Some).map_err(|err| {
            AppError::new(if err.is_io() {
                ErrorCode::StorageReadFailed
            } else {
                ErrorCode::DataCorrupted
            })
        })
    }

    pub fn load(&self) -> Result<(Snapshot, bool), AppError> {
        self.finish_requested_clear()?;
        match self.read_snapshot(CURRENT) {
            Ok(Some(snapshot)) => Ok((snapshot, false)),
            Ok(None) => match self.read_snapshot(PREVIOUS)? {
                Some(old) => Ok((old, true)),
                None => Ok((self.load_legacy()?, false)),
            },
            Err(err) if err.code == ErrorCode::DataCorrupted => self
                .read_snapshot(PREVIOUS)?
                .map(|old| (old, true))
                .ok_or(err),
            Err(err) => Err(err),
        }
    }

    fn read_snapshot(&self, name: &str) -> Result<Option<Snapshot>, AppError> {
        let record = self.read::<StoredLibrary<Snapshot>>(name);
        if matches!(&record, Err(e) if e.code == ErrorCode::DataCorrupted) {
            // A newer app may use an incompatible payload. Do not roll it back as corruption.
            #[derive(Deserialize)]
            struct Header {
                version: u32,
            }
            if self
                .read::<Header>(name)
                .is_ok_and(|header| header.is_some_and(|h| h.version > 1))
            {
                return Err(AppError::new(ErrorCode::InvalidFormat));
            }
        }
        let Some(record) = record? else {
            return Ok(None);
        };
        if record.version != 1 {
            return Err(AppError::new(ErrorCode::InvalidFormat));
        }
        if record.library.photos.iter().any(|(id, photo)| {
            id != &photo.id || !record.library.sessions.contains_key(&photo.session.path)
        }) {
            return Err(AppError::new(ErrorCode::DataCorrupted));
        }
        Ok(Some(record.library))
    }

    /// Commit a complete generation. A crash between renames leaves PREVIOUS readable.
    pub fn save(&self, snapshot: &Snapshot, recovered: bool) -> Result<(), AppError> {
        Self::verify_location(&self.directory)?;
        self.finish_requested_clear()?;
        self.remove(PENDING)?;
        let pending = self.directory.join(PENDING);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&pending).map_err(write_error)?;
        {
            let mut writer = BufWriter::new(&mut file);
            serde_json::to_writer(
                &mut writer,
                &StoredLibrary {
                    version: 1,
                    library: snapshot,
                },
            )
            .map_err(|_| AppError::new(ErrorCode::StorageWriteFailed))?;
            writer.flush().map_err(write_error)?;
        }
        file.sync_all().map_err(write_error)?;
        drop(file);
        let current = self.directory.join(CURRENT);
        // After recovery, PREVIOUS is the last good generation. Never rotate a damaged file over it.
        if !recovered && current.try_exists().map_err(write_error)? {
            fs::rename(&current, self.directory.join(PREVIOUS)).map_err(write_error)?;
        }
        fs::rename(pending, current).map_err(write_error)
    }

    fn remove(&self, name: &str) -> Result<(), AppError> {
        match fs::remove_file(self.directory.join(name)) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result.map_err(write_error),
        }
    }

    pub fn request_clear(&self) -> Result<(), AppError> {
        Self::verify_location(&self.directory)?;
        let marker = self.directory.join(CLEAR_REQUEST);
        if !marker.try_exists().map_err(write_error)? {
            File::create_new(marker)
                .map_err(write_error)?
                .sync_all()
                .map_err(write_error)?;
        }
        Ok(())
    }

    // The marker is the commit point. Complete an interrupted clear before opening a
    // generation or accepting another write, including when only a legacy library exists.
    pub fn finish_requested_clear(&self) -> Result<(), AppError> {
        if !self
            .directory
            .join(CLEAR_REQUEST)
            .try_exists()
            .map_err(write_error)?
        {
            return Ok(());
        }
        Self::verify_location(&self.directory)?;
        for name in LEGACY {
            self.remove(&format!("{name}.tmp"))?;
            self.remove(name)?;
        }
        for name in [PENDING, PREVIOUS, CURRENT, CLEAR_REQUEST] {
            self.remove(name)?;
        }
        Ok(())
    }

    fn load_legacy(&self) -> Result<Snapshot, AppError> {
        let Some(photos) = self.read::<BTreeMap<String, LegacyPhoto>>("photos.json")? else {
            if LEGACY[1..]
                .iter()
                .any(|name| self.directory.join(name).exists())
            {
                return Err(AppError::new(ErrorCode::DataCorrupted));
            }
            return Ok(Snapshot::default());
        };
        let mut snapshot = Snapshot {
            config: self.read::<AppConfig>("config.json")?.unwrap_or_default(),
            ..Snapshot::default()
        };
        for old in photos.into_values() {
            let id = logical_photo_path(Path::new(&old.file_path))
                .map(|(p, _)| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| old.file_path.clone());
            snapshot
                .sessions
                .insert(old.session.path.clone(), old.session.clone());
            let keywords = keyword_entries(
                old.keywords
                    .into_iter()
                    .map(|k| (k.keyword_id, k.original_order))
                    .collect(),
            );
            Arc::make_mut(&mut snapshot.photos).insert(
                id.clone(),
                Arc::new(Photo {
                    id,
                    filename: old.filename,
                    session: old.session,
                    file_path: old.file_path,
                    keywords,
                    last_modified: old.last_modified,
                    fingerprint: None,
                }),
            );
        }
        Ok(snapshot)
    }
}

#[derive(Deserialize)]
struct LegacyPhoto {
    filename: String,
    session: SessionInfo,
    file_path: String,
    keywords: Vec<LegacyKeyword>,
    last_modified: u64,
}

#[derive(Deserialize)]
struct LegacyKeyword {
    keyword_id: String,
    original_order: usize,
}
