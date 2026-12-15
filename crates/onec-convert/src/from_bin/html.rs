//! A help page or an HTML template as the platform of 8.3 keeps it (port of v8-html-normalize.js).
//! A file of 8.2 keeps the editor's HTML as typed (`<HTML><HEAD>`, unquoted attributes, no end
//! tags of list items); 8.3 stores and exports the page its HTML parser read: names in lower case,
//! omitted end tags closed, whitespace between block elements dropped, empty elements as
//! `<meta ...></meta>`, behind the HTML 4.0 Transitional doctype.
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const DOCTYPE: &str = "<!DOCTYPE html PUBLIC \"-//W3C//DTD HTML 4.0 Transitional//EN\">";

fn set(s: &str) -> HashSet<&str> {
    s.split(' ').filter(|w| !w.is_empty()).collect()
}
static EMPTY: LazyLock<HashSet<&str>> = LazyLock::new(|| set("area base basefont br col frame hr img input isindex link meta param embed source track keygen"));
static ALLOW_PCDATA: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    set("a abbr acronym address applet b bdo big blockquote body button caption center cite code dd del dfn div dt em font form h1 h2 h3 h4 h5 h6 i iframe ins kbd label legend li map object p pre q s samp small span strike strong td th tt u var")
});
static HEAD_ONLY: LazyLock<HashSet<&str>> = LazyLock::new(|| set("script style meta link title base"));
static RAW_TEXT: LazyLock<HashSet<&str>> = LazyLock::new(|| set("script style"));
/// A new element closes these open ones.
static START_CLOSE: LazyLock<HashMap<&str, HashSet<&str>>> = LazyLock::new(|| {
    const FONTSTYLE: &str = "tt i b u s strike big small";
    let p_line = format!("p p head h1 h2 h3 h4 h5 h6 {FONTSTYLE}");
    let lines: Vec<&str> = vec![
        "form form p hr h1 h2 h3 h4 h5 h6 dl ul ol menu dir address pre listing xmp head",
        "head p", "title p", "body head style script title", "frameset head style script title",
        "li p h1 h2 h3 h4 h5 h6 dl address pre listing xmp head li", "hr p head",
        "h1 p head", "h2 p head", "h3 p head", "h4 p head", "h5 p head", "h6 p head",
        "dir p head", "address p head ul", "pre p head ul", "listing p head", "xmp p", "blockquote p head",
        "dl p dt menu dir address pre listing xmp head", "dt p menu dir address pre listing xmp head dd",
        "dd p menu dir address pre listing xmp head dt", "ul p head ol menu dir address pre listing xmp",
        "ol p head ul", "menu p head ul", "P_LINE", "div p head",
        "noscript script", "center font b i p head", "a a head", "caption p", "colgroup caption colgroup col p",
        "col caption col p", "table p head h1 h2 h3 h4 h5 h6 pre listing xmp a",
        "th th td p span font a b i u", "td th td p span font a b i u", "tr th td tr caption col colgroup p",
        "thead caption col colgroup", "tfoot th td tr caption col colgroup thead tbody p",
        "tbody th td tr caption col colgroup thead tfoot tbody p", "optgroup option", "option option",
        "fieldset legend p head h1 h2 h3 h4 h5 h6 pre listing xmp a",
        "tt head", "i head", "b head", "u head", "s head", "strike head", "big head", "small head",
        "em head", "strong head", "dfn head", "code head", "samp head", "kbd head", "var head", "cite head",
        "abbr head", "acronym head", "img head", "font head", "br head", "map head", "q head", "sub head",
        "sup head", "span head", "bdo head", "iframe head",
    ];
    let p_line: &'static str = Box::leak(p_line.into_boxed_str());
    let mut m = HashMap::new();
    for l in lines {
        let l = if l == "P_LINE" { p_line } else { l };
        let mut w = l.split(' ');
        let k = w.next().unwrap();
        m.insert(k, w.collect());
    }
    m
});
fn end_priority(n: &str) -> u32 {
    match n {
        "div" => 150,
        "td" | "th" => 160,
        "tr" => 170,
        "thead" | "tbody" | "tfoot" => 180,
        "table" => 190,
        "head" | "body" => 200,
        "html" => 220,
        _ => 100,
    }
}
static ENTITIES: LazyLock<HashMap<String, u32>> = LazyLock::new(|| {
    let mut e: HashMap<String, u32> = [("quot", 34), ("amp", 38), ("apos", 39), ("lt", 60), ("gt", 62)].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    let latin = "nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy reg macr deg plusmn sup2 sup3 acute micro para middot cedil sup1 ordm raquo frac14 frac12 frac34 iquest Agrave Aacute Acirc Atilde Auml Aring AElig Ccedil Egrave Eacute Ecirc Euml Igrave Iacute Icirc Iuml ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times Oslash Ugrave Uacute Ucirc Uuml Yacute THORN szlig agrave aacute acirc atilde auml aring aelig ccedil egrave eacute ecirc euml igrave iacute icirc iuml eth ntilde ograve oacute ocirc otilde ouml divide oslash ugrave uacute ucirc uuml yacute thorn yuml";
    for (i, n) in latin.split(' ').enumerate() {
        e.insert(n.into(), 160 + i as u32);
    }
    for (i, n) in "Alpha Beta Gamma Delta Epsilon Zeta Eta Theta Iota Kappa Lambda Mu Nu Xi Omicron Pi Rho".split(' ').enumerate() {
        e.insert(n.into(), 913 + i as u32);
        e.insert(n.to_lowercase(), 945 + i as u32);
    }
    for (i, n) in "Sigma Tau Upsilon Phi Chi Psi Omega".split(' ').enumerate() {
        e.insert(n.into(), 931 + i as u32);
        e.insert(n.to_lowercase(), 963 + i as u32);
    }
    e.insert("sigmaf".into(), 962);
    let more = "OElig 338 oelig 339 Scaron 352 scaron 353 Yuml 376 fnof 402 circ 710 tilde 732 thetasym 977 upsih 978 piv 982 ensp 8194 emsp 8195 thinsp 8201 zwnj 8204 zwj 8205 lrm 8206 rlm 8207 ndash 8211 mdash 8212 lsquo 8216 rsquo 8217 sbquo 8218 ldquo 8220 rdquo 8221 bdquo 8222 dagger 8224 Dagger 8225 bull 8226 hellip 8230 permil 8240 prime 8242 Prime 8243 lsaquo 8249 rsaquo 8250 oline 8254 frasl 8260 euro 8364 image 8465 weierp 8472 real 8476 trade 8482 alefsym 8501 larr 8592 uarr 8593 rarr 8594 darr 8595 harr 8596 crarr 8629 lArr 8656 uArr 8657 rArr 8658 dArr 8659 hArr 8660 forall 8704 part 8706 exist 8707 empty 8709 nabla 8711 isin 8712 notin 8713 ni 8715 prod 8719 sum 8721 minus 8722 lowast 8727 radic 8730 prop 8733 infin 8734 ang 8736 and 8743 or 8744 cap 8745 cup 8746 int 8747 there4 8756 sim 8764 cong 8773 asymp 8776 ne 8800 equiv 8801 le 8804 ge 8805 sub 8834 sup 8835 nsub 8836 sube 8838 supe 8839 oplus 8853 otimes 8855 perp 8869 sdot 8901 lceil 8968 rceil 8969 lfloor 8970 rfloor 8971 lang 9001 rang 9002 loz 9674 spades 9824 clubs 9827 hearts 9829 diams 9830";
    let w: Vec<&str> = more.split(' ').collect();
    for p in w.chunks(2) {
        e.insert(p[0].into(), p[1].parse().unwrap());
    }
    e
});

