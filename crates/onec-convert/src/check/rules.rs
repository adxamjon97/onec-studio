//! Level 1 rules: text and tokens only. Keys, defaults and messages follow BSL Language Server
//! (https://1c-syntax.github.io/bsl-language-server/diagnostics/), written here from its descriptions
//! and checked against its reports (tests/check-calibrate.py), not ported from its code.
use super::lexer::{Kind, Tok};
use super::methods::{self, Method};
use super::Issue;
use regex::Regex;
use std::sync::OnceLock;

/// Rule metadata: key (as in BSL LS), type and severity (as in SonarQube).
pub struct Rule {
    pub key: &'static str,
    pub kind: &'static str,
    pub severity: &'static str,
    pub run: fn(&Src, &mut Vec<Issue>),
}

/// One module: its text by lines and tokens.
pub struct Src<'a> {
    pub lines: Vec<&'a str>,
    pub toks: Vec<Tok>,
}

pub const RULES: &[Rule] = &[
    Rule { key: "LineLength", kind: "CODE_SMELL", severity: "MINOR", run: line_length },
    Rule { key: "ConsecutiveEmptyLines", kind: "CODE_SMELL", severity: "INFO", run: consecutive_empty_lines },
    Rule { key: "InvalidCharacterInFile", kind: "ERROR", severity: "MAJOR", run: invalid_character },
    Rule { key: "YoLetterUsage", kind: "CODE_SMELL", severity: "INFO", run: yo_letter },
    Rule { key: "UsingServiceTag", kind: "CODE_SMELL", severity: "INFO", run: service_tag },
    Rule { key: "SpaceAtStartComment", kind: "CODE_SMELL", severity: "INFO", run: space_at_start_comment },
    Rule { key: "CanonicalSpellingKeywords", kind: "CODE_SMELL", severity: "INFO", run: canonical_keywords },
    Rule { key: "LatinAndCyrillicSymbolInWord", kind: "CODE_SMELL", severity: "MINOR", run: latin_and_cyrillic },
    Rule { key: "IncorrectLineBreak", kind: "CODE_SMELL", severity: "INFO", run: incorrect_line_break },
    Rule { key: "CognitiveComplexity", kind: "CODE_SMELL", severity: "CRITICAL", run: cognitive_complexity },
    Rule { key: "CyclomaticComplexity", kind: "CODE_SMELL", severity: "CRITICAL", run: cyclomatic_complexity },
    Rule { key: "CreateQueryInCycle", kind: "ERROR", severity: "CRITICAL", run: create_query_in_cycle },
];

fn issue(key: &'static str, line: usize, col: usize, end_line: usize, end_col: usize, msg: String) -> Issue {
    Issue { key, line, col, end_line, end_col, message: msg, bsl_ls: None, related: vec![] }
}

fn tok_issue(key: &'static str, t: &Tok, msg: impl Into<String>) -> Issue {
    issue(key, t.line, t.col, t.end_line, t.end_col, msg.into())
}

fn width(s: &str) -> usize {
    s.chars().count()
}

/// Rules on the syntax tree (crate bsl-check, ported from BSL LS): those of `only`, or all on by default.
pub fn tree_rules(m: &bsl_check::Module, only: &[String], out: &mut Vec<Issue>) {
    let only: Vec<String> = only.iter().filter(|k| bsl_check::rules::find(k).is_some()).cloned().collect();
    for d in bsl_check::check(m, &only) {
        let ((line, col), (end_line, end_col)) = d.range;
        let mut i = issue(d.code, line, col, end_line, end_col, d.message);
        i.related = d.related.iter().map(|r| (r.0 .0, r.0 .1, r.1 .0, r.1 .1)).collect();
        out.push(i);
    }
}

// --- LineLength: maxLineLength=120 ---------------------------------------------------------

/// BSL LS parameter `maxLineLength`, default 120.
fn max_line_length() -> usize {
    bsl_check::settings::int("LineLength", "maxLineLength", 120)
}

