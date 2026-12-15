//! MissingTemporaryFileDeletion: `ПолучитьИмяВременногоФайла` without a later `УдалитьФайлы` of that name.
use super::usage_write_log_event::slots;
use super::Rule;
use crate::module::{ancestors, is_name, is_statement};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "MissingTemporaryFileDeletion", kind: "ERROR", severity: "MAJOR", default_on: true, check };
const DELETE: &[&str] = &[
    "УдалитьФайлы", "DeleteFiles", "НачатьУдалениеФайлов", "BeginDeletingFiles", "ПереместитьФайл", "MoveFile",
    "УдалитьФайлыАсинх", "DeleteFilesAsync", "ПереместитьФайлАсинх", "MoveFileAsync",
];

fn global_name<'a>(m: &'a Module, n: Node) -> Option<&'a str> {
    if n.kind() != "method_call" || n.prev_sibling().is_some_and(|p| p.kind() == ".") {
        return None;
    }
    n.child_by_field_name("name").map(|x| m.src(x))
}

fn deleted(m: &Module, block: Node, var: &str, line: usize) -> bool {
    let mut stack = vec![block];
    while let Some(x) = stack.pop() {
        if x.start_position().row > line && global_name(m, x).is_some_and(|n| is_name(n, DELETE)) {
            let args = x.child_by_field_name("arguments").map(slots).unwrap_or_default();
            if args.iter().flatten().any(|a| m.src(*a).to_lowercase() == var) {
                return true;
            }
        }
        let mut c = x.walk();
        stack.extend(x.named_children(&mut c));
    }
    false
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for c in m.of_kind(&["method_call"]) {
        if !global_name(m, c).is_some_and(|n| {
            let n = n.to_lowercase();
            n.starts_with("получитьимявременногофайла") || n.starts_with("gettempfilename")
        }) {
            continue;
        }
        let var = ancestors(c)
            .find(|a| a.kind() == "assignment_statement")
            .and_then(|a| a.child_by_field_name("left"))
            .map(|l| m.src(l).to_lowercase());
        let ok = var.is_some_and(|v| {
            let block = ancestors(c).find(|a| is_statement(a.kind())).and_then(|s| s.parent());
            block.is_some_and(|b| deleted(m, b, &v, c.start_position().row))
        });
        if !ok {
            out.push(r.node(m, c, "Нужно добавить удаление временного файла после использования"));
        }
    }
    out
}
