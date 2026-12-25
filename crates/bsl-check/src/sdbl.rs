//! Query texts of a module (1C query language, SDBL) read with the SDBL grammar of tree-sitter-bsl, for the
//! rules about queries. As BSL LS's QueryComputer: a string literal is a query when its text has
//! `ВЫБРАТЬ ... ИЗ/КАК/ГДЕ/...` or `УНИЧТОЖИТЬ`; the text keeps the module's byte offsets (quotes and `|`
//! become blanks), so every node of the query tree has its place in the module.
use crate::module::Module;
use std::rc::Rc;
use tree_sitter::{Node, Parser, Tree};

pub struct Query {
    /// The byte offset of `text` in the module.
    pub base: usize,
    pub text: String,
    /// The text as written (`text` may have words changed for the grammar, at the same places).
    pub shown: String,
    pub tree: Tree,
    /// String literals of the query that go over several lines (byte ranges in `text`): the grammar reads
    /// them with their line ends blanked.
    pub multiline: Vec<(usize, usize)>,
    /// The literal is only a template: an argument of a call (`СтрШаблон`, `СтрЗаменить`) or with
    /// placeholders (`%1`, `Таблица.&Поле`), so its text alone need not be a whole query.
    pub template: bool,
}

impl Query {
    pub fn src(&self, n: Node) -> &str {
        &self.shown[n.byte_range()]
    }
    /// The (line, UTF-16 column) range of a query node in the module.
    pub fn range(&self, m: &Module, n: Node) -> ((usize, usize), (usize, usize)) {
        (m.pos_of_byte(self.base + n.start_byte()), m.pos_of_byte(self.base + n.end_byte()))
    }
    pub fn span(&self, m: &Module, a: Node, b: Node) -> ((usize, usize), (usize, usize)) {
        (m.pos_of_byte(self.base + a.start_byte()), m.pos_of_byte(self.base + b.end_byte()))
    }
    /// Every node of the query of these kinds, in text order.
    pub fn of_kind(&self, kinds: &[&str]) -> Vec<Node<'_>> {
        let mut out = Vec::new();
        let mut stack = vec![self.tree.root_node()];
        while let Some(n) = stack.pop() {
            if kinds.contains(&n.kind()) {
                out.push(n);
            }
            let mut c = n.walk();
            let ks: Vec<Node> = n.children(&mut c).collect();
            stack.extend(ks.into_iter().rev());
        }
        out
    }
}

fn root_key() -> &'static fancy_regex::Regex {
    static R: std::sync::LazyLock<fancy_regex::Regex> = std::sync::LazyLock::new(|| {
        fancy_regex::Regex::new(
            r#"(?i)(?:^|["|;][\s|]*)\s*(?:(?:(?:select|выбрать)[\s|]+[\w\W]+[\s|]+(?:как|as|из|from|где|where|соединение|join|объединить|union|сгруппировать|group|упорядочить|order|итоги|totals)(?:\s|$))|(?:(?:уничтожить|drop)[\s|]*.+))"#,
        )
        .unwrap()
    });
    &R
}

/// The query text of a string literal node (same bytes as the module from the start of its first line),
/// or None when it is not a query.
fn query_text(m: &Module, s: Node) -> Option<(usize, String)> {
    let src = m.src(s);
    if src.chars().count() < 12 {
        return None;
    }
    let base = m.text[..s.start_byte()].rfind('\n').map_or(0, |i| i + 1);
    let mut bytes = vec![b' '; s.end_byte() - base];
    for (i, b) in m.text.as_bytes()[base..s.end_byte()].iter().enumerate() {
        if *b == b'\n' || *b == b'\r' {
            bytes[i] = *b;
        }
    }
    let mut c = s.walk();
    let parts: Vec<Node> = s.children(&mut c).filter(|k| k.kind() == "string_content").collect();
    let mut probe = Vec::new();
    // the side of `""` alternates over the whole literal, as in BSL LS (first: blanks, then quotes)
    let mut left = false;
    for p in &parts {
        let t = m.src(*p);
        // `""` - a quote inside the query text: one quote and a blank, alternating sides as BSL LS
        let mut out = Vec::with_capacity(t.len());
        let tb = t.as_bytes();
        let mut i = 0;
        while i < tb.len() {
            let run = tb[i..].iter().take_while(|b| **b == b'"').count();
            if run >= 2 {
                // a run of 2..12 doubled quotes: half quotes, half blanks, blanks on alternating sides
                let k = run.min(12) & !1;
                let (q, sp) = (vec![b'"'; k / 2], vec![b' '; k / 2]);
                if left {
                    out.extend_from_slice(&q);
                    out.extend_from_slice(&sp);
                } else {
                    out.extend_from_slice(&sp);
                    out.extend_from_slice(&q);
                }
                left = !left;
                i += k;
            } else {
                out.push(tb[i]);
                i += 1;
            }
        }
        let at = p.start_byte() - base;
        bytes[at..at + out.len()].copy_from_slice(&out);
        let line = t.trim_start();
        if !(line.starts_with('|') || line.starts_with("\"\"") || line.starts_with("//")) {
            probe.push(t);
        }
    }
    let probe = format!("\"{}", probe.join("\n"));
    if !root_key().is_match(&probe).unwrap_or(false) {
        return None;
    }
    String::from_utf8(bytes).ok().map(|t| (base, t))
}

/// String literals of a query text that span lines; their line ends become blanks in `bytes`.
fn multiline_strings(bytes: &mut [u8]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'"' => {
                let start = i;
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'"' {
                        if bytes.get(i + 1) == Some(&b'"') {
                            i += 2;
                            continue;
                        }
                        break;
                    }
                    i += 1;
                }
                let end = (i + 1).min(bytes.len());
                if bytes[start..end].contains(&b'\n') {
                    for b in &mut bytes[start..end] {
                        if *b == b'\n' || *b == b'\r' {
                            *b = b' ';
                        }
                    }
                    out.push((start, end));
                }
                i = end;
            }
            _ => i += 1,
        }
    }
    out
}

