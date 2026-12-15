//! EmptyCodeBlock: an empty branch, loop or `Попытка` part (an empty `Исключение` is fine).
use super::Rule;
use crate::module::{is_statement, kids};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "EmptyCodeBlock", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

const MSG: &str = "Наполните блок кодом или удалите его";

fn is_code(k: &Node) -> bool {
    is_statement(k.kind()) || k.kind() == "preprocessor"
}

/// Statements between the child `from` (exclusive) and the first child for which `until` is true.
fn body_after<'a>(ks: &[Node<'a>], from: usize, until: impl Fn(&Node) -> bool) -> bool {
    ks[from + 1..].iter().take_while(|k| !until(k)).any(is_code)
}

fn leaves(n: Node) -> Vec<Node> {
    kids(n).into_iter().filter(|k| k.child_count() == 0 && k.kind() != "line_comment" && k.kind() != ";").collect()
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    // (opener token, the tokens of the construct BSL LS marks)
    let mut mark = |opener: Node, marks: Vec<Node>| {
        let line = opener.start_position().row;
        let on: Vec<_> = marks.into_iter().filter(|t| t.start_position().row == line).collect();
        if let (Some(a), Some(b)) = (on.first(), on.last()) {
            out.push(r.at(m, m.span(*a, *b), MSG));
        }
    };
    for n in m.of_kind(&["if_statement", "elseif_clause", "else_clause", "for_statement", "for_each_statement", "while_statement", "try_statement"]) {
        let ks = kids(n);
        let pos = |kind: &str| ks.iter().position(|k| k.kind() == kind);
        let clause = |k: &Node| matches!(k.kind(), "elseif_clause" | "else_clause" | "ENDIF_KEYWORD");
        match n.kind() {
            "if_statement" | "elseif_clause" => {
                let Some(t) = pos("THEN_KEYWORD") else { continue };
                if !body_after(&ks, t, clause) {
                    let marks = ks[..=t].iter().filter(|k| k.child_count() == 0 && k.kind() != "line_comment").copied().collect();
                    mark(ks[t], marks);
                }
            }
            "else_clause" => {
                if !ks.iter().any(is_code) {
                    mark(ks[0], leaves(n));
                }
            }
            "try_statement" => {
                let Some(t) = pos("TRY_KEYWORD") else { continue };
                if !body_after(&ks, t, |k| k.kind() == "EXCEPT_KEYWORD") {
                    mark(ks[t], leaves(n));
                }
            }
            _ => {
                let Some(t) = pos("DO_KEYWORD") else { continue };
                if !body_after(&ks, t, |k| k.kind() == "ENDDO_KEYWORD") {
                    mark(ks[t], leaves(n));
                }
            }
        }
    }
    out
}
