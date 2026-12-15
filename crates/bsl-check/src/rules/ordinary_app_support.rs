//! OrdinaryAppSupport: the configuration does not support the ordinary application the way the standards ask
//! (managed forms in the ordinary application on, ordinary forms in the managed application off).
//! Reported once, in the session module, on its first token.
use super::common_module_name::first_token;
use super::Rule;
use crate::{config, Diagnostic, Module};

pub static RULE: Rule = Rule { key: "OrdinaryAppSupport", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    // An extension has no such properties.
    if config::property(&m.path, "ConfigurationExtensionPurpose").is_some() || config::root_file(&m.path).is_none() {
        return vec![];
    }
    let Some(at) = first_token(m) else { return vec![] };
    let on = |name: &str| config::property(&m.path, name).is_some_and(|v| v.eq_ignore_ascii_case("true"));
    let mut out = Vec::new();
    if !on("UseManagedFormInOrdinaryApplication") {
        out.push(r.at(m, at, "Установите свойство \"Использовать управляемые формы в обычном приложении\" в Истина"));
    }
    if on("UseOrdinaryFormInManagedApplication") {
        out.push(r.at(m, at, "Установите свойство \"Использовать обычные формы в управляемом режиме\" установить в Ложь"));
    }
    out
}
