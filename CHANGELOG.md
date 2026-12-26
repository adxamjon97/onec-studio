# CHANGELOG — 1Studio

## 0.19.0 — 26.12.2026

- **Release tree in «Загрузки» draws only the rows in sight**: the open tree is one list of rows kept until the catalog,
  the search or the open groups change; with 3 000 products and 1 000 versions no frame after start is over 8 ms. A
  product chosen from outside (`--product`, «Установить платформу») is scrolled into view. The search field's «×» no
  longer covers the next button (the shared search field leaves room for itself).
- **ibases.v8i and the MCP workspaces written under a lock**: race tests lost 108 of 181 bases and 195 of 300
  workspaces with three processes; now each change takes a lock, re-reads the file and writes through its own temp
  name (1C's own launcher does not take our lock). The list keeps its BOM and line breaks.
- **Check window: subsystem filter** (ST-21): the check report lists the configuration's subsystems (XML dump and
  EDT, nested ones too) and each module's subsystems; «Subsystem: all ▾» next to the rule picker, with a filter chip. A
  subsystem includes its nested ones; old reports still open.
- **Strict typing, further** (ST-29): form properties without `ЭтаФорма.`, temporary tables of a query batch,
  `ОБЪЕДИНИТЬ`, and query text built from variables in one method. On a large configuration: 98 new findings, all
  checked true; on the extension none new. Fixed on the way: a select list starting with a string, `ИТОГИ` columns,
  a variable passed to a method of the module that assigns it.
- **Window speed** (ST-24): the editor keeps its coloured text instead of making it every frame (scrolling 6 800 lines:
  worst frame 30 → 9 ms), «Magic» aligns in the background, the base list no longer looks at the disk for every row
  every frame (1 000 bases: search 22 → 10 ms). `scripts/frames-test.sh` runs the window on large synthetic data in a
  container and fails on a frame over 50 ms.
- **Settings written safely by the window and the CLI together**: a test showed 341 of 450 changes lost when three
  processes saved the release settings; now every write takes a file lock, re-reads the file and uses its own temp
  name (also the window's settings, the Reader's settings and the first-start move of the folder).
- xml2edt no longer writes `<width>0</width>` for a chart field, as EDT exports it.
- Docs: architecture decisions 0001–0005 restored in `docs/adr`; `onec-reader-ui` on the architecture page.
- **«Проверка кода» as in the approved mockup** (ST-21): three counters that filter (errors, warnings, style and
  hints); three tabs of one filter: «By rule» (opens first: rule, severity, findings, share, modules; export to JSON),
  «By module», and the findings grouped by module in pages of 200 (100/500) with numbered page buttons; a rule picker,
  filter chips with «Reset all»; the module on the right at the line of the finding, with BSL colours, and F8 /
  Shift+F8 to the next / previous finding. The report (165 MB, 387 000 findings on a large configuration, 0.9 s to read)
  is read and filtered off the window's thread: a filter 9 ms, a search 25 ms, the window keeps its frame rate. Findings
  of a module are by line.
- cf → XML of a large configuration in one thread: peak memory 0.87–1.03 → 0.72 GB (ibcmd 0.73 GB), the same files
  (ST-38c). The file is mapped to find its streams instead of read whole, and a binary template (drivers of 30–100 MB)
  is decoded straight from its stream instead of through four copies of itself.
- **One MCP server** (ST-6): `1studio-cli mcp` now has 32 tools instead of 15. New: the converter (`convert`,
  `list_conversions`, check rules), reading `.1CD` (info, tables, schema, rows, modules, integrity, save `.cf`, export a
  table to `.csv`/`.xlsx`) and releases from the local cache (products, versions, files, what is installed). New tools
  only read, or write a new file at an absolute path the caller gives; they never overwrite, start 1C or go online. The
  BSL LS wrapper (`onec-check`) is now a module of `onec-mcp`.
- **Chart settings in 8.5 as the platform writes them**: record 75 instead of 73 (the 8.5 demo: one chart byte for byte,
  two differ only in a hidden series colour). 8.3 keeps 73: no platform sample of 8.3 with a chart.
- **EDT → cf/cfe as EDT exports it** (ST-33): form events sorted by id like the platform; no extra
  `AllowGettingCurrentRowURL` in an extension with compatibility 8.3.16; `Width 0` of a chart field; an extension's own
  subsystem picture is not transparent unless it has a transparent pixel. An extension built from EDT now matches the
  platform's .cfe in all forms and the subsystem.
  An EDT project made by an older version with `.xml-keep` may show `xml-keep-stale` for a borrowed form: run xml2edt
  again with this version.
- **Modules of a .1CD faster** (ST-20): the module list no longer makes the module texts, unpacking and the method
  index run on several threads, and the list and methods are cached per base file (used only while its path, size and
  time match). On a 5 GB base with 8 671 modules: `read modules` 7.3 → 4.0 s, 0.3 s from the cache; the window's list
  3.6 → 1.2 s and method index 7.0 → 0.9 s. The output is byte for byte the same.
  The window shows the module list before the object names are read (uuids first, names a moment later, the
  selection and open modules following): with the cache 0.015 s instead of 3–4 s, without it 3 s instead of 5–7 s.
  The cache folder cleans itself: files of bases that are gone, files unused for 30 days, and the oldest over 256 MB.
- **Strict typing, wider** (ST-29): form modules know the form's attributes and items (`Form.xml`, EDT `Form.form`),
  query results know their column types from the metadata (with `Null` for outer joins), and the platform list grows
  from 37 to 56 types, 185 to 778 members and 108 to 173 functions, with English names. Fewer false findings
  (`ЧтениеJSON.ОткрытьПоток`, English code, multi-line types in descriptions, hierarchical reference methods).

## 0.18.0 — 25.12.2026

- **One folder for everything** (ST-8): settings, data of releases and the cache now live in one `1studio` folder
  (`~/.config/1studio`, `%APPDATA%\1studio`, `~/Library/Application Support/1studio`; portable: `data/1studio` next to
  the program; `STUDIO_CONFIG` overrides it). The old folders of 1C Studio, the Loader, the Launcher cache, the Reader and
  the Converter are copied once on the first start; the old files stay where they were. Passwords in the system keyring
  keep their name.
- **MCP checks BSL without Java** (ST-9): `check_code` and `get_complexity` of `1studio-cli mcp` use the built-in checker,
  the same as `1studio-cli check`; BSL Language Server only on request (`bsl_ls: true`). On the test configuration the
  built-in checker finds 97 of the 99 BSL LS findings (only `DeprecatedMethodCall` is missing). `check --bsl-ls` no longer
  reports a finding twice when both engines find it.
- **Chart and planner settings of form attributes** (ED-8e): cf → XML and XML → cf now keep them; all 918 files of the
  8.5 demo match the platform's own dump (was 916). A plain chart (not Gantt) builds again.
- Uzbek documentation in the new Latin alphabet, as the window already is: Ş Ç Ö Ğ instead of Sh Ch Oʻ Gʻ
  (`README.uz.md`, `docs/uz/`); the language links read «Özbekça». Button names in the Uzbek docs match the window
  («Baza öqiş», «＋ yaratmoq», «Faylni qaytarmoq», «Modulga qöymoq»).
- Windows tests fixed (settings written as JSON with escaped paths, Unix-only command-line text
  tests); `PKGBUILD-1studio-bin` is listed in `SHA256SUMS`.

## 0.17.2 — 25.12.2026

Fixes of the 0.17.1 release run (no 0.17.1 release files were published):
- Static command line for Linux ARM64: C code is built with `-mno-outline-atomics`; GCC's atomics helpers
  (`__aarch64_ldadd4_sync`) are not in the static musl link.
- macOS Intel is built on its own Intel runner (`macos-15-intel`); the second Apple silicon job that cross-compiled
  it got no free machine twice.
- Windows tests (CI): tests of Linux behaviour (library preload, NVIDIA EGL, platform folders without `.exe`, extra
  Linux libraries) run on Unix only; the dark-look tests expect the Windows `v8dark.dll` and `V8DARK_DLL`; the EDT
  recent-workspaces test writes paths escaped as Eclipse does. CI runs every test suite (`--no-fail-fast`).

## 0.17.1 — 25.12.2026

Fixes of the first GitHub Actions run of 0.17.0 (no 0.17.0 release files were published):
- Windows `.msi`: the licence and the notice are now separate components (WiX 5 refused a component of two files
  with an automatic GUID).
- Static command line for Linux ARM64: built in an Alpine container started by `docker run`; GitHub runs no
  JavaScript actions inside Alpine on ARM runners.
- Nix: links SQLite of the system (`pkgs.sqlite`).
- Windows tests: `edtconv` help shows `edtconv`, not `edtconv.exe`; test files are checked out without line-ending
  conversion (`.gitattributes`).

## 0.17.0 — 25.12.2026

