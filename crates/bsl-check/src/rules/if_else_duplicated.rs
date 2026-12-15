//! Shared by IfElseDuplicatedCondition and IfElseDuplicatedCodeBlock: the branches of an Если.
use crate::module::{is_statement, kids, tokens};
use crate::Module;
use tree_sitter::Node;

/// Branches of an if statement: (condition, statements) - `Иначе` has no condition.
pub fn branches(n: Node) -> Vec<(Option<Node>, Vec<Node>)> {
    let mut out = Vec::new();
    let ks = kids(n);
    let cond = ks.iter().find(|k| k.kind() == "expression").copied();
    let first: Vec<Node> = ks.iter().take_while(|k| !matches!(k.kind(), "elseif_clause" | "else_clause" | "ENDIF_KEYWORD")).copied().collect();
    out.push((cond, body(&first)));
    for c in ks.iter().filter(|k| matches!(k.kind(), "elseif_clause" | "else_clause")) {
        let cks = kids(*c);
        let cond = if c.kind() == "elseif_clause" { cks.iter().find(|k| k.kind() == "expression").copied() } else { None };
        out.push((cond, body(&cks)));
    }
    out
}

fn body<'a>(ks: &[Node<'a>]) -> Vec<Node<'a>> {
    let mut v = Vec::new();
    for k in ks {
        if is_statement(k.kind()) || k.kind() == "preprocessor" {
            v.push(*k);
            if let Some(s) = k.next_sibling().filter(|s| s.kind() == ";") {
                v.push(s);
            }
        }
    }
    v
}

/// Token texts: names in any case, string literals as written.
pub fn text(m: &Module, nodes: &[Node]) -> Vec<String> {
    let literal = |t: Node| t.kind().contains("string") || t.parent().is_some_and(|p| p.kind().contains("string"));
    nodes.iter().flat_map(|n| tokens(*n)).map(|t| if literal(t) { m.src(t).to_string() } else { m.src(t).to_lowercase() }).collect()
}
