//! StrictTypes (studio): a module marked `//@strict-types`, as 1C:EDT does it, must give types in the
//! descriptions: every method is described, every parameter has a type, every function names the type it
//! returns. Only this part of EDT's strict typing: the type inference of expressions is not here.
use super::doc::method_doc;
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "StrictTypes", kind: "ERROR", severity: "MAJOR", default_on: true, check };

pub use crate::types::is_strict;

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if !is_strict(&m.text) {
        return out;
    }
    for f in m.methods() {
        let name = f.name();
        let Some(doc) = method_doc(m, &f) else {
            out.push(r.node(m, name, "Строгая типизация (@strict-types): нужно описание метода с типами"));
            continue;
        };
        if doc.links {
            continue;
        }
        for p in f.params().into_iter().filter_map(|p| p.child_by_field_name("name")) {
            let pn = m.src(p).to_lowercase();
            let typed = doc.params.iter().find(|d| d.0.to_lowercase() == pn).is_some_and(|d| d.1);
            if !typed {
                out.push(r.node(m, p, format!("Строгая типизация (@strict-types): не указан тип параметра \"{}\"", m.src(p))));
            }
        }
        if f.is_function() && doc.returns.is_empty() {
            out.push(r.node(m, name, "Строгая типизация (@strict-types): не указан тип возвращаемого значения"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_in_strict_modules() {
        let body = "// Сумма.\n//\n// Параметры:\n//  А - Число - первое.\n//\nФункция Сумма(А, Б) Экспорт\n\tВозврат А + Б;\nКонецФункции\n\nПроцедура П(Х)\nКонецПроцедуры\n";
        let m = Module::parse("", body);
        assert!(check(&m, &RULE).is_empty());
        let m = Module::parse("", &format!("//@strict-types\n\n{body}"));
        let d: Vec<String> = check(&m, &RULE).into_iter().map(|d| d.message).collect();
        assert_eq!(d.len(), 3, "{d:#?}");
        assert!(d[0].contains("\"Б\""));
        assert!(d[1].contains("возвращаемого"));
        assert!(d[2].contains("описание метода"));
        assert!(is_strict("// @strict-types\nПроцедура А()\nКонецПроцедуры"));
        assert!(!is_strict("Процедура А()\nКонецПроцедуры\n//@strict-types"));
    }
}
