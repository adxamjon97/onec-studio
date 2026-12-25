//! НСтр rules of BSL LS: MultilingualStringHasAllDeclaredLanguages (a language of the configuration has
//! no text) and MultilingualStringUsingWithTemplate (the same in a string that goes to СтрШаблон).
use super::usage_write_log_event::slots;
use super::Rule;
use crate::module::{ancestors, is_name, is_statement};
use crate::{Diagnostic, Module};
use fancy_regex::Regex;
use std::sync::OnceLock;
use tree_sitter::Node;

const NSTR: &[&str] = &["НСтр", "NStr"];
const TEMPLATE: &[&str] = &["СтрШаблон", "StrTemplate"];

fn lang_key() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r#"(\w+)\s*=\s*['|"{2}]"#).unwrap())
}

fn global_name<'a>(m: &'a Module, n: Node) -> Option<&'a str> {
    if n.kind() != "method_call" || n.prev_sibling().is_some_and(|p| p.kind() == ".") {
        return None;
    }
    n.child_by_field_name("name").map(|x| m.src(x))
}

/// An НСтр call with a literal (or nothing) as its first parameter: (missing languages, goes to a template).
fn analyse(m: &Module, call: Node, key: &str) -> Option<(Vec<String>, bool)> {
    if !global_name(m, call).is_some_and(|n| is_name(n, NSTR)) {
        return None;
    }
    let first = call.child_by_field_name("arguments").map(slots).and_then(|s| s.into_iter().next()).flatten();
    let text = first.map_or("", |f| m.src(f));
    if !(text.is_empty() || text.starts_with('"')) {
        return None;
    }
    let found: Vec<String> = lang_key().captures_iter(text).filter_map(|c| c.ok()?.get(1).map(|g| g.as_str().to_string())).collect();
    let declared = crate::settings::list(key, "declaredLanguages", &["ru"]);
    let missing: Vec<String> = declared.into_iter().filter(|l| !found.contains(l)).collect();
    if missing.is_empty() {
        return None;
    }
    // inside СтрШаблон(...)?
    let mut in_template = false;
    for a in ancestors(call).skip(1) {
        if is_statement(a.kind()) {
            break;
        }
        if global_name(m, a).is_some_and(|n| is_name(n, TEMPLATE)) {
            in_template = true;
            break;
        }
    }
    // or set to a variable passed later to СтрШаблон
    if !in_template {
        if let Some(stmt) = ancestors(call).find(|a| a.kind() == "assignment_statement") {
            let var = stmt.child_by_field_name("left").or_else(|| stmt.named_child(0)).map(|l| m.src(l).to_lowercase());
            let block = stmt.parent();
            if let (Some(var), Some(block)) = (var, block) {
                let line = call.start_position().row;
                let mut stack = vec![block];
                while let Some(n) = stack.pop() {
                    if n.start_position().row > line && global_name(m, n).is_some_and(|x| is_name(x, TEMPLATE)) {
                        let args = n.child_by_field_name("arguments").map(slots).unwrap_or_default();
                        if args.iter().flatten().any(|a| m.src(*a).to_lowercase() == var) {
                            in_template = true;
                            break;
                        }
                    }
                    let mut c = n.walk();
                    stack.extend(n.children(&mut c));
                }
            }
        }
    }
    Some((missing, in_template))
}

fn check(m: &Module, r: &Rule, template: bool) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for c in m.of_kind(&["method_call"]) {
        if let Some((missing, t)) = analyse(m, c, r.key) {
            if t == template {
                out.push(r.at(m, m.range(c), format!("Добавьте строки для языков: [{}]", missing.join(", "))));
            }
        }
    }
    out
}

pub mod has_all_declared_languages {
    use super::*;
    pub static RULE: Rule = Rule { key: "MultilingualStringHasAllDeclaredLanguages", kind: "ERROR", severity: "MINOR", default_on: true, check: |m, r| check(m, r, false) };
}

pub mod using_with_template {
    use super::*;
    pub static RULE: Rule = Rule { key: "MultilingualStringUsingWithTemplate", kind: "ERROR", severity: "MAJOR", default_on: true, check: |m, r| check(m, r, true) };
}
