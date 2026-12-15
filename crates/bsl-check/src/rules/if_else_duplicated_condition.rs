//! IfElseDuplicatedCondition: the same condition twice in Если ... ИначеЕсли.
use super::{if_else_duplicated::{branches, text}, Rule};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "IfElseDuplicatedCondition", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for n in m.of_kind(&["if_statement"]) {
        let conds: Vec<_> = branches(n).into_iter().filter_map(|(c, _)| c).collect();
        let texts: Vec<_> = conds.iter().map(|c| text(m, &[*c])).collect();
        let mut done = vec![false; conds.len()];
        for i in 0..conds.len().saturating_sub(1) {
            if done[i] {
                continue;
            }
            let same: Vec<usize> = (i + 1..conds.len()).filter(|j| texts[*j] == texts[i]).collect();
            if !same.is_empty() {
                same.iter().for_each(|j| done[*j] = true);
                out.push(r.node(m, conds[i], "Синтаксическая конструкция \"Если...Тогда...ИначеЕсли...\" содержит повторяющиеся условия"));
            }
        }
    }
    out
}
