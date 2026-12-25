//! What a dynamic list's query selects, read from its text (port of v8-form-export.js lastBatchQuery,
//! firstUnionPart, wildcardDerivedQuery, queryFields, queryHasOuterRowLimit, queryListUnavailable for an
//! extension, queryBroken, fieldAliasedAway).
use std::collections::HashSet;

/// a letter of a name in the query language: Latin, digits, `_`, Cyrillic (U+0400..U+04FF)
pub fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || ('\u{400}'..='\u{4ff}').contains(&c)
}
fn next_char(s: &str, at: usize) -> Option<char> {
    s[at..].chars().next()
}
/// Positions (start, end) of whole words of the list, case ignored, in order.
fn words(s: &str, list: &[&str]) -> Vec<(usize, usize, String)> {
    scan(s, list, false)
}

/// The words found; with `first`, only the first (ST-38c: has_word scanned whole queries for every word).
fn scan(s: &str, list: &[&str], first: bool) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    // byte offsets of a lowercase copy differ for some letters: compare char by char instead
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let wl: Vec<Vec<char>> = list.iter().map(|w| w.to_lowercase().chars().collect()).collect();
    let mut i = 0;
    while i < chars.len() {
        let (at, _) = chars[i];
        if i > 0 && word_char(chars[i - 1].1) {
            i += 1;
            continue;
        }
        let mut hit = None;
        for (k, w) in wl.iter().enumerate() {
            if i + w.len() > chars.len() {
                continue;
            }
            if chars[i..i + w.len()].iter().zip(w).all(|((_, a), b)| a.to_lowercase().eq(std::iter::once(*b))) {
                let end = if i + w.len() < chars.len() { chars[i + w.len()].0 } else { s.len() };
                if !next_char(s, end).is_some_and(word_char) {
                    hit = Some((end, k));
                    break;
                }
            }
        }
        if let Some((end, k)) = hit {
            out.push((at, end, list[k].to_string()));
            if first {
                break;
            }
            i += wl[k].len();
        } else {
            i += 1;
        }
    }
    out
}
fn has_word(s: &str, list: &[&str]) -> bool {
    !scan(s, list, true).is_empty()
}

/// The query of a batch whose result the list shows: the last one that selects into no table.
pub fn last_batch_query(q: &str) -> String {
    // the same query is asked for several times per list (fields, joins, columns): remembered per thread (ST-38c)
    thread_local! {
        static SEEN: std::cell::RefCell<(String, String)> = const { std::cell::RefCell::new((String::new(), String::new())) };
    }
    if let Some(hit) = SEEN.with(|c| {
        let c = c.borrow();
        (!c.0.is_empty() && c.0 == q).then(|| c.1.clone())
    }) {
        return hit;
    }
    let out = last_batch_query_of(q);
    SEEN.with(|c| *c.borrow_mut() = (q.to_string(), out.clone()));
    out
}

