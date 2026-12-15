# Одно выражение в одной строке (OneStatementPerLine)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | MINOR | включено | BSL LS |

## Описание

Тексты модулей оформляются по принципу "один оператор в одной строке". Наличие нескольких операторов допускается только для "однотипных" операторов присваивания, например:

`НачальныйИндекс = 0; Индекс = 0; Результат = 0;`

## Источники

* [Стандарт: Тексты модулей](https://its.1c.ru/db/v8std#content:456:hdoc)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/OneStatementPerLine.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
