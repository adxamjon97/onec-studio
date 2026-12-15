//! 1C "brace" text format: `{1,"text ""quoted""",{nested},uuid}`.
use anyhow::{bail, Result};

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    List(Vec<Node>),
    /// A quoted string, unescaped.
    Str(String),
    /// Anything else: number, uuid, `#base64:...`.
    Atom(String),
}

impl Node {
    pub fn list(&self) -> &[Node] {
        match self {
            Node::List(v) => v,
            _ => &[],
        }
    }
    /// Text of a string or atom.
    pub fn text(&self) -> Option<&str> {
        match self {
            Node::Str(s) | Node::Atom(s) => Some(s),
            Node::List(_) => None,
        }
    }
}

/// UTF-8 with an optional BOM.
pub fn utf8_text(b: &[u8]) -> String {
    let b = b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(b);
    String::from_utf8_lossy(b).into_owned()
}

pub fn parse(s: &str) -> Result<Node> {
    let b = s.as_bytes();
    let mut i = 0;
    let n = value(s, b, &mut i)?;
    Ok(n)
}

fn skip(b: &[u8], i: &mut usize) {
    while *i < b.len() && matches!(b[*i], b' ' | b'\r' | b'\n' | b'\t') {
        *i += 1;
    }
    if b[*i..].starts_with(b"\xEF\xBB\xBF") {
        *i += 3;
        skip(b, i);
    }
}

fn value(s: &str, b: &[u8], i: &mut usize) -> Result<Node> {
    skip(b, i);
    if *i >= b.len() {
        bail!("неожиданный конец текста");
    }
    match b[*i] {
        b'{' => {
            *i += 1;
            let mut out = Vec::new();
            skip(b, i);
            if *i < b.len() && b[*i] == b'}' {
                *i += 1;
                return Ok(Node::List(out));
            }
            loop {
                out.push(value(s, b, i)?);
                skip(b, i);
                match b.get(*i) {
                    Some(b',') => *i += 1,
                    Some(b'}') => {
                        *i += 1;
                        return Ok(Node::List(out));
                    }
                    _ => bail!("ожидалась «,» или «}}» на позиции {}", *i),
                }
            }
        }
        b'"' => {
            *i += 1;
            let mut out = String::new();
            loop {
                let Some(j) = b[*i..].iter().position(|&c| c == b'"') else {
                    bail!("незакрытая строка");
                };
                out.push_str(&s[*i..*i + j]);
                *i += j + 1;
                if b.get(*i) == Some(&b'"') {
                    out.push('"');
                    *i += 1;
                } else {
                    return Ok(Node::Str(out));
                }
            }
        }
        _ => {
            let st = *i;
            while *i < b.len() && b[*i] != b',' && b[*i] != b'}' {
                *i += 1;
            }
            Ok(Node::Atom(s[st..*i].trim().to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_and_quotes() {
        let n = parse("\u{feff}{1,\"a\"\"b\",{},{x,{2}}}").unwrap();
        let l = n.list();
        assert_eq!(l[0], Node::Atom("1".into()));
        assert_eq!(l[1], Node::Str("a\"b".into()));
        assert_eq!(l[2], Node::List(vec![]));
        assert_eq!(l[3].list()[1].list()[0].text(), Some("2"));
    }
}