fn line_length(src: &Src, out: &mut Vec<Issue>) {
    // A line is as long as the end of its last token: trailing blanks do not count, a tab is one
    // character. Lines of a multi-line string after its first one are measured only by the tokens after it.
    let mut len = vec![0usize; src.lines.len()];
    let mut string_end_line = usize::MAX;
    for t in &src.toks {
        // `;` right after a multi-line string does not count (as BSL LS measures).
        if t.line == string_end_line && t.text == ";" {
            continue;
        }
        if t.end_line > t.line {
            string_end_line = t.end_line;
        }
        let first_end = if t.end_line == t.line {
            t.end_col
        } else {
            width(src.lines[t.line].trim_end())
        };
        len[t.line] = len[t.line].max(first_end);
    }
    for (n, &l) in len.iter().enumerate() {
        if l > max_line_length() {
            out.push(issue(
                "LineLength",
                n,
                0,
                n,
                l,
                format!("Длина строки {l} превышает максимально допустимую {}", max_line_length()),
            ));
        }
    }
}

// --- ConsecutiveEmptyLines: allowedEmptyLinesCount=1 ---------------------------------------

fn consecutive_empty_lines(src: &Src, out: &mut Vec<Issue>) {
    // Range: from the first to the last empty line of a run (blank lines count as empty).
    let push = |from: usize, to: usize, out: &mut Vec<Issue>| {
        if to > from {
            out.push(issue("ConsecutiveEmptyLines", from, 0, to, 0, "Удалите лишние последовательные пустые строки".into()));
        }
    };
    let mut start: Option<usize> = None;
    for (n, l) in src.lines.iter().enumerate() {
        if l.trim().is_empty() {
            start.get_or_insert(n);
        } else if let Some(s) = start.take() {
            push(s, n - 1, out);
        }
    }
    if let Some(s) = start {
        push(s, src.lines.len() - 1, out);
    }
}

// --- InvalidCharacterInFile ----------------------------------------------------------------

const DASHES: &[char] = &['\u{2010}', '\u{2011}', '\u{2012}', '\u{2013}', '\u{2014}', '\u{2015}', '\u{2212}', '\u{00ad}'];

fn invalid_character(src: &Src, out: &mut Vec<Issue>) {
    for t in &src.toks {
        if t.text.contains(DASHES) {
            out.push(tok_issue("InvalidCharacterInFile", t, "Нужно исправить на правильный символ \"-\""));
        } else if t.text.contains('\u{00a0}') {
            out.push(tok_issue(
                "InvalidCharacterInFile",
                t,
                "Нужно заменить символ неразрывного пробела на обычный пробел",
            ));
        }
    }
}

// --- YoLetterUsage: ё in identifiers -------------------------------------------------------

fn yo_letter(src: &Src, out: &mut Vec<Issue>) {
    for t in src.toks.iter().filter(|t| t.kind == Kind::Ident) {
        if t.text.contains(['ё', 'Ё']) {
            out.push(tok_issue("YoLetterUsage", t, "В тексте модуля использована буква \"ё\""));
        }
    }
}

// --- UsingServiceTag -----------------------------------------------------------------------

fn service_tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)^//\s*(todo|fixme|!!|mrg|@|отладка|debug|для\s*отладки|(\{\{|\}\})КОНСТРУКТОР_|(\{\{|\}\})Constructor_|\{\{MRG|\}\}MRG|Вставить содержимое обработчика|Paste handler content|Insert handler code)",
        )
        .unwrap()
    })
}

fn service_tag(src: &Src, out: &mut Vec<Issue>) {
    for t in src.toks.iter().filter(|t| t.kind == Kind::Comment) {
        if let Some(m) = service_tag_re().find(&t.text) {
            out.push(tok_issue("UsingServiceTag", t, format!("Найден служебный тег \"{}\"", m.as_str())));
        }
    }
}

// --- SpaceAtStartComment -------------------------------------------------------------------

