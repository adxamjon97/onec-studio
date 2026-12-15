# Все методы программного интерфейса должны иметь описание (PublicMethodsDescription)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | INFO | включено | BSL LS |

Параметры BSL LS: `checkAllRegion` = `false`

## Описание

Все экспортные методы, располагающиеся в области `ПрограмнныйИнтерфейс`, должны иметь описание.

## Источники

* [Стандарт "Описание процедур и функций". Пункт 2](https://its.1c.ru/db/v8std#content:453:hdoc)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/PublicMethodsDescription.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
