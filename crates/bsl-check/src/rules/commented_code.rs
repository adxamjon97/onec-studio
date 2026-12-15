//! CommentedCode: a block of comments that holds commented-out code.
//! The same "code footprint" as BSL LS: weighted detectors per line, threshold 0.9, and a line where two
//! names follow each other is prose, not code.
use super::Rule;
use crate::{Diagnostic, Module};
use fancy_regex::Regex;
use std::sync::LazyLock;
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "CommentedCode", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };
const MSG: &str = "Программные модули не должны иметь закомментированных фрагментов кода";
const THRESHOLD: f64 = 0.9;
const EXACTLY: f64 = 0.95;
const MOST_LIKELY: f64 = 0.7;
const MAYBE: f64 = 0.3;

const CONTAINS: &[&str] = &[
    "КонецПроцедуры", "КонецФункции", "КонецЕсли;", "КонецЦикла;", "EndProcedure", "EndFunction", "EndIf;", "EndDo;",
    "Возврат;", ".НайтиСтроки(", "СтрНачинаетсяС(", "Return;", ".FindRows(", "StrStartsWith(", "СтрНайти(", ".Выбрать(",
    ".Выгрузить(", ".Выполнить(", "?(", ");", "StrFind(", ".Select(", ".Unload(", ".Execute(", "?(", ");", "#Если",
    "#Иначе", "#КонецЕсли", "#Область", "КонецПопытки;", "#If", "#Else", "#ElsIf", "#EndIf", "#Region", "EndTry;",
];
const KW_ELSIF: &[&str] = &["ИначеЕсли", "ElsIf"];
const KW_QUERY: &[&str] = &[
    "ВЫБРАТЬ", "РАЗРЕШЕННЫЕ", "ПЕРВЫЕ", "ГДЕ", "СОЕДИНЕНИЕ", "НЕ", "ОБЪЕДИНИТЬ", "ВЫБОР", "КАК", "ТОГДА", "КОГДА", "ИНАЧЕ",
    "ПОМЕСТИТЬ", "ИЗ", "=", "+", "SELECT", "ТОР", "ПЕРВЫЕ", "WНERE", "JOIN", "NOT", "AS", "THEN", "CASE", "WНEN", "ELSE",
    "FROM", "INTO",
];
const KW_LOGIC: &[&str] = &["И", "ИЛИ", "AND", "OR"];
const KW_CODE: &[&str] = &[
    "Если", "Тогда", "Процедура", "Функция", "Пока", "Для", "Каждого", "Цикл", "Возврат", "Новый", "*", "If", "Then",
    "Procedure", "Function", "Do", "For", "While", "Return", "New",
];
static PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)(?:^[/\s]*(?:Процедура|Функция|Procedure|Function)\s+[а-яА-ЯёЁA-Za-z0-9_]+\s*?\()|(?:^[/\s]*(?:&На[а-яА-ЯёЁ]+|&At[A-Za-z0-9_]+)\s*?)").unwrap()
});

/// BSL lexer keywords: such a word is not a name.
const KEYWORDS: &[&str] = &[
    "процедура", "функция", "конецпроцедуры", "конецфункции", "экспорт", "перем", "знач", "если", "тогда", "иначеесли",
    "иначе", "конецесли", "для", "каждого", "из", "по", "цикл", "конеццикла", "пока", "прервать", "продолжить", "возврат",
    "попытка", "исключение", "конецпопытки", "вызватьисключение", "новый", "перейти", "и", "или", "не", "истина", "ложь",
    "неопределено", "null", "выполнить", "добавитьобработчик", "удалитьобработчик", "асинх", "ждать", "procedure",
    "function", "endprocedure", "endfunction", "export", "var", "val", "if", "then", "elsif", "else", "endif", "for",
    "each", "in", "to", "do", "enddo", "while", "break", "continue", "return", "try", "except", "endtry", "raise", "new",
    "goto", "and", "or", "not", "true", "false", "undefined", "execute", "addhandler", "removehandler", "async", "await",
];

fn chance(p: f64, matches: usize) -> f64 {
    if matches == 0 {
        0.0
    } else {
        1.0 - (1.0 - p).powi(matches as i32)
    }
}

