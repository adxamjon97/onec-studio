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
  Выгрузки метаданных `tests/bslls-meta/UnsafeFindByCode` и `tests/bslls-meta/designer` (часть, с HTTP- и web-сервисом), `tests/bslls-meta/privilegedModules` — из
  `src/test/resources/metadata/` BSL LS без изменений. `data/platform/deprecated-bslls.tsv` — устаревшие
  методы из `builtin-globals.json` BSL LS, которых нет в справке платформы 8.3.25.
- **sonar-bsl-plugin-community** (https://github.com/1c-syntax/sonar-bsl-plugin-community), LGPL-3.0-or-later:
  типы и важность правил в SonarQube.
- **tree-sitter-bsl** (https://github.com/alkoleft/tree-sitter-bsl), MIT: грамматика BSL и языка запросов.
- **v8-code-style** (https://github.com/1C-Company/v8-code-style), EPL-2.0: проверки 1C:EDT. Файлы, перенесённые
  из него, лежат в `src/edt/` и остаются под EPL-2.0 (см. заголовок каждого файла).

## data/platform/since.tsv

Names of platform types, methods and properties with the platform version each appeared in, taken
from the syntax help shipped with the 1C:Enterprise platform (`shcntx_ru.hbk`) by `data/platform/gen_since.py`
(only names and versions, no descriptions). Rebuild it from a newer platform the same way.

## Словарь для правила Typo

`data/spell/ru-words.fc.z` — формы слов русского словаря проверки орфографии LanguageTool
(`org/languagetool/resource/ru/hunspell/ru_RU.dict` из language-ru 6.8, тот же, что у BSL LS). Словарь
подготовлен Yakov Reztsov по словарю aot.ru (https://github.com/sokirko74/aot), лицензия LGPL. Здесь — строчными
буквами, «ё» как «е», в cp1251, по порядку, со сжатием. `data/spell/exceptions-ru.txt` — список исключений
правила Typo из BSL LS (LGPL-3.0).
