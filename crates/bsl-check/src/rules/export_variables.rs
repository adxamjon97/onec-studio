//! ExportVariables: `Перем А Экспорт`.
use super::Rule;
use crate::module::kids;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "ExportVariables", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for d in m.of_kind(&["var_definition"]) {
        if m.method_of(d).is_some() {
            continue;
        }
        let ks = kids(d);
        for (i, s) in ks.iter().enumerate() {
            if s.kind() != "variable_spec" {
                continue;
            }
            // The grammar may hang the `Экспорт` of the last variable on the definition.
            let tail = ks.get(i + 1).filter(|k| k.kind() == "EXPORT_KEYWORD");
            let export = s.child_by_field_name("export").or(tail.copied());
            if let Some(e) = export {
                out.push(r.at(m, m.span(*s, e), "Не рекомендуется использовать экспортные переменные. Это может стать источником трудновоспроизводимых ошибок"));
            }
        }
    }
    out
}