fn words(line: &str, list: &[&str]) -> usize {
    line.split([' ', '\t', '\n']).filter(|w| !w.is_empty() && list.contains(w)).count()
}

fn looks_like_code(line: &str) -> bool {
    let compact: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    let contains: usize = CONTAINS.iter().map(|s| compact.matches(s).count()).sum();
    let mut prev = ' ';
    let camel = line.chars().any(|c| {
        let hit = prev.is_lowercase() && c.is_uppercase();
        prev = c;
        hit
    });
    let ends = line.trim_end().ends_with(';');
    let pattern = PATTERN.find_iter(line).filter(|m| m.is_ok()).count();
    let detectors = [
        chance(EXACTLY, contains),
        chance(EXACTLY, words(line, KW_ELSIF)),
        chance(MOST_LIKELY, camel as usize),
        chance(MOST_LIKELY, words(line, KW_QUERY)),
        chance(MAYBE, ends as usize),
        chance(MAYBE, words(line, KW_LOGIC)),
        chance(MAYBE, words(line, KW_CODE)),
        chance(EXACTLY, pattern),
    ];
    let p = detectors.iter().fold(0.0, |acc, d| 1.0 - (1.0 - acc) * (1.0 - d));
    p - THRESHOLD > 0.0
}

#[derive(PartialEq, Clone, Copy)]
enum Tok {
    Name,
    Other,
}

/// The BSL lexer, roughly: enough to tell two names in a row.
fn tokens(s: &str) -> (usize, Vec<Tok>) {
    let cs: Vec<char> = s.chars().collect();
    let (mut i, mut all, mut out) = (0, 0, Vec::new());
    let mut after_dot = false;
    while i < cs.len() {
        let c = cs[i];
        all += 1;
        if c.is_whitespace() {
            while i < cs.len() && cs[i].is_whitespace() {
                i += 1;
            }
            continue;
        }
        if c == '/' && cs.get(i + 1) == Some(&'/') || c == '#' {
            out.push(Tok::Other);
            break;
        }
        if c == '"' || c == '\'' {
            i += 1;
            while i < cs.len() {
                if cs[i] == c {
                    if cs.get(i + 1) == Some(&c) && c == '"' {
                        i += 2;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            i += 1;
            out.push(Tok::Other);
            after_dot = false;
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            let w: String = cs[start..i].iter().collect::<String>().to_lowercase();
            let annotation = start > 0 && cs[start - 1] == '&';
            out.push(if !annotation && (after_dot || !KEYWORDS.contains(&w.as_str())) { Tok::Name } else { Tok::Other });
            after_dot = false;
            continue;
        }
        if c.is_ascii_digit() {
            while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') {
                i += 1;
            }
            out.push(Tok::Other);
            continue;
        }
        after_dot = c == '.';
        out.push(Tok::Other);
        i += 1;
    }
    (all, out)
}

fn parsed_as_code(text: &str) -> bool {
    let mut un = text;
    while let Some(rest) = un.strip_prefix("//") {
        un = rest;
    }
    if !looks_like_code(text) {
        return false;
    }
    let (all, toks) = tokens(un);
    !(all >= 2 && toks.windows(2).any(|w| w[0] == Tok::Name && w[1] == Tok::Name))
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let comments = m.comments();
    let descriptions: Vec<(usize, usize)> = m
        .methods()
        .iter()
        .filter_map(|f| {
            let d = f.description(m);
            Some((d.first()?.start_byte(), d.last()?.end_byte()))
        })
        .collect();
    let mut groups: Vec<Vec<Node>> = Vec::new();
    for c in comments {
        if let Some(g) = groups.last_mut() {
            let last = *g.last().unwrap();
            if last.start_position().row + 1 == c.start_position().row
                && m.text[last.end_byte()..c.start_byte()].chars().all(char::is_whitespace)
            {
                g.push(c);
                continue;
            }
        }
        groups.push(vec![c]);
    }
    let mut out = Vec::new();
    for g in groups {
        let (a, b) = (g[0], *g.last().unwrap());
        if descriptions.iter().any(|(s, e)| *s <= a.start_byte() && b.end_byte() <= *e) {
            continue;
        }
        if g.iter().any(|c| parsed_as_code(m.src(*c))) {
            out.push(r.at(m, m.span(a, b), MSG));
        }
    }
    out
}
