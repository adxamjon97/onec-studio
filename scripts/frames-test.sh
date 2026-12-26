#!/usr/bin/env bash
# Frame times of the window on big synthetic data, in a container (no Xvfb needed on this computer, nothing of
# its own data is read): the list of 150 bases, the release catalog of 600 products, a module of ~6800 lines and
# «Magic» on it. The window runs with STUDIO_FRAMES=1 and prints frames whose UI code took over 8 ms; the test
# fails when a frame after the start (after the mark «warm») took more than FRAMES_MAX_MS.
#
#   scripts/frames-test.sh [out folder]          # default: tmp/frames
#   BIN=<built 1studio>                          # else it is built in BUILD_IMAGE (old glibc, as the release)
#   FRAMES_MAX_MS=50  SCENARIOS="bases releases editor"  ENGINE=podman
#   BUILD_IMAGE=localhost/1c-studio-linux-next   RUN_IMAGE=localhost/studio-1c-8.5.4.2072
#
# Exit: 0 — all frames within the limit, 1 — a slow frame or a scenario failed, 77 — skipped (no engine or images).
# Results: <out>/<scenario>.log (raw), <out>/*.png (screenshots), <out>/summary.tsv.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUT=$(mkdir -p "${1:-$ROOT/tmp/frames}" && cd "${1:-$ROOT/tmp/frames}" && pwd)
E=${ENGINE:-podman}
MAX=${FRAMES_MAX_MS:-50}
SCENARIOS=${SCENARIOS:-bases releases editor}
BUILD_IMAGE=${BUILD_IMAGE:-localhost/1c-studio-linux-next}
RUN_IMAGE=${RUN_IMAGE:-localhost/studio-1c-8.5.4.2072}

skip() { echo "frames-test: пропущен — $1" >&2; exit 77; }
command -v "$E" >/dev/null 2>&1 || skip "нет $E"
"$E" image exists "$RUN_IMAGE" 2>/dev/null || skip "нет образа окна $RUN_IMAGE"
if [ -z "${BIN:-}" ]; then
  "$E" image exists "$BUILD_IMAGE" 2>/dev/null || skip "нет образа сборки $BUILD_IMAGE (или укажите BIN=)"
  T=${FRAMES_TARGET:-$ROOT/tmp/frames-target}
  mkdir -p "$T"
  CARGO=${CARGO_HOME:-$HOME/.cargo}
  "$E" run --rm --network none -v "$ROOT:/src" -w /src -v "$CARGO/registry:/cargo/registry:ro" -v "$CARGO/git:/cargo/git:ro" \
    -e CARGO_HOME=/cargo -v "$T:/src/target" -e CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-3}" "$BUILD_IMAGE" \
    bash -c 'cargo build --release --offline -p onestudio' >&2
  BIN=$T/release/1studio
fi
[ -x "$BIN" ] || { echo "frames-test: нет программы $BIN" >&2; exit 1; }

rm -rf "$OUT/data"; "$ROOT/scripts/frames/gen.sh" "$OUT/data" >&2
rm -f "$OUT"/*.log "$OUT"/*.png
# shellcheck disable=SC2086
"$E" run --rm --user 0 --network none -v "$BIN:/bin/1studio:ro" -v "$OUT/data:/data" -v "$ROOT/scripts/frames:/scn:ro" \
  -v "$OUT:/out" -e MAGIC_X -e MAGIC_Y -e MAGIC_MAX_MS -e THEME "$RUN_IMAGE" bash /scn/inside.sh $SCENARIOS

"$ROOT/scripts/frames/summary.sh" "$MAX" "$OUT" $SCENARIOS
