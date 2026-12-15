//! BadExceptionCategory: `ВызватьИсключение(Текст, КатегорияОшибки.ВсеОшибки)` - categories the platform reserves.
use super::Rule;
use crate::module::{is_name, kids, named};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "BadExceptionCategory", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

const FORBIDDEN: &[&str] = &[
    "ВсеОшибки", "AllErrors", "ПрочаяОшибка", "OtherError", "ОшибкаКомпиляцииВстроенногоЯзыка", "ScriptCompileError",
    "ОшибкаВоВремяВыполненияВстроенногоЯзыка", "ScriptRuntimeError", "ИсключениеВызванноеИзВстроенногоЯзыка",
    "ScriptRaisedException",
];

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for s in m.of_kind(&["rise_error_statement"]) {
        let Some(args) = kids(s).into_iter().find(|k| k.kind() == "arguments") else { continue };
        let Some(p) = named(args).into_iter().nth(1) else { continue };
        let Some(pa) = p.named_child(0).filter(|x| x.kind() == "property_access") else { continue };
        let ks = kids(pa);
        let (Some(owner), Some(prop)) = (ks.first(), ks.last()) else { continue };
        if ks.len() == 3 && is_name(m.src(*owner), &["КатегорияОшибки", "ErrorCategory"]) && is_name(m.src(*prop), FORBIDDEN) {
            out.push(r.node(m, p, "Недопустимо использование данной категории ошибки в функциональной форме ВызватьИсключение"));
        }
    }
    out
}
