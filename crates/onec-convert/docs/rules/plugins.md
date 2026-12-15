# Свои правила проверки (JSON)

Встроенные правила edtconv (`edtconv rules list`) зашиты в программу. Свои правила добавляются
**без пересборки**: один JSON-файл на правило.

- Куда класть: `.edtconv/rules/*.json` в проекте (ищется от проверяемого пути вверх) или любая папка
  через `edtconv check ПУТЬ --plugin-rules ПАПКА`.
- Проверить правило: `edtconv rules test ПРАВИЛО.json [ПРИМЕР.bsl]` — проверяет его примеры
  `examples.bad` (замечание должно быть) и `examples.good` (замечания быть не должно) и показывает
  находки в файле.
- Шаблон: `edtconv rules new МойКлюч > .edtconv/rules/МойКлюч.json`.
- Схема файла: `edtconv rules schema` (JSON Schema, `docs/rules/plugin-schema.json`).
- Правило попадает в `edtconv check`, в `--report` и в `--json` для SonarQube, как встроенное.
  Уровень `error` даёт код выхода 1.

## Поля

| Поле | Обязательно | Что это |
| :-- | :-- | :-- |
| `key` | да | Ключ: буквы, цифры, `_`. Не совпадает со встроенным. |
| `message` | да | Текст замечания. `{text}` — найденный текст, `{имя}` — текст захвата `@имя`. |
| `query` или `regex` | одно из двух | Как искать: запрос по дереву разбора или регулярное выражение по тексту. |
| `level` | нет | `error` (надо исправить) или `warning` (рекомендация, по умолчанию). |
| `name`, `description` | нет | Название и объяснение «почему плохо, как надо» для `edtconv rules show`. |
| `type`, `severity` | нет | Тип и важность SonarQube, если нужны точнее, чем `level`. |
| `modules` | нет | Только эти виды модулей: `Form`, `Object`, `Manager`, `RecordSet`, `Command`, `Common`, `ManagedApplication`, `OrdinaryApplication`, `Session`, `ExternalConnection`, `ValueManager`, `HTTPService`, `WebService`. |
| `enabled` | нет | `false`: правило работает только если его назвать в `--rules`. |
| `examples.bad`, `examples.good` | нет, но очень желательно | Строка или массив строк кода BSL. |

## query: поиск по дереву

Код BSL разбирается грамматикой tree-sitter. Посмотреть дерево своего примера:

```
edtconv rules tree пример.bsl
```

Например, `Сообщить("Готово");` даёт:

```
(call_statement
  (method_call
    name: (identifier "Сообщить")
    arguments: (arguments
      (expression (const_expression (string (string_content "Готово")))))))
```

Запрос повторяет форму дерева: `(вид поле: (вид) @захват)`. Место замечания — захват `@hit`.
Условия на текст — предикаты:

- `(#match? @x "^(?i)(сообщить|message)$")` — регулярное выражение, `(?i)` без учёта регистра;
- `(#eq? @x "Истина")`, `(#not-match? @x "...")`, `(#not-eq? @x "...")`;
- `(_)` — любой узел, `_*`/`?`/`+` — повторы, `[(a) (b)]` — одно из.

Частые узлы (весь список: `edtconv rules node-kinds`):

| Код | Узел |
| :-- | :-- |
| `Сообщить(Х)` — вызов как оператор | `(call_statement (method_call name: (identifier) arguments: (arguments ...)))` |
| `Запрос.Выполнить()` | `(call_expression (access (identifier "Запрос")) (method_call name: (identifier "Выполнить")))` |
| `Новый Запрос` | `(new_expression type: (identifier "Запрос") arguments: ...)` |
| `А = Б` | `(assignment_statement left: (identifier) right: (expression ...))` |
| `Х[0]` | `(property_access (access (identifier)) (index ...))` |
| `Процедура Имя(Знач П) Экспорт` | `(procedure_definition name: (identifier) parameters: (parameters parameter: (parameter val: (VAL_KEYWORD) name: (identifier))) export: (EXPORT_KEYWORD))` |
| `Функция ...` | `function_definition` (то же, что выше) |
| `&НаСервере` | `(preprocessor (annotation "&НаСервере"))` перед методом |
| `Если ... Тогда` | `(if_statement (expression ...) ...)` |
| `Для Каждого ... Цикл`, `Для ... По`, `Пока` | `for_each_statement`, `for_statement`, `while_statement` |
| `Попытка ... Исключение` | `try_statement` |
| `Возврат Х` | `(return_statement result: (expression ...))` |
| `И`, `ИЛИ`, `НЕ` | `(binary_expression operator: (operator "И"))`, `(unary_expression operator: (operator "Не"))` |
| `Истина`, `Ложь`, `Неопределено` | `(boolean (TRUE_KEYWORD))`, `(boolean (FALSE_KEYWORD))`, `UNDEFINED_KEYWORD` |
| `"строка"`, `10` | `(string (string_content))`, `(number)` |
| `#Область Имя` | `(preprocessor (PREPROC_REGION_KEYWORD) name: (identifier) ...)` |
| `// текст` | `(line_comment)` |

