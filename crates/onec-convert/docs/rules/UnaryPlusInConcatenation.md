# Унарный плюс в конкатенации строк (UnaryPlusInConcatenation)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **error** | ERROR | BLOCKER | включено | BSL LS |

## Описание

При конкатенации строк разработчик может ошибочно написать код вида Строка + + Строка2, т.е. второй плюс платформа распознает как унарный и попытается выолнить преобразование к числу, что в большинстве случаев приведет к ошибке исполнения

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/UnaryPlusInConcatenation.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
