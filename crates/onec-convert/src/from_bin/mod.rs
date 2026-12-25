//! Binary → XML dump: what a .epf/.erf (later .cfe/.cf) holds, written as the Designer's XML export,
//! without the platform. Ported from v8conv (MIT, web/v8-export.js and friends): the brace records are
//! read with [`at!`], written with [`Xml`], and the platform's codes are tables made by [`codes!`].
pub mod cf;
pub mod chart;
pub mod dcs;
pub mod form;
pub mod html;
pub mod mxl;
pub mod planner;
pub mod external;
pub mod types;

use crate::to_bin::brace::B;

/// A path into a brace record: `at!(v; 3, 1, 2)` is `v[3][1][2]`, `None` when any step is missing.
#[macro_export]
macro_rules! at {
    ($v:expr; $($i:expr),+ $(,)?) => {{
        let r: Option<&$crate::to_bin::brace::B> = Some(&$v);
        $( let r = r.and_then(|x| x.list()).and_then(|l| l.get($i)); )+
        r
    }};
}

/// A table of the platform's codes: `codes!(CHECKING: "0" => "DontCheck", "1" => "ShowError")` makes
/// `fn checking(code) -> Option<&'static str>`, a match the compiler turns into a jump table.
#[macro_export]
macro_rules! codes {
    ($vis:vis fn $name:ident: $($k:literal => $v:literal),+ $(,)?) => {
        $vis fn $name(code: &str) -> Option<&'static str> {
            match code { $($k => Some($v),)+ _ => None }
        }
    };
}

/// Reading a brace value.
pub trait Val {
    /// The text of a `"string"` (empty for anything else).
    fn s(&self) -> &str;
    /// A raw token (`1`, an id), empty for anything else.
    fn t(&self) -> &str;
    /// Is it the string `"x"`?
    fn is_s(&self) -> bool;
    fn items(&self) -> &[B];
}
impl Val for B {
    fn s(&self) -> &str {
        match self {
            B::S(s) => s,
            _ => "",
        }
    }
    fn t(&self) -> &str {
        match self {
            B::T(s) => s,
            _ => "",
        }
    }
    fn is_s(&self) -> bool {
        matches!(self, B::S(_))
    }
    fn items(&self) -> &[B] {
        self.list().map_or(&[], |v| v.as_slice())
    }
}
/// Reading an optional brace value (a step of [`at!`] that may be missing): empty when absent.
#[allow(clippy::wrong_self_convention)] // `self` is an `Option<&B>`: Copy, taken by value
pub trait OptVal<'a> {
    fn s(self) -> &'a str;
    fn t(self) -> &'a str;
    fn is_s(self) -> bool;
    fn items(self) -> &'a [B];
}
impl<'a> OptVal<'a> for Option<&'a B> {
    fn s(self) -> &'a str {
        self.map_or("", |b| b.s())
    }
    fn t(self) -> &'a str {
        self.map_or("", |b| b.t())
    }
    fn is_s(self) -> bool {
        self.is_some_and(|b| b.is_s())
    }
    fn items(self) -> &'a [B] {
        self.map_or(&[], |b| b.items())
    }
}

/// `{N,"lang","text",...}` → [(lang, text)].
pub fn local_string(v: Option<&B>) -> Vec<(String, String)> {
    let l = v.items();
    let mut out = Vec::new();
    let mut k = 1;
    while k + 1 < l.len() {
        out.push((l[k].s().to_string(), l[k + 1].s().to_string()));
        k += 2;
    }
    out
}

/// The name block `{3,{1,0,id},"Name",{synonym},"comment",...}`.
pub struct NameBlock {
    pub id: String,
    pub name: String,
    pub synonym: Vec<(String, String)>,
    pub comment: String,
}
pub fn name_block(v: Option<&B>) -> NameBlock {
    let v = v.cloned().unwrap_or_default();
    NameBlock {
        id: at!(v; 1, 2).t().to_string(),
        name: at!(v; 2).s().to_string(),
        synonym: local_string(at!(v; 3)),
        comment: at!(v; 4).s().to_string(),
    }
}

pub const BOM: &str = "\u{feff}";
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
pub fn esc_attr(s: &str) -> String {
    esc(s).replace('"', "&quot;")
}
/// BOM, the XML declaration and the body, as ibcmd writes it.
pub fn document(body: &str) -> String {
    format!("{BOM}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n{body}")
}

