//! Правила на дереве разбора: перенос диагностик BSL Language Server (LGPL-3.0-or-later, см. NOTICE.md).
//! Ключи, тип и важность - как в BSL LS и в его SonarQube-плагине.
use crate::{Diagnostic, Level, Module, Severity};

pub struct Rule {
    pub key: &'static str,
    /// SonarQube type: ERROR, VULNERABILITY, SECURITY_HOTSPOT, CODE_SMELL.
    pub kind: &'static str,
    /// SonarQube severity: BLOCKER, CRITICAL, MAJOR, MINOR, INFO.
    pub severity: &'static str,
    /// On in BSL LS by default.
    pub default_on: bool,
    pub check: fn(&Module, &Rule) -> Vec<Diagnostic>,
}

impl Rule {
    pub fn level(&self) -> Level {
        Level::of(self.kind, self.severity)
    }
    /// The LSP severity BSL LS reports.
    pub fn lsp(&self) -> Severity {
        match self.severity {
            "BLOCKER" | "CRITICAL" => Severity::Error,
            "MAJOR" => Severity::Warning,
            "MINOR" => Severity::Information,
            _ => Severity::Hint,
        }
    }
    pub fn at(
        &self,
        m: &Module,
        range: ((usize, usize), (usize, usize)),
        msg: impl Into<String>,
    ) -> Diagnostic {
        m.diag(self.key, self.lsp(), range, msg)
    }
    pub fn node(&self, m: &Module, n: tree_sitter::Node, msg: impl Into<String>) -> Diagnostic {
        self.at(m, m.range(n), msg)
    }
}

/// The Russian name of a strict typing rule (`Strict*`).
pub fn strict_name(key: &str) -> Option<&'static str> {
    strict::name(key).or_else(|| own_name(key))
}

/// The Russian names of our own rules (not in BSL LS): from ITS and 1C:Code style V8 advice.
pub fn own_name(key: &str) -> Option<&'static str> {
    Some(match key {
        "TempTableWithoutIndex" => "Временная таблица в нескольких соединениях без индекса",
        "SingleRecordWithoutTop" => "Читается одна запись запроса без ПЕРВЫЕ 1",
        "ServerMethodWithoutContext" => "Серверный метод формы без обращения к форме (&НаСервереБезКонтекста)",
        "StringForExchange" => "Строка() даты или числа в данных для обмена (XMLСтрока)",
        "GetObjectInLoop" => "ПолучитьОбъект() в цикле только для чтения",
        "LineWrapStd444" => "Перенос выражений по стандарту ИТС #std444",
        "SelectionLoopBreak" => "Цикл по выборке, который всегда прерывается на первой записи",
        "CompositeFieldDereference" => "Поле через точку от поля составного типа (ВЫРАЗИТЬ)",
        _ => return None,
    })
}

/// One file per rule; after `;`, files holding a family of rules (`file::{rule, ...}`).
macro_rules! rules {
    ($($m:ident),* $(,)? ; $($g:ident :: { $($s:ident),* $(,)? }),* $(,)?) => {
        $(mod $m;)*
        $(mod $g;)*
        pub static ALL: &[&Rule] = &[$(&$m::RULE,)* $($(&$g::$s::RULE,)*)*];
    };
}

mod find_method;

/// Is a module text a password-protected module (no code in the dump)?
pub fn is_protected(text: &str) -> bool {
    protected_module::is_protected(text)
}
mod stmt_stream;
mod if_else_duplicated;
mod magic;
mod doc;

