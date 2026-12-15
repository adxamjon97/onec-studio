//! NumberOfOptionalParams: more than 3 parameters with default values.
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "NumberOfOptionalParams", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };
const MAX: usize = 3;

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods() {
        let ps = f.params();
        let n = ps.iter().filter(|p| p.child_by_field_name("def").is_some()).count();
        if n > MAX {
            out.push(r.at(m, m.span(ps[0], *ps.last().unwrap()), format!("Уменьшите количество необязательных параметров c {n} до допустимого {MAX}")));
        }
    }
    out
}