fn has_placeholder(t: &str) -> bool {
    let b = t.as_bytes();
    b.windows(2).any(|w| (w[0] == b'%' && w[1].is_ascii_digit()) || w == b".&")
}

fn is_template(_m: &Module, s: Node) -> bool {
    let mut a = s.parent();
    while let Some(x) = a {
        match x.kind() {
            "arguments" => return true,
            k if k.ends_with("statement") => return false,
            _ => {}
        }
        a = x.parent();
    }
    false
}

/// `УПОРЯДОЧИТЬ ПО ... ИНДЕКСИРОВАТЬ ПО ...` is valid 1C (the query designer writes it so), but the grammar
/// takes ИНДЕКСИРОВАТЬ only before УПОРЯДОЧИТЬ. No rule looks into the index list: blank it there.
fn blank_index_after_order(bytes: &mut [u8]) {
    static ORDER: std::sync::LazyLock<fancy_regex::Regex> =
        std::sync::LazyLock::new(|| fancy_regex::Regex::new(r"(?i)(?:^|[^\w])(?:упорядочить|order)\s+(?:по|by)\s").unwrap());
    static INDEX: std::sync::LazyLock<fancy_regex::Regex> =
        std::sync::LazyLock::new(|| fancy_regex::Regex::new(r"(?i)(?:^|[^\w])(?:индексировать|index)\s+(?:по|by)\s").unwrap());
    let Ok(text) = std::str::from_utf8(bytes) else { return };
    let mut cuts = Vec::new();
    let mut start = 0;
    for part in text.split_inclusive(';') {
        let end = start + part.len();
        if let Ok(Some(o)) = ORDER.find(part) {
            if let Ok(Some(i)) = INDEX.find_from_pos(part, o.end() - 1) {
                let z = if part.ends_with(';') { end - 1 } else { end };
                cuts.push((start + i.start(), z));
            }
        }
        start = end;
    }
    for (a, z) in cuts {
        for b in &mut bytes[a..z] {
            if *b != b'\n' && *b != b'\r' {
                *b = b' ';
            }
        }
    }
}

/// `Таблица.Ссылка.Поле`, `СсылкаНаФайл`: the grammar takes such a `Ссылка` for the keyword (`ССЫЛКА Справочник.Х`).
/// Change its last letter (same number of bytes) so it reads as a name; `Query::src` shows the real text.
fn ref_in_chain(bytes: &mut [u8]) {
    let mut i = 0;
    while i < bytes.len() {
        let start = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_' || bytes[i - 1] >= 0x80);
        let hit = start
            .then(|| {
                ["ссылка", "reference"].iter().find_map(|w| {
                    let n = w.len();
                    let cand = bytes.get(i..i + n)?;
                    (std::str::from_utf8(cand).ok()?.to_lowercase() == *w).then_some(n)
                })
            })
            .flatten();
        let Some(n) = hit else {
            i += 1;
            continue;
        };
        let next = bytes.get(i + n).copied();
        // part of a longer name (`СсылкаНаОбъект`), or a field inside a chain (`Т.Ссылка.Поле`)
        let longer = next.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80);
        let in_chain = i > 0 && bytes[i - 1] == b'.' && bytes[i + n..].iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'.');
        if longer || in_chain {
            // the last letter: two bytes of «а» or one of «e»
            if bytes[i + n - 1] == b'e' || bytes[i + n - 1] == b'E' {
                bytes[i + n - 1] = b'q';
            } else {
                bytes[i + n - 2] = b'a';
                bytes[i + n - 1] = b'a';
            }
        }
        i += n;
    }
}

/// The queries of a module (read once per module and thread).
pub fn queries(m: &Module) -> Rc<Vec<Query>> {
    /// (module address, hash of its text, its queries).
    type Last = Option<(usize, usize, Rc<Vec<Query>>)>;
    thread_local! {
        static LAST: std::cell::RefCell<Last> = const { std::cell::RefCell::new(None) };
    }
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        m.text.hash(&mut h);
        (m as *const Module as usize, h.finish() as usize)
    };
    if let Some(r) = LAST.with(|l| l.borrow().as_ref().filter(|x| (x.0, x.1) == key).map(|x| x.2.clone())) {
        return r;
    }
    let mut p = Parser::new();
    p.set_language(&tree_sitter_bsl::SDBL_LANGUAGE.into()).expect("SDBL grammar");
    let mut out = Vec::new();
    for s in m.of_kind(&["string"]) {
        if let Some((base, text)) = query_text(m, s) {
            let mut bytes = text.into_bytes();
            // a closing `;` after the last query: nothing follows it
            if let Some(i) = bytes.iter().rposition(|b| !b.is_ascii_whitespace()) {
                if bytes[i] == b';' {
                    bytes[i] = b' ';
                }
            }
            let multiline = multiline_strings(&mut bytes);
            blank_index_after_order(&mut bytes);
            let Ok(shown) = String::from_utf8(bytes.clone()) else { continue };
            ref_in_chain(&mut bytes);
            let Ok(text) = String::from_utf8(bytes) else { continue };
            if let Some(tree) = p.parse(&text, None) {
                let template = is_template(m, s) || has_placeholder(&text);
                out.push(Query { base, text, shown, tree, multiline, template });
            }
        }
    }
    let r = Rc::new(out);
    LAST.with(|l| *l.borrow_mut() = Some((key.0, key.1, r.clone())));
    r
}
