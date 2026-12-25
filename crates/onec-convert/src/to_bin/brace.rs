//! The platform's brace format: `{1,"text",{2,abc},{#base64:...}}`.
//!
//! Values are built declaratively with the [`br!`] macro:
//!
//! ```ignore
//! let v = br!["1", s("Name"), br!["0", id], B::B64(data)];
//! ```
//!
//! A `&str`/`String` is a raw token, [`s`] is a quoted string, a nested `br!` is a list.
//! [`brace!`] reads like the format itself: `brace! {27, {2, id}, "text"}`.

use anyhow::{bail, Result};

#[derive(Debug, Clone, PartialEq)]
pub enum B {
    /// `{a,b,c}`
    L(Vec<B>),
    /// `"text"` (quotes doubled when written)
    S(String),
    /// `{#base64:...}`
    B64(String),
    /// a raw token: `1`, an id, `-3`
    T(String),
}

/// A brace list from its items: `br![a, b, br![c]]`.
#[macro_export]
macro_rules! br {
    () => { $crate::to_bin::brace::B::L(Vec::new()) };
    ($($x:expr),+ $(,)?) => { $crate::to_bin::brace::B::L(vec![$($crate::to_bin::brace::B::from($x)),+]) };
}

/// A brace list written the way the platform writes it.
///
/// ```ignore
/// brace! {27,
///     {2, name_block(id, p), x.pattern("Type")},
///     "text",                // a literal string is quoted: "text"
///     -3,                    // a literal number is a token: -3
///     x.bool("MultiLine"),   // any other expression goes through B::from
///     type_link => {3, 0, 0}, // Option: its value, or the list after =>
///     ..items,               // every item of an iterator, spliced in
///     for x in xs { {x, 0} },  // one or more items per element
///     count! { for x in xs { x } }, // a counted list {n, ...}
/// }
/// ```
#[macro_export]
macro_rules! brace {
    ($($t:tt)*) => {{
        #[allow(unused_mut)]
        let mut v: Vec<$crate::to_bin::brace::B> = Vec::new();
        $crate::__brace_items!(v; $($t)*);
        $crate::to_bin::brace::B::L(v)
    }};
}

