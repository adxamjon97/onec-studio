//! DataExchangeLoading: `ПередЗаписью`/`ПриЗаписи`/`ПередУдалением` of an object (or record set, value
//! manager) without `Если ОбменДанными.Загрузка Тогда Возврат;` at the start.
use super::Rule;
use crate::module::kids;
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "DataExchangeLoading", kind: "ERROR", severity: "CRITICAL", default_on: true, check };

const HANDLERS: &[&str] = &["передзаписью", "призаписи", "передудалением", "beforewrite", "beforedelete", "onwrite"];

/// `Если ...ОбменДанными.Загрузка... Тогда ... Возврат ... КонецЕсли` (the first branch).
fn load_check(m: &Module, s: Node) -> bool {
    if s.kind() != "if_statement" {
        return false;
    }
    let ks = kids(s);
    let Some(cond) = ks.iter().find(|k| k.kind() == "expression" || k.is_named() && k.kind() != "IF_KEYWORD") else { return false };
    let text: String = m.src(*cond).split_whitespace().collect::<String>().to_lowercase();
    if !(text.contains("обменданными.загрузка") || text.contains("dataexchange.load")) {
        return false;
    }
    // the statements of the first branch: from Тогда to the first ИначеЕсли/Иначе/КонецЕсли
    let mut in_then = false;
    for k in ks {
        match k.kind() {
            "THEN_KEYWORD" => in_then = true,
            "elseif_clause" | "else_clause" | "ENDIF_KEYWORD" => break,
            _ if in_then => {
                let mut stack = vec![k];
                while let Some(x) = stack.pop() {
                    if x.kind() == "return_statement" {
                        return true;
                    }
                    stack.extend(kids(x));
                }
            }
            _ => {}
        }
    }
    false
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let first_only = matches!(crate::settings::current().param(r.key, "findFirst"), Some(serde_json::Value::Bool(true)));
    let mut out = Vec::new();
    for f in m.methods() {
        if f.is_function() || !HANDLERS.contains(&m.src(f.name()).to_lowercase().as_str()) {
            continue;
        }
        let body = f.body();
        let n = if first_only { 1 } else { body.len() };
        if !body.iter().take(n).any(|s| load_check(m, *s)) {
            out.push(r.at(m, m.range(f.name()), "Добавьте проверку признака ОбменДанными.Загрузка в самом начале процедуры"));
        }
    }
    out
}
