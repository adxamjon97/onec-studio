# Неиспользуемый локальный метод (UnusedLocalMethod)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | MAJOR | включено | BSL LS |

Параметры BSL LS: `attachableMethodPrefixes` = `подключаемый_,attachable_`, `checkObjectModule` = `false`

## Описание

Программные модули не должны иметь неиспользуемых процедур и функций. Диагностика умеет пропускать `подключаемые методы`, имеющие префиксы, указанные в параметре диагностики.

## Источники

* [Стандарт: Тексты модулей](https://its.1c.ru/db/v8std#content:456:hdoc)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/UnusedLocalMethod.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