fn is_blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}
fn all_blank(s: &str) -> bool {
    s.chars().all(is_blank)
}

/// The order of namespace declarations: by prefix, the default namespace last.
fn ns_order(a: &str, b: &str) -> std::cmp::Ordering {
    let (x, y) = (a.get(6..).unwrap_or(""), b.get(6..).unwrap_or(""));
    if x.is_empty() != y.is_empty() {
        return if !x.is_empty() { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater };
    }
    x.cmp(y)
}
fn kept_ns(bom: bool, s: &str) -> Option<String> {
    let m = crate::re!(r#"^(<!DOCTYPE[^>]*><html)((?: xmlns(?::[\w.-]+)?="[^"]*")+)"#).captures(s)?;
    let after = &s[m.get(0).unwrap().end()..];
    if !after.starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/') {
        return None;
    }
    let decls: Vec<(String, String)> = crate::re!(r#" (xmlns(?::[\w.-]+)?)="[^"]*""#).captures_iter(&m[2]).map(|d| (d[1].to_string(), d[0].to_string())).collect();
    let mut sorted = decls.clone();
    sorted.sort_by(|a, b| ns_order(&a.0, &b.0));
    let text: String = sorted.iter().map(|d| d.1.as_str()).collect();
    if text == m[2] {
        return None;
    }
    Some(format!("{}{}{text}{after}", if bom { "\u{feff}" } else { "" }, &m[1]))
}

enum Node {
    Text(String),
    Comment(String),
    El(usize),
}
struct El {
    name: String,
    attrs: Vec<(String, Option<String>)>,
    children: Vec<Node>,
}

/// The page as the platform of 8.3 keeps it; None for a page kept so already.
pub fn normalize(page: &str) -> Option<String> {
    let bom = page.starts_with('\u{feff}');
    let s0 = if bom { &page[3..] } else { page };
    let native = crate::re!(r#"^<!DOCTYPE html PUBLIC "-//W3C//DTD HTML 4\.0 Transitional//EN">([ \t\r\n]*)"#).captures(s0).filter(|c| {
        let rest = &s0[c.get(0).unwrap().end()..];
        rest.starts_with("<html") && rest[5..].starts_with(|ch: char| ch.is_whitespace() || ch == '>')
    });
    if let Some(n) = &native {
        if n[1].is_empty() {
            return expand_native(bom, s0, page);
        }
    }
    if crate::re!(r"(?i)^\s*<!DOCTYPE html\s*>").is_match(s0) {
        return None;
    }
    let s: &str = match &native {
        Some(n) => &s0[n.get(0).unwrap().end()..],
        None => s0,
    };
    if crate::re!(r"(?i)^\s*<!DOCTYPE").is_match(s) {
        return Some(crate::re!(r"<(/?)([A-Za-z][A-Za-z0-9:]*)").replace_all(page, |c: &regex::Captures| format!("<{}{}", &c[1], c[2].to_lowercase())).into_owned());
    }
    Some(parse_and_serialize(bom, s))
}

