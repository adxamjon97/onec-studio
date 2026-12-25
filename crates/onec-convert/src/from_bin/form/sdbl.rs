//! A query of the 1C query language read into a tree (port of query-builder-core.js tokenizeSdbl,
//! SdblParser and normalizeFromClauses). Only the tree is kept: comments, positions and messages are not.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tk {
    Ident,
    Kw,
    Str,
    Num,
    Param,
    Op,
    Sym,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: Tk,
    pub value: String,
    pub raw: String,
    pub offset: usize,
}

fn canonical(word: &str) -> Option<&'static str> {
    Some(match word {
        "ВЫБРАТЬ" | "SELECT" => "SELECT",
        "ИЗ" | "FROM" => "FROM",
        "ГДЕ" | "WHERE" => "WHERE",
        "И" | "AND" => "AND",
        "ИЛИ" | "OR" => "OR",
        "НЕ" | "NOT" => "NOT",
        "КАК" | "AS" => "AS",
        "ЛЕВОЕ" | "LEFT" => "LEFT",
        "ПРАВОЕ" | "RIGHT" => "RIGHT",
        "ПОЛНОЕ" | "FULL" => "FULL",
        "ВНУТРЕННЕЕ" | "INNER" => "INNER",
        "ВНЕШНЕЕ" | "OUTER" => "OUTER",
        "СОЕДИНЕНИЕ" | "JOIN" => "JOIN",
        "ПО" | "ON" => "ON",
        "BY" => "BY",
        "СГРУППИРОВАТЬ" | "GROUP" => "GROUP",
        "УПОРЯДОЧИТЬ" | "ORDER" => "ORDER",
        "ИТОГИ" | "TOTALS" => "TOTALS",
        "ОБЪЕДИНИТЬ" | "UNION" => "UNION",
        "ВСЕ" | "ALL" => "ALL",
        "РАЗРЕШЕННЫЕ" | "ALLOWED" => "ALLOWED",
        "РАЗЛИЧНЫЕ" | "DISTINCT" => "DISTINCT",
        "ПЕРВЫЕ" | "TOP" => "TOP",
        "ПОМЕСТИТЬ" | "INTO" | "PUT" => "INTO",
        "УНИЧТОЖИТЬ" | "DROP" => "DROP",
        "ИНДЕКСИРОВАТЬ" | "INDEX" => "INDEX",
        "ИМЕЮЩИЕ" | "HAVING" => "HAVING",
        "АВТОУПОРЯДОЧИВАНИЕ" | "AUTOORDER" => "AUTOORDER",
        "СУММА" | "SUM" => "SUM",
        "КОЛИЧЕСТВО" | "COUNT" => "COUNT",
        "МАКСИМУМ" | "MAX" => "MAX",
        "МИНИМУМ" | "MIN" => "MIN",
        "СРЕДНЕЕ" | "AVG" => "AVG",
        "ВЫБОР" | "CASE" => "CASE",
        "КОГДА" | "WHEN" => "WHEN",
        "ТОГДА" | "THEN" => "THEN",
        "ИНАЧЕ" | "ELSE" => "ELSE",
        "КОНЕЦ" | "END" => "END",
        "МЕЖДУ" | "BETWEEN" => "BETWEEN",
        "В" | "IN" => "IN",
        "ЕСТЬ" | "IS" => "IS",
        "NULL" => "NULL",
        "ИСТИНА" | "TRUE" => "TRUE",
        "ЛОЖЬ" | "FALSE" => "FALSE",
        "НЕОПРЕДЕЛЕНО" | "UNDEFINED" => "UNDEFINED",
        "ПОДОБНО" | "LIKE" => "LIKE",
        "СПЕЦСИМВОЛ" | "ESCAPE" => "ESCAPE",
        "ССЫЛКА" | "REFS" => "REFS",
        "ВЫРАЗИТЬ" | "CAST" => "CAST",
        "ВОЗР" | "ASC" => "ASC",
        "УБЫВ" | "DESC" => "DESC",
        "ИЕРАРХИЯ" | "ИЕРАРХИИ" | "HIERARCHY" => "HIERARCHY",
        "ТОЛЬКО" | "ONLY" => "ONLY",
        _ => return None,
    })
}

fn ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || ('А'..='я').contains(&c) || c == 'Ё' || c == 'ё'
}
fn ident_part(c: char) -> bool {
    ident_start(c) || c.is_ascii_digit()
}

/// tokenizeSdbl without comments, with the closing EOF.
pub fn tokenize(text: &[char]) -> Result<Vec<Token>, ()> {
    let len = text.len();
    let mut tokens = Vec::new();
    let mut off = 0usize;
    let peek = |o: usize| -> char { if o < len { text[o] } else { '\0' } };
    let slice = |a: usize, b: usize| -> String { text[a..b].iter().collect() };
    let ws = |c: char| c == ' ' || c == '\t' || c == '\r' || c == '\n';
    let push = |tokens: &mut Vec<Token>, kind: Tk, value: String, raw: String, offset: usize| tokens.push(Token { kind, value, raw, offset });
    while off < len {
        let ch = text[off];
        if ws(ch) {
            off += 1;
            continue;
        }
        let start = off;
        if ch == '/' && peek(off + 1) == '/' {
            while off < len && text[off] != '\r' && text[off] != '\n' {
                off += 1;
            }
            continue;
        }
        if ch == '"' {
            off += 1;
            let mut value = String::new();
            let mut closed = false;
            while off < len {
                if text[off] == '"' {
                    if peek(off + 1) == '"' {
                        off += 2;
                        value.push('"');
                    } else {
                        off += 1;
                        closed = true;
                        break;
                    }
                } else {
                    value.push(text[off]);
                    off += 1;
                }
            }
            if !closed {
                return Err(());
            }
            push(&mut tokens, Tk::Str, value, slice(start, off), start);
            continue;
        }
        if ch == '&' {
            if off + 1 < len && ident_start(text[off + 1]) {
                off += 1;
                let ns = off;
                while off < len && ident_part(text[off]) {
                    off += 1;
                }
                push(&mut tokens, Tk::Param, slice(ns, off), slice(start, off), start);
                continue;
            }
            off += 1;
            push(&mut tokens, Tk::Op, "&".into(), "&".into(), start);
            continue;
        }
        if ch.is_ascii_digit() {
            while off < len && text[off].is_ascii_digit() {
                off += 1;
            }
            if peek(off) == '.' && !(off + 1 < len && ident_start(text[off + 1])) {
                off += 1;
                while off < len && text[off].is_ascii_digit() {
                    off += 1;
                }
            }
            let raw = slice(start, off);
            push(&mut tokens, Tk::Num, raw.clone(), raw, start);
            continue;
        }
        if ident_start(ch) {
            while off < len && ident_part(text[off]) {
                off += 1;
            }
            let first = slice(start, off);
            let upper = first.to_uppercase();
            if upper == "ДЛЯ" || upper == "FOR" {
                let saved = off;
                while off < len && ws(text[off]) {
                    off += 1;
                }
                if off < len && ident_start(text[off]) {
                    let s2 = off;
                    while off < len && ident_part(text[off]) {
                        off += 1;
                    }
                    let second = slice(s2, off).to_uppercase();
                    if (upper == "ДЛЯ" && second == "ИЗМЕНЕНИЯ") || (upper == "FOR" && second == "UPDATE") {
                        push(&mut tokens, Tk::Kw, "FOR UPDATE".into(), slice(start, off), start);
                        continue;
                    }
                }
                off = saved;
            }
            match canonical(&upper) {
                Some(c) => push(&mut tokens, Tk::Kw, c.into(), first, start),
                None => push(&mut tokens, Tk::Ident, first.clone(), first, start),
            }
            continue;
        }
        let two: String = [ch, peek(off + 1)].iter().collect();
        let (kind, value, raw, n) = match ch {
            '<' if two == "<>" || two == "<=" => (Tk::Op, two.clone(), two.clone(), 2),
            '<' => (Tk::Op, "<".into(), "<".into(), 1),
            '>' if two == ">=" => (Tk::Op, two.clone(), two.clone(), 2),
            '>' => (Tk::Op, ">".into(), ">".into(), 1),
            '!' if two == "!=" => (Tk::Op, "<>".into(), "!=".into(), 2),
            '=' | '+' | '-' | '*' | '/' => (Tk::Op, ch.to_string(), ch.to_string(), 1),
            _ => (Tk::Sym, ch.to_string(), ch.to_string(), 1),
        };
        off += n;
        push(&mut tokens, kind, value, raw, start);
    }
    tokens.push(Token { kind: Tk::Eof, value: String::new(), raw: String::new(), offset: off });
    Ok(tokens)
}

