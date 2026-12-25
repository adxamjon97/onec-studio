//! Typo (BSL LS): a Russian word that is not in the dictionary, in a method name, a variable being assigned or
//! declared, or a one-line string. Words are split as camel case (`ВаринатыОплаты` → Варинаты, Оплаты); words
//! shorter than `minWordLength` (3), written in capitals (abbreviations), not Cyrillic, from format strings
//! (`ДФ=...`) or in the exceptions (`userWordsToIgnore` and BSL LS's own list) are not checked. Two dictionary
//! words written together count as known (as the LanguageTool speller's «run-on words»).
use super::Rule;
use crate::module::kids;
use crate::{settings, spell, Diagnostic, Module};
use std::collections::HashSet;
use std::sync::OnceLock;
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "Typo", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

const FORMAT: &[&str] = &[
    "Л=", "ЧЦ=", "ЧДЦ=", "ЧС=", "ЧРД=", "ЧРГ=", "ЧН=", "ЧВН=", "ЧГ=", "ЧО=", "ДФ=", "ДЛФ=", "ДП=", "БЛ=", "БИ=", "L=", "ND=",
    "NFD=", "NS=", "NDS=", "NGS=", "NZ=", "NLZ=", "NG=", "NN=", "NF=", "DF=", "DLF=", "DE=", "BF=", "BT=",
];

fn exceptions() -> &'static HashSet<String> {
    static E: OnceLock<HashSet<String>> = OnceLock::new();
    E.get_or_init(|| include_str!("../../data/spell/exceptions-ru.txt").split(',').map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect())
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Upper,
    Lower,
    Digit,
    Space,
    Other(char),
}

fn kind(c: char) -> Kind {
    if c.is_uppercase() {
        Kind::Upper
    } else if c.is_lowercase() {
        Kind::Lower
    } else if c.is_numeric() {
        Kind::Digit
    } else if c.is_whitespace() {
        Kind::Space
    } else {
        Kind::Other(c)
    }
}

/// `StringUtils.splitByCharacterTypeCamelCase`: runs of one character type; an upper case letter before lower
/// case ones goes with them (`ОКВЭДТранзакции` → ОКВЭД, Транзакции).
pub fn split_camel(s: &str) -> Vec<String> {
    let cs: Vec<char> = s.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut start = 0;
    for i in 1..cs.len() {
        let (a, b) = (kind(cs[i - 1]), kind(cs[i]));
        if a == b {
            continue;
        }
        if a == Kind::Upper && b == Kind::Lower {
            // `ABCdef` → `AB`, `Cdef`
            if i - 1 > start {
                out.push(cs[start..i - 1].iter().collect());
                start = i - 1;
            }
            continue;
        }
        out.push(cs[start..i].iter().collect());
        start = i;
    }
    if start < cs.len() {
        out.push(cs[start..].iter().collect());
    }
    out
}

fn is_word_ok(w: &str) -> bool {
    let l = w.to_lowercase().replace('ё', "е");
    if spell::known(&l) {
        return true;
    }
    // two dictionary words of 4 letters or more together (`автозаполнение`)
    let cs: Vec<char> = l.chars().collect();
    (4..cs.len().saturating_sub(3)).any(|k| {
        let (a, b): (String, String) = (cs[..k].iter().collect(), cs[k..].iter().collect());
        spell::known(&a) && spell::known(&b)
    })
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let s = settings::current();
    let min = settings::int(r.key, "minWordLength", 3).max(3);
    let user: Vec<String> = s.param(r.key, "userWordsToIgnore").and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default().split(',').map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect();
    let ci = s.param(r.key, "caseInsensitive").and_then(|v| v.as_bool()).unwrap_or(false);
    let ignored = |w: &str| exceptions().contains(w) || user.iter().any(|u| if ci { u.to_lowercase() == w.to_lowercase() } else { u == w });
    // the tokens BSL LS reads: method names, assigned and declared names, one-line strings
    let mut toks: Vec<Node> = Vec::new();
    for f in m.methods() {
        toks.push(f.name());
    }
    for a in m.of_kind(&["assignment_statement"]) {
        if let Some(l) = a.child_by_field_name("left") {
            let mut stack = vec![l];
            while let Some(n) = stack.pop() {
                if n.kind() == "identifier" {
                    toks.push(n);
                }
                // the index of `М[Индекс]` is an expression, not a name being assigned
                if !matches!(n.kind(), "arguments" | "index") {
                    stack.extend(kids(n));
                }
            }
        }
    }
    for v in m.of_kind(&["variable_spec"]) {
        if let Some(n) = v.child_by_field_name("name") {
            toks.push(n);
        }
    }
    for st in m.of_kind(&["string"]) {
        if st.start_position().row == st.end_position().row {
            toks.push(st);
        }
    }
    let mut out = Vec::new();
    for t in toks {
        let text = m.src(t).replace('"', "");
        let text = text.trim();
        if FORMAT.iter().any(|f| text.to_uppercase().contains(f)) {
            continue;
        }
        let mut seen = HashSet::new();
        for w in split_camel(text) {
            let n = w.chars().count();
            if n < min || !w.chars().all(|c| matches!(c, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё')) || w.chars().all(|c| c.is_uppercase()) || ignored(&w) {
                continue;
            }
            if !is_word_ok(&w) && seen.insert(w.clone()) {
                out.push(r.node(m, t, format!("Возможная опечатка в \"{w}\"")));
            }
        }
    }
    out.sort_by_key(|d| d.range);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camel() {
        assert_eq!(split_camel("ВаринатыОплаты"), ["Варинаты", "Оплаты"]);
        assert_eq!(split_camel("ЗапроситьДанныеОКВЭДФССВТранзакции"), ["Запросить", "Данные", "ОКВЭДФССВ", "Транзакции"]);
        assert_eq!(split_camel("Не удалось"), ["Не", " ", "удалось"]);
    }
}