fn expand_native(bom: bool, s: &str, page: &str) -> Option<String> {
    let ordered = kept_ns(bom, s).unwrap_or_else(|| page.to_string());
    let comment = crate::re!(r"^<!--[\s\S]*?(?:-->|$)");
    let doctype = crate::re!(r"(?i)^<!DOCTYPE[^>]*>");
    let tag_re = crate::re!(r#"(?i)^<(/?)([a-z][\w:-]*)((?:[^"'<>]|"[^"]*"|'[^']*')*)>"#);
    let mut raw_tag = String::new();
    let mut out = String::with_capacity(ordered.len());
    let mut i = 0;
    let src = ordered.as_str();
    while i < src.len() {
        let rest = &src[i..];
        if !rest.starts_with('<') {
            let end = rest.find('<').unwrap_or(rest.len());
            let t = &rest[..end];
            if raw_tag.is_empty() {
                out.push_str(&t.replace("&quot;", "\""));
            } else {
                out.push_str(t);
            }
            i += end;
            continue;
        }
        if let Some(m) = comment.find(rest).or_else(|| doctype.find(rest)) {
            out.push_str(m.as_str());
            i += m.end();
            continue;
        }
        let cap = tag_re.captures(rest).filter(|c| {
            let a = &c[3];
            a.is_empty() || a.starts_with(|ch: char| ch.is_whitespace()) || a == "/"
                || (a.starts_with('/') && false)
        });
        let Some(c) = cap else {
            out.push('<');
            i += 1;
            continue;
        };
        let tag = c.get(0).unwrap().as_str();
        i += tag.len();
        let end = !c[1].is_empty();
        let name = c[2].to_lowercase();
        if !raw_tag.is_empty() {
            if end && name == raw_tag {
                raw_tag.clear();
            }
            out.push_str(tag);
            continue;
        }
        if !end && !tag.ends_with("/>") && matches!(name.as_str(), "script" | "style" | "textarea" | "title") {
            raw_tag = name.clone();
        }
        if end || !EMPTY.contains(name.as_str()) || !tag.ends_with("/>") {
            out.push_str(tag);
            continue;
        }
        out.push_str(tag[..tag.len() - 2].trim_end());
        out.push('>');
        if name != "br" {
            out.push_str(&format!("</{name}>"));
        }
    }
    (out != page).then_some(out)
}

fn decode(s: &str) -> String {
    crate::re!(r"&(#[xX]?[0-9a-fA-F]+;?|[A-Za-z][A-Za-z0-9]*;?)")
        .replace_all(s, |c: &regex::Captures| {
            let all = c[0].to_string();
            let body = &c[1];
            if let Some(num) = body.strip_prefix('#') {
                let (hex, digits) = match num.strip_prefix(['x', 'X']) {
                    Some(d) => (true, d),
                    None => (false, num),
                };
                let digits = digits.strip_suffix(';').unwrap_or(digits);
                if digits.is_empty() || (!hex && digits.bytes().any(|b| b.is_ascii_alphabetic())) {
                    return all;
                }
                return match u32::from_str_radix(digits, if hex { 16 } else { 10 }).ok().filter(|v| *v > 0 && *v < 0x110000).and_then(char::from_u32) {
                    Some(ch) => ch.to_string(),
                    None => all,
                };
            }
            let semi = body.ends_with(';');
            let name = if semi { &body[..body.len() - 1] } else { body };
            if semi {
                if let Some(ch) = ENTITIES.get(name).and_then(|v| char::from_u32(*v)) {
                    return ch.to_string();
                }
            }
            format!("&{name}{}", if semi { ";" } else { "" })
        })
        .into_owned()
}

struct Parser {
    els: Vec<El>,
    doc: Vec<Node>,
    stack: Vec<usize>,
    had_head: bool,
    had_body: bool,
}
impl Parser {
    fn cur_name(&self) -> Option<&str> {
        self.stack.last().map(|&i| self.els[i].name.as_str())
    }
    fn children(&mut self) -> &mut Vec<Node> {
        match self.stack.last() {
            Some(&i) => &mut self.els[i].children,
            None => &mut self.doc,
        }
    }
    fn push(&mut self, name: &str, attrs: Vec<(String, Option<String>)>) {
        let i = self.els.len();
        self.els.push(El { name: name.into(), attrs, children: Vec::new() });
        self.children().push(Node::El(i));
        self.stack.push(i);
        if name == "head" {
            self.had_head = true;
        }
        if name == "body" {
            self.had_body = true;
        }
    }
    fn auto_close(&mut self, name: &str) {
        while let Some(cur) = self.cur_name() {
            if START_CLOSE.get(name).is_some_and(|s| s.contains(cur)) {
                self.stack.pop();
            } else {
                break;
            }
        }
    }
    fn check_implied(&mut self, name: &str) {
        if name == "html" {
            return;
        }
        if self.stack.is_empty() {
            self.push("html", Vec::new());
        }
        if name == "body" || name == "head" {
            return;
        }
        if self.stack.len() <= 1 && HEAD_ONLY.contains(name) {
            if !self.had_head {
                self.push("head", Vec::new());
            }
            return;
        }
        if matches!(name, "noframes" | "frame" | "frameset") || self.had_body {
            return;
        }
        if self.stack.iter().any(|&i| matches!(self.els[i].name.as_str(), "body" | "head")) {
            return;
        }
        self.push("body", Vec::new());
    }
    fn check_paragraph(&mut self) {
        if matches!(self.cur_name(), None | Some("html" | "head")) {
            self.auto_close("p");
            self.check_implied("p");
            self.push("p", Vec::new());
        }
    }
    fn text(&mut self, t: &str) {
        let list = self.children();
        if let Some(Node::Text(last)) = list.last_mut() {
            last.push_str(t);
        } else {
            list.push(Node::Text(t.into()));
        }
    }
    fn blanks_dropped(&self, t: &str, next_tag: bool) -> bool {
        if !all_blank(t) {
            return false;
        }
        if !next_tag {
            return true;
        }
        let name = match self.cur_name() {
            None | Some("html" | "head") => return true,
            Some(n) => n,
        };
        let c = &self.els[*self.stack.last().unwrap()];
        let last = c.children.iter().rev().find(|n| !matches!(n, Node::Comment(_)));
        match last {
            None => !ALLOW_PCDATA.contains(name),
            Some(Node::Text(_)) => false,
            Some(Node::El(i)) => !ALLOW_PCDATA.contains(self.els[*i].name.as_str()),
            Some(Node::Comment(_)) => unreachable!(),
        }
    }
}

fn parse_and_serialize(bom: bool, s: &str) -> String {
    let ch: Vec<char> = s.chars().collect();
    let n = ch.len();
    let slice = |a: usize, b: usize| -> String { ch[a.min(n)..b.min(n)].iter().collect() };
    let find = |from: usize, pat: &str| -> Option<usize> {
        let p: Vec<char> = pat.chars().collect();
        (from..n).find(|&k| k + p.len() <= n && ch[k..k + p.len()] == p[..])
    };
    let mut p = Parser { els: Vec::new(), doc: Vec::new(), stack: Vec::new(), had_head: false, had_body: false };
    let name_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, ':' | '_' | '.' | '-');
    let mut i = 0;
    while i < n {
        let c = ch[i];
        if c == '<' && slice(i, i + 4) == "<!--" {
            let end = find(i + 4, "-->").unwrap_or(n);
            let t = slice(i + 4, end);
            p.children().push(Node::Comment(t));
            i = end + 3;
            continue;
        }
        if c == '<' && matches!(ch.get(i + 1), Some('!' | '?')) {
            i = find(i, ">").map_or(n, |g| g + 1);
            continue;
        }
        if c == '<' && ch.get(i + 1) == Some(&'/') {
            let head = slice(i, i + 200);
            let Some(m) = crate::re!(r"^</([A-Za-z][A-Za-z0-9:_.-]*)[^>]*>?").captures(&head) else {
                p.text("</");
                i += 2;
                continue;
            };
            i += m[0].chars().count();
            let en = m[1].to_lowercase();
            let Some(at) = p.stack.iter().rposition(|&k| p.els[k].name == en) else { continue };
            let pr = end_priority(&en);
            if p.stack[at + 1..].iter().any(|&k| end_priority(&p.els[k].name) > pr) {
                continue;
            }
            p.stack.truncate(at);
            continue;
        }
        if c == '<' && ch.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic()) {
            let mut j = i + 1;
            let mut nm = String::new();
            while j < n && name_char(ch[j]) {
                nm.push(ch[j]);
                j += 1;
            }
            let name = nm.to_lowercase();
            let mut attrs: Vec<(String, Option<String>)> = Vec::new();
            let mut self_closed = false;
            loop {
                while j < n && is_blank(ch[j]) {
                    j += 1;
                }
                if j >= n {
                    break;
                }
                if ch[j] == '>' {
                    j += 1;
                    break;
                }
                if ch[j] == '/' && ch.get(j + 1) == Some(&'>') {
                    self_closed = true;
                    j += 2;
                    break;
                }
                if !(ch[j].is_ascii_alphabetic() || ch[j] == '_' || ch[j] == ':') {
                    while j < n && !is_blank(ch[j]) && ch[j] != '>' && !(ch[j] == '/' && ch.get(j + 1) == Some(&'>')) {
                        j += 1;
                    }
                    continue;
                }
                let mut an = String::new();
                while j < n && !is_blank(ch[j]) && ch[j] != '=' && ch[j] != '>' && !(ch[j] == '/' && ch.get(j + 1) == Some(&'>')) {
                    an.push(ch[j]);
                    j += 1;
                }
                if an.is_empty() {
                    j += 1;
                    continue;
                }
                while j < n && is_blank(ch[j]) {
                    j += 1;
                }
                let mut val = None;
                if ch.get(j) == Some(&'=') {
                    j += 1;
                    while j < n && is_blank(ch[j]) {
                        j += 1;
                    }
                    if matches!(ch.get(j), Some('"' | '\'')) {
                        let q = ch[j];
                        let e2 = (j + 1..n).find(|&k| ch[k] == q).unwrap_or(n);
                        val = Some(decode(&slice(j + 1, e2)));
                        j = e2 + 1;
                    } else {
                        let v0 = j;
                        while j < n && !is_blank(ch[j]) && ch[j] != '>' {
                            j += 1;
                        }
                        val = Some(decode(&slice(v0, j)));
                    }
                }
                let an = an.to_lowercase();
                if !attrs.iter().any(|a| a.0 == an) {
                    attrs.push((an, val));
                }
            }
            i = j;
            if name == "html" && !p.stack.is_empty() {
                continue;
            }
            if name == "head" && (p.stack.len() != 1 || p.had_head) {
                continue;
            }
            if name == "body" && p.had_body {
                continue;
            }
            p.auto_close(&name);
            p.check_implied(&name);
            p.push(&name, attrs);
            if EMPTY.contains(name.as_str()) || self_closed {
                p.stack.pop();
                continue;
            }
            if RAW_TEXT.contains(name.as_str()) {
                let rest = slice(i, n);
                let re = crate::from_bin::dyn_re(&format!(r"(?i)</{}\s*>", regex::escape(&name))).unwrap();
                let (stop, len) = match re.find(&rest) {
                    Some(m) => (rest[..m.start()].chars().count(), m.as_str().chars().count()),
                    None => (rest.chars().count(), 0),
                };
                if stop > 0 {
                    let t = slice(i, i + stop);
                    p.text(&t);
                }
                i += stop + len;
                p.stack.pop();
            }
            continue;
        }
        let lt = (if c == '<' { i + 1 } else { i }..n).find(|&k| ch[k] == '<').unwrap_or(n);
        let chunk = slice(i, lt);
        i = lt;
        if p.blanks_dropped(&chunk, i < n) {
            continue;
        }
        if !all_blank(&chunk) {
            p.check_paragraph();
        } else if p.cur_name().is_none() {
            continue;
        }
        p.text(&decode(&chunk));
    }
    let mut out = String::new();
    if bom {
        out.push('\u{feff}');
    }
    out.push_str(DOCTYPE);
    for node in &p.doc {
        serialize(&p.els, node, &mut out);
    }
    out
}

