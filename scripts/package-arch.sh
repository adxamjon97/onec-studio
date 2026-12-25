#!/usr/bin/env bash
# Arch Linux package (.pkg.tar.zst) from the Linux release tar.gz, with packaging/aur/PKGBUILD.in (run as a normal
# user on Arch or in an archlinux container, as build.yml does):
#   scripts/package-arch.sh <version> <dist dir>   -> <dist dir>/1c-studio-bin-<v>-1-x86_64.pkg.tar.zst
set -euo pipefail
V=${1:?version}
DIST=$(cd "${2:?dist dir}" && pwd)
ROOT=$(cd "$(dirname "$0")/.." && pwd)
T="1C_Studio-$V-linux-x86_64.tar.gz"
W=$(mktemp -d)
cp "$DIST/$T" "$W/"
cp "$ROOT/apps/onec-studio/packaging/1c-studio.desktop" "$W/"
cp "$ROOT/assets/icon-256.png" "$W/1c-studio.png"
sum=$(sha256sum "$DIST/$T" | cut -d' ' -f1)
# the same PKGBUILD, its sources taken from here instead of the release page
sed -e "s/@VERSION@/$V/" -e "s/@SHA_X86_64@/$sum/" -e "s/@SHA_AARCH64@/SKIP/" "$ROOT/packaging/aur/PKGBUILD.in" |
  sed -E 's#"https://github.com/[^"]*/(1C_Studio-[^"]*)"#"\1"#; s#"1c-studio.desktop::https[^"]*"#"1c-studio.desktop"#; s#"1c-studio.png::https[^"]*"#"1c-studio.png"#' \
  > "$W/PKGBUILD"
(cd "$W" && makepkg -f --nodeps --noconfirm)
cp "$W"/1c-studio-bin-"$V"-*.pkg.tar.zst "$DIST/"
ls -la "$DIST"/*.pkg.tar.zst
