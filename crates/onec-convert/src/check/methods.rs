//! Methods of a module and their complexity: cognitive (SonarSource "Cognitive Complexity", as BSL LS counts
//! it for BSL) and cyclomatic; a query run inside a loop. Values are checked against BSL LS reports
//! (tests/check-calibrate.py, metrics of files and messages of CognitiveComplexity / CyclomaticComplexity).
use super::lexer::{Kind, Tok};

pub struct Method {
    /// Index of the name token in the code tokens.
    pub name: usize,
    /// Code tokens of the body: from after the header to `КонецПроцедуры`/`КонецФункции` (exclusive).
    pub body: std::ops::Range<usize>,
}

fn low(t: &Tok) -> String {
    t.text.to_lowercase()
}

fn is(t: &Tok, words: &[&str]) -> bool {
    t.kind == Kind::Ident && bsl_check::module::is_name(&t.text, words)
}

const METHOD: &[&str] = &["процедура", "функция", "procedure", "function"];
const END_METHOD: &[&str] = &["конецпроцедуры", "конецфункции", "endprocedure", "endfunction"];

/// Tokens without comments: the code.
pub fn code(toks: &[Tok]) -> Vec<&Tok> {
    toks.iter().filter(|t| t.kind != Kind::Comment).collect()
}

pub fn methods(code: &[&Tok]) -> Vec<Method> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < code.len() {
        let after_dot = i > 0 && code[i - 1].text == ".";
        if !after_dot && is(code[i], METHOD) && code.get(i + 1).is_some_and(|t| t.kind == Kind::Ident) {
            let name = i + 1;
            // Header: up to the `)` of the parameters, then `Экспорт`.
            let mut k = i + 2;
            let mut depth = 0;
            while k < code.len() {
                match code[k].text.as_str() {
                    "(" => depth += 1,
                    ")" => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                k += 1;
            }
            k += 1;
            if code.get(k).is_some_and(|t| is(t, &["экспорт", "export"])) {
                k += 1;
            }
            let start = k;
            while k < code.len() && !is(code[k], END_METHOD) {
                k += 1;
            }
            out.push(Method { name, body: start..k });
            i = k;
        }
        i += 1;
    }
    out
}

const IF: &[&str] = &["если", "if"];
const ELSIF: &[&str] = &["иначеесли", "elsif"];
const ELSE: &[&str] = &["иначе", "else"];
const END_IF: &[&str] = &["конецесли", "endif"];
const LOOP: &[&str] = &["для", "пока", "for", "while"];
const DO: &[&str] = &["цикл", "do"];
const END_LOOP: &[&str] = &["конеццикла", "enddo"];
const TRY: &[&str] = &["попытка", "try"];
const EXCEPT: &[&str] = &["исключение", "except"];
const END_TRY: &[&str] = &["конецпопытки", "endtry"];
const AND: &[&str] = &["и", "and"];
const OR: &[&str] = &["или", "or"];
const GOTO: &[&str] = &["перейти", "goto"];

/// Cognitive complexity of a body: +1 for Если/ИначеЕсли/Иначе, loops, Исключение, `?(`, Перейти, each
/// sequence of like logical operators, a recursive call; Если, loops, Исключение and `?(` add the nesting level too.
pub fn cognitive(code: &[&Tok], m: &Method) -> u32 {
    let name = low(code[m.name]);
    let mut total = 0u32;
    let mut nesting = 0u32;
    // What each open block is: to know what closes it and how nesting changes.
    let mut stack: Vec<&str> = Vec::new();
    // Ternaries: the paren depth at which each `?(` closes.
    let mut paren = 0i32;
    let mut ternary: Vec<i32> = Vec::new();
    let mut last_logic: Option<bool> = None;
    for i in m.body.clone() {
        let t = code[i];
        let after_dot = i > 0 && code[i - 1].text == ".";
        if t.kind == Kind::Op {
            match t.text.as_str() {
                "?" if code.get(i + 1).is_some_and(|n| n.text == "(") => {
                    total += 1 + nesting;
                    nesting += 1;
                    ternary.push(paren + 1);
                }
                "(" => paren += 1,
                ")" => {
                    if ternary.last() == Some(&paren) {
                        ternary.pop();
                        nesting -= 1;
                    }
                    paren -= 1;
                }
                ";" | "," => last_logic = None,
                _ => {}
            }
            continue;
        }
        if t.kind != Kind::Ident || after_dot {
            continue;
        }
        if is(t, AND) || is(t, OR) {
            let or = is(t, OR);
            if last_logic != Some(or) {
                total += 1;
            }
            last_logic = Some(or);
            continue;
        }
        if is(t, IF) {
            total += 1 + nesting;
            nesting += 1;
            stack.push("if");
            last_logic = None;
        } else if is(t, ELSIF) || is(t, ELSE) {
            total += 1;
            last_logic = None;
        } else if is(t, END_IF) {
            if stack.pop() == Some("if") {
                nesting = nesting.saturating_sub(1);
            }
        } else if is(t, LOOP) {
            total += 1 + nesting;
            nesting += 1;
            stack.push("loop");
            last_logic = None;
        } else if is(t, DO) {
            last_logic = None;
        } else if is(t, END_LOOP) {
            if stack.pop() == Some("loop") {
                nesting = nesting.saturating_sub(1);
            }
        } else if is(t, TRY) {
            stack.push("try");
        } else if is(t, EXCEPT) {
            total += 1 + nesting;
            nesting += 1;
            if let Some(top) = stack.last_mut() {
                *top = "except";
            }
        } else if is(t, END_TRY) {
            if stack.pop() == Some("except") {
                nesting = nesting.saturating_sub(1);
            }
        } else if is(t, GOTO) {
            total += 1;
        } else if bsl_check::module::eq_ci(&t.text, &name) && code.get(i + 1).is_some_and(|n| n.text == "(") {
            total += 1;
        } else if is(t, &["тогда", "then"]) {
            last_logic = None;
        }
    }
    total
}

