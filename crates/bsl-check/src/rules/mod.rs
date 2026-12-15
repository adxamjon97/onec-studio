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
    strict::name(key)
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
    ;
    common_module_name::{cached, client, client_server, full_access, global, global_client, server_call, words},
    common_module::{invalid_type, missing_api, cached_public, execute_external_code},
    strict::{variable_value_type, statement_type_change, function_return_value_type, invocation_parameter_type, parameter_count, typed_value_to_untyped_collection, structure_constructor_value_type, structure_key_modification, method_not_found, property_not_found, doc_field_type, constructor_return_section, metadata_object_not_found, undefined_access, property_value_type},
];

/// Rules only for 1C modules (.bsl) and only for OneScript (.os), as BSL LS scopes them.
pub const OS_ONLY: &[&str] = &["UnusedParameters"];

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
        if t != ModuleType::Unknown && !types.contains(&t) {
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
        ("UnusedLocalMethod", &[Common]),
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
    ]
};

pub const BSL_ONLY: &[&str] = &[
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