fn last_batch_query_of(q: &str) -> String {
    let clean = crate::re!(r#""[^"\n]*""#).replace_all(q, "\"\"");
    let clean = crate::re!(r"//[^\n]*").replace_all(&clean, "");
    let parts: Vec<&str> = clean.split(';').filter(|s| has_word(s, &["ВЫБРАТЬ", "SELECT"])).collect();
    if parts.is_empty() {
        return q.to_string();
    }
    let res: Vec<&&str> = parts.iter().filter(|s| !has_word(s, &["ПОМЕСТИТЬ", "INTO"])).collect();
    res.last().map(|s| s.to_string()).unwrap_or_else(|| parts[parts.len() - 1].to_string())
}

/// The fields of a union are named by its first part.
pub fn first_union_part(q: &str) -> String {
    for (at, _, _) in words(q, &["ОБЪЕДИНИТЬ", "UNION"]) {
        let depth: i32 = q[..at].chars().map(|c| if c == '(' { 1 } else if c == ')' { -1 } else { 0 }).sum();
        if depth == 0 {
            return q[..at].to_string();
        }
    }
    q.to_string()
}

const NAME: &str = r"[A-Za-z_\x{400}-\x{4FF}][A-Za-z0-9_\x{400}-\x{4FF}]*";

fn wildcard_derived_query(q: &str) -> Option<String> {
    let head = crate::re!(r"(?i)^\s*(?:ВЫБРАТЬ|SELECT)\s+(?:(?:РАЗРЕШЕННЫЕ|ALLOWED|РАЗЛИЧНЫЕ|DISTINCT|ПЕРВЫЕ\s+\d+|TOP\s+\d+)\s+)*(?:([A-Za-z_\x{400}-\x{4FF}][A-Za-z0-9_\x{400}-\x{4FF}]*)\s*\.\s*)?\*\s*(?:ИЗ|FROM)\s*\(").captures(q)?;
    let start = head.get(0).unwrap().end();
    let mut depth = 1;
    for (i, c) in q[start..].char_indices() {
        let at = start + i;
        if c == '(' {
            depth += 1;
        } else if c == ')' {
            depth -= 1;
            if depth == 0 {
                let tail = &q[at + 1..];
                let src = crate::re!(r"(?i)^\s*(?:(?:КАК|AS)\s+([A-Za-z_\x{400}-\x{4FF}][A-Za-z0-9_\x{400}-\x{4FF}]*)\s*)?").captures(tail)?;
                let rest = &tail[src.get(0).unwrap().end()..];
                let ok_end = rest.is_empty() || {
                    let w = words(rest, &["ГДЕ", "WHERE", "УПОРЯДОЧИТЬ", "ORDER"]);
                    w.first().is_some_and(|x| x.0 == 0)
                };
                if !ok_end {
                    return None;
                }
                if let Some(h1) = head.get(1) {
                    if src.get(1).map(|m| m.as_str().to_lowercase()) != Some(h1.as_str().to_lowercase()) {
                        return None;
                    }
                }
                if crate::re!(r"(?i)\{\s*(?:ВЫБРАТЬ|SELECT)").find_iter(tail).any(|m| !next_char(tail, m.end()).is_some_and(word_char)) {
                    return None;
                }
                return Some(q[start..at].to_string());
            }
        }
    }
    None
}

fn implicit_not_alias(w: &str) -> bool {
    crate::re!(r"(?i)^(?:КОНЕЦ|END|NULL|ИСТИНА|ЛОЖЬ|TRUE|FALSE|НЕОПРЕДЕЛЕНО|UNDEFINED|ВОЗР|УБЫВ|ASC|DESC|ИЕРАРХИЯ|HIERARCHY)$").is_match(w)
}
fn implicit_not_operand(w: &str) -> bool {
    crate::re!(r"(?i)^(?:НЕ|NOT|И|AND|ИЛИ|OR|В|IN|ЕСТЬ|IS|ССЫЛКА|REFS|ПОДОБНО|LIKE|МЕЖДУ|BETWEEN|ВЫБОР|CASE|КОГДА|WHEN|ТОГДА|THEN|ИНАЧЕ|ELSE|РАЗЛИЧНЫЕ|DISTINCT|РАЗРЕШЕННЫЕ|ALLOWED|ПЕРВЫЕ|TOP|ВЫБРАТЬ|SELECT|ESCAPE|СПЕЦСИМВОЛ)$").is_match(w)
}
fn std_field_english(ru: &str) -> Option<&'static str> {
    crate::to_bin::form::data::t("STD_FIELD_NAMES").get(ru).and_then(|v| v.as_str())
}

/// What queryFields fills: the names in order, the table and member of a plain `Т.Поле` item, the names
/// given by an alias, the aliases of an Undefined or NULL item.
#[derive(Default, Clone, Debug)]
pub struct QueryFields {
    pub names: Vec<String>,
    pub paths: std::collections::HashMap<String, (String, String)>,
    pub aliases: HashSet<String>,
    pub literals: HashSet<String>,
}
impl QueryFields {
    fn add(&mut self, n: &str) {
        if !self.names.iter().any(|x| x == n) {
            self.names.push(n.to_string());
        }
    }
    pub fn has(&self, n: &str) -> bool {
        self.names.iter().any(|x| x == n)
    }
}