- **1C Studio is now called 1Studio.** The programs are `1studio` (window) and `1studio-cli`; packages `1studio`
  (.deb, .rpm) and `1studio-bin` (Arch); Flatpak and macOS id `io.github.adxamjon97.OneStudio`; the Windows installer
  «1Studio» keeps its UpgradeCode, so 0.16.x upgrades in place. The repository is github.com/adxamjon97/1studio
  (the old address redirects). Old tags and releases stay as they were.
- Settings: on the first start the `1C_Studio` folder (`~/.config`, `%APPDATA%`, portable `data/`) is copied to
  `1studio`; the old folder stays as a backup, and the `1C_Studio.portable` marker is still recognised.
- New «1S» mark: a 1 and an S made of three layers (indigo and turquoise) with the «1Studio» wordmark in Geist —
  app icons, Windows `.ico`, Linux icons and the sidebar of the window.
- Code: the apps are `apps/1studio` and `apps/1studio-cli` (crates `onestudio`, `onestudio-cli` — a crate name cannot
  start with a digit). The `onec-*` libraries (about 1C, not the product), `edtconv` and `bsl-check` keep their names.
- Faster cf → XML on one thread (65.6 → 52.4 s on a large configuration) and a large .cf built in 2.0 GB instead of
  6.5 GB (from 0.16.17).

## 0.16.18 — 25.12.2026

- Releases are built and published by GitHub Actions: pushing a tag `v*` builds every platform and creates the
  release with all files, `SHA256SUMS` and this file's section (`.github/workflows/release.yml`, `build.yml`).
  Files: Linux x86_64/aarch64 — window and command line, `.tar.gz`, `.deb`, `.rpm`, AppImage, a static (musl)
  command line, Flatpak bundle, Arch package `.pkg.tar.zst` and `PKGBUILD`; Windows x64/ARM64 — `.msi`, `.exe`, `.zip`;
  macOS Apple silicon/Intel — `.dmg`, `.tar.gz`; SBOM (CycloneDX) of the window and the command line. Signing (Apple notarization, Authenticode) runs once the repository has the certificates.
  Which file for which system — `docs/en/platforms.md` (also `docs/ru`, `docs/uz`).
- CI on every push and pull request: Linux, Windows, macOS (clippy errors, all tests) and Nix (`nix build`).
  Windows CI no longer fails on the long paths of the tree-sitter-bsl git dependency.
- New logo (code brackets with converter arrows, light and dark) — the app icon on every system, `.ico`, Linux icons.
  README in English, Russian and Uzbek (`README.md`, `README.ru.md`, `README.uz.md`) with the logo and a screenshot;
  documentation per language in `docs/en`, `docs/ru`, `docs/uz`.
- Nix: `flake.nix` (`nix run github:adxamjon97/onec-studio`, `#cli`, `nix develop`) and `default.nix`.
- Linux build image: Debian 11 packages now come from archive.debian.org (deb.debian.org answers 404 for them);
  `tools/runtime-libs/fetch.sh` also works on aarch64.

## 0.16.17 — 25.12.2026

- Сборка большой конфигурации (XML → cf, ST-38b): пик памяти 6,5 ГБ → 2,0 ГБ на всех ядрах (в один поток 5,0 → 1,5 ГБ),
  время 26,6 → 20,3 с. Выгрузка читается с диска по требованию (было: вся в памяти, 1,5 ГБ и 10 с чтения), каждый поток
  сжимается сразу, как собран, и несжатое освобождается; .cf пишется в файл по частям (`Container::write_to`, те же
  байты, что `serialize`); словари первого прохода общие для потоков (было 16 копий по 40 МБ); тяжёлые объекты не
  собираются все сразу; буфер сжатия ужимается до размера данных.
- cf → XML большой конфигурации (ST-38c): в один поток 65,6 → 52,4 с (ibcmd 8.3.25 — 63,1 с), на всех ядрах 17,8 → 14,3 с.
  По профилю 28 % времени уходило на копии деревьев форм: ячейка канонического вида записи читается без копии
  (`canon_text`), дети элемента не копируются для отложенной записи (Rc), поиск слова в запросе останавливается на
  первом, последний разобранный запрос динамического списка запоминается.
- Выход прежний: все 35 624 файла выгрузки и собранный .cf совпадают байт в байт (в .cf — кроме потока `versions`,
  он случайный при каждой сборке). Замер — медиана 3 прогонов старой и новой версии по очереди, шум 3–14 %.

## 0.16.16 — 24.12.2026

- Выгрузка `.dt` с данными (ST-39b): строки справочников, документов, регистров и табличных частей читаются по
  полям. Разобрано на шаблоне 1С (выгрузка демобазы из каталога шаблонов: 6 128 таблиц, 321 544 строки — все по
  описанию полей) и на копии тестовой базы (5 646 строк; значения сверены с самой базой .1CD — совпали в 407 из 409
  таблиц, в 2 — версия строки, которой в .dt нет). Новое в формате: число с дробью (тег 0x16 и текст числа),
  отрицательные целые (0x0c/0x0e/0x10), флаг перед значением (`1` — значение, `0` — NULL), версия строки не пишется,
  составное поле — все его части (код типа, затем значение каждого типа), ссылка на любую таблицу (регистратор) —
  номер таблицы и ссылка, у табличной части — ссылка на владельца, разделитель и KeyField, которых нет в описании;
  пустая строка и строка из одного знака — числом, короткие двоичные данные — числом, пустая ссылка — 0.
- Ссылки в `.dt` показываются так же, как в .1CD (`_IDRRef`, 32 цифры), поэтому совпадают с «Чтением базы».
- `1C_Studio_cli read dt <файл> --shapes` — проверить строки всех таблиц по описанию полей за один проход (шаблон
  1С 610 МБ — 6 с).
- Сохранённый табличный документ `.mxl` (формат MOXCEL) проверен на 4 файлах 1С до 18 МБ: читается за 0,2 с.

## 0.16.15 — 24.12.2026

- `edtconv check` вместо java BSL Language Server (ST-40): все 197 диагностик BSL LS 1.0.7 есть в bsl-check
  (тесты на примерах BSL LS — 145 из 145), плюс свои. Читает `.bsl-language-server.json` (режим, вкл/выкл, параметры).
  На коде Ext с настройками Ext — 992 из 994 замечаний совпадают с BSL LS; оставшиеся 2 у нас верные
  (MissingReturnedValueDescription, UnusedLocalMethod). Новые группы: запросы на SDBL-грамматике (FullOuterJoinQuery,
  UnionAll, JoinWithSubQuery, LogicalOr…, QueryParseError, QueryToMissingMetadata, RefOveruse и др.), метаданные
  (ForbiddenMetadataName, ScheduledJobHandler, WrongHttpServiceHandler, WrongDataPathForFormElements, UnsafeFindByCode…),
  события и справка платформы 8.5.4 (EventHandlerInvalidSignature, AssignToReadOnlyProperty — data/platform/readonly.tsv,
  UnavailableMemberCall, UnknownMember — выкл. по умолчанию), Typo — русский словарь LanguageTool в сжатом виде
  (4,15 млн словоформ, 2,4 МБ, без сети; LGPL, см. NOTICE.md).
- Советы ИТС как правила: CompositeFieldDereference (поле через точку от составного типа; подсказка ВЫРАЗИТЬ/CAST),
  TempTableWithoutIndex, SingleRecordWithoutTop (ПЕРВЫЕ 1), SelectionLoopBreak (Если Выборка.Следующий()),
  ServerMethodWithoutContext (&НаСервереБезКонтекста), StringForExchange (XMLСтрока), GetObjectInLoop, LineWrapStd444
  (перенос строк по стандарту 444). Описания — `edtconv rules show`.
- Редактор: дополнение реквизитов после `ВЫРАЗИТЬ(... КАК Документ.X).` / `CAST(... AS Document.X).`; кнопка
  «УНИЧТОЖИТЬ» в конструкторе запроса — ставит `УНИЧТОЖИТЬ ВТ` после последнего использования каждой временной таблицы.
- Табличный документ отдельным окном (ST-39d): `onec_convert::sheet`, `1C_Studio_cli read mxl`, окно; проверено на
  404 макетах двух конфигураций. `.dt`: ссылки по имени (`read dt --refs`, окно).
- Скорость (`docs/comparison.html`, раздел «Честный замер 24.12.2026»; полная таблица — `docs/comparison-fair.html`):
  проверка кода — расширение 0,5 с против 9,9 с у BSL LS, большая конфигурация 41 с против 81 с (память 1,3 ГБ против
  4,9 ГБ); EDT → XML большой конфигурации 6,1 с против 196 с у 1C:EDT.

## 0.16.14 — 21.12.2026

