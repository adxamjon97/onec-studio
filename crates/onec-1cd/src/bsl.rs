//! A light reading of 1C module text (BSL): the blocks it is made of (procedures, functions, regions, conditions,
//! loops, attempts) for folding and the outline, the methods it declares, and words to jump from.
//! It is not a parser of the language: it follows keywords at the level of words, outside strings and comments.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Procedure,
    Function,
    Region,
    If,
    Loop,
    Try,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub kind: BlockKind,
    /// The name of a procedure, function or region; empty for the others.
    pub name: String,
    /// Lines, from 0: the first and the last (`КонецПроцедуры`, `#КонецОбласти`…).
    pub start: usize,
    pub end: usize,
    /// `Экспорт` after the parameters.
    pub export: bool,
    /// Blocks around this one.
    pub depth: usize,
}

/// Words of a line outside strings and comments, lowercased, with their char positions; `in_str` carries a
/// string that goes on to the next line.
pub fn words(line: &str, in_str: &mut bool) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut start = 0;
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    // a continued string starts with `|` after spaces
    if *in_str {
        let t = line.trim_start();
        // comments and empty lines may stand between the lines of a string
        if t.is_empty() || t.starts_with("//") {
            return out;
        }
        if !(t.starts_with('|') || t.starts_with('"')) {
            *in_str = false;
        }
    }
    while i < chars.len() {
        let c = chars[i];
        if *in_str {
            if c == '"' {
                if chars.get(i + 1) == Some(&'"') {
                    i += 2;
                    continue;
                }
                *in_str = false;
            }
            i += 1;
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            break;
        }
        if c == '"' {
            if !word.is_empty() {
                out.push((start, std::mem::take(&mut word).to_lowercase()));
            }
            *in_str = true;
            i += 1;
            continue;
        }
        if c.is_alphanumeric() || c == '_' {
            if word.is_empty() {
                start = i;
            }
            word.push(c);
        } else {
            if !word.is_empty() {
                out.push((start, std::mem::take(&mut word).to_lowercase()));
            }
            if c == '#' {
                // a preprocessor word: `#Область`, `#КонецОбласти`, `#Если`
                start = i;
                word.push('#');
            }
        }
        i += 1;
    }
    if !word.is_empty() {
        out.push((start, word.to_lowercase()));
    }
    out
}

/// The name that follows a keyword: `Процедура ПередЗаписью(Отказ)` → «ПередЗаписью».
fn name_after(line: &str, at: usize) -> String {
    line.chars()
        .skip(at)
        .skip_while(|c| c.is_alphanumeric() || *c == '_' || *c == '#')
        .skip_while(|c| c.is_whitespace())
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect()
}

fn opener(w: &str) -> Option<BlockKind> {
    Some(match w {
        "процедура" | "procedure" => BlockKind::Procedure,
        "функция" | "function" => BlockKind::Function,
        "#область" | "#region" => BlockKind::Region,
        "если" | "if" => BlockKind::If,
        "для" | "for" | "пока" | "while" => BlockKind::Loop,
        "попытка" | "try" => BlockKind::Try,
        _ => return None,
    })
}

fn closer(w: &str) -> Option<BlockKind> {
    Some(match w {
        "конецпроцедуры" | "endprocedure" => BlockKind::Procedure,
        "конецфункции" | "endfunction" => BlockKind::Function,
        "#конецобласти" | "#endregion" => BlockKind::Region,
        "конецесли" | "endif" => BlockKind::If,
        "конеццикла" | "enddo" => BlockKind::Loop,
        "конецпопытки" | "endtry" => BlockKind::Try,
        _ => return None,
    })
}