/// Lines with tab indents, as ibcmd writes them: `open`/`close` pair up, `leaf` is one line.
#[derive(Default)]
pub struct Xml {
    pub lines: Vec<String>,
    pub depth: usize,
}
impl Xml {
    pub fn new(depth: usize) -> Self {
        Xml { lines: Vec::new(), depth }
    }
    pub fn pad(&self) -> String {
        "\t".repeat(self.depth)
    }
    fn attrs(a: &[(&str, &str)]) -> String {
        a.iter().map(|(k, v)| format!(" {k}=\"{}\"", esc_attr(v))).collect()
    }
    pub fn open(&mut self, tag: &str, a: &[(&str, &str)]) -> &mut Self {
        self.lines.push(format!("{}<{tag}{}>", self.pad(), Self::attrs(a)));
        self.depth += 1;
        self
    }
    pub fn close(&mut self, tag: &str) -> &mut Self {
        self.depth -= 1;
        self.lines.push(format!("{}</{tag}>", self.pad()));
        self
    }
    /// `<tag>text</tag>`, or `<tag/>` when empty.
    pub fn leaf(&mut self, tag: &str, text: &str) -> &mut Self {
        self.leaf_a(tag, text, &[])
    }
    pub fn leaf_a(&mut self, tag: &str, text: &str, a: &[(&str, &str)]) -> &mut Self {
        let line = if text.is_empty() {
            format!("{}<{tag}{}/>", self.pad(), Self::attrs(a))
        } else {
            format!("{}<{tag}{}>{}</{tag}>", self.pad(), Self::attrs(a), esc(text))
        };
        self.lines.push(line);
        self
    }
    pub fn raw(&mut self, line: &str) -> &mut Self {
        self.lines.push(format!("{}{line}", self.pad()));
        self
    }
    /// A multilingual string: `<Tag/>` when empty.
    pub fn local(&mut self, tag: &str, items: &[(String, String)]) -> &mut Self {
        if items.is_empty() {
            return self.leaf(tag, "");
        }
        self.open(tag, &[]);
        for (lang, text) in items {
            self.open("v8:item", &[]).leaf("v8:lang", lang).leaf("v8:content", text).close("v8:item");
        }
        self.close(tag)
    }
    pub fn bool(&mut self, tag: &str, v: bool) -> &mut Self {
        self.leaf(tag, if v { "true" } else { "false" })
    }
    pub fn text(&self) -> String {
        self.lines.join("\r\n")
    }
}

/// Text from bytes, without a BOM.
pub fn utf8(b: &[u8]) -> String {
    let b = b.strip_prefix("\u{feff}".as_bytes()).unwrap_or(b);
    // one copy (valid UTF-8 is the usual case), not lossy-then-copy-again
    // the SIMD check of from_utf8 first; the lossy decoder (much slower) only for broken text
    match std::str::from_utf8(b) {
        Ok(s) => s.to_owned(),
        Err(_) => String::from_utf8_lossy(b).into_owned(),
    }
}

pub fn b64(s: &str) -> Vec<u8> {
    use base64::Engine;
    let e = &base64::engine::general_purpose::STANDARD;
    // ASCII without spaces (the usual case: `parse` already dropped them): decode as is, no copy
    if !s.bytes().any(|x| x.is_ascii_whitespace() || x == 0x0b || x >= 0x80) {
        return e.decode(s).unwrap_or_default();
    }
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    e.decode(clean).unwrap_or_default()
}

/// The first `{#base64:…}` of a brace document, decoded, straight from its bytes: what `find(parse(utf8(bytes)))` then
/// `b64` gave, without the text copy and the tree (a binary template of 100 MB took four copies of itself, ST-38c).
/// `None` when the document has no such value outside strings or its body is not ASCII: the caller then parses.
pub fn first_base64(bytes: &[u8]) -> Option<Vec<u8>> {
    use base64::Engine;
    const OPEN: &[u8] = b"{#base64:";
    let mut in_str = false;
    let mut i = 0;
    let start = loop {
        let c = *bytes.get(i)?;
        if c == b'"' {
            in_str = !in_str; // "" inside a string toggles twice
        } else if !in_str && c == b'{' && bytes[i..].starts_with(OPEN) {
            break i + OPEN.len();
        }
        i += 1;
    };
    let close = start + bytes[start..].iter().position(|&c| c == b'}')?;
    let body = &bytes[start..close];
    if !body.is_ascii() {
        return None;
    }
    let e = &base64::engine::general_purpose::STANDARD;
    let blank = |x: u8| x.is_ascii_whitespace() || x == 0x0b;
    Some(if body.iter().any(|&x| blank(x)) {
        let clean: Vec<u8> = body.iter().copied().filter(|&x| !blank(x)).collect();
        e.decode(clean).unwrap_or_default()
    } else {
        e.decode(body).unwrap_or_default()
    })
}

