use super::parser_service::parse_keywords;
use crate::models::{AppError, ErrorCode, FileFingerprint, Photo, SessionInfo, Snapshot};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::UNIX_EPOCH,
};
use walkdir::{DirEntry, WalkDir};

#[derive(Default, Debug, Clone, Serialize)]
pub struct ScanProgress {
    pub examined: usize,
    pub reused: usize,
    pub failed_files: usize,
    pub untagged: usize,
}

pub struct ScanReport {
    pub photos: BTreeMap<String, Arc<Photo>>,
    pub sessions: BTreeMap<String, SessionInfo>,
    pub root: String,
    pub progress: ScanProgress,
}

fn path_string(path: &Path) -> Result<String, AppError> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| AppError::new(ErrorCode::InvalidFormat))
}

fn has_extension(path: &Path, expected: &str) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case(expected))
}

fn should_visit(entry: &DirEntry) -> bool {
    if entry.depth() == 0 || !entry.file_type().is_dir() {
        return true;
    }
    let name = entry.file_name().to_string_lossy();
    ![
        "Cache",
        "Caches",
        "Output",
        "Outputs",
        "Trash",
        ".photo-manager",
        ".git",
    ]
    .iter()
    .any(|ignore| name.eq_ignore_ascii_case(ignore))
}

/// The same original can have an adjustment file in several Settings versions.
/// Use the highest numeric version *per photo*, including photos present only in older versions.
pub(crate) fn logical_photo_path(sidecar: &Path) -> Option<(PathBuf, u32)> {
    let settings = sidecar.ancestors().skip(1).find(|dir| {
        dir.parent()
            .and_then(Path::file_name)
            .is_some_and(|n| n.eq_ignore_ascii_case("CaptureOne"))
            && dir
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.to_ascii_lowercase().starts_with("settings"))
    })?;
    let suffix = settings.file_name()?.to_str()?.get("Settings".len()..)?;
    let version = if suffix.is_empty() {
        0
    } else {
        suffix.parse().ok()?
    };
    let folder = settings.parent()?.parent()?;
    let original = folder
        .join(sidecar.strip_prefix(settings).ok()?)
        .with_extension("");
    Some((original, version))
}

pub fn scan_directory(
    root: &Path,
    previous: &Snapshot,
    force: bool,
    mut checkpoint: impl FnMut(&ScanProgress) -> Result<(), AppError>,
) -> Result<ScanReport, AppError> {
    let root =
        dunce::canonicalize(root).map_err(|_| AppError::new(ErrorCode::PathNotAccessible))?;
    if !root.is_dir() {
        return Err(AppError::new(ErrorCode::NoValidPath));
    }
    let mut sessions = BTreeMap::new();
    let mut sidecars = BTreeMap::new();
    let mut progress = ScanProgress::default();

    for entry in WalkDir::new(&root)
        .follow_links(false)
        .into_iter()
        .filter_entry(should_visit)
    {
        checkpoint(&progress)?;
        // A failed directory traversal makes deletions ambiguous. Keep the last committed scan.
        let entry = entry.map_err(|_| AppError::new(ErrorCode::FileReadFailed))?;
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if has_extension(path, "cosessiondb") {
            let parent = path
                .parent()
                .ok_or_else(|| AppError::new(ErrorCode::NoValidPath))?;
            let session = SessionInfo {
                path: path_string(parent)?,
                name: path_string(Path::new(path.file_stem().unwrap_or_default()))?,
            };
            sessions
                .entry(parent.to_owned())
                .and_modify(|existing: &mut SessionInfo| {
                    if session.name < existing.name {
                        existing.name.clone_from(&session.name);
                    }
                })
                .or_insert(session);
        } else if has_extension(path, "cos") {
            if let Some((id, version)) = logical_photo_path(path) {
                let candidate = (version, entry.into_path());
                let current = sidecars.entry(id).or_insert_with(|| candidate.clone());
                if candidate > *current {
                    *current = candidate;
                }
            }
        }
    }
    if sessions.is_empty() {
        return Err(AppError::new(ErrorCode::NoValidPath));
    }

    let mut photos = BTreeMap::new();
    for (original, (_, sidecar)) in sidecars {
        checkpoint(&progress)?;
        let Some(session) = original
            .ancestors()
            .skip(1)
            .find_map(|folder| sessions.get(folder))
        else {
            continue;
        };
        let id = path_string(&original)?;
        let previous_photo = previous.photos.get(&id);
        let photo = match read_photo(
            &original,
            &sidecar,
            session,
            previous_photo,
            force,
            &mut progress,
        ) {
            Ok(photo) => Some(photo),
            Err(_) => {
                // A locked or malformed sidecar should not erase previously readable keywords.
                progress.failed_files += 1;
                previous_photo.cloned()
            }
        };
        if let Some(photo) = photo {
            if photo.keywords.is_empty() {
                progress.untagged += 1;
            } else {
                photos.insert(id, photo);
            }
        }
        progress.examined += 1;
    }
    checkpoint(&progress)?;
    Ok(ScanReport {
        photos,
        sessions: sessions
            .into_values()
            .map(|s| (s.path.clone(), s))
            .collect(),
        root: path_string(&root)?,
        progress,
    })
}

fn read_photo(
    original: &Path,
    sidecar: &Path,
    session: &SessionInfo,
    cached: Option<&Arc<Photo>>,
    force: bool,
    progress: &mut ScanProgress,
) -> Result<Arc<Photo>, AppError> {
    let metadata = fs::metadata(sidecar)?;
    let modified_ns = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .and_then(|duration| u64::try_from(duration.as_nanos()).ok());
    let fingerprint = modified_ns.map(|modified_ns| FileFingerprint {
        bytes: metadata.len(),
        modified_ns,
    });
    let file_path = path_string(sidecar)?;
    if let Some(photo) = cached.filter(|p| {
        !force
            && fingerprint.is_some()
            && p.fingerprint == fingerprint
            && p.file_path == file_path
            && p.session == *session
    }) {
        progress.reused += 1;
        return Ok(Arc::clone(photo));
    }
    let content = fs::read_to_string(sidecar)?;
    Ok(Arc::new(Photo {
        id: path_string(original)?,
        filename: path_string(Path::new(original.file_name().unwrap_or_default()))?,
        session: session.clone(),
        keywords: parse_keywords(content.trim_start_matches('\u{feff}'))?,
        file_path,
        last_modified: modified_ns.unwrap_or_default() / 1_000_000_000,
        fingerprint,
    }))
}