rules![
    ordinary_app_support,
    common_module_assign,
    function_out_parameter,
    using_synchronous_calls,
    using_modal_windows,
    global_context_method_collision8312,
    server_calls_in_form_events,
    redundant_access_to_object,
    server_side_export_form_method,
    command_module_export_methods,
    this_object_assign,
    commented_code,
    missing_space,
    compilation_directive_lost,
    function_returns_same_primitive,
    all_function_path_must_have_return,
    code_out_of_region,
    unused_local_method,
    duplicated_insertion_into_collection,
    missed_required_parameter,
    missing_parameter_description,
    missing_returned_value_description,
    strict_types,
    public_methods_description,
    missing_variables_description,
    non_export_methods_in_api_region,
    non_standard_region,
    compare_with_boolean,
    incorrect_use_of_str_template,
    magic_number,
    magic_date,
    identical_expressions,
    compilation_directive_need_less,
    unused_local_variable,
    rewrite_method_parameter,
    missing_temporary_file_deletion,
    timeouts_in_external_resources,
    usage_write_log_event,
    execute_external_code,
    is_in_role_method,
    using_hardcode_secret_information,
    using_hardcode_network_address,
    unreachable_code,
    style_element_constructors,
    crazy_multiline_string,
    excessive_auto_test_check,
    using_this_form,
    parse_error,
    code_block_before_sub,
    deprecated_current_date,
    deprecated_type_managed_form,
    empty_code_block,
    empty_region,
    empty_statement,
    export_variables,
    form_data_to_value,
    function_name_starts_with_get,
    self_assign,
    get_form_method,
    os_users_method,
    if_condition_complexity,
    if_else_if_ends_with_else,
    method_size,
    nested_ternary_operator,
    number_of_params,
    number_of_values_in_structure_constructor,
    one_statement_per_line,
    semicolon_presence,
    several_compiler_directives,
    ternary_operator_usage,
    too_many_returns,
    try_number,
    unary_plus_in_concatenation,
    unknown_preprocessor_symbol,
    use_system_information,
    useless_ternary_operator,
    using_object_not_available_unix,
    temp_files_dir,
    self_insertion,
    begin_transaction_before_try_catch,
    commit_transaction_outside_try_catch,
    pairing_broken_transaction,
    wrong_use_of_rollback_transaction_method,
    missing_code_try_catch_ex,
    deleting_collection_item,
    bad_exception_category,
    wrong_use_function_proceed_with_call,
    unsafe_safe_mode_method_call,
    function_should_have_return,
    unused_parameters,
    duplicate_string_literal,
    using_hardcode_path,
    duplicate_region,
    extra_commas,
    number_of_optional_params,
    order_of_params,
    procedure_returns_value,
    using_goto,
    using_cancel_parameter,
    deprecated_find,
    deprecated_message,
    using_find_element_by_string,
    external_app_starting,
    file_system_access,
    internet_access,
    set_privileged_mode,
    disable_safe_mode,
    using_external_code_tools,
    use_less_for_each,
    double_negatives,
    nested_statements,
    nested_function_in_parameters,
    nested_constructors_in_structure_declaration,
    if_else_duplicated_condition,
    if_else_duplicated_code_block,
    transferring_parameters_between_client_and_server,
    common_module_variables,
    deprecated_attributes8312,
    unavailable_member_call,
    data_exchange_loading,
    missing_temp_storage_deletion,
    code_after_async_call,
    unsafe_find_by_code,
    deprecated_method_call,
    bad_words,
    reserved_parameter_names,
    missing_common_module_method,
    privileged_module_method_call,
    protected_module,
    assign_to_read_only_property,
    selection_loop_break,
    single_record_without_top,
    server_method_without_context,
    string_for_exchange,
    get_object_in_loop,
    line_wrap_std444,
    unknown_member,
    typo,
    ;
    common_module_name::{cached, client, client_server, full_access, global, global_client, server_call, words},
    common_module::{invalid_type, missing_api, cached_public, execute_external_code},
    service_handler::{http, web},
    event_handler_outside_event_region::{outside_region, invalid_signature},
    multilingual_string::{has_all_declared_languages, using_with_template},
    query::{select_top_without_order_by, assign_alias_fields_in_query, query_nested_fields_by_dot, full_outer_join_query, union_all, join_with_sub_query, join_with_virtual_table, logical_or_in_the_where_section_of_query, logical_or_in_join_query_section, query_parse_error, multiline_string_in_query, using_like_in_query, incorrect_use_like_in_query, virtual_table_call_without_parameters, ref_overuse, fields_from_joins_without_is_null, query_to_missing_metadata, composite_field_dereference, temp_table_without_index},
    strict::{variable_value_type, statement_type_change, function_return_value_type, invocation_parameter_type, parameter_count, typed_value_to_untyped_collection, structure_constructor_value_type, structure_key_modification, method_not_found, property_not_found, doc_field_type, constructor_return_section, metadata_object_not_found, undefined_access, property_value_type},
];

/// Rules only for 1C modules (.bsl) and only for OneScript (.os), as BSL LS scopes them.
pub const OS_ONLY: &[&str] = &["UnusedParameters"];

