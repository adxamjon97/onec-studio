# Тестовые среды 1C_Studio: Windows 11 и Linux с 1С

Воспроизводимые среды для проверки 1C_Studio вместе с настоящей платформой 1С. Без ручных шагов:
`prepare.sh` → `up.sh`. Ничего из домашней папки владельца не монтируется; `~/.1cv8*`, файлы `.lic` и
`location.cfg` владельца не копируются. Всё рабочее — в `tmp/testenv/`, итоги — в
`reports/1C_Studio/portability/`.

> Запуск сред (виртуальная Windows, установка и запуск 1С) — только по прямому «можно» владельца.

## Дистрибутивы 1С — только локальные, без скачивания

`ONEC_DISTR` (по умолчанию `/opt/1C/distr`):

| Среда | Файл | Лицензия |
|---|---|---|
| Windows 8.3.25 | `windows64full_8_3_25_1394.rar` | нужна для запуска клиента; без неё — проверка до окна лицензии |
| Windows 8.5.1 | `windows64full_8_5_1_1150.rar` | то же |
| Linux 8.5.4 (учебная) | `setup-training-8.5.4.2072-x86_64.run` | не нужна (учебная версия) |
| Linux 8.3.27 (учебная) | `training64_8_3_27_1688/setup-training-8.3.27.1688-x86_64.run` | не нужна |

Лицензии владельца в среды не попадают. Если для шага нужна лицензия, шаг помечается «нужна лицензия»
и тест идёт дальше.

## Windows 11 (`win11/`)

- Основа — `dockurr/windows` (Windows 11 LTSC, ознакомительная, от Microsoft), установка Windows без участия человека.
- `oem/install.bat` выполняется Windows в конце установки: тихо ставит 1С (`msiexec /qn`, клиенты и конфигуратор,
  без сервера), затем `win-test.ps1` из общей папки `\\host.lan\Data`.
- Тест: CLI (версия, xml2cf/cf2xml/xml2edt/edt2cf, проверка кода, round trip demo), окно 1C_Studio (снимок),
  создание временной файловой базы (`1cv8 CREATEINFOBASE`), запуск тонкого клиента и конфигуратора со снимками.
  Результаты — `\\host.lan\Data\results` (= `tmp/testenv/win11/data/results`).
- Экран — только `http://127.0.0.1:8006` (веб-VNC) и RDP `127.0.0.1:3389`.

```bash
tools/testenv/prepare.sh win 8.3.25.1394   # распаковка дистрибутива, exe из dist, примеры
tools/testenv/up.sh win                     # podman/docker compose up, ждёт results/done.txt
```

## Linux (`linux/`)

`Containerfile`: Debian 12 + учебная платформа из локального `.run` (`--mode unattended`), Xvfb, отдельный HOME.
Тест (`linux-1c-test.sh`): CLI, окно 1C_Studio (тёмная тема, снимок), временная файловая база через `ibcmd`,
запуск тонкого клиента и конфигуратора из 1C_Studio со снимками.

```bash
tools/testenv/prepare.sh linux 8.5.4.2072
tools/testenv/up.sh linux 8.5.4.2072
```

## Заметки по прогонам (12.12.2026)

- Windows: dockur `LANGUAGE: English` + `REGION/KEYBOARD: ru-RU` (русского LTSC eval нет — установка вставала на выборе
  языка). Сеть хоста без tun — `NETWORK: slirp`; общая папка `\\host.lan\Data` работает.
- Если OEM-шаг не запустился: `win11/keys.py` набирает в Windows через монитор QEMU (Win+R → `cmd /k
  \\host.lan\Data\go.bat`), раскладку переключить `keys.py key alt-shift`; снимок экрана — `win11/screen.sh`.
- Повтор без переустановки: положить `rerun.ps1` в `data/` — его выполнит наблюдатель, запущенный win-test.ps1.
- 1С на Windows без лицензии: клиент и Конфигуратор доходят до окна «Лицензия не обнаружена» — по нему видно
  тёмный вид. Лицензии владельца в контейнеры не копируются.
- Linux: учебная платформа ставится в /opt/1cv8t (программы с `t`, без ibcmd; база — `1cv8t CREATEINFOBASE`).

## Dockerfile Windows 11 + 1С (`win11/Dockerfile`)

Образ `studio-win11` — это dockur с нашим OEM-шагом и настройками (`docker build -t studio-win11 tools/testenv/win11`;
compose собирает его сам). Windows нельзя поставить во время `docker build` (это QEMU/KVM), поэтому Windows и 1С
ставятся при первом запуске: `oem/install.bat` тихо ставит 1С из локальных дистрибутивов (`prepare.sh win <версия>`).
Потом диск в `storage/` уже готов, и `docker start studio-win11` поднимает Windows с 1С за 1–2 минуты.
Память — 4 ГБ (`RAM_SIZE`; было 6 ГБ, владелец 13.12.2026): Windows 11 LTSC и 1С на ней этого хватает.
