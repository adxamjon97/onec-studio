//! ServerSideExportFormMethod: an export method of a managed form that is not `&НаКлиенте`.
//! Only a form module of a configuration dump is checked (BSL LS needs the form's metadata too).
use super::{module_type, ordinary_form, ModuleType, Rule};
use crate::module::is_directive;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "ServerSideExportFormMethod", kind: "ERROR", severity: "BLOCKER", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    if module_type(&m.path) != ModuleType::Form || ordinary_form(&m.path) {
        return vec![];
    }
    m.methods()
        .into_iter()
        .filter(|f| f.is_export())
        .filter(|f| {
            // The last directive wins in BSL LS's symbol tree; none means "on the server".
            let d = f.annotations().into_iter().filter(|a| is_directive(m, *a)).next_back();
            !d.is_some_and(|a| {
                let t = m.src(a).trim_start_matches('&').trim().to_lowercase();
                t == "наклиенте" || t == "atclient"
            })
        })
        .map(|f| r.node(m, f.name(), "Запрещено создавать серверные экспортные методы в форме"))
        .collect()
}
