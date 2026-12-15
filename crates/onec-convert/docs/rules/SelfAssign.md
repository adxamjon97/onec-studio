# Присвоение переменной самой себе (SelfAssign)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **error** | ERROR | MAJOR | включено | BSL LS |

## Описание

Присвоение переменной самой себе не имеет смысла и обычно указывает на ошибку.

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/SelfAssign.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
