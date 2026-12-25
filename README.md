# 1C Studio

**RU.** Одна программа для работы с 1С:Предприятием: список баз и запуск 1С, релизы с releases.1c.ru,
конвертер cf/cfe/epf/erf ↔ XML ↔ EDT без платформы, чтение файловых баз .1CD без 1С и проверка кода BSL без Java.
Rust + egui, один исполняемый файл для Windows и Linux, окно на русском, английском и узбекском.

**EN.** One program for 1C:Enterprise work: infobase list and launching 1C, releases from releases.1c.ru,
a cf/cfe/epf/erf ↔ XML ↔ EDT converter that needs no platform, reading .1CD file infobases without 1C and BSL code
checks without Java. Rust + egui, one executable for Windows and Linux, UI in Russian, English and Uzbek.

## Главное (RU)

Замеры 24–25.12.2026: медиана 3 прогонов, AMD Ryzen 7 7840HS (16 потоков), Linux. Все числа и условия — [docs/comparison.html](docs/comparison.html).

- **Платформа 1С не нужна.** Конвертация, чтение баз и проверка кода работают без 1С, лицензии и Java. Программа — один файл около 40 МБ, а 1C:EDT вместе с JDK занимает 7,4 ГБ.
- **EDT → cf/cfe/epf одним шагом, без промежуточного XML.** На малой конфигурации — 0,7 с, а у 1cedtcli + ibcmd через XML — 19,6 с (в 28 раз быстрее).
- **EDT → XML в 32 раза быстрее 1C:EDT** на большой конфигурации: 6,1 с против 196 с, памяти 0,9 ГБ против 5,3 ГБ. В обратную сторону (XML → EDT) — 15,1 с против 22,9 с.
- **Проверка кода BSL в 20 раз быстрее BSL Language Server** на расширении: 0,5 с против 9,9 с, памяти 234 МБ против 1,9 ГБ. На большой конфигурации (8 474 модуля) — 41 с против 81 с, памяти 1,3 ГБ против 4,9 ГБ.
- **Все 197 правил BSL LS**, на его тестовых примерах результат совпадает в 145 из 145. Сверх них — строгие типы, советы стандартов 1С и проверки метаданных.
- **cf → XML там, где ibcmd падает.** Большая конфигурация — 14,3 с на всех ядрах. ibcmd 8.3.25 на всех ядрах завершается с «Ошибка формата потока», в один поток тратит 63 с (у нас в один поток — 52 с).
- **Чтение без 1С:** файловые базы .1CD, выгрузки .dt вместе с данными (все 321 544 строки демо-шаблона проверяются за 6 с), табличные документы .mxl, журнал регистрации.
- **Редактор как в 1C:EDT:** модули с подсказками и F1 по справке установленной платформы, редактор форм, конструктор запроса, новые и заимствованные объекты, Git. Сборка — по Ctrl+B, обработка собирается за 0,5 с.
- **Один исполняемый файл на Rust** для Linux и Windows, окно на русском, английском и узбекском.

**Где не быстрее:**
- Большая конфигурация cf → XML в один поток: по времени теперь быстрее (52 с против 63 с у ibcmd 8.3.25), но памяти
  берёт больше: 0,91 ГБ против 0,73 ГБ.
- Сборка большой .cf (XML → cf) — 2,0 ГБ памяти на всех ядрах (в один поток 1,5 ГБ); было 5–7 ГБ до 0.16.17. ibcmd на
  этих данных .cf не собрал, сравнить не с чем.

**Оговорка о сравнении с ibcmd 8.5.4.** Это не наш недостаток, а особенность ibcmd: при каждом запуске он около 43 с ищет лицензию (замер — запуск ibcmd без работы: 42–46 с, процессорного времени 1,4–1,8 с). Поэтому, например, в XML → cfe (0,7 с против 42,7 с) почти вся разница — этот поиск; в таблице замера есть столбец «без поиска лицензии». Основное сравнение по большой конфигурации — с ibcmd 8.3.25, который лицензию так не ищет.

## Top benefits (EN)

Measured on 24–25.12.2026: median of 3 runs, AMD Ryzen 7 7840HS (16 threads), Linux. All numbers and conditions are in [docs/comparison.html](docs/comparison.html).

