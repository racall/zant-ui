#!/usr/bin/env bash
# Invoked only on a checked-out tag. Branch dispatches produce artifacts only.
set -euo pipefail
cd "$(dirname "$0")/../.."
tag=${GITHUB_REF_NAME:?}
sha=${GITHUB_SHA:?}
die() { echo "release: $*" >&2; exit 1; }
[[ $GITHUB_REF_TYPE == tag && $tag =~ ^v[0-9][0-9A-Za-z.+-]*$ ]] || die "expected version tag"
[[ $(git rev-parse HEAD) == "$sha" ]] || die "checkout mismatch"

check_ci() {
  local remote result
  # Peel annotated tags, and re-read the remote immediately before publication.
  remote=$(git ls-remote --exit-code origin "refs/tags/$tag" "refs/tags/$tag^{}" |
    awk 'NR==1 {sha=$1} /\^\{\}$/ {sha=$1} END {print sha}')
  [[ $remote == "$sha" ]] || die "tag no longer points to $sha"
  result=$(gh run list --workflow rust.yml --branch main --commit "$sha" --limit 1 \
    --json headSha,status,conclusion,event \
    --jq '.[0] | select(.event=="push" or .event=="workflow_dispatch") | [.headSha,.status,.conclusion] | join(" ")')
  [[ $result == "$sha completed success" ]] || die "a green rust.yml run on main is required for $sha"
}

check_draft() {
  local draft
  draft=$(gh release view "$tag" --json isDraft,targetCommitish,tagName \
    --jq 'select(.isDraft) | [.tagName,.targetCommitish] | join(" ")')
  [[ $draft == "$tag $sha" ]] || die "refusing to modify a published or mismatched release"
}

case "${1:-}" in
  prepare)
    check_ci
    if ! gh release view "$tag" --json isDraft >/dev/null; then
      gh release create "$tag" --draft --verify-tag --target "$sha" --title "zant $tag" \
        --notes "Install with install.sh (macOS Apple silicon) or install.ps1 (Windows x64). Run \`zant update\` to upgrade."
    fi
    check_draft
    printf '%s\n' "$tag" > version.txt
    gh release upload "$tag" version.txt install.sh install.ps1 --clobber
    ;;
  upload)
    check_draft
    case "${2:-}" in
      macos) file=dist/zant-macos-arm64.tar.gz ;;
      windows) file=dist/zant-windows-x64.zip ;;
      *) die "select one platform" ;;
    esac
    gh release upload "$tag" "$file" "$file.sha256" --clobber
    ;;
  publish)
    check_draft
    assets=$(mktemp -d)
    trap 'rm -rf "$assets"' EXIT
    gh release download "$tag" --dir "$assets"
    python3 scripts/release/manifest.py "$assets" "$tag" "$sha"
    check_ci
    check_draft
    gh release edit "$tag" --draft=false
    ;;
  *) die "usage: draft.sh prepare | upload macos|windows | publish" ;;
esac
