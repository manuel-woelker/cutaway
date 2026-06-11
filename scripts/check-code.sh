#!/usr/bin/env bash

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MANIFEST_PATH="$ROOT_DIR/Cargo.toml"

now_ns() {
  date +%s%N
}

format_duration() {
  local duration_ns="$1"
  local duration_ms=$((duration_ns / 1000000))
  local seconds=$((duration_ms / 1000))
  local millis=$((duration_ms % 1000))
  printf "%d.%03ds" "$seconds" "$millis"
}

print_timing_line() {
  local label="$1"
  local elapsed_ns="$2"
  printf "%-32s %8s\n" "$label" "$(format_duration "$elapsed_ns")"
}

run_step() {
  local name="$1"
  shift

  local start_ns
  start_ns="$(now_ns)"
  "$@"
  local end_ns
  end_ns="$(now_ns)"

  print_timing_line "Running $name..." "$((end_ns - start_ns))"
}

if [[ ! -f "$MANIFEST_PATH" ]]; then
  echo "error: workspace manifest not found at $MANIFEST_PATH" >&2
  exit 1
fi

TOTAL_START_NS="$(now_ns)"

run_step "cargo fmt" cargo fmt --manifest-path "$MANIFEST_PATH" --all --check
run_step "cargo build" cargo build --manifest-path "$MANIFEST_PATH" --workspace --all-targets --all-features
run_step "cargo clippy" cargo clippy --manifest-path "$MANIFEST_PATH" --workspace --all-targets --all-features --no-deps -- -D warnings

if command -v cargo-nextest >/dev/null 2>&1; then
  run_step "cargo nextest" cargo nextest run --manifest-path "$MANIFEST_PATH" --workspace --all-targets --all-features --show-progress=none --status-level fail --no-fail-fast --no-tests pass
else
  run_step "cargo test" cargo test --manifest-path "$MANIFEST_PATH" --workspace --all-targets --all-features
fi

TOTAL_END_NS="$(now_ns)"
print_timing_line "Complete check..." "$((TOTAL_END_NS - TOTAL_START_NS))"

printf "All checks passed.\n"
