//! The columns of a query text (`ВЫБРАТЬ Т.Ссылка КАК Ссылка, Т.Код ИЗ ...`): the names `Выборка.Поле` may use.
//! Only a text written in the module as one string; `*`, a column without a name, or anything unread → `None`.

/// The text of a string literal of the module: quotes removed, `""` → `"`, the `|` of continued lines removed.
pub fn literal_text(src: &str) -> String {
    let s = src.trim();
    let s = s.strip_prefix('"').unwrap_or(s);
    let s = s.strip_suffix('"').unwrap_or(s);
    s.replace("\"\"", "\"")
        .split('\n')
        .map(|l| {
            let t = l.trim_start();
            t.strip_prefix('|').unwrap_or(l)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Splits at a top-level separator (outside brackets and strings).
fn split_top(text: &str, sep: char) -> Vec<String> {
    let (mut out, mut cur, mut depth, mut quoted) = (Vec::new(), String::new(), 0i32, false);
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            _ => {}
        }
        if c == sep && depth == 0 && !quoted {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    out.push(cur);
    out
}

/// The words of a text at top level with their byte positions (uppercased), outside brackets and strings.
fn top_words(text: &str) -> Vec<(usize, String)> {
    let (mut out, mut depth, mut quoted) = (Vec::new(), 0i32, false);
    let mut start: Option<usize> = None;
    for (i, c) in text.char_indices().chain(std::iter::once((text.len(), ' '))) {
        if is_word(c) && !quoted && depth == 0 {
            start.get_or_insert(i);
            continue;
        }
        if let Some(s) = start.take() {
            out.push((s, text[s..i].to_uppercase()));
        }
        match c {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            _ => {}
        }
    }
    out
}

/// The column names of the last query of a text (the one `Выполнить` returns).
pub fn columns(text: &str) -> Option<Vec<String>> {
    // comments of the query language
    let clean: String = text.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n");
    let last = split_top(&clean, ';').into_iter().rev().find(|q| !q.trim().is_empty())?;
    let words = top_words(&last);
    let (sel_at, sel) = words.first()?;
    if !matches!(sel.as_str(), "ВЫБРАТЬ" | "SELECT") {
        return None;
    }
    // ОБЪЕДИНИТЬ: the names come from the first query
    let mut i = 1;
    while let Some((_, w)) = words.get(i) {
        match w.as_str() {
            "РАЗРЕШЕННЫЕ" | "РАЗЛИЧНЫЕ" | "ALLOWED" | "DISTINCT" => i += 1,
            "ПЕРВЫЕ" | "TOP" => i += 2,
            _ => break,
        }
    }
    let from = words.get(i).map(|w| w.0).unwrap_or(sel_at + sel.len());
    let end = words[i..]
        .iter()
        .find(|(_, w)| matches!(w.as_str(), "ИЗ" | "FROM" | "ПОМЕСТИТЬ" | "INTO" | "ГДЕ" | "WHERE" | "ОБЪЕДИНИТЬ" | "UNION" | "СГРУППИРОВАТЬ" | "GROUP" | "УПОРЯДОЧИТЬ" | "ORDER" | "ИТОГИ" | "TOTALS" | "ДЛЯ" | "FOR" | "ИМЕЮЩИЕ" | "HAVING" | "ИНДЕКСИРОВАТЬ" | "INDEX"))
        .map(|w| w.0)
        .unwrap_or(last.len());
    if words[i..].iter().any(|(_, w)| w == "ПОМЕСТИТЬ" || w == "INTO") {
        return None;
    }
    let list = last.get(from..end)?;
    let mut out = Vec::new();
    for item in split_top(list, ',') {
        let it = item.trim();
        if it.is_empty() || it.ends_with('*') {
            return None;
        }
        let ws = top_words(it);
        let name = match ws.iter().rposition(|(_, w)| w == "КАК" || w == "AS") {
            Some(k) => ws.get(k + 1).map(|(p, w)| it[*p..*p + w.len()].to_string())?,
            None => {
                // `Т.Поле` / `Поле`: the last part of a path
                if !it.chars().all(|c| is_word(c) || c == '.') {
                    return None;
                }
                it.rsplit('.').next()?.to_string()
            }
        };
        out.push(name);
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_columns() {
        let t = literal_text("\"ВЫБРАТЬ РАЗЛИЧНЫЕ ПЕРВЫЕ 10\n\t|\tТ.Ссылка КАК Ссылка,\n\t|\tТ.Код,\n\t|\tЕСТЬNULL(Т.Сумма, 0) КАК Сумма // итого\n\t|ИЗ\n\t|\tСправочник.Валюты КАК Т\"");
        assert_eq!(columns(&t).unwrap(), ["Ссылка", "Код", "Сумма"]);
        let batch = "ВЫБРАТЬ А ПОМЕСТИТЬ ВТ ИЗ Т;\nВЫБРАТЬ ВТ.А КАК Б, \"х\" КАК В ИЗ ВТ";
        assert_eq!(columns(batch).unwrap(), ["Б", "В"]);
        assert!(columns("ВЫБРАТЬ * ИЗ Т").is_none());
        assert!(columns("ВЫБРАТЬ Т.А + 1 ИЗ Т").is_none());
        assert!(columns("ВЫБРАТЬ А ПОМЕСТИТЬ ВТ ИЗ Т").is_none());
    }
}