/// Cyclomatic complexity of a body: 1 + Если, ИначеЕсли, Иначе, loops, Попытка, `?(`, И, ИЛИ, and +1 for each
/// parenthesized group (not a call) with И/ИЛИ directly inside - as BSL LS counts.
pub fn cyclomatic(code: &[&Tok], m: &Method) -> u32 {
    const NOT_CALLEE: &[&str] = &["и", "или", "не", "если", "иначеесли", "пока", "возврат", "тогда", "and", "or", "not", "if", "elsif", "while", "return", "then"];
    let mut total = 1u32;
    // Open parens: is it a group (not a call / ternary), has a logical operator directly inside.
    let mut parens: Vec<(bool, bool)> = Vec::new();
    for i in m.body.clone() {
        let t = code[i];
        if i > 0 && code[i - 1].text == "." {
            continue;
        }
        match (t.kind, t.text.as_str()) {
            (Kind::Op, "?") if code.get(i + 1).is_some_and(|n| n.text == "(") => total += 1,
            (Kind::Op, "(") => {
                let prev = i.checked_sub(1).map(|k| code[k]);
                let call = prev.is_some_and(|p| {
                    p.text == "?" || p.text == "]" || p.text == ")" || (p.kind == Kind::Ident && !is(p, NOT_CALLEE))
                });
                parens.push((!call, false));
            }
            (Kind::Op, ")") => {
                if let Some((true, true)) = parens.pop() {
                    total += 1;
                }
            }
            (Kind::Ident, _) if is(t, AND) || is(t, OR) => {
                total += 1;
                if let Some(top) = parens.last_mut() {
                    top.1 = true;
                }
            }
            (Kind::Ident, _) if is(t, IF) || is(t, ELSIF) || is(t, ELSE) || is(t, LOOP) || is(t, TRY) => total += 1,
            _ => {}
        }
    }
    total
}

/// `Запрос.Выполнить()` inside a loop (`ВыполнитьПакет` - not, as in BSL LS), where `Запрос` got `Новый Запрос` in this method:
/// the indexes of the `Выполнить` tokens.
pub fn query_in_loop(code: &[&Tok], m: &Method) -> Vec<usize> {
    let mut queries: Vec<String> = Vec::new();
    for i in m.body.clone() {
        // Имя = Новый Запрос / Новый Запрос(...) / Новый("Запрос")
        if code[i].text == "=" && i > 0 && code[i - 1].kind == Kind::Ident {
            let n = |k: usize, w: &[&str]| code.get(i + k).is_some_and(|t| bsl_check::module::is_name(&t.text, w));
            if n(1, &["новый", "new"]) && (n(2, &["запрос", "query"]) || n(3, &["\"запрос\""])) {
                queries.push(low(code[i - 1]));
            }
        }
    }
    let mut out = Vec::new();
    let mut loops = 0usize;
    for i in m.body.clone() {
        let t = code[i];
        if is(t, DO) {
            loops += 1;
        } else if is(t, END_LOOP) {
            loops = loops.saturating_sub(1);
        } else if loops > 0
            && is(t, &["выполнить", "execute"])
            && i >= 2
            && code[i - 1].text == "."
            && queries.contains(&low(code[i - 2]))
        {
            out.push(i);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::lexer::lex;

    fn first(text: &str) -> (u32, u32, usize) {
        let toks = lex(text);
        let code = code(&toks);
        let m = &methods(&code)[0];
        (cognitive(&code, m), cyclomatic(&code, m), query_in_loop(&code, m).len())
    }

    #[test]
    fn complexity() {
        // Если +1; Для (nesting 1) +2; Если (nesting 2) +3; И +1; Иначе +1; ?( (nesting 2) +3.
        let t = "Процедура П(А) Экспорт\n Если А Тогда\n  Для Каждого Б Из А Цикл\n   Если Б И А Тогда\n   Иначе\n   КонецЕсли;\n   В = ?(Б, 1, 2);\n  КонецЦикла;\n КонецЕсли;\nКонецПроцедуры";
        let (cog, cyc, _) = first(t);
        assert_eq!(cog, 1 + 2 + 3 + 1 + 1 + 3);
        assert_eq!(cyc, 1 + 3 + 1 + 1 + 1);
    }

    #[test]
    fn query_in_cycle() {
        let t = "Функция Ф()\n Запрос = Новый Запрос;\n Для Каждого С Из Т Цикл\n  Р = Запрос.Выполнить();\n КонецЦикла;\n Запрос.Выполнить();\nКонецФункции";
        assert_eq!(first(t).2, 1);
    }
}
