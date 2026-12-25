#!/usr/bin/env bash
# Тёмный вид 1С на демо-конфигурации (учебная платформа в контейнере, без сети): база из .dt, 1С:Предприятие
# как есть и с libv8dark — снимки рядом. 1С на хосте не запускается.
#   scripts/portability/v8dark-demo.sh <образ studio-1c-…> <1cv8.dt> <папка снимков> [libv8dark.so]
#   HOSTPLAT=/opt/1cv8/x86_64/8.5.4.2072 — платформа хоста (только чтение) вместо учебной из образа
set -euo pipefail
IMG=${1:?образ}; DT=${2:?dt}; OUT=${3:?папка}; LIB=${4:-$(cd "$(dirname "$0")/../.." && pwd)/dist/libv8dark.so}
mkdir -p "$OUT" && chmod 777 "$OUT"
podman run --rm --network none -v "$DT:/in/1cv8.dt:ro" -v "$LIB:/in/libv8dark.so:ro" -v "$OUT:/out" -e PARAMS="${PARAMS:-/iTaxi /MainWindowMode Kiosk}" -e THIN="${THIN:-}" -e TAXI_CFG="${TAXI_CFG:-}" -e SCREEN="${SCREEN:-1920x1080}" -e XENV="${XENV:-}" ${HOSTPLAT:+-v "$HOSTPLAT:$HOSTPLAT:ro" -e PLAT="$HOSTPLAT"} "$IMG" bash -c '
P=${PLAT:-$(ls -d /opt/1cv8/x86_64/*/ /opt/1cv8t/x86_64/*/ 2>/dev/null | tail -1)}; C=$P/1cv8; [ -x $C ] || C=$P/1cv8t
Xvfb :9 -screen 0 ${SCREEN:-1920x1080}x24 -nolisten tcp & export DISPLAY=:9; sleep 1
B=$HOME/demo; $C CREATEINFOBASE "File=\"$B\"" /Out /out/create.log; echo create=$?
$C DESIGNER /F "$B" /RestoreIB /in/1cv8.dt /Out /out/restore.log /DisableStartupDialogs; echo restore=$?
if [ -n "${TAXI_CFG:-}" ]; then # копия демо в контейнере: режим совместимости интерфейса — Такси
  $C DESIGNER /F "$B" /N "Администратор" /DumpConfigToFiles $HOME/cfg /Out /out/dump.log /DisableStartupDialogs; echo dump=$?
  grep -o "<InterfaceCompatibilityMode>[^<]*" $HOME/cfg/Configuration.xml | tee /out/mode.txt
  sed -i "s|<InterfaceCompatibilityMode>[^<]*<|<InterfaceCompatibilityMode>Taxi<|" $HOME/cfg/Configuration.xml
  $C DESIGNER /F "$B" /N "Администратор" /LoadConfigFromFiles $HOME/cfg /UpdateDBCfg /Out /out/load.log /DisableStartupDialogs; echo load=$?
fi
shot() { # вид, переменные
  R=$C; [ -n "${THIN:-}" ] && { R=$P/1cv8c; [ -x $R ] || R=$P/1cv8ct; }
  env "${@:2}" $R ENTERPRISE /F "$B" /N "Администратор" /DisableStartupDialogs /DisableStartupMessages ${PARAMS:-/iTaxi /MainWindowMode Kiosk} > /out/run-$1.log 2>&1 & pid=$!
  sleep 70; for w in $(xdotool search --onlyvisible --pid $pid 2>/dev/null; xdotool search --onlyvisible --class 1cv8 2>/dev/null); do xdotool windowmove $w 0 0 windowsize $w ${SCREEN%x*} ${SCREEN#*x}; done
  sleep 8; xdotool search --onlyvisible --name . getwindowname %@ > /out/windows-$1.txt 2>&1; import -window root /out/$1.png
  xdotool mousemove 1300 700; for i in $(seq 15); do xdotool click 5; sleep 0.2; done; sleep 3; import -window root /out/$1-down.png; kill $pid 2>/dev/null; sleep 3
}
shot original V8DARK_OFF=1 ${XENV:-}
shot dark LD_PRELOAD=/in/libv8dark.so V8DARK_RADIUS=100 V8DARK_TRACE_BIG=1 ${XENV:-}
'
ls "$OUT"
