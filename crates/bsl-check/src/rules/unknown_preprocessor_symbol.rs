//! UnknownPreprocessorSymbol: `#Если Нечто Тогда` - a symbol the preprocessor does not know.
use super::Rule;
use crate::module::{is_name, kids};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "UnknownPreprocessorSymbol", kind: "ERROR", severity: "CRITICAL", default_on: true, check };

const KNOWN: &[&str] = &[
    "Клиент", "Client", "НаКлиенте", "AtClient", "НаСервере", "AtServer", "Сервер", "Server",
    "ТолстыйКлиентОбычноеПриложение", "ThickClientOrdinaryApplication", "ТолстыйКлиентУправляемоеПриложение",
    "ThickClientManagedApplication", "ВнешнееСоединение", "ExternalConnection", "ТонкийКлиент", "ThinClient",
    "ВебКлиент", "WebClient", "МобильныйКлиент", "MobileClient", "МобильноеПриложениеКлиент", "MobileAppClient",
    "МобильноеПриложениеСервер", "MobileAppServer", "МобильныйАвтономныйСервер", "MobileStandaloneServer",
    "Linux", "Windows", "MacOS",
];

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for p in m.of_kind(&["preprocessor"]) {
        let ks = kids(p);
        if !ks.first().is_some_and(|k| matches!(k.kind(), "PREPROC_IF_KEYWORD" | "PREPROC_ELSIF_KEYWORD")) {
            // #ИначеЕсли inside #Если: its keyword is a child too.
        }
        for (i, k) in ks.iter().enumerate() {
            if !matches!(k.kind(), "PREPROC_IF_KEYWORD" | "PREPROC_ELSIF_KEYWORD") {
                continue;
            }
            let Some(e) = ks.get(i + 1).filter(|e| e.kind() == "expression") else { continue };
            crate::module::leaves(*e, &mut |l| {
                if l.kind() == "identifier" && !is_name(m.src(l), KNOWN) {
                    out.push(r.node(m, l, format!("Неизвестный символ препроцессора \"{}\"", m.src(l))));
                }
            });
        }
    }
    out
}
