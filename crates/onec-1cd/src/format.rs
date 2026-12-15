//! Formatting of module text by rules the user turns on: indentation by blocks ([`bsl::reindent`]), spaces
//! instead of tabs, no empty lines at the start and the end of a block, queries laid out as
//! `Текст = "` / `|ВЫБРАТЬ` / `|";`, one space after a comma. Words are never changed, and strings that are not
//! queries keep every character.
use crate::bsl;

#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    /// Spaces instead of tabs: this many for a level; 0 keeps tabs.
    pub spaces: usize,
    /// No empty lines right after the first line of a block and right before its end.
    pub trim_blocks: bool,
    /// Queries: `Текст = "` on its own, the lines `|…` one level deeper, `|";` closing.
    pub queries: bool,
    /// One space after a comma.
    pub comma_space: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            spaces: 0,
            trim_blocks: true,
            queries: true,
            comma_space: true,
        }
    }
}

/// Words a query starts with.
const QUERY_START: &[&str] = &["ВЫБРАТЬ", "SELECT", "УНИЧТОЖИТЬ", "DROP"];

/// Parts of a line: code, a string (with its quotes) or a comment.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Code,
    Str,
    Comment,
}

/// The line cut into parts; `in_str` carries a string that goes on to the next line.
fn parts(line: &str, in_str: &mut bool) -> Vec<(Part, String)> {
    let mut out: Vec<(Part, String)> = Vec::new();
    let push = |out: &mut Vec<(Part, String)>, p: Part, c: char| match out.last_mut() {
        Some((q, s)) if *q == p => s.push(c),
        _ => out.push((p, c.to_string())),
    };
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    if *in_str {
        let t = line.trim_start();
        if t.is_empty() || t.starts_with("//") || !(t.starts_with('|') || t.starts_with('"')) {
            // a comment between the lines of a string, or the string was not closed: code again
            if !t.starts_with("//") && !t.is_empty() {
                *in_str = false;
            }
            if t.starts_with("//") || t.is_empty() {
                let lead = line.len() - t.len();
                if lead > 0 {
                    out.push((Part::Code, line[..lead].to_string()));
                }
                if !t.is_empty() {
                    out.push((Part::Comment, t.to_string()));
                }
                return out;
            }
        }
    }
    while i < chars.len() {
        let c = chars[i];
        if *in_str {
            push(&mut out, Part::Str, c);
            if c == '"' {
                if chars.get(i + 1) == Some(&'"') {
                    push(&mut out, Part::Str, '"');
                    i += 2;
                    continue;
                }
                *in_str = false;
            }
            i += 1;
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            out.push((Part::Comment, chars[i..].iter().collect()));
            return out;
        }
        if c == '"' {
            *in_str = true;
            out.push((Part::Str, "\"".into()));
            i += 1;
            continue;
        }
        push(&mut out, Part::Code, c);
        i += 1;
    }
    out
}

/// Whether the text of a string (without the opening quote, maybe without `|`) starts a query.
fn is_query(rest: &str) -> bool {
    let t = rest.trim_start_matches('|').trim_start();
    let w: String = t.chars().take_while(|c| c.is_alphanumeric()).collect();
    QUERY_START.contains(&w.as_str())
}

/// Queries laid out as `Текст = "` / `|ВЫБРАТЬ …` / `|";`.
fn lay_out_queries(lines: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(lines.len() + 16);
    let mut in_str = false;
    let mut query = false;
    let mut k = 0;
    while k < lines.len() {
        let line = &lines[k];
        if in_str {
            let mut s = true;
            let _ = parts(line, &mut s);
            let t = line.trim();
            if query && !s && t.starts_with('|') {
                // the closing line: its text goes on a line of its own, then `|";`
                if let Some(body) = t.strip_suffix("\";") {
                    let lead = &line[..line.len() - line.trim_start().len()];
                    if body.trim_start_matches('|').trim().is_empty() {
                        out.push(format!("{lead}|\";"));
                    } else {
                        out.push(format!("{lead}{}", body.trim_end()));
                        out.push(format!("{lead}|\";"));
                    }
                    in_str = false;
                    query = false;
                    k += 1;
                    continue;
                }
            }
            in_str = s;
            if !in_str {
                query = false;
            }
            out.push(line.clone());
            k += 1;
            continue;
        }
        // `Текст =` and the query on the next line: one line `Текст = "`
        let code = line.split("//").next().unwrap_or("").trim_end();
        if code.ends_with('=') && !line.contains('"') && !line.contains("//") {
            if let Some(next) = lines.get(k + 1) {
                let nt = next.trim_start();
                if nt.starts_with('"') && is_query(&nt[1..]) {
                    let mut s = false;
                    let _ = parts(next, &mut s);
                    if s {
                        out.push(format!("{} \"", code));
                        let lead = &next[..next.len() - nt.len()];
                        out.push(format!("{lead}|{}", nt[1..].trim_end()));
                        in_str = true;
                        query = true;
                        k += 2;
                        continue;
                    }
                }
            }
        }
        let mut s = false;
        let ps = parts(line, &mut s);
        if s {
            // the string left open: its text after the quote
            let open = ps.iter().rposition(|(p, _)| *p == Part::Str).unwrap();
            let rest = &ps[open].1[1..];
            if is_query(rest) {
                query = true;
                if !rest.trim().is_empty() {
                    let before: String = ps[..open].iter().map(|(_, t)| t.as_str()).collect();
                    let lead = &line[..line.len() - line.trim_start().len()];
                    out.push(format!("{before}\""));
                    out.push(format!("{lead}|{}", rest.trim_end()));
                    in_str = true;
                    k += 1;
                    continue;
                }
            }
        }
        in_str = s;
        out.push(line.clone());
        k += 1;
    }
    out
}

