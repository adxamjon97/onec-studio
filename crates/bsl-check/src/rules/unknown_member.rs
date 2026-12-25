//! UnknownMember (BSL LS, off by default): a method or property the known type of the value does not have —
//! the checks of the strict typing (`StrictDynamicAccessMethodNotFound`, `StrictPropertyNotFound`), in any module.
use super::Rule;
use crate::types::infer::unknown_members;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "UnknownMember", kind: "ERROR", severity: "MAJOR", default_on: false, check };

/// The methods of the global context (Russian and English, lowercase): data/platform/globals.tsv.
fn globals() -> &'static std::collections::HashSet<String> {
    static G: std::sync::OnceLock<std::collections::HashSet<String>> = std::sync::OnceLock::new();
    G.get_or_init(|| {
        include_str!("../../data/platform/globals.tsv").lines().filter(|l| !l.starts_with('#')).flat_map(|l| l.split('\t')).map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect()
    })
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    // a bare call: a method of the module, of the global context, or of a global common module
    let meta = crate::types::meta::for_path(&m.path);
    // only where the context is the global one: a common or application module (not a form, object or manager,
    // whose own methods are called bare), and not an extension (the base configuration's global modules)
    use super::ModuleType::*;
    let global_context = matches!(super::module_type(&m.path), Common | ManagedApplication | OrdinaryApplication | Session | ExternalConnection | Unknown);
    if global_context && !meta.as_ref().is_some_and(|x| x.extension) {
        let own: std::collections::HashSet<String> = m.methods().iter().map(|f| m.src(f.name()).to_lowercase()).collect();
        for c in m.of_kind(&["method_call"]) {
            if c.prev_sibling().is_some_and(|p| p.kind() == ".") || c.parent().is_some_and(|p| p.kind().starts_with("new_")) {
                continue;
            }
            let Some(n) = c.child_by_field_name("name") else { continue };
            let l = m.src(n).to_lowercase();
            if own.contains(&l) || globals().contains(&l) || meta.as_ref().is_some_and(|x| x.global_methods().contains(&l)) {
                continue;
            }
            out.push(r.node(m, n, format!("\"{}\" не является известным методом или свойством", m.src(n))));
        }
    }
    for f in unknown_members(m) {
        // «Метод «Имя» не найден у типа «Т1, Т2»»
        let parts: Vec<&str> = f.msg.split(['«', '»']).filter(|x| !x.trim().is_empty()).collect();
        let (name, owners) = match parts.as_slice() {
            [_, n, _, o, ..] => (*n, *o),
            _ => continue,
        };
        // the keys of a Структура are added at run time too
        if owners.starts_with("Структура") || owners.starts_with("ФиксированнаяСтруктура") {
            continue;
        }
        out.push(r.at(m, (m.pos_of_byte(f.at.0), m.pos_of_byte(f.at.1)), format!("У типа \"{owners}\" нет метода или свойства \"{name}\"")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_members_without_strict_types() {
        let text = "Процедура А()\n\tМ = Новый Массив;\n\tМ.Добавить(1);\n\tМ.Добавитт(2);\nКонецПроцедуры\n";
        let m = Module::parse("a.bsl", text);
        let got: Vec<String> = check(&m, &RULE).into_iter().map(|d| d.message).collect();
        assert_eq!(got, vec!["У типа \"Массив\" нет метода или свойства \"Добавитт\""]);
        let m = Module::parse("a.bsl", "Процедура А()\n\tБ();\n\tСообщить(1);\n\tНет();\nКонецПроцедуры\nПроцедура Б()\nКонецПроцедуры\n");
        let got: Vec<String> = check(&m, &RULE).into_iter().map(|d| d.message).collect();
        assert_eq!(got, vec!["\"Нет\" не является известным методом или свойством"]);
    }
}
