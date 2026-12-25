//! MagicNumber: a number in an expression or a call instead of a named constant.
use super::magic::{argument_of, date_call, in_default_value, into_structure_or_map, whole};
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "MagicNumber", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };
/// BSL LS parameter `authorizedNumbers`, default "-1,0,1".
const AUTHORIZED: &[&str] = &["-1", "0", "1"];

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let ok = crate::settings::list("MagicNumber", "authorizedNumbers", AUTHORIZED);
    for n in m.of_kind(&["number"]) {
        let text = m.src(n);
        if ok.iter().any(|a| a == text) || in_default_value(n) {
            continue;
        }
        let Some(c) = n.parent().filter(|c| c.kind() == "const_expression") else { continue };
        let Some(e) = c.parent().filter(|e| e.kind() == "expression") else { continue };
        // `-5`: a signed literal is left alone, as in BSL LS.
        if e.parent().is_some_and(|p| p.kind() == "unary_expression") {
            continue;
        }
        let top = whole(e);
        let single = top == e;
        let allowed = into_structure_or_map(m, top)
            || (single && top.parent().is_some_and(|p| p.kind() == "return_statement"))
            || (single && argument_of(top).is_some_and(|(call, _, _)| date_call(m, call)));
        if allowed {
            continue;
        }
        if !single || argument_of(top).is_some() {
            out.push(r.node(
                m,
                n,
                format!("Создайте константу с понятным названием, присвойте ей значение \"{text}\" и используйте эту константу вместо магического числа."),
            ));
        }
    }
    out
}
