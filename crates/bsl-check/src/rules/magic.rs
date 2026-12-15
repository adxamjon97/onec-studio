//! Shared by MagicNumber and MagicDate: where a literal is allowed without a named constant.
use super::usage_write_log_event::slots;
use crate::module::{ancestors, is_name, is_statement, kids, tokens};
use crate::Module;
use tree_sitter::Node;

/// The expression a literal belongs to, as a whole: up through operators, not through parentheses.
pub fn whole(e: Node) -> Node {
    let mut e = e;
    while let Some(p) = e.parent() {
        if p.kind() == "binary_expression" {
            e = p.parent().filter(|x| x.kind() == "expression").unwrap_or(p);
        } else {
            break;
        }
    }
    e
}

/// The call whose argument `e` is: (call node, argument position, arguments).
pub fn argument_of<'a>(e: Node<'a>) -> Option<(Node<'a>, usize, Vec<Option<Node<'a>>>)> {
    let args = e.parent().filter(|p| p.kind() == "arguments")?;
    let call = args.parent()?;
    let s = slots(args);
    let i = s.iter().position(|x| *x == Some(e))?;
    Some((call, i, s))
}

pub fn in_default_value(n: Node) -> bool {
    ancestors(n).any(|a| a.kind() == "parameter")
}

/// `Дата(...)`/`Date(...)` called globally.
pub fn date_call(m: &Module, call: Node) -> bool {
    call.kind() == "method_call"
        && call.prev_sibling().map_or(true, |p| p.kind() != ".")
        && call.child_by_field_name("name").is_some_and(|n| is_name(m.src(n), &["Дата", "Date"]))
}

/// The type of `Новый Тип` assigned to `var` by the first statement before `before` in its block.
fn var_type(m: &Module, stmt: Node, var: &str) -> Option<String> {
    let block = stmt.parent()?;
    for s in kids(block) {
        if s.start_byte() >= stmt.start_byte() {
            break;
        }
        if s.kind() != "assignment_statement" {
            continue;
        }
        let left = s.child_by_field_name("left")?;
        if left.kind() != "identifier" || m.src(left).to_lowercase() != var.to_lowercase() {
            continue;
        }
        let mut r = s.child_by_field_name("right")?;
        while r.kind() == "expression" {
            r = r.named_child(0)?;
        }
        if r.kind() == "binary_expression" {
            r = r.child_by_field_name("left")?;
            while r.kind() == "expression" {
                r = r.named_child(0)?;
            }
        }
        return (r.kind() == "new_expression").then(|| r.child_by_field_name("type").map(|t| m.src(t).to_string())).flatten();
    }
    None
}

/// Some(true) for a `Соответствие`, Some(false) for a `Структура`, as the receiver of `X.Вставить(...)`.
fn insert_target(m: &Module, call: Node) -> Option<bool> {
    if call.kind() != "method_call" || !call.child_by_field_name("name").is_some_and(|n| is_name(m.src(n), &["Вставить", "Insert"])) {
        return None;
    }
    let stmt = ancestors(call).find(|a| is_statement(a.kind())).filter(|s| s.kind() == "call_statement")?;
    let var = tokens(stmt).first().copied()?;
    let t = var_type(m, stmt, m.src(var))?;
    if is_name(&t, &["Соответствие", "Map"]) {
        Some(true)
    } else if is_name(&t, &["Структура", "Structure", "ФиксированнаяСтруктура", "FixedStructure"]) {
        Some(false)
    } else {
        None
    }
}

/// A value put into a structure or a map: `С.Вставить("Ключ", 5)`, `Новый Структура("А", 5)`,
/// `Соответствие.Вставить(5, ...)`.
pub fn into_structure_or_map(m: &Module, e: Node) -> bool {
    let Some((call, i, args)) = argument_of(e) else { return false };
    if let Some(map) = insert_target(m, call) {
        return i == 1 || (i == 0 && map);
    }
    if call.kind() == "new_expression" && i > 0 {
        let Some(t) = call.child_by_field_name("type").map(|t| m.src(t)) else { return false };
        if is_name(t, &["ФиксированнаяСтруктура", "FixedStructure"]) {
            return true;
        }
        if is_name(t, &["Структура", "Structure"]) {
            return args[0].and_then(|a| tokens(a).first().copied()).and_then(|t| t.parent()).is_some_and(|p| p.kind() == "string");
        }
    }
    false
}
