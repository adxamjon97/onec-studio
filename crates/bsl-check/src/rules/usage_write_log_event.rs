//! UsageWriteLogEvent: `ЗаписьЖурналаРегистрации` with missing parameters, or, in `Исключение`,
//! without the `Ошибка` level and the full error description.
use super::Rule;
use crate::module::{ancestors, is_name, is_statement, kids, named};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "UsageWriteLogEvent", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

/// Call arguments by position, `None` where omitted: `(А, , )` is three.
pub fn slots(args: Node) -> Vec<Option<Node>> {
    let mut out = Vec::new();
    let mut cur = None;
    for k in kids(args) {
        match k.kind() {
            "(" | ")" => {}
            "," | "omitted_argument" => out.push(cur.take()),
            _ if k.is_named() => cur = Some(k),
            _ => {}
        }
    }
    out.push(cur);
    out
}

fn global_name<'a>(m: &'a Module, n: Node) -> Option<&'a str> {
    if n.kind() != "method_call" || n.prev_sibling().is_some_and(|p| p.kind() == ".") {
        return None;
    }
    n.child_by_field_name("name").map(|x| m.src(x))
}

fn unwrap(n: Node) -> Node {
    let mut n = n;
    while n.kind() == "expression" && n.named_child_count() == 1 {
        n = n.named_child(0).unwrap();
    }
    n
}

/// Operands of the top-level operations of an expression.
fn members<'a>(n: Node<'a>, out: &mut Vec<Node<'a>>) {
    let n = unwrap(n);
    if n.kind() == "binary_expression" {
        for f in ["left", "right"] {
            if let Some(x) = n.child_by_field_name(f) {
                members(x, out);
            }
        }
    } else {
        out.push(n);
    }
}

fn all_calls<'a>(n: Node<'a>, out: &mut Vec<Node<'a>>) {
    if n.kind() == "method_call" {
        out.push(n);
    }
    for k in named(n) {
        all_calls(k, out);
    }
}

/// `ОбработкаОшибок.Метод(...)`.
fn on_error_processing(m: &Module, call: Node) -> bool {
    call.prev_sibling().is_some_and(|p| p.kind() == ".")
        && call.parent().filter(|p| p.kind() == "call_expression").and_then(|p| p.named_child(0)).is_some_and(|a| {
            a.kind() == "access" && a.named_child_count() == 1 && is_name(m.src(a), &["ОбработкаОшибок", "ErrorProcessing"])
        })
}

fn name_is(m: &Module, call: Node, names: &[&str]) -> bool {
    call.child_by_field_name("name").is_some_and(|x| is_name(m.src(x), names))
}

/// The level is `УровеньЖурналаРегистрации.Ошибка`, a plain variable, or not a name at all.
fn error_level(m: &Module, n: Node) -> bool {
    let n = unwrap(n);
    match n.kind() {
        "identifier" => true,
        "property_access" => {
            let ks = named(n);
            ks.len() == 2
                && ks[0].kind() == "access"
                && ks[0].named_child_count() == 1
                && is_name(m.src(ks[0]), &["УровеньЖурналаРегистрации", "EventLogLevel"])
                && ks[1].kind() == "property"
                && is_name(m.src(ks[1]), &["Ошибка", "Error"])
        }
        // `Объект.Метод()`: a name with accessors that is not the error level
        "call_expression" => false,
        _ => true,
    }
}

/// Statements directly in the block that holds `n`.
fn block_of(n: Node) -> Vec<Node> {
    let Some(s) = ancestors(n).find(|a| is_statement(a.kind())) else { return vec![] };
    let Some(p) = s.parent() else { return vec![] };
    let mut ks = kids(p);
    if p.kind() == "try_statement" {
        // the `Исключение` part only
        if let Some(i) = ks.iter().position(|k| k.kind() == "EXCEPT_KEYWORD") {
            if s.start_byte() > ks[i].start_byte() {
                ks = ks[i + 1..].to_vec();
            } else {
                ks.truncate(i);
            }
        }
    }
    ks.into_iter().filter(|k| is_statement(k.kind())).collect()
}

