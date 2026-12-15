# Пробел в начале комментария (SpaceAtStartComment)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | INFO | включено | BSL LS |

Параметры BSL LS: `commentsAnnotation` = `None`, `useStrictValidation` = `true`

## Описание

Между символами комментария "//" и текстом комментария должен быть пробел.  

Исключением из правила являются _**комментарии-аннотации**_, т.е. комментарии начинающиеся с определенной последовательности символов.

## Источники

* [Стандарт: Тексты модулей, пункт 7.3](https://its.1c.ru/db/v8std#content:456:hdoc)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/SpaceAtStartComment.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
