# Неизвестный символ препроцессора (UnknownPreprocessorSymbol)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **error** | ERROR | CRITICAL | включено | BSL LS |

## Описание

Использование неизвестных символов препроцессора недопустимо, это может привести к различным ошибкам, в том числе логическим, когда, по какой-то причине, платформа пропустит ошибку, просто проигнорировав написанный код.

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/UnknownPreprocessorSymbol.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
