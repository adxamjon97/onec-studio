//! ExtraCommas: `Метод(А, Б, , )` - trailing commas for default parameters.
use super::Rule;
use crate::module::kids;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "ExtraCommas", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for a in m.of_kind(&["arguments"]) {
        let ks = kids(a);
        // The token before `)`.
        let Some(close) = ks.iter().rposition(|k| k.kind() == ")") else { continue };
        if close == 0 {
            continue;
        }
        let last = ks[close - 1];
        if last.kind() == "," || last.kind() == "omitted_argument" {
            out.push(r.node(m, last, "Не используйте запятые для параметров по умолчанию в конце вызова метода."));
        }
    }
    out
}
