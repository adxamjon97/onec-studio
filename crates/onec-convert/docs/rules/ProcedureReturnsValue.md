# Процедура не должна возвращать значение (ProcedureReturnsValue)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **error** | ERROR | BLOCKER | включено | BSL LS |

## Описание

`Процедура`, в отличие от `Функции` не может возвращать значения. Эта диагностика находит процедуры, где есть `Возврат` со значением.

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/ProcedureReturnsValue.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
