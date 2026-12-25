#!/usr/bin/env bash
# Внутри контейнера: CLI, окно 1C_Studio (тёмная тема), временная база, тонкий клиент и конфигуратор — снимки в /out.
set -u
OUT=/out; S=/opt/studio; mkdir -p "$OUT"
P=$(ls -d /opt/1cv8/x86_64/*/ /opt/1cv8t/x86_64/*/ 2>/dev/null | tail -1); P=${P%/}
C=$P/1cv8; [ -x "$C" ] || C=$P/1cv8t   # учебная платформа: 1cv8t, без ibcmd
exec > >(tee "$OUT/test.log") 2>&1
echo "platform: $P"
"$S/1C_Studio_cli-linux-x86_64" --version; echo "cli=$?"
Xvfb :9 -screen 0 1440x900x24 -nolisten tcp & export DISPLAY=:9; sleep 1
B=$HOME/bases/test; mkdir -p "$B"
if [ -x "$P/ibcmd" ]; then "$P/ibcmd" infobase create --db-path="$B" >"$OUT/create.log" 2>&1
else "$C" CREATEINFOBASE "File=\"$B\"" /Out "$OUT/create.log"; fi; echo "create=$?"
printf '[Тест]\r\nConnect=File="%s";\r\nFolder=/\r\n' "$B" > "$HOME/ibases.v8i"
mkdir -p "$HOME/cfg"; printf '{"theme":"liquid_glass:dark:minimal","section":"bases"}' > "$HOME/cfg/settings.json"
STUDIO_CONFIG=$HOME/cfg ONEC_IBASES=$HOME/ibases.v8i LIBGL_ALWAYS_SOFTWARE=1 "$S/1C_Studio-linux-x86_64" &
sleep 6; import -window root "$OUT/01-studio-dark.png"
xdotool mousemove 400 112 click 1; sleep 1; import -window root "$OUT/02-base.png"
xdotool mousemove 963 173 click 1; sleep 20; import -window root "$OUT/03-enterprise.png"
xdotool mousemove 1280 173 click 1; sleep 20; import -window root "$OUT/04-designer.png"
ls "$HOME/.cache"/*/starts/ 2>/dev/null && cat "$HOME/.cache"/*/starts/*.log > "$OUT/starts.log" 2>/dev/null
echo done > "$OUT/done.txt"