/// The blocks of a module, in the order they start. Blocks left open at the end of the text are dropped.
pub fn blocks<S: AsRef<str>>(lines: &[S]) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut in_str = false;
    for (n, line) in lines.iter().enumerate() {
        let line = line.as_ref();
        let ws = words(line, &mut in_str);
        let mut k = 0;
        while k < ws.len() {
            let (at, w) = &ws[k];
            // `Для Каждого … Из … Цикл` and `Пока … Цикл`: one loop, `Цикл` is not a new one;
            // `ИначеЕсли … Тогда` belongs to its `Если`; `#Если` of the preprocessor is not a block here
            if let Some(kind) = opener(w) {
                let name = match kind {
                    BlockKind::Procedure | BlockKind::Function | BlockKind::Region => {
                        name_after(line, *at)
                    }
                    _ => String::new(),
                };
                let export = matches!(kind, BlockKind::Procedure | BlockKind::Function)
                    && ws[k + 1..]
                        .iter()
                        .any(|(_, x)| x == "экспорт" || x == "export");
                out.push(Block {
                    kind,
                    name,
                    start: n,
                    end: n,
                    export,
                    depth: stack.len(),
                });
                stack.push(out.len() - 1);
            } else if let Some(kind) = closer(w) {
                // close the nearest block of this kind; blocks left open inside it end here too
                if let Some(p) = stack.iter().rposition(|&b| out[b].kind == kind) {
                    for b in stack.drain(p..) {
                        out[b].end = n;
                    }
                }
            }
            k += 1;
        }
    }
    for b in stack {
        out[b].end = out[b].start;
    }
    out.retain(|b| {
        b.end > b.start
            || matches!(
                b.kind,
                BlockKind::Procedure | BlockKind::Function | BlockKind::Region
            )
    });
    out
}

/// The procedures and functions of a module: name, first line, `Экспорт`.
pub fn methods<S: AsRef<str>>(lines: &[S]) -> Vec<(String, usize, bool)> {
    blocks(lines)
        .into_iter()
        .filter(|b| matches!(b.kind, BlockKind::Procedure | BlockKind::Function))
        .map(|b| (b.name, b.start, b.export))
        .collect()
}

/// The word at a char position, and the word before it when they are joined by a dot: `Модуль.Метод` →
/// (Some("Модуль"), "Метод"). None outside words, strings and comments are not told apart here.
pub fn word_at(line: &str, col: usize) -> Option<(Option<String>, String)> {
    let chars: Vec<char> = line.chars().collect();
    let is_w = |c: char| c.is_alphanumeric() || c == '_';
    if col >= chars.len() || !is_w(chars[col]) {
        return None;
    }
    let mut a = col;
    while a > 0 && is_w(chars[a - 1]) {
        a -= 1;
    }
    let mut b = col;
    while b < chars.len() && is_w(chars[b]) {
        b += 1;
    }
    let word: String = chars[a..b].iter().collect();
    let mut q = None;
    if a > 1 && chars[a - 1] == '.' && is_w(chars[a - 2]) {
        let mut s = a - 1;
        while s > 0 && is_w(chars[s - 1]) {
            s -= 1;
        }
        q = Some(chars[s..a - 1].iter().collect());
    }
    Some((q, word))
}

/// Positions (line, char) where `name` is used as a word in the text, outside strings and comments.
pub fn uses<S: AsRef<str>>(lines: &[S], name: &str) -> Vec<(usize, usize)> {
    let low = name.to_lowercase();
    let mut out = Vec::new();
    let mut in_str = false;
    for (n, line) in lines.iter().enumerate() {
        for (at, w) in words(line.as_ref(), &mut in_str) {
            if w == low {
                out.push((n, at));
            }
        }
    }
    out
}

/// Words that go one level left of the block they are in: `Иначе`, `ИначеЕсли`, `Исключение`.
fn middle(w: &str) -> bool {
    matches!(
        w,
        "иначе" | "иначеесли" | "исключение" | "else" | "elsif" | "except"
    )
}

/// Text laid out by blocks, as the Designer does it: the body of a procedure, a condition, a loop or an
/// attempt one `indent` deeper than its first line; `Иначе`, `Исключение` and the end level with it; regions and
/// preprocessor lines do not shift the code; trailing spaces go; no more than one empty line in a row. A statement
/// that goes on below (`Если … И …` up to `Тогда`, arguments, a query string) keeps its own layout as far as it is
/// sensible. Words are not changed.
pub fn reindent<S: AsRef<str>>(lines: &[S], indent: &str) -> Vec<String> {
    reindent_with(lines, indent, false)
}

