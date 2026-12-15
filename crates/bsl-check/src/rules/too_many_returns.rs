//! TooManyReturns: more than 3 `Возврат` in a method (off by default).
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "TooManyReturns", kind: "CODE_SMELL", severity: "MINOR", default_on: false, check };
const MAX: usize = 3;

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods() {
        let mut n = 0;
        crate::module::leaves(f.0, &mut |l| {
            if l.kind() == "RETURN_KEYWORD" {
                n += 1
            }
        });
        if n > MAX {
            let name = m.src(f.name());
            out.push(r.node(m, f.name(), format!("Сократите количество возвратов в методе \"{name}\" с \"{n}\" до максимально допустимого \"{MAX}\"")));
        }
    }
    out
}
