#!/usr/bin/env bash

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RELEASE_BRANCH="${CUTAWAY_RELEASE_BRANCH:-main}"
DRY_RUN=0
MODE="publish"
TARGET_VERSION=""

usage() {
  cat <<'EOF'
Usage:
  ./scripts/release.sh release <version>
  ./scripts/release.sh prepare <version>
  ./scripts/release.sh publish [--dry-run]
  ./scripts/release.sh [--dry-run]

Options:
  --dry-run    Run pre-release checks without publishing or creating tags.
  --help       Show this help.
EOF
}

log() {
  printf '==> %s\n' "$*"
}

fail() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

require_tool() {
  local tool="$1"
  command -v "$tool" >/dev/null 2>&1 || fail "required tool not found: $tool"
}

manifest_value() {
  local manifest_path="$1"
  local key="$2"

  sed -nE "s/^${key}[[:space:]]*=[[:space:]]*\"([^\"]+)\"$/\\1/p" "$manifest_path" | head -n1
}

workspace_manifest_path() {
  printf '%s/Cargo.toml\n' "$ROOT_DIR"
}

crate_manifest_path() {
  printf '%s/crates/cutaway/Cargo.toml\n' "$ROOT_DIR"
}

release_version() {
  manifest_value "$(workspace_manifest_path)" "version"
}

validate_version() {
  local version="$1"
  [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+([.-][0-9A-Za-z.-]+)?$ ]] || fail "invalid version: $version"
}

current_branch() {
  git -C "$ROOT_DIR" symbolic-ref --quiet --short HEAD || true
}

assert_clean_worktree() {
  if [[ -n "$(git -C "$ROOT_DIR" status --short)" ]]; then
    fail "git worktree is not clean"
  fi
}

assert_release_branch() {
  local branch
  branch="$(current_branch)"
  [[ -n "$branch" ]] || fail "release requires a checked out branch, not a detached HEAD"
  [[ "$branch" == "$RELEASE_BRANCH" ]] || fail "release must run from branch '$RELEASE_BRANCH' (current: '$branch')"
}

assert_publish_auth() {
  if [[ -n "${CARGO_REGISTRY_TOKEN:-}" ]]; then
    return
  fi

  if [[ -f "${CARGO_HOME:-$HOME/.cargo}/credentials.toml" ]] || [[ -f "${CARGO_HOME:-$HOME/.cargo}/credentials" ]]; then
    return
  fi

  fail "crates.io credentials not found; set CARGO_REGISTRY_TOKEN or run cargo login"
}

assert_tag_absent() {
  local tag_name="$1"

  if git -C "$ROOT_DIR" rev-parse -q --verify "refs/tags/$tag_name" >/dev/null 2>&1; then
    fail "tag already exists locally: $tag_name"
  fi
}

crate_version_exists_on_crates_io() {
  local package_name="$1"
  local version="$2"
  local url="https://crates.io/api/v1/crates/$package_name/$version"

  curl --fail --silent --show-error "$url" >/dev/null 2>&1
}

assert_release_version_available() {
  local version="$1"

  if crate_version_exists_on_crates_io "cutaway" "$version"; then
    fail "cutaway $version already exists on crates.io; bump the version before publishing"
  fi
}

update_manifest_version() {
  local version="$1"

  sed -E -i \
    -e "0,/^version[[:space:]]*=[[:space:]]*\"[^\"]+\"$/s//version = \"$version\"/" \
    "$(workspace_manifest_path)"
}

prepare_release_version() {
  local version="$1"
  local print_manual_next_step="${2:-1}"
  local current_version

  validate_version "$version"
  current_version="$(release_version)"
  [[ "$current_version" != "$version" ]] || fail "workspace already uses version $version"

  require_tool git
  require_tool sed
  assert_clean_worktree

  log "updating $(workspace_manifest_path) to version $version"
  update_manifest_version "$version"

  log "prepared release version $version"
  if [[ "$print_manual_next_step" -eq 1 ]]; then
    log "review the manifest changes, commit them, then run ./scripts/release.sh publish"
  fi
}

commit_release_version_bump() {
  local version="$1"

  cargo update --workspace --offline
  git -C "$ROOT_DIR" add "$(workspace_manifest_path)" "$ROOT_DIR/Cargo.lock"
  git -C "$ROOT_DIR" commit -m "chore(release): Bump version to $version"
}

run_repo_checks() {
  log "running repository checks"
  if command -v nao >/dev/null 2>&1; then
    nao check
  else
    "$ROOT_DIR/scripts/check-code.sh"
  fi
}

publish_crate() {
  cargo publish \
    --manifest-path "$(crate_manifest_path)" \
    --locked
}

create_and_push_tag() {
  local tag_name="$1"
  log "creating annotated tag $tag_name"
  git -C "$ROOT_DIR" tag -a "$tag_name" -m "Release $tag_name"

  log "pushing tag $tag_name"
  git -C "$ROOT_DIR" push origin "$tag_name"
}

run_pre_release_checks() {
  local version="$1"
  local tag_name="$2"

  log "running pre-release checks for version $version"
  require_tool git
  require_tool cargo
  require_tool curl
  require_tool sed

  assert_release_branch
  assert_clean_worktree
  assert_release_version_available "$version"
  run_repo_checks
  assert_clean_worktree

  if [[ "$DRY_RUN" -eq 0 ]]; then
    assert_publish_auth
    assert_tag_absent "$tag_name"
  fi
}

parse_args() {
  if [[ $# -gt 0 ]]; then
    case "$1" in
      release|prepare|publish)
        MODE="$1"
        shift
        ;;
      --help)
        usage
        exit 0
        ;;
    esac
  fi

  case "$MODE" in
    release)
      [[ $# -eq 1 ]] || fail "release requires exactly one version argument"
      TARGET_VERSION="$1"
      shift
      ;;
    prepare)
      [[ $# -eq 1 ]] || fail "prepare requires exactly one version argument"
      TARGET_VERSION="$1"
      shift
      ;;
    publish)
      ;;
    *)
      fail "unsupported mode: $MODE"
      ;;
  esac

  while [[ $# -gt 0 ]]; do
    case "$1" in
      --dry-run)
        DRY_RUN=1
        ;;
      --help)
        usage
        exit 0
        ;;
      *)
        fail "unexpected argument: $1"
        ;;
    esac
    shift
  done
}

main() {
  parse_args "$@"

  case "$MODE" in
    prepare)
      prepare_release_version "$TARGET_VERSION"
      return
      ;;
    release)
      prepare_release_version "$TARGET_VERSION" 0
      commit_release_version_bump "$TARGET_VERSION"
      ;;
  esac

  local version
  version="${TARGET_VERSION:-$(release_version)}"
  local tag_name="v$version"

  run_pre_release_checks "$version" "$tag_name"

  if [[ "$DRY_RUN" -eq 1 ]]; then
    log "dry run complete; skipping publish and tag push"
    return
  fi

  publish_crate
  create_and_push_tag "$tag_name"
  log "release $tag_name complete"
}

main "$@"
