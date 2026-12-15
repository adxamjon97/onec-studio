# Бесполезный тернарный оператор (UselessTernaryOperator)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | INFO | включено | BSL LS |

## Описание

Размещение в тернарном операторе булевых констант "Истина" или "Ложь" указывает на плохую продуманность кода.

## Примеры

Бессмысленные операторы

```Bsl
А = ?(Б = 1, Истина, Ложь);
```
```Bsl
А = ?(Б = 0, False, True);
```

Подозрительные операторы (обе ветки - одна и та же булева константа, результат не зависит от условия)

```Bsl
А = ?(Б = 1, True, Истина);
```
```Bsl
А = ?(Б = 0, Ложь, False);
```

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/UselessTernaryOperator.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
