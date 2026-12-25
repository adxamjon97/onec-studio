# onec-mcp

Один MCP-сервер 1Studio для ИИ-агентов (stdio, `1studio-cli mcp`): базы и их запуск, выгрузки конфигураций,
проверка BSL, конвертер, базы .1CD и релизы (ST-6).

Инструменты лаунчера работают поверх `onec-core`; другой файл списка баз: `ONEC_IBASES=<файл>`. Инструменты выгрузки
работают с папкой, куда конфигурация выгружена в XML/BSL (`DumpConfigToFiles -Format Hierarchical`,
`ibcmd infobase config export` или инструмент `convert`). Модуль `check` — модель отчёта проверки и обёртка BSL Language
Server (бывший крейт `onec-check`).

Правила записи: инструменты чтения ничего не меняют; `convert`, `onecd_save_cf`, `onecd_export_table` пишут только по
новому абсолютному пути, который дал вызывающий (новый файл или пустая/несуществующая папка), и не перезаписывают;
файл .1CD открывается только на чтение. 1С запускает только `launch_infobase`; релизы — только из кэша и с этого
компьютера, без сети (обновить каталог и скачать — `1studio-cli release`, нужен вход на портал).

## Инструменты

### Базы, выгрузки, проверка

| Инструмент | Что делает |
|------|-------------|
| `list_infobases(query)` | Список баз (`ibases.v8i`): имя, папка, подключение, какой платформой откроется |
| `list_platforms()` | Установленные платформы, есть ли `ibcmd` |
| `launch_infobase(name, mode, user)` | Открывает базу в Предприятии или Конфигураторе; пароль не принимается |
| `add_infobase(name, folder_path \| server+server_base, group)` | Добавляет базу в список (остаётся копия `.bak`) |
| `set_launch_settings(name, platform_version, client)` | Версия и тип клиента (Auto/ThinClient/ThickClient) |
| `workspace_list()` | Список рабочих папок |
| `workspace_attach(name, dir)` | Добавляет в список существующую папку выгрузки (с `Configuration.xml` внутри) |
| `list_metadata(workspace, kind, query)` | Объекты: `Catalog.Кассы`, синоним, путь к XML. `kind` по-английски или по-русски (`Справочник`) |
| `get_object(workspace, full_name)` | Реквизиты и их типы, табличные части, формы, команды, макеты, файлы модулей |
| `read_module(workspace, path, from_line, to_line)` | Текст модуля с номерами строк |
| `search_code(workspace, pattern, path_glob, ignore_case, limit)` | Поиск по regex во всех модулях |
| `find_method(workspace, name)` | Где объявлена процедура/функция (Экспорт, &НаСервере) и откуда вызывается |
| `read_form(workspace, form)` | Управляемая форма: дерево элементов, DataPath, обработчики, реквизиты, команды |
| `check_code(workspace, path, min_severity, limit, bsl_ls)` | Проверка BSL модуля или папки встроенной проверкой `1studio-cli check` (`bsl-check`, без Java): правило, тип и важность Sonar, место, текст, `engine`; `bsl_ls=true` — ещё и BSL Language Server (Java), отчёты сливаются, как `check --bsl-ls` |
| `get_complexity(workspace, path, limit, bsl_ls)` | Модули по когнитивной сложности (цикломатическая, строки, процедуры и функции) |
| `list_check_rules(query, dir)` | Правила встроенной проверки: ключ, уровень, тип и важность Sonar, включено ли; `dir` — ещё правила `.edtconv/rules` над папкой |
| `get_rule_doc(key)` | Описание правила (markdown) |

### Конвертер (без 1С)

| Инструмент | Что делает |
|------|-------------|
| `list_conversions()` | Направления: `cf2xml`, `xml2cf`, `epf2edt`, `edt2cfe`…, готово ли |
| `convert(direction, src, dst)` | Конвертирует в новый путь: папка (XML, EDT) — несуществующая или пустая, файл (.cf/.cfe/.epf/.erf) — новый |

### Базы .1CD (только чтение, без 1С)

| Инструмент | Что делает |
|------|-------------|
| `onecd_info(file)` | Формат, размер и число страниц, язык, число таблиц, предупреждения |
| `onecd_tables(file, query, names)` | Таблицы: имя, записей, имя 1С (`Справочник.Товары`) |
| `onecd_schema(file, table)` | Поля (тип, длина, имя 1С), индексы, длина записи; `table` — имя в файле или имя 1С |
| `onecd_rows(file, table, find, limit)` | Записи: слот и поле → текст; `find` — только записи с этой строкой |
| `onecd_modules(file, save, query, show)` | Модули сохранённой конфигурации; `show` — текст одного; `save` — конфигурация Конфигуратора |
| `onecd_check(file, deep)` | Проверка целостности: ошибки, повреждённые таблицы |
| `onecd_save_cf(file, out, save)` | Конфигурация базы в новый файл .cf |
| `onecd_export_table(file, table, out)` | Таблица в новый файл .csv или .xlsx, имена 1С в заголовке |

### Релизы (из кэша и с этого компьютера, без сети)

| Инструмент | Что делает |
|------|-------------|
| `releases_products(query, kind)` | Продукты из кэша каталога releases.1c.ru; `kind` — platform, edt, config, other |
| `releases_versions(nick, limit)` | Версии продукта с отметками: установлена, скачана, новее |
| `releases_files(nick, version)` | Файлы версии и скачан ли каждый |
| `releases_local(kind)` | Что есть на компьютере: платформы, EDT, шаблоны конфигураций, загрузки |
| `releases_libraries()` | Библиотеки релизов: путь, место на диске, релизы в каждой |

Пути инструментов выгрузки обязаны оставаться внутри выгрузки (`..` и абсолютные пути отклоняются). Список хранится в `$ONEC_WORK/workspaces.json` (по умолчанию `~/.cache/onec-mod/work`).

## Запуск

```bash
1studio-cli mcp                # или отдельный бинарник: cargo run --release -p onec-mcp
cargo test -p onec-mcp && cargo clippy -p onec-mcp --all-targets -- -D warnings
```
