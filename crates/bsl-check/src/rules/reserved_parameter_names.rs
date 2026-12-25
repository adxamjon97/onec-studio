//! ReservedParameterNames: a parameter named as a word of the setting `reservedWords` (a regular expression
//! for the whole name, any case). Empty by default: nothing to check, as BSL LS.
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "ReservedParameterNames", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let words = crate::settings::current().param(r.key, "reservedWords").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if words.is_empty() {
        return Vec::new();
    }
    let Ok(re) = fancy_regex::Regex::new(&format!("(?i)^(?:{words})$")) else { return Vec::new() };
    let mut out = Vec::new();
    for f in m.methods() {
        for p in f.params() {
            let Some(name) = p.child_by_field_name("name") else { continue };
            let n = m.src(name);
            if re.is_match(n).unwrap_or(false) {
                out.push(r.node(m, p, format!("Переименуйте параметр \"{n}\" так, чтобы он не совпадал с зарезервированным словом.")));
            }
        }
    }
    out
}
