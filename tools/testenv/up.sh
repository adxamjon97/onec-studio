#!/usr/bin/env bash
# Поднимает среду и ждёт итогов. Только по прямому «можно» владельца.
set -euo pipefail
KIND=${1:?win|linux}; VER=${2:-}
ENGINE=${ENGINE:-podman}
HERE=$(cd "$(dirname "$0")" && pwd)
TESTENV=${TESTENV:-${PWD}/tmp/testenv}
OUT=${PWD}/tmp/reports/portability
case $KIND in
  win)
    export TESTENV
    $ENGINE compose -f "$HERE/win11/compose.yml" up -d
    echo "Windows ставится (20–40 мин); экран — http://127.0.0.1:8006"
    until [ -f "$TESTENV/win11/data/results/done.txt" ]; do sleep 30; done
    mkdir -p "$OUT/windows11" && cp -r "$TESTENV/win11/data/results/." "$OUT/windows11/"
    ;;
  linux)
    D=$TESTENV/linux-$VER
    $ENGINE build --network host -t "studio-1c-$VER" -f "$D/Containerfile" "$D"
    mkdir -p "$OUT/linux-1c-$VER" && chmod 777 "$OUT/linux-1c-$VER"
    $ENGINE run --rm --network none -v "$OUT/linux-1c-$VER:/out:Z" "studio-1c-$VER"
    ;;
esac
