# Нерекомендуемое имя общего модуля (CommonModuleNameWords)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | INFO | включено | BSL LS |

Параметры BSL LS: `words` = `процедуры|procedures|функции|functions|обработчики|handlers|модуль|module|функциональность|functionality`

## Описание

Рекомендуется избегать в названии общего модуля таких общих слов как "Процедуры", "Функции", "Обработчики",
 "Модуль", "Функциональность" и т.п.

## Примеры

<!-- В данном разделе приводятся примеры, на которые диагностика срабатывает, а также можно привести пример, как можно исправить ситуацию -->

## Источники

* Источник: [Стандарт: Правила создания общих модулей](https://its.1c.ru/db/v8std#content:469:hdoc:3.1)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/CommonModuleNameWords.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
