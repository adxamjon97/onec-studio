# Откуда взят код 1C_Studio (этап 1, 11.12.2026)

Четыре программы не менялись и работают как раньше: код скопирован из их репозиториев (`git archive` указанного
коммита), правки — только здесь. Список правок при переносе — ниже, по крейтам.

| Источник | Версия | Коммит | Что взято |
|---|---|---|---|
| `projects/1C_Launcher` | 0.2.0 (+1 коммит доков) | `b021b0f54e476a98485d8b3768b6e3c0d7fedf6e` | `crates/onec-core`, `onec-runner`, `onec-mcp`, `onec-check`, `onec-v8dark`, `testdata/`, CLI `apps/onec-launcher-cli` |
| `projects/1C_Loader` | 0.2.1 (+1 коммит доков) | `18ce136f66a234738a260b2e5e0b2bb238d8d70a` | `crates/onec-loader-core` → `onec-releases`, `onec-loader-mock` → `onec-releases-mock`, CLI `apps/onec-loader-cli` |
| `projects/1C_Converter` | 0.5.0 | `874d3d2ab614e5421bc886c12b77a3bcdaaca0ba` | корневой крейт (`src`, `data`, `templates`, `docs/rules`, `tests`) → `onec-convert`, `bsl-check`, `xml-macro` |
| `projects/1C_Reader` | 0.8.1 | `98a9b71f7552efc5533c3be59bb3c72bee505018` | `crates/onec-1cd`, CLI `apps/onec-reader-cli` |

Окна (Qt QML у Launcher, Loader, Converter; egui у Reader) не переносились — это этап 2.

## Что объединено (дубли убраны)

| Было в двух-трёх местах | Стало |
|---|---|
| Список баз `ibases.v8i`: Launcher `onec-core/ibases.rs` (полные записи, создание и правка) и Loader `workspace.rs` (вид списка без паролей, добавить/убрать) — два разных разборщика | `onec-core/src/ibases.rs`: один разборщик (UTF-8/UTF-16, удвоенные кавычки, ключи в любом регистре, повтор секции), `Infobase` + `ListedBase`, одна запись: `.bak` + атомарная замена; `save_infobase`, `add_infobase`, `remove_infobase`, `edit_infobase` (правка и переименование, 0.5.2) |
| Поиск платформ: Launcher `platform.rs` (только с `1cv8`) и Loader `local.rs` (любая программа, ещё 2 папки) | `onec-core/src/platform.rs`: папки Loader, признак Loader, `Platform` Launcher + `dir()`, `program()`, `has_client()`; `pick_platform` предпочитает версию с клиентом |
| Поиск 1C:EDT: Loader `local.rs` (EDT Start + компоненты) и Launcher `onec-runner` (только компоненты, только `1c-edt-*`) | `onec-core/src/edt.rs`; runner и releases берут его |
| Рабочие области EDT (Loader `workspace.rs`) | `onec-core/src/workspaces.rs` (без настроек Loader; скрытые/добавленные передаёт вызывающий) |
| Папки 1С, `1cestart.cfg`, `read_1c_text`, каталог шаблонов (Loader `install.rs`, `workspace.rs`) | `onec-core/src/folders.rs` |
| Версии `8.3.25.1394` (Loader `version.rs`) | `onec-core/src/version.rs` (в releases — повторный экспорт) |
| Командная строка запуска базы: Launcher `build_command` и Loader `launch_args` | одна — `build_command` (тонкий клиент, параметры, защита от кавычек); `open_infobase` Loader теперь через неё |

## Правки при переносе (поведение)

- `onec-core`: сообщения об ошибках списка баз — по-русски (были английские у Launcher). Пароль `Pwd=` из строки
  соединения больше не читается в память (раньше MCP `list_infobases` мог вернуть его в поле `connect`). Новый
  файл списка пишется с CRLF, как у 1С. Запись — через временный файл и переименование (у Launcher была прямая).
- `onec-releases` (`workspace.rs`): `open_infobase` возвращает строку Launcher: `/F"путь"` одним аргументом вместо
  `/F`, `путь`; учитывает клиент базы (`App=ThinClient`) и `AdditionalParameters`.
- `onec-runner`: версия EDT теперь с номером сборки (`2026.2.2+21` → `[2026, 2, 2, 21]`, было `[2026, 2, 2]`);
  EDT ищется и в папке 1C:EDT Start.
- `onec-convert`: `main_from(args)` — разбор аргументов из переданного списка (для `1C_Studio_cli convert`);
  подсказка в ошибке берёт имя программы (`1C_Studio_cli convert check`, у `edtconv` — как было). Имя библиотеки
  `onec_convert` (было `onec_converter`), двоичный `edtconv` — в этом крейте (его тесты запускают `edtconv`).
- `onec-studio-cli`: код трёх CLI без изменений логики; имена в справке — `1C_Studio_cli base|release|read`.

## Правки тестов

- `onec-mcp/tests/launcher.rs`: ожидаемые слова `"quote"` → `"кавычка"`, `"exists"` → `"уже есть"` (русские сообщения).
- `onec-runner` `finds_edt`: версии с номером сборки (см. выше).
- `onec-releases` `workspace.rs`: тесты Loader перенесены, `launch_args` заменён проверкой `open_infobase`
  с поддельной платформой; разбор списка и запись дополнительно проверяются в `onec-core`.