static IN_CONFIGURATION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The checked folder holds a configuration (as BSL LS sees it): a module outside it is then of an
/// unknown kind, and rules meant for some kinds of modules skip it.
pub fn set_configuration(yes: bool) {
    IN_CONFIGURATION.store(yes, std::sync::atomic::Ordering::Relaxed);
}

fn in_configuration() -> bool {
    IN_CONFIGURATION.load(std::sync::atomic::Ordering::Relaxed)
}

/// Does a rule apply to this file (by its extension)?
pub fn applies(key: &str, path: &str) -> bool {
    // Rules for features of a newer platform: off when the configuration's compatibility mode is older.
    if let Some((_, need)) = COMPAT.iter().find(|(k, _)| *k == key) {
        if crate::config::compatibility(path).is_some_and(|have| have < *need) {
            return false;
        }
    }
    let os = path.to_lowercase().ends_with(".os");
    if let Some((_, types)) = MODULES.iter().find(|(k, _)| *k == key) {
        let t = module_type(path);
        if (t != ModuleType::Unknown || in_configuration()) && !types.contains(&t) {
            return false;
        }
    }
    if OS_ONLY.contains(&key) {
        return os;
    }
    if BSL_ONLY.contains(&key) {
        return !os;
    }
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleType {
    Form,
    Object,
    Manager,
    RecordSet,
    Command,
    Common,
    ManagedApplication,
    OrdinaryApplication,
    Session,
    ExternalConnection,
    ValueManager,
    HttpService,
    WebService,
    Unknown,
}

/// An ordinary (not managed) form: its `Form.bin` lies next to the module.
/// XML dump: Forms/Ф/Ext/Form/Module.bsl + Forms/Ф/Ext/Form.bin; EDT: Forms/Ф/Module.bsl + Form.bin.
pub fn ordinary_form(path: &str) -> bool {
    let p = std::path::Path::new(path);
    p.parent().is_some_and(|d| d.join("Form.bin").exists() || d.with_extension("bin").exists())
}

/// The kind of module, from its place in an EDT or XML configuration dump.
/// A loose file is `Unknown`, and then every rule applies (as in BSL LS).
pub fn module_type(path: &str) -> ModuleType {
    use ModuleType::*;
    if in_configuration() && crate::config::root_file(path).is_none() {
        return Unknown;
    }
    let p = format!("/{}", path.replace('\\', "/"));
    let file = p.rsplit('/').next().unwrap_or("");
    let file = file.strip_suffix(".bsl").unwrap_or(file);
    match file {
        "ObjectModule" => Object,
        "ManagerModule" => Manager,
        "RecordSetModule" => RecordSet,
        "CommandModule" => Command,
        "ManagedApplicationModule" => ManagedApplication,
        "OrdinaryApplicationModule" => OrdinaryApplication,
        "SessionModule" => Session,
        "ExternalConnectionModule" => ExternalConnection,
        "ValueManagerModule" => ValueManager,
        "Module" if p.contains("/Forms/") || p.contains("/Form/") => Form,
        "Module" if p.contains("/CommonModules/") => Common,
        "Module" if p.contains("/CommonForms/") => Form,
        "Module" if p.contains("/HTTPServices/") => HttpService,
        "Module" if p.contains("/WebServices/") => WebService,
        _ => Unknown,
    }
}

/// Rules that BSL LS runs only in some kinds of modules.
/// The compatibility mode a rule needs (BSL LS `compatibilityMode`).
const COMPAT: &[(&str, (u32, u32, u32))] = &[
    ("CodeOutOfRegion", (8, 3, 1)),
    ("DeprecatedAttributes8312", (8, 3, 12)),
    ("DeprecatedFind", (8, 3, 6)),
    ("DeprecatedTypeManagedForm", (8, 3, 14)),
    ("DuplicateRegion", (8, 3, 1)),
    ("GlobalContextMethodCollision8312", (8, 3, 12)),
    ("NonStandardRegion", (8, 3, 1)),
    ("ThisObjectAssign", (8, 3, 3)),
    ("UnsafeSafeModeMethodCall", (8, 3, 1)),
    ("UsingModalWindows", (8, 3, 3)),
    ("UsingThisForm", (8, 3, 3)),
    ("UsingSynchronousCalls", (8, 3, 3)),
];

const MODULES: &[(&str, &[ModuleType])] = {
    use ModuleType::*;
    &[
        ("OrdinaryAppSupport", &[Session]),
        ("UsingThisForm", &[Form]),
        // BSL LS also checks modules of an unknown kind (outside the configuration) for unused methods
        ("UnusedLocalMethod", &[Common, Unknown]),
        ("CommonModuleMissingAPI", &[Common]),
        ("ServerCallsInFormEvents", &[Form]),
        ("RedundantAccessToObject", &[Common, Object, Manager, Form, RecordSet]),
        ("ThisObjectAssign", &[Common, Form]),
        ("CommandModuleExportMethods", &[Command]),
        ("ServerSideExportFormMethod", &[Form]),
        ("CompilationDirectiveLost", &[Form, Command]),
        (
            "CompilationDirectiveNeedLess",
            &[Common, ExternalConnection, ManagedApplication, Manager, Object, OrdinaryApplication, RecordSet, Session, ValueManager],
        ),
        (
            "ExecuteExternalCode",
            &[Command, ExternalConnection, Form, HttpService, Object, OrdinaryApplication, RecordSet, ValueManager, WebService, Session],
        ),
        ("ExcessiveAutoTestCheck", &[Form, Object, RecordSet, Common]),
        ("DataExchangeLoading", &[Object, RecordSet, ValueManager]),
        ("CommonModuleVariables", &[Common]),
        ("CodeAfterAsyncCall", &[Command, Form, ManagedApplication]),
        ("ServerMethodWithoutContext", &[Form]),
    ]
};

pub const BSL_ONLY: &[&str] = &[
    "DataExchangeLoading", "CommonModuleVariables", "CodeAfterAsyncCall", "UnsafeFindByCode", "DeprecatedMethodCall", "MissingCommonModuleMethod", "PrivilegedModuleMethodCall", "ProtectedModule", "AssignToReadOnlyProperty", "EventHandlerOutsideEventRegion", "EventHandlerInvalidSignature", "WrongHttpServiceHandler", "QueryToMissingMetadata", "CompositeFieldDereference", "WrongWebServiceHandler", "DeprecatedAttributes8312", "UnavailableMemberCall",
    "MultilingualStringHasAllDeclaredLanguages", "MultilingualStringUsingWithTemplate",
    "SelectTopWithoutOrderBy", "AssignAliasFieldsInQuery", "QueryNestedFieldsByDot", "FullOuterJoinQuery", "UnionAll",
    "JoinWithSubQuery", "JoinWithVirtualTable", "LogicalOrInTheWhereSectionOfQuery", "LogicalOrInJoinQuerySection",
    "QueryParseError", "MultilineStringInQuery", "UsingLikeInQuery", "IncorrectUseLikeInQuery", "VirtualTableCallWithoutParameters", "RefOveruse", "FieldsFromJoinsWithoutIsNull",
    "OrdinaryAppSupport",
    "UsingModalWindows", "UsingSynchronousCalls", "ServerCallsInFormEvents", "RedundantAccessToObject", "CompilationDirectiveLost", "ThisObjectAssign", "CommandModuleExportMethods", "ServerSideExportFormMethod", "CodeOutOfRegion", "DeprecatedCurrentDate", "DeprecatedTypeManagedForm", "FormDataToValue", "GetFormMethod", "IsInRoleMethod",
    "OSUsersMethod", "TempFilesDir", "DeprecatedFind", "DeprecatedMessage", "UsingFindElementByString", "ExternalAppStarting", "FileSystemAccess", "SetPrivilegedMode", "DisableSafeMode", "UnsafeSafeModeMethodCall", "UsingHardcodePath", "UsingHardcodeSecretInformation",
    "UsingObjectNotAvailableUnix", "UselessTernaryOperator", "WrongUseFunctionProceedWithCall",
    "WrongUseOfRollbackTransactionMethod", "BadExceptionCategory", "StyleElementConstructors", "UsingThisForm", "ExecuteExternalCode", "CompilationDirectiveNeedLess", "NonStandardRegion",
];

/// The rule with this key.
pub fn find(key: &str) -> Option<&'static Rule> {
    ALL.iter().copied().find(|r| r.key == key)
}
