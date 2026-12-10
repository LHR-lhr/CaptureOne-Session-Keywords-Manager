"""Stamp the disposable build checkout without changing dependency resolutions."""

import json
from pathlib import Path
import plistlib
import re
import sys

from version import VERSION

version = sys.argv[1]
if not VERSION.fullmatch(version):
    raise SystemExit(f"Invalid release version: {version}")

tauri = Path("src-tauri")
for path in (Path("package.json"), tauri / "tauri.conf.json"):
    config = json.loads(path.read_text(encoding="utf-8"))
    config["version"] = version
    path.write_text(json.dumps(config, indent=2) + "\n", encoding="utf-8")

for name, section in (("Cargo.toml", "[package]"), ("Cargo.lock", "[[package]]")):
    path = tauri / name
    source = path.read_text(encoding="utf-8")
    package = re.escape(section + '\nname = "capture-one-keywords-manager"\nversion = "')
    updated, count = re.subn(f'({package})[^"]+"', rf'\g<1>{version}"', source)
    if count != 1:
        raise SystemExit(f"Expected one application package in {path}, found {count}")
    path.write_text(updated, encoding="utf-8")

# Apple bundle version fields use the numeric part of the release version.
if sys.platform == "darwin":
    path = tauri / "Info.plist"
    plist = plistlib.loads(path.read_bytes()) if path.exists() else {}
    numeric = version.split("-")[0]
    plist.update(CFBundleShortVersionString=numeric, CFBundleVersion=numeric)
    path.write_bytes(plistlib.dumps(plist))