/// As [`reindent`]; `pipe_deeper` puts the lines of a string that starts at the end of its line (`Текст = "`)
/// one level deeper than that line, as queries are written.
pub fn reindent_with<S: AsRef<str>>(lines: &[S], indent: &str, pipe_deeper: bool) -> Vec<String> {
    // one level of the text as it is: a tab, or the smallest run of leading spaces when there are no tabs
    let tabs = lines.iter().any(|l| l.as_ref().starts_with('\t'));
    let runs = || {
        lines
            .iter()
            .map(|l| l.as_ref().chars().take_while(|c| *c == ' ').count())
    };
    let own = indent.len();
    let unit = if tabs {
        4
    } else if !indent.contains('\t') && own > 0 && runs().all(|n| n % own == 0) {
        // text laid out with this indent already
        own
    } else {
        lines
            .iter()
            .map(|l| l.as_ref().chars().take_while(|c| *c == ' ').count())
            .filter(|n| (2..=8).contains(n))
            .min()
            .unwrap_or(4)
    };
    // the width of the leading blanks in levels × 4, a tab counted as one level
    let cols = |l: &str| -> usize {
        let n: usize = l
            .chars()
            .take_while(|c| c.is_whitespace())
            .map(|c| if c == '\t' { unit } else { 1 })
            .sum();
        n * 4 / unit
    };
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut depth: usize = 0;
    let mut in_str = false;
    let mut empty = 0;
    // where the string that goes on started: its new level and its old width
    let mut start = (0usize, 0usize, false, false);
    // the previous line of code asks for more: `Текст =`, `Функция(А,`
    let mut more = false;
    let mut head = String::new();
    let mut head_level = 0;
    for line in lines {
        let line = line.as_ref();
        let t = line.trim();
        if in_str {
            // a line of a string that goes on keeps its place against the line the string started on
            let extra = cols(line).saturating_sub(start.1) / 4;
            let _ = words(line, &mut in_str);
            // as far from the line the string started on as before, or one deeper for a query
            let extra = if pipe_deeper && start.3 { 1 } else { extra };

            if t.is_empty() {
                out.push(String::new());
            } else {
                out.push(format!("{}{t}", indent.repeat(start.0 + extra)));
            }
            if !in_str {
                let code = t.split("//").next().unwrap_or("").trim_end();
                more = !code.ends_with(';');
            }
            empty = 0;
            continue;
        }
        if t.is_empty() {
            empty += 1;
            if empty <= 1 {
                out.push(String::new());
            }
            continue;
        }
        empty = 0;
        let ws = words(line, &mut in_str);
        let first = ws.first().map(|(_, w)| w.as_str()).unwrap_or("");
        let mut level = depth;
        let mut counted_first = false;
        if let Some(k) = closer(first) {
            if k != BlockKind::Region {
                depth = depth.saturating_sub(1);
                level = depth;
                counted_first = true;
            }
        } else if middle(first) {
            level = depth.saturating_sub(1);
        } else if more {
            // a line that goes on: where it was, if that is a sensible place; a string under its `=`
            let base = head_level;
            let low = if t.starts_with('"') { base } else { base + 1 };
            let was = cols(line) / 4;
            level = if (low..=base + 24).contains(&was) {
                was
            } else {
                low
            };
        } else if t.starts_with("//") {
            // a comment keeps its place near the code: it often belongs to the `Иначе` below it
            let was = cols(line) / 4;
            level = was.clamp(depth.saturating_sub(1), depth + 1);
        }
        if t.starts_with('#') {
            level = 0;
        }
        out.push(format!("{}{t}", indent.repeat(level)));
        if in_str {
            let code = t.split("//").next().unwrap_or("").trim_end();
            start = (
                level,
                cols(line),
                t.starts_with('"'),
                code.ends_with('"') && code.len() > 1,
            );
        }
        let code = t.split("//").next().unwrap_or("").trim_end();
        // the statement goes on below until its end: `;`, `Тогда`, `Цикл`, `)` of a header
        if !more {
            head = first.to_string();
            head_level = level;
        }
        let last = ws.last().map(|(_, w)| w.as_str()).unwrap_or("");
        let ends = match head.as_str() {
            "если" | "иначеесли" | "if" | "elsif" => matches!(last, "тогда" | "then"),
            "пока" | "для" | "while" | "for" => matches!(last, "цикл" | "do"),
            "процедура" | "функция" | "procedure" | "function" => {
                code.ends_with(')') || matches!(last, "экспорт" | "export")
            }
            _ => {
                code.ends_with(';')
                    || closer(first).is_some()
                    || middle(first)
                    || opener(first).is_some()
            }
        };
        more = !t.starts_with("//")
            && !t.starts_with('#')
            && !t.starts_with('&')
            && !t.starts_with('~')
            && !ends;
        for (k, (_, w)) in ws.iter().enumerate() {
            if k == 0 && counted_first {
                continue;
            }
            if let Some(b) = opener(w) {
                if b != BlockKind::Region {
                    depth += 1;
                }
            } else if let Some(b) = closer(w) {
                if b != BlockKind::Region {
                    depth = depth.saturating_sub(1);
                }
            }
        }
    }
    // no empty lines at the end
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "#Область ПрограммныйИнтерфейс

// Процедура в комментарии не считается
Процедура Заполнить(Данные) Экспорт
\tДля Каждого Строка Из Данные Цикл
\t\tЕсли Строка.Сумма > 0 Тогда
\t\t\tТекст = \"КонецЕсли в строке
\t\t\t|и Процедура тоже\";
\t\tИначеЕсли Истина Тогда
\t\tКонецЕсли;
\tКонецЦикла;
КонецПроцедуры

&НаСервере
Функция Сумма() Возврат 1; КонецФункции

#КонецОбласти";

    #[test]
    fn finds_blocks_and_methods() {
        let lines: Vec<&str> = TEXT.lines().collect();
        let b = blocks(&lines);
        let kinds: Vec<(BlockKind, usize, usize)> =
            b.iter().map(|b| (b.kind, b.start, b.end)).collect();
        assert_eq!(
            kinds,
            vec![
                (BlockKind::Region, 0, 16),
                (BlockKind::Procedure, 3, 11),
                (BlockKind::Loop, 4, 10),
                (BlockKind::If, 5, 9),
                (BlockKind::Function, 14, 14),
            ]
        );
        assert_eq!(b[0].name, "ПрограммныйИнтерфейс");
        assert_eq!(b[1].name, "Заполнить");
        assert!(b[1].export);
        assert!(!b[4].export);
        assert_eq!(b[3].depth, 3);
        let m = methods(&lines);
        assert_eq!(
            m,
            vec![("Заполнить".into(), 3, true), ("Сумма".into(), 14, false)]
        );
    }

    #[test]
    fn reindents_by_blocks() {
        let src = "#Область Тест\nПроцедура А()\nЕсли Истина Тогда   \nТекст = \"ВЫБРАТЬ\n|  1\";\n\n\n\nИначе\nДля Каждого Х Из С Цикл\nПопытка\nА = 1;\nИсключение\nКонецПопытки;\nКонецЦикла;\nКонецЕсли;\nКонецПроцедуры\n#КонецОбласти\n";
        let lines: Vec<&str> = src.lines().collect();
        let got = reindent(&lines, "\t").join("\n");
        let want = "#Область Тест\nПроцедура А()\n\tЕсли Истина Тогда\n\t\tТекст = \"ВЫБРАТЬ\n\t\t|  1\";\n\n\tИначе\n\t\tДля Каждого Х Из С Цикл\n\t\t\tПопытка\n\t\t\t\tА = 1;\n\t\t\tИсключение\n\t\t\tКонецПопытки;\n\t\tКонецЦикла;\n\tКонецЕсли;\nКонецПроцедуры\n#КонецОбласти";
        assert_eq!(got, want);
    }

    #[test]
    fn keeps_queries_under_their_quote() {
        let src = [
            "Процедура А()",
            "ТекстЗапроса =",
            "\"ВЫБРАТЬ",
            "|\tПоле",
            "|ИЗ Т\";",
            "Б = Ф(1,",
            "2);",
            "КонецПроцедуры",
        ];
        let got = reindent(&src, "\t");
        assert_eq!(
            got,
            [
                "Процедура А()",
                "\tТекстЗапроса =",
                "\t\"ВЫБРАТЬ",
                "\t|\tПоле",
                "\t|ИЗ Т\";",
                "\tБ = Ф(1,",
                "\t\t2);",
                "КонецПроцедуры"
            ]
        );
    }

    #[test]
    fn words_at_positions_and_uses() {
        assert_eq!(
            word_at("\tОбщегоНазначения.СообщитьПользователю(Текст);", 20),
            Some((
                Some("ОбщегоНазначения".into()),
                "СообщитьПользователю".into()
            ))
        );
        assert_eq!(
            word_at("Заполнить(Данные);", 2),
            Some((None, "Заполнить".into()))
        );
        let lines = [
            "Заполнить(1); // Заполнить",
            "Т = \"Заполнить\"; заполнить(2);",
        ];
        assert_eq!(uses(&lines, "Заполнить"), vec![(0, 0), (1, 17)]);
    }
}
