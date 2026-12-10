use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SessionInfo {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeywordEntry {
    pub keyword_id: String,
    pub display_name: String,
    pub original_order: usize,
    pub display_order: usize,
}

pub fn keyword_entries(mut names: Vec<(String, usize)>) -> Vec<KeywordEntry> {
    names.sort_by_key(|(_, order)| *order);
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    for (name, original_order) in names {
        let display_name = name.trim();
        let keyword_id = display_name.to_lowercase();
        if !keyword_id.is_empty() && seen.insert(keyword_id.clone()) {
            entries.push(KeywordEntry {
                keyword_id,
                display_name: display_name.to_owned(),
                original_order,
                display_order: entries.len(),
            });
        }
    }
    entries
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Photo {
    /// Logical original path, independent of the Capture One Settings version.
    pub id: String,
    pub filename: String,
    pub session: SessionInfo,
    pub keywords: Vec<KeywordEntry>,
    pub file_path: String,
    pub last_modified: u64,
    pub fingerprint: Option<FileFingerprint>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileFingerprint {
    pub bytes: u64,
    pub modified_ns: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppConfig {
    pub last_scan_path: Option<String>,
    pub recent_paths: Vec<String>,
    #[serde(default)]
    pub ui_preferences: serde_json::Value,
}

/// Source records support incremental rescans; the keyword report is derived from them.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Snapshot {
    pub photos: Arc<BTreeMap<String, Arc<Photo>>>,
    pub sessions: BTreeMap<String, SessionInfo>,
    // Preserve old user data when rotating snapshots. It is never used in statistics.
    #[serde(default, rename = "edits")]
    pub legacy_edits: BTreeMap<String, Vec<KeywordEntry>>,
    pub config: AppConfig,
}