fn space_at_start_comment(src: &Src, out: &mut Vec<Issue>) {
    for t in src.toks.iter().filter(|t| t.kind == Kind::Comment) {
        let rest = &t.text[2..];
        let ok = rest.is_empty()
            || rest.starts_with([' ', '\t'])
            || rest.trim_end().chars().all(|c| c == '/')
            || ["@", "(c)", "(с)", "©"].iter().any(|p| rest.starts_with(p))
            || looks_like_code(rest);
        if !ok {
            out.push(tok_issue(
                "SpaceAtStartComment",
                t,
                "Между символами комментария '//' и самим текстом комментария должен быть пробел.",
            ));
        }
    }
}

/// Commented-out code (`//А = Б;`, `//КонецЕсли;`, `//Если А Тогда`): BSL LS skips it; prose and query
/// texts (`//|ВЫБРАТЬ`) are checked. A heuristic fitted to BSL LS reports (UT sample: 947 of 988).
fn looks_like_code(text: &str) -> bool {
    static RE: OnceLock<[Regex; 4]> = OnceLock::new();
    let [kw, end_kw, cond, method] = RE.get_or_init(|| {
        let kws = "Если|ИначеЕсли|Иначе|КонецЕсли|Для|Пока|Цикл|КонецЦикла|Процедура|КонецПроцедуры|Функция|КонецФункции|Возврат|Попытка|Исключение|КонецПопытки|Перем|Прервать|Продолжить";
        [
            Regex::new(&format!(r"^\s*({kws})\b")).unwrap(),
            crate::re!(r"^\s*(КонецЕсли|КонецЦикла|КонецПроцедуры|КонецФункции|КонецПопытки|Иначе|Исключение|Попытка)\s*;?\s*$").clone(),
            crate::re!(r"^\s*(Если|ИначеЕсли)\b.*Тогда\s*$").clone(),
            crate::re!(r"^\s*(Процедура|Функция)\s+\w+\(").clone(),
        ]
    });
    let t = text.trim_end();
    (t.ends_with(';') && (t.contains(" = ") || t.contains('(') || kw.is_match(t)))
        || end_kw.is_match(t)
        || cond.is_match(t)
        || method.is_match(t)
}

// --- CanonicalSpellingKeywords -------------------------------------------------------------

/// Keywords and their allowed spellings.
const KEYWORDS: &[&[&str]] = &[
    &["Если", "If"], &["Тогда", "ТОГДА", "Then"], &["ИначеЕсли", "ElsIf"], &["Иначе", "ИНАЧЕ", "Else"],
    &["КонецЕсли", "EndIf"], &["Для", "For"], &["Каждого", "каждого", "Each"], &["Из", "ИЗ", "In"],
    &["По", "ПО", "To"], &["Цикл", "Do"], &["КонецЦикла", "EndDo"], &["Пока", "While"],
    &["Прервать", "Break"], &["Продолжить", "Continue"], &["Возврат", "Return"],
    &["Процедура", "Procedure"], &["КонецПроцедуры", "EndProcedure"], &["Функция", "Function"],
    &["КонецФункции", "EndFunction"], &["Перем", "Var"], &["Знач", "Val"], &["Экспорт", "Export"],
    &["Новый", "New"], &["Попытка", "Try"], &["Исключение", "Except"],
    &["ВызватьИсключение", "Raise"], &["КонецПопытки", "EndTry"], &["Истина", "True"],
    &["Ложь", "False"], &["Неопределено", "Undefined"], &["И", "And", "AND"],
    &["Или", "ИЛИ", "Or", "OR"], &["Не", "НЕ", "Not", "NOT"], &["Перейти", "Goto"],
];

/// Allowed spellings of the keyword `word` (any case), if it is one.
fn keyword_forms(word: &str) -> Option<&'static [&'static str]> {
    static MAP: OnceLock<std::collections::HashMap<String, &'static [&'static str]>> = OnceLock::new();
    let map = MAP.get_or_init(|| {
        KEYWORDS.iter().flat_map(|f| f.iter().map(move |w| (w.to_lowercase(), *f))).collect()
    });
    // Keywords are short: skip the lowercase copy for long names.
    if word.chars().count() > 17 {
        return None;
    }
    map.get(&word.to_lowercase()).copied()
}

