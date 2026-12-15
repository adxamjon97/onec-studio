# bsl-check: лицензия и источники

`bsl-check` распространяется по **GNU LGPL 3.0 или новее** (`LICENSE-LGPL-3.0`, вместе с `LICENSE-GPL-3.0`).
Остальной edtconv остаётся под своей лицензией; `bsl-check` - отдельный крейт с открытым исходным кодом,
поэтому условие LGPL о возможности пересборки со своей версией библиотеки выполняется.

## Источники

- **BSL Language Server** (https://github.com/1c-syntax/bsl-language-server), версия 1.0.7,
  Copyright (c) 2018-2026 Alexey Sosnoviy, Nikita Fedkin and contributors, LGPL-3.0-or-later.
  Правила в `src/rules/` перенесены с Java на Rust по исходникам диагностик BSL LS: ключи, типы, важность,
  параметры, логика и тексты сообщений. Тестовые модули `tests/bslls/*.bsl` взяты из
  `src/test/resources/diagnostics` BSL LS без изменений, ожидаемые диапазоны `tests/bslls-expected.json`
  извлечены из его тестов (`tools/bslls-oracle.py`).
- **sonar-bsl-plugin-community** (https://github.com/1c-syntax/sonar-bsl-plugin-community), LGPL-3.0-or-later:
  типы и важность правил в SonarQube.
- **tree-sitter-bsl** (https://github.com/alkoleft/tree-sitter-bsl), MIT: грамматика BSL и языка запросов.
- **v8-code-style** (https://github.com/1C-Company/v8-code-style), EPL-2.0: проверки 1C:EDT. Файлы, перенесённые
  из него, лежат в `src/edt/` и остаются под EPL-2.0 (см. заголовок каждого файла).
