//! NumberOfParams: more than 7 parameters.
use super::Rule;
use crate::module::kids;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "NumberOfParams", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };
/// BSL LS parameter `maxParamsCount`, default 7.
fn max() -> usize {
    crate::settings::int("NumberOfParams", "maxParamsCount", 7)
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods() {
        let ps = f.params();
        if ps.len() > max() {
            let p = f.0.child_by_field_name("parameters").unwrap();
            let _ = kids(p);
            out.push(r.at(m, m.span(ps[0], *ps.last().unwrap()), format!("Уменьшите количество параметров c {} до допустимого {}", ps.len(), max())));
        }
    }
    out
}
