//! The columns of a query text (`ВЫБРАТЬ Т.Ссылка КАК Ссылка, Т.Код ИЗ ...`): the names `Выборка.Поле` may use.
//! Only a text written in the module as one string; `*`, a column without a name, or anything unread → `None`.
//! The types of the columns: from the tables of `ИЗ` and the configuration where they can be read.
use super::TySet;
use std::collections::BTreeMap;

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

/// One `ВЫБРАТЬ` of a query (a part of `ОБЪЕДИНИТЬ`): (column name, its expression), the text after `ИЗ` up
/// to the next part (`ГДЕ`, `СГРУППИРОВАТЬ`...).
struct Select {
    items: Vec<(String, String)>,
    from: String,
    /// `СГРУППИРОВАТЬ ПО`: an aggregate has a value in every row (without it, over no rows it is NULL).
    grouped: bool,
}

/// A query of a batch: its parts joined with `ОБЪЕДИНИТЬ` (the names of the columns come from the first)
/// and the temporary table it creates (`ПОМЕСТИТЬ ВТ`). A part that is not read is `None`.
struct Query {
    parts: Vec<Option<Select>>,
    into: Option<String>,
    /// `ИТОГИ ... ПО`: the rows of the totals hold the aggregates (`КОЛИЧЕСТВО(Партнер)` in the column
    /// `Партнер`), the types of the columns are not those of the details.
    totals: bool,
}

fn is_part(w: &str) -> bool {
    matches!(w, "ИЗ" | "FROM" | "ПОМЕСТИТЬ" | "INTO" | "ГДЕ" | "WHERE" | "ОБЪЕДИНИТЬ" | "UNION" | "СГРУППИРОВАТЬ" | "GROUP" | "УПОРЯДОЧИТЬ" | "ORDER" | "ИТОГИ" | "TOTALS" | "ДЛЯ" | "FOR" | "ИМЕЮЩИЕ" | "HAVING" | "ИНДЕКСИРОВАТЬ" | "INDEX")
}

/// The queries of a text (separated by `;`), comments of the query language removed.
fn batch(text: &str) -> Vec<String> {
    let clean: String = text.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n");
    split_top(&clean, ';').into_iter().filter(|q| !q.trim().is_empty()).collect()
}

/// The temporary table a query creates (`ПОМЕСТИТЬ ВТ`), whether its select list is read or not.
fn into_name(q: &str) -> Option<String> {
    let words = top_words(q);
    let k = words.iter().position(|(_, w)| w == "ПОМЕСТИТЬ" || w == "INTO")?;
    words.get(k + 1).map(|(p, w)| q[*p..*p + w.len()].to_string())
}

fn parse_query(q: &str) -> Option<Query> {
    let words = top_words(q);
    if !matches!(words.first()?.1.as_str(), "ВЫБРАТЬ" | "SELECT") {
        return None;
    }
    // the parts: from `ВЫБРАТЬ` to `ОБЪЕДИНИТЬ [ВСЕ]`
    let mut parts = Vec::new();
    let mut start = 0;
    let mut k = 0;
    while k < words.len() {
        if matches!(words[k].1.as_str(), "ОБЪЕДИНИТЬ" | "UNION") {
            parts.push(&q[start..words[k].0]);
            let next = if matches!(words.get(k + 1).map(|w| w.1.as_str()), Some("ВСЕ" | "ALL")) { k + 2 } else { k + 1 };
            start = words.get(next).map(|w| w.0).unwrap_or(q.len());
            k = next;
            continue;
        }
        k += 1;
    }
    parts.push(&q[start..]);
    let into = into_name(parts[0]);
    let totals = words.iter().any(|(_, w)| w == "ИТОГИ" || w == "TOTALS");
    Some(Query { parts: parts.into_iter().enumerate().map(|(k, p)| parse_select(p, k == 0)).collect(), into, totals })
}

