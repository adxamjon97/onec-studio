#!/usr/bin/env bash
# Только скачивание и подготовка образа Windows в /storage (сеть хоста, без web/VNC/samba и без запуска Windows):
# нужно, когда у контейнеров нет выхода в интернет. Потом — обычный запуск в сети Docker (порты на 127.0.0.1).
set -Eeuo pipefail
: "${APP:="Windows"}"; : "${PLATFORM:="x64"}"; : "${BOOT_MODE:="windows"}"; : "${SUPPORT:="https://github.com/dockur/windows"}"
cd /run
. start.sh; . utils.sh; . init.sh; . memory.sh
. download.sh; . define.sh; . mido.sh; . answer.sh; . batch.sh; . sif.sh; . legacy.sh; . image.sh
. install.sh
echo "FETCH-DONE"; ls -la /storage
