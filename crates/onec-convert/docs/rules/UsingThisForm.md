# Использование устаревшего свойства "ЭтаФорма" (UsingThisForm)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | MINOR | включено | BSL LS |

## Описание

В версии платформы 1С Предприятие 8.3.3 свойство формы ```ЭтаФорма``` было признано устаревшим. Вместо него следует использовать свойство ```ЭтотОбъект```

## Источники

* [Перевод конфигураций на платформу "1С:Предприятие 8.3" без режима совместимости с версией 8.2](https://its.1c.ru/db/metod8dev#content:5293:hdoc:_top:thisform)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/UsingThisForm.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