/// The indentation unit of formatted text: a tab or `n` spaces.
fn indent_of(rules: &Rules) -> String {
    if rules.spaces == 0 {
        "\t".into()
    } else {
        " ".repeat(rules.spaces)
    }
}

/// Tabs left inside the code of a line (not at its start, not in strings) and spaces after commas.
fn inner_spacing(lines: Vec<String>, rules: &Rules) -> Vec<String> {
    let mut in_str = false;
    // the string that goes on is a query; None: not known yet (it starts with an empty line `Текст = "`)
    let mut query: Option<bool> = Some(false);
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let was = in_str;
        let lead_len = line.len() - line.trim_start().len();
        let (lead, body) = line.split_at(lead_len);
        let mut s = was;
        let ps = parts(body, &mut s);
        let mut text = String::new();
        for (k, (p, t)) in ps.iter().enumerate() {
            match p {
                Part::Code => {
                    let mut t = t.clone();
                    if rules.spaces > 0 {
                        t = t.replace('\t', " ");
                    }
                    if rules.comma_space {
                        t = comma(&t);
                        // a comma right before a string or a comment
                        if t.ends_with(',') && k + 1 < ps.len() {
                            t.push(' ');
                        }
                    }
                    text += &t;
                }
                Part::Str => {
                    let continued = k == 0 && was;
                    if !continued {
                        let rest = t.trim_start_matches('"');
                        query = if rest.trim().is_empty() && t.len() == 1 {
                            None
                        } else {
                            Some(is_query(rest))
                        };
                    } else if query.is_none() {
                        query = Some(is_query(t));
                    }
                    // inside a query the blanks do not matter; in other strings every char stays
                    let q = query == Some(true);
                    let mut t = t.clone();
                    if q && rules.spaces > 0 {
                        t = t.replace('\t', &" ".repeat(rules.spaces));
                    }
                    if q && rules.comma_space {
                        t = comma(&t);
                    }
                    text += &t;
                }
                Part::Comment => text += t,
            }
        }
        in_str = s;
        out.push(format!("{lead}{}", text.trim_end()));
    }
    out
}

/// One space after each comma that has none, but not at the end of the line.
fn comma(t: &str) -> String {
    let chars: Vec<char> = t.chars().collect();
    let mut out = String::with_capacity(t.len() + 4);
    for (i, &c) in chars.iter().enumerate() {
        out.push(c);
        if c == ',' && chars.get(i + 1).is_some_and(|n| !n.is_whitespace()) {
            out.push(' ');
        }
    }
    out
}

/// The level of a formatted line.
fn level(line: &str, indent: &str) -> usize {
    let mut n = 0;
    let mut rest = line;
    while let Some(r) = rest.strip_prefix(indent) {
        n += 1;
        rest = r;
    }
    n
}

