# Экспортные методы в модулях команд и общих команд (CommandModuleExportMethods)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | INFO | включено | BSL LS |

## Описание

Не следует размещать экспортные методы в модулях команд и общих команд. К этим модулям нет возможности 
обращаться из внешнего по отношению к ним кода, поэтому экспортные методы в этих модулях не имеют смысла.

## Источники

* [Источник](https://its.1c.ru/db/v8std/content/544/hdoc)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/CommandModuleExportMethods.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