fn select_list(s: &str, out: &mut QueryFields) {
    let cut = words(s, &["ПОМЕСТИТЬ", "INTO"]);
    let s = match cut.first() {
        Some(&(at, _, _)) => &s[..at],
        None => s,
    };
    let mut depth = 0;
    let mut item = String::new();
    let mut items = Vec::new();
    for ch in s.chars() {
        if ch == '(' {
            depth += 1;
        } else if ch == ')' {
            depth -= 1;
        }
        if ch == ',' && depth == 0 {
            items.push(std::mem::take(&mut item));
        } else {
            item.push(ch);
        }
    }
    items.push(item);
    let alias = crate::from_bin::dyn_re(&format!(r"(?i)(?:^|[\s)])(?:КАК|AS)\s+({NAME})\s*$")).unwrap();
    let last = crate::from_bin::dyn_re(&format!(r"(?:^|\.|&)\s*({NAME})\s*$")).unwrap();
    let nested = crate::from_bin::dyn_re(&format!(r"^{NAME}\s*\.\s*({NAME})\s*\.\s*\((?s:.)*\)\s*$")).unwrap();
    let implicit = crate::from_bin::dyn_re(&format!(r"([^\s]+)\s+({NAME})\s*$")).unwrap();
    let path = crate::from_bin::dyn_re(&format!(r"^\s*{NAME}((?:\.{NAME}){{2,}})\s*$")).unwrap();
    let source = crate::from_bin::dyn_re(&format!(r"^\s*({NAME})\s*\.\s*({NAME})\s*$")).unwrap();
    for it in items {
        let t = crate::re!(r"(?i)^(?:\s|РАЗРЕШЕННЫЕ|ALLOWED|РАЗЛИЧНЫЕ|DISTINCT|ПЕРВЫЕ\s+\d+|TOP\s+\d+)+").replace(&it, "").to_string();
        let am = alias.captures(&t);
        let head = am.as_ref().map_or(t.as_str(), |a| &t[..a.get(0).unwrap().start()]);
        if let Some(src) = source.captures(head) {
            let key = am.as_ref().map_or(src[2].to_string(), |a| a[1].to_string());
            out.paths.insert(key, (src[1].to_string(), src[2].to_string()));
        }
        if let Some(am) = &am {
            if crate::re!(r"(?i)^\s*(?:НЕОПРЕДЕЛЕНО|UNDEFINED|NULL)\s*$").is_match(head) {
                out.literals.insert(am[1].to_string());
            }
            out.add(&am[1]);
            out.aliases.insert(am[1].to_string());
            continue;
        }
        if let Some(n) = nested.captures(&t) {
            out.add(&n[1]);
            continue;
        }
        if crate::re!(r"(?i)(?:^|[\s)])(?:КАК|AS)\s").is_match(&t) {
            continue;
        }
        if let Some(im) = implicit.captures(&t) {
            let op = &im[1];
            if !implicit_not_alias(&im[2]) && !implicit_not_operand(op) && op.chars().last().is_some_and(|c| c == ')' || c == '"' || word_char(c)) {
                out.add(&im[2]);
                out.aliases.insert(im[2].to_string());
                continue;
            }
        }
        if let Some(lm) = last.captures(&t) {
            out.add(&lm[1]);
        }
        if let Some(pm) = path.captures(&t) {
            let parts: Vec<&str> = pm[1][1..].split('.').collect();
            out.add(&parts.concat());
            if let Some(en) = std_field_english(parts[parts.len() - 1]) {
                out.add(&format!("{}{en}", parts[..parts.len() - 1].concat()));
            }
        }
    }
}

/// The names the query gives its fields.
pub fn query_fields(q: &str) -> HashSet<String> {
    query_fields_full(q).names.into_iter().collect()
}