fn valid_comment(m: &Module, block: &[Node], e: Node, check_assignment: bool) -> bool {
    let mut calls = Vec::new();
    all_calls(e, &mut calls);
    let detail = calls.iter().any(|c| {
        name_is(m, *c, &["ПодробноеПредставлениеОшибки", "DetailErrorDescription"])
            && (global_name(m, *c).is_some() || on_error_processing(m, *c))
            && {
                let mut inner = Vec::new();
                all_calls(*c, &mut inner);
                inner.iter().any(|i| global_name(m, *i).is_some_and(|x| is_name(x, &["ИнформацияОбОшибке", "ErrorInfo"])))
            }
    });
    if detail {
        return true;
    }
    let short = calls.iter().any(|c| {
        (global_name(m, *c).is_some() && name_is(m, *c, &["ОписаниеОшибки", "ErrorDescription"]))
            || (name_is(m, *c, &["КраткоеПредставлениеОшибки", "BriefErrorDescription"])
                && (global_name(m, *c).is_some() || on_error_processing(m, *c)))
    });
    if short {
        return false;
    }
    let mut ms = Vec::new();
    members(e, &mut ms);
    ms.iter().all(|x| {
        let mut x = *x;
        while x.kind() == "unary_expression" {
            match x.child_by_field_name("argument") {
                Some(a) => x = unwrap(a),
                None => break,
            }
        }
        match x.kind() {
            "const_expression" | "parenthesized_expression" => false,
            _ if !check_assignment => false,
            _ => {
                // A variable set by the first statement of the block is checked by its value.
                let name = m.src(x);
                match block.first().filter(|s| s.kind() == "assignment_statement") {
                    Some(a) if a.child_by_field_name("left").is_some_and(|l| m.src(l).to_lowercase() == name.to_lowercase()) => {
                        a.child_by_field_name("right").map_or(true, |r| valid_comment(m, block, r, false))
                    }
                    _ => true,
                }
            }
        }
    })
}

fn in_except(n: Node) -> bool {
    let mut child = n;
    for a in ancestors(n) {
        if a.kind() == "try_statement" {
            if let Some(e) = kids(a).into_iter().find(|k| k.kind() == "EXCEPT_KEYWORD") {
                if child.start_byte() > e.start_byte() {
                    return true;
                }
            }
        }
        child = a;
    }
    false
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for c in m.of_kind(&["method_call"]) {
        if !global_name(m, c).is_some_and(|x| is_name(x, &["ЗаписьЖурналаРегистрации", "WriteLogEvent"])) {
            continue;
        }
        let Some(args) = c.child_by_field_name("arguments") else { continue };
        let p = slots(args);
        let msg = if p.len() < 5 {
            Some("Неверное число параметров метода")
        } else if p[1].is_none() {
            Some("Не указан 2й параметр с типом \"УровеньЖурналаРегистрации\"")
        } else if p[4].is_none() {
            Some("Не указан 5й параметр \"Комментарий\"")
        } else if in_except(c) {
            if !error_level(m, p[1].unwrap()) {
                Some("Нужно указывать уровень \"Ошибка\" при записи в журнал регистрации внутри блока Исключение-КонецПопытки")
            } else {
                let block = block_of(c);
                let raises = block.iter().any(|s| s.kind() == "rise_error_statement");
                if !raises && !valid_comment(m, &block, p[4].unwrap(), true) {
                    Some("В тексте комментария нет вызова \"ПодробноеПредставлениеОшибки(ИнформацияОбОшибке())\"")
                } else {
                    None
                }
            }
        } else {
            None
        };
        if let Some(msg) = msg {
            out.push(r.node(m, c, msg));
        }
    }
    out
}
