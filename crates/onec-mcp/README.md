# onec-mcp

MCP-сервер 1С для ИИ-агентов (stdio).

Статус: инструменты лаунчера (заменяют Python `onec-mod-mcp`, работают поверх `onec-core`) и F1 (чтение). Другой файл списка баз: `ONEC_IBASES=<файл>`. Работает с папкой, куда конфигурация выгружена в XML/BSL (`DumpConfigToFiles -Format Hierarchical` или `ibcmd infobase config export`). Автоматическая выгрузка из базы, запись и применение (F2) появятся, когда будет готов `onec-runner`.

## Инструменты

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

Пути обязаны оставаться внутри выгрузки (`..` и абсолютные пути отклоняются). Список хранится в `$ONEC_WORK/workspaces.json` (по умолчанию `~/.cache/onec-mod/work`).

## Запуск

```bash
cargo run --release            # пока отдельный бинарник; позже `onec-launcher mcp`
cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
```
