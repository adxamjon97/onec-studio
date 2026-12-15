# Вставка коллекции в саму себя (SelfInsertion)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **error** | ERROR | MAJOR | включено | BSL LS |

## Описание

Вставка коллекции в саму себя приводит к возникновению циклических ссылок.

## Источники

* [Поиск циклических ссылок](https://its.1c.ru/db/metod8dev#content:5859:hdoc)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/SelfInsertion.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