- Окно журнала регистрации (ST-39a): «Чтение базы» открывает папку журнала (`1Cv8Log`), файл `.lgf/.lgp/.lgd` или папку
  базы, где есть только журнал. Отборы (даты, пользователь, событие, текст, важность), сводка (события, ошибки,
  предупреждения, пользователи, период), частые ошибки (щелчок — отбор по ним), активность по пользователям, события
  (новые сверху; щелчок — карточка события), выгрузка отобранного в CSV.
- Выгрузка информационной базы `.dt` без 1С (ST-39b): `1C_Studio_cli read dt <файл>` — состав (режим совместимости,
  папки конфигурации и их размер, пользователи, таблицы с числом строк); `--table <имя>` — строки таблицы;
  `--cf <файл.cf>` — конфигурация выгрузки в .cf (`--save` — конфигурация Конфигуратора). Окно: таблицы с именами 1С
  (из DBNames и конфигурации выгрузки), строки (первые 500), «Сохранить .cf», «Открыть конфигурацию» (как исходники).
  Читается потоком: в памяти только то, что показано. Библиотека — `onec_1cd::dt`. Проверено на своей выгрузке
  (`ibcmd infobase dump`): .cf из выгрузки → XML совпадает с исходной конфигурацией побайтно; строки данных — пока на
  служебных таблицах (выгрузки с данными справочников и документов нет). Тесты `reads_folders`, `splits_rows`, `dates`.

## 0.16.13 — 21.12.2026

- Журнал регистрации без 1С (ST-39a): `1C_Studio_cli read log <папка базы | 1Cv8Log | файл>` — сводка по важности,
  частые ошибки и предупреждения (одинаковое событие и текст — одна строка), активность по пользователям, события,
  последние записи; отбор `--from/--to/--level/--user/--event/--metadata/--text`, выгрузка `--csv` (Excel открывает как
  есть). Читает старый формат `1Cv8.lgf` + `*.lgp` и SQLite `1Cv8.lgd`. Библиотека — `onec_1cd::eventlog` (0.9.0).
  Сверка с `ibcmd eventlog export` на своей базе: из 10 событий 8 совпадают целиком, у 2 ibcmd не выводит комментарий,
  который в файле есть (мы его показываем). `.lgd` проверен только на файле, собранном в тесте (настоящего образца нет).
  Тесты `reads_the_text_log`, `filter_and_stats`, `dates`, `reads_sqlite_log`.

## 0.16.12 — 21.12.2026

- cf2xml (ST-38): пик памяти на большой конфигурации (.cf 568 МБ, 9 625 объектов) — 1,7–1,8 ГБ вместо 8,4 ГБ
  (ibcmd 8.5.4 — 2,1 ГБ), время то же (~18 с). Выгрузка побайтно та же. Что изменилось:
  - потоки .cf не читаются в память: из файла берётся оглавление, поток читается с диска, когда он нужен объекту,
    и распаковывается тогда же (`Container::places_any`, `Src::open`);
  - файлы объекта пишутся на диск сразу после него, а не в конце; разобранные деревья забываются после объекта;
  - схема таблиц для запросов форм строится одна на все потоки (была своя в каждом, ~100 МБ);
  - кэш регулярных выражений из имён запросов ограничен 512 записями;
  - 8 потоков по умолчанию (8 и 16 — одно время, у 16 больше памяти); распределитель памяти — mimalloc (Linux, glibc).
- Новые переменные окружения: `EDTCONV_THREADS=n` — число потоков всех параллельных шагов (1 — один поток, для
  честного сравнения); `EDTCONV_HEAVY_MB` (128) — сколько сжатых данных объектов обрабатывается одновременно.
- Тест `places_point_at_the_same_bytes`.

## 0.16.11 — 21.12.2026

- xml2cf (ST-37): ещё три отличия табличного документа 8.3 (поток версии 9) от записи платформы. ibcmd 8.5.4
  загружал такой .cf, но не выгружал макет («Ошибка формата потока»):
  - картинка-ссылка и пустая картинка — 9 полей, как у платформы (было 10); своя картинка — 10;
  - текст рисунка (примечание, надпись) — без «0» в конце, как и текст ячейки в 0.16.10;
  - пустая диаграмма — с ещё одним пустым полем в конце записи настроек.
  Итог: наш .cf большой конфигурации ibcmd 8.5.4 загружает и выгружает целиком без ошибок (35 625 файлов).
  Тесты `empty_picture_by_format`, `text_cell_tail_follows_version`, `empty_chart_of_8_3_ends_with_an_empty_item`.

## 0.16.10 — 21.12.2026

- xml2cf (ST-37): табличный документ 8.3 (версия 9) — ячейка с текстом без лишнего «0» в конце (он есть только в 8.5).
  С ним ibcmd 8.5.4 загружал .cf, но не мог выгрузить такой макет в XML («Ошибка формата потока»); в большой
  конфигурации — 16 общих макетов. Тест `text_cell_tail_follows_version`.
- `edtconv unpack`: cf, сохранённый 8.5.4 (заглушка + 64-битный контейнер), распаковывается целиком.

## 0.16.9 — 21.12.2026

- cf2xml (ST-35): ibcmd 8.5.4 принимает нашу выгрузку большой конфигурации так же, как выгрузку платформы (из 74 ошибок
  остались 3, они есть и у платформы). Команды: у списка над виртуальной таблицей регистра нет Copy/Create/Delete и
  команд иерархии; таблица без данных не пишет набор команд; CheckAll/UncheckAll — только у списка значений;
  OutputList поля надписи — кодом. «~»: Recorder регистра сведений, стандартные поля списка, чей запрос только
  заполняет временные таблицы, ЭтоГруппа при `НЕОПРЕДЕЛЕНО КАК Ссылка`. Тест
  `temp_table_only_query_leaves_standard_fields_unavailable`.

## 0.16.8 — 21.12.2026

- cf2xml (ST-34): поле динамического списка со своим запросом, которого запрос не выбирает, — с «~», как у платформы:
  измерение главной таблицы-регистра, названное только в ГДЕ (`~СписокКОформлению.Документ`), и `Posted` журнала без
  «Проведен» в запросе (`~СозданныеДокументы.Posted`). Без «~» ibcmd 8.5.4 отказывался загружать выгрузку
  («Неверный путь к данным»). Большая конфигурация: 14 форм ближе к выгрузке платформы, хуже — ни одной. Тест
  `unselected_main_table_field_keeps_tilde`.
- Окно (ST-23): ползунок «Размер шрифта» в настройках редактора — с заливкой до ручки (ползунок ui-kit), ручка на месте.

## 0.16.7 — 21.12.2026

Свойства форм 8.5 (ED-8d): выгрузка демо-конфигурации 8.5.1 совпадает с выгрузкой платформы в 916 файлах из 918
(было 910), круг xml → cf → xml — 915 (было 910).
- cf2xml/xml2cf: `ChildItemsTitleLocation` формы (положение заголовков подчинённых, с 8.5.1) — 4-я ячейка с конца
  записи формы 59; раньше не выгружался и не собирался.
- `ControlRepresentation=ButtonInParentElement` обычной группы (значение 2) — раньше примечание.
- `CreateButtonsGroupTitle`/`CreateButtonsGroupPicture` формы, сохранённой 8.5.1 (запись 55), — как у записи 59.
- Таблица, сохранённая до 8.5, без места для командной панели: `ShowCommandBar=false` — только у таблицы выбора, как
  у платформы (было у всех).
- Кнопка стандартной команды Delete у таблицы, которая исключила свою Delete: `5:uuid`, как пишет платформа 8.5.
- Путь к колонке реквизита объекта типа «Список значений» (`Объект.Список.Presentation`) — раньше путь выпадал.
- Документация: руководство «Редактора» со снимками — `docs/editor.md`.
- Тест `form85_properties_come_back`. Осталось — настройки диаграммы и планировщика в формах 8.5 (ED-8e).

## 0.16.6 — 20.12.2026

Свойства форм расширения в xml2cfe/edt2cfe (ST-33), по сборке расширения, где edt2cfe сообщил «отброшено данных 35»:

- xml2cfe: элемент стиля основной конфигурации, который расширение не заимствует (`style:ПоясняющийТекст` в цвете
  надписи, `style:ВажнаяНадписьШрифт` в шрифте), раньше выпадал с примечанием; теперь пишется по uuid элемента
  стиля БСП (`data/bsp-style-items.json`, 226 элементов — они одинаковы в конфигурациях на БСП), с предупреждением
  `cfe-base-style-from-bsp`.
- xml2cfe: стандартный реквизит, названный по-русски, как его хранит EDT (`Запись.Период` формы записи,
  `Список.Период` списка регистра без своего запроса), собирается в английский (`Period`), как у платформы; раньше
  путь выпадал.