/// A regex built from a runtime pattern, compiled once per pattern.
pub fn dyn_re(pat: &str) -> Result<regex::Regex, regex::Error> {
    thread_local! {
        static CACHE: std::cell::RefCell<std::collections::HashMap<String, regex::Regex>> = Default::default();
    }
    CACHE.with(|c| {
        if let Some(r) = c.borrow().get(pat) {
            return Ok(r.clone());
        }
        let r = regex::Regex::new(pat)?;
        let mut c = c.borrow_mut();
        // many patterns are made of a query's own names: kept without a bound, the regexes of a large configuration
        // took hundreds of MB a thread (ST-38)
        if c.len() >= 512 {
            c.clear();
        }
        c.insert(pat.to_string(), r.clone());
        Ok(r)
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn first_base64_is_what_the_tree_gave() {
        for doc in [
            &b"{\"#\",87126200-3e98-44e0-b931-ccb1d7edc497,\r\n{1,\r\n{#base64:QUJD\r\nREVG}\r\n}\r\n}"[..],
            b"{\"{#base64:WFla}\",{#base64:QUJD}}",
            b"{\"a\"\"b\",{#base64:}}",
        ] {
            let old = {
                fn find(b: &crate::to_bin::brace::B) -> Option<&str> {
                    match b {
                        crate::to_bin::brace::B::B64(s) => Some(s),
                        crate::to_bin::brace::B::L(l) => l.iter().find_map(find),
                        _ => None,
                    }
                }
                crate::to_bin::brace::parse(&utf8(doc)).ok().as_ref().and_then(|v| find(v).map(b64))
            };
            assert_eq!(first_base64(doc), old, "{}", String::from_utf8_lossy(doc));
        }
        assert_eq!(first_base64(b"{1,{2}}"), None);
    }
    use super::*;
    use crate::to_bin::brace::parse;

    codes!(fn checking: "0" => "DontCheck", "1" => "ShowError");

    #[test]
    fn utf8_and_b64_keep_their_results() {
        assert_eq!(utf8("\u{feff}Тест".as_bytes()), "Тест");
        assert_eq!(utf8(b"ab\xffc"), "ab\u{fffd}c");
        assert_eq!(utf8("\u{feff}\u{feff}x".as_bytes()), "\u{feff}x");
        assert_eq!(b64("QUJD"), b"ABC");
        assert_eq!(b64("QU\r\nJ D\x0b"), b"ABC");
        assert_eq!(b64("QU\u{a0}JD"), b"ABC");
        assert!(b64("QU*JD").is_empty());
    }

    #[test]
    fn paths_and_codes() {
        let v = parse(r#"{3,{1,0,abc},"Имя",{1,"ru","Синоним"},""}"#).unwrap();
        assert_eq!(at!(v; 1, 2).t(), "abc");
        let h = name_block(Some(&v));
        assert_eq!((h.id.as_str(), h.name.as_str()), ("abc", "Имя"));
        assert_eq!(h.synonym, vec![("ru".to_string(), "Синоним".to_string())]);
        assert!(at!(v; 9, 1).is_none());
        assert_eq!(checking("1"), Some("ShowError"));
        assert_eq!(checking("7"), None);
    }

    #[test]
    fn xml_lines() {
        let mut x = Xml::new(0);
        x.open("A", &[("uuid", "1")]).leaf("B", "").leaf("C", "a<b").local("S", &[]).close("A");
        assert_eq!(x.text(), "<A uuid=\"1\">\r\n\t<B/>\r\n\t<C>a&lt;b</C>\r\n\t<S/>\r\n</A>");
    }
}