fn canonical_keywords(src: &Src, out: &mut Vec<Issue>) {
    let mut prev: Option<&Tok> = None;
    for t in &src.toks {
        let after_dot = prev.is_some_and(|p| p.kind == Kind::Op && p.text == ".");
        if t.kind == Kind::Ident && !after_dot {
            if let Some(forms) = keyword_forms(&t.text) {
                if !forms.contains(&t.text.as_str()) {
                    out.push(tok_issue(
                        "CanonicalSpellingKeywords",
                        t,
                        format!("Ключевое слово \"{}\" написано не канонически", t.text),
                    ));
                }
            }
        }
        if t.kind != Kind::Comment {
            prev = Some(t);
        }
    }
}

// --- LatinAndCyrillicSymbolInWord ----------------------------------------------------------

const MIXED_OK: &[&str] = &[
    "ЧтениеXML", "ЧтениеJSON", "ЗаписьXML", "ЗаписьJSON", "ComОбъект", "ФабрикаXDTO", "ОбъектXDTO",
    "СоединениеFTP", "HTTPСоединение", "HTTPЗапрос", "HTTPСервисОтвет", "SMSСообщение", "WSПрокси",
];

fn is_cyr(c: char) -> bool {
    matches!(c, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё')
}

/// A name mixes scripts in a wrong way. allowTrailingPartsInAnotherLanguage: one part at the start or
/// at the end may be in the other script (`HTTPЗапрос`, `ДанныеJSON`, `ДатаRFC1123`), but not a short tail
/// after `_` (`Формат_V2`).
pub fn mixed_wrong(w: &str) -> bool {
    if MIXED_OK.contains(&w) {
        return false;
    }
    // Script of each letter; digits and `_` belong to no script.
    let letters: Vec<(usize, bool)> = w
        .chars()
        .enumerate()
        .filter(|(_, c)| c.is_ascii_alphabetic() || is_cyr(*c))
        .map(|(i, c)| (i, is_cyr(c)))
        .collect();
    let switches: Vec<usize> = letters.windows(2).filter(|p| p[0].1 != p[1].1).map(|p| p[1].0).collect();
    match switches.as_slice() {
        [] => false,
        [at] => {
            // `Формат_V2` - wrong, `ПФ_ActiveDocument` - allowed: a short tail after `_`.
            // One letter in the other script is a typo, not a part: `Cтрока`, `КоординатаX`.
            let chars: Vec<char> = w.chars().collect();
            let (head, tail) = (&chars[..*at], &chars[*at..]);
            let letters = |p: &[char]| p.iter().filter(|c| c.is_alphabetic()).count();
            (chars[at - 1] == '_' && tail.len() <= head.len()) || letters(head) == 1 || letters(tail) == 1
        }
        _ => true,
    }
}

const STATEMENT_START: &[&str] = &[
    "тогда", "иначе", "цикл", "попытка", "исключение", "then", "else", "do", "try", "except",
];

/// Only where a name is declared: methods, parameters, `Перем`, assignment targets at the start of a
/// statement (`Имя = ...`, `Имя[...] = ...` - every one, as BSL LS does), regions.
fn latin_and_cyrillic(src: &Src, out: &mut Vec<Issue>) {
    const MSG: &str = "Нельзя использовать латинские и кириллические символы в одном идентификаторе";
    let code: Vec<&Tok> = src.toks.iter().filter(|t| t.kind != Kind::Comment).collect();
    let low = |t: &Tok| t.text.to_lowercase();
    let check = |t: &Tok, out: &mut Vec<Issue>| {
        if mixed_wrong(&t.text) {
            out.push(tok_issue("LatinAndCyrillicSymbolInWord", t, MSG));
        }
    };
    let mut body_start = 0;
    let mut i = 0;
    while i < code.len() {
        let t = code[i];
        let prev = i.checked_sub(1).map(|k| code[k]);
        if t.kind == Kind::Preproc {
            // #Область Имя
            let mut w = t.text[1..].split_whitespace();
            if matches!(w.next().map(str::to_lowercase).as_deref(), Some("область" | "region")) {
                if let Some(name) = w.next().filter(|n| mixed_wrong(n)) {
                    let col = t.col + t.text[..t.text.find(name).unwrap()].chars().count();
                    out.push(issue("LatinAndCyrillicSymbolInWord", t.line, col, t.line, col + name.chars().count(), MSG.into()));
                }
            }
        } else if t.kind == Kind::Ident && !prev.is_some_and(|p| p.text == ".") {
            match low(t).as_str() {
                "процедура" | "функция" | "procedure" | "function" => {
                    if let Some(name) = code.get(i + 1).filter(|n| n.kind == Kind::Ident) {
                        check(name, out);
                    }
                    // Parameters: names followed by `,` `)` or `=`, up to the closing `)`.
                    let mut k = i + 2;
                    while k < code.len() && code[k].text != ")" {
                        let n = code[k];
                        let next = code.get(k + 1).map(|x| x.text.as_str());
                        if n.kind == Kind::Ident
                            && !matches!(low(n).as_str(), "знач" | "val")
                            && matches!(next, Some("," | ")" | "="))
                            && code[k - 1].text != "="
                        {
                            check(n, out);
                        }
                        k += 1;
                    }
                    if code.get(k + 1).is_some_and(|n| matches!(low(n).as_str(), "экспорт" | "export")) {
                        k += 1;
                    }
                    body_start = k + 1;
                    i = k;
                }
                "перем" | "var" => {
                    let mut k = i + 1;
                    while k < code.len() && code[k].text != ";" {
                        if code[k].kind == Kind::Ident && !matches!(low(code[k]).as_str(), "экспорт" | "export") {
                            check(code[k], out);
                        }
                        k += 1;
                    }
                    i = k;
                }
                _ => {
                    let stmt_start = i == body_start || prev.map_or(true, |p| {
                        p.text == ";"
                            || p.kind == Kind::Preproc
                            || p.kind == Kind::Annotation
                            || (p.kind == Kind::Ident && STATEMENT_START.contains(&low(p).as_str()))
                    });
                    // Skip `[...]` after the name: `Имя[Ключ] = ...`.
                    let mut k = i + 1;
                    if code.get(k).is_some_and(|n| n.text == "[") {
                        let mut depth = 0;
                        while k < code.len() {
                            match code[k].text.as_str() {
                                "[" => depth += 1,
                                "]" => depth -= 1,
                                _ => {}
                            }
                            k += 1;
                            if depth == 0 {
                                break;
                            }
                        }
                    }
                    if stmt_start && code.get(k).is_some_and(|n| n.text == "=") {
                        check(t, out);
                    }
                }
            }
        }
        i += 1;
    }
}

// --- IncorrectLineBreak --------------------------------------------------------------------

fn incorrect_line_break(src: &Src, out: &mut Vec<Issue>) {
    const MSG: &str = "Проверьте правильность переноса операндов, операторов и параметров";
    let code: Vec<&Tok> = src.toks.iter().filter(|t| t.kind != Kind::Comment).collect();
    for (i, t) in code.iter().enumerate() {
        let next = code.get(i + 1);
        let prev = i.checked_sub(1).map(|k| code[k]);
        // An operator at the end of a line (after a blank): it should start the next line. Not before a
        // multi-line string with text on its first line (`+` then `"ВЫБРАТЬ` / `|...`) as BSL LS.
        let last_on_line = next.is_some_and(|n| n.line > t.end_line);
        let bin_op = (t.kind == Kind::Op && ["+", "-", "*", "/", "%"].contains(&t.text.as_str()))
            || (t.kind == Kind::Ident && ["и", "или", "and", "or"].contains(&t.text.to_lowercase().as_str()));
        let spaced = prev.is_some_and(|p| p.end_line < t.line || p.end_col < t.col);
        let next_ok = next.is_some_and(|n| {
            n.kind == Kind::Str && n.end_line > n.line && n.text.lines().next().is_some_and(|l| l.trim() != "\"")
        });
        if last_on_line && bin_op && spaced && !next_ok {
            out.push(tok_issue("IncorrectLineBreak", t, MSG));
        }
        // `)` `;` at the start of a line; `,` too, unless it is alone on its line (a skipped parameter).
        let first_on_line = prev.is_some_and(|p| p.end_line < t.line);
        if first_on_line && t.kind == Kind::Op {
            let alone = next.map_or(true, |n| n.line > t.line);
            if t.text == ")" || t.text == ";" || (t.text == "," && !alone) {
                out.push(tok_issue("IncorrectLineBreak", t, MSG));
            }
        }
    }
}

// --- Complexity of methods, a query in a loop (src/check/methods.rs) --------------------------


fn complexity(src: &Src, out: &mut Vec<Issue>, key: &'static str, what: &str, limit: u32, f: fn(&[&Tok], &Method) -> u32) {
    let code = methods::code(&src.toks);
    for m in methods::methods(&code) {
        let v = f(&code, &m);
        if v > limit {
            let n = code[m.name];
            out.push(tok_issue(key, n, format!("Уменьшите {what} сложность \"{}\" с {v} до {limit}", n.text)));
        }
    }
}

fn cognitive_complexity(src: &Src, out: &mut Vec<Issue>) {
    complexity(src, out, "CognitiveComplexity", "когнитивную", bsl_check::settings::int("CognitiveComplexity", "complexityThreshold", 15) as u32, methods::cognitive);
}

fn cyclomatic_complexity(src: &Src, out: &mut Vec<Issue>) {
    complexity(src, out, "CyclomaticComplexity", "цикломатическую", bsl_check::settings::int("CyclomaticComplexity", "complexityThreshold", 20) as u32, methods::cyclomatic);
}

fn create_query_in_cycle(src: &Src, out: &mut Vec<Issue>) {
    let code = methods::code(&src.toks);
    for m in methods::methods(&code) {
        for i in methods::query_in_loop(&code, &m) {
            // From the query variable to `Выполнить`, as BSL LS marks it.
            let (v, e) = (code[i - 2], code[i]);
            out.push(issue("CreateQueryInCycle", v.line, v.col, e.end_line, e.end_col, "Обращение к запросу в цикле".into()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> Vec<(&'static str, usize)> {
        let src = Src { lines: text.split('\n').collect(), toks: super::super::lexer::lex(text) };
        let mut out = Vec::new();
        for r in RULES {
            (r.run)(&src, &mut out);
        }
        out.into_iter().map(|i| (i.key, i.line)).collect()
    }

    #[test]
    fn rules_fire() {
        let t = "//плохо\nЕсли А тогда\n\n\nКонецЕсли;\nА = Б +\n  В;\nПеремЁж = 1; // TODO\nПерем Cтрока;";
        let got = run(t);
        for want in [
            ("SpaceAtStartComment", 0),
            ("CanonicalSpellingKeywords", 1),
            ("ConsecutiveEmptyLines", 2),
            ("IncorrectLineBreak", 5),
            ("YoLetterUsage", 7),
            ("UsingServiceTag", 7),
            ("LatinAndCyrillicSymbolInWord", 8),
        ] {
            assert!(got.contains(&want), "{want:?} not in {got:?}");
        }
    }

    #[test]
    fn mixed_names() {
        for ok in ["ПФ_ActiveDocument", "ЗапросHTTP", "HTTPЗапрос", "ДатаRFC1123", "Base64ВСтроку", "Значения_ОборудованияOffline", "Имя"] {
            assert!(!mixed_wrong(ok), "{ok}");
        }
        for bad in ["Cтрока", "КоординатаX", "ЭтоLinuxКлиент", "Формат_V2"] {
            assert!(mixed_wrong(bad), "{bad}");
        }
    }
}
