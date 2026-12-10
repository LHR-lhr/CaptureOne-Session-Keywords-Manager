#!/usr/bin/env bash
set -euo pipefail

tag="v${VERSION}"
assets=("installers/CaptureOne-Keywords-${tag}-windows-x64.exe"
        "installers/CaptureOne-Keywords-${tag}-macos-universal.dmg")
for file in "${assets[@]}"; do
  if [[ ! -s "$file" ]]; then
    echo "Missing or empty installer: $file" >&2
    exit 1
  fi
done

# Keep a published tag on its original commit, including on a workflow rerun.
if git show-ref --verify --quiet "refs/tags/$tag"; then
  [[ "$(git rev-parse "refs/tags/${tag}^{commit}")" == "$GITHUB_SHA" ]]
else
  git push origin "$GITHUB_SHA:refs/tags/$tag"
fi

if draft=$(gh release view "$tag" --json isDraft --jq '.isDraft'); then
  if [[ "$draft" == false ]]; then
    echo "$tag is already published."
    exit 0
  fi
else
  range=$GITHUB_SHA
  if [[ "$BEFORE" != 0000000000000000000000000000000000000000 ]]; then
    range="$BEFORE..$GITHUB_SHA"
  fi
  git log --reverse --format='- %s (%h)%n%w(0,2,2)%b%w(0,0,0)' "$range" > "$RUNNER_TEMP/release-notes.md"
  flags=()
  if [[ "$VERSION" == *-beta ]]; then
    flags+=(--prerelease)
  fi
  gh release create "$tag" --draft --verify-tag --target "$GITHUB_SHA" \
    --title "$tag" --notes-file "$RUNNER_TEMP/release-notes.md" "${flags[@]}"
fi

# A failed upload leaves a draft. A retry can replace its partial assets.
gh release upload "$tag" "${assets[@]}" --clobber
gh release edit "$tag" --draft=false
