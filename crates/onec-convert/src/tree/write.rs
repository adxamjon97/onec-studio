//! Port of tools/edt-xml/xml-write.mjs: output tree + EDT / Configurator serializers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct N {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<N>,
    pub text: Option<String>,
    /// A QName whose namespace gets a local declaration at write time (mdo-rev.mjs fixDynamicNames): (ns, local, prefix).
    pub dq: Option<(String, String, Option<String>)>,
}

pub fn el(
    name: impl Into<String>,
    attrs: Vec<(String, String)>,
    children: Vec<N>,
    text: Option<String>,
) -> N {
    N {
        name: name.into(),
        attrs,
        children,
        text,
        dq: None,
    }
}
/// Element with text.
pub fn tx(name: impl Into<String>, text: impl Into<String>) -> N {
    el(name, vec![], vec![], Some(text.into()))
}
/// Element with children.
pub fn ch(name: impl Into<String>, children: Vec<N>) -> N {
    el(name, vec![], children, None)
}
/// Empty (self-closing) element.
pub fn empty(name: impl Into<String>) -> N {
    el(name, vec![], vec![], None)
}
pub fn a(k: &str, v: impl Into<String>) -> (String, String) {
    (k.into(), v.into())
}

fn esc_text(s: &str) -> String {
    if !s.contains(['&', '<', '"', '\r', '\n']) {
        return s.into();
    }
    let s = s
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;");
    let mut o = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\r' => {
                if it.peek() == Some(&'\n') {
                    it.next();
                }
                o.push_str("\r\n");
            }
            '\n' => o.push_str("\r\n"),
            _ => o.push(c),
        }
    }
    o
}
fn esc_attr(s: &str) -> String {
    if !s.contains(['&', '<', '"', '\n', '\r', '\t']) {
        return s.into();
    }
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
        .replace('\n', "&#xA;")
        .replace('\r', "&#xD;")
        .replace('\t', "&#x9;")
}

fn write(n: &N, indent: &str, unit: &str, out: &mut Vec<String>) {
    let attrs: String = n
        .attrs
        .iter()
        .map(|(k, v)| format!(" {k}=\"{}\"", esc_attr(v)))
        .collect();
    if n.children.is_empty() {
        out.push(match &n.text {
            None => format!("{indent}<{}{attrs}/>", n.name),
            Some(t) => format!("{indent}<{}{attrs}>{}</{}>", n.name, esc_text(t), n.name),
        });
        return;
    }
    out.push(format!("{indent}<{}{attrs}>", n.name));
    let inner = format!("{indent}{unit}");
    for c in &n.children {
        write(c, &inner, unit, out);
    }
    out.push(format!("{indent}</{}>", n.name));
}

pub fn serialize_edt(root: &N) -> Vec<u8> {
    let mut out = vec!["<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string()];
    write(root, "", "  ", &mut out);
    (out.join("\r\n") + "\r\n").into_bytes()
}

/// Eclipse's own files (`.project`): tab indent, CRLF, and an element without
/// text or children written as an open and a close tag on two lines.
pub fn serialize_eclipse(root: &N) -> Vec<u8> {
    fn go(n: &N, indent: &str, out: &mut Vec<String>) {
        let attrs: String = n
            .attrs
            .iter()
            .map(|(k, v)| format!(" {k}=\"{}\"", esc_attr(v)))
            .collect();
        match (&n.text, n.children.is_empty()) {
            (Some(t), true) => out.push(format!(
                "{indent}<{}{attrs}>{}</{}>",
                n.name,
                esc_text(t),
                n.name
            )),
            _ => {
                out.push(format!("{indent}<{}{attrs}>", n.name));
                let inner = format!("{indent}\t");
                for c in &n.children {
                    go(c, &inner, out);
                }
                out.push(format!("{indent}</{}>", n.name));
            }
        }
    }
    let mut out = vec!["<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string()];
    go(root, "", &mut out);
    (out.join("\r\n") + "\r\n").into_bytes()
}

pub fn serialize_xml(root: &N) -> Vec<u8> {
    let mut out = vec!["<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string()];
    write(root, "", "\t", &mut out);
    let mut v = crate::common::fs::BOM.to_vec();
    v.extend_from_slice(out.join("\r\n").as_bytes());
    v
}

// ---- Configurator serializer (rev-write.mjs serializeCfg): BOM, tab indent, CRLF between lines, no trailing line end.
fn cfg_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace("\r\n", "\n")
}
fn cfg_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
        .replace('>', "&gt;")
        .replace('\r', "&#xD;")
        .replace('\n', "&#xA;")
        .replace('\t', "&#x9;")
}
fn cfg_write(n: &N, indent: &str, out: &mut Vec<String>) {
    let attrs: String = n
        .attrs
        .iter()
        .map(|(k, v)| format!(" {k}=\"{}\"", cfg_attr(v)))
        .collect();
    if n.children.is_empty() {
        out.push(match &n.text {
            None => format!("{indent}<{}{attrs}/>", n.name),
            Some(t) => format!("{indent}<{}{attrs}>{}</{}>", n.name, cfg_text(t), n.name),
        });
        return;
    }
    out.push(format!("{indent}<{}{attrs}>", n.name));
    let inner = format!("{indent}\t");
    for c in &n.children {
        cfg_write(c, &inner, out);
    }
    out.push(format!("{indent}</{}>", n.name));
}
pub fn serialize_cfg(root: &mut N) -> Vec<u8> {
    if root.name == "MetaDataObject"
        && root
            .attrs
            .iter()
            .any(|(k, v)| k == "version" && v == "2.21")
        && !root.attrs.iter().any(|(k, _)| k == "xmlns:pal")
    {
        let i = root
            .attrs
            .iter()
            .position(|(k, _)| k == "xmlns:lf")
            .map(|i| i + 1)
            .unwrap_or(root.attrs.len().saturating_sub(1));
        root.attrs.insert(
            i,
            a("xmlns:pal", "http://v8.1c.ru/8.1/data/ui/colors/palette"),
        );
    }
    let mut out = vec!["<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string()];
    cfg_write(root, "", &mut out);
    let mut v = crate::common::fs::BOM.to_vec();
    v.extend_from_slice(out.join("\r\n").as_bytes());
    v
}

/// EDT lines of nodes that go into an already written document, starting at `indent`.
pub fn lines_edt(nodes: &[N], indent: &str) -> Vec<String> {
    let mut out = Vec::new();
    for n in nodes {
        write(n, indent, "  ", &mut out);
    }
    out
}
