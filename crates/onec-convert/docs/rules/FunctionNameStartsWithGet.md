# Имя функции не должно начинаться с "Получить" (FunctionNameStartsWithGet)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | INFO | выключено | BSL LS |

## Описание

В имени функции слово получить лишнее т.к. функция по определению возвращает значение.

## Примеры

```bsl
// Не правильно: 
Функция ПолучитьИмяПоКоду()

// Правильно: 
Функция ИмяПоКоду()
```

## Источники

* Источник: [Стандарт: Имена процедур и функций п 6.1](https://its.1c.ru/db/v8std#content:647:hdoc)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/FunctionNameStartsWithGet.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
