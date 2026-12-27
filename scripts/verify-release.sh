#!/usr/bin/env bash
# Usage: scripts/verify-release.sh <downloaded-draft-directory> <version-tag>
set -euo pipefail
cd "$(dirname "$0")/.."
clean() {
  local changes
  changes=$(git status --porcelain --untracked-files=normal)
  if [[ -n $changes ]]; then
    echo "release requires a clean checkout" >&2
    echo "$changes" >&2
    exit 1
  fi
}
clean
assets=${1:?provide the draft asset directory}
tag=${2:?provide the release tag}
sha=$(git rev-parse HEAD)
[[ $(git rev-parse "refs/tags/$tag^{commit}") == "$sha" ]] || exit 1
git ls-files --error-unmatch Cargo.lock >/dev/null
./scripts/cargo.sh metadata --locked --format-version 1 > /dev/null
./scripts/check-file-size.sh
./scripts/check-arch.sh
python3 -B scripts/release/test_manifest.py
./scripts/cargo.sh fmt --all -- --check
./scripts/cargo.sh clippy --locked --workspace --all-targets -- -D warnings
./scripts/cargo.sh test --locked --workspace
./scripts/tsx/build-template-check.sh --compile-only
python3 scripts/release/manifest.py "$assets" "$tag" "$sha"
clean
