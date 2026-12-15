//! The strict typing of 1C:EDT (`//@strict-types`): the type checks of `crate::types::infer`, one rule per
//! check so each can be turned off on its own. The names follow 1C:Code style V8 (`strict.check`).
use super::Rule;
use crate::types::infer::{self, analyze};
use crate::{Diagnostic, Module};

fn findings(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    analyze(m)
        .iter()
        .filter(|f| f.rule == r.key)
        .map(|f| r.at(m, (m.pos_of_byte(f.at.0), m.pos_of_byte(f.at.1)), format!("Строгая типизация: {}", f.msg)))
        .collect()
}

macro_rules! strict_rules {
    ($($m:ident = $key:path, $sev:literal;)*) => {
        $(pub mod $m {
            use super::*;
            pub static RULE: Rule = Rule { key: $key, kind: "ERROR", severity: $sev, default_on: true, check: findings };
        })*
    };
}

strict_rules! {
    variable_value_type = infer::VARIABLE_VALUE_TYPE, "MAJOR";
    statement_type_change = infer::STATEMENT_TYPE_CHANGE, "MAJOR";
    function_return_value_type = infer::FUNCTION_RETURN_VALUE_TYPE, "MAJOR";
    invocation_parameter_type = infer::INVOCATION_PARAMETER_TYPE, "MAJOR";
    parameter_count = infer::PARAMETER_COUNT, "CRITICAL";
    typed_value_to_untyped_collection = infer::TYPED_VALUE_TO_UNTYPED_COLLECTION, "MINOR";
    structure_constructor_value_type = infer::STRUCTURE_CONSTRUCTOR_VALUE_TYPE, "MINOR";
    structure_key_modification = infer::STRUCTURE_KEY_MODIFICATION, "MAJOR";
    method_not_found = infer::METHOD_NOT_FOUND, "CRITICAL";
    property_not_found = infer::PROPERTY_NOT_FOUND, "CRITICAL";
    doc_field_type = infer::DOC_FIELD_TYPE, "MINOR";
    constructor_return_section = infer::CONSTRUCTOR_RETURN_SECTION, "MAJOR";
    metadata_object_not_found = infer::METADATA_OBJECT_NOT_FOUND, "CRITICAL";
    undefined_access = infer::UNDEFINED_ACCESS, "MAJOR";
    property_value_type = infer::PROPERTY_VALUE_TYPE, "MAJOR";
}

/// The Russian names of the strict typing rules (as the lists of rules show them).
pub fn name(key: &str) -> Option<&'static str> {
    Some(match key {
        "StrictTypes" => "Строгая типизация: описания методов с типами",
        infer::VARIABLE_VALUE_TYPE => "Строгая типизация: переменная без типа",
        infer::STATEMENT_TYPE_CHANGE => "Строгая типизация: тип переменной заменён",
        infer::FUNCTION_RETURN_VALUE_TYPE => "Строгая типизация: возвращаемое значение не совпадает с описанием",
        infer::INVOCATION_PARAMETER_TYPE => "Строгая типизация: тип параметра вызова не пересекается с описанным",
        infer::PARAMETER_COUNT => "Строгая типизация: слишком много параметров вызова",
        infer::TYPED_VALUE_TO_UNTYPED_COLLECTION => "Строгая типизация: типизированное значение в нетипизированную коллекцию",
        infer::STRUCTURE_CONSTRUCTOR_VALUE_TYPE => "Строгая типизация: ключ конструктора структуры без значения",
        infer::STRUCTURE_KEY_MODIFICATION => "Строгая типизация: изменение ключей структуры вне конструктора",
        infer::METHOD_NOT_FOUND => "Строгая типизация: метод не найден у типа",
        infer::PROPERTY_NOT_FOUND => "Строгая типизация: свойство не найдено у типа",
        infer::DOC_FIELD_TYPE => "Строгая типизация: поле описания без типа",
        infer::CONSTRUCTOR_RETURN_SECTION => "Строгая типизация: ключи конструктора не совпадают с описанием",
        infer::METADATA_OBJECT_NOT_FOUND => "Строгая типизация: объекта метаданных нет в конфигурации",
        infer::UNDEFINED_ACCESS => "Строгая типизация: обращение к значению, которое может быть Неопределено",
        infer::PROPERTY_VALUE_TYPE => "Строгая типизация: реквизиту присваивается значение другого типа",
        _ => return None,
    })
}
