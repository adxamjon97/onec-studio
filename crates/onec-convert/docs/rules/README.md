# Правила edtconv check

Встроено правил: **141**. Уровень **error** надо исправить (код выхода 1), **warning** — рекомендация.

Свои правила без пересборки: JSON-файлы в `.edtconv/rules/` — см. [plugins.md](plugins.md).

| Правило | Название | Уровень | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| [AllFunctionPathMustHaveReturn](AllFunctionPathMustHaveReturn.md) | Все возможные пути выполнения функции должны содержать оператор Возврат | warning | да | BSL LS |
| [BadExceptionCategory](BadExceptionCategory.md) | Недопустимая категория исключений | warning | да | BSL LS |
| [BeginTransactionBeforeTryCatch](BeginTransactionBeforeTryCatch.md) | Нарушение правил работы с транзакциями для метода 'НачатьТранзакцию' | error | да | BSL LS |
| [CachedPublic](CachedPublic.md) | Кеширование программного интерфейса | warning | да | BSL LS |
| [CanonicalSpellingKeywords](CanonicalSpellingKeywords.md) | Каноническое написание ключевых слов | warning | да | BSL LS |
| [CodeBlockBeforeSub](CodeBlockBeforeSub.md) | Определения методов должны размещаться перед операторами тела модуля | error | да | BSL LS |
| [CodeOutOfRegion](CodeOutOfRegion.md) | Код расположен вне области | warning | да | BSL LS |
| [CognitiveComplexity](CognitiveComplexity.md) | Когнитивная сложность | warning | да | BSL LS |
| [CommandModuleExportMethods](CommandModuleExportMethods.md) | Экспортные методы в модулях команд и общих команд | warning | да | BSL LS |
| [CommentedCode](CommentedCode.md) | Закомментированный фрагмент кода | warning | да | BSL LS |
| [CommitTransactionOutsideTryCatch](CommitTransactionOutsideTryCatch.md) | Нарушение правил работы с транзакциями для метода 'ЗафиксироватьТранзакцию' | error | да | BSL LS |
| [CommonModuleAssign](CommonModuleAssign.md) | Присвоение общему модулю | error | да | BSL LS |
| [CommonModuleInvalidType](CommonModuleInvalidType.md) | Общий модуль недопустимого типа | error | да | BSL LS |
| [CommonModuleMissingAPI](CommonModuleMissingAPI.md) | Общий модуль должен иметь программный интерфейс | warning | да | BSL LS |
| [CommonModuleNameCached](CommonModuleNameCached.md) | Пропущен постфикс "ПовтИсп" | warning | да | BSL LS |
| [CommonModuleNameClient](CommonModuleNameClient.md) | Пропущен постфикс "Клиент" | warning | да | BSL LS |
| [CommonModuleNameClientServer](CommonModuleNameClientServer.md) | Пропущен постфикс "КлиентСервер" | warning | да | BSL LS |
| [CommonModuleNameFullAccess](CommonModuleNameFullAccess.md) | Пропущен постфикс "ПолныеПрава" | warning | да | BSL LS |
| [CommonModuleNameGlobal](CommonModuleNameGlobal.md) | Пропущен постфикс "Глобальный" | warning | да | BSL LS |
| [CommonModuleNameGlobalClient](CommonModuleNameGlobalClient.md) | Глобальный модуль с постфиксом "Клиент" | warning | да | BSL LS |
| [CommonModuleNameServerCall](CommonModuleNameServerCall.md) | Пропущен постфикс "ВызовСервера" | warning | да | BSL LS |
| [CommonModuleNameWords](CommonModuleNameWords.md) | Нерекомендуемое имя общего модуля | warning | да | BSL LS |
| [CompareWithBoolean](CompareWithBoolean.md) | Сравнение с булевой константой | warning | да | BSL LS |
| [CompilationDirectiveLost](CompilationDirectiveLost.md) | Директивы компиляции методов | warning | да | BSL LS |
| [CompilationDirectiveNeedLess](CompilationDirectiveNeedLess.md) | Лишняя директива компиляции | warning | да | BSL LS |
| [ConsecutiveEmptyLines](ConsecutiveEmptyLines.md) | Подряд идущие пустые строки | warning | да | BSL LS |
| [CrazyMultilineString](CrazyMultilineString.md) | Безумные многострочные литералы | warning | да | BSL LS |
| [CreateQueryInCycle](CreateQueryInCycle.md) | Выполнение запроса в цикле | error | да | BSL LS |
| [CyclomaticComplexity](CyclomaticComplexity.md) | Цикломатическая сложность | warning | да | BSL LS |
| [DeletingCollectionItem](DeletingCollectionItem.md) | Удаление элемента при обходе коллекции посредством оператора "Для каждого ... Из ... Цикл" | error | да | BSL LS |
| [DeprecatedCurrentDate](DeprecatedCurrentDate.md) | Использование устаревшего метода "ТекущаяДата" | error | да | BSL LS |
| [DeprecatedFind](DeprecatedFind.md) | Использование устаревшего метода "Найти" | warning | да | BSL LS |
| [DeprecatedMessage](DeprecatedMessage.md) | Ограничение на использование устаревшего метода "Сообщить" | warning | да | BSL LS |
| [DeprecatedTypeManagedForm](DeprecatedTypeManagedForm.md) | Устаревшее использование типа "УправляемаяФорма" | warning | да | BSL LS |
| [DisableSafeMode](DisableSafeMode.md) | Отключение безопасного режима | error | да | BSL LS |
| [DoubleNegatives](DoubleNegatives.md) | Двойные отрицания | warning | да | BSL LS |
| [DuplicateRegion](DuplicateRegion.md) | Повторяющиеся разделы модуля | warning | да | BSL LS |
| [DuplicateStringLiteral](DuplicateStringLiteral.md) | Повторное использование строкового литерала | warning | да | BSL LS |
| [DuplicatedInsertionIntoCollection](DuplicatedInsertionIntoCollection.md) | Повторное добавление/вставка значений в коллекцию | warning | да | BSL LS |
| [EmptyCodeBlock](EmptyCodeBlock.md) | Пустой блок кода | warning | да | BSL LS |
| [EmptyRegion](EmptyRegion.md) | Область не должна быть пустой | warning | да | BSL LS |
| [EmptyStatement](EmptyStatement.md) | Пустой оператор | warning | да | BSL LS |
| [ExcessiveAutoTestCheck](ExcessiveAutoTestCheck.md) | Избыточная проверка параметра АвтоТест | warning | да | BSL LS |
| [ExecuteExternalCode](ExecuteExternalCode.md) | Выполнение произвольного кода на сервере | error | да | BSL LS |
| [ExecuteExternalCodeInCommonModule](ExecuteExternalCodeInCommonModule.md) | Выполнение произвольного кода в общем модуле на сервере | warning | да | BSL LS |
| [ExportVariables](ExportVariables.md) | Запрет экспортных глобальных переменных модуля | warning | да | BSL LS |
| [ExternalAppStarting](ExternalAppStarting.md) | Запуск внешних приложений | warning | да | BSL LS |
| [ExtraCommas](ExtraCommas.md) | Запятые без указания параметра в конце вызова метода | warning | да | BSL LS |
| [FileSystemAccess](FileSystemAccess.md) | Доступ к файловой системе | error | нет | BSL LS |
| [FormDataToValue](FormDataToValue.md) | Использование метода ДанныеФормыВЗначение | warning | да | BSL LS |
| [FunctionNameStartsWithGet](FunctionNameStartsWithGet.md) | Имя функции не должно начинаться с "Получить" | warning | нет | BSL LS |
| [FunctionOutParameter](FunctionOutParameter.md) | Исходящий параметр функции | warning | нет | BSL LS |
| [FunctionReturnsSamePrimitive](FunctionReturnsSamePrimitive.md) | Функция всегда возвращает одно и то же примитивное значение | error | да | BSL LS |
| [FunctionShouldHaveReturn](FunctionShouldHaveReturn.md) | Функция должна содержать возврат | error | да | BSL LS |
| [GetFormMethod](GetFormMethod.md) | Использование метода ПолучитьФорму | error | да | BSL LS |
| [GlobalContextMethodCollision8312](GlobalContextMethodCollision8312.md) | Конфликт имен методов с методами глобального контекста | error | да | BSL LS |
| [IdenticalExpressions](IdenticalExpressions.md) | Одинаковые выражения слева и справа от "foo" оператора | error | да | BSL LS |
| [IfConditionComplexity](IfConditionComplexity.md) | Использование сложных выражений в условии оператора "Если" | warning | да | BSL LS |
| [IfElseDuplicatedCodeBlock](IfElseDuplicatedCodeBlock.md) | Повторяющиеся блоки кода в синтаксической конструкции Если...Тогда...ИначеЕсли... | warning | да | BSL LS |
| [IfElseDuplicatedCondition](IfElseDuplicatedCondition.md) | Повторяющиеся условия в синтаксической конструкции Если...Тогда...ИначеЕсли... | warning | да | BSL LS |
| [IfElseIfEndsWithElse](IfElseIfEndsWithElse.md) | Использование синтаксической конструкции Если...Тогда...ИначеЕсли... | warning | да | BSL LS |
| [IncorrectLineBreak](IncorrectLineBreak.md) | Неправильный перенос выражения | warning | да | BSL LS |
| [IncorrectUseOfStrTemplate](IncorrectUseOfStrTemplate.md) | Неверное использование "СтрШаблон" | error | да | BSL LS |
| [InternetAccess](InternetAccess.md) | Обращение к Интернет-ресурсам | error | нет | BSL LS |
| [InvalidCharacterInFile](InvalidCharacterInFile.md) | Недопустимый символ | error | да | BSL LS |
| [IsInRoleMethod](IsInRoleMethod.md) | Использование метода РольДоступна | warning | да | BSL LS |
| [LatinAndCyrillicSymbolInWord](LatinAndCyrillicSymbolInWord.md) | Смешивание латинских и кириллических символов в одном идентификаторе | warning | да | BSL LS |
| [LineLength](LineLength.md) | Ограничение на длину строки | warning | да | BSL LS |
| [MagicDate](MagicDate.md) | Магические даты | warning | да | BSL LS |
| [MagicNumber](MagicNumber.md) | Магические числа | warning | да | BSL LS |
| [MetadataDuplicateUuid](MetadataDuplicateUuid.md) | Один uuid у двух объектов | error | да | edtconv |
| [MetadataMissingFile](MetadataMissingFile.md) | Объект указан в конфигурации, но его файла нет | error | да | edtconv |
| [MetadataNotListed](MetadataNotListed.md) | Файл объекта есть, но объект не указан в конфигурации | warning | да | edtconv |
| [MethodSize](MethodSize.md) | Ограничение на размер метода | warning | да | BSL LS |
| [MissedRequiredParameter](MissedRequiredParameter.md) | Пропущен обязательный параметр метода | error | да | BSL LS |
| [MissingCodeTryCatchEx](MissingCodeTryCatchEx.md) | Конструкция "Попытка...Исключение...КонецПопытки" не содержит кода в исключении | error | да | BSL LS |
| [MissingParameterDescription](MissingParameterDescription.md) | Отсутствует описание параметров метода | warning | да | BSL LS |
| [MissingReturnedValueDescription](MissingReturnedValueDescription.md) | Отсутствует описание возвращаемого значения функции | warning | да | BSL LS |
| [MissingSpace](MissingSpace.md) | Пропущены пробелы слева или справа от операторов `+ - * / = % < > <> <= >=`, от ключевых слов, а так же справа от `,` и `;` | warning | да | BSL LS |
| [MissingTemporaryFileDeletion](MissingTemporaryFileDeletion.md) | Отсутствует удаление временного файла после использования | error | да | BSL LS |
| [MissingVariablesDescription](MissingVariablesDescription.md) | Все объявления переменных должны иметь описание | warning | да | BSL LS |
| [NestedConstructorsInStructureDeclaration](NestedConstructorsInStructureDeclaration.md) | Использование конструкторов с параметрами при объявлении структуры | warning | да | BSL LS |
| [NestedFunctionInParameters](NestedFunctionInParameters.md) | Инициализация параметров методов и конструкторов вызовом вложенных методов | warning | да | BSL LS |
| [NestedStatements](NestedStatements.md) | Управляющие конструкции не должны быть вложены слишком глубоко | warning | да | BSL LS |
| [NestedTernaryOperator](NestedTernaryOperator.md) | Вложенный тернарный оператор | warning | да | BSL LS |
| [NonExportMethodsInApiRegion](NonExportMethodsInApiRegion.md) | Неэкспортные методы в областях ПрограммныйИнтерфейс и СлужебныйПрограммныйИнтерфейс | warning | да | BSL LS |
| [NonStandardRegion](NonStandardRegion.md) | Нестандартные разделы модуля | warning | да | BSL LS |
| [NumberOfOptionalParams](NumberOfOptionalParams.md) | Ограничение на количество не обязательных параметров метода | warning | да | BSL LS |
| [NumberOfParams](NumberOfParams.md) | Ограничение на количество параметров метода | warning | да | BSL LS |
| [NumberOfValuesInStructureConstructor](NumberOfValuesInStructureConstructor.md) | Ограничение на количество значений свойств, передаваемых в конструктор структуры | warning | да | BSL LS |
| [OSUsersMethod](OSUsersMethod.md) | Использование метода ПользователиОС | warning | да | BSL LS |
| [OneStatementPerLine](OneStatementPerLine.md) | Одно выражение в одной строке | warning | да | BSL LS |
| [OrderOfParams](OrderOfParams.md) | Порядок параметров метода | warning | да | BSL LS |
| [OrdinaryAppSupport](OrdinaryAppSupport.md) | Поддержка обычного приложения | warning | да | BSL LS |
| [PairingBrokenTransaction](PairingBrokenTransaction.md) | Нарушение парности использования методов "НачатьТранзакцию()" и "ЗафиксироватьТранзакцию()" / "ОтменитьТранзакцию()" | error | да | BSL LS |
| [ParseError](ParseError.md) | Ошибка разбора исходного кода | error | да | BSL LS |
| [ProcedureReturnsValue](ProcedureReturnsValue.md) | Процедура не должна возвращать значение | error | да | BSL LS |
| [PublicMethodsDescription](PublicMethodsDescription.md) | Все методы программного интерфейса должны иметь описание | warning | да | BSL LS |
| [RedundantAccessToObject](RedundantAccessToObject.md) | Избыточное обращение к объекту | warning | да | BSL LS |
| [RewriteMethodParameter](RewriteMethodParameter.md) | Перезапись параметров метода | warning | да | BSL LS |
| [SelfAssign](SelfAssign.md) | Присвоение переменной самой себе | error | да | BSL LS |
| [SelfInsertion](SelfInsertion.md) | Вставка коллекции в саму себя | error | да | BSL LS |
| [SemicolonPresence](SemicolonPresence.md) | Выражение должно заканчиваться символом ";" | warning | да | BSL LS |
| [ServerCallsInFormEvents](ServerCallsInFormEvents.md) | Серверные вызовы в событиях форм | error | да | BSL LS |
| [ServerSideExportFormMethod](ServerSideExportFormMethod.md) | Серверный экспортный метод формы | error | да | BSL LS |
| [SetPrivilegedMode](SetPrivilegedMode.md) | Использование привилегированного режима | warning | да | BSL LS |
| [SeveralCompilerDirectives](SeveralCompilerDirectives.md) | Ошибочное указание нескольких директив компиляции | error | да | BSL LS |
| [SpaceAtStartComment](SpaceAtStartComment.md) | Пробел в начале комментария | warning | да | BSL LS |
| [StyleElementConstructors](StyleElementConstructors.md) | Конструктор элемента стиля | error | да | BSL LS |
| [TempFilesDir](TempFilesDir.md) | Вызов функции КаталогВременныхФайлов() | warning | да | BSL LS |
| [TernaryOperatorUsage](TernaryOperatorUsage.md) | Использование тернарного оператора | warning | нет | BSL LS |
| [ThisObjectAssign](ThisObjectAssign.md) | Присвоение значения свойству ЭтотОбъект | error | да | BSL LS |
| [TimeoutsInExternalResources](TimeoutsInExternalResources.md) | Таймауты при работе с внешними ресурсами | error | да | BSL LS |
| [TooManyReturns](TooManyReturns.md) | Метод не должен содержать много возвратов | warning | нет | BSL LS |
| [TryNumber](TryNumber.md) | Приведение к числу в попытке | warning | да | BSL LS |
| [UnaryPlusInConcatenation](UnaryPlusInConcatenation.md) | Унарный плюс в конкатенации строк | error | да | BSL LS |
| [UnknownPreprocessorSymbol](UnknownPreprocessorSymbol.md) | Неизвестный символ препроцессора | error | да | BSL LS |
| [UnreachableCode](UnreachableCode.md) | Недостижимый код | error | да | BSL LS |
| [UnsafeSafeModeMethodCall](UnsafeSafeModeMethodCall.md) | Небезопасное использование функции БезопасныйРежим() | error | да | BSL LS |
| [UnusedLocalMethod](UnusedLocalMethod.md) | Неиспользуемый локальный метод | warning | да | BSL LS |
| [UnusedLocalVariable](UnusedLocalVariable.md) | Неиспользуемая локальная переменная | warning | да | BSL LS |
| [UnusedParameters](UnusedParameters.md) | Неиспользуемый параметр | warning | да | BSL LS |
| [UsageWriteLogEvent](UsageWriteLogEvent.md) | Неверное использование метода "ЗаписьЖурналаРегистрации" | warning | да | BSL LS |
| [UseLessForEach](UseLessForEach.md) | Бесполезный перебор коллекции | error | да | BSL LS |
| [UseSystemInformation](UseSystemInformation.md) | Использование системной информации | warning | нет | BSL LS |
| [UselessTernaryOperator](UselessTernaryOperator.md) | Бесполезный тернарный оператор | warning | да | BSL LS |
| [UsingCancelParameter](UsingCancelParameter.md) | Работа с параметром "Отказ" | warning | да | BSL LS |
| [UsingExternalCodeTools](UsingExternalCodeTools.md) | Использование возможностей выполнения внешнего кода | warning | да | BSL LS |
| [UsingFindElementByString](UsingFindElementByString.md) | Использование методов "НайтиПоНаименованию", "НайтиПоКоду" и "НайтиПоНомеру" | warning | да | BSL LS |
| [UsingGoto](UsingGoto.md) | Оператор "Перейти" не должен использоваться | warning | да | BSL LS |
| [UsingHardcodeNetworkAddress](UsingHardcodeNetworkAddress.md) | Хранение ip-адресов в коде | error | да | BSL LS |
| [UsingHardcodePath](UsingHardcodePath.md) | Хранение путей к файлам в коде | error | да | BSL LS |
| [UsingHardcodeSecretInformation](UsingHardcodeSecretInformation.md) | Хранение конфиденциальной информации в коде | error | да | BSL LS |
| [UsingModalWindows](UsingModalWindows.md) | Использование модальных окон | warning | да | BSL LS |
| [UsingObjectNotAvailableUnix](UsingObjectNotAvailableUnix.md) | Использование объектов недоступных в Unix системах | error | да | BSL LS |
| [UsingServiceTag](UsingServiceTag.md) | Использование служебных тегов | warning | да | BSL LS |
| [UsingSynchronousCalls](UsingSynchronousCalls.md) | Использование синхронных вызовов | warning | да | BSL LS |
| [UsingThisForm](UsingThisForm.md) | Использование устаревшего свойства "ЭтаФорма" | warning | да | BSL LS |
| [WrongUseFunctionProceedWithCall](WrongUseFunctionProceedWithCall.md) | Некорректное использование функции ПродолжитьВызов() | error | да | BSL LS |
| [WrongUseOfRollbackTransactionMethod](WrongUseOfRollbackTransactionMethod.md) | Некорректное использование метода ОтменитьТранзакцию() | error | да | BSL LS |
| [YoLetterUsage](YoLetterUsage.md) | Использование буквы "ё" в текстах модулей | warning | да | BSL LS |
