# Вложенный тернарный оператор (NestedTernaryOperator)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | MAJOR | включено | BSL LS |

## Описание

Использование вложенных тернарных операторов затрудняет читаемость кода.

## Примеры

### Некорректное использование тернарных операторов

```bsl
Результат  =  ?(x % 15 <> 0, ?( x % 5 <> 0, ?( x % 3 <> 0, x, "Fizz"), "Buzz"), "FizzBuzz"); 
```

```bsl
Если ?(Стр.Emp_emptype = Null, 0, Стр.Emp_emptype) = 0 Тогда

      Статус = "Готово";

КонецЕсли;
```

### Возможные вариант реализации

```bsl
Если x % 15 = 0 Тогда
	Результат = "FizzBuzz";
ИначеЕсли x % 3 = 0 Тогда
	Результат = "Fizz";
ИначеЕсли x % 5 = 0 Тогда
	Результат = "Buzz";
Иначе
	Результат = x;
КонецЕсли;
```

```bsl
Если Стр.Emp_emptype = Null ИЛИ Стр.Emp_emptype = 0 Тогда

      Статус = "Готово";

КонецЕсли;
```

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/NestedTernaryOperator.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
