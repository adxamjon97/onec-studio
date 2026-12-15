//! UsingHardcodeNetworkAddress: an IPv4/IPv6 address written in a string literal.
use super::Rule;
use crate::module::{ancestors, is_statement};
use crate::{Diagnostic, Module};
use fancy_regex::Regex;
use std::sync::OnceLock;

pub static RULE: Rule = Rule { key: "UsingHardcodeNetworkAddress", kind: "VULNERABILITY", severity: "CRITICAL", default_on: true, check };

const OCTET: &str = r"(25[0-5]|(2[0-4]|1{0,1}[0-9]){0,1}[0-9])";
const H: &str = "[0-9a-fA-F]{1,4}";

struct Res {
    address: Regex,
    url: Regex,
    letters: Regex,
    exclusion: Regex,
    version: Regex,
}

fn res() -> &'static Res {
    static R: OnceLock<Res> = OnceLock::new();
    R.get_or_init(|| {
        let v4 = format!(r"({OCTET}\.){{3,3}}{OCTET}");
        let v6 = [
            format!("({H}:){{7,7}}{H}"),
            format!("({H}:){{1,7}}:"),
            format!("({H}:){{1,6}}:{H}"),
            format!("({H}:){{1,5}}(:{H}){{1,2}}"),
            format!("({H}:){{1,4}}(:{H}){{1,3}}"),
            format!("({H}:){{1,3}}(:{H}){{1,4}}"),
            format!("({H}:){{1,2}}(:{H}){{1,5}}"),
            format!("{H}:((:{H}){{1,6}})"),
            format!(r"(?<![g-zа-яА-ЯёЁ]):((:{H}){{1,7}}|\s:)"),
            "fe80:(:[0-9a-fA-F]{0,4}){0,4}%[0-9a-zA-Z]{1,}".to_string(),
            format!("::(ffff(:0{{1,4}}){{0,1}}:){{0,1}}{v4}"),
            format!("({H}:){{1,4}}:{v4}"),
        ]
        .join("|");
        Res {
            address: Regex::new(&format!("(?i)({v6})|{v4}")).unwrap(),
            url: Regex::new(r#"(?i)^(ftp|http|https)://[^ "].*"#).unwrap(),
            letters: Regex::new("(?i)[A-zА-я]").unwrap(),
            exclusion: Regex::new("(?i)Верси|Version|ЗапуститьПриложение|RunApp|Пространств|Namespace|Драйвер|Driver").unwrap(),
            version: Regex::new(r"^(1|2|3|8\.3|11)\.").unwrap(),
        }
    })
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let re = res();
    let excluded = |n: tree_sitter::Node| re.exclusion.is_match(&m.compact(n)).unwrap_or(false);
    let mut out = Vec::new();
    for s in m.of_kind(&["string"]) {
        let text = m.src(s);
        let content = text.strip_prefix('"').unwrap_or(text);
        let content = content.strip_suffix('"').unwrap_or(content);
        if content.chars().count() <= 2 || re.url.is_match(content).unwrap_or(false) {
            continue;
        }
        let Ok(Some(found)) = re.address.find(content) else { continue };
        let first = found.as_str();
        let dots = first.matches('.').count();
        if dots > 0 && (content.matches('.').count() > 3 || re.letters.is_match(first).unwrap_or(false)) {
            continue;
        }
        let statement = ancestors(s).find(|a| is_statement(a.kind()));
        let param = ancestors(s).find(|a| a.kind() == "parameter");
        // `Возврат "1.2.3.4"` in a function named like `Версия...`.
        let version_return = ancestors(s).any(|a| a.kind() == "return_statement")
            && ancestors(s).find(|a| a.kind() == "function_definition").is_some_and(|f| excluded(f));
        if statement.is_some_and(|n| excluded(n)) || param.is_some_and(|n| excluded(n)) || version_return {
            continue;
        }
        if re.version.is_match(content).unwrap_or(false) {
            continue;
        }
        out.push(r.node(m, s, "Используется хранение в коде ip-адреса"));
    }
    out
}
