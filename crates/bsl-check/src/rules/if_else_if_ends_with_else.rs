//! IfElseIfEndsWithElse: Если ... ИначеЕсли ... without Иначе.
use super::Rule;
use crate::module::kids;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "IfElseIfEndsWithElse", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    m.of_kind(&["if_statement"])
        .into_iter()
        .filter_map(|n| {
            let ks = kids(n);
            let elsif = ks.iter().any(|k| k.kind() == "elseif_clause");
            let els = ks.iter().any(|k| k.kind() == "else_clause");
            let end = ks.iter().find(|k| k.kind() == "ENDIF_KEYWORD")?;
            (elsif && !els).then(|| r.node(m, *end, "Синтаксическая конструкция вида \"Если...Тогда...ИначеЕсли...\" должна содержать ветвь \"Иначе\"."))
        })
        .collect()
}
