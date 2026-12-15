//! UseLessForEach: `Для Каждого Э Из К Цикл` where the body never uses Э.
use super::Rule;
use crate::module::{is_name, kids};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "UseLessForEach", kind: "ERROR", severity: "CRITICAL", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    // Module variables: a loop over them may be used elsewhere.
    let module_vars: Vec<String> = m
        .of_kind(&["variable_spec"])
        .into_iter()
        .filter(|v| m.method_of(*v).is_none())
        .filter_map(|v| v.child_by_field_name("name").map(|n| m.src(n).to_lowercase()))
        .collect();
    let mut out = Vec::new();
    for f in m.of_kind(&["for_each_statement"]) {
        let ks = kids(f);
        let Some(it) = ks.iter().find(|k| k.kind() == "identifier") else { continue };
        let name = m.src(*it);
        if module_vars.contains(&name.to_lowercase()) {
            continue;
        }
        let Some(d) = ks.iter().position(|k| k.kind() == "DO_KEYWORD") else { continue };
        let mut used = false;
        for b in &ks[d + 1..] {
            crate::module::leaves(*b, &mut |l| {
                // A variable use: an identifier (not a property or a method name after a dot).
                if l.kind() == "identifier" && is_name(m.src(l), &[name]) {
                    let is_method_name = l.parent().is_some_and(|p| p.kind() == "method_call");
                    if !is_method_name {
                        used = true;
                    }
                }
            });
        }
        if !used {
            out.push(r.node(m, *it, "Итератор не используется в теле цикла"));
        }
    }
    out
}
