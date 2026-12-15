#!/usr/bin/env bash
# Release build in containers: tests, Linux x86-64 (glibc 2.31, Debian 11: Ubuntu 20.04+, Debian 11+, RHEL 9+)
# and Windows x86-64 (mingw-w64), then dist/SHA256SUMS.
#
#   scripts/release.sh             # engine: $ENGINE, else docker, else podman
#   scripts/release.sh --no-test
#   NET=host scripts/release.sh    # host network, if crates.io is slow inside the container
#
# Linux: the libraries 1C may lack (tools/runtime-libs: libwoff2dec 1.0.2, brotli; MIT) are fetched from
# Debian 11 by tools/runtime-libs/fetch.sh and built into 1C_Studio (ONEC_RUNTIME_LIBS).
# The cargo cache and target/ live in the volumes 1c-studio-cargo and 1c-studio-target-*.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
TEST=1
[ "${1:-}" = --no-test ] && TEST=0
E=${ENGINE:-}
if [ -z "$E" ]; then
  if command -v docker >/dev/null && docker info >/dev/null 2>&1; then E=docker; else E=podman; fi
fi
LIMIT=2.31
linux="set -e
[ $TEST = 1 ] && cargo test --release -p onec-studio -p onec-core
LIBS=/src/tmp/runtime-libs
test -s \$LIBS/libwoff2dec.so.1.0.2 || bash tools/runtime-libs/fetch.sh \$LIBS >/dev/null
for f in \$LIBS/*.so.*.*; do
  need=\$(objdump -T \$f | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -V | tail -1)
  [ \"\$(printf '%s\\n' \$need $LIMIT | sort -V | tail -1)\" = $LIMIT ] || { echo \"\$f needs glibc \$need\"; exit 1; }
done
ONEC_RUNTIME_LIBS=\$LIBS cargo build --release -p onec-studio -p onec-studio-cli
for f in target/release/1C_Studio target/release/1C_Studio_cli; do
  need=\$(objdump -T \$f | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -V | tail -1)
  printf '%s: glibc %s\\n' \$f \$need
  [ \"\$(printf '%s\\n' \$need $LIMIT | sort -V | tail -1)\" = $LIMIT ] || { echo \"\$f needs glibc \$need > $LIMIT\"; exit 1; }
done
mkdir -p dist && cd dist
put() { cp \"\$1\" \"\$2.new\" && mv -f \"\$2.new\" \"\$2\"; }
put ../target/release/1C_Studio 1C_Studio-linux-x86_64
put ../target/release/1C_Studio_cli 1C_Studio_cli-linux-x86_64
chown -R $(id -u):$(id -g) /src/dist /src/tmp 2>/dev/null || true"
windows="set -e
[ $TEST = 1 ] && cargo test --release --no-run --target x86_64-pc-windows-gnu -p onec-core
cargo build --release --target x86_64-pc-windows-gnu -p onec-studio -p onec-studio-cli
W=target/x86_64-pc-windows-gnu/release
x86_64-w64-mingw32-objdump -h \$W/1C_Studio.exe | grep -q '\\.rsrc' ||
  { echo '1C_Studio.exe has no resources (icon, version info)'; exit 1; }
mkdir -p dist && cd dist
put() { cp \"\$1\" \"\$2.new\" && mv -f \"\$2.new\" \"\$2\"; }
put ../\$W/1C_Studio.exe 1C_Studio-windows-x86_64.exe
put ../\$W/1C_Studio_cli.exe 1C_Studio_cli-windows-x86_64.exe
sha256sum 1C_Studio* > SHA256SUMS
chown -R $(id -u):$(id -g) /src/dist /src/tmp 2>/dev/null || true"
img() { $E image inspect "$1" >/dev/null 2>&1 || $E build ${NET:+--network "$NET"} -q -t "$1" -f "$ROOT/tools/$2/Containerfile" "$ROOT/tools/$2"; }
img 1c-studio-linux build-linux
img 1c-studio-windows build-windows
mkdir -p "$ROOT/dist" "$ROOT/tmp"
run() { # image, target volume, steps
  $E run --rm ${NET:+--network "$NET"} -v "$ROOT":/src -v 1c-studio-cargo:/cargo -e CARGO_HOME=/cargo -v "$2":/src/target \
    -e CARGO_TERM_COLOR=never "$1" bash -c "$3"
}
run 1c-studio-linux 1c-studio-target-linux "$linux"
run 1c-studio-windows 1c-studio-target-windows "$windows"
# rootless podman: root in the container is you, and chown to your uid inside gives a foreign uid outside
[ "$E" = podman ] && [ "$(id -u)" != 0 ] && podman unshare chown -R 0:0 "$ROOT/dist" "$ROOT/tmp" 2>/dev/null || true
ls -la "$ROOT/dist"
cat "$ROOT/dist/SHA256SUMS"
