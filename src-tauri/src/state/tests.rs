use super::*;
use crate::models::KeywordInfo;
use std::{
    collections::BTreeMap,
    fs,
    sync::atomic::{AtomicUsize, Ordering},
    time::SystemTime,
};

struct Fixture {
    root: PathBuf,
    sources: PathBuf,
    data: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        // Reserve each fixture atomically, including when parallel tests start on the same clock tick.
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("photo-manager-test-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("cannot create fixture: {error}"),
            }
        };
        let sources = root.join("sessions");
        fs::create_dir_all(&sources).unwrap();
        Self {
            data: root.join(".photo-manager"),
            root,
            sources,
        }
    }
    fn settings(&self, name: &str, subfolder: &str, version: usize) -> PathBuf {
        let session = self.sources.join(name);
        let dir = session
            .join(subfolder)
            .join("CaptureOne")
            .join(format!("Settings{version}"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(session.join("Shared.cosessiondb"), b"synthetic").unwrap();
        dir
    }
    fn sidecar(dir: &Path, name: &str, value: &str) -> PathBuf {
        let path = dir.join(format!("{name}.cos"));
        fs::write(
            &path,
            format!(r#"<Root><AL><E K="Content_Keywords" V="{value}"/></AL></Root>"#),
        )
        .unwrap();
        path
    }
    fn app(&self) -> AppState {
        AppState::open(self.data.clone()).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

fn counts(keywords: &[KeywordInfo]) -> Vec<(&str, usize)> {
    keywords
        .iter()
        .map(|k| (k.display_name.as_str(), k.photo_count))
        .collect()
}

fn uses(app: &AppState, id: &str) -> usize {
    app.library()
        .report
        .keywords
        .iter()
        .find(|k| k.id == id)
        .map_or(0, |k| k.photo_count)
}

#[test]
fn distinct_keywords_per_session_and_across_the_library() {
    let f = Fixture::new();
    let first = f.settings("A", "Capture", 10);
    let second = f.settings("B", "Selects", 10);
    let empty = f.settings("C", "Capture", 10);
    for i in 0..101 {
        Fixture::sidecar(
            &first,
            &format!("{i:03}.raw"),
            "Shared||2,A &amp; B||1,SHARED||3",
        );
    }
    Fixture::sidecar(&second, "100.raw", "Shared||0");
    Fixture::sidecar(&empty, "untagged.raw", "");
    let app = f.app();
    let scan = app.scan(&f.sources, false).unwrap();
    assert_eq!(
        (scan.total_photos, scan.total_sessions, scan.total_keywords),
        (102, 3, 2)
    );
    let library = app.library();
    let report = &library.report;
    assert_eq!(
        counts(&report.keywords),
        vec![("Shared", 102), ("A & B", 101)]
    );
    assert_eq!(
        report
            .sessions
            .iter()
            .map(|s| (s.keywords.len(), s.tagged_photo_count))
            .collect::<Vec<_>>(),
        [(2, 101), (1, 1), (0, 0)]
    );
    assert_eq!(counts(&report.sessions[1].keywords), vec![("Shared", 1)]);
    assert_ne!(
        report.sessions[0].session.path,
        report.sessions[1].session.path
    );
    assert_eq!(
        report.sessions[0].session.name,
        report.sessions[1].session.name
    );
    assert_eq!(app.scan(&f.sources, false).unwrap().progress.reused, 102);
}

#[test]
fn newer_settings_per_photo_and_source_deletions() {
    let f = Fixture::new();
    let old = f.settings("A", "Capture", 9);
    let new = f.settings("A", "Capture", 10);
    Fixture::sidecar(&old, "same.raw", "Old");
    Fixture::sidecar(&old, "only-old.raw", "");
    let recent = Fixture::sidecar(&new, "same.raw", "New");
    let app = f.app();
    let scan = app.scan(&f.sources, false).unwrap();
    assert_eq!((scan.total_photos, scan.progress.untagged), (1, 1));
    assert_eq!(uses(&app, "new"), 1);
    fs::remove_file(recent).unwrap();
    app.scan(&f.sources, false).unwrap();
    assert_eq!(uses(&app, "old"), 1);
    assert_eq!(uses(&app, "new"), 0);
    Fixture::sidecar(&old, "same.raw", "");
    let scan = app.scan(&f.sources, true).unwrap();
    assert_eq!(
        (
            scan.total_photos,
            scan.total_keywords,
            scan.progress.untagged
        ),
        (0, 0, 2)
    );
    assert!(app.library().snapshot.photos.is_empty());
    assert_eq!(app.library().report.sessions.len(), 1);
}

fn inventory(root: &Path) -> BTreeMap<PathBuf, (SystemTime, Vec<u8>)> {
    walkdir::WalkDir::new(root)
        .into_iter()
        .map(|e| {
            let entry = e.unwrap();
            // Windows directory listings can cache older timestamps. Stat each path for the snapshot.
            let metadata = fs::symlink_metadata(entry.path()).unwrap();
            let bytes = if metadata.is_file() {
                fs::read(entry.path()).unwrap()
            } else {
                Vec::new()
            };
            (
                entry.path().strip_prefix(root).unwrap().to_owned(),
                (metadata.modified().unwrap(), bytes),
            )
        })
        .collect()
}

#[test]
fn scan_restart_and_clear_leave_source_untouched() {
    let f = Fixture::new();
    let dir = f.settings("A", "Capture", 10);
    Fixture::sidecar(&dir, "one.raw", "From Source");
    fs::write(
        dir.parent().unwrap().parent().unwrap().join("one.raw"),
        b"original bytes",
    )
    .unwrap();
    // Remove write access on both files and directories, including the session root.
    let mut permissions = Vec::new();
    for item in walkdir::WalkDir::new(&f.sources).contents_first(true) {
        let entry = item.unwrap();
        let original = entry.metadata().unwrap().permissions();
        let mut readonly = original.clone();
        readonly.set_readonly(true);
        permissions.push((entry.path().to_owned(), original));
        fs::set_permissions(entry.path(), readonly).unwrap();
    }
    struct RestorePermissions(Vec<(PathBuf, fs::Permissions)>);
    impl Drop for RestorePermissions {
        fn drop(&mut self) {
            for (path, perm) in self.0.iter().rev() {
                fs::set_permissions(path, perm.clone()).unwrap();
            }
        }
    }
    let _restore = RestorePermissions(permissions);
    verify_read_only_workflow(&f, &f.sources);
}

fn verify_read_only_workflow(fixture: &Fixture, source: &Path) {
    let before = inventory(source);
    let app = fixture.app();
    app.scan(source, false).unwrap();
    assert_eq!(uses(&app, "from source"), 1);
    app.scan(source, true).unwrap();
    drop(app);
    let app = fixture.app();
    assert_eq!(uses(&app, "from source"), 1);
    app.clear().unwrap();
    drop(app);
    let clean = fixture.app();
    assert!(clean.library().snapshot.config.recent_paths.is_empty());
    assert!(clean.library().report.sessions.is_empty());
    assert_eq!(before, inventory(source));
}

#[test]
fn failures_preserve_the_last_commit_and_allow_retry() {
    let f = Fixture::new();
    let dir = f.settings("A", "Capture", 10);
    let sidecar = Fixture::sidecar(&dir, "one", "Saved");
    let app = f.app();
    app.scan(&f.sources, true).unwrap();
    assert!(app.scan(&f.sources.join("missing"), true).is_err());
    assert!(app.activity().status == ScanStatus::Failed);
    assert_eq!(app.library().snapshot.photos.len(), 1);
    fs::write(sidecar, "<Root><AL>").unwrap();
    assert_eq!(app.scan(&f.sources, true).unwrap().progress.failed_files, 1);
    assert_eq!(uses(&app, "saved"), 1);
    Fixture::sidecar(&dir, "one", "Changed");
    let blocked = f.data.join("library.pending.json");
    fs::create_dir(&blocked).unwrap();
    assert!(app.scan(&f.sources, true).is_err());
    assert_eq!(uses(&app, "saved"), 1);
    fs::remove_dir(blocked).unwrap();
    app.scan(&f.sources, true).unwrap();
    assert_eq!(uses(&app, "changed"), 1);
}

#[test]
fn recovery_keeps_good_generation_and_rejects_two_broken_files() {
    let f = Fixture::new();
    Fixture::sidecar(&f.settings("A", "Capture", 10), "one", "Original");
    let app = f.app();
    app.scan(&f.sources, false).unwrap();
    Fixture::sidecar(&f.settings("A", "Capture", 10), "one", "New");
    app.scan(&f.sources, true).unwrap();
    drop(app);
    fs::write(f.data.join("library.json"), "{broken").unwrap();
    let restored = f.app();
    assert!(restored.library().recovered);
    assert_eq!(uses(&restored, "original"), 1);
    restored.scan(&f.sources, true).unwrap();
    drop(restored);
    assert_eq!(uses(&f.app(), "new"), 1);

    for name in ["library.json", "library.previous.json"] {
        fs::write(f.data.join(name), "{broken").unwrap();
    }
    assert!(AppState::open(f.data.clone()).is_err());
}

#[test]
fn legacy_photo_json_supplies_source_keywords() {
    let f = Fixture::new();
    let sidecar = Fixture::sidecar(&f.settings("A", "Capture", 10), "one", "Source");
    let path = dunce::canonicalize(&sidecar).unwrap();
    let session = dunce::canonicalize(f.sources.join("A")).unwrap();
    let legacy = serde_json::json!({"one":{"filename":"one","file_path":path,"session":{"name":"Shared","path":session},
        "keywords":[{"keyword_id":"Source","original_order":0}],"last_modified":1}});
    fs::create_dir(&f.data).unwrap();
    fs::write(f.data.join("photos.json"), legacy.to_string()).unwrap();
    let app = f.app();
    assert_eq!(uses(&app, "source"), 1);
    app.scan(&f.sources, false).unwrap();
    assert_eq!(uses(&app, "source"), 1);

    app.clear().unwrap();
    assert!(!f.data.join("photos.json").exists());
}

#[test]
fn exclusive_writers_and_cancellation_keep_existing_data() {
    let f = Fixture::new();
    Fixture::sidecar(&f.settings("A", "Capture", 10), "one", "Source");
    let app = f.app();
    assert!(AppState::open(f.data.clone()).is_err());
    app.scan(&f.sources, false).unwrap();
    let writer = app.begin_write().unwrap();
    assert!(app.scan(&f.sources, true).is_err());
    assert!(app.clear().is_err());
    drop(writer);
    app.activity.lock().status = ScanStatus::Scanning;
    app.cancel();
    assert_eq!(
        app.scan_and_commit(&f.sources, true).unwrap_err().code,
        ErrorCode::ScanCancelled
    );
    assert_eq!(app.library().snapshot.photos.len(), 1);
    assert!(app.scan(&f.sources, false).is_ok());
}

#[test]
fn session_directory_cannot_become_private_storage() {
    let f = Fixture::new();
    let settings = f.settings("A", "Capture", 10);
    let before = inventory(&f.sources);
    assert!(AppState::open(settings.join(".photo-manager")).is_err());
    assert_eq!(before, inventory(&f.sources));
}

#[cfg(unix)]
#[test]
fn redirected_storage_cannot_write_or_clear_session_files() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new();
    let settings = fixture.settings("A", "Capture", 10);
    Fixture::sidecar(&settings, "one", "Source");
    let app = fixture.app();
    app.scan(&fixture.sources, false).unwrap();
    let original = inventory(&fixture.sources);
    fs::rename(&fixture.data, fixture.root.join("old-storage")).unwrap();
    symlink(&settings, &fixture.data).unwrap();
    assert!(app.clear().is_err());
    assert!(app.scan(&fixture.sources, true).is_err());
    assert!(AppState::open(fixture.data.clone()).is_err());
    assert_eq!(original, inventory(&fixture.sources));
}

#[test]
fn desktop_ipc_returns_session_statistics_without_photo_rows() {
    use serde_json::{json, Value};
    use tauri::{ipc::CallbackFn, test, webview::InvokeRequest, WebviewWindowBuilder};

    let fixture = Fixture::new();
    let dir = fixture.settings("A", "Capture", 10);
    Fixture::sidecar(&dir, "one.raw", "First");
    Fixture::sidecar(&dir, "two.raw", "Second");

    let context = Arc::new(crate::commands::AppContext::with_library(fixture.app()));
    let app = crate::register_commands(test::mock_builder())
        .manage(context.clone())
        .build(test::mock_context(test::noop_assets()))
        .unwrap();
    let view = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let invoke = |cmd: &str, args: Value| -> Value {
        let response = test::get_ipc_response(
            &view,
            InvokeRequest {
                cmd: cmd.to_owned(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: "http://tauri.localhost".parse().unwrap(),
                body: args.into(),
                headers: Default::default(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .unwrap();
        response.deserialize().unwrap()
    };
    assert!(invoke("initialize", json!({}))["last_path"].is_null());
    assert_eq!(
        invoke(
            "scan_path",
            json!({"path": fixture.sources, "forceRefresh": false})
        )["total_photos"],
        2
    );
    let report = invoke("get_keyword_report", json!({}));
    assert!(report.get("photos").is_none());
    let session = &report["sessions"][0];
    assert_eq!(session["keywords"].as_array().unwrap().len(), 2);
    assert_eq!(
        session["keywords"][0],
        json!({"id":"first","display_name":"First","photo_count":1})
    );
    assert_eq!(
        invoke(
            "get_session_keywords",
            json!({"sessionName":session["path"]})
        ),
        json!([["First", 1], ["Second", 1]])
    );

    invoke("clear_all_data", json!({}));
    assert_eq!(
        invoke("get_keywords", json!({"sortByUsage":true})),
        json!([])
    );
    // The mock webview retains managed state. Release the lock before Windows removes the fixture.
    context.close_library();
    assert!(AppState::open(fixture.data.clone()).is_ok());
}

#[test]
#[ignore = "synthetic local-disk benchmark"]
fn measure_ten_thousand_sidecars() {
    use std::time::Instant;

    let fixture = Fixture::new();
    let folders: Vec<_> = (0..4)
        .map(|i| fixture.settings(&i.to_string(), "Capture", 10))
        .collect();
    for i in 0..10_000 {
        Fixture::sidecar(
            &folders[i % 4],
            &format!("image-{i:05}"),
            &format!("Common||0,Group{}||1,Tag{}||2", i % 20, i % 100),
        );
    }

    let app = fixture.app();
    let start = Instant::now();
    let first = app.scan(&fixture.sources, false).unwrap();
    let scan = start.elapsed();
    let start = Instant::now();
    let repeated = app.scan(&fixture.sources, false).unwrap();
    let rescan = start.elapsed();
    assert_eq!(first.total_photos, 10_000);
    assert_eq!(repeated.progress.reused, 10_000);
    let snapshot_bytes = fs::metadata(fixture.data.join("library.json"))
        .unwrap()
        .len();

    let report = &app.library().report;
    assert_eq!(report.sessions.len(), 4);
    assert_eq!(report.keywords.len(), 121);
    println!(
        "10k sidecars; scan+commit {scan:?}; rescan+commit {rescan:?}; snapshot {snapshot_bytes} B"
    );
}

#[test]
fn old_snapshot_counts_only_source_keywords_before_and_after_rescan() {
    let f = Fixture::new();
    Fixture::sidecar(&f.settings("A", "Capture", 10), "tagged", "Original");
    let app = f.app();
    app.scan(&f.sources, false).unwrap();
    drop(app);

    let path = f.data.join("library.json");
    let mut old: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let photos = old["library"]["photos"].as_object_mut().unwrap();
    let (id, mut untagged) = photos
        .iter()
        .next()
        .map(|(id, p)| (id.clone(), p.clone()))
        .unwrap();
    untagged["id"] = "untagged".into();
    untagged["keywords"] = serde_json::json!([]);
    photos.insert("untagged".into(), untagged);
    let edits = serde_json::json!({id: [], "untagged":[{"keyword_id":"local","display_name":"Local","original_order":0,"display_order":0}]});
    old["library"]["edits"] = edits.clone();
    fs::write(&path, old.to_string()).unwrap();

    let reopened = f.app();
    assert_eq!(reopened.library().snapshot.photos.len(), 1);
    assert_eq!(
        counts(&reopened.library().report.keywords),
        vec![("Original", 1)]
    );
    reopened.scan(&f.sources, false).unwrap();
    let stored: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(stored["library"]["edits"], edits);
    assert_eq!(stored["library"]["photos"].as_object().unwrap().len(), 1);
}

#[test]
fn interrupted_clear_is_completed_on_restart() {
    let fixture = Fixture::new();
    Fixture::sidecar(&fixture.settings("A", "Capture", 10), "one", "Private");
    let app = fixture.app();
    app.scan(&fixture.sources, false).unwrap();
    app.storage.request_clear().unwrap();
    drop(app);
    let restarted = fixture.app();
    assert!(restarted.library().snapshot.config.recent_paths.is_empty());
    assert_eq!(restarted.library().report.keywords.len(), 0);
    assert!(!fixture.data.join("library.json").exists());
}

#[test]
fn unsupported_newer_format_is_never_rolled_back_over() {
    let fixture = Fixture::new();
    Fixture::sidecar(&fixture.settings("A", "Capture", 10), "one", "Private");
    let app = fixture.app();
    app.scan(&fixture.sources, false).unwrap();
    app.scan(&fixture.sources, false).unwrap();
    drop(app);
    let current = fixture.data.join("library.json");
    let future = r#"{"version":2,"some_future_structure":[]}"#;
    fs::write(&current, future).unwrap();
    assert!(
        matches!(AppState::open(fixture.data.clone()), Err(error) if error.code == ErrorCode::InvalidFormat)
    );
    assert_eq!(fs::read_to_string(current).unwrap(), future);
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "mounts a temporary read-only synthetic disk image on macOS"]
fn session_on_read_only_macos_volume() {
    use std::process::Command;

    let fixture = Fixture::new();
    let folder = fixture.settings("A", "Capture", 10);
    Fixture::sidecar(&folder, "one.raw", "From Source");
    fs::write(
        fixture.sources.join("A/Capture/one.raw"),
        b"synthetic original",
    )
    .unwrap();
    let image = fixture.root.join("fixture.dmg");
    let mount = fixture.root.join("readonly-volume");
    fs::create_dir(&mount).unwrap();
    let created = Command::new("/usr/bin/hdiutil")
        .args([
            "create",
            "-quiet",
            "-fs",
            "HFS+",
            "-format",
            "UDRO",
            "-srcfolder",
        ])
        .arg(&fixture.sources)
        .arg(&image)
        .status()
        .unwrap();
    assert!(created.success(), "failed to create synthetic disk image");
    let attached = Command::new("/usr/bin/hdiutil")
        .args([
            "attach",
            "-quiet",
            "-readonly",
            "-nobrowse",
            "-noautoopen",
            "-mountpoint",
        ])
        .arg(&mount)
        .arg(&image)
        .status()
        .unwrap();
    assert!(attached.success(), "failed to attach synthetic disk image");
    struct MountedImage(PathBuf);
    impl Drop for MountedImage {
        fn drop(&mut self) {
            let status = Command::new("/usr/bin/hdiutil")
                .args(["detach", "-quiet"])
                .arg(&self.0)
                .status()
                .unwrap();
            assert!(status.success(), "failed to detach temporary test volume");
        }
    }
    let _mounted = MountedImage(mount.clone());
    verify_read_only_workflow(&fixture, &mount);
}
