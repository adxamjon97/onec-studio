#!/usr/bin/env bash
# Linux release files from a built target/release (run inside the Debian 11 build image, as build.yml does):
#   scripts/package-linux.sh <version> [arch]   arch: x86_64 (default) or aarch64
# -> dist/: 1C_Studio-<v>-linux-<arch> (the window, raw), 1C_Studio_cli-<v>-linux-<arch>,
#    1C_Studio-<v>-linux-<arch>.tar.gz (both + licences), 1c-studio_<v>_<deb arch>.deb, 1c-studio-<v>-1.<arch>.rpm,
#    1C_Studio-<v>-<arch>.AppImage. Needs cargo-deb and cargo-generate-rpm; downloads appimagetool 1.9.1 (sha256 checked).
set -euo pipefail
V=${1:?version}
A=${2:-$(uname -m)}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
T=target/release
OUT=dist
mkdir -p "$OUT"
test -x $T/1C_Studio && test -x $T/1C_Studio_cli || { echo "build first: cargo build --release -p onec-studio -p onec-studio-cli"; exit 1; }

# raw files and .tar.gz
cp $T/1C_Studio "$OUT/1C_Studio-$V-linux-$A"
cp $T/1C_Studio_cli "$OUT/1C_Studio_cli-$V-linux-$A"
P=$(mktemp -d)/1C_Studio-$V-linux-$A
mkdir -p "$P"
cp $T/1C_Studio $T/1C_Studio_cli LICENSE NOTICE.md README.md "$P/"
tar -C "$(dirname "$P")" -czf "$OUT/1C_Studio-$V-linux-$A.tar.gz" "$(basename "$P")"

# .deb and .rpm (metadata: apps/onec-studio/Cargo.toml)
cargo deb -p onec-studio --no-build --no-strip --deb-version "$V" -o "$OUT/"
cargo generate-rpm -p apps/onec-studio -s "version = \"$V\"" -o "$OUT/"

# AppImage of the window
case "$A" in
  x86_64) SUM=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 ;;
  aarch64) SUM=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158 ;;
  *) echo "no appimagetool for $A"; exit 1 ;;
esac
TOOL=$ROOT/tmp/appimagetool-1.9.1-$A.AppImage
if [ ! -s "$TOOL" ] || ! echo "$SUM  $TOOL" | sha256sum -c --quiet; then
  mkdir -p "$ROOT/tmp"
  curl -fsSL -o "$TOOL" "https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-$A.AppImage"
  echo "$SUM  $TOOL" | sha256sum -c --quiet
  chmod +x "$TOOL"
fi
D=$(mktemp -d)/1C_Studio.AppDir
mkdir -p "$D/usr/bin"
cp $T/1C_Studio $T/1C_Studio_cli "$D/usr/bin/"
cp apps/onec-studio/packaging/1c-studio.desktop "$D/"
cp assets/icon-256.png "$D/1c-studio.png"
ln -s usr/bin/1C_Studio "$D/AppRun"
ARCH=$A APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" --no-appstream "$D" "$OUT/1C_Studio-$V-$A.AppImage" >/dev/null
ls -la "$OUT"
