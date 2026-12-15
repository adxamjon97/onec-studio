# Пустой блок кода (EmptyCodeBlock)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | MAJOR | включено | BSL LS |

Параметры BSL LS: `commentAsCode` = `false`

## Описание

Пустые блоки являются признаком возможной ошибки:

- Забыли реализовать
- Удалили содержимое

Пустые блоки кода должны быть наполнены либо удалены.

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/EmptyCodeBlock.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
