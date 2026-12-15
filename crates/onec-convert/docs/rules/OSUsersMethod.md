# Использование метода ПользователиОС (OSUsersMethod)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | SECURITY_HOTSPOT | CRITICAL | включено | BSL LS |

## Описание

<!-- Описание диагностики заполняется вручную. Необходимо понятным языком описать смысл и схему работу -->
Использование метода может нести вредоносную функцию ("Закладку").

## Источники

<!-- Необходимо указывать ссылки на все источники, из которых почерпнута информация для создания диагностики -->

Полезная информация: [Атака Pass-the-hash](https://ru.wikipedia.org/wiki/%D0%90%D1%82%D0%B0%D0%BA%D0%B0_Pass-the-hash)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/OSUsersMethod.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
