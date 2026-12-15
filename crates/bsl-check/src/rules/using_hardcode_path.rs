//! UsingHardcodePath: a file path written in a string.
use super::Rule;
use crate::{Diagnostic, Module};
use fancy_regex::Regex;
use std::sync::OnceLock;

pub static RULE: Rule = Rule { key: "UsingHardcodePath", kind: "ERROR", severity: "CRITICAL", default_on: true, check };

const PATH: &str = r#"(?i)^(?=\/).*|^(%.*%)(?=\\|\/|\/\/)|^(~)(?=\\|\/|\/\/)|(^([a-z]):(?=\\|\/\/(?![\x00-\x1f<>:"\/\\|?*])|\/(?![\x00-\x1f<>:"\/\\|?*])|$)|^\\(?=[\\\/][^\x00-\x1f<>:"\/\\|?*]+)|^(?=(\\|\/|\/\/)$)^\.(?=(\\|\/|\/\/)[^\x00-\x1f<>:"\/\\|?*]+))((\\|\/|\/\/)[^\x00-\x1f<>:"\/\\|?*]+|(\\|\/|\/\/)$)*()$"#;
const URL: &str = r#"(?i)^(ftp|http|https):\/\/[^ "].*"#;
const UNIX: &str = r"(?i)^\/(bin|boot|dev|etc|home|lib|lost\+found|misc|mnt|media|opt|proc|root|run|sbin|tmp|usr|var)";

fn re(s: &'static str, cell: &'static OnceLock<Regex>) -> &'static Regex {
    cell.get_or_init(|| Regex::new(s).unwrap())
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    static P: OnceLock<Regex> = OnceLock::new();
    static U: OnceLock<Regex> = OnceLock::new();
    static X: OnceLock<Regex> = OnceLock::new();
    let mut out = Vec::new();
    for s in m.of_kind(&["string"]) {
        let text = m.src(s);
        if text.chars().count() <= 4 {
            continue;
        }
        let content = &text[1..text.len() - 1];
        let is_path = re(PATH, &P).is_match(content).unwrap_or(false);
        if !is_path || re(URL, &U).is_match(content).unwrap_or(false) {
            continue;
        }
        if content.starts_with('/') && !re(UNIX, &X).is_match(content).unwrap_or(false) {
            continue;
        }
        out.push(r.node(m, s, "Используется хранение в коде пути к файлу"));
    }
    out
}
