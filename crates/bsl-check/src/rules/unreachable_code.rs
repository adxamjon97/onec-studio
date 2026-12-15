//! UnreachableCode: statements after `Возврат`, `ВызватьИсключение`, `Прервать`, `Продолжить`,
//! `Перейти`, and after an `Если ... Иначе ...` (or `#Если ... #Иначе ...`) whose every branch leaves.
use super::Rule;
use crate::module::{is_statement, kids, with_semicolon};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "UnreachableCode", kind: "ERROR", severity: "MINOR", default_on: true, check };
const MSG: &str = "Исправьте алгоритм, т.к. этот код никогда не будет исполнен";
const JUMPS: &[&str] = &["return_statement", "rise_error_statement", "break_statement", "continue_statement", "goto_statement"];

fn preproc_kind(n: Node) -> Option<&'static str> {
    if n.kind() != "preprocessor" {
        return None;
    }
    let k = n.child(0)?.kind();
    if k == "PREPROC_IF_KEYWORD" {
        Some("if")
    } else if k == "PREPROC_REGION_KEYWORD" {
        Some("region")
    } else {
        None
    }
}

/// Statements of a block: regions are transparent, `#Если` is one item.
fn items<'a>(children: &[Node<'a>], out: &mut Vec<Node<'a>>) {
    for c in children {
        match preproc_kind(*c) {
            Some("region") => items(&kids(*c), out),
            Some(_) => out.push(*c),
            None if is_statement(c.kind()) && c.kind() != "empty_statement" => out.push(*c),
            None => {}
        }
    }
}

/// The blocks of statements directly in `n`, as item lists.
fn blocks(n: Node) -> Vec<Vec<Node>> {
    let ks = kids(n);
    let seps: &[&str] = match n.kind() {
        "try_statement" => &["EXCEPT_KEYWORD"],
        "preprocessor" => &["PREPROC_ELSIF_KEYWORD", "PREPROC_ELSE_KEYWORD"],
        "if_statement" => &["elseif_clause", "else_clause"],
        _ => &[],
    };
    let mut parts: Vec<Vec<Node>> = vec![vec![]];
    for k in ks {
        if seps.contains(&k.kind()) {
            parts.push(vec![]);
        } else {
            parts.last_mut().unwrap().push(k);
        }
    }
    if n.kind() == "if_statement" {
        parts.truncate(1); // the clauses are blocks of their own
    }
    parts
        .iter()
        .map(|p| {
            let mut v = Vec::new();
            items(p, &mut v);
            v
        })
        .collect()
}

fn is_container(n: Node) -> bool {
    matches!(
        n.kind(),
        "source_file" | "procedure_definition" | "function_definition" | "if_statement" | "elseif_clause" | "else_clause"
            | "while_statement" | "for_statement" | "for_each_statement" | "try_statement"
    ) || preproc_kind(n) == Some("if")
}

/// Control never comes out of `n` to the next statement.
fn leaves(n: Node) -> bool {
    if JUMPS.contains(&n.kind()) {
        return true;
    }
    let all = |bs: Vec<Vec<Node>>| bs.iter().all(|b| b.iter().any(|i| leaves(*i)));
    match n.kind() {
        "if_statement" => {
            let ks = kids(n);
            if !ks.iter().any(|k| k.kind() == "else_clause") {
                return false;
            }
            let mut bs = blocks(n);
            for c in ks.iter().filter(|k| matches!(k.kind(), "elseif_clause" | "else_clause")) {
                bs.extend(blocks(*c));
            }
            all(bs)
        }
        "try_statement" => all(blocks(n)),
        "preprocessor" if preproc_kind(n) == Some("if") => {
            kids(n).iter().any(|k| k.kind() == "PREPROC_ELSE_KEYWORD") && all(blocks(n))
        }
        _ => false,
    }
}

/// Where an item ends: its `;`, or for `#Если` the last statement inside.
fn end_of(n: Node) -> Node {
    if n.kind() == "preprocessor" {
        let mut last = None;
        for b in blocks(n) {
            if let Some(l) = b.last() {
                last = Some(end_of(*l));
            }
        }
        return last.unwrap_or(n);
    }
    with_semicolon(n)
}

type R = ((usize, usize), (usize, usize));

fn inside(rs: &[R], p: (usize, usize)) -> bool {
    rs.iter().any(|(a, b)| *a <= p && p <= *b)
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let containers: Vec<Node> = m.nodes().into_iter().filter(|n| is_container(*n)).collect();
    let mut found: Vec<R> = Vec::new();
    // After a jump: from the next statement to the end of the block.
    for c in &containers {
        for b in blocks(*c) {
            for (i, it) in b.iter().enumerate() {
                if JUMPS.contains(&it.kind()) && i + 1 < b.len() && !inside(&found, m.pos(it.start_position())) {
                    found.push((m.pos(b[i + 1].start_position()), m.pos(end_of(*b.last().unwrap()).end_position())));
                    break;
                }
            }
        }
    }
    // After a statement all of whose branches leave: the plain statements that follow.
    let mut dead: Vec<R> = Vec::new();
    for c in &containers {
        for b in blocks(*c) {
            let Some(i) = b.iter().position(|it| !JUMPS.contains(&it.kind()) && leaves(*it)) else { continue };
            for it in &b[i + 1..] {
                if !(is_statement(it.kind()) && !is_container(*it)) {
                    break;
                }
                let range = m.range(*it);
                if !inside(&found, range.0) {
                    dead.push(range);
                }
                if JUMPS.contains(&it.kind()) {
                    break;
                }
            }
        }
    }
    found.extend(dead);
    found.into_iter().map(|rg| r.at(m, rg, MSG)).collect()
}
