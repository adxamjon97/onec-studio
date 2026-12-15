#!/usr/bin/env bash
# Запуск окна 1C_Studio в закрытом виртуальном экране (Xvfb) и снимки — не на экране владельца.
# (по образцу 1C_Reader/scripts/gui-run.sh)
#
#   scripts/gui-run.sh <папка снимков> [файл сценария]
#   GUI_ARGS="--section bases --base X …" — аргументы окну; GUI_SIZE=1440x900, GUI_WAIT=5, GUI_DISPLAY=96
#
# Окно не трогает настоящие файлы: настройки — в <папка>/config, список баз — КОПИЯ ibases.v8i
# (<папка>/ibases.v8i), данные загрузчика — КОПИЯ settings/catalog/downloads 1C_Loader без пароля (<папка>/loader).
# Функции сценария те же, что у 1C_Reader: shot, click, dclick, rclick, move, drag, wheel, type_text, key, mem.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUT=$(mkdir -p "$1" && cd "$1" && pwd)
SCN=${2:-}
BIN=${BIN:-$ROOT/target/release/1C_Studio}
D=${GUI_DISPLAY:-96}
XTMP=$ROOT/tmp/xtmp-$D
mkdir -p "$XTMP" "$OUT/config" "$OUT/loader"
export STUDIO_CONFIG=$OUT/config
REAL_IBASES=${REAL_IBASES:-$HOME/.1C/1cestart/ibases.v8i}
[ -f "$OUT/ibases.v8i" ] || { [ -f "$REAL_IBASES" ] && cp "$REAL_IBASES" "$OUT/ibases.v8i" || : > "$OUT/ibases.v8i"; }
export ONEC_IBASES=$OUT/ibases.v8i
LOADER=${XDG_DATA_HOME:-$HOME/.local/share}/1C_Loader
for f in settings.json catalog.json downloads.json; do
  [ -f "$OUT/loader/$f" ] || { [ -f "$LOADER/$f" ] && cp "$LOADER/$f" "$OUT/loader/$f" || :; }
done
export ONEC_LOADER_HOME=$OUT/loader
# 1С, запущенная из окна, пишет в $HOME/.1cv8* (там и лицензии): отдельный HOME, не настоящий
mkdir -p "$OUT/home"; export HOME=$OUT/home
export GUI_DB=- GUI_OUT=$OUT GUI_BIN=$BIN GUI_SCN=$SCN GUI_D=$D GUI_SIZE=${GUI_SIZE:-1440x900}
exec bwrap --dev-bind / / --bind "$XTMP" /tmp bash -c '
  set -u
  export TMPDIR=/tmp XDG_RUNTIME_DIR=/tmp DISPLAY=:$GUI_D LIBGL_ALWAYS_SOFTWARE=1
  unset WAYLAND_DISPLAY
  Xvfb :$GUI_D -screen 0 ${GUI_SIZE}x24 -nolisten tcp >/tmp/xvfb.log 2>&1 &
  XP=$!
  sleep 1
  set --
  "$GUI_BIN" "$@" ${GUI_ARGS:-} >"$GUI_OUT/gui.log" 2>&1 &
  AP=$!
  RP=
  trap "kill \$RP $AP $XP 2>/dev/null" EXIT
  shot() { sleep "${2:-0.7}"; import -window root "$GUI_OUT/$1.png"; }
  click() { xdotool mousemove "$1" "$2" click 1; sleep 0.4; }
  dclick() { xdotool mousemove "$1" "$2" click --repeat 2 --delay 80 1; sleep 0.4; }
  rclick() { xdotool mousemove "$1" "$2" click 3; sleep 0.4; }
  move() { xdotool mousemove "$1" "$2"; sleep "${3:-0.3}"; }
  drag() { xdotool mousemove "$1" "$2" mousedown 1; sleep 0.15; xdotool mousemove "$3" "$4"; sleep 0.15; xdotool mouseup 1; sleep 0.3; }
  wheel() { local n=$1 b=5; [ "$n" -lt 0 ] && { b=4; n=$((-n)); }; xdotool click --repeat "$n" --delay 30 $b; sleep 0.3; }
  type_text() { xdotool type --delay 20 "$1"; sleep 0.3; }
  key() { xdotool key "$1"; sleep 0.4; }
  mem() { grep -E "VmRSS|VmHWM" /proc/$AP/status >"$GUI_OUT/mem.txt"; }
  rec_start() {
    ffmpeg -loglevel error -y -f x11grab -framerate "${2:-30}" -video_size "$GUI_SIZE" -i ":$GUI_D" \
      -c:v libx264 -preset veryfast -crf 20 -pix_fmt yuv420p "$GUI_OUT/$1.mp4" </dev/null >/tmp/ffmpeg.log 2>&1 &
    RP=$!; sleep 0.5
  }
  rec_stop() { [ -n "$RP" ] && { kill -INT $RP; wait $RP 2>/dev/null; RP=; }; }
  sleep "${GUI_WAIT:-5}"
  # без оконного менеджера клавиатуру окну надо отдать явно
  W=$(xdotool search --onlyvisible --pid $AP | tail -1); [ -n "$W" ] && xdotool windowfocus "$W"
  if [ -n "$GUI_SCN" ]; then . "$GUI_SCN"; else shot 01-open; mem; fi
  rec_stop
'
