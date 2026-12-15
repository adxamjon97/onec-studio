//! Common module rules that need the module's flags or its regions: CommonModuleInvalidType,
//! CommonModuleMissingAPI, CachedPublic, ExecuteExternalCodeInCommonModule.
use super::common_module_name::{first_token, Flags};
use super::empty_region::is_region;
use super::find_method::named_calls;
use super::{module_type, ModuleType, Rule};
use crate::module::{ancestors, is_name};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

const PUBLIC: &[&str] = &["ПрограммныйИнтерфейс", "Public"];
const INTERNAL: &[&str] = &["СлужебныйПрограммныйИнтерфейс", "Internal"];

fn common(m: &Module) -> bool {
    module_type(&m.path) == ModuleType::Common
}

fn is_method(n: Node) -> bool {
    matches!(n.kind(), "procedure_definition" | "function_definition")
}

/// Top-level regions (BSL LS "module level regions"), with their name node.
fn module_regions<'a>(m: &'a Module) -> Vec<(Node<'a>, Node<'a>)> {
    m.of_kind(&["preprocessor"])
        .into_iter()
        .filter(|p| is_region(*p) && !ancestors(*p).any(|a| is_method(a) || is_region(a)))
        .filter_map(|p| Some((p, p.child_by_field_name("name")?)))
        .collect()
}

pub mod invalid_type {
    use super::*;
    pub static RULE: Rule = Rule { key: "CommonModuleInvalidType", kind: "ERROR", severity: "MAJOR", default_on: true, check };
    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let Some(f) = Flags::of(&m.path).filter(|_| common(m)) else { return vec![] };
        // A server module: server and external connection (and the ordinary client), no server call.
        let server = !f.server_call && f.server && f.external_connection && f.client_ordinary && !f.client_managed;
        if server || f.server_call() || f.client() || f.client_server() {
            return vec![];
        }
        first_token(m).map(|rg| vec![r.at(m, rg, "Общий модуль недопустимого типа")]).unwrap_or_default()
    }
}

pub mod missing_api {
    use super::*;
    pub static RULE: Rule = Rule { key: "CommonModuleMissingAPI", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };
    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let methods = m.methods();
        if methods.is_empty() {
            return vec![];
        }
        let no_export = !methods.iter().any(|f| f.is_export());
        let no_api = !module_regions(m).iter().any(|(_, n)| is_name(m.src(*n), PUBLIC) || is_name(m.src(*n), INTERNAL));
        if !(no_export || no_api) {
            return vec![];
        }
        let msg = "Общий модуль должен иметь хотя бы один экспортный метод, а также область \"ПрограммныйИнтерфейс\" или \"СлужебныйПрограммныйИнтерфейс\".";
        first_token(m).map(|rg| vec![r.at(m, rg, msg)]).unwrap_or_default()
    }
}

pub mod cached_public {
    use super::*;
    pub static RULE: Rule = Rule { key: "CachedPublic", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };
    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        if !common(m) || !Flags::of(&m.path).is_some_and(|f| f.cached) {
            return vec![];
        }
        let methods = m.methods();
        module_regions(m)
            .into_iter()
            .filter(|(_, n)| is_name(m.src(*n), PUBLIC))
            // Methods of the region itself (not of a region inside it).
            .filter(|(p, _)| methods.iter().any(|f| ancestors(f.0).find(|a| is_region(*a)) == Some(*p)))
            .map(|(_, n)| r.node(m, n, "Переместите методы в Служебный Программный интерфейс"))
            .collect()
    }
}

pub mod execute_external_code {
    use super::*;
    pub static RULE: Rule =
        Rule { key: "ExecuteExternalCodeInCommonModule", kind: "SECURITY_HOTSPOT", severity: "CRITICAL", default_on: true, check };
    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let on_server = Flags::of(&m.path).is_some_and(|f| f.server || f.client_ordinary || f.external_connection);
        if !common(m) || !on_server {
            return vec![];
        }
        let mut nodes: Vec<Node> = m.of_kind(&["execute_statement"]);
        nodes.extend(named_calls(m, &["Вычислить", "Eval"]).into_iter().filter(|(_, global)| *global).filter_map(|(n, _)| n.parent()));
        let msg = "Выполнение произвольного кода в общем модуле на сервере является потенциальной уязвимостью";
        let mut out: Vec<Diagnostic> = nodes.into_iter().map(|n| r.node(m, n, msg)).collect();
        out.sort_by_key(|d| d.range);
        out
    }
}
