# Использование буквы "ё" в текстах модулей (YoLetterUsage)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | INFO | включено | BSL LS |

## Описание

В текстах модулей не допускается использование буквы "ё".
Исключения составляют интерфейсные тексты, выводимые пользователю в сообщениях, формах и справке, где употребление буквы «ё» в ряде случаев допустимо.

## Источники

* [Стандарт: Тексты модулей](https://its.1c.ru/db/v8std#content:456:hdoc)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/YoLetterUsage.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
