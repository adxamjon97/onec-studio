# Нарушение правил работы с транзакциями для метода 'ЗафиксироватьТранзакцию' (CommitTransactionOutsideTryCatch)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **error** | ERROR | MAJOR | включено | BSL LS |

## Описание

Метод ЗафиксироватьТранзакцию должен идти последним в блоке Попытка перед оператором Исключение, чтобы  гарантировать, что после ЗафиксироватьТранзакцию не возникнет исключение.

## Источники

* [Транзакции: правила использования](https://its.1c.ru/db/v8std/content/783/hdoc/_top/)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/CommitTransactionOutsideTryCatch.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
