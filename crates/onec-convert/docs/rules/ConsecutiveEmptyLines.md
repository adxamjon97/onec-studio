# Подряд идущие пустые строки (ConsecutiveEmptyLines)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | INFO | включено | BSL LS |

Параметры BSL LS: `allowedEmptyLinesCount` = `1`

## Описание

<!-- Описание диагностики заполняется вручную. Необходимо понятным языком описать смысл и схему работу -->

Для разделения блоков кода между собой используется вставка пустой строки. 

Вставка 2-х и более пустых строк не несет данной ценности и приводит к бессмысленному увеличению длины метода или модуля.

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/ConsecutiveEmptyLines.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
