#!/usr/bin/env bash
# Linux release files from a built target/release (run inside the Debian 11 build image, as build.yml does):
#   scripts/package-linux.sh <version> [arch]   arch: x86_64 (default) or aarch64
# -> dist/: 1studio-<v>-linux-<arch> (the window, raw), 1studio-cli-<v>-linux-<arch>,
#    1studio-<v>-linux-<arch>.tar.gz (both + licences), 1studio_<v>_<deb arch>.deb, 1studio-<v>-1.<arch>.rpm,
#    1studio-<v>-<arch>.AppImage. Needs cargo-deb and cargo-generate-rpm; downloads appimagetool 1.9.1 (sha256 checked).
set -euo pipefail
V=${1:?version}
A=${2:-$(uname -m)}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
T=target/release
OUT=dist
mkdir -p "$OUT"
test -x $T/1studio && test -x $T/1studio-cli || { echo "build first: cargo build --release -p onestudio -p onestudio-cli"; exit 1; }

# raw files and .tar.gz
cp $T/1studio "$OUT/1studio-$V-linux-$A"
cp $T/1studio-cli "$OUT/1studio-cli-$V-linux-$A"
P=$(mktemp -d)/1studio-$V-linux-$A
mkdir -p "$P"
cp $T/1studio $T/1studio-cli LICENSE NOTICE.md README.md "$P/"
tar -C "$(dirname "$P")" -czf "$OUT/1studio-$V-linux-$A.tar.gz" "$(basename "$P")"

# .deb and .rpm (metadata: apps/1studio/Cargo.toml)
cargo deb -p onestudio --no-build --no-strip --deb-version "$V" -o "$OUT/"
cargo generate-rpm -p apps/1studio -s "version = \"$V\"" -o "$OUT/"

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
D=$(mktemp -d)/1studio.AppDir
mkdir -p "$D/usr/bin"
cp $T/1studio $T/1studio-cli "$D/usr/bin/"
cp apps/1studio/packaging/1studio.desktop "$D/"
cp assets/icon-256.png "$D/1studio.png"
ln -s usr/bin/1studio "$D/AppRun"
ARCH=$A APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" --no-appstream "$D" "$OUT/1studio-$V-$A.AppImage" >/dev/null
ls -la "$OUT"
