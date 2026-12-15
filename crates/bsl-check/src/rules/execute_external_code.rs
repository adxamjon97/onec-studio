//! ExecuteExternalCode: `Выполнить`/`Вычислить` of arbitrary code outside client-only methods.
use super::find_method::named_calls;
use super::Rule;
use crate::module::{is_name};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "ExecuteExternalCode", kind: "VULNERABILITY", severity: "CRITICAL", default_on: true, check };
const MSG: &str = "Запрещено выполнение произвольного кода на сервере";

fn client_only(m: &Module, n: Node) -> bool {
    m.method_of(n).is_some_and(|f| f.annotations().iter().any(|a| is_name(m.src(*a).trim_start_matches('&'), &["НаКлиенте", "AtClient"])))
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut nodes: Vec<Node> = m.of_kind(&["execute_statement"]);
    nodes.extend(named_calls(m, &["Вычислить", "Eval"]).into_iter().filter(|(_, global)| *global).filter_map(|(n, _)| n.parent()));
    let mut out: Vec<Diagnostic> = nodes.into_iter().filter(|n| !client_only(m, *n)).map(|n| r.node(m, n, MSG)).collect();
    out.sort_by_key(|d| d.range);
    out
}
