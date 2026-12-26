#!/bin/bash
# Runs inside the window image (Xvfb, xdotool, ImageMagick): the window /bin/1studio on the synthetic data
# /data for each scenario named, its stderr (STUDIO_FRAMES=1) with marks of the steps to /out/<name>.log.
#   inside.sh <scenario …>     # scenarios: /scn/scn-<name>.sh, each sets ARGS and the function run
set -u
export DISPLAY=:77 LIBGL_ALWAYS_SOFTWARE=1 HOME=/tmp/home XDG_RUNTIME_DIR=/tmp STUDIO_FRAMES=1
export ONEC_IBASES=/data/ibases.v8i
SIZE=${SIZE:-1440x900}
mkdir -p /tmp/home
Xvfb :77 -screen 0 ${SIZE}x24 -nolisten tcp >/tmp/xvfb.log 2>&1 &
sleep 1
for name in "$@"; do
  LOG=/out/$name.log
  : > "$LOG"
  export STUDIO_CONFIG=/tmp/cfg-$name ONEC_LOADER_HOME=/tmp/loader-$name
  mkdir -p "$STUDIO_CONFIG"; cp -r /data/loader "$ONEC_LOADER_HOME"
  echo '{"lang":"ru","system_frame":true}' > "$STUDIO_CONFIG/settings.json"
  ARGS=() WAIT=8
  . "/scn/scn-$name.sh"
  /bin/1studio --size "$SIZE" --theme "${THEME:-bento_minimal:dark}" "${ARGS[@]}" >>"$LOG" 2>&1 &
  AP=$!
  mark() { echo "== step: $1${2:+ limit=$2}" >>"$LOG"; }
  shot() { sleep "${2:-0.8}"; import -window root "/out/$name-$1.png"; }
  click() { xdotool mousemove "$1" "$2" click 1; sleep "${3:-0.5}"; }
  key() { xdotool key "$1"; sleep 0.5; }
  type_text() { xdotool type --delay 40 "$1"; sleep 0.5; }
  wheel() { local n=$1 b=5; [ "$n" -lt 0 ] && { b=4; n=$((-n)); }; xdotool click --repeat "$n" --delay 40 $b; sleep 0.5; }
  move() { xdotool mousemove "$1" "$2"; sleep "${3:-0.3}"; }
  sleep "$WAIT"
  W=$(xdotool search --onlyvisible --pid $AP | tail -1); [ -n "$W" ] && xdotool windowfocus "$W"
  mark warm
  run
  mark end
  grep -E "VmRSS|VmHWM" /proc/$AP/status | tr -s ' \t' ' ' >> "$LOG"
  kill $AP; wait $AP 2>/dev/null
done
exit 0
