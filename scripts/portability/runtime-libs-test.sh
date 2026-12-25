#!/usr/bin/env bash
# Встроенные библиотеки 1С (tools/runtime-libs) в чистых контейнерах: ldd бинарников и библиотек 1С 8.3.25 / 8.5.x
# без них и с ними (как их даёт 1C_Studio: LD_LIBRARY_PATH только с недостающими). 1С не запускается.
#   ENGINE=podman scripts/portability/runtime-libs-test.sh [папка библиотек]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
E=${ENGINE:-podman}
LIBS=${1:-$ROOT/tmp/runtime-libs}
OUT=${PWD}/tmp/reports/portability/runtime-libs
mkdir -p "$OUT"
IMAGES="debian:12 ubuntu:22.04 ubuntu:24.04 fedora:41"
{
echo "| Система | Платформа | не найдено без | не найдено с нашими | libwoff2dec без → с |"
echo "|---|---|---|---|---|"
for img in $IMAGES; do
  for v in $(ls /opt/1cv8/x86_64/); do
    r=$($E run --rm --network none -v /opt/1cv8:/opt/1cv8:ro -v "$LIBS":/rl:ro public.ecr.aws/docker/library/$img bash -c '
      d=/opt/1cv8/x86_64/'"$v"'
      miss() { for f in $d/1cv8 $d/1cv8c $d/*.so; do LD_LIBRARY_PATH=$1 ldd $f 2>/dev/null; done | grep "not found" | awk "{print \$1}" | sort -u; }
      # what 1C_Studio does: only the bundled ones the system lacks
      U=/tmp/use; mkdir -p $U; for l in /rl/*.so*; do n=$(basename $l); ls /usr/lib/x86_64-linux-gnu/$n /usr/lib64/$n /lib64/$n >/dev/null 2>&1 || ln -s $l $U/$n; done
      a=$(miss "$d"); b=$(miss "$U:$d")
      printf "%s|%s|%s|%s\n" "$(echo "$a" | grep -c .)" "$(echo "$b" | grep -c .)" "$(echo "$a" | grep -c libwoff2dec)→$(echo "$b" | grep -c libwoff2dec)" "$(echo "$b" | tr "\n" " ")"')
    IFS='|' read -r na nb w rest <<<"$r"
    echo "| $img | $v | $na | $nb | $w |"
    echo "$img $v: $rest" >> "$OUT/missing-with-ours.txt"
  done
done
} | tee "$OUT/summary.md"