#[derive(Clone, Debug)]
pub enum InValues {
    List(Vec<Expr>),
    Select(Box<Select>),
}

#[derive(Clone, Debug)]
pub enum Expr {
    Ident(String),
    Compound(Vec<String>),
    /// valueType and raw text
    Literal(&'static str, String),
    Param(String),
    Raw(String),
    Binary(String, Box<Expr>, Box<Expr>),
    Unary(String, Box<Expr>),
    Between(Box<Expr>, Box<Expr>, Box<Expr>),
    Like(Box<Expr>, Box<Expr>, Option<Box<Expr>>),
    In(Box<Expr>, InValues),
    Aggregate(String, Box<Expr>),
    Case(Vec<(Expr, Expr)>, Option<Box<Expr>>),
    Tuple(Vec<Expr>),
    Func(String, Vec<Expr>),
    Annotated(Box<Expr>, String),
    Member(Box<Expr>, String),
    TableProjection(Box<Expr>, Vec<Field>),
}

#[derive(Clone, Debug)]
pub struct Field {
    pub expr: Expr,
    pub alias: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Source {
    Table(String, Option<Vec<Expr>>),
    Subquery(Box<Select>),
    Joined(Vec<FromClause>),
}

impl Source {
    pub fn table_name(&self) -> Option<&str> {
        match self {
            Source::Table(n, _) => Some(n),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Join {
    pub kind: &'static str,
    pub source: Source,
    pub alias: Option<String>,
    pub on: Expr,
    pub optional: bool,
}

#[derive(Clone, Debug)]
pub struct FromClause {
    pub source: Source,
    pub alias: Option<String>,
    pub joins: Vec<Join>,
}

#[derive(Clone, Debug, Default)]
pub struct Select {
    pub fields: Vec<Field>,
    pub extensions: Vec<String>,
    pub into: Option<String>,
    pub from: Vec<FromClause>,
    pub where_: Option<Expr>,
    pub group_by: Vec<Expr>,
    pub having: Option<Expr>,
    pub unions: Vec<Select>,
    pub order_by: Vec<Expr>,
    /// every expression of ИТОГИ: its fields, its groupings and their periods
    pub totals: Vec<Expr>,
}

#[derive(Clone, Debug)]
#[allow(clippy::large_enum_variant)] // a few statements per query text: boxing would only add an indirection
pub enum Statement {
    Select(Select),
    Drop(String),
}

type R<T> = Result<T, ()>;

struct Parser<'a> {
    t: Vec<Token>,
    pos: usize,
    input: &'a [char],
}

const RESERVED: &[&str] = &["SELECT", "FROM", "WHERE", "AND", "OR", "NOT", "AS", "LEFT", "RIGHT", "FULL", "INNER", "OUTER", "JOIN", "ON", "BY", "GROUP", "ORDER", "UNION", "HAVING", "INTO", "DROP"];
const NOT_AFTER_DOT: &[&str] = &["AS", "SELECT", "FROM", "WHERE", "UNION", "INTO", "DROP", "HAVING", "AND", "OR"];

/// parseSdbl: the statements of a batch, or Err where the export's parser throws.
pub fn parse(input: &str) -> R<Vec<Statement>> {
    let chars: Vec<char> = input.chars().collect();
    let t = tokenize(&chars)?;
    let mut p = Parser { t, pos: 0, input: &chars };
    p.package()
}

/// The last statement of a batch when it is a SELECT (legacyListQuerySelect).
pub fn last_select(input: &str) -> Option<Select> {
    match parse(input).ok()?.pop()? {
        Statement::Select(s) => Some(s),
        _ => None,
    }
}

impl<'a> Parser<'a> {
    fn peek(&self, n: usize) -> Option<&Token> {
        self.t.get(self.pos + n)
    }
    fn tok(&self) -> &Token {
        &self.t[self.pos.min(self.t.len() - 1)]
    }
    fn prev(&self) -> &Token {
        &self.t[self.pos - 1]
    }
    fn at_end(&self) -> bool {
        self.peek(0).is_none_or(|t| t.kind == Tk::Eof)
    }
    fn advance(&mut self) -> Token {
        if !self.at_end() {
            self.pos += 1;
        }
        self.prev().clone()
    }
    fn ck(&self, kw: &str) -> bool {
        self.peek(0).is_some_and(|t| t.kind == Tk::Kw && t.value == kw)
    }
    fn mk(&mut self, kw: &str) -> bool {
        if self.ck(kw) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn cs(&self, s: &str) -> bool {
        self.peek(0).is_some_and(|t| (t.kind == Tk::Sym || t.kind == Tk::Op) && t.value == s)
    }
    fn ms(&mut self, s: &str) -> bool {
        if self.cs(s) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn consume_sym(&mut self, s: &str) -> R<()> {
        if self.ms(s) {
            Ok(())
        } else {
            Err(())
        }
    }
    fn consume_kw(&mut self, kw: &str) -> R<()> {
        if self.mk(kw) {
            Ok(())
        } else {
            Err(())
        }
    }
    fn value_at(&self, n: usize) -> &str {
        self.peek(n).map_or("", |t| t.value.as_str())
    }
    fn reserved(t: &Token) -> bool {
        t.kind == Tk::Kw && RESERVED.contains(&t.value.as_str())
    }
    fn section(t: &Token) -> bool {
        t.kind == Tk::Kw && matches!(t.value.as_str(), "FROM" | "INTO" | "INDEX" | "WHERE" | "GROUP" | "HAVING" | "UNION" | "ORDER" | "TOTALS" | "AUTOORDER" | "FOR UPDATE" | "SELECT" | "DROP")
    }
    fn non_alias(t: &Token) -> bool {
        if t.kind == Tk::Kw {
            return matches!(t.value.as_str(), "ON" | "BY" | "JOIN" | "LEFT" | "RIGHT" | "FULL" | "INNER" | "OUTER" | "AS");
        }
        let u = t.raw.to_uppercase();
        u == "ПО" || u == "ON" || u == "BY"
    }
    fn on_or_by(&mut self) -> bool {
        self.mk("ON") || self.mk("BY")
    }
    fn check_on_or_by(&self) -> bool {
        self.ck("ON") || self.ck("BY")
    }
    fn expect_name(&self, after_dot: bool) -> R<()> {
        let t = self.tok();
        let name = matches!(t.kind, Tk::Ident | Tk::Kw | Tk::Param) || t.value == "%" || t.value == "#";
        let bad = if after_dot { t.kind == Tk::Kw && NOT_AFTER_DOT.contains(&t.value.as_str()) } else { Self::reserved(t) };
        if !name || bad {
            Err(())
        } else {
            Ok(())
        }
    }
    fn ident_or_kw(&mut self) -> R<String> {
        let t = self.tok();
        if matches!(t.kind, Tk::Ident | Tk::Kw) {
            Ok(self.advance().raw)
        } else {
            Err(())
        }
    }
    fn brace_clause(&self) -> bool {
        self.cs("{") && crate::re!(r"(?i)^(SELECT|FROM|WHERE|GROUP|ORDER|TOTALS|HAVING|LEFT|RIGHT|INNER|FULL|JOIN|ХАРАКТЕРИСТИКИ)$").is_match(self.value_at(1))
    }
    fn brace(&mut self) -> R<String> {
        let first = self.tok().offset;
        self.consume_sym("{")?;
        let mut depth = 1;
        let mut end = None;
        while depth > 0 && !self.at_end() {
            let t = self.advance();
            if t.value == "{" {
                depth += 1;
            } else if t.value == "}" {
                depth -= 1;
            }
            end = Some(t);
        }
        if depth > 0 {
            return Err(());
        }
        let e = end.unwrap();
        Ok(self.input[first..e.offset + e.raw.chars().count()].iter().collect())
    }
    fn template_fragment(&self) -> bool {
        let Some(t) = self.peek(0) else { return false };
        if t.kind == Tk::Param {
            return true;
        }
        self.cs("%") && self.peek(1).is_some_and(|n| matches!(n.kind, Tk::Ident | Tk::Kw | Tk::Num))
    }
    fn fragment(&mut self) -> R<String> {
        if self.tok().kind == Tk::Param {
            let mut raw = format!("&{}", self.advance().value);
            while self.cs("%") {
                raw.push_str(&self.template_name()?);
            }
            return Ok(raw);
        }
        self.template_name()
    }
    fn name_piece(&mut self) -> R<String> {
        if self.tok().kind == Tk::Param {
            return Ok(format!("&{}", self.advance().value));
        }
        if self.ms("#") {
            return Ok(format!("#{}", self.ident_or_kw()?));
        }
        if self.ms("%") {
            let t = self.tok().clone();
            if !matches!(t.kind, Tk::Num | Tk::Ident | Tk::Kw) {
                return Err(());
            }
            if t.kind == Tk::Num && !t.value.bytes().all(|b| b.is_ascii_digit()) {
                return Err(());
            }
            self.advance();
            let close = if self.ms("%") { "%" } else { "" };
            return Ok(format!("%{}{close}", t.raw));
        }
        self.ident_or_kw()
    }
    fn template_name(&mut self) -> R<String> {
        let mut name = self.name_piece()?;
        while let (Some(prev), Some(next)) = (self.t.get(self.pos.wrapping_sub(1)), self.peek(0)) {
            if self.at_end() || next.offset != prev.offset + prev.raw.chars().count() {
                break;
            }
            let name_tok = |t: Option<&Token>| t.is_some_and(|t| matches!(t.kind, Tk::Ident | Tk::Kw | Tk::Num));
            let template = (next.value == "%" || next.value == "#") && next.kind != Tk::Str && name_tok(self.peek(1));
            let tail = matches!(next.kind, Tk::Ident | Tk::Num) && (name.contains('%') || name.contains('#'));
            if !template && !tail {
                break;
            }
            name.push_str(&self.name_piece()?);
        }
        Ok(name)
    }

    fn package(&mut self) -> R<Vec<Statement>> {
        let mut out = Vec::new();
        while !self.at_end() {
            if self.ms(";") {
                continue;
            }
            if self.at_end() {
                break;
            }
            let mut leading = Vec::new();
            while self.template_fragment() && !self.at_end() {
                leading.push(self.fragment()?);
            }
            if self.mk("DROP") {
                if self.tok().raw.to_uppercase() == "TABLE" {
                    self.advance();
                }
                out.push(Statement::Drop(self.compound_name()?));
            } else if self.mk("SELECT") {
                let mut s = self.select(true)?;
                if !leading.is_empty() {
                    leading.append(&mut s.extensions);
                    s.extensions = leading;
                }
                out.push(Statement::Select(s));
            } else {
                return Err(());
            }
            if !self.ms(";") && !self.at_end() {
                return Err(());
            }
        }
        Ok(out)
    }

    fn extras(&mut self, ext: &mut Vec<String>) -> R<()> {
        loop {
            if self.cs("{") && self.brace_clause() {
                let b = self.brace()?;
                ext.push(b);
            } else if self.template_fragment() {
                let f = self.fragment()?;
                ext.push(f);
            } else {
                return Ok(());
            }
        }
    }

    fn index_fields(&mut self) -> R<()> {
        if crate::re!(r"(?i)^(НАБОРАМ|SETS)$").is_match(&self.tok().raw.clone()) {
            self.advance();
            self.consume_sym("(")?;
            loop {
                self.consume_sym("(")?;
                loop {
                    self.compound_name()?;
                    if !self.ms(",") {
                        break;
                    }
                }
                self.consume_sym(")")?;
                if !self.ms(",") {
                    break;
                }
            }
            return self.consume_sym(")");
        }
        loop {
            self.compound_name()?;
            if !self.ms(",") {
                return Ok(());
            }
        }
    }

    fn select(&mut self, allow_unions: bool) -> R<Select> {
        let mut s = Select::default();
        let mut ext = Vec::new();
        let mut indexed = false;
        while !self.at_end() {
            if self.mk("DISTINCT") || self.mk("ALLOWED") {
            } else if self.mk("TOP") {
                if self.tok().kind == Tk::Param {
                    self.advance();
                } else if self.cs("%") {
                    self.template_name()?;
                } else {
                    let t = self.tok().clone();
                    if t.kind != Tk::Num || !t.value.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(());
                    }
                    self.advance();
                }
            } else {
                break;
            }
        }
        loop {
            s.fields.push(self.selected_field()?);
            if !self.ms(",") {
                break;
            }
        }
        if let Some(n) = self.peek(0) {
            let bad = matches!(n.kind, Tk::Ident | Tk::Num | Tk::Str)
                || n.kind == Tk::Kw && !Self::reserved(n) && !Self::section(n)
                    && matches!(n.value.as_str(), "SUM" | "COUNT" | "MAX" | "MIN" | "AVG" | "CASE" | "CAST" | "NULL" | "TRUE" | "FALSE" | "UNDEFINED");
            if bad {
                return Err(());
            }
        }
        self.extras(&mut ext)?;
        if self.mk("INTO") {
            self.expect_name(false)?;
            s.into = Some(self.template_name()?);
            if self.mk("INDEX") {
                if !self.on_or_by() {
                    return Err(());
                }
                self.index_fields()?;
                indexed = true;
            }
        }
        self.extras(&mut ext)?;
        if self.mk("FROM") {
            s.from = self.source_clauses()?;
        }
        self.extras(&mut ext)?;
        if s.into.is_none() && self.mk("INTO") {
            self.expect_name(false)?;
            s.into = Some(self.template_name()?);
            if self.mk("INDEX") {
                if !self.on_or_by() {
                    return Err(());
                }
                self.index_fields()?;
                indexed = true;
            }
        }
        if self.mk("WHERE") {
            s.where_ = Some(self.expr()?);
        }
        self.extras(&mut ext)?;
        if self.mk("GROUP") {
            if !self.on_or_by() {
                return Err(());
            }
            loop {
                s.group_by.push(self.expr()?);
                if !self.ms(",") {
                    break;
                }
            }
        }
        self.extras(&mut ext)?;
        if self.mk("HAVING") {
            s.having = Some(self.expr()?);
        }
        self.extras(&mut ext)?;
        if !indexed && self.mk("INDEX") {
            if !self.on_or_by() {
                return Err(());
            }
            self.index_fields()?;
            indexed = true;
        }
        self.extras(&mut ext)?;
        if allow_unions {
            while self.ck("UNION") {
                self.advance();
                self.mk("ALL");
                self.consume_kw("SELECT")?;
                s.unions.push(self.select(false)?);
            }
        }
        self.extras(&mut ext)?;
        if self.mk("ORDER") {
            if !self.on_or_by() {
                return Err(());
            }
            loop {
                if self.mk("AUTOORDER") {
                    break;
                }
                s.order_by.push(self.expr()?);
                self.mk("HIERARCHY");
                if !self.mk("ASC") {
                    self.mk("DESC");
                }
                self.mk("AUTOORDER");
                if !self.ms(",") {
                    break;
                }
            }
        }
        self.extras(&mut ext)?;
        self.mk("AUTOORDER");
        if self.mk("TOTALS") {
            s.totals = self.totals()?;
        }
        self.mk("AUTOORDER");
        self.extras(&mut ext)?;
        if self.mk("FOR UPDATE") {
            let starts = self.peek(0).is_some_and(|t| t.kind == Tk::Ident || t.kind == Tk::Kw && !Self::section(t));
            if starts {
                loop {
                    self.compound_name()?;
                    if !self.ms(",") {
                        break;
                    }
                }
            }
        }
        self.mk("AUTOORDER");
        if !indexed && self.mk("INDEX") {
            if !self.on_or_by() {
                return Err(());
            }
            self.index_fields()?;
        }
        self.extras(&mut ext)?;
        s.extensions = ext;
        Ok(s)
    }

    fn selected_field(&mut self) -> R<Field> {
        let expr = if self.ms("*") { Expr::Ident("*".into()) } else { self.expr()? };
        let mut alias = None;
        if self.mk("AS") {
            self.expect_name(false)?;
            alias = Some(self.template_name()?);
        } else if self.potential_alias() {
            alias = Some(self.template_name()?);
        }
        Ok(Field { expr, alias })
    }
    fn potential_alias(&self) -> bool {
        let Some(t) = self.peek(0) else { return false };
        if t.kind != Tk::Ident && t.kind != Tk::Kw {
            return false;
        }
        !(Self::section(t) || self.join_start() || Self::non_alias(t))
    }

    fn source_clauses(&mut self) -> R<Vec<FromClause>> {
        let mut list = Vec::new();
        loop {
            let source = self.table_or_subquery()?;
            let mut alias = None;
            if self.mk("AS") {
                self.expect_name(false)?;
                alias = Some(self.template_name()?);
            } else if self.potential_alias() {
                alias = Some(self.template_name()?);
            }
            let mut joins = Vec::new();
            while self.join_start() {
                joins.extend(self.join_sequence()?);
            }
            while self.cs(",") {
                self.advance();
                if !self.join_start() {
                    self.pos -= 1;
                    break;
                }
                while self.join_start() {
                    joins.extend(self.join_sequence()?);
                }
            }
            list.push(FromClause { source, alias, joins });
            if !self.ms(",") {
                break;
            }
        }
        Ok(normalize_from(list))
    }

    fn table_or_subquery(&mut self) -> R<Source> {
        let first = self.tok();
        if first.kind == Tk::Eof || Self::reserved(first) {
            return Err(());
        }
        if self.ms("(") {
            if self.ck("SELECT") {
                self.advance();
                let q = self.select(true)?;
                self.consume_sym(")")?;
                return Ok(Source::Subquery(Box::new(q)));
            }
            let clauses = self.source_clauses()?;
            self.consume_sym(")")?;
            return Ok(Source::Joined(clauses));
        }
        let name = if self.tok().kind == Tk::Param { format!("&{}", self.advance().value) } else { self.compound_name()? };
        let params = if self.cs("(") { Some(self.vt_params()?) } else { None };
        Ok(Source::Table(name, params))
    }

    fn vt_params(&mut self) -> R<Vec<Expr>> {
        self.consume_sym("(")?;
        let mut params = Vec::new();
        let null = || Expr::Literal("null", String::new());
        if self.cs(")") {
            self.advance();
            return Ok(params);
        }
        while !self.at_end() {
            if self.cs(",") {
                params.push(null());
                self.advance();
                if self.cs(")") {
                    params.push(null());
                    break;
                }
            } else if self.cs(")") {
                break;
            } else {
                params.push(self.expr()?);
                if self.ms(",") {
                    if self.cs(")") {
                        params.push(null());
                        break;
                    }
                } else {
                    break;
                }
            }
        }
        self.consume_sym(")")?;
        Ok(params)
    }

    fn join_start(&self) -> bool {
        if self.cs("{") && matches!(self.value_at(1), "LEFT" | "RIGHT" | "FULL" | "INNER" | "JOIN") {
            return true;
        }
        self.peek(0).is_some_and(|t| t.kind == Tk::Kw && matches!(t.value.as_str(), "LEFT" | "RIGHT" | "FULL" | "INNER" | "JOIN"))
    }
    fn join_sequence(&mut self) -> R<Vec<Join>> {
        if !self.ms("{") {
            return Ok(vec![self.join()?]);
        }
        let mut joins = Vec::new();
        loop {
            joins.push(self.join()?);
            if !self.join_start() {
                break;
            }
        }
        self.consume_sym("}")?;
        joins[0].optional = true;
        Ok(joins)
    }
    fn join(&mut self) -> R<Join> {
        let mut kind = "Inner";
        for (kw, k) in [("LEFT", "Left"), ("RIGHT", "Right"), ("FULL", "Full")] {
            if self.mk(kw) {
                kind = k;
                self.mk("OUTER");
                self.consume_kw("JOIN")?;
                break;
            }
        }
        if kind == "Inner" {
            if self.mk("INNER") {
                self.consume_kw("JOIN")?;
            } else {
                self.mk("JOIN");
            }
        }
        let mut source = self.table_or_subquery()?;
        let mut alias = None;
        if self.mk("AS") {
            self.expect_name(false)?;
            alias = Some(self.ident_or_kw()?);
        } else if self.potential_alias() {
            alias = Some(self.ident_or_kw()?);
        }
        let mut nested = Vec::new();
        while self.join_start() {
            nested.extend(self.join_sequence()?);
        }
        if !nested.is_empty() {
            source = Source::Joined(vec![FromClause { source, alias: alias.take(), joins: nested }]);
        }
        if !self.on_or_by() {
            return Err(());
        }
        let on = self.expr()?;
        Ok(Join { kind, source, alias, on, optional: false })
    }

    fn totals(&mut self) -> R<Vec<Expr>> {
        let mut out = Vec::new();
        if !self.check_on_or_by() {
            loop {
                out.push(self.expr()?);
                if self.mk("AS") {
                    self.expect_name(false)?;
                    self.ident_or_kw()?;
                } else if self.potential_alias() {
                    self.ident_or_kw()?;
                }
                if !(self.ms(",") && !self.check_on_or_by()) {
                    break;
                }
            }
        }
        if self.check_on_or_by() {
            self.on_or_by();
        }
        loop {
            let up = self.peek(0).map_or(String::new(), |t| t.raw.to_uppercase());
            if up == "ОБЩИЕ" || up == "OVERALL" {
                self.advance();
                if !self.ms(",") {
                    break;
                }
                continue;
            }
            out.push(self.expr()?);
            while !self.at_end() {
                if self.mk("ONLY") {
                    self.mk("HIERARCHY");
                } else if self.mk("HIERARCHY") {
                } else {
                    let nr = self.tok().raw.to_uppercase();
                    if nr == "ПЕРИОДАМИ" || nr == "PERIODS" {
                        self.advance();
                        if self.ms("(") {
                            if !self.cs(",") && !self.cs(")") {
                                self.ident_or_kw()?;
                            }
                            if self.ms(",") {
                                if !self.cs(",") && !self.cs(")") {
                                    out.push(self.expr()?);
                                }
                                if self.ms(",") && !self.cs(")") {
                                    out.push(self.expr()?);
                                }
                            }
                            self.consume_sym(")")?;
                        }
                    } else {
                        break;
                    }
                }
            }
            if self.mk("AS") {
                self.expect_name(false)?;
                self.ident_or_kw()?;
            }
            if !self.ms(",") {
                break;
            }
        }
        Ok(out)
    }

    fn expr(&mut self) -> R<Expr> {
        let mut left = self.and()?;
        while self.mk("OR") {
            let r = self.and()?;
            left = Expr::Binary("OR".into(), Box::new(left), Box::new(r));
        }
        Ok(left)
    }
    fn and(&mut self) -> R<Expr> {
        let mut left = self.not()?;
        while self.mk("AND") {
            let r = self.not()?;
            left = Expr::Binary("AND".into(), Box::new(left), Box::new(r));
        }
        Ok(left)
    }
    fn not_before_in(&self) -> bool {
        self.peek(1).is_some_and(|n| n.kind == Tk::Kw && matches!(n.value.as_str(), "IN" | "BETWEEN" | "LIKE"))
    }
    fn not(&mut self) -> R<Expr> {
        if self.ck("NOT") && !self.not_before_in() {
            self.advance();
            let e = self.not()?;
            return Ok(Expr::Unary("NOT".into(), Box::new(e)));
        }
        self.comparison()
    }
    fn comparison(&mut self) -> R<Expr> {
        let mut e = self.additive()?;
        while !self.at_end() {
            if self.ck("NOT") && self.not_before_in() {
                self.advance();
            }
            let t = self.tok().clone();
            if t.kind == Tk::Op && matches!(t.value.as_str(), "=" | "<>" | "<" | ">" | "<=" | ">=") {
                self.advance();
                let r = self.additive()?;
                e = Expr::Binary(t.value, Box::new(e), Box::new(r));
                continue;
            }
            if self.mk("BETWEEN") {
                let from = self.additive()?;
                self.consume_kw("AND")?;
                let to = self.additive()?;
                e = Expr::Between(Box::new(e), Box::new(from), Box::new(to));
                continue;
            }
            if self.mk("LIKE") {
                let p = self.additive()?;
                let esc = if self.mk("ESCAPE") { Some(Box::new(self.additive()?)) } else { None };
                e = Expr::Like(Box::new(e), Box::new(p), esc);
                continue;
            }
            if self.mk("IN") {
                self.mk("HIERARCHY");
                self.consume_sym("(")?;
                if self.ck("SELECT") {
                    self.advance();
                    let q = self.select(true)?;
                    self.consume_sym(")")?;
                    e = Expr::In(Box::new(e), InValues::Select(Box::new(q)));
                } else {
                    let mut values = Vec::new();
                    loop {
                        values.push(self.expr()?);
                        if !self.ms(",") {
                            break;
                        }
                    }
                    self.consume_sym(")")?;
                    e = Expr::In(Box::new(e), InValues::List(values));
                }
                continue;
            }
            if self.mk("IS") {
                let not = self.mk("NOT");
                self.consume_kw("NULL")?;
                let op = if not { "IS NOT NULL" } else { "IS NULL" };
                e = Expr::Binary(op.into(), Box::new(e), Box::new(Expr::Literal("null", "NULL".into())));
                continue;
            }
            if self.mk("REFS") {
                let target = self.ident_or_compound()?;
                e = Expr::Binary("REFS".into(), Box::new(e), Box::new(target));
                continue;
            }
            break;
        }
        while self.cs("{") && !self.brace_clause() {
            let ann = self.brace()?;
            e = Expr::Annotated(Box::new(e), ann);
        }
        Ok(e)
    }
    fn additive(&mut self) -> R<Expr> {
        let mut left = self.multiplicative()?;
        while self.cs("+") || self.cs("-") {
            let op = self.advance().value;
            let r = self.multiplicative()?;
            left = Expr::Binary(op, Box::new(left), Box::new(r));
        }
        Ok(left)
    }
    fn multiplicative(&mut self) -> R<Expr> {
        let mut left = self.unary()?;
        while self.cs("*") || self.cs("/") {
            let op = self.advance().value;
            let r = self.unary()?;
            left = Expr::Binary(op, Box::new(left), Box::new(r));
        }
        Ok(left)
    }
    fn unary(&mut self) -> R<Expr> {
        if self.ms("+") {
            return self.unary();
        }
        if self.ms("-") {
            let e = self.unary()?;
            return Ok(Expr::Unary("-".into(), Box::new(e)));
        }
        let mut e = self.primary()?;
        while self.ms(".") {
            if self.ms("(") {
                let mut fields = Vec::new();
                loop {
                    if self.cs(",") || self.cs(")") {
                        fields.push(Field { expr: Expr::Raw(String::new()), alias: None });
                    } else {
                        fields.push(self.selected_field()?);
                    }
                    if !self.ms(",") {
                        break;
                    }
                }
                self.consume_sym(")")?;
                e = Expr::TableProjection(Box::new(e), fields);
            } else {
                let m = self.ident_or_kw()?;
                e = Expr::Member(Box::new(e), m);
            }
        }
        Ok(e)
    }
    fn primary(&mut self) -> R<Expr> {
        let t = self.tok().clone();
        if self.cs("%") {
            return if self.value_at(2) == "." || self.value_at(3) == "." { self.ident_or_compound() } else { Ok(Expr::Raw(self.template_name()?)) };
        }
        if self.cs("#") {
            return self.ident_or_compound();
        }
        if self.cs("{") {
            return Ok(Expr::Raw(self.brace()?));
        }
        match t.kind {
            Tk::Num => {
                self.advance();
                return Ok(Expr::Literal("number", t.raw));
            }
            Tk::Str => {
                self.advance();
                return Ok(Expr::Literal("string", t.raw));
            }
            Tk::Param => {
                self.advance();
                let mut name = t.value.clone();
                while self.cs("%") {
                    name.push_str(&self.template_name()?);
                    let prev = self.prev().clone();
                    if let Some(n) = self.peek(0) {
                        if n.kind == Tk::Ident && n.offset == prev.offset + prev.raw.chars().count() {
                            name.push_str(&self.advance().raw);
                        }
                    }
                }
                return Ok(Expr::Param(name));
            }
            _ => {}
        }
        for (kw, vt) in [("TRUE", "boolean"), ("FALSE", "boolean"), ("NULL", "null"), ("UNDEFINED", "undefined")] {
            if self.mk(kw) {
                return Ok(Expr::Literal(vt, self.prev().raw.clone()));
            }
        }
        if ["SUM", "COUNT", "AVG", "MIN", "MAX"].iter().any(|k| self.ck(k)) && self.value_at(1) == "(" {
            let kw = self.advance().value;
            self.consume_sym("(")?;
            self.mk("DISTINCT");
            let inner = if kw == "COUNT" && self.ms("*") { Expr::Ident("*".into()) } else { self.expr()? };
            self.consume_sym(")")?;
            return Ok(Expr::Aggregate(kw, Box::new(inner)));
        }
        if self.mk("CASE") {
            let operand = if self.ck("WHEN") { None } else { Some(self.expr()?) };
            let mut cases = Vec::new();
            while self.mk("WHEN") {
                let v = self.expr()?;
                let when = match &operand {
                    Some(o) => Expr::Binary("=".into(), Box::new(o.clone()), Box::new(v)),
                    None => v,
                };
                self.consume_kw("THEN")?;
                let then = self.expr()?;
                cases.push((when, then));
            }
            let els = if self.mk("ELSE") { Some(Box::new(self.expr()?)) } else { None };
            self.consume_kw("END")?;
            return Ok(Expr::Case(cases, els));
        }
        if self.ms("(") {
            let e = self.expr()?;
            if self.ms(",") {
                let mut items = vec![e];
                loop {
                    items.push(self.expr()?);
                    if !self.ms(",") {
                        break;
                    }
                }
                self.consume_sym(")")?;
                return Ok(Expr::Tuple(items));
            }
            self.consume_sym(")")?;
            return Ok(e);
        }
        if Self::reserved(&t) {
            return Err(());
        }
        if t.kind == Tk::Ident || t.kind == Tk::Kw {
            if self.ck("CAST") && self.value_at(1) == "(" {
                let c = self.advance();
                self.consume_sym("(")?;
                let e = self.expr()?;
                self.consume_kw("AS")?;
                let ty = self.expr()?;
                self.consume_sym(")")?;
                let name = if c.raw.to_uppercase() == "CAST" { "CAST" } else { "ВЫРАЗИТЬ" };
                return Ok(Expr::Func(name.into(), vec![e, ty]));
            }
            if self.value_at(1) == "(" {
                let name = self.advance().raw;
                self.consume_sym("(")?;
                let mut args = Vec::new();
                if !self.cs(")") {
                    loop {
                        args.push(self.expr()?);
                        if !self.ms(",") {
                            break;
                        }
                    }
                }
                self.consume_sym(")")?;
                return Ok(Expr::Func(name, args));
            }
            return self.ident_or_compound();
        }
        Err(())
    }
    fn ident_or_compound(&mut self) -> R<Expr> {
        let mut parts = vec![self.template_name()?];
        while self.cs(".") && self.value_at(1) != "(" {
            self.advance();
            if self.ms("*") {
                parts.push("*".into());
                break;
            }
            self.expect_name(true)?;
            parts.push(self.template_name()?);
        }
        Ok(if parts.len() == 1 { Expr::Ident(parts.pop().unwrap()) } else { Expr::Compound(parts) })
    }
    fn compound_name(&mut self) -> R<String> {
        let mut parts = vec![self.template_name()?];
        while self.ms(".") {
            self.expect_name(true)?;
            parts.push(self.template_name()?);
        }
        Ok(parts.join("."))
    }
}

fn table_key(source: &Source, alias: &Option<String>) -> String {
    if let Some(a) = alias.as_deref().map(str::trim).filter(|a| !a.is_empty()) {
        return a.to_string();
    }
    source.table_name().filter(|n| !n.is_empty()).unwrap_or("").to_string()
}

fn ident_keys(source: &Source, alias: &Option<String>) -> std::collections::HashSet<String> {
    let mut set = std::collections::HashSet::new();
    if let Some(a) = alias.as_deref().map(str::trim).filter(|a| !a.is_empty()) {
        set.insert(a.to_lowercase());
    }
    if let Some(n) = source.table_name().filter(|n| !n.is_empty()) {
        let raw = n.trim();
        set.insert(raw.to_lowercase());
        if let Some(d) = raw.find('.') {
            set.insert(raw[d + 1..].to_lowercase());
        }
    }
    set
}

/// Every node of an expression (traverseExpression without subqueries).
pub fn walk_expr<'e>(e: &'e Expr, f: &mut dyn FnMut(&'e Expr)) {
    f(e);
    match e {
        Expr::Tuple(v) => v.iter().for_each(|x| walk_expr(x, f)),
        Expr::TableProjection(x, fields) => {
            fields.iter().for_each(|fl| walk_expr(&fl.expr, f));
            walk_expr(x, f);
        }
        Expr::Annotated(x, _) | Expr::Member(x, _) | Expr::Aggregate(_, x) | Expr::Unary(_, x) => walk_expr(x, f),
        Expr::Func(_, args) => args.iter().for_each(|x| walk_expr(x, f)),
        Expr::Case(cases, els) => {
            for (w, t) in cases {
                walk_expr(w, f);
                walk_expr(t, f);
            }
            if let Some(x) = els {
                walk_expr(x, f);
            }
        }
        Expr::Binary(_, l, r) => {
            walk_expr(l, f);
            walk_expr(r, f);
        }
        Expr::In(x, v) => {
            walk_expr(x, f);
            if let InValues::List(v) = v {
                v.iter().for_each(|x| walk_expr(x, f));
            }
        }
        Expr::Between(a, b, c) => {
            walk_expr(a, f);
            walk_expr(b, f);
            walk_expr(c, f);
        }
        Expr::Like(a, b, c) => {
            walk_expr(a, f);
            walk_expr(b, f);
            if let Some(c) = c {
                walk_expr(c, f);
            }
        }
        _ => {}
    }
}

fn keys_of_expr(e: &Expr) -> std::collections::HashSet<String> {
    let mut keys = std::collections::HashSet::new();
    let re = crate::re!(r"(?:^|[^a-zA-Z0-9_])([a-zA-Z0-9_а-яА-ЯёЁ]+)\.[a-zA-Z0-9_а-яА-ЯёЁ]+");
    walk_expr(e, &mut |n| match n {
        Expr::Compound(p) if p.len() > 1 => {
            keys.insert(p[0].to_lowercase());
        }
        Expr::Raw(r) if !r.is_empty() => {
            for c in re.captures_iter(r) {
                keys.insert(c[1].to_lowercase());
            }
        }
        _ => {}
    });
    keys
}

fn normalize_single(fc: FromClause) -> FromClause {
    if fc.joins.is_empty() || !fc.joins.iter().all(|j| j.kind == "Right") {
        return fc;
    }
    let mut tables = vec![(fc.source.clone(), fc.alias.clone(), ident_keys(&fc.source, &fc.alias))];
    for j in &fc.joins {
        tables.push((j.source.clone(), j.alias.clone(), ident_keys(&j.source, &j.alias)));
    }
    let mut scope: std::collections::HashSet<String> = tables.last().unwrap().2.clone();
    for i in (0..fc.joins.len()).rev() {
        scope.extend(tables[i].2.iter().cloned());
        if keys_of_expr(&fc.joins[i].on).iter().any(|k| !scope.contains(k)) {
            return fc;
        }
    }
    let root = tables.last().unwrap().clone();
    let mut joins = Vec::new();
    for i in (0..fc.joins.len()).rev() {
        joins.push(Join { kind: "Left", source: tables[i].0.clone(), alias: tables[i].1.clone(), on: fc.joins[i].on.clone(), optional: false });
    }
    FromClause { source: root.0, alias: root.1, joins }
}

/// normalizeFromClauses: the sources of FROM as trees of joins, each table once.
fn normalize_from(from: Vec<FromClause>) -> Vec<FromClause> {
    let joined = |s: &Source| matches!(s, Source::Joined(_));
    if from.iter().any(|c| joined(&c.source) || c.joins.iter().any(|j| joined(&j.source) || j.optional)) {
        return from;
    }
    if from.is_empty() {
        return from;
    }
    struct T {
        source: Source,
        alias: Option<String>,
    }
    let mut map: std::collections::HashMap<String, T> = std::collections::HashMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut raw: Vec<(Join, String)> = Vec::new();
    let mut register = |source: &Source, alias: &Option<String>, map: &mut std::collections::HashMap<String, T>| {
        let key = table_key(source, alias);
        if key.is_empty() {
            return;
        }
        match map.get_mut(&key) {
            None => {
                map.insert(key.clone(), T { source: source.clone(), alias: alias.clone() });
                order.push(key);
            }
            Some(ex) => {
                if matches!(source, Source::Table(_, Some(p)) if !p.is_empty()) {
                    ex.source = source.clone();
                }
                if alias.is_some() && ex.alias.is_none() {
                    ex.alias = alias.clone();
                }
            }
        }
    };
    for fc in &from {
        register(&fc.source, &fc.alias, &mut map);
        let key = table_key(&fc.source, &fc.alias);
        for j in &fc.joins {
            register(&j.source, &j.alias, &mut map);
            raw.push((j.clone(), key.clone()));
        }
    }
    if raw.is_empty() {
        return order.iter().map(|k| {
            let t = &map[k];
            FromClause { source: t.source.clone(), alias: t.alias.clone(), joins: vec![] }
        }).collect();
    }
    let mut resolved: Vec<(String, String, Join)> = Vec::new();
    let mut joined_tables = std::collections::HashSet::new();
    for (j, t1) in raw {
        let t2 = table_key(&j.source, &j.alias);
        if !t1.is_empty() && !t2.is_empty() {
            if t1 != t2 {
                joined_tables.insert(t2.clone());
            }
            resolved.push((t1, t2, j));
        }
    }
    let mut out = Vec::new();
    let mut processed = std::collections::HashSet::new();
    for root in &order {
        if joined_tables.contains(root) || processed.contains(root) {
            continue;
        }
        processed.insert(root.clone());
        let mut tree = std::collections::HashSet::from([root.clone()]);
        let mut tree_joins = Vec::new();
        let mut progress = true;
        while !resolved.is_empty() && progress {
            progress = false;
            if let Some(i) = resolved.iter().position(|(t1, _, _)| tree.contains(t1)) {
                let (_, t2, j) = resolved.remove(i);
                tree_joins.push(j);
                tree.insert(t2.clone());
                processed.insert(t2);
                progress = true;
            }
        }
        let t = &map[root];
        out.push(normalize_single(FromClause { source: t.source.clone(), alias: t.alias.clone(), joins: tree_joins }));
    }
    for (_, t2, _) in &resolved {
        if !processed.contains(t2) {
            processed.insert(t2.clone());
            let t = &map[t2];
            out.push(FromClause { source: t.source.clone(), alias: t.alias.clone(), joins: vec![] });
        }
    }
    out
}


/// A node of the tree, for a walk over all of it.
pub enum Node<'a> {
    Expr(&'a Expr),
    Source(&'a Source),
}

/// Every expression and source of a batch, subqueries included (Object.values over the parsed tree).
pub fn visit_batch<'a>(batch: &'a [Statement], f: &mut dyn FnMut(Node<'a>)) {
    for s in batch {
        if let Statement::Select(s) = s {
            visit_select(s, f);
        }
    }
}

pub fn visit_select<'a>(s: &'a Select, f: &mut dyn FnMut(Node<'a>)) {
    for fl in &s.fields {
        visit_expr(&fl.expr, f);
    }
    for c in &s.from {
        visit_clause(c, f);
    }
    for e in s.where_.iter().chain(s.group_by.iter()).chain(s.having.iter()).chain(s.order_by.iter()).chain(s.totals.iter()) {
        visit_expr(e, f);
    }
    for u in &s.unions {
        visit_select(u, f);
    }
}

fn visit_clause<'a>(c: &'a FromClause, f: &mut dyn FnMut(Node<'a>)) {
    visit_source(&c.source, f);
    for j in &c.joins {
        visit_source(&j.source, f);
        visit_expr(&j.on, f);
    }
}

fn visit_source<'a>(s: &'a Source, f: &mut dyn FnMut(Node<'a>)) {
    f(Node::Source(s));
    match s {
        Source::Table(_, Some(p)) => p.iter().for_each(|e| visit_expr(e, f)),
        Source::Subquery(q) => visit_select(q, f),
        Source::Joined(c) => c.iter().for_each(|c| visit_clause(c, f)),
        _ => {}
    }
}

fn visit_expr<'a>(e: &'a Expr, f: &mut dyn FnMut(Node<'a>)) {
    f(Node::Expr(e));
    match e {
        Expr::Tuple(v) | Expr::Func(_, v) => v.iter().for_each(|x| visit_expr(x, f)),
        Expr::TableProjection(x, fields) => {
            visit_expr(x, f);
            fields.iter().for_each(|fl| visit_expr(&fl.expr, f));
        }
        Expr::Annotated(x, _) | Expr::Member(x, _) | Expr::Aggregate(_, x) | Expr::Unary(_, x) => visit_expr(x, f),
        Expr::Case(cases, els) => {
            for (w, t) in cases {
                visit_expr(w, f);
                visit_expr(t, f);
            }
            if let Some(x) = els {
                visit_expr(x, f);
            }
        }
        Expr::Binary(_, l, r) => {
            visit_expr(l, f);
            visit_expr(r, f);
        }
        Expr::In(x, v) => {
            visit_expr(x, f);
            match v {
                InValues::List(v) => v.iter().for_each(|x| visit_expr(x, f)),
                InValues::Select(q) => visit_select(q, f),
            }
        }
        Expr::Between(a, b, c) => {
            visit_expr(a, f);
            visit_expr(b, f);
            visit_expr(c, f);
        }
        Expr::Like(a, b, c) => {
            visit_expr(a, f);
            visit_expr(b, f);
            if let Some(c) = c {
                visit_expr(c, f);
            }
        }
        _ => {}
    }
}

impl Select {
    /// Every source of FROM with the sources joined to it.
    pub fn sources(&self) -> Vec<(&Source, Option<&str>)> {
        let mut v = Vec::new();
        for c in &self.from {
            v.push((&c.source, c.alias.as_deref()));
            for j in &c.joins {
                v.push((&j.source, j.alias.as_deref()));
            }
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ex(e: &Expr) -> String {
        match e {
            Expr::Ident(n) => format!("I:{n}"),
            Expr::Compound(p) => format!("C:{}", p.join(".")),
            Expr::Func(n, a) => format!("F:{n}({})", a.iter().map(ex).collect::<Vec<_>>().join(",")),
            Expr::Binary(o, l, r) => format!("B:{o}({},{})", ex(l), ex(r)),
            Expr::Literal(_, raw) => format!("L:{raw}"),
            Expr::Param(_) => "Parameter".into(),
            Expr::Raw(_) => "RawExpression".into(),
            Expr::Unary(..) => "UnaryOp".into(),
            Expr::Between(..) => "Between".into(),
            Expr::Like(..) => "Like".into(),
            Expr::In(..) => "In".into(),
            Expr::Aggregate(..) => "Aggregate".into(),
            Expr::Case(..) => "CaseWhen".into(),
            Expr::Tuple(..) => "Tuple".into(),
            Expr::Annotated(..) => "AnnotatedExpression".into(),
            Expr::Member(..) => "MemberAccess".into(),
            Expr::TableProjection(..) => "TableProjection".into(),
        }
    }
    fn src(s: &Source) -> String {
        match s {
            Source::Table(n, p) => format!("T:{n}{}", p.as_ref().map_or(String::new(), |p| format!("/{}", p.len()))),
            Source::Subquery(q) => format!("S[{}]", sel(q)),
            Source::Joined(c) => format!("J[{}]", c.iter().map(fc).collect::<Vec<_>>().join(";")),
        }
    }
    fn fc(c: &FromClause) -> String {
        let mut s = format!("{} a={}", src(&c.source), c.alias.as_deref().unwrap_or(""));
        if !c.joins.is_empty() {
            s.push_str(&format!(" {{{}}}", c.joins.iter().map(|j| format!("{}{} {} a={} on={}", j.kind, if j.optional { "?" } else { "" }, src(&j.source), j.alias.as_deref().unwrap_or(""), ex(&j.on))).collect::<Vec<_>>().join("|")));
        }
        s
    }
    fn sel(s: &Select) -> String {
        format!("F<{}> FROM<{}> X{} U{} W{}",
            s.fields.iter().map(|f| format!("{}={}", ex(&f.expr), f.alias.as_deref().unwrap_or(""))).collect::<Vec<_>>().join(", "),
            s.from.iter().map(fc).collect::<Vec<_>>().join("; "),
            s.extensions.join("#"), s.unions.len(), s.where_.as_ref().map_or("-".into(), ex))
    }
    #[test]
    #[ignore]
    fn dump_corpus() {
        let mut out = String::new();
        for l in std::fs::read_to_string("/tmp/sdbl_q.jsonl").unwrap().lines() {
            let q: String = serde_json::from_str(l).unwrap();
            let r = match parse(&q) {
                Ok(st) => st.iter().map(|x| match x { Statement::Select(s) => sel(s), Statement::Drop(n) => format!("DROP {n}") }).collect::<Vec<_>>().join(" ;; "),
                Err(()) => "ERR".into(),
            };
            out.push_str(&r);
            out.push('\n');
        }
        std::fs::write("/tmp/sdbl_rs.txt", out).unwrap();
    }

    #[test]
    fn parses_list_query() {
        let q = "ВЫБРАТЬ\n\tК.Сотрудник КАК Сотрудник,\n\tН.Размер\nИЗ\n\tРегистрСведений.Кадр.СрезПоследних КАК К\n\t\tВНУТРЕННЕЕ СОЕДИНЕНИЕ РегистрСведений.Начисление.СрезПоследних(&П, ) КАК Н\n\t\tПО К.Сотрудник = Н.Сотрудник\n{ГДЕ К.Сотрудник.*}";
        let s = last_select(q).unwrap();
        assert_eq!(s.fields.len(), 2);
        assert_eq!(s.fields[0].alias.as_deref(), Some("Сотрудник"));
        assert!(matches!(&s.fields[1].expr, Expr::Compound(p) if p == &["Н", "Размер"]));
        assert_eq!(s.from.len(), 1);
        assert_eq!(s.from[0].joins.len(), 1);
        assert_eq!(s.from[0].joins[0].alias.as_deref(), Some("Н"));
        assert_eq!(s.extensions, vec!["{ГДЕ К.Сотрудник.*}".to_string()]);
        assert!(last_select("ВЫБРАТЬ А ИЗ").is_none());
    }
}