- edt2xml: свойство, значения которого не было в выученных образцах (`visible=false` поля, `changeRowSet` таблицы),
  записывается как есть — это и раньше было так, но считалось «отброшенным»; теперь — предупреждение-догадка
  `form-rev-plain-value`. `ShowCommandBar=Auto` таблицы в формате 2.20 (есть только с 8.5) — потеря, не «неизвестное».

## 0.16.5 — 20.12.2026

XML → EDT → XML на большой конфигурации (ST-30): типовая конфигурация, 35 624 файла выгрузки, EDT без `.xml-keep`
(`--no-keep`) — файлов с отличиями 2 864 → 311, пропавших 9 → 1.

- edt2xml: `Behavior=Usual` обычной группы формы возвращается в режиме 8.3.16, где EDT пишет её как `Auto` (2 269
  форм); события формы — в порядке её вида (формы справочника, документа…), а не общем; командная панель формы без
  имени (`name=""`) в русской конфигурации — снова без имени; пустой синоним объектов и реквизитов; префикс `dcsset`
  у типа `SettingsComposer`; пустая группа интерфейса клиентского приложения — открытой и закрытой, как у платформы.
- edt2xml: карта маршрута бизнес-процесса (`Flowchart.scheme` → `Ext/Flowchart.xml`) и `Configuration.distr` →
  `Ext/ParentConfigurations.bin` переводятся (были «ожидает»); `Ext/Content.xml` плана обмена пишется и пустым.
- `.xml-keep` после новой версии конвертера: правка, которая уже есть в выводе, не ставится второй раз, место
  ищется и по короткому контексту (только однозначное); файл, отличающийся от сохранённого лишь концами строк, берётся
  сохранённым. Новый `.xml-keep` большой конфигурации — 313 файлов вместо ~3 000, и она возвращается байт в байт.
- Чего формат EDT не хранит (без `.xml-keep` не вернуть): `AnyIBRef`, `LoadTransparent` ссылок на картинки, `~` в
  путях списков, `Settings` реквизитов-списков, порядок макетов среди команд, `Behavior` группы, которой нет в XML, и
  ещё несколько мелких — список в TODO (ST-30).

## 0.16.4 — 20.12.2026

Скорость конвертера на большой конфигурации (ST-26). Замер — типовая конфигурация 568 МБ (.cf), 35 624 файла
выгрузки, 16 ядер:

| Направление | 0.16.3 | 0.16.4 |
|---|---|---|
| cf2xml | 2 мин 28 с | 26 с |
| xml2cf | 1 мин 25 с | 26 с |
| edt2cf | 2 мин 4 с | 29 с |
| xml2edt (с `.xml-keep`) | 39 с | 12 с |
| cf2edt | 59 с | 35 с |

- xml2cf/edt2cf: объекты конфигурации собираются на всех ядрах — у каждого потока своя копия контекста первого
  прохода, потоки и примечания складываются в порядке объектов (расширение — как раньше, в один поток).
- cf2xml/cfe2xml: объекты выгружаются на всех ядрах (деревья потоков — свои у каждого потока), распаковка
  контейнера и запись файлов — тоже на всех ядрах.
- xml2edt: файлы переводятся на всех ядрах; предупреждения «один раз на запуск» остаются один раз.
- Результат тот же: старое и новое на 17 направлениях (демо, ExtApi, большая конфигурация, расширения, обработка) —
  те же файлы и примечания; тест `all_cores_give_what_one_thread_gives` (все ядра = один поток, `EDTCONV_SERIAL=1`).
- Оценка времени: замеры этой версии в `data/speed.json`; обучение на запусках короче 3 с больше не идёт (на них
  оценка большой конфигурации выросла до 143 мин вместо 2,5), коэффициенты прежней модели сбрасываются.
- `EDTCONV_TRACE=1` — время этапов и для cf2xml.

## 0.16.3 — 20.12.2026

Заимствованные формы с исходной формой (ST-31). Эталон — расширение демо-конфигурации с тремя заимствованными формами
(форма элемента, форма документа, общая форма с событиями «перед»/«после» и своей надписью), импортированное и
сохранённое платформой 8.5.4 (одноразовая файловая информационная база).
- cf2xml/cfe2xml: исходная форма заимствованной формы выгружается в `<BaseForm version=…>` (было: примечание «пока не
  выгружаются», код 3); события и команды — с `callType` (Before/After/Override).
- cf2xml: `.cfe` 8.5.4 с режимом совместимости 8.5.1 читался как 8.5.1 (формат 2.21, свойства 8.5.4 терялись) —
  теперь 2.22: у расширения запись корня 79 только в 8.5.4.
- xml2cfe: `BaseForm` собирается — форма расширения хранит свою исходную форму (модуль у неё пустой, как у платформы);
  8.5.4: отметка унаследованных элементов (3), `ActionOnConfigurationExtensionChangeError` формы (дескриптор 15),
  цвет заимствованного элемента стиля и запись заимствованного значения перечисления — как в сохранении 8.5.4.
- Проверено платформой 8.5.4: наш `.cfe` загружается, применяется, проходит проверку; её выгрузка совпадает с исходным
  XML в 21 файле из 22, отличие — два свойства формы документа (ED-8d, в TODO).
- Расширение 8.3 с заимствованной формой (BaseForm, команды «после»/«вместо»): круг XML → cfe → XML без примечаний, формы
  совпадают (кроме версии формата в заголовке, как и раньше).
- Без изменений: сборки 8.3 и 8.5 (демо 8.5/8.5.4, ExtApi, new-cfg, new-ext, ext854-min — те же потоки).
  Тест `borrowed_form_keeps_its_base_form`, фикстура `ext854-borrowed`.

## 0.16.2 — 20.12.2026

Расширение 8.5.4 собирается целиком (ST-32). Эталон — расширение демо-конфигурации с заимствованными справочниками,
регистром и отчётом, импортированное и сохранённое платформой 8.5.4 (одноразовая файловая информационная база).
- xml2cfe 8.5.4: корень расширения — запись 79: `DefaultExtensionPropertyCheckAction`, `ActionOnExtendedConfigurationObjectsMissing`
  (4 вида объектов), `TypeReductionByConfigurationExtensionMode` (TransformValues/DeleteData/Deny); коды сняты с
  сохранений платформы для каждого значения. Было: примечания «нет правила свойства», код 3.
- `ActionOnConfigurationObjectMissing` у корня и каждого заимствованного объекта (Error/Warning/Ignore/Auto) — запись имени
  4 версии; было: «не собирается … записей свойств 13, ждали больше».
- Класс очередей (8.5.4) в списке классов корня расширения; заимствованный отчёт — запись 21, как у 8.5.4.
- Проверено платформой 8.5.4: наш `.cfe` загружается, применяется, проходит проверку; её выгрузка в XML совпадает с нашим
  cf2xml этого `.cfe` (11 из 11 файлов) и с исходным XML по всем свойствам расширения (заданы не по умолчанию).
  От сохранения платформы отличаются только порядок состояний свойств в записи имени и версия в `configinfo`
  (наша — 8.5.4, чтобы `.cfe` читался обратно как 8.5.4; платформа пишет режим совместимости расширения).
- Без изменений: сборки 8.3 и 8.5 (демо, ExtApi, new-cfg, new-ext — те же потоки). Тест `ext854_cfe_builds_its_properties`.

## 0.16.1 — 20.12.2026

Выгрузка и сборка 8.5 — как у платформы (ED-8c). Эталон — выгрузка демо-конфигурации 8.5.1 самой платформой (8.5.1 и
8.5.4): из 918 файлов совпадали 288, теперь 910; остальные 8 — настройки диаграмм и планировщика (не переводятся), рамки
и пара свойств форм (TODO ED-8d).
- cf2xml: `.cf`, сохранённый 8.5.1 (запись свойств 79), писался как выгрузка 8.5.4 (2.22) — теперь 2.21, без
  `DynamicDataRestructuringUseMode` (его нет до 8.5.4).
- Формы, сохранённые до 8.5 (запись таблицы 70, формы 55): `ShowCommandBar` (auto, false — без места панели), `*BWA`
  только заданные (2 — не задано), `RowSelectionMode` — без умолчания у таблицы выбора; формы 55 — `Group`,
  `WindowOpeningMode`, `WindowViewMode` из хвоста записи, как у 59; поля 47 со вложенным блоком 8.5 — `TimeChoiceMode`,
  без лишнего `MarkRequiredComplete`.
- Динамический список с запросом: поле, которое запрос называет, — без `~` в `DataPath`; параметр данных выключенный и
  без значения не пишется (`<dcsset:dataParameters/>`).
- СКД: цвет стиля в своём элементе (`<…:color>`) — по имени (`style:…`); стандартная картинка в 8.5.1 —
  `v8ui:Picture ref=…`, в 8.5.4 — как раньше (`xr:Picture`). Наша выгрузка демо теперь загружается платформой 8.5.1
  (было: «Ошибка преобразования данных XDTO … Picture»).
