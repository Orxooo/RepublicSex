#!/bin/bash
set -euo pipefail

if [[ "$(uname -s)" != Darwin ]]; then
  printf 'This test requires macOS WebKit.\n' >&2
  exit 1
fi

project_dir="$(cd "$(dirname "$0")/.." && pwd)"
test_dir="$(mktemp -d "${TMPDIR:-/tmp}/hghub-webkit-test.XXXXXX")"
library="$test_dir/cancelled-task.dylib"

clang -fobjc-arc -dynamiclib "$project_dir/tests/macos-cancelled-webkit-task.m" \
  -framework Foundation -framework WebKit -o "$library"
HGHUB_WEBKIT_TEST_LIBRARY="$library" cargo run --locked --release \
  --manifest-path "$project_dir/src-tauri/Cargo.toml" \
  --example macos_cancelled_webkit_task