/// One `ВЫБРАТЬ ... ИЗ ...`: its select list and sources. `named`: the first part of a union (the others
/// need no names for their columns).
fn parse_select(part: &str, named: bool) -> Option<Select> {
    let words = top_words(part);
    let (sel_at, sel) = words.first()?;
    if !matches!(sel.as_str(), "ВЫБРАТЬ" | "SELECT") {
        return None;
    }
    let mut i = 1;
    while let Some((_, w)) = words.get(i) {
        match w.as_str() {
            "РАЗРЕШЕННЫЕ" | "РАЗЛИЧНЫЕ" | "ALLOWED" | "DISTINCT" => i += 1,
            "ПЕРВЫЕ" | "TOP" => i += 2,
            _ => break,
        }
    }
    // the list starts after the last word before it (it may start with a string: `ВЫБРАТЬ "х" КАК А`)
    let from = words.get(i.min(words.len()) - 1).map(|w| w.0 + w.1.len()).unwrap_or(sel_at + sel.len());
    let end_at = words[i.min(words.len())..].iter().position(|(_, w)| is_part(w)).map(|k| k + i);
    let end = end_at.map(|k| words[k].0).unwrap_or(part.len());
    let list = part.get(from..end)?;
    let mut items = Vec::new();
    for item in split_top(list, ',') {
        let it = item.trim();
        if it.is_empty() || it.ends_with('*') {
            return None;
        }
        let ws = top_words(it);
        let (name, expr) = match ws.iter().rposition(|(_, w)| w == "КАК" || w == "AS") {
            Some(k) => (ws.get(k + 1).map(|(p, w)| it[*p..*p + w.len()].to_string())?, it[..ws[k].0].trim().to_string()),
            None if !named => (String::new(), it.to_string()),
            None => {
                // `Т.Поле` / `Поле`: the last part of a path
                if !it.chars().all(|c| is_word(c) || c == '.') {
                    return None;
                }
                (it.rsplit('.').next()?.to_string(), it.to_string())
            }
        };
        items.push((name, expr));
    }
    if items.is_empty() {
        return None;
    }
    // the sources: from `ИЗ` (after `ПОМЕСТИТЬ ВТ` too) to the next part
    let mut from_text = String::new();
    if let Some(k) = end_at.and_then(|e| words[e..].iter().position(|(_, w)| w == "ИЗ" || w == "FROM").map(|k| k + e)) {
        let start = words[k].0 + words[k].1.len();
        let stop = words[k + 1..].iter().find(|(_, w)| is_part(w)).map(|w| w.0).unwrap_or(part.len());
        from_text = part.get(start..stop).unwrap_or("").to_string();
    }
    let grouped = words.iter().any(|(_, w)| w == "СГРУППИРОВАТЬ" || w == "GROUP");
    Some(Select { items, from: from_text, grouped })
}

/// The column names of the last query of a text (the one `Выполнить` returns): those of its first part.
pub fn columns(text: &str) -> Option<Vec<String>> {
    let q = parse_query(batch(text).last()?)?;
    if q.into.is_some() {
        return None;
    }
    Some(q.parts.into_iter().next()??.items.into_iter().map(|x| x.0).collect())
}

/// A table a query reads: `Справочник.Валюты КАК В`, `Документ.Заказ.Товары КАК Т`.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub alias: String,
    /// A temporary table of the batch (`ИЗ ВТ`): its name; empty for any other table.
    pub temp: String,
    /// The folder of the kind of objects (`Catalogs`); empty — a table the check does not read (a temporary
    /// table, a nested query, a virtual table of a register).
    pub dir: &'static str,
    pub object: String,
    /// A tabular section of the object.
    pub table: Option<String>,
    /// Joined with `ЛЕВОЕ` (or the query has `ПРАВОЕ` / `ПОЛНОЕ`): its fields may be NULL.
    pub nullable: bool,
}

/// The folder of a table kind of the query language (`Справочник`, `Catalog` → `Catalogs`).
pub fn table_kind(word: &str) -> Option<&'static str> {
    Some(match word.to_lowercase().as_str() {
        "справочник" | "catalog" => "Catalogs",
        "документ" | "document" => "Documents",
        "перечисление" | "enum" => "Enums",
        "планвидовхарактеристик" | "chartofcharacteristictypes" => "ChartsOfCharacteristicTypes",
        "плансчетов" | "chartofaccounts" => "ChartsOfAccounts",
        "планвидоврасчета" | "chartofcalculationtypes" => "ChartsOfCalculationTypes",
        "планобмена" | "exchangeplan" => "ExchangePlans",
        "бизнеспроцесс" | "businessprocess" => "BusinessProcesses",
        "задача" | "task" => "Tasks",
        "регистрсведений" | "informationregister" => "InformationRegisters",
        "регистрнакопления" | "accumulationregister" => "AccumulationRegisters",
        "регистрбухгалтерии" | "accountingregister" => "AccountingRegisters",
        _ => return None,
    })
}