/// No empty lines right after the first line of a block and right before its end or `Иначе`.
fn trim_blocks(lines: Vec<String>, indent: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut in_str = false;
    let mut code_line = vec![false; lines.len()];
    for (k, l) in lines.iter().enumerate() {
        let was = in_str;
        let _ = bsl::words(l, &mut in_str);
        code_line[k] = !was && !l.trim().is_empty();
    }
    let first_word = |l: &str| -> String {
        l.trim_start()
            .chars()
            .take_while(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_lowercase()
    };
    let ends_block = |w: &str| {
        matches!(
            w,
            "конецпроцедуры"
                | "конецфункции"
                | "конецесли"
                | "конеццикла"
                | "конецпопытки"
                | "иначе"
                | "иначеесли"
                | "исключение"
                | "endprocedure"
                | "endfunction"
                | "endif"
                | "enddo"
                | "endtry"
                | "else"
                | "elsif"
                | "except"
        )
    };
    let mut k = 0;
    while k < lines.len() {
        let l = &lines[k];
        if !l.trim().is_empty() {
            out.push(l.clone());
            k += 1;
            continue;
        }
        // a run of empty lines between two lines of code
        let mut e = k;
        while e < lines.len() && lines[e].trim().is_empty() {
            e += 1;
        }
        let prev = out.iter().rev().find(|x| !x.trim().is_empty());
        let next = lines.get(e);
        let drop = match (prev, next) {
            (Some(p), Some(n)) if code_line[e] => {
                let p_t = p.trim_start();
                let deeper = level(n, indent) > level(p, indent)
                    && !p_t.starts_with('#')
                    && !p_t.starts_with("//")
                    && !p_t.starts_with('|');
                deeper || ends_block(&first_word(n))
            }
            _ => false,
        };
        if !drop {
            out.extend(lines[k..e].iter().cloned());
        }
        k = e;
    }
    out
}

/// The text formatted by the rules.
pub fn format<S: AsRef<str>>(lines: &[S], rules: &Rules) -> Vec<String> {
    let mut v: Vec<String> = lines.iter().map(|l| l.as_ref().to_string()).collect();
    if rules.queries {
        v = lay_out_queries(&v);
    }
    let indent = indent_of(rules);
    v = bsl::reindent_with(&v, &indent, rules.queries);
    v = inner_spacing(v, rules);
    if rules.trim_blocks {
        v = trim_blocks(v, &indent);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str, rules: &Rules) -> String {
        let lines: Vec<&str> = src.lines().collect();
        format(&lines, rules).join("\n")
    }

    #[test]
    fn lays_out_queries() {
        let r = Rules::default();
        let src = "Процедура А()\nЗапрос.Текст = \"ВЫБРАТЬ\n|\tТ.Поле\n|ИЗ Т\";\nКонецПроцедуры";
        assert_eq!(
            run(src, &r),
            "Процедура А()\n\tЗапрос.Текст = \"\n\t\t|ВЫБРАТЬ\n\t\t|\tТ.Поле\n\t\t|ИЗ Т\n\t\t|\";\nКонецПроцедуры"
        );
        // a query under `Текст =`
        let src = "Процедура А()\nТекст =\n\"ВЫБРАТЬ\n|1\";\nКонецПроцедуры";
        assert_eq!(
            run(src, &r),
            "Процедура А()\n\tТекст = \"\n\t\t|ВЫБРАТЬ\n\t\t|1\n\t\t|\";\nКонецПроцедуры"
        );
        // a string that is not a query keeps its lines and chars
        let src = "Процедура А()\nТ = \"Строка 1\n|  строка,2\";\nКонецПроцедуры";
        assert_eq!(
            run(src, &r),
            "Процедура А()\n\tТ = \"Строка 1\n\t|  строка,2\";\nКонецПроцедуры"
        );
    }

    #[test]
    fn spaces_commas_and_blocks() {
        let r = Rules {
            spaces: 2,
            ..Rules::default()
        };
        let src = "Процедура А(Б,В)\n\n\tЕсли Б Тогда\n\n\t\tФ(1,2,\"а,б\");\t// а,б\n\n\tИначе\n\t\tВ = 1;\n\n\tКонецЕсли;\n\n\tГ = 2;\n\nКонецПроцедуры";
        assert_eq!(
            run(src, &r),
            "Процедура А(Б, В)\n  Если Б Тогда\n    Ф(1, 2, \"а,б\"); // а,б\n  Иначе\n    В = 1;\n  КонецЕсли;\n\n  Г = 2;\nКонецПроцедуры"
        );
    }

    #[test]
    fn formatting_twice_changes_nothing() {
        let r = Rules {
            spaces: 2,
            ..Rules::default()
        };
        let src = "Процедура А()\nЗапрос.Текст = \"ВЫБРАТЬ\n|\tТ.Поле,Т.Б\n|ИЗ Т\";\nЕсли Б\n\tИ В Тогда\nФ(1,\n\t2);\nКонецЕсли;\nКонецПроцедуры";
        let once: Vec<String> = format(&src.lines().collect::<Vec<_>>(), &r);
        assert_eq!(format(&once, &r), once);
    }
}
