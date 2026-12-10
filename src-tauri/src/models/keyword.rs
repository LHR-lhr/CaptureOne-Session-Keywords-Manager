use super::{KeywordEntry, SessionInfo, Snapshot};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize)]
pub struct KeywordInfo {
    pub id: String,
    pub display_name: String,
    pub photo_count: usize,
}

#[derive(Serialize)]
pub struct SessionKeywords {
    #[serde(flatten)]
    pub session: SessionInfo,
    pub tagged_photo_count: usize,
    pub keywords: Vec<KeywordInfo>,
}

#[derive(Serialize)]
pub struct KeywordReport {
    pub sessions: Vec<SessionKeywords>,
    pub keywords: Vec<KeywordInfo>,
}

type Counts = BTreeMap<String, KeywordInfo>;

#[derive(Default)]
struct SessionCounts {
    tagged_photos: usize,
    keywords: Counts,
}

impl KeywordReport {
    pub fn from_snapshot(snapshot: &Snapshot) -> Self {
        let mut global = Counts::new();
        let mut by_session = BTreeMap::<&str, SessionCounts>::new();
        for photo in snapshot.photos.values() {
            if photo.keywords.is_empty() {
                continue;
            }
            let session = by_session.entry(&photo.session.path).or_default();
            session.tagged_photos += 1;
            // The parser already normalizes case and removes duplicates within each photo.
            // Use only the sidecar keywords, even when an older snapshot contains local edits.
            for keyword in &photo.keywords {
                count_photo(&mut global, keyword);
                count_photo(&mut session.keywords, keyword);
            }
        }
        // Include discovered sessions with no tagged photos, so zero is an explicit result.
        let mut sessions: Vec<_> = snapshot
            .sessions
            .values()
            .map(|session| {
                let counts = by_session.remove(session.path.as_str()).unwrap_or_default();
                SessionKeywords {
                    session: session.clone(),
                    tagged_photo_count: counts.tagged_photos,
                    keywords: by_usage(counts.keywords),
                }
            })
            .collect();
        sessions.sort_by(|a, b| {
            (&a.session.name, &a.session.path).cmp(&(&b.session.name, &b.session.path))
        });
        Self {
            sessions,
            keywords: by_usage(global),
        }
    }
}

fn count_photo(counts: &mut Counts, keyword: &KeywordEntry) {
    counts
        .entry(keyword.keyword_id.clone())
        .or_insert_with(|| KeywordInfo {
            id: keyword.keyword_id.clone(),
            display_name: keyword.display_name.clone(),
            photo_count: 0,
        })
        .photo_count += 1;
}

fn by_usage(counts: Counts) -> Vec<KeywordInfo> {
    let mut terms: Vec<_> = counts.into_values().collect();
    // The stable sort preserves keyword ID order for equal counts.
    terms.sort_by_key(|term| std::cmp::Reverse(term.photo_count));
    terms
}
