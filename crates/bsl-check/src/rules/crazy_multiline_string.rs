//! CrazyMultilineString: one literal glued from several quoted pieces (`"а" "б"`).
//! The grammar does not know glued literals, so the text is scanned here.
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "CrazyMultilineString", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

/// Byte after the closing quote of the string that opens at `i`.
fn string_end(b: &[u8], mut i: usize) -> usize {
    i += 1;
    while i < b.len() {
        match b[i] {
            b'"' if b.get(i + 1) == Some(&b'"') => i += 2,
            b'"' => return i + 1,
            _ => i += 1,
        }
    }
    i
}

/// Skips spaces, line ends and `//` comments.
fn skip_gap(b: &[u8], mut i: usize) -> usize {
    loop {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if b[i..].starts_with(b"//") {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else {
            return i;
        }
    }
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let b = m.text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'\'' => {
                i += 1;
                while i < b.len() && b[i] != b'\'' && b[i] != b'\n' {
                    i += 1;
                }
                i += 1;
            }
            b'"' => {
                let start = i;
                let mut end = string_end(b, i);
                let mut pieces = 1;
                loop {
                    let j = skip_gap(b, end);
                    if j < b.len() && b[j] == b'"' {
                        end = string_end(b, j);
                        pieces += 1;
                    } else {
                        break;
                    }
                }
                if pieces > 1 {
                    out.push(r.at(
                        m,
                        (m.pos_of_byte(start), m.pos_of_byte(end.min(b.len()))),
                        "Воспользуйтесь 'классическим' способом создания многострочных литералов, используя `|` и `+`",
                    ));
                }
                i = end;
            }
            _ => i += 1,
        }
    }
    out
}