#[derive(Debug)]
enum Tok {
    Path(String),
    Paren,
    Comma,
}

/// The tokens of a text at top level: paths (`Справочник.Валюты`, `КАК`), bracketed groups, commas.
fn tokens(text: &str) -> Vec<Tok> {
    let (mut out, mut cur, mut depth, mut quoted) = (Vec::new(), String::new(), 0i32, false);
    for c in text.chars() {
        if quoted {
            quoted = c != '"';
            continue;
        }
        if depth == 0 && (is_word(c) || (c == '.' && !cur.is_empty())) {
            cur.push(c);
            continue;
        }
        if !cur.is_empty() {
            out.push(Tok::Path(std::mem::take(&mut cur)));
        }
        match c {
            '"' => quoted = true,
            '(' => {
                if depth == 0 {
                    out.push(Tok::Paren);
                }
                depth += 1;
            }
            ')' => depth -= 1,
            ',' if depth == 0 => out.push(Tok::Comma),
            _ => {}
        }
    }
    if !cur.is_empty() {
        out.push(Tok::Path(cur));
    }
    out
}

const JOIN_WORDS: &[&str] = &["ЛЕВОЕ", "ПРАВОЕ", "ПОЛНОЕ", "ВНУТРЕННЕЕ", "ВНЕШНЕЕ", "СОЕДИНЕНИЕ", "LEFT", "RIGHT", "FULL", "INNER", "OUTER", "JOIN"];

/// The tables of the `ИЗ` part of a query.
pub fn sources(from: &str) -> Vec<Source> {
    let toks = tokens(from);
    let up: Vec<String> = toks.iter().map(|t| if let Tok::Path(p) = t { p.to_uppercase() } else { String::new() }).collect();
    let outer = up.iter().any(|w| matches!(w.as_str(), "ПРАВОЕ" | "ПОЛНОЕ" | "RIGHT" | "FULL"));
    let keyword = |w: &str| JOIN_WORDS.contains(&w) || matches!(w, "КАК" | "AS" | "ПО" | "ON");
    let (mut out, mut left, mut in_cond) = (Vec::new(), false, false);
    let mut i = 0;
    while i < toks.len() {
        let w = up[i].as_str();
        match &toks[i] {
            Tok::Comma => {
                in_cond = false;
                left = false;
            }
            Tok::Path(_) if JOIN_WORDS.contains(&w) => {
                in_cond = false;
                if matches!(w, "ЛЕВОЕ" | "LEFT") {
                    left = true;
                } else if !matches!(w, "ВНЕШНЕЕ" | "OUTER" | "СОЕДИНЕНИЕ" | "JOIN") {
                    left = false;
                }
            }
            Tok::Path(_) if matches!(w, "ПО" | "ON") => in_cond = true,
            _ if in_cond => {}
            Tok::Path(_) | Tok::Paren => {
                let path = if let Tok::Path(p) = &toks[i] { p.clone() } else { String::new() };
                // a virtual table (`РегистрНакопления.Х.Остатки(...)`) or a nested query: not read
                let mut j = i + 1;
                let virt = matches!(toks.get(j), Some(Tok::Paren));
                if virt {
                    j += 1;
                }
                let alias = match up.get(j).map(String::as_str) {
                    Some("КАК") | Some("AS") => {
                        j += 1;
                        if let Some(Tok::Path(a)) = toks.get(j) { a.clone() } else { String::new() }
                    }
                    Some(x) if !x.is_empty() && !keyword(x) => {
                        if let Some(Tok::Path(a)) = toks.get(j) { a.clone() } else { String::new() }
                    }
                    _ => {
                        j -= 1;
                        path.rsplit('.').next().unwrap_or("").to_string()
                    }
                };
                let segs: Vec<&str> = path.split('.').collect();
                let dir = if virt || path.is_empty() || segs.len() < 2 { None } else { table_kind(segs[0]) };
                out.push(Source {
                    temp: if !virt && segs.len() == 1 && !path.is_empty() { path.clone() } else { String::new() },
                    alias,
                    dir: dir.unwrap_or(""),
                    object: if dir.is_some() { segs[1].to_string() } else { String::new() },
                    table: if dir.is_some() { segs.get(2).map(|s| s.to_string()) } else { None },
                    nullable: left || outer,
                });
                i = j;
            }
        }
        i += 1;
    }
    out
}

