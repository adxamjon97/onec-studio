#!/usr/bin/env bash
# Готовит общую папку среды: дистрибутив 1С (только локальный), сборки 1C_Studio из dist, примеры.
#   prepare.sh win 8.3.25.1394 | prepare.sh linux 8.5.4.2072
set -euo pipefail
KIND=${1:?win|linux}; VER=${2:?версия 1С}
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
TESTENV=${TESTENV:-${PWD}/tmp/testenv}
DISTR=${ONEC_DISTR:-/opt/1C/distr}
U=${VER//./_}
case $KIND in
  win)
    D=$TESTENV/win11/data; mkdir -p "$D/1c" "$TESTENV/win11/storage"
    RAR=$DISTR/windows64full_$U.rar
    [ -f "$RAR" ] || { echo "нет локального дистрибутива $RAR (скачивание не делаю)"; exit 2; }
    [ -d "$D/1c/$VER" ] || { mkdir -p "$D/1c/$VER"; unrar x -idq -o+ "$RAR" "$D/1c/$VER/"; }
    cp "$ROOT"/dist/*windows*.exe "$D/"
    cp "$ROOT/scripts/portability/win-test.ps1" "$D/"
    ;;
  linux)
    D=$TESTENV/linux-$VER; mkdir -p "$D"
    RUN=$(find "$DISTR" -maxdepth 2 -name "setup-training-$VER-x86_64.run" | head -1)
    [ -n "$RUN" ] || { echo "нет учебного дистрибутива $VER в $DISTR"; exit 2; }
    ln -f "$RUN" "$D/setup.run" 2>/dev/null || cp "$RUN" "$D/setup.run"
    cp "$ROOT"/dist/*linux*  "$D/" 2>/dev/null || true
    cp "$(dirname "$0")/linux/"* "$D/"
    ;;
  *) echo "win или linux"; exit 2 ;;
esac
echo "готово: $D"