/// queryFields with its paths, aliases and literals.
pub fn query_fields_full(q: &str) -> QueryFields {
    let mut q = first_union_part(&last_batch_query(q));
    while let Some(d) = wildcard_derived_query(&q) {
        q = first_union_part(&d);
    }
    let mut out = QueryFields::default();
    let q = crate::re!(r#""[^"]*""#).replace_all(&q, "\"\"").into_owned();
    let mut extra = Vec::new();
    let q = crate::re!(r"(?i)\{\s*(?:ВЫБРАТЬ|SELECT)([^{}]*)\}")
        .replace_all(&q, |c: &regex::Captures| {
            extra.push(c[1].to_string());
            " ".to_string()
        })
        .into_owned();
    for e in extra {
        select_list(&e, &mut out);
    }
    let q = crate::re!(r"\{[^{}]*\}").replace_all(&q, " ").into_owned();
    let mut selects: Vec<usize> = Vec::new();
    for (at, end, w) in words(&q, &["ВЫБРАТЬ", "SELECT", "ИЗ", "FROM"]) {
        if w == "ВЫБРАТЬ" || w == "SELECT" {
            selects.push(end);
            continue;
        }
        let Some(from) = selects.pop() else { continue };
        if !selects.is_empty() {
            continue;
        }
        select_list(&q[from..at], &mut out);
    }
    if let Some(&from) = selects.first() {
        let rest = &q[from..];
        let cut = words(rest, &["ПОМЕСТИТЬ", "INTO", "ГДЕ", "WHERE", "СГРУППИРОВАТЬ", "GROUP", "УПОРЯДОЧИТЬ", "ORDER", "ИТОГИ", "TOTALS"]);
        select_list(cut.first().map_or(rest, |c| &rest[..c.0]), &mut out);
    }
    out
}

/// The query selects <table>.<field> КАК <other> and nowhere under the field's own name.
pub fn field_aliased_away(q: &str, field: &str) -> bool {
    let esc = regex::escape(field);
    let re = crate::from_bin::dyn_re(&format!(r"(?i)\.{esc}\s+(?:КАК|AS)\s+({NAME})")).unwrap();
    let away = re.captures_iter(q).any(|c| {
        // the alias is not the field itself (a longer name that starts with it is another)
        !c[1].to_lowercase().eq(&field.to_lowercase())
    });
    away && !query_fields(q).contains(field)
}

/// Since compatibility 8.3.19, an outer row limit makes list fields unavailable.
pub fn query_has_outer_row_limit(projection: &str) -> bool {
    let clause = crate::re!(r"(?i)(?:^\s*|[\s)](?:union|объединить)\s+(?:(?:all|все)\s+)?)(?:select|выбрать)\s+(?:(?:allowed|разрешенные|distinct|различные)\s+)*(?:top|первые)\s+(?:\d+|&)");
    let mut scanned = 0;
    let mut depth = 0;
    let bytes = projection.as_bytes();
    for m in clause.find_iter(projection) {
        while scanned < m.end() {
            match bytes[scanned] {
                b'(' => depth += 1,
                b')' => depth -= 1,
                _ => {}
            }
            scanned += 1;
        }
        if depth == 0 {
            return true;
        }
    }
    false
}

pub fn strings_and_comments(q: &str) -> String {
    crate::re!(r#""(?:""|[^"])*"|//[^\r\n]*"#).replace_all(q, " ").into_owned()
}

const QUERY_TABLE_KINDS: &[(&str, &str)] = &[
    ("Справочник", "Catalog"),
    ("Документ", "Document"),
    ("ЖурналДокументов", "DocumentJournal"),
    ("ПланВидовХарактеристик", "ChartOfCharacteristicTypes"),
    ("ПланСчетов", "ChartOfAccounts"),
    ("ПланВидовРасчета", "ChartOfCalculationTypes"),
    ("РегистрСведений", "InformationRegister"),
    ("РегистрНакопления", "AccumulationRegister"),
    ("РегистрБухгалтерии", "AccountingRegister"),
    ("РегистрРасчета", "CalculationRegister"),
    ("Перечисление", "Enum"),
    ("БизнесПроцесс", "BusinessProcess"),
    ("Задача", "Task"),
    ("ПланОбмена", "ExchangePlan"),
];
pub fn kind_by_name(n: &str) -> Option<&'static str> {
    let l = n.to_lowercase();
    QUERY_TABLE_KINDS.iter().find(|(ru, en)| ru.to_lowercase() == l || en.to_lowercase() == l).map(|(_, en)| *en)
}

/// What the extension's query needs of the configuration.
pub trait Tables {
    /// the members of a table the extension has (lower case); None: no such table
    fn table_members(&self, full: &str) -> Option<HashSet<String>>;
    fn enum_value_exists(&self, en: &str, value: &str) -> bool;
    fn member_untyped(&self, table: &str, field: &str) -> bool;
}

/// A query over what the extension does not have gives no data set (queryBroken).
pub fn query_broken(t: &dyn Tables, query: &str) -> bool {
    let q = strings_and_comments(query);
    let mut alts: Vec<String> = Vec::new();
    for (ru, en) in QUERY_TABLE_KINDS {
        alts.push(regex::escape(ru));
        alts.push(regex::escape(en));
    }
    let table = crate::from_bin::dyn_re(&format!(r"(?i)(^|[^A-Za-z0-9_\x{{400}}-\x{{4FF}}.])({})\.({NAME})((?:\.{NAME})*)(\s+(?:КАК|AS)\s+({NAME}))?", alts.join("|"))).unwrap();
    let mut aliases: Vec<(String, Vec<String>)> = Vec::new();
    for m in table.captures_iter(&q) {
        let full = format!("{}.{}", kind_by_name(&m[2]).unwrap_or(""), &m[3]);
        if t.table_members(&full).is_none() {
            return true;
        }
        if let Some(rest) = m.get(4).map(|x| x.as_str()).filter(|x| !x.is_empty()) {
            let first = rest[1..].split('.').next().unwrap_or("");
            if crate::re!(r"(?i)^(?:ВидыСубконто|ExtDimensionTypes|БазовыеВидыРасчета|BaseCalculationTypes|ВедущиеВидыРасчета|LeadingCalculationTypes|ВытесняющиеВидыРасчета|DisplacingCalculationTypes)$").is_match(first) {
                return true;
            }
        } else if let Some(a) = m.get(6) {
            let a = a.as_str().to_lowercase();
            match aliases.iter_mut().find(|x| x.0 == a) {
                Some(e) => e.1.push(full),
                None => aliases.push((a, vec![full])),
            }
        }
    }
    let ev = crate::from_bin::dyn_re(&format!(r"(?i)(?:ЗНАЧЕНИЕ|VALUE)\s*\(\s*(?:Перечисление|Enum)\.({NAME})\.({NAME})\s*\)")).unwrap();
    for m in ev.captures_iter(&q) {
        if !crate::re!(r"(?i)^(?:ПустаяСсылка|EmptyRef)$").is_match(&m[2]) && !t.enum_value_exists(&m[1], &m[2]) {
            return true;
        }
    }
    let used = crate::from_bin::dyn_re(&format!(r"(?:^|[^A-Za-z0-9_\x{{400}}-\x{{4FF}}.&])({NAME})\.({NAME})(\.{NAME})?")).unwrap();
    let std_field = crate::re!(r"(?i)^(?:Ссылка|Ref|ПометкаУдаления|Проведен|Дата|Номер|Наименование(?:Язык\d)?|Код|Предопределенный|ИмяПредопределенныхДанных|Родитель|Владелец|ЭтоГруппа|Период|Регистратор|НомерСтроки|Активность|ВидДвижения|Представление|МоментВремени|ТипЗначения|Стартован|Завершен|ВедущаяЗадача|ТочкаМаршрута|БизнесПроцесс|Выполнена|Счет|Вид|Порядок|Тип|ВерсияДанных|Забалансовый)$");
    // the JS walk resumes after each match, a preceding character included: emulate by scanning
    let mut pos = 0;
    while pos <= q.len() {
        let Some(m) = used.captures_at(&q, pos) else { break };
        let whole = m.get(0).unwrap();
        pos = if whole.end() > whole.start() { whole.end() } else { whole.end() + 1 };
        let Some(tables) = aliases.iter().find(|x| x.0 == m[1].to_lowercase()).map(|x| &x.1) else { continue };
        let field = &m[2];
        if std_field.is_match(field) {
            continue;
        }
        if !tables.iter().any(|tb| t.table_members(tb).is_some_and(|ms| ms.contains(&field.to_lowercase()))) {
            return true;
        }
        if m.get(3).is_some() && tables.iter().all(|tb| t.member_untyped(tb, field)) {
            return true;
        }
    }
    false
}

/// The query's projection selects every member of the table (`*` or `<alias>.*` over it):
/// Some(true/false), None when a selected source is not a table (mainTableSelectAll, without the full parser).
pub fn main_table_select_all(query: &str, table: &str) -> Option<bool> {
    if table.is_empty() || !query.contains('*') {
        return Some(false);
    }
    let q = strings_and_comments(query);
    let q = crate::re!(r"\{[^{}]*\}").replace_all(&q, " ").into_owned();
    let sel = words(&q, &["ВЫБРАТЬ", "SELECT"]);
    let Some(&(_, start, _)) = sel.last() else { return None };
    let body = &q[start..];
    let from = words(body, &["ИЗ", "FROM"]);
    let Some(&(fat, fend, _)) = from.first() else { return None };
    let list = &body[..fat];
    let all = crate::re!(r"(?:^|,)\s*(?:(?i:РАЗЛИЧНЫЕ|DISTINCT|ПЕРВЫЕ\s+\d+|TOP\s+\d+|РАЗРЕШЕННЫЕ|ALLOWED)\s+)*\*\s*(?:,|$)").is_match(list.trim());
    let mut qualified: HashSet<String> = HashSet::new();
    for c in crate::re!(r"([\p{L}_][\p{L}\p{N}_]*)\s*\.\s*\*").captures_iter(list) {
        qualified.insert(c[1].to_lowercase());
    }
    let rest = &body[fend..];
    let cut = words(rest, &["ГДЕ", "WHERE", "СГРУППИРОВАТЬ", "GROUP", "УПОРЯДОЧИТЬ", "ORDER", "ИТОГИ", "TOTALS", "ОБЪЕДИНИТЬ", "UNION", "ИМЕЮЩИЕ", "HAVING"]);
    let rest = cut.first().map_or(rest, |c| &rest[..c.0]);
    let src = crate::re!(r"(?i)(?:^|,|\bСОЕДИНЕНИЕ\b|\bJOIN\b)\s*(\(|[\p{L}_][\p{L}\p{N}_]*(?:\.[\p{L}_][\p{L}\p{N}_]*)*)(?:\s*\([^()]*(?:\([^()]*\)[^()]*)*\))?(?:\s+(?:КАК|AS))?(?:\s+([\p{L}_][\p{L}\p{N}_]*))?");
    let mut uncertain = false;
    for c in src.captures_iter(&format!(" {}", rest.trim_start())) {
        let name = &c[1];
        let parts: Vec<&str> = name.split('.').collect();
        let alias = c.get(2).map(|a| a.as_str()).filter(|a| !crate::re!(r"(?i)^(?:ПО|ON|ЛЕВОЕ|ПРАВОЕ|ПОЛНОЕ|ВНУТРЕННЕЕ|LEFT|RIGHT|FULL|INNER|ВНЕШНЕЕ|OUTER)$").is_match(a));
        let alias = alias.unwrap_or(parts.last().copied().unwrap_or("")).to_lowercase();
        if !all && !qualified.contains(&alias) {
            continue;
        }
        if name == "(" {
            uncertain = true;
            continue;
        }
        if let Some(kind) = parts.first().and_then(|k| kind_by_name(k)) {
            if parts.len() == 2 && format!("{kind}.{}", parts[1]).to_lowercase() == table.to_lowercase() {
                return Some(true);
            }
        }
    }
    if uncertain { None } else { Some(false) }
}

fn virtual_name(name: &str, token: &str) -> bool {
    let t = token.to_lowercase();
    match name {
        "SliceLast" => t == "slicelast" || t == "срезпоследних",
        "Balance" => t == "balance" || t == "остатки",
        "Turnovers" => t == "turnovers" || t == "обороты",
        _ => false,
    }
}

/// queryListUnavailable after the row limit, for a configuration's list with a main table: the projection
/// must read the main table (or its virtual table) in each part of a union.
pub fn query_list_unavailable_main(main: Option<&str>, category: &str, query: &str) -> bool {
    let projection = last_batch_query(&strings_and_comments(query));
    let Some(main) = main else { return false };
    let Some(kind) = crate::re!(r"^(Catalog|Document|DocumentJournal|InformationRegister|AccumulationRegister)\.[^.]+$").captures(main).map(|c| c[1].to_string()) else {
        return false;
    };
    let virt = match (kind.as_str(), category) {
        ("AccumulationRegister", "3") => Some("Balance"),
        ("AccumulationRegister", "4") => Some("Turnovers"),
        ("InformationRegister", "3") => Some("SliceLast"),
        _ => None,
    };
    if category != "1" && virt.is_none() {
        return false;
    }
    let main = main.to_lowercase();
    let tokens: Vec<String> = crate::re!(r"[\p{L}_][\p{L}\p{N}_]*|[^\s]").find_iter(&projection).map(|m| m.as_str().to_string()).collect();
    if !tokens.first().is_some_and(|t| t.eq_ignore_ascii_case("select") || t.to_lowercase() == "выбрать") {
        return false;
    }
    let tk = |i: usize| tokens.get(i).map(String::as_str).unwrap_or("");
    let (mut depth, mut from, mut source, mut found, mut union) = (0i32, false, false, false, false);
    for i in 0..tokens.len() {
        let token = tokens[i].to_lowercase();
        if source {
            source = false;
            if let Some(k) = kind_by_name(&token) {
                if tk(i + 1) == "." && format!("{}.{}", k.to_lowercase(), tk(i + 2).to_lowercase()) == main {
                    if virt.is_none() && tk(i + 3) != "." {
                        found = true;
                    }
                    if let Some(v) = virt {
                        if tk(i + 3) == "." && virtual_name(v, tk(i + 4)) && tk(i + 5) != "." {
                            found = true;
                        }
                    }
                }
            }
        }
        if token == "(" {
            depth += 1;
        } else if token == ")" {
            depth -= 1;
        } else if depth == 0 && (i == 0 || tk(i - 1) != "." && tk(i - 1) != "&") && tk(i + 1) != "." {
            if token == "union" || token == "объединить" {
                if !found {
                    return true;
                }
                union = true;
                from = false;
                found = false;
            }
            if union && (token == "order" || token == "упорядочить") {
                return true;
            }
            if token == "from" || token == "из" {
                from = true;
                source = true;
            } else if from && matches!(token.as_str(), "where" | "где" | "group" | "сгруппировать" | "having" | "имеющие" | "order" | "упорядочить" | "totals" | "итоги") {
                from = false;
            } else if from && (token == "join" || token == "соединение" || token == ",") {
                source = true;
            }
        }
    }
    !found
}

/// queryHasIncompatibleReference: a REFS test against a type the member cannot hold.
pub fn query_has_incompatible_reference(h: &dyn super::ctx::Hooks, query: &str) -> bool {
    if !crate::re!(r"(?i)(?:ССЫЛКА|REFS)\s+[^\s.]+\.").is_match(query) {
        return false;
    }
    let q = strings_and_comments(query);
    let mut aliases: std::collections::HashMap<String, Option<String>> = std::collections::HashMap::new();
    let src = crate::re!(r"(?i)(?:^|[^\p{L}\p{N}_.&])(?:ИЗ|FROM|СОЕДИНЕНИЕ|JOIN)\s+([\p{L}_][\p{L}\p{N}_]*(?:\.[\p{L}_][\p{L}\p{N}_]*)*)\s+(?:(?:КАК|AS)\s+)?([\p{L}_][\p{L}\p{N}_]*)");
    let mut at = 0;
    while let Some(c) = src.captures_at(&q, at) {
        let m0 = c.get(0).unwrap();
        at = if m0.end() > m0.start() { m0.end() } else { m0.start() + 1 };
        let parts: Vec<&str> = c[1].split('.').collect();
        let table = kind_by_name(parts[0]).filter(|_| parts.len() == 2).map(|k| format!("{k}.{}", parts[1].to_lowercase()));
        let alias = c[2].to_lowercase();
        let v = match aliases.get(&alias) {
            Some(prev) if *prev != table => None,
            _ => table,
        };
        aliases.insert(alias, v);
    }
    for c in crate::re!(r"(?i)\)\s+(?:(?:КАК|AS)\s+)?([\p{L}_][\p{L}\p{N}_]*)").captures_iter(&q) {
        aliases.insert(c[1].to_lowercase(), None);
    }
    let pred = crate::re!(r"(?i)(?:^|[^\p{L}\p{N}_.&])([\p{L}_][\p{L}\p{N}_]*)\.([\p{L}_][\p{L}\p{N}_]*)\s+(?:ССЫЛКА|REFS)\s+([\p{L}_][\p{L}\p{N}_]*)\.([\p{L}_][\p{L}\p{N}_]*)");
    let mut at = 0;
    while let Some(c) = pred.captures_at(&q, at) {
        let m0 = c.get(0).unwrap();
        at = if m0.end() > m0.start() { m0.end() } else { m0.start() + 1 };
        // (?![\p{L}\p{N}_.]) after the type's name
        if q[c.get(4).unwrap().end()..].chars().next().is_some_and(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.') {
            continue;
        }
        let Some(Some(table)) = aliases.get(&c[1].to_lowercase()) else { continue };
        let Some(kind) = kind_by_name(&c[3]) else { continue };
        let Some(targets) = h.query_reference_targets(table, &c[2]) else { continue };
        let wanted = format!("{}.{}", kind.to_lowercase(), c[4].to_lowercase());
        if !targets.is_empty() && !targets.contains(&wanted) {
            return true;
        }
    }
    false
}

/// queryHasMissingDependency: the query names an object, an enumeration value or a predefined item the
/// configuration does not have.
pub fn query_has_missing_dependency(h: &dyn super::ctx::Hooks, query: &str) -> bool {
    use super::sdbl::{Expr, Source};
    let Ok(batch) = super::sdbl::parse(query) else { return false };
    let missing_object = |parts: &[String]| -> bool {
        parts.len() >= 2 && kind_by_name(&parts[0]).is_some_and(|k| h.object_exists(&format!("{k}.{}", parts[1])) == Some(false))
    };
    let mut found = false;
    super::sdbl::visit_batch(&batch, &mut |e| {
        if found {
            return;
        }
        match e {
            super::sdbl::Node::Source(Source::Table(name, _)) => {
                let parts: Vec<String> = name.split('.').map(String::from).collect();
                found = missing_object(&parts);
            }
            super::sdbl::Node::Expr(Expr::Binary(op, _, r)) if op == "REFS" => {
                if let Expr::Compound(p) = &**r {
                    found = missing_object(p);
                }
            }
            super::sdbl::Node::Expr(Expr::Func(name, args)) => {
                let n = name.to_lowercase();
                let operand = if n == "выразить" || n == "cast" { args.get(1) } else if matches!(n.as_str(), "тип" | "type" | "значение" | "value") { args.first() } else { None };
                if let Some(Expr::Compound(p)) = operand {
                    if missing_object(p) {
                        found = true;
                        return;
                    }
                }
                if n == "значение" || n == "value" {
                    if let Some(Expr::Compound(p)) = args.first() {
                        if p.len() == 3 {
                            if let Some(kind) = kind_by_name(&p[0]) {
                                if !crate::re!(r"(?i)^(?:ПустаяСсылка|EmptyRef)$").is_match(&p[2]) {
                                    if kind == "Enum" && !h.enum_value_exists(&p[1], &p[2]) {
                                        found = true;
                                    }
                                    if h.predefined_value_exists(kind, &p[1], &p[2]) == Some(false) {
                                        found = true;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    });
    found
}
