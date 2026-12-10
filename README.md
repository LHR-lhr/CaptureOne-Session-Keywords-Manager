# Capture One Session Keywords Manager

**English** · [简体中文](./README.zh-CN.md)

Browse keywords across Capture One sessions on your desktop. Select a session to see which keywords it uses, or search for a keyword to find every session that contains it. The app treats all Capture One files as **read-only**, including session databases, original photos, and sidecars.

## Browse your sessions

1. Choose **Select Photo Directory** and select a session folder or a parent folder containing several sessions.
2. In **By Session**, follow the folder tree and select a session. The right pane shows its distinct keywords, the number of photos with keywords, and the count and share of tagged photos for each keyword.
3. In **By Keyword**, search the keyword list and select a term. The right pane lists each matching session, its full path, and how many photos in that session use the term. Select a session to open it in the tree, or select a keyword in the session table to jump back to that term.
4. Choose **Rescan** after changing keywords in Capture One.

The blue interface follows the system appearance by default. Use the theme selector in the toolbar to choose **System**, **Light**, or **Dark**. The app remembers your choice on this device.

## How keywords are counted

- Keyword matching ignores case and trims leading and trailing whitespace. Repeated uses of a keyword on one photo count once.
- Only photos with keywords enter the index. A session with no tagged photos still appears in the tree with a count of zero. Sessions with the same name are distinguished by their folder paths.
- **Share of tagged photos** uses the session’s tagged photos as the denominator. If 6 of 10 tagged photos contain a keyword, its share is 60%. A photo can contribute to several keywords.

## Scanning and local data

The scanner identifies sessions by their `.cosessiondb` files and reads keywords from `.cos` sidecars under `CaptureOne/Settings*`. When multiple settings versions contain a sidecar for the same photo, the scanner uses the highest numeric version available for that photo.

Rescanning reuses indexed records when the session, sidecar path, file size, and modification time match. If a sidecar fails to read or parse, the scan summary reports the failure and the index keeps the photo’s previously known keywords, if available. Cancelling a scan or encountering a directory traversal error preserves the last committed index.

The app stores its keyword index, recent scan paths, and recovery snapshots in `.photo-manager/` under your home directory. Each successful scan saves a complete snapshot and retains the previous generation for recovery. Older JSON libraries are converted on first read. If an older library lost records for identically named photos, rescan the source folders to rebuild those records. Statistics always use source keywords, even when a snapshot contains historical local edits.

To remove the index, recent paths, snapshots, and historical edits from this device, select **Clear local data** and confirm. This action only removes the app’s own library data.

## Downloads and releases

Download the Windows x64 `.exe` installer or the universal macOS `.dmg` for Apple Silicon and Intel from [GitHub Releases](https://github.com/LHR-lhr/CaptureOne-Session-Keywords-Manager/releases). Windows installers are unsigned and macOS apps use an ad-hoc signature. The operating system may prompt on first launch.

Each push to `main` produces one release, starting at **`v0.1.0-beta`**. The highest applicable change across all commits in the push determines the bump.

| Commit message | Version change |
| --- | --- |
| `fix:`, `docs:`, `ci:`, or other routine changes | Patch, e.g. `v0.1.0-beta` → `v0.1.1-beta` |
| `feat:` or `feat(scope):` | Minor, e.g. `v0.1.1-beta` → `v0.2.0-beta` |
| A type with `!` or a body line starting with `BREAKING CHANGE:` | Minor during `0.x`, major after the first stable release |
| A maintainer uses the exact commit subject `release: 1.0.0` | Promote the beta to `v1.0.0` |

Every `0.x` version carries the `-beta` suffix and is marked as a GitHub prerelease. Actions stamps the frontend, Rust and Tauri versions in the build checkout. Once tests and packaging succeed on both platforms, the publish job tags the pushed commit, uploads both installers, and publishes the release. Rerunning a failed workflow uses the same version.

## Development

The app uses Rust and Tauri 2 with a React and TypeScript frontend. For the commands below, use Node.js 22.12 or later, pnpm, Rust with Cargo, and the native build prerequisites for Tauri 2 on your platform. Run commands from the repository root.

```sh
pnpm install --frozen-lockfile
pnpm tauri dev
```

`pnpm build` type-checks and bundles the frontend. `pnpm tauri build` builds the desktop app for the current platform.

## Verification

```sh
node --experimental-strip-types --test tests/library-index.test.mjs
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

The frontend tests cover the folder hierarchy and keyword-to-session lookup. The Rust regression tests and benchmark use synthetic sessions in temporary directories. Scanning and XML parsing live in [services](./src-tauri/src/services/), snapshot persistence in [storage](./src-tauri/src/storage/), and serialized updates and read-only queries in [state](./src-tauri/src/state/).

The following benchmark measures the initial scan and rescan of 10,000 synthetic sidecars.

```sh
cargo test --release --locked --manifest-path src-tauri/Cargo.toml --lib measure_ten_thousand_sidecars -- --ignored --nocapture
```

On macOS, this additional test mounts a synthetic disk image read-only, verifies scanning, keyword statistics, restart, and local cleanup, then unmounts the image.

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib session_on_read_only_macos_volume -- --ignored
```
