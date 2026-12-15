//! DuplicatedInsertionIntoCollection: the same key/value is inserted into the same collection twice in a row.
use super::Rule;
use crate::module::{ancestors, is_statement, kids, leaves};
use crate::{Diagnostic, Module};
use fancy_regex::Regex;
use std::sync::LazyLock;
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "DuplicatedInsertionIntoCollection", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

static METHOD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(вставить|добавить|insert|add)$").unwrap());
static IGNORED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(неопределено|undefined|0|символы\.[\wа-яё]+|chars\.[\wа-яё]+)$").unwrap());

/// Node kinds that make up `А.Б[1].В()` chains.
const CHAIN: &[&str] = &["identifier", "access", "property_access", "call_expression", "method_call"];
const CHAIN_PARENT: &[&str] = &["access", "property_access", "call_expression"];

/// ANTLR `getText`: tokens glued, comments dropped, case kept.
fn text(m: &Module, n: Node) -> String {
    let mut s = String::new();
    leaves(n, &mut |l| {
        if l.kind() != "line_comment" {
            s.push_str(m.src(l))
        }
    });
    s
}

/// Splits `А.Б()[1].В` into the base `А` and its modifiers `.Б()`, `[1]`, `.В`.
fn split(t: &str) -> (String, Vec<String>) {
    let (mut depth, mut quote) = (0i32, false);
    let mut parts: Vec<String> = vec![String::new()];
    for ch in t.chars() {
        if !quote && depth == 0 && (ch == '.' || ch == '[') && !parts.last().unwrap().is_empty() {
            parts.push(String::new());
        }
        match ch {
            '"' => quote = !quote,
            '(' | '[' if !quote => depth += 1,
            ')' | ']' if !quote => depth -= 1,
            _ => {}
        }
        parts.last_mut().unwrap().push(ch);
    }
    let base = parts.remove(0);
    (base, parts)
}

fn full(base: &str, mods: &[String]) -> String {
    mods.iter().fold(base.to_string(), |a, x| format!("{a}.{x}")).replace("..", ".")
}

/// A complex identifier that starts with a plain name (not a global call), as BSL LS's
/// `complexIdentifier().IDENTIFIER() != null`.
fn is_chain_root(n: Node) -> bool {
    CHAIN.contains(&n.kind())
        && !n.parent().is_some_and(|p| CHAIN_PARENT.contains(&p.kind()) || matches!(p.kind(), "method_call" | "property"))
}

fn named_chain(m: &Module, n: Node) -> Option<(String, Vec<String>)> {
    if !is_chain_root(n) {
        return None;
    }
    let (base, mods) = split(&text(m, n));
    (!base.contains('(')).then_some((base, mods))
}

fn descendants(n: Node) -> Vec<Node> {
    let mut out = Vec::new();
    let mut stack = vec![n];
    while let Some(x) = stack.pop() {
        out.push(x);
        stack.extend(kids(x).into_iter().rev());
    }
    out
}

struct Call<'a> {
    stmt: Node<'a>,
    collection: String,
    method: String,
    param: String,
    /// Identifiers inside the first parameter, with their prefixes.
    inner: Vec<String>,
}

fn call<'a>(m: &Module, stmt: Node<'a>) -> Option<Call<'a>> {
    let ce = kids(stmt).into_iter().find(|k| k.kind() == "call_expression")?;
    let ks = kids(ce);
    let mc = *ks.last()?;
    if mc.kind() != "method_call" || ks.len() < 3 || ks[ks.len() - 2].kind() != "." {
        return None;
    }
    let method = m.src(mc.child_by_field_name("name")?).to_string();
    if !METHOD.is_match(&method).unwrap_or(false) {
        return None;
    }
    let args = mc.child_by_field_name("arguments")?;
    let first = kids(args).into_iter().nth(1)?;
    if first.kind() != "expression" {
        return None;
    }
    let param = text(m, first);
    let blank = param.len() >= 2 && param.starts_with('"') && param.ends_with('"') && param[1..param.len() - 1].trim().is_empty();
    if blank || IGNORED.is_match(&param).unwrap_or(false) {
        return None;
    }
    let (mut base, mods) = split(&text(m, ks[ks.len() - 3]));
    if let Some(i) = base.find('(') {
        base = format!("{}()", &base[..i]);
    }
    let mut inner = Vec::new();
    for d in descendants(first) {
        if let Some((b, mods)) = named_chain(m, d) {
            inner.push(full(&b, &mods));
            let mut r = b.clone();
            for x in &mods {
                r = format!("{r}.{x}");
                inner.push(r.clone());
            }
            inner.push(b);
        }
    }
    Some(Call { stmt, collection: full(&base, &mods), method, param, inner })
}

