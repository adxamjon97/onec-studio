//! InternetAccess (off by default): objects that reach the Internet.
use super::{use_system_information::new_type, Rule};
use crate::module::is_name;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "InternetAccess", kind: "VULNERABILITY", severity: "MAJOR", default_on: false, check };

const NEW: &[&str] = &[
    "FTPСоединение", "FTPConnection", "HTTPСоединение", "HTTPConnection", "WSОпределения", "WSDefinitions", "WSПрокси",
    "WSProxy", "ИнтернетПочтовыйПрофиль", "InternetMailProfile", "ИнтернетПочта", "InternetMail", "Почта", "Mail",
    "HTTPЗапрос", "HTTPRequest", "ИнтернетПрокси", "InternetProxy",
];

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    m.of_kind(&["new_expression", "new_expression_method"])
        .into_iter()
        .filter(|n| new_type(m, *n).is_some_and(|t| is_name(&t, NEW)))
        .map(|n| r.node(m, n, "Проверьте обращение к Интернет-ресурсам"))
        .collect()
}
