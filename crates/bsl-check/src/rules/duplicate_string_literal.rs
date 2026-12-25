//! DuplicateStringLiteral: the same string (5+ characters with quotes, any case) more than twice in a method
//! or in the module body.
use super::Rule;

use crate::{Diagnostic, Module};
use std::collections::BTreeMap;

pub static RULE: Rule = Rule { key: "DuplicateStringLiteral", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };

/// BSL LS parameters `allowedNumberCopies` (2) and `minTextLength` (5).
fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    // Scope: the method's start byte, or usize::MAX for the module body.
    let mut groups: BTreeMap<(usize, String), Vec<tree_sitter::Node>> = BTreeMap::new();
    for s in m.of_kind(&["string"]) {
        if s.parent().is_some_and(|p| p.kind() == "string") {
            continue;
        }
        let text = m.src(s);
        if text.chars().count() < crate::settings::int("DuplicateStringLiteral", "minTextLength", 5) {
            continue;
        }
        let scope = m.method_of(s).map_or(usize::MAX, |f| f.0.start_byte());
        groups.entry((scope, text.to_lowercase())).or_default().push(s);
    }
    let mut out: Vec<Diagnostic> = groups
        .into_values()
        .filter(|v| v.len() > crate::settings::int("DuplicateStringLiteral", "allowedNumberCopies", 2))
        .map(|v| r.node(m, v[0], format!("Необходимо избавиться от многократного использования строкового литерала {}", m.src(v[0]))))
        .collect();
    out.sort_by_key(|d| d.range);
    out
}
