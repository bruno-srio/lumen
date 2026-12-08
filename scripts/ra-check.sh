#!/bin/sh
# Cargo entry point for rust-analyzer.
# The host often has no GTK. This runs cargo there when the libraries are
# installed, and inside the yeelight-dev Toolbox otherwise. A missing Toolbox
# prints one Cargo JSON diagnostic instead of an empty failure.
set -eu

CONTAINER=${LUMEN_TOOLBOX:-yeelight-dev}

host_ready() {
  command -v blueprint-compiler >/dev/null 2>&1 \
    && command -v pkg-config >/dev/null 2>&1 \
    && pkg-config --exists gtk4 \
    && pkg-config --exists libadwaita-1
}

emit_diagnostic() {
  text=$1
  echo "$text" >&2
  python3 - "$text" <<'PY'
import json
import sys

text = sys.argv[1]
print(
    json.dumps(
        {
            "reason": "compiler-message",
            "message": {
                "message": text,
                "code": None,
                "level": "error",
                "spans": [
                    {
                        "file_name": "build.rs",
                        "byte_start": 0,
                        "byte_end": 0,
                        "line_start": 1,
                        "line_end": 1,
                        "column_start": 1,
                        "column_end": 1,
                        "is_primary": True,
                        "text": [],
                    }
                ],
                "children": [],
                "rendered": "error: " + text + "\n",
            },
        }
    )
)
PY
  exit 1
}

if host_ready; then
  exec cargo "$@"
fi

if ! command -v toolbox >/dev/null 2>&1 || ! command -v podman >/dev/null 2>&1; then
  emit_diagnostic "blueprint-compiler, GTK, and libadwaita are not available to this Cargo, and Toolbox is not installed. Install those libraries, or install toolbox and podman and run ./scripts/lumen bootstrap. Day-to-day builds use ./scripts/lumen check and ./scripts/lumen dev."
fi

if ! podman container exists "$CONTAINER"; then
  emit_diagnostic "Toolbox container '${CONTAINER}' does not exist, so rust-analyzer cannot compile the interface. Create it with ./scripts/lumen bootstrap, then use ./scripts/lumen check."
fi

exec toolbox run -c "$CONTAINER" -- cargo "$@"
