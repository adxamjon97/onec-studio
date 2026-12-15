//! Faithful port of tools/v8-xml.mjs parseXml (namespaces resolved, entities decoded) + shape helpers.
use anyhow::{bail, Result};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct Attr {
    pub name: String,
    pub local: String,
    pub ns: String,
    pub value: String,
}

#[derive(Debug, Clone, Default)]
pub struct Element {
    pub name: String,
    pub prefix: String,
    pub local: String,
    pub ns: String,
    pub attrs: Vec<Attr>,
    pub children: Vec<Element>,
    pub text: String,
    pub nsmap: Arc<HashMap<String, String>>,
    pub self_closed: bool,
}

fn decode(s: &str) -> Result<String> {
    if !s.contains('&') {
        return Ok(s.to_string());
    }
    let mut o = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        o.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        let Some(semi) = rest.find(';') else {
            bail!("invalid entity reference")
        };
        let ent = &rest[..semi];
        let ch = match ent {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            "apos" => '\'',
            _ if ent.starts_with("#x")
                && ent.len() > 2
                && ent[2..].chars().all(|c| c.is_ascii_hexdigit()) =>
            {
                char_ref(u32::from_str_radix(&ent[2..], 16).unwrap_or(0))?
            }
            _ if ent.starts_with('#')
                && ent.len() > 1
                && ent[1..].chars().all(|c| c.is_ascii_digit()) =>
            {
                char_ref(ent[1..].parse().unwrap_or(0))?
            }
            _ => bail!("invalid entity reference"),
        };
        o.push(ch);
        rest = &rest[semi + 1..];
    }
    o.push_str(rest);
    Ok(o)
}
fn char_ref(code: u32) -> Result<char> {
    if code == 9
        || code == 10
        || code == 13
        || (0x20..=0xd7ff).contains(&code)
        || (0xe000..=0xfffd).contains(&code)
        || (0x10000..=0x10ffff).contains(&code)
    {
        return Ok(char::from_u32(code).unwrap());
    }
    bail!("invalid character reference")
}

fn resolve(nsmap: &HashMap<String, String>, qn: &str, is_attr: bool) -> (String, String, String) {
    let (prefix, local) = match qn.find(':') {
        Some(i) => (&qn[..i], &qn[i + 1..]),
        None => ("", qn),
    };
    if is_attr && prefix.is_empty() {
        return (String::new(), local.into(), String::new());
    }
    let ns = nsmap.get(prefix).cloned().unwrap_or_else(|| {
        if prefix.is_empty() {
            String::new()
        } else {
            format!("?{prefix}")
        }
    });
    (prefix.into(), local.into(), ns)
}

