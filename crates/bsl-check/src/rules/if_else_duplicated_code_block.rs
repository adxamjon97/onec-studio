//! IfElseDuplicatedCodeBlock: two branches of an Если with the same code.
use super::{if_else_duplicated::{branches, text}, Rule};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "IfElseDuplicatedCodeBlock", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for n in m.of_kind(&["if_statement"]) {
        let blocks: Vec<_> = branches(n).into_iter().map(|(_, b)| b).collect();
        let texts: Vec<_> = blocks.iter().map(|b| text(m, b)).collect();
        let mut done = vec![false; blocks.len()];
        for i in 0..blocks.len().saturating_sub(1) {
            if done[i] || blocks[i].is_empty() {
                continue;
            }
            let same: Vec<usize> = (i + 1..blocks.len()).filter(|j| texts[*j] == texts[i]).collect();
            if !same.is_empty() {
                same.iter().for_each(|j| done[*j] = true);
                let b = &blocks[i];
                out.push(r.at(m, m.span(b[0], *b.last().unwrap()), "Синтаксическая конструкция \"Если...Тогда...ИначеЕсли...\" содержит повторяющиеся блоки кода"));
            }
        }
    }
    out
}
