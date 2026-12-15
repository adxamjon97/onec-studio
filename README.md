# 1C Studio

**RU.** Одна программа для работы с 1С:Предприятием: список баз и запуск 1С, релизы с releases.1c.ru,
конвертер cf/cfe/epf/erf ↔ XML ↔ EDT без платформы, чтение файловых баз .1CD без 1С и проверка кода BSL без Java.
Rust + egui, один исполняемый файл для Windows и Linux, окно на русском, английском и узбекском.

**EN.** One program for 1C:Enterprise work: infobase list and launching 1C, releases from releases.1c.ru,
a cf/cfe/epf/erf ↔ XML ↔ EDT converter that needs no platform, reading .1CD file infobases without 1C and BSL code
checks without Java. Rust + egui, one executable for Windows and Linux, UI in Russian, English and Uzbek.

## Скриншоты / Screenshots

| | |
|---|---|
| ![Базы](docs/screenshots/bases.png) | ![Чтение базы](docs/screenshots/reader.png) |
| ![Конвертация](docs/screenshots/convert.png) | ![Проверка кода](docs/screenshots/check.png) |

Все разделы и руководство пользователя — [docs/](docs/README.md) ([RU](docs/guide-ru.md) · [EN](docs/guide-en.md) · [UZ](docs/guide-uz.md)).

## Загрузка / Download

Готовые файлы — на странице [Releases](../../releases): `1C_Studio-*` — окно, `1C_Studio_cli-*` — командная строка;
Linux x86-64 (glibc 2.31+: Ubuntu 20.04+, Debian 11+) и Windows x86-64. Контрольные суммы — `SHA256SUMS`.

## Окно

```sh
1C_Studio                                  # окно; раздел, тема и язык — как в прошлый раз
1C_Studio --section bases|releases|convert|reader|check|guide|settings
1C_Studio база/1Cv8.1CD [--table CONFIG]   # сразу «Чтение базы» с этим файлом
1C_Studio обработка.epf | выгрузка/ | проект-edt/   # .cf/.cfe/.epf/.erf, выгрузка XML, проект EDT
1C_Studio --theme liquid_glass:light       # тема на этот запуск (иначе — «Тема»)
1C_Studio <команда> …                      # без окна: то же, что 1C_Studio_cli <команда>
```

| Раздел | Что умеет |
|---|---|
| Базы | список баз по группам, поиск, платформа, 1С:Предприятие / Тонкий клиент / Конфигуратор / 1C:EDT (рабочая область базы запоминается), новая база, убрать из списка, размер и формат файла, сведения о конфигурации (ibcmd), открыть в «Чтение базы» |
| Загрузка | вход, каталог деревом (вид → семейство → продукт → версии), отметки «установлена / скачана / новее», файлы версии, загрузка с докачкой и остановкой, установка конфигурации в шаблоны, библиотеки |
| Конвертация | направление карточками «Из чего» → «Во что», распаковка и сборка, ход и вывод, «Остановить» |
| Чтение базы | .1CD (таблицы, записи, код, .cf), а также .cf/.cfe/.epf/.erf, выгрузка XML и проект EDT; дерево как в конфигураторе (роли, подсистемы…), отбор по подсистеме, свёртка методов, проверка своими правилами |
| Проверка кода | проверка BSL без Java, список замечаний с фильтрами, щелчок — модуль на строке |
| Руководство | как пользоваться каждым разделом, на языке окна |
| Настройки | язык, тема, запуск 1С, базы и платформы, редактор кода Reader, релизы, переносной режим |

Долгая работа (сайт, загрузка, установка, конвертация, проверка, чтение базы) идёт в фоне: окно не замирает,
у каждой — ход и «Остановить». Конвертация и проверка — дочерний процесс `1C_Studio convert|check …`.
Настройки окна: `~/.config/1C_Studio/settings.json` (Windows — `%APPDATA%\1C_Studio`; переносной режим —
`data/1C_Studio` рядом с программой; `STUDIO_CONFIG` — другая папка). Данные релизов — папка 1C_Loader,
настройки «Чтения базы» — `<папка>/reader` .

## Команды

```sh
1C_Studio_cli --help
1C_Studio_cli base list                         # базы из ibases.v8i и платформа каждой
1C_Studio_cli base run "Бухгалтерия" --designer # запуск 1С
1C_Studio_cli release local                     # что установлено: платформы, EDT, шаблоны
1C_Studio_cli release releases Platform83       # версии с releases.1c.ru (нужна своя учётная запись)
1C_Studio_cli convert xml2epf ПАПКА x.epf       # конвертер
1C_Studio_cli check ПАПКА_ИЛИ_ФАЙЛ.bsl          # проверка BSL без Java
1C_Studio_cli read tables база.1CD --names      # чтение .1CD без 1С
1C_Studio_cli mcp                               # MCP-сервер для ИИ-агентов (stdio)
```

## Сборка и тесты / Build and test

```sh
cargo build --release -p onec-studio -p onec-studio-cli -p onec-convert --bins   # 1C_Studio, 1C_Studio_cli, edtconv
scripts/test.sh                       # cargo test --workspace: без 1С и без сети (сайт 1С заменяет onec-releases-mock)
scripts/gui-run.sh ПАПКА [сценарий]   # окно в Xvfb и снимки
scripts/release.sh                    # dist/: Linux и Windows в контейнерах (docker или podman), SHA256SUMS
```

Rust 1.85+ (edition 2024). Linux: нужны библиотеки X11/Wayland и OpenGL (`libxkbcommon-x11-0`, `libgl1`).

## Устройство / Layout

Схема — [docs/architecture.html](docs/architecture.html).

| Крейт | Что делает |
|---|---|
| `onec-core` | список баз, платформы, 1C:EDT, рабочие области EDT, папки 1С, запуск 1С, сведения о базе |
| `onec-releases`, `onec-releases-mock` | releases.1c.ru: вход, каталог, загрузки, установка шаблонов `.efd`; заглушка сайта для тестов |
| `onec-convert`, `bsl-check`, `xml-macro` | конвертер и проверка BSL без 1С |
| `onec-1cd` | чтение .1CD (только чтение) |
| `onec-mcp`, `onec-runner`, `onec-check` | MCP, запуск программ 1С, BSL LS |
| `onec-reader-ui` | раздел «Чтение базы», языки окна (`i18n`) и виджеты |
| `apps/onec-studio`, `apps/onec-studio-cli` | окно `1C_Studio` и `1C_Studio_cli` |
| `third_party/ui-kit` | стили окна (ui-kit 0.2.0, MIT) |

Безопасность: в базы 1С ничего не пишется; `ibases.v8i` меняется только по команде (с `.bak`); пароль портала —
в хранилище ОС; пароль из строки соединения базы не читается.

## Лицензия / License

MIT (`LICENSE`); части под другими лицензиями — в [NOTICE.md](NOTICE.md) (`bsl-check` — LGPL-3.0-or-later).
1С и 1С:Предприятие — товарные знаки ООО «1С»; проект с фирмой «1С» не связан.
