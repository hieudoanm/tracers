#!/usr/bin/env bash
# Capture screenshots of the tracers CLI and graph explorer into
# assets/screenshots/. Builds the debug binary, scans a temp copy of
# examples/, then drives headless Chromium via assets/screenshot.py.
#
# Requires Python playwright: `pip install playwright && playwright install chromium`
# Override the binary with TRACERS_BIN=/path/to/tracers (default: target/debug/tracers).

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TRACERS_BIN="${TRACERS_BIN:-$REPO_ROOT/target/debug/tracers}"
export TRACERS_BIN

if [ ! -x "$TRACERS_BIN" ]; then
  echo "building tracers-cli…"
  (cd "$REPO_ROOT" && cargo build -p tracers-cli)
fi

PYTHON=""
for candidate in "${PYTHON:-}" python3 \
  /opt/homebrew/opt/python@3.15/bin/python3.15 \
  /opt/homebrew/bin/python3 /usr/bin/python3; do
  [ -n "$candidate" ] || continue
  if command -v "$candidate" >/dev/null 2>&1 \
    && "$candidate" -c "import playwright" >/dev/null 2>&1; then
    PYTHON="$candidate"
    break
  fi
done

if [ -z "$PYTHON" ]; then
  echo "no Python with playwright found." >&2
  echo "  pip install playwright && playwright install chromium" >&2
  exit 1
fi

exec "$PYTHON" "$REPO_ROOT/assets/screenshot.py"
