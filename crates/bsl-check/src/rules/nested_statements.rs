//! NestedStatements: more than 4 nested Если/Пока/Для/Попытка (marks the innermost).
use super::Rule;
use crate::module::kids;
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "NestedStatements", kind: "CODE_SMELL", severity: "CRITICAL", default_on: true, check };
/// BSL LS parameter `maxAllowedLevel`, default 4.
fn max() -> usize {
    crate::settings::int("NestedStatements", "maxAllowedLevel", 4)
}
const KINDS: &[&str] = &["if_statement", "while_statement", "for_statement", "for_each_statement", "try_statement"];

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    // depth-first; `last` - the most recently entered construct (as BSL LS's listener).
    fn go<'a>(n: Node<'a>, depth: usize, last: &mut Option<usize>, out: &mut Vec<Node<'a>>) {
        for k in kids(n) {
            if KINDS.contains(&k.kind()) {
                *last = Some(k.id());
                go(k, depth + 1, last, out);
                if *last == Some(k.id()) && depth + 1 > max() {
                    out.push(k);
                }
            } else {
                go(k, depth, last, out);
            }
        }
    }
    let mut found = Vec::new();
    go(m.tree.root_node(), 0, &mut None, &mut found);
    for n in found {
        out.push(r.node(m, n.child(0).unwrap(), "Превышен допустимый уровень вложенности управляющих конструкций"));
    }
    out.sort_by_key(|d| d.range);
    out
}
