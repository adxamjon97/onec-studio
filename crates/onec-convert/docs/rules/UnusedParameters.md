# Неиспользуемый параметр (UnusedParameters)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | MAJOR | включено | BSL LS |

## Описание

Методы не должны содержать неиспользуемых параметров.

## Примеры

```bsl
Функция СложитьДваЧисла(Знач ПервоеЧисло, Знач ВтороеЧисло, Знач ЛишнийПараметр)

    Возврат ПервоеЧисло + ВтороеЧисло;

КонецФункции
```

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/UnusedParameters.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