/// The type of a field of a table: (folder of the kind, object, tabular section, path of fields).
pub type Resolve<'a> = dyn Fn(&str, &str, Option<&str>, &[&str]) -> TySet + 'a;

/// The columns of the temporary tables of a batch by their names (lowercase), as far as they are read.
type Temps = std::collections::HashMap<String, BTreeMap<String, TySet>>;

/// The columns of the last query of a text with the types of their expressions: fields of the tables read
/// through `resolve`, columns of the temporary tables made earlier in the batch (`ПОМЕСТИТЬ ВТ`), literals,
/// aggregates, `ЕСТЬNULL`, `ПРЕДСТАВЛЕНИЕ`, `ВЫРАЗИТЬ`... `ОБЪЕДИНИТЬ`: the types of all its parts joined. Any
/// other expression — the type is not known.
pub fn typed_columns(text: &str, resolve: &Resolve) -> Option<Vec<(String, TySet)>> {
    let queries = batch(text);
    let mut temps = Temps::new();
    let (last, before) = queries.split_last()?;
    for q in before {
        let words = top_words(q);
        // `УНИЧТОЖИТЬ ВТ`: the table is gone
        if matches!(words.first().map(|w| w.1.as_str()), Some("УНИЧТОЖИТЬ" | "DROP")) {
            if let Some((p, w)) = words.get(1) {
                temps.remove(&q[*p..*p + w.len()].to_lowercase());
            }
            continue;
        }
        let Some(name) = into_name(q) else { continue };
        temps.remove(&name.to_lowercase());
        if let Some(cols) = parse_query(q).and_then(|x| query_types(&x, &temps, resolve)) {
            temps.insert(name.to_lowercase(), cols.into_iter().collect());
        }
    }
    let q = parse_query(last)?;
    if q.into.is_some() {
        return None;
    }
    query_types(&q, &temps, resolve)
}

/// The columns of a query: the names of its first part, the types of all the parts joined (a part not read
/// or with another number of columns: not known).
fn query_types(q: &Query, temps: &Temps, resolve: &Resolve) -> Option<Vec<(String, TySet)>> {
    let first = q.parts.first()?.as_ref()?;
    if q.totals {
        return Some(first.items.iter().map(|x| (x.0.clone(), TySet::any())).collect());
    }
    let types = |sel: &Select| -> Vec<TySet> {
        let srcs = sources(&sel.from);
        sel.items.iter().map(|(_, e)| expr_type(e, &srcs, temps, resolve, sel.grouped)).collect()
    };
    let mut out = types(first);
    for part in &q.parts[1..] {
        match part.as_ref().filter(|p| p.items.len() == out.len()) {
            Some(p) => {
                for (t, o) in types(p).into_iter().zip(out.iter_mut()) {
                    *o = if o.unknown() || t.unknown() { TySet::any() } else { o.union(&t) };
                }
            }
            None => out = vec![TySet::any(); out.len()],
        }
    }
    Some(first.items.iter().map(|x| x.0.clone()).zip(out).collect())
}

fn with_null(t: TySet) -> TySet {
    if t.unknown() { t } else { t.union(&TySet::of("Null")) }
}

