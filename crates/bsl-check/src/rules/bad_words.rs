//! BadWords: words forbidden by the setting `badWords` (a regular expression, any case) in the module text;
//! `findInComments` = false — not on comment lines. Off and empty by default, as BSL LS.
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "BadWords", kind: "CODE_SMELL", severity: "MAJOR", default_on: false, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let s = crate::settings::current();
    let pattern = s.param(r.key, "badWords").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if pattern.trim().is_empty() {
        return Vec::new();
    }
    let Ok(re) = fancy_regex::Regex::new(&format!("(?i){pattern}")) else { return Vec::new() };
    let in_comments = s.param(r.key, "findInComments").and_then(|v| v.as_bool()).unwrap_or(true);
    let mut out = Vec::new();
    let mut start = 0;
    for line in m.text.split('\n') {
        let t = line.trim();
        if !line.is_empty() && (in_comments || !(t.is_empty() || t.starts_with("//"))) {
            for hit in re.find_iter(line).flatten() {
                if hit.as_str().is_empty() {
                    continue;
                }
                let range = (m.pos_of_byte(start + hit.start()), m.pos_of_byte(start + hit.end()));
                out.push(r.at(m, range, format!("В тексте модуля найдено запрещенное слово <{}>.", hit.as_str())));
            }
        }
        start += line.len() + 1;
    }
    out
}
