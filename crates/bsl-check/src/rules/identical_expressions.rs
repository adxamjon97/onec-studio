//! IdenticalExpressions: the same subexpression on both sides of an operator (`А = А`, `Х ИЛИ Х`).
use super::Rule;
use crate::module::tokens;
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "IdenticalExpressions", kind: "ERROR", severity: "MAJOR", default_on: true, check };
const POPULAR_DIVISORS: &[&str] = &["60", "1024"];

fn unwrap(n: Node) -> Node {
    let mut n = n;
    while matches!(n.kind(), "expression" | "parenthesized_expression") {
        match n.named_children(&mut n.walk()).find(|k| k.kind() != "line_comment") {
            Some(k) => n = k,
            None => break,
        }
    }
    n
}

fn op(m: &Module, n: Node) -> Option<String> {
    if n.kind() != "binary_expression" {
        return None;
    }
    let o = m.src(n.child_by_field_name("operator")?).to_lowercase();
    Some(match o.as_str() {
        "и" | "and" => "and".into(),
        "или" | "or" => "or".into(),
        _ => o,
    })
}

/// Operands of a chain of the same operator: `А ИЛИ Б ИЛИ В` gives `А, Б, В`.
fn chain<'a>(m: &Module, n: Node<'a>, o: &str, out: &mut Vec<Node<'a>>) {
    let n = unwrap(n);
    if op(m, n).as_deref() == Some(o) {
        chain(m, n.child_by_field_name("left").unwrap(), o, out);
        chain(m, n.child_by_field_name("right").unwrap(), o, out);
    } else {
        out.push(n);
    }
}

/// A form of the expression that ignores parentheses, case, and the order of operands of `=`, `<>`, `И`, `ИЛИ`.
fn canon(m: &Module, n: Node) -> String {
    let n = unwrap(n);
    if let Some(o) = op(m, n) {
        if matches!(o.as_str(), "=" | "<>" | "and" | "or" | "+" | "*") {
            let mut parts = Vec::new();
            chain(m, n, &o, &mut parts);
            let mut c: Vec<String> = parts.iter().map(|p| canon(m, *p)).collect();
            c.sort();
            return format!("({})", c.join(&format!(" {o} ")));
        }
        return format!("({} {o} {})", canon(m, n.child_by_field_name("left").unwrap()), canon(m, n.child_by_field_name("right").unwrap()));
    }
    if n.kind() == "unary_expression" {
        let o = n.child_by_field_name("operator").map(|x| m.src(x).to_lowercase()).unwrap_or_default();
        let a = n.child_by_field_name("argument").map(|a| canon(m, a)).unwrap_or_default();
        return format!("{o} {a}");
    }
    tokens(n)
        .iter()
        .filter(|t| t.kind() != "line_comment")
        .map(|t| {
            let in_string = t.parent().is_some_and(|p| p.kind().contains("string"));
            if in_string { m.src(*t).to_string() } else { m.src(*t).to_lowercase() }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The whole expression `n` belongs to (BSL LS reports the top-level one).
fn top(n: Node) -> Node {
    let mut n = n;
    while let Some(p) = n.parent() {
        if matches!(p.kind(), "expression" | "binary_expression" | "unary_expression" | "parenthesized_expression") {
            n = p;
        } else {
            break;
        }
    }
    n
}

fn text(m: &Module, n: Node) -> String {
    m.src(unwrap(n)).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for n in m.of_kind(&["binary_expression"]) {
        let Some(o) = op(m, n) else { continue };
        if o == "+" || o == "*" {
            continue;
        }
        // Inside a chain `А ИЛИ Б ИЛИ В` only the top node looks at the chain.
        let parent_bin = n.parent().filter(|p| p.kind() == "expression").and_then(|p| p.parent());
        if (o == "and" || o == "or") && parent_bin.is_some_and(|p| op(m, p).as_deref() == Some(o.as_str())) {
            continue;
        }
        let (Some(l), Some(rt)) = (n.child_by_field_name("left"), n.child_by_field_name("right")) else { continue };
        let operator = m.src(n.child_by_field_name("operator").unwrap()).to_string();
        let mut found: Vec<Node> = Vec::new();
        if o == "and" || o == "or" {
            let mut parts = Vec::new();
            chain(m, n, &o, &mut parts);
            let cs: Vec<String> = parts.iter().map(|p| canon(m, *p)).collect();
            for i in 0..parts.len() {
                if cs[i + 1..].contains(&cs[i]) {
                    found.push(parts[i]);
                }
            }
        } else if canon(m, l) == canon(m, rt) {
            let popular = o == "/" && {
                let u = unwrap(l);
                u.kind() == "const_expression" && POPULAR_DIVISORS.contains(&m.src(u))
            };
            if !popular {
                found.push(l);
            }
        }
        for f in found {
            out.push(r.node(
                m,
                top(n),
                format!("Слева и справа от оператора \"{operator}\" находятся одинаковые подвыражения: \"{}\"", text(m, f)),
            ));
        }
    }
    out.sort_by_key(|d| d.range);
    out
}
