//! OrderOfParams: a parameter with a default value before a required one.
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "OrderOfParams", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods() {
        let ps = f.params();
        let opt: Vec<bool> = ps.iter().map(|p| p.child_by_field_name("def").is_some()).collect();
        if opt.iter().skip_while(|o| !**o).any(|o| !*o) {
            out.push(r.at(m, m.span(ps[0], *ps.last().unwrap()), "Переместите необязательные параметры после обязательных"));
        }
    }
    out
}