/// Parses an XML document; returns the document element.
pub fn parse(src: &str) -> Result<Element> {
    parse_impl(src, false)
}
/// As `parse`, the namespace declarations kept among the attributes too, in their order (the form builder writes them back).
pub fn parse_with_xmlns(src: &str) -> Result<Element> {
    parse_impl(src, true)
}
fn parse_impl(src: &str, keep_xmlns: bool) -> Result<Element> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let b = src.as_bytes();
    let mut root_map = HashMap::new();
    root_map.insert(
        "xml".to_string(),
        "http://www.w3.org/XML/1998/namespace".to_string(),
    );
    let mut stack: Vec<Element> = vec![Element {
        nsmap: Arc::new(root_map),
        ..Default::default()
    }];
    let mut pos = 0usize;
    let mut line = 1usize;
    macro_rules! fail { ($($t:tt)*) => { bail!("XML: {} at line {}", format!($($t)*), line) } }
    let count_nl = |from: usize, to: usize| b[from..to].iter().filter(|&&c| c == b'\n').count();
    while pos < b.len() {
        let lt = src[pos..].find('<').map(|i| i + pos);
        if lt != Some(pos) {
            let end = lt.unwrap_or(b.len());
            let text = &src[pos..end];
            if stack.len() == 1 {
                if text
                    .bytes()
                    .any(|c| !matches!(c, b'\t' | b'\r' | b'\n' | b' '))
                {
                    fail!("text outside the document element");
                }
            } else {
                let d = decode(text).map_err(|e| anyhow::anyhow!("XML: {e} at line {line}"))?;
                stack.last_mut().unwrap().text.push_str(&d);
            }
            line += count_nl(pos, end);
            pos = end;
            if lt.is_none() {
                break;
            }
        }
        let r = &src[pos..];
        let skip = |marker: &str, start: usize, what: &str| -> Result<usize> {
            match src[start..].find(marker) {
                Some(i) => Ok(start + i),
                None => bail!("XML: unterminated {what} at line {line}"),
            }
        };
        if r.starts_with("<!--") {
            let e = skip("-->", pos + 4, "comment")? + 3;
            line += count_nl(pos, e);
            pos = e;
            continue;
        }
        if r.starts_with("<![CDATA[") {
            if stack.len() == 1 {
                fail!("CDATA outside the document element");
            }
            let e = skip("]]>", pos + 9, "CDATA section")?;
            let t = src[pos + 9..e].to_string();
            stack.last_mut().unwrap().text.push_str(&t);
            line += count_nl(pos, e + 3);
            pos = e + 3;
            continue;
        }
        if r.starts_with("<?") {
            let e = skip("?>", pos + 2, "processing instruction")? + 2;
            line += count_nl(pos, e);
            pos = e;
            continue;
        }
        if r.starts_with("<!") {
            fail!("unsupported markup declaration");
        }
        if r.starts_with("</") {
            let mut i = pos + 2;
            while i < b.len() && !matches!(b[i], b' ' | b'\t' | b'\r' | b'\n' | b'<' | b'>' | b'/')
            {
                i += 1;
            }
            let name = &src[pos + 2..i];
            while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\r' | b'\n') {
                i += 1;
            }
            if name.is_empty() || b.get(i) != Some(&b'>') {
                fail!("bad closing tag");
            }
            if stack.len() == 1 {
                fail!("unexpected closing tag </{name}>");
            }
            if stack.last().unwrap().name != name {
                fail!("expected </{}>, got </{name}>", stack.last().unwrap().name);
            }
            let el = stack.pop().unwrap();
            stack.last_mut().unwrap().children.push(el);
            line += count_nl(pos, i + 1);
            pos = i + 1;
            continue;
        }
        // open tag
        let mut i = pos + 1;
        while i < b.len()
            && !matches!(
                b[i],
                b' ' | b'\t' | b'\r' | b'\n' | b'<' | b'>' | b'/' | b'=' | b'!' | b'?'
            )
        {
            i += 1;
        }
        let name = &src[pos + 1..i];
        if name.is_empty() {
            fail!("bad tag");
        }
        let mut raw: Vec<(String, String)> = Vec::new();
        loop {
            let ws0 = i;
            while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\r' | b'\n') {
                i += 1;
            }
            if i >= b.len() {
                fail!("bad tag");
            }
            if b[i] == b'>' || b[i] == b'/' {
                break;
            }
            if i == ws0 {
                fail!("bad tag");
            }
            let ns = i;
            while i < b.len() && !matches!(b[i], b' ' | b'\t' | b'\r' | b'\n' | b'<' | b'>' | b'=')
            {
                i += 1;
            }
            let an = &src[ns..i];
            while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\r' | b'\n') {
                i += 1;
            }
            if b.get(i) != Some(&b'=') {
                fail!("bad tag");
            }
            i += 1;
            while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\r' | b'\n') {
                i += 1;
            }
            let q = *b.get(i).unwrap_or(&0);
            if q != b'"' && q != b'\'' {
                fail!("bad tag");
            }
            let Some(e) = src[i + 1..].find(q as char).map(|e| e + i + 1) else {
                fail!("bad tag")
            };
            let v = &src[i + 1..e];
            if v.contains('<') {
                fail!("bad tag");
            }
            if raw.iter().any(|(k, _)| k == an) {
                fail!("duplicate attribute {an}");
            }
            raw.push((
                an.to_string(),
                decode(v).map_err(|e| anyhow::anyhow!("XML: {e} at line {line}"))?,
            ));
            i = e + 1;
        }
        let self_closed = b[i] == b'/';
        if self_closed {
            i += 1;
            if b.get(i) != Some(&b'>') {
                fail!("bad tag");
            }
        }
        i += 1;
        if stack.len() == 1 && !stack[0].children.is_empty() {
            fail!("multiple document elements");
        }
        let parent_map = stack.last().unwrap().nsmap.clone();
        let mut map: Option<HashMap<String, String>> = None;
        let mut plain = Vec::new();
        for (k, v) in raw {
            if k == "xmlns" {
                if keep_xmlns {
                    plain.push((k.clone(), v.clone()));
                }
                map.get_or_insert_with(|| (*parent_map).clone())
                    .insert(String::new(), v);
            } else if let Some(p) = k.strip_prefix("xmlns:") {
                if keep_xmlns {
                    plain.push((k.clone(), v.clone()));
                }
                map.get_or_insert_with(|| (*parent_map).clone())
                    .insert(p.to_string(), v);
            } else {
                plain.push((k, v));
            }
        }
        let nsmap = map.map(Arc::new).unwrap_or(parent_map);
        let (prefix, local, ns) = resolve(&nsmap, name, false);
        let attrs = plain
            .into_iter()
            .map(|(n, v)| {
                let (_, l, s) = resolve(&nsmap, &n, true);
                Attr {
                    name: n,
                    local: l,
                    ns: s,
                    value: v,
                }
            })
            .collect();
        let el = Element {
            name: name.into(),
            prefix,
            local,
            ns,
            attrs,
            children: vec![],
            text: String::new(),
            nsmap,
            self_closed,
        };
        line += count_nl(pos, i);
        pos = i;
        if self_closed {
            stack.last_mut().unwrap().children.push(el);
        } else {
            stack.push(el);
        }
    }
    if stack.len() > 1 {
        bail!(
            "XML: unclosed tag <{}> at line {line}",
            stack.last().unwrap().name
        );
    }
    let mut root = stack.pop().unwrap();
    if root.children.is_empty() {
        bail!("XML: missing document element at line {line}");
    }
    Ok(root.children.remove(0))
}

impl Element {
    pub fn kid(&self, local: &str) -> Option<&Element> {
        self.children.iter().find(|c| c.local == local)
    }
    pub fn kids_named<'a>(&'a self, local: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
        self.children.iter().filter(move |c| c.local == local)
    }
    pub fn attr(&self, local: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|a| a.local == local)
            .map(|a| a.value.as_str())
    }
    pub fn kid_text(&self, local: &str) -> Option<&str> {
        self.kid(local).map(|k| k.text.as_str())
    }
    /// QName in a text/attribute value -> (ns, local) in this element's scope.
    pub fn qname(&self, v: &str) -> (String, String) {
        if let Some(r) = v.strip_prefix('{') {
            let e = r.find('}').unwrap_or(r.len());
            return (r[..e].into(), r[(e + 1).min(r.len())..].into());
        }
        match v.find(':') {
            None => (self.nsmap.get("").cloned().unwrap_or_default(), v.into()),
            Some(i) => (
                self.nsmap
                    .get(&v[..i])
                    .cloned()
                    .unwrap_or_else(|| format!("?{}", &v[..i])),
                v[i + 1..].into(),
            ),
        }
    }
}
