//! MissingSpace: no space left or right of an operator, a keyword, or right of `,` and `;`.
use super::Rule;
use crate::module::leaves;
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "MissingSpace", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

const RIGHT: &[&str] = &[",", ";"];
const LEFT_RIGHT: &[&str] = &["+", "-", "*", "/", "=", "%", "<", ">", "<>", "<=", ">="];
const UNARY: &[&str] = &["+", "-", "*", "/", "=", "%", "<", ">", "(", "[", ",", "Возврат", "Return", "<>", "<=", ">="];
const KW_LEFT: &[&str] = &["EXPORT_KEYWORD", "THEN_KEYWORD", "DO_KEYWORD"];
const KW_RIGHT: &[&str] = &["IF_KEYWORD", "ELSIF_KEYWORD", "WHILE_KEYWORD", "FOR_KEYWORD", "EACH_KEYWORD"];
const KW_LEFT_RIGHT: &[&str] = &["TO_KEYWORD", "IN_KEYWORD"];

#[derive(PartialEq)]
enum Need {
    Left,
    Right,
    Both,
}

fn need(m: &Module, l: Node) -> Option<Need> {
    let t = m.src(l);
    let kind = l.kind();
    if KW_LEFT.contains(&kind) {
        return Some(Need::Left);
    }
    if KW_RIGHT.contains(&kind) || RIGHT.contains(&t) {
        return Some(Need::Right);
    }
    if KW_LEFT_RIGHT.contains(&kind) || LEFT_RIGHT.contains(&t) {
        return Some(Need::Both);
    }
    if kind == "operator" {
        return match t.to_lowercase().as_str() {
            "не" | "not" => Some(Need::Right),
            "и" | "или" | "and" | "or" => Some(Need::Both),
            _ => None,
        };
    }
    None
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut toks: Vec<Node> = Vec::new();
    leaves(m.tree.root_node(), &mut |l| {
        if l.kind() != "string_content" && l.end_byte() > l.start_byte() {
            toks.push(l)
        }
    });
    let text = m.text.as_bytes();
    let mut out = Vec::new();
    for (i, l) in toks.iter().enumerate() {
        let Some(need) = need(m, *l) else { continue };
        // Preprocessor lines have tokens of their own in BSL LS.
        if m.line(l.start_position().row).trim_start().starts_with('#') {
            continue;
        }
        let (a, b) = (l.start_byte(), l.end_byte());
        let no_left = a > 0 && {
            let p = m.text[..a].chars().next_back().unwrap();
            !p.is_whitespace() && p != '('
        };
        let t = m.src(*l);
        let unary = (t == "+" || t == "-")
            && toks[..i].last().is_none_or(|p| UNARY.contains(&m.src(*p)));
        let no_right = !unary && b < text.len() && !m.text[b..].chars().next().unwrap().is_whitespace();
        let side = match need {
            Need::Left if no_left => "Слева",
            Need::Right if no_right => "Справа",
            Need::Both if no_left && no_right => "Слева и справа",
            Need::Both if no_left => "Слева",
            Need::Both if no_right => "Справа",
            _ => continue,
        };
        out.push(r.node(m, *l, format!("{side} от '{t}' не хватает пробела")));
    }
    out
}
