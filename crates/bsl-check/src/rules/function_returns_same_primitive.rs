//! FunctionReturnsSamePrimitive: every `Возврат` of a function returns the same constant.
use super::Rule;
use crate::module::{kids, leaves};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "FunctionReturnsSamePrimitive", kind: "ERROR", severity: "MAJOR", default_on: true, check };
const MSG: &str = "Проверьте правильность возврата одного и того же примитивного значения в функции";
const NAMES: &[&str] = &["identifier", "method_call", "new_expression", "ternary_expression"];

fn all(n: Node) -> Vec<Node> {
    let mut out = Vec::new();
    let mut stack = vec![n];
    while let Some(x) = stack.pop() {
        out.push(x);
        stack.extend(kids(x));
    }
    out
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods().into_iter().filter(|f| f.is_function()) {
        let name = m.src(f.name()).to_lowercase();
        if name.starts_with("подключаемый_") || name.starts_with("attachable_") {
            continue;
        }
        let returns: Vec<Node> = all(f.0).into_iter().filter(|n| n.kind() == "return_statement").collect();
        if returns.len() < 2 {
            continue;
        }
        let exprs: Vec<Node> = returns.iter().filter_map(|n| n.child_by_field_name("result")).collect();
        if !exprs.iter().any(|e| !all(*e).iter().any(|x| NAMES.contains(&x.kind()))) {
            continue;
        }
        let mut texts: Vec<String> = exprs
            .iter()
            .map(|e| {
                let mut s = String::new();
                leaves(*e, &mut |l| {
                    if l.kind() != "line_comment" {
                        s.push_str(m.src(l))
                    }
                });
                s.to_uppercase()
            })
            .collect();
        texts.dedup();
        texts.sort();
        texts.dedup();
        if texts.len() == 1 {
            out.push(r.node(m, f.name(), MSG));
        }
    }
    out
}
