//! CommonModuleName*: a common module's name must say what its flags make it (`...Клиент`,
//! `...ВызовСервера`, `...ПовтИсп`...). The flags come from the module's metadata (XML dump or EDT).
use super::{module_type, ModuleType, Rule};
use crate::{config, Diagnostic, Module};

macro_rules! name_rule {
    ($id:ident, $key:literal, $kind:literal, $sev:literal, $msg:literal, $flags:expr, $bad:expr) => {
        pub mod $id {
            use super::*;
            pub static RULE: Rule = Rule { key: $key, kind: $kind, severity: $sev, default_on: true, check };
            fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
                run(m, r, $msg, $flags, $bad)
            }
        }
    };
}

/// The flags of a common module.
pub struct Flags {
    pub global: bool,
    pub client_managed: bool,
    pub client_ordinary: bool,
    pub server: bool,
    pub server_call: bool,
    pub external_connection: bool,
    pub privileged: bool,
    /// Return values reused (during a request or a session).
    pub cached: bool,
}

impl Flags {
    pub fn of(path: &str) -> Option<Flags> {
        let f = config::object_file(path)?;
        let t = std::fs::read_to_string(f).ok()?;
        let yes = |n: &str| config::tag(&t, n).is_some_and(|v| v.eq_ignore_ascii_case("true"));
        let reuse = config::tag(&t, "ReturnValuesReuse").unwrap_or_default().to_lowercase();
        Some(Flags {
            global: yes("Global"),
            client_managed: yes("ClientManagedApplication"),
            client_ordinary: yes("ClientOrdinaryApplication"),
            server: yes("Server"),
            server_call: yes("ServerCall"),
            external_connection: yes("ExternalConnection"),
            privileged: yes("Privileged"),
            cached: reuse == "duringrequest" || reuse == "duringsession",
        })
    }
    // Ordinary application support is on (BSL LS default): the ordinary client flag counts.
    pub fn client_app(&self) -> bool {
        self.client_ordinary && self.client_managed
    }
    pub fn client(&self) -> bool {
        !self.server_call && !self.server && !self.external_connection && self.client_app()
    }
    pub fn client_server(&self) -> bool {
        !self.server_call && self.server && self.external_connection && self.client_app()
    }
    pub fn server_call(&self) -> bool {
        self.server_call && self.server && !self.external_connection && !self.client_ordinary && !self.client_managed
    }
}

/// The module's name, from its folder (CommonModules/Имя/Ext/Module.bsl or CommonModules/Имя/Module.bsl).
pub fn module_name(path: &str) -> Option<String> {
    let f = config::object_file(path)?;
    Some(f.file_stem()?.to_str()?.to_string())
}

/// The first token of the module (a comment counts), where BSL LS reports.
pub(super) fn first_token(m: &Module) -> Option<((usize, usize), (usize, usize))> {
    let b = m.text.find(|c: char| !c.is_whitespace())?;
    if m.text[b..].starts_with("//") {
        let e = m.text[b..].find('\n').map(|i| b + i).unwrap_or(m.text.len());
        let e = if m.text[..e].ends_with('\r') { e - 1 } else { e };
        return Some((m.pos_of_byte(b), m.pos_of_byte(e)));
    }
    let n = m.tree.root_node().descendant_for_byte_range(b, b)?;
    Some(m.range(n))
}

fn run(m: &Module, r: &Rule, msg: &str, flags: fn(&Flags) -> bool, bad: fn(&str) -> bool) -> Vec<Diagnostic> {
    if module_type(&m.path) != ModuleType::Common {
        return vec![];
    }
    let (Some(f), Some(name)) = (Flags::of(&m.path), module_name(&m.path)) else { return vec![] };
    if !flags(&f) || !bad(&name.to_lowercase()) {
        return vec![];
    }
    first_token(m).map(|rg| vec![r.at(m, rg, msg)]).unwrap_or_default()
}

fn lacks(name: &str, words: &[&str]) -> bool {
    !words.iter().any(|w| name.contains(w))
}

name_rule!(cached, "CommonModuleNameCached", "CODE_SMELL", "MAJOR", "Добавьте постфикс \"ПовтИсп\" к имени общего модуля", |f| f.cached, |n| lacks(n, &["повторноеиспользование", "повтисп", "cached"]));
name_rule!(client, "CommonModuleNameClient", "CODE_SMELL", "MINOR", "Добавьте постфикс \"Клиент\" к имени общего модуля", |f| !f.global && f.client(), |n| lacks(n, &["клиент", "client"]));
name_rule!(client_server, "CommonModuleNameClientServer", "CODE_SMELL", "MAJOR", "Добавьте постфикс \"КлиентСервер\" к имени общего модуля", |f| f.client_server(), |n| lacks(n, &["клиентсервер", "clientserver"]));
name_rule!(full_access, "CommonModuleNameFullAccess", "SECURITY_HOTSPOT", "MAJOR", "Добавьте постфикс \"ПолныеПрава\" к имени общего модуля", |f| f.privileged, |n| lacks(n, &["полныеправа", "fullaccess"]));
name_rule!(global, "CommonModuleNameGlobal", "CODE_SMELL", "MAJOR", "Добавьте постфикс \"Глобальный\" к имени общего модуля", |f| f.global, |n| lacks(n, &["глобальный", "global"]));
name_rule!(global_client, "CommonModuleNameGlobalClient", "CODE_SMELL", "MAJOR", "Удалите постфикс \"Клиент\" у глобального модуля", |f| f.global && f.client(), |n| {
    let rest: String = n.chars().skip(1).collect();
    rest.contains("клиент") || rest.contains("client")
});
name_rule!(server_call, "CommonModuleNameServerCall", "CODE_SMELL", "MINOR", "Добавьте постфикс \"ВызовСервера\" к имени общего модуля", |f| f.server_call(), |n| lacks(n, &["вызовсервера", "servercall"]));
name_rule!(words, "CommonModuleNameWords", "CODE_SMELL", "INFO", "Переименуйте общий модуль", |_f| true, |n| {
    ["процедуры", "procedures", "функции", "functions", "обработчики", "handlers", "модуль", "module", "функциональность", "functionality"]
        .iter()
        .any(|w| n.contains(w))
});