- `bsl-check/tests/plugins.rs`: путь к примерам правил `../onec-convert/tests/plugin-rules`.
- `onec-convert/tests/integration.rs` `tool1c_epf_to_xml`: `#[ignore]` — папки `tests/fixtures/tool1c` нет в git
  1C_Converter; тест так же падает в 1C_Converter 874d3d2 (проверено 11.12.2026).
- CLI: тесты `1C_Launcher_cli` и `1C_Loader_cli` запускают `1C_Studio_cli base …` / `1C_Studio_cli release …`;
  ожидаемая справка `1C_Studio_cli base `.

## Что осталось как было (на этап 2–3)

- `base convert` (cf/epf ↔ проект EDT) — в 0.1.0 через ibcmd + 1cedtcli (`onec-runner`); с 0.2.0 готовые
  направления onec-convert идут через него (ST-4); с 0.5.0 и `edt2cf`/`xml2cf` (ST-25) — ibcmd + 1cedtcli больше не нужны.
- Две проверки BSL: `onec-check` (BSL Language Server, Java; ей пользуется MCP) и `bsl-check` (без Java; команда
  `check`). Одна — этап 3: с ST-9 MCP (`check_code`, `get_complexity`) проверяет через `bsl-check`, BSL LS — только
  по `bsl_ls=true`; от `onec-check` в MCP осталась модель отчёта. С ST-6 отдельного крейта `onec-check` нет: модель
  отчёта и обёртка BSL LS — модуль `onec_mcp::check` (`check/model.rs`, `check/bslls.rs`), его тесты — в `crates/onec-mcp/tests/bslls.rs`.
- Папки данных: Loader — своя (`ONEC_LOADER_HOME`, перенос со старого `ONEC_GET_*` сохранён), Launcher — кэш
  `cache_dir()`. Одна папка настроек — этап 3: сделано в ST-8 (`onec_core::paths`): всё в папке 1Studio
  (`settings.json`, `reader/`, `data/releases/`, `data/convert/`, `cache/`), старые места копируются туда один раз;
  `ONEC_LOADER_HOME`, `READER_CONFIG`, `ONEC_CONVERTER_HOME`, `BSL_LS_JAR` по-прежнему меняют место.

## Этап 2 (0.2.0, 11.12.2026): окно

- `crates/onec-reader-ui` — `apps/onec-reader/src/*` из 1C_Reader **98a9b71** (0.8.1), шрифты `assets/fonts`
  (IBM Plex Mono, Lucide subset, лицензии — `assets/fonts/LICENSES`). Изменения помечены `studio:`:
  `main.rs` → `lib.rs` без `fn main` и разбора аргументов; модули `kit`, `theme`, `icons`, `fx`, `jobs`,
  `settings`, `frame` — `pub`; `App::new` — `pub`, новые `App::embedded`, `App::show(ui, rect)` (тело прежнего
  `ui()` без рамки окна, заголовка и кнопки «Оформление»), `poll_background`, `open_at`, `exit`;
  `update_look`, `save_settings` — `pub`; `settings::set_dir` (папка Studio; при первом запуске читается файл
  1C_Reader, сам он не меняется). Логика чтения и вид окна Reader не менялись.
- `apps/onec-studio` — новое; `ChildJob` повторяет `backend.rs` окна 1C_Converter 874d3d2 (процесс самой
  программы, строки вывода, остановка), `scripts/gui-run.sh` и `scripts/release.sh` — по образцу 1C_Reader.
- `onec-convert`: в `api` добавлены `is_ready(name)` и `convert(name, src, dst)` (ошибка возвращается, процесс
  не завершается) — для `base convert`.

## Этап 2.1 (0.3.0, 11.12.2026)

- `onec-reader-ui` (изменения помечены `studio:`): `editor.rs` — без поиска и запуска BSL LS (Java), проверка
  `onec_convert::api::check_module`; `code.rs` — перепроверка после правки текста, свёртка модуля и методов из
  дерева, полное дерево объектов со значками классов (`class_mark`), отбор по подсистеме; `lib.rs` — открытие
  папок исходников и .cf/.cfe/.epf/.erf; `i18n.rs` — новый; все строки окна через `tr`/`trf`.
- `onec-1cd`: новый `sources.rs`; `Db::sources`, `modules::text/each_text/export_all` читают модули-файлы,
  `forms::layout` для них — ошибка с объяснением.
- `onec-convert`: `api::check_module`, `api::Finding`; `bsl-check`: правило `StrictTypes`.

## 0.16.0 (20.12.2026): новые объекты (ED-6)

- `crates/onec-convert/templates/new/*.mdo` — свойства новых объектов как у `meta-compile.py` из
  cc-1c-skills (MIT; https://github.com/Nikolay-Shirokov/cc-1c-skills, лицензия — `crates/onec-convert/templates/LICENSE-cc-1c-skills`),
  переведены в формат EDT; запись XML делает наш конвертер.
- `tests/fixtures/new-cfg`, `tests/fixtures/new-ext` — вывод `cf-init.py` и `cfe-init.py` того же набора (MIT).
- Заимствование (`create.rs::adopt`) сверено с `cfe-borrow.py` (MIT) и с выгрузкой Конфигуратора; отличие — `<RegisterRecords/>`
  у документа, как у Конфигуратора.