/// A counted list `{n, items...}`: the same items as [`brace!`], with their number first.
///
/// ```ignore
/// count! { for [a, b, c] in types { {a, b, c} } }   // {2, {..}, {..}}
/// ```
#[macro_export]
macro_rules! count {
    ($($t:tt)*) => {{
        #[allow(unused_mut)]
        let mut v: Vec<$crate::to_bin::brace::B> = Vec::new();
        $crate::__brace_items!(v; $($t)*);
        $crate::to_bin::brace::B::counted(v)
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __brace_items {
    ($v:ident;) => {};
    ($v:ident; { $($in:tt)* } $(, $($rest:tt)*)?) => {
        $v.push($crate::brace!($($in)*));
        $crate::__brace_items!($v; $($($rest)*)?);
    };
    ($v:ident; for $p:pat in $e:tt { $($body:tt)* } $(, $($rest:tt)*)?) => {
        #[allow(unused_parens)]
        let __it = $e;
        for $p in __it {
            $crate::__brace_items!($v; $($body)*);
        }
        $crate::__brace_items!($v; $($($rest)*)?);
    };
    ($v:ident; .. $e:expr $(, $($rest:tt)*)?) => {
        $v.extend($e.into_iter().map($crate::to_bin::brace::B::from));
        $crate::__brace_items!($v; $($($rest)*)?);
    };
    ($v:ident; $l:literal $(, $($rest:tt)*)?) => {
        $v.push($crate::to_bin::brace::Lit::lit($l));
        $crate::__brace_items!($v; $($($rest)*)?);
    };
    ($v:ident; $e:expr => { $($d:tt)* } $(, $($rest:tt)*)?) => {
        $v.push(match $e {
            Some(x) => $crate::to_bin::brace::B::from(x),
            None => $crate::brace!($($d)*),
        });
        $crate::__brace_items!($v; $($($rest)*)?);
    };
    ($v:ident; $e:expr $(, $($rest:tt)*)?) => {
        $v.push($crate::to_bin::brace::B::from($e));
        $crate::__brace_items!($v; $($($rest)*)?);
    };
}

/// How a literal inside [`brace!`] is written: strings quoted, numbers as tokens.
pub trait Lit {
    fn lit(self) -> B;
}
impl Lit for &str {
    fn lit(self) -> B {
        B::S(self.into())
    }
}
impl Lit for i64 {
    fn lit(self) -> B {
        B::T(self.to_string())
    }
}
impl Lit for bool {
    fn lit(self) -> B {
        B::T(if self { "1" } else { "0" }.into())
    }
}

pub use crate::{br, brace, count};

/// A quoted string value.
/// A hole of a JS array (a cell past the end set by index): written as nothing, its comma included.
pub const HOLE: &str = "\u{1}";
pub fn hole() -> B {
    B::T(HOLE.into())
}
pub fn s(v: impl Into<String>) -> B {
    B::S(v.into())
}

impl Default for B {
    fn default() -> Self {
        B::L(Vec::new())
    }
}

impl From<&str> for B {
    fn from(v: &str) -> Self {
        B::T(v.into())
    }
}
impl From<String> for B {
    fn from(v: String) -> Self {
        B::T(v)
    }
}
impl From<&String> for B {
    fn from(v: &String) -> Self {
        B::T(v.clone())
    }
}
impl From<Vec<B>> for B {
    fn from(v: Vec<B>) -> Self {
        B::L(v)
    }
}
impl From<&B> for B {
    fn from(v: &B) -> Self {
        v.clone()
    }
}
impl From<bool> for B {
    fn from(v: bool) -> Self {
        B::T(if v { "1" } else { "0" }.into())
    }
}
impl From<usize> for B {
    fn from(v: usize) -> Self {
        B::T(v.to_string())
    }
}

impl B {
    /// A counted list `{n, item1, ..., itemN}`.
    pub fn counted<T: Into<B>>(items: impl IntoIterator<Item = T>) -> B {
        let mut v: Vec<B> = vec![B::T(String::new())];
        v.extend(items.into_iter().map(Into::into));
        v[0] = B::from(v.len() - 1);
        B::L(v)
    }
    pub fn list(&self) -> Option<&Vec<B>> {
        match self {
            B::L(v) => Some(v),
            _ => None,
        }
    }
    pub fn list_mut(&mut self) -> Option<&mut Vec<B>> {
        match self {
            B::L(v) => Some(v),
            _ => None,
        }
    }
    pub fn token(&self) -> Option<&str> {
        match self {
            B::T(v) => Some(v),
            _ => None,
        }
    }
    /// `[id, n, entries...]`: a group of child records.
    pub fn group(id: &str, entries: Vec<B>) -> B {
        let mut v = vec![B::from(id), B::from(entries.len())];
        v.extend(entries);
        B::L(v)
    }
    /// Push an item to a list value.
    pub fn push(&mut self, x: impl Into<B>) {
        if let B::L(v) = self {
            v.push(x.into());
        }
    }
}

/// As the platform writes it: a line break before every nested brace and before
/// a closing brace that follows another closing brace.
pub fn write(v: &B) -> String {
    let mut out = String::new();
    write_into(v, true, false, &mut out);
    out
}
/// One line, no breaks.
pub fn write_compact(v: &B) -> String {
    let mut out = String::new();
    write_into(v, true, true, &mut out);
    out
}

fn write_into(x: &B, first: bool, compact: bool, out: &mut String) {
    match x {
        B::L(items) => {
            out.push_str(if first || compact { "{" } else { "\r\n{" });
            for (i, it) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_into(it, false, compact, out);
            }
            let nested_last = matches!(items.last(), Some(B::L(_)));
            out.push_str(if !compact && nested_last {
                "\r\n}"
            } else {
                "}"
            });
        }
        B::S(s) => {
            out.push('"');
            out.push_str(&s.replace('"', "\"\""));
            out.push('"');
        }
        B::B64(b) => {
            out.push_str("{#base64:");
            out.push_str(b);
            out.push('}');
        }
        B::T(t) => out.push_str(t),
    }
}

/// Port of v8-export.js `parse`: brace text back to a value.
///
/// Works on the UTF-8 bytes: every delimiter (`{ } , "` and the spaces) is ASCII, so a slice cut at one is
/// always valid UTF-8, and no `Vec<char>` copy of the text is made (it took 4 bytes per byte and was the
/// largest allocation when reading a configuration). Nesting deeper than [`MAX_DEPTH`] is an error instead of
/// a stack overflow on a damaged or hostile file.
pub fn parse(text: &str) -> Result<B> {
    let t = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut p = Parser { t, b: t.as_bytes(), i: 0 };
    let v = p.value(0)?;
    p.ws();
    if p.i != p.b.len() {
        bail!("brace: extra text at {}", p.char_pos(p.i));
    }
    Ok(v)
}

/// The deepest nesting `parse` accepts (real files stay under a hundred levels).
pub const MAX_DEPTH: usize = 1000;

struct Parser<'a> {
    t: &'a str,
    b: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    /// The position in characters, as the error messages always gave it.
    fn char_pos(&self, byte: usize) -> usize {
        self.t.get(..byte.min(self.b.len())).map_or(byte, |p| p.chars().count())
    }
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\r' | b'\n' | b'\t') {
            self.i += 1;
        }
    }
    fn find(&self, from: usize, c: u8) -> Option<usize> {
        memchr::memchr(c, &self.b[from..]).map(|p| p + from)
    }

    fn value(&mut self, depth: usize) -> Result<B> {
        if depth > MAX_DEPTH {
            bail!("brace: nesting deeper than {MAX_DEPTH} at {}", self.char_pos(self.i));
        }
        self.ws();
        let c = self.b.get(self.i).copied();
        if c == Some(b'{') {
            if self.b[self.i + 1..].starts_with(b"#base64:") {
                let close = self.find(self.i, b'}').ok_or_else(|| anyhow::anyhow!("brace: open base64"))?;
                let body = &self.t[self.i + 9..close];
                // base64 is ASCII: drop the line breaks byte by byte (char::is_whitespace on ASCII is
                // is_ascii_whitespace plus \x0b); anything else goes the old char-by-char way
                let raw: String = if body.is_ascii() {
                    let v: Vec<u8> = body.bytes().filter(|&x| !(x.is_ascii_whitespace() || x == 0x0b)).collect();
                    String::from_utf8(v).expect("ASCII stays UTF-8")
                } else {
                    body.chars().filter(|c| !c.is_whitespace()).collect()
                };
                self.i = close + 1;
                return Ok(B::B64(raw));
            }
            self.i += 1;
            let mut list = Vec::new();
            self.ws();
            if self.b.get(self.i) == Some(&b'}') {
                self.i += 1;
                return Ok(B::L(list));
            }
            loop {
                list.push(self.value(depth + 1)?);
                self.ws();
                let c = self.b.get(self.i).copied();
                self.i += 1;
                match c {
                    Some(b',') => continue,
                    Some(b'}') => return Ok(B::L(list)),
                    _ => bail!("brace: comma or brace expected at {}", self.char_pos(self.i - 1)),
                }
            }
        }
        if c == Some(b'"') {
            let mut s = String::new();
            self.i += 1;
            loop {
                let j = self.find(self.i, b'"').ok_or_else(|| anyhow::anyhow!("brace: open string"))?;
                s.push_str(&self.t[self.i..j]);
                self.i = j + 1;
                if self.b.get(self.i) == Some(&b'"') {
                    s.push('"');
                    self.i += 1;
                    continue;
                }
                return Ok(B::S(s));
            }
        }
        if matches!(c, Some(b',') | Some(b'}')) {
            return Ok(B::T(String::new()));
        }
        let k = self.i;
        while self.i < self.b.len() && !matches!(self.b[self.i], b',' | b'{' | b'}' | b' ' | b'\r' | b'\n' | b'\t') {
            self.i += 1;
        }
        if self.i == k {
            bail!("brace: unexpected character at {}", self.char_pos(k));
        }
        Ok(B::T(self.t[k..self.i].to_owned()))
    }
}