fn starts(s: &str, prefix: &str) -> bool {
    s.to_lowercase().starts_with(&prefix.to_lowercase())
}

fn used(expr: &str, c: &Call) -> bool {
    let e = format!("{expr}.");
    starts(&format!("{}.", c.collection), &e) || c.inner.iter().any(|i| starts(i, &e) || starts(&e, i))
}

/// Top-level operands of an expression (BSL LS `expression.member()`).
fn members(n: Node) -> Vec<Node> {
    match n.kind() {
        "expression" => kids(n).into_iter().flat_map(members).collect(),
        "binary_expression" => ["left", "right"].iter().filter_map(|f| n.child_by_field_name(f)).flat_map(members).collect(),
        "unary_expression" => n.child_by_field_name("argument").map(members).unwrap_or_default(),
        _ => vec![n],
    }
}

struct Block<'a> {
    nodes: Vec<Node<'a>>,
    range: (usize, usize),
}

impl Block<'_> {
    fn changed(&self, m: &Module, a: &Call, b: &Call) -> bool {
        let (lo, hi) = (a.stmt.end_byte(), b.stmt.start_byte());
        let inside = |n: &&Node| n.start_byte() >= lo && n.end_byte() <= hi;
        self.nodes.iter().filter(inside).any(|n| match n.kind() {
            "assignment_statement" => n.child_by_field_name("left").is_some_and(|l| used(&text(m, l), a)),
            "return_statement" => true,
            "break_statement" | "continue_statement" | "rise_error_statement" => {
                match ancestors(*n).find(|x| matches!(x.kind(), "for_statement" | "for_each_statement" | "while_statement" | "try_statement")) {
                    None => true,
                    Some(root) => !(root.start_byte() >= self.range.0 && root.end_byte() <= self.range.1),
                }
            }
            "arguments" => kids(*n).into_iter().filter(|k| k.kind() == "expression").flat_map(members).any(|x| {
                named_chain(m, x).is_some() && used(&text(m, x), a)
            }),
            _ => false,
        })
    }
}

/// Statements of one code block; preprocessor lines inside code are transparent.
fn items(n: Node) -> Vec<Vec<Node>> {
    let mut blocks = vec![Vec::new()];
    fn go<'a>(n: Node<'a>, blocks: &mut Vec<Vec<Node<'a>>>) {
        for k in kids(n) {
            if k.kind() == "preprocessor" {
                go(k, blocks);
            } else if k.kind() == "EXCEPT_KEYWORD" {
                blocks.push(Vec::new());
            } else if is_statement(k.kind()) {
                blocks.last_mut().unwrap().push(k);
            }
        }
    }
    go(n, &mut blocks);
    blocks.retain(|b| !b.is_empty());
    blocks
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for owner in m.nodes() {
        if owner.kind() == "preprocessor" {
            continue;
        }
        for stmts in items(owner) {
            let calls: Vec<Call> = stmts.iter().filter(|s| s.kind() == "call_statement").filter_map(|s| call(m, *s)).collect();
            // Groups by collection, method and first parameter, in order of first appearance.
            let mut groups: Vec<Vec<&Call>> = Vec::new();
            for c in &calls {
                let key = |x: &Call| (x.collection.to_lowercase(), x.method.to_lowercase(), x.param.to_lowercase());
                match groups.iter_mut().find(|g| key(g[0]) == key(c)) {
                    Some(g) => g.push(c),
                    None => groups.push(vec![c]),
                }
            }
            if !groups.iter().any(|g| g.len() > 1) {
                continue;
            }
            let block = Block {
                nodes: stmts.iter().flat_map(|s| descendants(*s)).collect(),
                range: (stmts[0].start_byte(), stmts.last().unwrap().end_byte()),
            };
            for g in groups.iter().filter(|g| g.len() > 1) {
                let mut res: Vec<usize> = Vec::new();
                for i in 0..g.len() - 1 {
                    let mut added = res.last() == Some(&i);
                    for j in i + 1..g.len() {
                        if block.changed(m, g[i], g[j]) {
                            break;
                        }
                        if !added {
                            added = true;
                            res.push(i);
                        }
                        res.push(j);
                    }
                }
                if res.len() > 1 {
                    let c = g[res[1]];
                    out.push(r.node(m, c.stmt, format!("Проверьте повторную вставку {} в коллекцию {}", c.param, c.collection)));
                }
            }
        }
    }
    out
}
