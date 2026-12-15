# Ограничение на длину строки (LineLength)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | MINOR | включено | BSL LS |

Параметры BSL LS: `maxLineLength` = `120`, `checkMethodDescription` = `true`, `excludeTrailingComments` = `false`

## Описание

При длине строки более 120 символов следует использовать переносы. Строки длиннее 120 символов делать не рекомендуется, за исключением тех случаев, когда перенос невозможен (например, в коде определена длинная строковая константа, которая выводится без переносов в окно сообщений с помощью объекта СообщениеПользователю).

## Источники

* [Стандарт: Тексты модулей](https://its.1c.ru/db/v8std#content:456:hdoc)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/LineLength.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
