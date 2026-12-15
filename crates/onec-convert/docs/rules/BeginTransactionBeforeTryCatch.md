# Нарушение правил работы с транзакциями для метода 'НачатьТранзакцию' (BeginTransactionBeforeTryCatch)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **error** | ERROR | MAJOR | включено | BSL LS |

## Описание

Метод НачатьТранзакцию должен быть за пределами блока Попытка-Исключение непосредственно перед оператором Попытка;

## Источники

+ [Транзакции: правила использования](https://its.1c.ru/db/v8std/content/783/hdoc/_top/)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/BeginTransactionBeforeTryCatch.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
