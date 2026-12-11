"""Calculate one release version per main push, including concurrent builds."""

import os
from pathlib import Path
import re
import subprocess
import sys
import time

WORKFLOW = ".github/workflows/release.yml"
ZERO_SHA = "0" * 40
VERSION = re.compile(r"(?:0\.\d+\.\d+-beta|[1-9]\d*\.\d+\.\d+)")
RUN_TITLE = re.compile(r"Desktop release after ([0-9a-f]{40})")


def output(*args):
    return subprocess.check_output(args, text=True, encoding="utf-8").strip()


def next_version(previous, messages):
    major, minor, patch = map(int, previous.split("-")[0].split("."))
    subjects = [message.partition("\n")[0] for message in messages]
    breaking = any(re.match(r"^[\w-]+(?:\([^()]+\))?!:", s) for s in subjects) or any(
        re.search(r"^BREAKING[ -]CHANGE:", m, re.MULTILINE) for m in messages
    )
    if major == 0 and "release: 1.0.0" in subjects:
        return "1.0.0"
    if major and breaking:
        return f"{major + 1}.0.0"
    if breaking or any(re.match(r"^feat(?:\([^()]+\))?:", s) for s in subjects):
        minor, patch = minor + 1, 0
    else:
        patch += 1
    return f"{major}.{minor}.{patch}" + ("-beta" if major == 0 else "")


def previous_boundary(head):
    # When a previous build is in flight or failed, its push boundaries still
    # exist in Actions. Replay those pushes so run completion order is irrelevant.
    endpoint = f"repos/{os.environ['GITHUB_REPOSITORY']}/actions/workflows/release.yml/runs"
    for attempt in range(4):
        titles = output(
            "gh", "api", f"{endpoint}?event=push&branch=main&head_sha={head}",
            "--jq", ".workflow_runs[].display_title",
        )
        for title in titles.splitlines():
            match = RUN_TITLE.fullmatch(title)
            if match:
                return match[1]
        if attempt < 3:
            time.sleep(5)
    # Actions may have been disabled or skipped for this commit. Include
    # such changes in the next push and resume from the closest known push.
    return None


def release_version(before, head, lookup=previous_boundary):
    tags = {}
    tag_list = output("git", "tag", "--list", "v*", "--format",
                      "%(refname:strip=2) %(objectname) %(*objectname)")
    for line in tag_list.splitlines():
        tag, *objects = line.split()
        if VERSION.fullmatch(tag[1:]):
            sha = objects[-1]
            if sha in tags:
                raise ValueError(f"Multiple release tags point to {sha}")
            tags[sha] = tag[1:]

    # Release runs are queued. A failed bootstrap did not create a tag.
    if not tags:
        return "0.1.0-beta"

    ranges = []
    while True:
        if head in tags:
            version = tags[head]
            break
        if before in tags:
            ranges.append((before, head))
            version = tags[before]
            break
        if before == ZERO_SHA or not output("git", "ls-tree", before, "--", WORKFLOW):
            version = "0.1.0-beta"
            break
        subprocess.run(["git", "merge-base", "--is-ancestor", before, head], check=True)
        if before == head:
            raise ValueError("Empty push range")
        parent = lookup(before)
        if parent is None:
            parents = output("git", "show", "-s", "--format=%P", before).split()
            before = parents[0] if parents else ZERO_SHA
        else:
            ranges.append((before, head))
            head, before = before, parent

    for start, end in reversed(ranges):
        log = output("git", "log", "-z", "--format=%B", f"{start}..{end}")
        version = next_version(version, log.rstrip("\0").split("\0"))
    return version


if __name__ == "__main__":
    version = release_version(sys.argv[1], sys.argv[2])
    print(f"Release version: {version}")
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as dest:
        print(f"version={version}", file=dest)