Ограничение запросов: нельзя сказать «где-то внутри на любой глубине» (например, «внутри цикла»).
Такие правила пишутся в Rust (встроенные) — попросите их добавить.

## regex: поиск по тексту

`regex` ищет по всему тексту модуля, включая комментарии и строки. Синтаксис fancy-regex: `(?i)` без
регистра, `(?m)` — `^`/`$` на каждой строке, `(?=...)`/`(?<=...)` просмотр вперёд/назад.
Удобно для комментариев и простых шаблонов; для кода надёжнее `query`.

## Примеры

Готовые правила с тестами лежат в `tests/plugin-rules/` (их проверяет `cargo test`).

Ошибка: запрет `COMОбъект`.

```json
{
  "key": "NoComObject",
  "name": "COM-объекты запрещены",
  "description": "COMОбъект работает только на Windows; на Linux-сервере код упадёт.",
  "level": "error",
  "type": "VULNERABILITY",
  "severity": "CRITICAL",
  "message": "Не создавайте {type}: работает только на Windows",
  "query": "(new_expression type: (identifier) @type (#match? @type \"^(?i)(comобъект|comobject)$\")) @hit",
  "examples": {
    "bad": ["Excel = Новый COMОбъект(\"Excel.Application\");"],
    "good": ["Документ = Новый ТабличныйДокумент;"]
  }
}
```

Предупреждение только в модулях форм, объектов и менеджеров, с условием на аргумент:

```json
{
  "key": "PrivilegedModeOn",
  "level": "warning",
  "message": "Проверьте, нужен ли привилегированный режим: {name}",
  "modules": ["Form", "Object", "Manager"],
  "query": "(method_call name: (identifier) @name (#match? @name \"^(?i)(установитьпривилегированныйрежим|setprivilegedmode)$\") arguments: (arguments (expression (const_expression (boolean (TRUE_KEYWORD)))))) @hit",
  "examples": {
    "bad": "УстановитьПривилегированныйРежим(Истина);",
    "good": ["УстановитьПривилегированныйРежим(Ложь);"]
  }
}
```

Регулярное выражение, выключено по умолчанию:

```json
{
  "key": "TodoComment",
  "level": "warning",
  "severity": "INFO",
  "message": "Комментарий-задача: {text}",
  "regex": "(?im)//\\s*(TODO|FIXME|СДЕЛАТЬ)\\b.*$",
  "enabled": false,
  "examples": { "bad": ["А = 1; // TODO: убрать"], "good": ["// Обработка заказа"] }
}
```

## Для ИИ-помощника: как сделать правило из пожелания

Пожелание вида «пиши код вот так, а не так» превращается в правило так:

1. Запишите «плохой» и «хороший» код из пожелания в `examples.bad` / `examples.good`
   (по 2–3 варианта: русский и английский синтаксис, разные регистры).
2. Сохраните плохой пример в файл и посмотрите дерево: `edtconv rules tree плохо.bsl`.
3. Напишите `query` по этому дереву: самый маленький узел, который отличает плохой код от хорошего,
   пометьте `@hit`; имена методов и типов сравнивайте через `#match?` с `(?i)` и обоими языками.
4. `level`: `error` только если код точно сломается или это дыра в безопасности; иначе `warning`.
5. `message` — что сделать, а не что найдено: «Используйте X вместо {name}».
6. Запустите `edtconv rules test правило.json` и, по возможности, на настоящем модуле проекта:
   `edtconv rules test правило.json Модуль.bsl`. Правило готово, когда тест пишет `ок`, а в
   настоящем коде нет ложных находок.
7. Положите файл в `.edtconv/rules/` проекта.
