//! BSL tokenizer: enough for text rules (comments, strings, identifiers, operators with positions).
//! Positions are in chars (= UTF-16 units for BSL texts: Cyrillic is in the BMP), lines from 0 - as in LSP.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ident,
    Number,
    /// "..." - may span lines (continuation lines start with `|`).
    Str,
    /// '20240101' - date literal.
    Date,
    Comment,
    /// #Если, #Область ...
    Preproc,
    /// &НаСервере ...
    Annotation,
    /// Operators and punctuation: + - * / % = <> <= >= < > ( ) [ ] , ; . ?
    Op,
    /// Text the lexer does not know (a stray character, an unterminated string).
    Bad,
}

#[derive(Debug, Clone)]
pub struct Tok {
    pub kind: Kind,
    pub text: String,
    pub line: usize,
    pub col: usize,
    /// Where the token ends (exclusive); differs from `line` for multi-line strings.
    pub end_line: usize,
    pub end_col: usize,
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

pub fn lex(text: &str) -> Vec<Tok> {
    let chars: Vec<char> = text.trim_start_matches('\u{feff}').chars().collect();
    let mut toks = Vec::new();
    let (mut i, mut line, mut col) = (0usize, 0usize, 0usize);
    // Moves the cursor over chars[i..j], counting lines.
    let advance = |i: &mut usize, line: &mut usize, col: &mut usize, j: usize| {
        while *i < j {
            if chars[*i] == '\n' {
                *line += 1;
                *col = 0;
            } else {
                *col += 1;
            }
            *i += 1;
        }
    };
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' || c == '\r' || c.is_whitespace() {
            let j = i + 1;
            advance(&mut i, &mut line, &mut col, j);
            continue;
        }
        let (start, sl, sc) = (i, line, col);
        let at = |k: usize| chars.get(k).copied().unwrap_or('\0');
        let mut push = |kind: Kind, j: usize, i: &mut usize, line: &mut usize, col: &mut usize| {
            let text: String = chars[start..j].iter().collect();
            advance(i, line, col, j);
            toks.push(Tok {
                kind,
                text,
                line: sl,
                col: sc,
                end_line: *line,
                end_col: *col,
            });
        };
        let to_eol = |k: usize| {
            let mut j = k;
            while j < chars.len() && chars[j] != '\n' && chars[j] != '\r' {
                j += 1;
            }
            j
        };
        if c == '/' && at(i + 1) == '/' {
            let j = to_eol(i);
            push(Kind::Comment, j, &mut i, &mut line, &mut col);
        } else if c == '#' {
            let j = to_eol(i);
            push(Kind::Preproc, j, &mut i, &mut line, &mut col);
        } else if c == '&' {
            let mut j = i + 1;
            while j < chars.len() && is_ident(chars[j]) {
                j += 1;
            }
            push(Kind::Annotation, j, &mut i, &mut line, &mut col);
        } else if c == '"' {
            // Ends at a quote not doubled; a line end continues the string only when the next
            // non-blank text is `|` (lines of `//` comments between continuation lines are allowed).
            let mut j = i + 1;
            let mut kind = Kind::Str;
            loop {
                if j >= chars.len() {
                    kind = Kind::Bad;
                    break;
                }
                match chars[j] {
                    '"' if at(j + 1) == '"' => j += 2,
                    '"' => {
                        j += 1;
                        break;
                    }
                    '\n' | '\r' => {
                        let mut k = j;
                        loop {
                            while k < chars.len() && chars[k].is_whitespace() {
                                k += 1;
                            }
                            if at(k) == '/' && at(k + 1) == '/' {
                                k = to_eol(k);
                                continue;
                            }
                            break;
                        }
                        if at(k) == '|' {
                            j = k + 1;
                        } else {
                            kind = Kind::Bad;
                            break;
                        }
                    }
                    _ => j += 1,
                }
            }
            // An unterminated string stops at its line end: the rest is lexed again.
            let j = if kind == Kind::Bad { to_eol(i) } else { j };
            push(kind, j, &mut i, &mut line, &mut col);
        } else if c == '\'' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '\'' && chars[j] != '\n' {
                j += 1;
            }
            let kind = if at(j) == '\'' { Kind::Date } else { Kind::Bad };
            let j = if kind == Kind::Date { j + 1 } else { j };
            push(kind, j, &mut i, &mut line, &mut col);
        } else if c.is_ascii_digit() {
            let mut j = i;
            while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') {
                j += 1;
            }
            push(Kind::Number, j, &mut i, &mut line, &mut col);
        } else if is_ident_start(c) {
            let mut j = i;
            while j < chars.len() && is_ident(chars[j]) {
                j += 1;
            }
            push(Kind::Ident, j, &mut i, &mut line, &mut col);
        } else if matches!((c, at(i + 1)), ('<', '>') | ('<', '=') | ('>', '=')) {
            push(Kind::Op, i + 2, &mut i, &mut line, &mut col);
        } else if "+-*/%=<>()[],;.?:~".contains(c) {
            push(Kind::Op, i + 1, &mut i, &mut line, &mut col);
        } else {
            push(Kind::Bad, i + 1, &mut i, &mut line, &mut col);
        }
    }
    toks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(t: &str) -> Vec<(Kind, String)> {
        lex(t).into_iter().map(|t| (t.kind, t.text)).collect()
    }

    #[test]
    fn basic() {
        let k = kinds("Если А <> 1 Тогда // да\n\tБ = \"x\"\"y\"; КонецЕсли;");
        assert_eq!(k[0], (Kind::Ident, "Если".into()));
        assert_eq!(k[2], (Kind::Op, "<>".into()));
        assert_eq!(k[5], (Kind::Comment, "// да".into()));
        assert_eq!(k[8], (Kind::Str, "\"x\"\"y\"".into()));
    }

    #[test]
    fn multiline_string_with_comment_line() {
        let t = lex("Т = \"ВЫБРАТЬ\n\t// закомментировано\n\t|ИЗ Т\";\nА = 1;");
        let s = &t[2];
        assert_eq!(s.kind, Kind::Str);
        assert_eq!((s.line, s.end_line), (0, 2));
        assert_eq!(t[4].text, "А");
        assert_eq!(t[4].line, 3);
    }

    #[test]
    fn unterminated_string_is_bad_to_line_end() {
        let t = lex("А = \"abc\nБ = 1;");
        assert_eq!(t[2].kind, Kind::Bad);
        assert_eq!(t[3].text, "Б");
    }
}