/// The parser before AL (char by char), kept for the equivalence test.
#[cfg(test)]
fn parse_chars(text: &str) -> Result<B> {
    let t: Vec<char> = text.strip_prefix('\u{feff}').unwrap_or(text).chars().collect();
    let mut i = 0usize;
    let v = old::value(&t, &mut i)?;
    old::ws(&t, &mut i);
    if i != t.len() {
        bail!("brace: extra text at {i}");
    }
    Ok(v)
}

#[cfg(test)]
mod old {
    use super::B;
    use anyhow::{bail, Result};
    pub fn ws(t: &[char], i: &mut usize) {
        while *i < t.len() && matches!(t[*i], ' ' | '\r' | '\n' | '\t') {
            *i += 1;
        }
    }
    fn starts(t: &[char], at: usize, p: &str) -> bool {
        p.chars().enumerate().all(|(k, c)| t.get(at + k) == Some(&c))
    }
    fn find(t: &[char], from: usize, c: char) -> Option<usize> {
        t[from..].iter().position(|x| *x == c).map(|p| p + from)
    }
    pub fn value(t: &[char], i: &mut usize) -> Result<B> {
        ws(t, i);
        let c = t.get(*i).copied();
        if c == Some('{') {
            if starts(t, *i + 1, "#base64:") {
                let close = find(t, *i, '}').ok_or_else(|| anyhow::anyhow!("brace: open base64"))?;
                let raw: String = t[*i + 9..close].iter().filter(|c| !c.is_whitespace()).collect();
                *i = close + 1;
                return Ok(B::B64(raw));
            }
            *i += 1;
            let mut list = Vec::new();
            ws(t, i);
            if t.get(*i) == Some(&'}') {
                *i += 1;
                return Ok(B::L(list));
            }
            loop {
                list.push(value(t, i)?);
                ws(t, i);
                let c = t.get(*i).copied();
                *i += 1;
                match c {
                    Some(',') => continue,
                    Some('}') => return Ok(B::L(list)),
                    _ => bail!("brace: comma or brace expected at {}", *i - 1),
                }
            }
        }
        if c == Some('"') {
            let mut s = String::new();
            *i += 1;
            loop {
                let j = find(t, *i, '"').ok_or_else(|| anyhow::anyhow!("brace: open string"))?;
                s.extend(&t[*i..j]);
                *i = j + 1;
                if t.get(*i) == Some(&'"') {
                    s.push('"');
                    *i += 1;
                    continue;
                }
                return Ok(B::S(s));
            }
        }
        if matches!(c, Some(',') | Some('}')) {
            return Ok(B::T(String::new()));
        }
        let k = *i;
        while *i < t.len() && !matches!(t[*i], ',' | '{' | '}' | ' ' | '\r' | '\n' | '\t') {
            *i += 1;
        }
        if *i == k {
            bail!("brace: unexpected character at {k}");
        }
        Ok(B::T(t[k..*i].iter().collect()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let v = br!["1", s("a\"b"), br!["0", "x"], "2"];
        assert_eq!(write(&v), "{1,\"a\"\"b\",\r\n{0,x},2}");
        assert_eq!(parse(&write(&v)).unwrap(), v);
    }

    #[test]
    fn bytes_parser_matches_char_parser() {
        let cases = [
            "{1,\"a\"\"b\",\r\n{0,x},2}",
            "\u{feff}{3,{1,0,abc},\"Имя\",{1,\"ru\",\"Синоним, «с запятой»\"},\"\"}",
            "{ {#base64:QUJD\r\nREVG}, {#base64:}, тест_Ёж, -1.5e3, {}, {,}, \"\"\"\" }",
            "{{#base64:QU\tJD\x0b\x0cRE VG\u{a0}x}}",
            "{1,{2,{3,{4,\"глубоко\"}}}}",
            // errors: the same message, positions in characters
            "{1,2",
            "{\"открыт",
            "{1,2} хвост",
            "{1;2}",
            "{#base64:QUJD",
            "",
            "}",
        ];
        for c in cases {
            let (a, b) = (parse(c), parse_chars(c));
            match (&a, &b) {
                (Ok(x), Ok(y)) => assert_eq!(x, y, "{c:?}"),
                (Err(x), Err(y)) => assert_eq!(x.to_string(), y.to_string(), "{c:?}"),
                _ => panic!("{c:?}: {a:?} vs {b:?}"),
            }
        }
    }

    #[test]
    fn deep_nesting_is_an_error_not_a_crash() {
        let deep = format!("{}{}", "{".repeat(MAX_DEPTH + 5), "}".repeat(MAX_DEPTH + 5));
        assert!(parse(&deep).unwrap_err().to_string().contains("nesting deeper"));
        let ok = format!("{}{}", "{".repeat(100), "}".repeat(100));
        assert!(parse(&ok).is_ok());
    }

    #[test]
    fn brace_macro() {
        let id = "abc";
        let none: Option<B> = None;
        let v = brace! {27, {2, id, "a\"b"}, -3, none => {3, 0, 0}, Some(B::from("x")) => {0},};
        assert_eq!(write_compact(&v), "{27,{2,abc,\"a\"\"b\"},-3,{3,0,0},x}");
        assert_eq!(brace! {}, br![]);
        let xs = vec!["a", "b"];
        assert_eq!(write_compact(&brace! {1, ..xs.clone(), 2}), "{1,a,b,2}");
        assert_eq!(write_compact(&B::counted(xs.clone())), "{2,a,b}");
        let v = brace! {4, count! { for x in (xs.iter().copied()) { {x, 0} } }, for x in xs { x }};
        assert_eq!(write_compact(&v), "{4,{2,{a,0},{b,0}},a,b}");
    }
}