- **No 1C platform needed.** Converting, reading infobases and checking code work without 1C, a licence or Java. The program is one file of about 40 MB; 1C:EDT with its JDK takes 7.4 GB.
- **EDT → cf/cfe/epf in one step, with no XML in between.** A small configuration builds in 0.7 s; 1cedtcli + ibcmd through XML take 19.6 s (28× faster).
- **EDT → XML 32× faster than 1C:EDT** on a large configuration: 6.1 s vs 196 s, 0.9 GB of memory vs 5.3 GB. The other way (XML → EDT): 15.1 s vs 22.9 s.
- **BSL code checks 20× faster than BSL Language Server** on an extension: 0.5 s vs 9.9 s, 234 MB of memory vs 1.9 GB. On a large configuration (8,474 modules): 41 s vs 81 s, 1.3 GB vs 4.9 GB.
- **All 197 BSL LS rules.** On its own test samples the results match in 145 of 145 tests. On top of them: strict types, 1C coding-standard tips and metadata checks.
- **cf → XML where ibcmd fails.** A large configuration takes 14.3 s on all cores. ibcmd 8.3.25 stops with "stream format error" on all cores and takes 63 s on one thread (ours: 52 s).
- **Reads files without 1C:** .1CD file infobases, .dt dumps with their data (all 321,544 rows of the demo template check in 6 s), .mxl spreadsheets and the event log.
- **An editor like 1C:EDT:** modules with completion and F1 help from the installed platform, a form editor, a query builder, new and adopted objects, and Git. Ctrl+B builds a data processor in 0.5 s.
- **One Rust executable** for Linux and Windows. The UI is in Russian, English and Uzbek.

**Where it is not faster:**
- On a large configuration, cf → XML on one thread is now faster (52 s vs 63 s for ibcmd 8.3.25) but uses more memory:
  0.91 GB vs 0.73 GB.
- Building a large .cf (XML → cf) takes 2.0 GB of memory on all cores (1.5 GB on one thread); before 0.16.17 it was
  5–7 GB. ibcmd did not build a .cf from this data, so there is nothing to compare with.

**A note on comparisons with ibcmd 8.5.4.** This is ibcmd's own behaviour, not ours: on every start it spends about 43 s looking for a licence (measured: ibcmd started with no work takes 42–46 s, with 1.4–1.8 s of CPU). So in XML → cfe (0.7 s vs 42.7 s), for example, almost all the gap is that lookup; the comparison table has a "without the licence lookup" column. The main comparison on the large configuration is against ibcmd 8.3.25, which does no such lookup.

## Скриншоты / Screenshots

| | |
|---|---|
| ![Базы](docs/screenshots/bases.png) | ![Чтение базы](docs/screenshots/reader.png) |
| ![Конвертация](docs/screenshots/convert.png) | ![Проверка кода](docs/screenshots/check.png) |

Все разделы и руководство пользователя — [docs/](docs/README.md) ([RU](docs/guide-ru.md) · [EN](docs/guide-en.md) · [UZ](docs/guide-uz.md)).

## Загрузка / Download

Готовые файлы — на странице [Releases](../../releases): `1C_Studio-*` — окно, `1C_Studio_cli-*` — командная строка;
Linux (x86-64, ARM64: .deb, .rpm, AppImage, Arch PKGBUILD, Flatpak, статический CLI), Windows (x64, ARM64), macOS (Apple silicon, Intel), Nix. Какой файл для какой системы — [docs/platforms.md](docs/platforms.md). Контрольные суммы — `SHA256SUMS`.

## Окно

```sh
1C_Studio                                  # окно; раздел, тема и язык — как в прошлый раз
1C_Studio --section bases|releases|convert|reader|editor|check|guide|settings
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
| Чтение файлов | выгрузки .dt (таблицы и записи), табличные документы .mxl, журнал регистрации |
| Редактор | проекты XML и EDT: модули с подсказками, формы (свойства, перетаскивание), конструктор запроса, реквизиты, новые и заимствованные объекты, git (изменения, фиксация), сборка cf/cfe/epf без 1С — [docs/editor.md](docs/editor.md) |
| Проверка кода | проверка BSL без Java: все 197 правил BSL Language Server, советы стандартов, строгие типы, список замечаний с фильтрами, щелчок — модуль на строке |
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

Схема — [docs/architecture.html](docs/architecture.html). Сравнение скорости с ibcmd, 1C:EDT и BSL LS — [docs/comparison.html](docs/comparison.html).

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
