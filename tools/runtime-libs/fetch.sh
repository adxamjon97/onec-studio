#!/usr/bin/env bash
# Библиотеки, которых 1С (8.3.25–8.5.x) ждёт под старыми именами и которых нет на части систем:
# libwoff2dec.so.1.0.2 (+ libwoff2common, brotli). Берутся из Debian 11 (glibc 2.31, как и сборка 1C_Studio),
# с файлами лицензий (MIT). Итог — <dir>: *.so* и LICENSE-*; scripts/release.sh встраивает его в окно.
#   tools/runtime-libs/fetch.sh <dir>    (внутри образа 1c-studio-linux; результат лежит в tools/runtime-libs/x86_64)
set -euo pipefail
OUT=${1:?папка}
mkdir -p "$OUT" /tmp/rl && cd /tmp/rl
apt-get -o Acquire::Check-Valid-Until=false update -qq >/dev/null
apt-get download -qq libwoff1 libbrotli1 >/dev/null
for d in *.deb; do dpkg-deb -x "$d" x; done
# x86_64-linux-gnu or aarch64-linux-gnu: the architecture of the image
L=x/usr/lib/$(dpkg-architecture -qDEB_HOST_MULTIARCH 2>/dev/null || echo "$(uname -m)-linux-gnu")
cp -a $L/libwoff2dec.so.1.0.2 $L/libwoff2common.so.1.0.2 \
      $L/libbrotlidec.so.1.* $L/libbrotlicommon.so.1.* "$OUT/"
cd "$OUT"
for f in libbrotlidec libbrotlicommon; do ln -sf $(ls $f.so.1.* | head -1) $f.so.1; done
cp /tmp/rl/x/usr/share/doc/libwoff1/copyright LICENSE-woff2
cp /tmp/rl/x/usr/share/doc/libbrotli1/copyright LICENSE-brotli
ls -la
