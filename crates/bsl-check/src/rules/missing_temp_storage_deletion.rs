//! MissingTempStorageDeletion: `ПолучитьИзВременногоХранилища(Адрес)` with no later
//! `УдалитьИзВременногоХранилища(Адрес)` (same arguments) in the method.
use super::Rule;
use crate::module::{ancestors, is_name};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "MissingTempStorageDeletion", kind: "CODE_SMELL", severity: "CRITICAL", default_on: false, check };
const GET: &[&str] = &["ПолучитьИзВременногоХранилища", "GetFromTempStorage"];
const DELETE: &[&str] = &["УдалитьИзВременногоХранилища", "DeleteFromTempStorage"];

/// A call of a global method: `Имя(...)`, not `Объект.Имя(...)`.
fn global<'a>(m: &'a Module, n: Node) -> Option<&'a str> {
    if n.kind() != "method_call" || n.prev_sibling().is_some_and(|p| p.kind() == ".") {
        return None;
    }
    n.child_by_field_name("name").map(|x| m.src(x))
}

fn args(m: &Module, n: Node) -> String {
    n.child_by_field_name("arguments").map(|a| m.compact(a)).unwrap_or_default()
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for c in m.of_kind(&["method_call"]) {
        if !global(m, c).is_some_and(|n| is_name(n, GET)) {
            continue;
        }
        let scope = ancestors(c)
            .find(|a| matches!(a.kind(), "procedure_definition" | "function_definition"))
            .unwrap_or(m.tree.root_node());
        let line = c.end_position().row;
        let want = args(m, c);
        let mut deleted = false;
        let mut stack = vec![scope];
        while let Some(x) = stack.pop() {
            if x.start_position().row > line && global(m, x).is_some_and(|n| is_name(n, DELETE)) && args(m, x) == want {
                deleted = true;
                break;
            }
            let mut w = x.walk();
            stack.extend(x.named_children(&mut w));
        }
        if !deleted {
            out.push(r.node(
                m,
                c,
                "Нужно добавить удаление данных из временного хранилища после использования, вызвав \"УдалитьИзВременногоХранилища\"",
            ));
        }
    }
    out
}
