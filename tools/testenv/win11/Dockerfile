# Windows 11 LTSC с 1С: образ dockur (Windows в QEMU/KVM) + наш OEM-шаг.
# Windows и 1С ставятся при первом запуске (Windows нельзя поставить во время `docker build`): последний шаг
# установки Windows — oem/install.bat, он тихо ставит 1С из \\host.lan\Data\1c\<версия> (prepare.sh win <версия>
# распаковывает туда локальные дистрибутивы) и запускает проверку 1C_Studio. Дальше диск /storage уже готов:
# повторный запуск — 1–2 минуты, без переустановки.
#   docker build -t studio-win11 tools/testenv/win11
#   docker run -d --name studio-win11 --device /dev/kvm --device /dev/net/tun --cap-add NET_ADMIN \
#     -p 127.0.0.1:8006:8006 -v <testenv>/win11/storage:/storage -v <testenv>/win11/data:/data studio-win11
FROM ghcr.io/dockur/windows:latest
COPY oem /oem
ENV VERSION=11l RAM_SIZE=4G CPU_CORES=4 DISK_SIZE=48G LANGUAGE=English REGION=ru-RU KEYBOARD=ru-RU NETWORK=slirp