fn esc_text(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
fn esc_attr(t: &str) -> String {
    esc_text(t).replace('"', "&quot;").replace('\n', "&#10;").replace('\r', "&#13;").replace('\t', "&#9;")
}
fn serialize(els: &[El], node: &Node, out: &mut String) {
    match node {
        Node::Text(t) => out.push_str(&esc_text(t)),
        Node::Comment(c) => {
            out.push_str("<!--");
            out.push_str(c);
            out.push_str("-->");
        }
        Node::El(i) => {
            let el = &els[*i];
            out.push('<');
            out.push_str(&el.name);
            let is_ns = |a: &str| a == "xmlns" || a.starts_with("xmlns:");
            let mut ns: Vec<&(String, Option<String>)> = el.attrs.iter().filter(|a| is_ns(&a.0)).collect();
            ns.sort_by(|a, b| ns_order(&a.0, &b.0));
            for a in ns.into_iter().chain(el.attrs.iter().filter(|a| !is_ns(&a.0))) {
                out.push_str(&format!(" {}=\"{}\"", a.0, a.1.as_deref().map(esc_attr).unwrap_or_default()));
            }
            if el.name == "br" && el.children.is_empty() {
                out.push('>');
                return;
            }
            out.push('>');
            if RAW_TEXT.contains(el.name.as_str()) {
                for c in &el.children {
                    if let Node::Text(t) = c {
                        out.push_str(t);
                    }
                }
            } else {
                for c in &el.children {
                    serialize(els, c, out);
                }
            }
            out.push_str(&format!("</{}>", el.name));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn closes_list_items_and_lowercases() {
        let out = normalize("<HTML><HEAD><META http-equiv=Content-Type content=\"text/html\"></HEAD><BODY><UL><LI>a<LI>b</UL></BODY></HTML>").unwrap();
        assert_eq!(out, "<!DOCTYPE html PUBLIC \"-//W3C//DTD HTML 4.0 Transitional//EN\"><html><head><meta http-equiv=\"Content-Type\" content=\"text/html\"></meta></head><body><ul><li>a</li><li>b</li></ul></body></html>");
    }
    #[test]
    fn keeps_a_native_page() {
        let p = "<!DOCTYPE html PUBLIC \"-//W3C//DTD HTML 4.0 Transitional//EN\"><html><body>x</body></html>";
        assert_eq!(normalize(p), None);
    }
}