- xml2cf: картинка макета табличного документа 8.5 — 9 ячеек, без лишней: с ней платформа загружала `.cf`, но не могла
  его выгрузить («Ошибка формата потока»). Тесты `unset_data_parameter_is_dropped`, `empty_picture_by_format`.
- `scripts/cf-roundtrip.sh`: код 3 (готово, с примечаниями) — не ошибка.

## 0.16.0 — 20.12.2026

Новые объекты и заимствование в расширение (ED-6). Макет — reports/1C_Studio/editor/ed6-mockup.html.
- «Редактор»: кнопка «＋» над деревом проектов (и Ctrl+Shift+N) — «Новый объект…» и «Заимствовать из конфигурации…».
  Диалог: вкладка «Создать» — 9 видов (общий модуль, константа, справочник, документ, перечисление, отчёт, обработка,
  регистры сведений и накопления), имя с проверкой (буквы/цифры/«_», не занято; в расширении — подсказка о префиксе),
  синоним из имени («ПунктыВыдачи» → «Пункты выдачи»); вкладка «Заимствовать» — конфигурация рабочей области (названная
  основой расширения — первой), поиск по имени и виду, уже заимствованные — серым. После — дерево открыто до объекта,
  его модуль — на вкладке (`sec_objects.rs`).
- Конвертер (onec-convert 0.7.0): `api::objects` (`create.rs`) — объект пишется из шаблона EDT (`templates/new/*.mdo`)
  в формате проекта: в EDT — `.mdo` и строка в `Configuration.mdo`; в XML — через мини-выгрузку xml2edt → edt2xml с версией
  выгрузки проекта и строкой в `ChildObjects` по порядку Конфигуратора. Заимствование — UUID объекта конфигурации
  (`ExtendedConfigurationObject`), новые UUID типов, контролируемые свойства (режимы общего модуля, длина и тип кода
  справочника, периодичность и режим записи регистра сведений; 8.5.4 — `ActionOnConfigurationObjectMissing`),
  `<RegisterRecords/>` у документа, как у Конфигуратора. Команда `edtconv object list|new|adopt <проект> [Вид] [Имя]
  [--synonym S] [--base конфигурация]`.
- Проверено платформой 8.3.25 (утилита командной строки) на одноразовых файловых информационных базах: конфигурация с
  новыми объектами всех видов загружается и обновляется, расширение с заимствованными и своим объектом — загружается,
  применяется и проходит проверку.
- xml2cf (найдено этой проверкой, было и в 0.6.0): `.cf` с мобильными функциональностями в свойствах конфигурации не
  загружался («Ошибка формата потока») — число сообщений о разрешениях пишется всегда, и 0; справочник, у которого
  в выгрузке `ExecuteAfterWriteDataHistoryVersionProcessing=false`, собирался «старой записью» 56 без последней ячейки —
  `config apply` 8.3.25 падал; теперь старая запись — только если у 1С есть такая версия с таким числом ячеек.
- Конвертация внутри другой команды (`edtconv object`, окно) — без своих строк в stderr (`quietly`).
- Регистр сведений из шаблона — с ресурсом «Значение» (пустой регистр 1С не принимает); регистру накопления нужен
  регистратор — назначьте документ, иначе 1С при обновлении откажет.
- Шаблоны и тестовые заготовки — по cc-1c-skills (MIT, docs/ORIGINS.md). Тесты: `tests/objects.rs` (все виды в XML и
  EDT, заимствование из XML и EDT, сборка cf/cfe), `sec_objects` (имена, список, конфигурации).

## 0.15.0 — 20.12.2026

Конвертер (onec-convert 0.6.0, `edtconv`): потери данных из сравнения с v8conv (reports/research/v8conv-vs-1C_Converter).
- `.xml-keep` в проекте EDT: `xml2edt` (и `cf/cfe/epf/erf2edt`) сразу переводит проект обратно и сохраняет рядом то,
  чего EDT не хранит; `edt2xml` возвращает выгрузку байт в байт, а после правок в EDT ставит сохранённое по соседним
  строкам (не нашлось место — предупреждение `xml-keep-stale`, не догадка). `--no-keep` — без него.
- Код выхода 3 — «записано, но переведено не всё» (примечания чтения/сборки, отброшенные данные, непереведённые
  объекты, неприменённое из `.xml-keep`); раньше почти всегда 0. `--require-complete` — код 1 вместо 3, а `edt2cf/cfe/epf/erf`
  тогда не собирают файл. `--warnings f.json` — причины, примечания и предупреждения в JSON.
- 8.5.4: проект помнит платформу (`Runtime-Version: 8.5.4`), `edt2xml` пишет 2.22 (было 2.21) с `xmlns:pal`,
  `ActionOnConfigurationObjectMissing` объектов и языка, свойствами корня расширения 8.5.4 на своих местах (они
  попадали в `ChildObjects`) и `MainAnalyticsSystemSchema` отчёта. Без `.xml-keep` расширение 8.5.4: 184 файла отличий → 2.
- EDT → XML: реквизит формы внешней обработки/отчёта — `ExternalDataProcessorObject.X` (было `ExternalDataProcessor.X`,
  форма теряла объект); форма 8.5 без командной панели — `ShowCommandBar=false`; у формы внешнего файла 8.5 —
  `UseInInterfaceCompatibilityMode`; пустой `<ChildObjects/>` заимствованных регистров.
- `xml2cfe` 8.5.4 падал (panic) на свойствах заимствованных объектов — теперь примечание и код 3.
- `cfe2xml`: заимствованная форма с исходной формой конфигурации (BaseForm) — примечание и код 3 (BaseForm и
  `callType` событий пока не выгружаются, ST-31), раньше молча.
- `api::convert` в окне больше не завершает процесс при коде 3 (был `process::exit`); `api::convert_code` отдаёт код.
- Тесты: `tests/losses.rs` (синтетическое расширение 8.5.4 `tests/fixtures/ext854-min`, Tool), `common::keep`;
  прогон своих образцов — `scripts/convert-trip.sh <список> <папка> [edtconv]` (список — локальный, не в git).

## 0.14.0 — 19.12.2026

- Редактор форм (ED-5b): список «Реквизиты» под деревом — перетаскивание на эскиз (подсветка элемента под указателем)
  и в дерево, щелчок — после выбранного элемента.
- Табличные части объекта и таблицы значений формы → таблица со всеми колонками (с дополнениями поиска, как у 1С);
  колонки уже показанной таблицы встают внутрь неё (`ТоварыЦена`). Реквизиты табличных частей больше не попадают в
  список реквизитов шапки.
- Формы проектов EDT (`Form.form`): открываются из модуля формы, правятся как Form.xml и записываются обратно
  конвертером (`api::edt_form_xml` / `edt_form_from_xml`); без правок файл не меняется байт в байт, заимствованные
  формы расширений EDT пока не правятся.
- Конвертер: форма внешней обработки/отчёта из EDT теряла `extInfo` (ObjectFormExtInfo) при обратном переводе в EDT.

## 0.13.1 — 19.12.2026

- Релиз одной командой (ST-7): `scripts/release.sh --publish` — тесты и сборка Linux + Windows в контейнерах,
  сверка `SHA256SUMS`, затем `scripts/publish.sh` → `hub release publish` в локальный каталог `releases/`
  (тег `1c_studio/<версия>` обязателен, версия в `dist/` должна совпасть, файлы с версией в имени, значок, справка CLI,
  снимки окна). Движок контейнеров — тот, где уже есть образы; у podman без `/dev/net/tun` — сеть хоста.
- `1C_Studio_cli --version` теперь та же версия, что у окна (было 0.5.6); тест `onec-studio-cli/tests/version.rs`.
- Тест публикации без сборки — `scripts/test-publish.sh` (в `scripts/test.sh`).

## 0.13.0 — 19.12.2026

- «Редактор» → подсказки знают реквизиты объектов (ED-2b): после значения объекта проекта — его реквизиты с
  типами и табличные части, затем методы платформы (без заглушек справки «<Имя реквизита>»). Тип прослеживается по
  цепочке (`Документы.X.СоздатьДокумент()`, `.Ссылка`, `.ПолучитьОбъект()`, `.Выбрать()`, реквизит-ссылка →
  реквизиты того справочника/документа, `.ТЧ.Добавить()` → строка) и через переменные и `Для Каждого … Из`.
  В модуле формы — `Объект.`, в модуле объекта — `ЭтотОбъект.` и реквизиты без точки. Подсказка параметров и F1 —
  тоже по типу (`Заказ.Записать(` → параметры `Записать` документа).
- Реквизиты и табличные части — из выгрузки XML и из EDT (`.mdo`); логика — `typing.rs`, тесты.

## 0.12.0 — 19.12.2026

