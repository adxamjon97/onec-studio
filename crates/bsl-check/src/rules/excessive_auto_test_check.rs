//! ExcessiveAutoTestCheck: `Если Параметры.Свойство("АвтоТест") Тогда Возврат; КонецЕсли;`.
use super::if_else_duplicated::branches;
use super::Rule;
use crate::module::is_statement;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "ExcessiveAutoTestCheck", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for n in m.of_kind(&["if_statement"]) {
        let Some((Some(cond), body)) = branches(n).into_iter().next() else { continue };
        let c = m.compact(cond);
        let auto = [".свойство(\"автотест\")", "=\"автотест\"", ".property(\"autotest\")", "=\"autotest\""].iter().any(|p| c.ends_with(p));
        let stmts: Vec<_> = body.iter().filter(|s| is_statement(s.kind())).collect();
        if auto && stmts.len() == 1 && stmts[0].kind() == "return_statement" {
            out.push(r.node(m, n, "Удалите проверку параметра \"АвтоТест\""));
        }
    }
    out
}