/// The type of an expression of the select list.
fn expr_type(e: &str, srcs: &[Source], temps: &Temps, resolve: &Resolve, grouped: bool) -> TySet {
    let e = e.trim();
    let up = e.to_uppercase();
    if e.is_empty() {
        return TySet::any();
    }
    // a bracketed expression
    if e.starts_with('(') && e.ends_with(')') && split_top(&e[1..e.len() - 1], ',').len() == 1 && top_words(e).is_empty() && !e[1..].contains('(') {
        return expr_type(&e[1..e.len() - 1], srcs, temps, resolve, grouped);
    }
    if e.chars().all(|c| c.is_ascii_digit() || c == '.') && e.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return TySet::of("Число");
    }
    if e.len() >= 2 && e.starts_with('"') && e.ends_with('"') && !e[1..e.len() - 1].replace("\"\"", "").contains('"') {
        return TySet::of("Строка");
    }
    match up.as_str() {
        "ИСТИНА" | "ЛОЖЬ" | "TRUE" | "FALSE" => return TySet::of("Булево"),
        "NULL" => return TySet::of("Null"),
        "НЕОПРЕДЕЛЕНО" | "UNDEFINED" => return TySet::of("Неопределено"),
        _ => {}
    }
    // one call: `ФУНКЦИЯ(...)`
    if let Some(open) = e.find('(') {
        let name = e[..open].trim();
        if e.ends_with(')') && name.chars().all(is_word) && !name.is_empty() && top_words(&e[open..]).is_empty() {
            let inner = &e[open + 1..e.len() - 1];
            let args = split_top(inner, ',');
            let arg = |k: usize| args.get(k).map(|a| expr_type(a, srcs, temps, resolve, grouped)).unwrap_or_else(TySet::any);
            let agg = |t: TySet| if grouped { t } else { with_null(t) };
            return match name.to_uppercase().as_str() {
                "КОЛИЧЕСТВО" | "COUNT" | "РАЗНОСТЬДАТ" | "DATEDIFF" => TySet::of("Число"),
                "СУММА" | "SUM" | "СРЕДНЕЕ" | "AVG" => agg(TySet::of("Число")),
                "МАКСИМУМ" | "MAX" | "МИНИМУМ" | "MIN" => agg(arg(0)),
                "ЕСТЬNULL" | "ISNULL" => {
                    let (a, b) = (arg(0), arg(1));
                    if a.unknown() || b.unknown() {
                        TySet::any()
                    } else {
                        let d = TySet { tys: a.tys.into_iter().filter(|t| t.key() != "null").collect(), any: false };
                        d.union(&b)
                    }
                }
                "ПРЕДСТАВЛЕНИЕ" | "PRESENTATION" | "ПРЕДСТАВЛЕНИЕССЫЛКИ" | "REFPRESENTATION" => TySet::of("Строка"),
                "ГОД" | "YEAR" | "КВАРТАЛ" | "QUARTER" | "МЕСЯЦ" | "MONTH" | "ДЕНЬГОДА" | "DAYOFYEAR" | "ДЕНЬ" | "DAY" | "НЕДЕЛЯ" | "WEEK" | "ДЕНЬНЕДЕЛИ" | "WEEKDAY" | "ЧАС" | "HOUR" | "МИНУТА" | "MINUTE" | "СЕКУНДА" | "SECOND" => with_null(TySet::of("Число")),
                "НАЧАЛОПЕРИОДА" | "BEGINOFPERIOD" | "КОНЕЦПЕРИОДА" | "ENDOFPERIOD" | "ДОБАВИТЬКДАТЕ" | "DATEADD" => with_null(TySet::of("Дата")),
                "ДАТАВРЕМЯ" | "DATETIME" => TySet::of("Дата"),
                "ЗНАЧЕНИЕ" | "VALUE" => {
                    let segs: Vec<&str> = inner.trim().split('.').collect();
                    match (segs.len() >= 2).then(|| table_kind(segs[0])).flatten() {
                        Some(dir) => resolve(dir, segs[1], None, &["Ссылка"]),
                        None => TySet::any(),
                    }
                }
                "ВЫРАЗИТЬ" | "CAST" => {
                    let ws = top_words(inner);
                    let Some(k) = ws.iter().rposition(|(_, w)| w == "КАК" || w == "AS") else { return TySet::any() };
                    let ty = inner[ws[k].0 + ws[k].1.len()..].trim();
                    let head = ty.split(['(', '.']).next().unwrap_or("").trim().to_uppercase();
                    match head.as_str() {
                        "СТРОКА" | "STRING" => TySet::of("Строка"),
                        "ЧИСЛО" | "NUMBER" => TySet::of("Число"),
                        "ДАТА" | "DATE" => TySet::of("Дата"),
                        "БУЛЕВО" | "BOOLEAN" => TySet::of("Булево"),
                        _ => {
                            let segs: Vec<&str> = ty.split('.').collect();
                            match (segs.len() == 2).then(|| table_kind(segs[0])).flatten() {
                                Some(dir) => with_null(resolve(dir, segs[1], None, &["Ссылка"])),
                                None => TySet::any(),
                            }
                        }
                    }
                }
                _ => TySet::any(),
            };
        }
        return TySet::any();
    }
    // a field: `Т.Поле`, `Т.Поле.Реквизит`, `Поле` of the only table
    if !e.chars().all(|c| is_word(c) || c == '.') || e.starts_with('.') {
        return TySet::any();
    }
    let segs: Vec<&str> = e.split('.').collect();
    let (src, rest) = match srcs.iter().find(|s| s.alias.to_lowercase() == segs[0].to_lowercase()) {
        Some(s) => (s, &segs[1..]),
        None if srcs.len() == 1 => (&srcs[0], &segs[..]),
        None => return TySet::any(),
    };
    // a column of a temporary table of the batch (through a reference: not read)
    if !src.temp.is_empty() {
        let t = match (temps.get(&src.temp.to_lowercase()), rest) {
            (Some(cols), [col]) => cols.iter().find(|(k, _)| k.to_lowercase() == col.to_lowercase()).map(|(_, t)| t.clone()).unwrap_or_else(TySet::any),
            _ => TySet::any(),
        };
        return if src.nullable { with_null(t) } else { t };
    }
    if rest.is_empty() || src.dir.is_empty() {
        return TySet::any();
    }
    let t = resolve(src.dir, &src.object, src.table.as_deref(), rest);
    if src.nullable { with_null(t) } else { t }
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
        assert_eq!(columns("ВЫБРАТЬ ПЕРВЫЕ 1 \"х\" КАК А, Т.Б ИЗ Т").unwrap(), ["А", "Б"]);
        assert!(columns("ВЫБРАТЬ Т.А + 1 ИЗ Т").is_none());
        assert!(columns("ВЫБРАТЬ А ПОМЕСТИТЬ ВТ ИЗ Т").is_none());
    }

    #[test]
    fn reads_the_tables() {
        let s = sources(" Справочник.Валюты КАК В ЛЕВОЕ СОЕДИНЕНИЕ Документ.Заказ.Товары КАК Т ПО Т.Валюта = В.Ссылка, РегистрНакопления.Остатки.Остатки(&Дата, Склад = &С) КАК О, (ВЫБРАТЬ 1 КАК А) КАК П, ВТ");
        let short: Vec<(&str, &str, &str, Option<&str>, bool)> = s.iter().map(|x| (x.alias.as_str(), x.dir, x.object.as_str(), x.table.as_deref(), x.nullable)).collect();
        assert_eq!(short, [("В", "Catalogs", "Валюты", None, false), ("Т", "Documents", "Заказ", Some("Товары"), true), ("О", "", "", None, false), ("П", "", "", None, false), ("ВТ", "", "", None, false)]);
        let s = sources("Catalog.Currencies AS C FULL JOIN Catalog.Banks AS B ON TRUE");
        assert!(s.iter().all(|x| x.nullable) && s[1].alias == "B" && s[1].dir == "Catalogs", "{s:?}");
    }

    #[test]
    fn types_the_columns() {
        // the configuration as a function: Валюты has Курс - Число, Родитель is its reference
        let resolve = |dir: &str, obj: &str, table: Option<&str>, path: &[&str]| -> TySet {
            match (dir, obj, table, path) {
                ("Catalogs", "Валюты", None, ["Курс"]) => TySet::of("Число"),
                ("Catalogs", "Валюты", None, ["Ссылка"]) => TySet::of("СправочникСсылка.Валюты"),
                _ => TySet::any(),
            }
        };
        let text = "ВЫБРАТЬ В.Курс, В.Ссылка КАК Валюта, Курс КАК К2, 1 КАК Ч, \"с\" КАК С, ИСТИНА КАК Б, КОЛИЧЕСТВО(*) КАК Н, СУММА(В.Курс) КАК Сумма, ЕСТЬNULL(МАКСИМУМ(В.Курс), 0) КАК М, ПРЕДСТАВЛЕНИЕ(В.Ссылка) КАК П, ВЫРАЗИТЬ(В.Код КАК СТРОКА(10)) КАК Код, ЗНАЧЕНИЕ(Справочник.Валюты.Рубль) КАК Р, В.Курс * 2 КАК Х, В.Нет КАК Нет ИЗ Справочник.Валюты КАК В";
        let t: Vec<(String, String)> = typed_columns(text, &resolve).unwrap().into_iter().map(|(n, t)| (n, t.text())).collect();
        let want = [("Курс", "Число"), ("Валюта", "СправочникСсылка.Валюты"), ("К2", "Число"), ("Ч", "Число"), ("С", "Строка"), ("Б", "Булево"), ("Н", "Число"), ("Сумма", "Число, Null"), ("М", "Число"), ("П", "Строка"), ("Код", "Строка"), ("Р", "СправочникСсылка.Валюты"), ("Х", "Произвольный"), ("Нет", "Произвольный")];
        assert_eq!(t, want.map(|(a, b)| (a.to_string(), b.to_string())));
        // joined on the left: the field may be NULL; two tables: a field without the alias is not known
        let t = typed_columns("ВЫБРАТЬ Д.Курс КАК А, Курс КАК Б ИЗ Справочник.Банки КАК Б ЛЕВОЕ СОЕДИНЕНИЕ Справочник.Валюты КАК Д ПО ИСТИНА", &|d, o, t, p| resolve(d, if o == "Валюты" { o } else { "" }, t, p)).unwrap();
        assert_eq!((t[0].1.text(), t[1].1.text()), ("Число, Null".to_string(), "Произвольный".to_string()));
        // grouped: an aggregate is not NULL
        let t = typed_columns("ВЫБРАТЬ В.Ссылка, СУММА(В.Курс) КАК С ИЗ Справочник.Валюты КАК В СГРУППИРОВАТЬ ПО В.Ссылка", &resolve).unwrap();
        assert_eq!(t[1].1.text(), "Число");
        // ОБЪЕДИНИТЬ: the types of all the parts; a part not read or of another width — not known
        let t = typed_columns("ВЫБРАТЬ В.Курс, В.Курс КАК Б ИЗ Справочник.Валюты КАК В ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ \"\", Т.Х ИЗ Справочник.Валюты КАК Т УПОРЯДОЧИТЬ ПО Курс", &resolve).unwrap();
        assert_eq!((t[0].0.as_str(), t[0].1.text(), t[1].1.unknown()), ("Курс", "Число, Строка".to_string(), true));
        let t = typed_columns("ВЫБРАТЬ В.Курс ИЗ Справочник.Валюты КАК В ОБЪЕДИНИТЬ ВЫБРАТЬ 1, 2", &resolve).unwrap();
        assert!(t[0].1.unknown());
        let t = typed_columns("SELECT V.Курс AS К FROM Catalog.Валюты AS V UNION ALL SELECT 1", &resolve).unwrap();
        assert_eq!(t[0].1.text(), "Число");
    }

    #[test]
    fn temporary_tables_of_the_batch() {
        let resolve = |dir: &str, obj: &str, _: Option<&str>, path: &[&str]| -> TySet {
            match (dir, obj, path) {
                ("Catalogs", "Валюты", ["Курс"]) => TySet::of("Число"),
                ("Catalogs", "Валюты", ["Ссылка"]) => TySet::of("СправочникСсылка.Валюты"),
                _ => TySet::any(),
            }
        };
        let text = "ВЫБРАТЬ В.Курс КАК Курс, В.Ссылка ПОМЕСТИТЬ ВТ ИЗ Справочник.Валюты КАК В ИНДЕКСИРОВАТЬ ПО Курс;\n\
            ВЫБРАТЬ * ПОМЕСТИТЬ ВТ2 ИЗ ВТ;\n\
            ВЫБРАТЬ ВТ.Курс, Ссылка КАК С, ВТ.Нет КАК Н, ВТ2.Курс КАК К2, ВТ.Ссылка.Код КАК Код ИЗ ВТ КАК ВТ ЛЕВОЕ СОЕДИНЕНИЕ ВТ2 КАК ВТ2 ПО ИСТИНА";
        let t: Vec<(String, String)> = typed_columns(text, &resolve).unwrap().into_iter().map(|(n, t)| (n, t.text())).collect();
        // two tables: a field without the alias is not known; a column the table does not have, a table of
        // `ВЫБРАТЬ *`, a field through a reference of a temporary table — not known
        let want = [("Курс", "Число"), ("С", "Произвольный"), ("Н", "Произвольный"), ("К2", "Произвольный"), ("Код", "Произвольный")];
        assert_eq!(t, want.map(|(a, b)| (a.to_string(), b.to_string())));
        let t = typed_columns("ВЫБРАТЬ В.Курс КАК Курс, В.Ссылка ПОМЕСТИТЬ ВТ ИЗ Справочник.Валюты КАК В;ВЫБРАТЬ ВТ.Курс, Ссылка ИЗ ВТ КАК ВТ", &resolve).unwrap();
        assert_eq!((t[0].1.text(), t[1].1.text()), ("Число".to_string(), "СправочникСсылка.Валюты".to_string()));
        // joined on the left: NULL too
        let t = typed_columns("ВЫБРАТЬ В.Курс КАК Курс ПОМЕСТИТЬ ВТ ИЗ Справочник.Валюты КАК В;ВЫБРАТЬ Т.Курс ИЗ Справочник.Валюты КАК В ЛЕВОЕ СОЕДИНЕНИЕ ВТ КАК Т ПО ИСТИНА", &resolve).unwrap();
        assert_eq!(t[0].1.text(), "Число, Null");
        // made again without known columns, dropped, or from another query (a manager of temporary tables): not known
        for text in [
            "ВЫБРАТЬ В.Курс КАК Курс ПОМЕСТИТЬ ВТ ИЗ Справочник.Валюты КАК В;ВЫБРАТЬ В.Курс + 1 КАК Курс ПОМЕСТИТЬ ВТ ИЗ Справочник.Валюты КАК В;ВЫБРАТЬ ВТ.Курс ИЗ ВТ",
            "ВЫБРАТЬ В.Курс КАК Курс ПОМЕСТИТЬ ВТ ИЗ Справочник.Валюты КАК В;УНИЧТОЖИТЬ ВТ;ВЫБРАТЬ ВТ.Курс ИЗ ВТ",
            "ВЫБРАТЬ ВТ.Курс ИЗ ВТ",
        ] {
            assert!(typed_columns(text, &resolve).unwrap()[0].1.unknown(), "{text}");
        }
        // the temporary table of a union
        let t = typed_columns("ВЫБРАТЬ В.Курс КАК Курс ПОМЕСТИТЬ ВТ ИЗ Справочник.Валюты КАК В ОБЪЕДИНИТЬ ВЫБРАТЬ \"\";ВЫБРАТЬ ВТ.Курс ИЗ ВТ", &resolve).unwrap();
        assert_eq!(t[0].1.text(), "Число, Строка");
        // the last query makes a table: no columns
        assert!(typed_columns("ВЫБРАТЬ 1 КАК А ПОМЕСТИТЬ ВТ", &resolve).is_none());
        assert!(columns("ВЫБРАТЬ 1 КАК А;УНИЧТОЖИТЬ ВТ").is_none());
        // ИТОГИ: the rows of the totals hold the aggregates in the columns
        let t = typed_columns("ВЫБРАТЬ В.Ссылка КАК Валюта, В.Курс ИЗ Справочник.Валюты КАК В ИТОГИ КОЛИЧЕСТВО(РАЗЛИЧНЫЕ Валюта) ПО Курс", &resolve).unwrap();
        assert!(t[0].1.unknown() && t[1].1.unknown() && t[0].0 == "Валюта");
    }
}