- «Редактор» → «Загрузить в базу…» (ED-7): собранный .cf/.cfe — прямо в файловую базу из списка «Базы» через
  ibcmd платформы (`config load` + `config apply`), без Конфигуратора. Окно подтверждения называет файл, базу,
  платформу (по версии базы, можно выбрать) и что изменится (конфигурация базы или расширение с этим именем —
  заменяется или добавляется); предупреждает о несохранённых правках. По умолчанию сначала — копия `1Cv8.1CD`
  рядом (`1Cv8.1CD.<дата-время>.bak`); при ошибке её путь в сообщении. Серверные базы не предлагаются.
- Логика — `onec-core/src/load.rs` (шаги ibcmd, имя расширения из Configuration.xml, копия базы; тест на
  временной базе с настоящим ibcmd — по `ONEC_TEST_IBCMD`/`ONEC_TEST_CF`), окно — `sec_load.rs`.
- Размер файла меньше 1 МБ — в КБ (было «0 МБ»).

## 0.11.0 — 19.12.2026

- «Редактор» → конструктор запроса (ED-4), по одобренному макету: Ctrl+Shift+Q или кнопка над текстом; таблицы
  конфигурации с полями и типами (табличные части, виртуальные таблицы регистров), двойной щелчок — таблица или
  поле в запрос, вторая таблица соединяется сама по ссылающемуся полю; итоги (СГРУППИРОВАТЬ ПО — сам), имена,
  первые N, различные; вкладки «Связи», «Условия», «Порядок», «Текст»; параметры (&Имя) видны сразу.
- «Вставить в модуль»: на место старого текста (строки с «|»), на пустой строке — целая инструкция
  `Запрос = Новый Запрос; Запрос.Текст = …`. Запрос, который конструктор не показывает (пакет, ПОМЕСТИТЬ, ОБЪЕДИНИТЬ,
  ИТОГИ, ИМЕЮЩИЕ, вложенный), не меняется — сообщение, почему.
- Логика — `querybuild.rs` (таблицы проекта, модель запроса, текст и обратный разбор, текст запроса в модуле), тесты.

## 0.10.0 — 19.12.2026

- «Редактор» → «Изменения» (ED-3, git), по одобренному макету: изменённые файлы проекта (M/A/D, точка у проекта
  в дереве), сравнение файла с последней фиксацией (номера строк, +/−, щелчок — к строке модуля), фиксация отмеченных
  файлов с описанием, «Вернуть файл» с подтверждением, последние фиксации. Работает с git, который есть на
  компьютере; проект без git — кнопки нет. Push программа не делает.
- Логика — `git.rs` (status/diff/log/commit/revert и разбор unified diff), тесты на временном репозитории.

## 0.9.0 — 19.12.2026

- «Редактор» → «Форма», этап 2 (ED-5), по одобренному макету: «＋ Поле» из реквизитов формы и объекта (Булево — флажок),
  «＋ Кнопка» для команды формы; свойства элемента по его виду (флажки, списки, числа, «×» — по умолчанию);
  события элемента и формы — «к коду →» и «＋ создать» (событие в Form.xml и заготовка процедуры в модуле с
  директивой и параметрами); команды формы — новая команда с процедурой, кнопка для неё.
- Логика — `formedit.rs` (реквизиты, команды, события, свойства по видам, правки Form.xml), тесты: правки на
  настоящей обработке собираются нашим конвертером (xml2epf) и читаются обратно (epf2xml).
- Формы EDT (Form.form) — пока нет: остаются в ED-5b.

## 0.8.2 — 19.12.2026

- Конвертер, ED-8b: файлы объекта в отдельных потоках больше не теряются. `cf2xml` пишет `Ext/Aggregates.xml`
  регистра накопления (агрегаты: использование, периодичность, измерения); `xml2cf` собирает его и
  `Ext/AdditionalIndexes.xml` (справочник, документ, регистр сведений и накопления, журнал) — раньше было
  «пока не собирается». Числа и раскладка потока сняты с сохранений ibcmd 8.5.4, совпадение байт в байт.
- Проверка: демо-конфигурация cf → xml → cf → xml — 917/917 (раньше 916, без агрегатов); выгрузка грузится в ibcmd 8.5.4,
  его обратная выгрузка агрегатов совпадает. Тесты: `ext_roundtrip` (xml → cf → xml всех четырёх видов),
  `aggregates_stream_as_ibcmd_saves_it`, `additional_indexes_stream_as_ibcmd_saves_it`.

## 0.8.1 — 19.12.2026

- Конвертер, ED-8: выгрузка `cf2xml` конфигурации 8.5 с динамическим списком, который сам объявляет поля и параметры
  (состояние сервера), не загружалась в ibcmd 8.5.4 — «Ошибка преобразования данных XDTO … TypeDescription». Тип
  параметра (`<Type>`, `<DateQualifiers>`) писался без префикса `v8:`, и в форме он попадал в пространство logform.
  Теперь префикс берётся по пространству имён элемента; `MainTable` — после полей и параметров, пустое значение ссылки —
  `xsi:nil`, как у выгрузки 1С. Демо-конфигурация 8.5 грузится в ibcmd 8.5.4; cf → xml → cf → xml без расхождений.
  Регрессионный тест `declared_parameter_type_keeps_v8_prefix`.

## 0.8.0 — 19.12.2026

- «Редактор», ED-2: автодополнение (само после точки и двух букв, Ctrl+Space), подсказка параметров внутри
  вызова, F1. Источники: модуль (процедуры, функции, переменные, тип у `= Новый Тип`), проект (общие модули и их
  экспортные методы, объекты метаданных и методы менеджеров) и справка установленной платформы.
- `synhelp.rs`: читает `shcntx_ru.hbk` установленной платформы (контейнер 1С → zip страниц), 25 тыс. страниц
  примерно за 1 с в фоне; страницы — по требованию, с кэшем. С 1C Studio справка не поставляется.
- `complete.rs`: контекст у курсора, кандидаты, вызов и номер аргумента, переход F1; тесты (и со справкой платформы,
  если она установлена). Английские имена платформы тоже находятся.

## 0.7.0 — 19.12.2026

- «Редактор» получил всё, что умеет текст модуля в «Чтении базы» (тот же общий код `onec_reader_ui::editor`):
  схемы цветов, радуга скобок и отступов (indent-rainbow), пробелы точками и табуляция стрелками, линия длины строки,
  «Выровнять» по правилам настроек, копирование, переход к настройкам редактора.
- Сворачивание при правке: стрелки у номеров строк сворачивают процедуры, функции, области, условия и циклы,
  «⋯ N» показывает скрытое; «Свернуть все процедуры» / «Развернуть всё». Правка свёрнутого текста переносится
  в весь модуль (`workspace::View`, `apply_view`); удаление перевода строки за свёрнутым блоком раскрывает его,
  а не стирает скрытое.
- Редактор форм (этап 1): у модуля формы — «Модуль» / «Форма». Дерево элементов из Form.xml, эскиз формы (как
  в «Чтении базы», `formview`), заголовок и видимость элемента, выше/ниже, добавить надпись или группу, удалить;
  отмена/возврат; Ctrl+S пишет и Form.xml, сборка — уже с новой формой. Правка — построчно, остальной файл не
  меняется (`formxml.rs`, тест собирает изменённую обработку и читает её обратно).

## 0.6.0 — 19.12.2026

- Новый раздел «Редактор» (en: Editor, uz: Muharrir) — рабочая область, как в 1C:EDT: папка (по умолчанию
  `~/1c-workspace`) с проектами — выгрузки XML Конфигуратора (конфигурация, расширение, внешняя обработка, отчёт),
  проекты 1C:EDT и source-set из `v8project.yaml`. Дерево проектов и модулей, поиск по ним (Ctrl+P).
- Модули открываются вкладками: подсветка, отмена/возврат, поиск и замена (Ctrl+F; кириллица без учёта регистра),
  сохранение в исходники (Ctrl+S) с тем же BOM и концами строк, предупреждение о несохранённом при закрытии.
- Проверка на лету: через 0,35 с после ввода модуль проверяется bsl-check в фоне; замечания (сначала ошибки) внизу,
  строки подчёркнуты, щелчок — к строке; справа — процедуры и функции модуля.
- «Собрать проект» (Ctrl+B): изменённые модули записываются, затем `.cf/.cfe/.epf/.erf` собирается нашим
  конвертером в `<рабочая область>/build/<папка проекта>/` — без 1С, ibcmd и Java.
- «Создать проект» в «Чтении базы» и кнопка над деревом: .cf/.cfe/.epf/.erf распаковывается в рабочую область.
- `scripts/gui-run.sh`: если Xvfb нет в системе, виртуальный экран запускается в контейнере (podman, `GUI_XIMAGE`).

## 0.5.6 — 12.12.2026

