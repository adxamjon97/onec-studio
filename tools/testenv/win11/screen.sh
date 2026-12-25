#!/usr/bin/env bash
# Снимок экрана виртуальной Windows (монитор QEMU, без VNC): screen.sh <файл.png>
set -euo pipefail
OUT=${1:?файл.png}
docker exec studio-win11 sh -c 'echo "screendump /tmp/screen.ppm" | socat - UNIX-CONNECT:/run/shm/monitor.sock >/dev/null 2>&1 || python3 -c "
import socket,time;s=socket.socket(socket.AF_UNIX);s.connect(\"/run/shm/monitor.sock\");s.send(b\"screendump /tmp/screen.ppm\n\");time.sleep(1)"'
sleep 1
docker cp studio-win11:/tmp/screen.ppm - | tar -xO > "${OUT%.png}.ppm"
magick "${OUT%.png}.ppm" "$OUT" && rm -f "${OUT%.png}.ppm"
