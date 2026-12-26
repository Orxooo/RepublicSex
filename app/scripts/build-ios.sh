#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ ${GITHUB_ACTIONS:-} == true ]]; then
  # CI reruns share a run number. The positive suffix distinguishes them from local builds.
  number="${GITHUB_RUN_NUMBER:?}.${GITHUB_RUN_ATTEMPT:?}"
else
  # Keep the counter outside generated Xcode projects and temporary worktrees.
  number=$(python3 - <<'PY'
import fcntl
from pathlib import Path

counter = Path.home() / "Library/Application Support/RepublicSex/ios-build-number"
counter.parent.mkdir(parents=True, exist_ok=True)
with counter.open("a+") as file:
    fcntl.flock(file, fcntl.LOCK_EX)
    file.seek(0)
    number = int(file.read().strip() or "0") + 1
    file.truncate(0)
    file.write(f"{number}\n")
    print(number)
PY
  )
fi

export REPUBLICSEX_IOS_BUILD="$number"
echo "RepublicSex iOS Build $number"
exec pnpm exec tauri ios build --config "{\"bundle\":{\"iOS\":{\"bundleVersion\":\"$number\"}}}" "$@"