- Тёмный вид 1С, Такси (так запускает «Базы»: `/iTaxi`) на экране с масштабом (HiDPI, GDK_SCALE=2): календарь
  (планировщик) оставался белым — его сетка приходит одной большой картинкой, а v8dark брал картинки только до
  1920×1200. Теперь до 5K×2; большие сначала проверяются по выборке строк (тёмные буферы окна отпускаются сразу).
  Перекрашенная копия картинки сохраняет масштаб исходной (иначе календарь рисовался вдвое крупнее).
- Всплывающая подсказка диаграммы (тёмная панель #404040 и у самой 1С): белый текст на ней становился тёмным
  и пропадал. Теперь панель — #393B40, текст и заголовок на ней — цветами 1С.
- Проверка на демо-конфигурации 8.5.4 (учебная платформа в контейнере, копия базы переведена в режим Такси):
  `scripts/portability/v8dark-demo.sh`, снимки «до/после» — reports/1C_Studio/v8dark-demo/compare.

## 0.5.5 — 12.12.2026

- Учебная платформа 1С (/opt/1cv8t, `C:\Program Files\1cv8t`; программы `1cv8t`, `1cv8ct`) теперь находится и
  запускается, как обычная (раньше «Базы» её не видели).
- Windows без OpenGL 2 (виртуальная машина, удалённый рабочий стол без драйвера видеокарты): окно не открывалось
  («egui_glow requires opengl 2.0+»). Теперь программа сама перезапускается и рисует окно через Direct3D 12 (wgpu,
  в том числе программным WARP); вручную — `ONEC_RENDERER=wgpu`. Скругление углов в этом режиме не делается.
- Проверено в тестовых контейнерах (tools/testenv): Windows 11 + 1С 8.3.25 и 8.5.1 (тихая установка, тёмный вид
  1С через v8dark.dll), Debian 12 + учебные 8.5.4 и 8.3.27 (1С:Предприятие и Конфигуратор из 1C_Studio, тёмный
  вид). Итоги — reports/1C_Studio/portability/summary-0.5.5. Окну на голом Debian нужна libxkbcommon-x11-0.

## 0.5.4 — 12.12.2026

- Встроенные библиотеки для 1С (Linux): 1С 8.3.25–8.5.x через системный webkit2gtk-4.0 просит
  `libwoff2dec.so.1.0.2`, которой нет, например, в Arch (там 1.0.3) — 1С не запускалась. Теперь окно несёт
  libwoff2dec/libwoff2common 1.0.2 и brotli 1.0.9 (MIT, из Debian 11, glibc 2.31; лицензии рядом —
  `tools/runtime-libs/x86_64`), распаковывает их в кэш и при запуске 1С ставит в `LD_LIBRARY_PATH` (перед прежним
  значением) только те, которых нет в системе: системные главнее. Выключается в «Настройках» («Встроенные
  библиотеки для 1С»).
- «Проверка запуска»: при «не найдена библиотека» — кнопка «Использовать встроенные библиотеки» (если такая есть
  во встроенных) и команда установки для своей системы: apt (`apt install libwoff1`), pacman (`pacman -S woff2`),
  dnf (`dnf install woff2`); «Установить библиотеки» — через pkexec и найденный менеджер пакетов.
- Тёмный вид 1С на Windows: onec-v8dark собирается и как `v8dark.dll` (общее ядро с Linux; на Windows 1С тоже
  рисует через cairo — grphcs.dll → cairo.dll). 1C_Studio запускает 1С приостановленной, загружает в неё
  v8dark.dll (поток с LoadLibraryW) и продолжает запуск; DLL перенаправляет экспорт cairo.dll на свои функции.
  Встроена в окно Windows, отдельно лежит в dist. Антивирус может счесть такую загрузку DLL в чужой процесс
  подозрительной: тогда 1С запускается как есть, в журнале — причина. `V8DARK_OFF=1` выключает.

## 0.5.3 — 12.12.2026

- «Проверка запуска»: у причины может быть несколько кнопок. Новые: «Установить платформу 8.x» (нет платформы под
  маску базы, нет ни одной платформы, база новее платформы) — открывает «Загрузку» на нужной платформе и версии;
  «Установить библиотеки» (1С не нашла библиотеку) — `pkexec apt-get install …`, пароль спрашивает сама система в
  своём окне (где нет apt и pkexec — только «Копировать команду установки»).

## 0.5.2 — 12.12.2026

- «Базы» (ST-14): кнопка «Изменить» — имя (переименование), группа, расположение (файл, сервер, веб), маска версии
  платформы, клиент, параметры запуска. Меняется только ibases.v8i (прежний — ibases.v8i.bak, запись через
  временный файл); остальные строки и пароль в Connect не трогаются; выбор платформы и рабочей области EDT
  переходят к новому имени.
- «Проверка запуска»: до запуска — нет платформы под маску, нет клиента, нет каталога или файла базы, файл только
  для чтения; после неудачного запуска (1С завершилась в первые 60 с) — что 1С вывела: нет библиотеки, нет экрана,
  нет лицензии, база занята, база новее платформы, падение. У причины — кнопка исправления («Запускать платформой …»,
  «Убрать маску версии», «Изменить свойства базы», «Запускать без тёмного вида», «Копировать команду установки»),
  «Копировать журнал» и сам журнал запуска (вывод 1С пишется в кэш, `starts/<база>.log`).
- Нет списка баз или он пуст — «Баз пока нет» вместо «Список баз не прочитан».

## 0.5.1 — 12.12.2026

- Linux: программа не запускалась на Ubuntu 22.04, Debian 12, RHEL 9 («GLIBC_2.38 not found») — Linux-файлы
  собирались на glibc 2.41. Теперь сборка на Debian 11 (`tools/build-linux`, glibc 2.31), и `scripts/release.sh`
  сам проверяет, что ни один файл не требует glibc новее 2.31.
- Проверка в чистых контейнерах — `scripts/portability/linux-test.sh` (Ubuntu 22.04, 24.04, Debian 12, Fedora 41:
  конвертации, проверка кода, окно в Xvfb со снимком; итог — `reports/1C_Studio/portability/summary.md`).
  Для Windows — `scripts/portability/win-*` (виртуальная Windows 11 LTSC, dockur/windows), ещё не запускалась.
- `scripts/release.sh` работает и в podman без root (`ENGINE=podman NET=host`).

## 0.5.0 — 12.12.2026

- ST-25: своя сборка конфигурации .cf без 1С, EDT и ibcmd — `xml2cf` и `edt2cf` готовы (в окне больше нет «скоро»).
  Проверка «туда и обратно» (cf → XML → cf → XML): wb_test (УТ, 35 624 файла) — 100 %, демо (916) — 100 %,
  small (3 примера) — 100 %. EDT → cf → XML добавляет к EDT → XML ноль отличий (демо, small; wb_test — 12 файлов
  даже ближе к оригиналу). Собранный .cf в рабочие базы не загружался.
- Что добавлено к сборке за последние шаги: карта маршрута бизнес-процесса (Flowchart), русские имена стандартных
  полей динамических списков, `X.Ref` в путях данных табличных частей, диаграммы и диаграммы Ганта в табличных
  документах — и пустые, и с настройками (`to_bin/chart.rs`, обратное `from_bin/chart.rs`).
- `edt2cf` без `--format` берёт платформу проекта (DT-INF/PROJECT.PMF): проект 8.5.4 собирается форматом 854.
- `edt2xml`: пустые группы интерфейса клиентского приложения (`ClientApplicationInterface.cai`) больше не дают
  ошибку «неизвестная панель», стороны — в порядке выгрузки (top, left, bottom, right).
- ST-26 (скорость): xml2cf по wb_test — 81 с (было 411 с в 0.3.3), cf2xml — 2 мин 59 с.

## 0.4.3 — 12.12.2026

- Тёмный вид 1С 8.5 (клиент): планировщик «Календарь» на начальной странице больше не белый — он приходит
  одной картинкой 752x343 и больше, а libv8dark перекрашивал картинки только до 640x320 (теперь до 1920x1200).
- Заголовки групп Такси (зелёный 0x009646) — мягкий зелёный вместо неонового: у ярких акцентов насыщенность
  не выше 0,45, светлота 0,6–0,72.
- Сжатая диаграмма «Продажи по номенклатуре» и подписи оси друг на друге — так же и в обычной 1С 8.5 без тёмного
  вида (длинные повёрнутые подписи забирают высоту): libv8dark размеры и шрифты не меняет.
- `scripts/v8dark-check.sh` — проверка тёмного вида на копии демо-базы в Xvfb (планировщик, панели, заголовки),
  `scripts/v8dark-shots.sh` — снимки до/после; `V8DARK_TRACE=1` — что видят перехваты libv8dark.

## 0.4.2 — 12.12.2026

- Тёмный вид 1С снова работает при запуске из «Баз» (как в 1C_Launcher): libv8dark.so не попадал в релиз —
  теперь он собирается первым, встроен в `1C_Studio-linux-x86_64` (при первом запуске 1С распаковывается в
  `~/.cache/onec-mod/libv8dark-<хеш>.so`) и лежит в dist рядом. `LD_PRELOAD` дополняется, а не заменяется.
  Проверено: Конфигуратор 8.5.1 во временной базе открылся тёмным (Xvfb). На Windows вид 1С не меняется.
- Своя рамка окна по умолчанию (как у 1C_Reader): полоса сверху двигает окно, двойной щелчок разворачивает,
  края и углы меняют размер, кнопки «свернуть / развернуть / закрыть», скруглённые углы. В «Настройках» —
  «Системная рамка окна» (ru/en/uz): своя полоса пропадает сразу, рамка системы — после перезапуска.

## 0.4.1 — 12.12.2026

- Строгая типизация полнее (ST-27): типы параметров ~60 глобальных функций платформы; `см. Метод` и
  `см. Модуль.Метод` в описаниях раскрываются; модуль объекта знает `ЭтотОбъект` и свои реквизиты (присваивание
  не того типа — `StrictPropertyValueType`); табличные части объектов и их строки (колонки, `НомерСтроки`);
  колонки запроса по тексту `ВЫБРАТЬ … КАК Поле` (`Выборка.Поле`, `Выгрузить()`); ключи структуры, описанной с
  типами, проверяются при присваивании.
- ST-28: проверка своей функцией (`Если Умеет(Подключение)`) снимает «может быть Неопределено» со значения,
  полученного из тех же аргументов. На Ext ложных — 0 из 114.
- Меньше ложных: пропущенные аргументы `Ф(1, , 3)`, комментарии между аргументами, многострочные ключи
  `Новый Структура("А,|Б")`, структура, переданная в метод, колонки, добавленные к результату запроса,
  функция-конструктор, возвращающая результат другой функции. `strict_scan` умеет `STRICT_ALL=1` (стресс на
  любом коде).

## 0.4.0 — 12.12.2026

- ST-17 Строгая типизация как в 1C:EDT для модулей `//@strict-types`: вывод типов выражений (литералы,
  `Новый`, присваивания, ветки, `Для Каждого`, описания методов, функции и типы платформы из
  `crates/bsl-check/data/strict/platform.tsv`, объекты и общие модули конфигурации из выгрузки XML или
  проекта EDT) и 15 правил `Strict*`: несовместимое присваивание, смена типа переменной, возврат не того типа,
  тип параметра вызова, лишние параметры, метод/свойство не найдено у типа, ключи структуры, функция-
  конструктор, поля описания без типа, нетипизированная коллекция, объект метаданных не найден, обращение к
  возможному Неопределено, реквизит другого типа. Работает в редакторе, «Проверке кода», CLI, MCP. Покрытие
  проверок EDT и ложные срабатывания на wb_test/Ext — `docs/strict-types.md`. Полная проверка wb_test — 44 с.
- «Проверка кода»: быстрая проверка (меньше кадра) иногда не показывала результат — конец задания теряли,
  если раздел замечал его раньше обработчика. Теперь конец обрабатывается ровно один раз (и в «Конвертации»).

## 0.3.3 — 12.12.2026

- ST-16 Примерное время конвертации: до запуска «Конвертация» показывает оценку с разбросом
  («≈ 3 мин 9 с (1 мин 54 с … 4 мин 25 с) · по замерам»), во время работы — «прошло … · осталось …».
  Модель — `crates/onec-convert/data/speed.json`: время = постоянная часть + МБ^степень + файлы, подобрана
  по 29 замерам на этой машине (23 направления/размера, от 9 КБ до 1,4 ГБ); тест сверяет модель с замерами.
  Каждый удачный запуск уточняет оценку для этого компьютера (`speed.json` в папке настроек 1C_Converter).
  `1C_Studio convert …` печатает «оценка времени: …» в начале и «заняло: … (оценка была …)» в конце.
- xml2cf / edt2cf: собирают .cf (контейнер root/version/versions), пока в разработке: возврат cf2xml
  совпадает на 76 % файлов демо-конфигурации, на wb_test — 77 % (потеряны стандартные реквизиты, справка,
  часть макетов). В окне по-прежнему «скоро».
- `EDTCONV_TRACE=1`: время этапов сборки .cf и самые долгие объекты.

## 0.3.2 — 12.12.2026

Аудит скорости и пробелов (wb_test, 5 ГБ, 8 671 модуль).
- «Чтение базы» → «Код конфигурации»: дерево модулей больше не пересобирается на каждом кадре (было ~10 мс
  кадра на большой базе всё время; медленных кадров за сценарий 325 → 23); строки поиска — один раз на список.
- «Настройки»: признак «пароль сохранён» спрашивался у системного хранилища на каждом кадре (~10 мс) —
  теперь раз в 3 с и сразу после входа/выхода.
- Переведены на английский и узбекский 70 текстов: настройки редактора кода, сообщения «Чтения базы»
  (записи, выгрузка, поиск «где используется», проверка, заголовок окна); тест не пускает `format!`
  с русским текстом мимо перевода.
- `check` и `convert` с несуществующим путём: ошибка с путём и код 1 (раньше `check` молча писал «файлов 0»).
- Для замеров: `STUDIO_FRAMES=1` — время до первого кадра и кадры дольше 8 мс; `STUDIO_I18N=1` — тексты
  без перевода в запущенном окне.

## 0.3.1 — 11.12.2026

- Узбекский язык окна и руководство — по новому алфавиту владельца: Ö ö (было ó), Ğ ğ (было ǵ), Ş ş, Ç ç;
  тест `uz_leftovers`: нет ó ǵ, oʻ gʻ, o' g' и слов с sh/ch.
- `1C_Studio_cli --version` и `1C_Studio --version` показывают версию программы (CLI был 0.2.0).

## 0.3.0 — 11.12.2026

Этап 2.1: 13 просьб владельца по окну.

- Язык окна: русский (по умолчанию), английский, узбекский (новая латиница ö ğ ş ç); «Настройки» → «Язык».
- Меню слева сворачивается до значков (щелчок по значку 1C Studio), состояние сохраняется; «Настройки» — внизу
  меню, в них собраны настройки всех разделов, включая редактор кода «Чтения базы».
- Новый раздел «Руководство»: тема на каждый раздел, на трёх языках (`apps/onec-studio/guide/*.md`).
- «Чтение базы»: проверка кода — свои правила (bsl-check через `onec_convert::api::check_module`), внешний BSL LS
  больше не ищется и не запускается; проверка снова после «Magic», «Выровнять», исправлений; правило
  `StrictTypes` для `//@strict-types` (описания и типы параметров, без вывода типов выражений).
- «Чтение базы»: открывает .cf, .cfe, .epf, .erf (распаковка в XML в кэш через onec-convert), выгрузку XML и
  проект 1C:EDT; дерево — все объекты как в конфигураторе (роли, подсистемы, общие реквизиты, регламентные
  задания…), свои значки классов; отбор по подсистеме (с подчинёнными); дерево доходит до низа окна;
  модуль, области и методы сворачиваются из дерева, кнопки «Свернуть все процедуры и функции» / «Развернуть всё».
- «Загрузка»: каталог деревом — вид → семейство → продукт → версии.
- «Базы»: кнопки «Тонкий клиент» (1cv8c) и «1C:EDT» (рабочая область базы запоминается), как в стартере 1С.
- «Конвертация»: выбор направления карточками форматов «Из чего» → «Во что» со стрелкой.

## 0.2.0 — 11.12.2026

Этап 2: окно `1C_Studio` на egui + ui-kit с кнопкой «Mavzu».

- Разделы: Bazalar (базы и запуск 1С), Yuklab olish (релизы 1С), Konvertatsiya, Baza o'qish (окно 1C_Reader как
  есть), Kod tekshiruv (проверка BSL, щелчок — строка модуля), Sozlamalar.
- `1C_Studio <команда>` работает как `1C_Studio_cli`.
- `base convert`: готовые направления — через onec-convert, без 1С и EDT (ST-4).
- `scripts/gui-run.sh`, `scripts/release.sh`.

## 0.1.0 — 11.12.2026

Этап 1: общее ядро и одна командная строка вместо четырёх программ (1C_Launcher, 1C_Loader, 1C_Converter,
1C_Reader). Окна нет (этап 2).

- `onec-core` — одно место для списка баз, платформ, 1C:EDT, рабочих областей EDT, папок 1С и запуска 1С
  (было два-три одинаковых кода: Launcher, Loader, runner).
- `1C_Studio_cli` с командами `base`, `release`, `convert`, `check`, `read`, `mcp`; `edtconv` — тот же конвертер.
- Пароль из строки соединения `ibases.v8i` больше не читается (MCP мог его вернуть).
- 230 тестов, все зелёные; что изменено при переносе — `docs/ORIGINS.md`.
