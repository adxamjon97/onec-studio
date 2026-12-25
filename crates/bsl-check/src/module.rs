//! One module: its text, syntax tree and positions, and helpers the rules share.
use crate::diag::{Diagnostic, Pos, Severity};
use tree_sitter::{Node, Parser, Tree};

pub struct Module {
    pub path: String,
    pub text: String,
    pub tree: Tree,
    /// Byte offset of each line start.
    line_starts: Vec<usize>,
    /// Built on first use: every node by kind, with its depth-first index (rules ask for the
    /// same kinds again and again; one walk serves them all).
    index: std::cell::OnceCell<KindIndex>,
}

/// Nodes by kind, each with its depth-first index, and the methods by byte range.
/// The nodes point into `Module::tree`, which lives on the heap and outlives this index.
struct KindIndex {
    by_kind: std::collections::HashMap<&'static str, Vec<(u32, Node<'static>)>>,
    methods: Vec<Node<'static>>,
    /// `Name(...)` / `x.Name(...)`: (name node, is it global), built on first use.
    calls: std::cell::OnceCell<Vec<(Node<'static>, bool)>>,
}

/// Byte ranges of the lines with a preprocessor instruction that the parser could not place.
fn preproc_in_errors(tree: &Tree, text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(n) = stack.pop() {
        if n.kind().starts_with("PREPROC_") && ancestors(n).any(|a| a.is_error()) {
            let a = text[..n.start_byte()].rfind('\n').map_or(0, |i| i + 1);
            let b = text[n.start_byte()..].find('\n').map_or(text.len(), |i| n.start_byte() + i);
            let b = if text[..b].ends_with('\r') { b - 1 } else { b };
            out.push((a, b));
        }
        if n.has_error() {
            let mut c = n.walk();
            stack.extend(n.children(&mut c));
        }
    }
    out
}

impl Module {
    pub fn parse(path: impl Into<String>, text: &str) -> Module {
        let text = text.trim_start_matches('\u{feff}').to_string();
        let mut p = Parser::new();
        p.set_language(&tree_sitter_bsl::LANGUAGE.into())
            .expect("BSL grammar");
        let mut tree = p.parse(&text, None).expect("parse");
        // `#Область`/`#Если` inside an expression break the tree. BSL LS reads such lines as if they
        // were not there; do the same: parse again with them blanked (same byte length, so every
        // position still fits the original text).
        let broken = preproc_in_errors(&tree, &text);
        if !broken.is_empty() {
            let mut bytes = text.clone().into_bytes();
            for (a, b) in broken {
                for x in &mut bytes[a..b] {
                    *x = b' ';
                }
            }
            if let Ok(blank) = String::from_utf8(bytes) {
                tree = p.parse(&blank, None).expect("parse");
            }
        }
        let mut line_starts = vec![0];
        line_starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        Module {
            path: path.into(),
            text,
            tree,
            line_starts,
            index: std::cell::OnceCell::new(),
        }
    }

    /// The text of a node.
    pub fn src(&self, n: Node) -> &str {
        &self.text[n.byte_range()]
    }

    /// A tree position as (line, UTF-16 column).
    pub fn pos(&self, p: tree_sitter::Point) -> Pos {
        let start = self
            .line_starts
            .get(p.row)
            .copied()
            .unwrap_or(self.text.len());
        let col = self
            .text
            .get(start..start + p.column)
            .map(|s| s.encode_utf16().count())
            .unwrap_or(p.column);
        (p.row, col)
    }

    /// The (line, UTF-16 column) of a byte offset.
    pub fn pos_of_byte(&self, b: usize) -> Pos {
        let row = self.line_starts.partition_point(|&s| s <= b) - 1;
        let start = self.line_starts[row];
        (row, self.text[start..b].encode_utf16().count())
    }

    pub fn range(&self, n: Node) -> (Pos, Pos) {
        (self.pos(n.start_position()), self.pos(n.end_position()))
    }

    /// Byte after the `)` that closes the first `(` at or after `from` (strings skipped).
    /// The grammar cuts `Новый("Тип", А, Б)` after the first argument; this finds the real end.
    pub fn paren_end(&self, from: usize) -> Option<usize> {
        let b = self.text.as_bytes();
        let mut i = from + self.text[from..].find('(')?;
        let mut depth = 0;
        while i < b.len() {
            match b[i] {
                b'"' => {
                    i += 1;
                    while i < b.len() && b[i] != b'"' {
                        i += 1;
                    }
                }
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i + 1);
                    }
                }
                _ => {}
            }
            i += 1;
        }
        None
    }

    /// The range of `Новый ...`, with all arguments of `Новый("Тип", ...)`.
    pub fn new_range(&self, n: Node) -> (Pos, Pos) {
        if n.kind() == "new_expression_method" {
            if let Some(e) = self.paren_end(n.start_byte()) {
                return (self.pos(n.start_position()), self.pos_of_byte(e));
            }
        }
        self.range(n)
    }

    /// From the start of `a` to the end of `b`.
    pub fn span(&self, a: Node, b: Node) -> (Pos, Pos) {
        (self.pos(a.start_position()), self.pos(b.end_position()))
    }

    /// The lines of the text (without line ends).
    pub fn line(&self, i: usize) -> &str {
        let s = self.line_starts[i];
        let e = self
            .line_starts
            .get(i + 1)
            .map_or(self.text.len(), |e| e - 1);
        self.text[s..e].trim_end_matches('\r')
    }

    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    /// Every node of the tree, depth first (named and anonymous).
    pub fn nodes(&self) -> Vec<Node<'_>> {
        let mut out = Vec::new();
        self.walk(|n| out.push(n));
        out
    }

    /// Visit every node, depth first, in source order.
    pub fn walk<'a>(&'a self, mut f: impl FnMut(Node<'a>)) {
        let mut c = self.tree.walk();
        'outer: loop {
            f(c.node());
            if c.goto_first_child() {
                continue;
            }
            loop {
                if c.goto_next_sibling() {
                    continue 'outer;
                }
                if !c.goto_parent() {
                    break 'outer;
                }
            }
        }
    }

    fn index(&self) -> &KindIndex {
        self.index.get_or_init(|| {
            let mut by_kind: std::collections::HashMap<&'static str, Vec<(u32, Node<'static>)>> = Default::default();
            let mut i = 0u32;
            self.walk(|n| {
                // SAFETY: the nodes point into self.tree, which is never replaced after parse and
                // is dropped together with this index; they are handed out only as Node<'self>.
                let n: Node<'static> = unsafe { std::mem::transmute(n) };
                by_kind.entry(n.kind()).or_default().push((i, n));
                i += 1;
            });
            let mut methods: Vec<(u32, Node<'static>)> = ["procedure_definition", "function_definition"]
                .iter()
                .flat_map(|k| by_kind.get(k).into_iter().flatten().copied())
                .collect();
            methods.sort_by_key(|(i, _)| *i);
            KindIndex { by_kind, methods: methods.into_iter().map(|(_, n)| n).collect(), calls: Default::default() }
        })
    }

    /// Every call `Name(...)` or `x.Name(...)`: (its name node, is it global).
    pub fn calls(&self) -> &[(Node<'_>, bool)] {
        let ix = self.index();
        ix.calls.get_or_init(|| {
            ix.by_kind
                .get("method_call")
                .into_iter()
                .flatten()
                .filter_map(|(_, c)| {
                    c.child_by_field_name("name").map(|n| (n, c.prev_sibling().map_or(true, |p| p.kind() != ".")))
                })
                .collect()
        })
    }

    /// Identifiers within a byte range, in text order.
    pub fn identifiers_in(&self, from: usize, to: usize) -> impl Iterator<Item = Node<'_>> + '_ {
        let ids: &[(u32, Node<'static>)] = self.index().by_kind.get("identifier").map_or(&[], |v| v.as_slice());
        let a = ids.partition_point(|(_, n)| n.start_byte() < from);
        ids[a..].iter().map(|(_, n)| *n).take_while(move |n| n.end_byte() <= to)
    }

    /// Nodes of these kinds, in source (depth-first) order.
    pub fn of_kind(&self, kinds: &[&str]) -> Vec<Node<'_>> {
        let ix = self.index();
        let mut found: Vec<(u32, Node<'_>)> = Vec::new();
        let mut seen = 0;
        for k in kinds {
            if kinds[..seen].contains(k) {
                seen += 1;
                continue;
            }
            seen += 1;
            if let Some(v) = ix.by_kind.get(k) {
                found.extend(v.iter().copied());
            }
        }
        if kinds.len() > 1 {
            found.sort_unstable_by_key(|(i, _)| *i);
        }
        found.into_iter().map(|(_, n)| n).collect()
    }

    /// The method (procedure or function) a node is in: a binary search over the methods'
    /// byte ranges instead of walking up the tree.
    pub fn method_of<'a>(&'a self, n: Node<'a>) -> Option<Method<'a>> {
        let ms = &self.index().methods;
        let b = n.start_byte();
        let i = ms.partition_point(|m| m.start_byte() <= b);
        let m = *ms.get(i.checked_sub(1)?)?;
        (n.end_byte() <= m.end_byte() && m.id() != n.id()).then_some(Method(m))
    }

    /// Methods (procedures and functions) of the module.
    pub fn methods(&self) -> Vec<Method<'_>> {
        self.of_kind(&["procedure_definition", "function_definition"])
            .into_iter()
            .map(Method)
            .collect()
    }

    pub fn diag(
        &self,
        code: &'static str,
        sev: Severity,
        range: (Pos, Pos),
        msg: impl Into<String>,
    ) -> Diagnostic {
        Diagnostic {
            code,
            severity: sev,
            range,
            message: msg.into(),
            related: Vec::new(),
        }
    }

    /// Text of a node in lower case, without spaces and comments between tokens (as ANTLR `getText`).
    pub fn compact(&self, n: Node) -> String {
        let mut s = String::new();
        leaves(n, &mut |l| {
            if l.kind() != "line_comment" {
                s.push_str(&self.src(l).to_lowercase())
            }
        });
        s
    }

    /// Comments of the module.
    pub fn comments(&self) -> Vec<Node<'_>> {
        // `////` parses as a comment holding another one: only the outer one counts.
        self.of_kind(&["line_comment"])
            .into_iter()
            .filter(|c| c.parent().is_none_or(|p| p.kind() != "line_comment"))
            .collect()
    }
}

/// Every leaf (token) under a node, in order.
pub fn leaves<'a>(n: Node<'a>, f: &mut impl FnMut(Node<'a>)) {
    if n.child_count() == 0 {
        f(n);
        return;
    }
    let mut c = n.walk();
    for k in n.children(&mut c) {
        leaves(k, f);
    }
}

/// Tokens under a node, comments left out.
pub fn tokens(n: Node) -> Vec<Node> {
    let mut v = Vec::new();
    leaves(n, &mut |l| {
        if l.kind() != "line_comment" {
            v.push(l)
        }
    });
    v
}

/// Children of a node.
pub fn kids(n: Node) -> Vec<Node> {
    let mut c = n.walk();
    n.children(&mut c).collect()
}

/// Named children of a node.
pub fn named(n: Node) -> Vec<Node> {
    let mut c = n.walk();
    n.named_children(&mut c).collect()
}

/// Statements directly inside a block (method, if branch, loop, try part...).
pub fn statements(n: Node) -> Vec<Node> {
    kids(n)
        .into_iter()
        .filter(|k| is_statement(k.kind()))
        .collect()
}

pub fn is_statement(kind: &str) -> bool {
    kind.ends_with("_statement") || kind == "var_definition"
}

/// Ancestors of a node, nearest first.
pub fn ancestors(n: Node) -> impl Iterator<Item = Node> {
    std::iter::successors(n.parent(), |p| p.parent())
}

/// Is a node inside a loop (of this method)?
pub fn in_loop(n: Node) -> bool {
    ancestors(n)
        .take_while(|a| !matches!(a.kind(), "procedure_definition" | "function_definition"))
        .any(|a| {
            matches!(
                a.kind(),
                "for_statement" | "for_each_statement" | "while_statement"
            )
        })
}

/// A procedure or function.
#[derive(Clone, Copy)]
pub struct Method<'a>(pub Node<'a>);

impl<'a> Method<'a> {
    pub fn is_function(&self) -> bool {
        self.0.kind() == "function_definition"
    }
    pub fn name(&self) -> Node<'a> {
        self.0.child_by_field_name("name").unwrap_or(self.0)
    }
    pub fn is_export(&self) -> bool {
        self.0.child_by_field_name("export").is_some()
    }
    pub fn params(&self) -> Vec<Node<'a>> {
        self.0
            .child_by_field_name("parameters")
            .map(|p| {
                named(p)
                    .into_iter()
                    .filter(|k| k.kind() == "parameter")
                    .collect()
            })
            .unwrap_or_default()
    }
    /// The first keyword (`Процедура`/`Функция`, or `Асинх`).
    pub fn keyword(&self) -> Node<'a> {
        self.0.child(0).unwrap_or(self.0)
    }
    /// The closing keyword (`КонецПроцедуры`/`КонецФункции`).
    pub fn end(&self) -> Node<'a> {
        let n = self.0.child_count();
        self.0.child(n.saturating_sub(1)).unwrap_or(self.0)
    }
    pub fn body(&self) -> Vec<Node<'a>> {
        statements(self.0)
    }
    /// Compiler directives and annotations written right before the method (`&НаСервере`...), comments
    /// between them skipped.
    pub fn annotations(&self) -> Vec<Node<'a>> {
        annotations_before(self.0)
    }
    /// The comment block right above the method (its description), top to bottom.
    pub fn description(&self, m: &'a Module) -> Vec<Node<'a>> {
        let anns = self.annotations();
        let first = anns.first().and_then(|a| a.parent()).unwrap_or(self.0);
        let mut out = Vec::new();
        let mut line = first.start_position().row;
        let mut p = first.prev_sibling();
        while let Some(n) = p {
            if n.kind() == "line_comment"
                && n.end_position().row + 1 == line
                && m.line(n.start_position().row)
                    .trim_start()
                    .starts_with("//")
            {
                out.push(n);
                line = n.start_position().row;
                p = n.prev_sibling();
            } else {
                break;
            }
        }
        out.reverse();
        out
    }
}

/// Annotations (`&НаКлиенте`...) right before a method or a variable definition, comments between skipped.
pub fn annotations_before(n: Node) -> Vec<Node> {
    let mut out = Vec::new();
    let mut p = n.prev_sibling();
    while let Some(k) = p {
        // `&Вместо(Имя)` without quotes does not parse: an ERROR node that starts with the annotation.
        if matches!(k.kind(), "preprocessor" | "ERROR")
            && k.child(0).map(|c| c.kind()) == Some("annotation")
        {
            out.push(k.child(0).unwrap());
        } else if k.kind() != "line_comment" {
            break;
        }
        p = k.prev_sibling();
    }
    out.reverse();
    out
}

/// The end of a statement as BSL LS sees it: its `;` when there is one.
pub fn with_semicolon(n: Node) -> Node {
    n.next_sibling().filter(|s| s.kind() == ";").unwrap_or(n)
}

/// Compiler directives.
pub const DIRECTIVES: &[&str] = &[
    "НаКлиенте",
    "AtClient",
    "НаСервере",
    "AtServer",
    "НаСервереБезКонтекста",
    "AtServerNoContext",
    "НаКлиентеНаСервереБезКонтекста",
    "AtClientAtServerNoContext",
    "НаКлиентеНаСервере",
    "AtClientAtServer",
];

/// Is an annotation node a compiler directive?
pub fn is_directive(m: &Module, a: Node) -> bool {
    is_name(m.src(a).trim_start_matches('&').trim(), DIRECTIVES)
}

/// A name compared the way 1C compares it: Russian or English, any case.
pub fn is_name(s: &str, names: &[&str]) -> bool {
    names.iter().any(|n| eq_ci(n, s))
}

/// Equal ignoring case, without allocating.
pub fn eq_ci(a: &str, b: &str) -> bool {
    if a.len() == b.len() && a.as_bytes().eq_ignore_ascii_case(b.as_bytes()) {
        return true;
    }
    if a.is_ascii() && b.is_ascii() {
        return false;
    }
    // Latin and Cyrillic (all of BSL's keywords and nearly all names) lower to one char each: compare char
    // by char without the Unicode tables; anything else falls back to the general comparison.
    fn fold(c: char) -> Option<char> {
        match c {
            'A'..='Z' => Some(c.to_ascii_lowercase()),
            '\u{410}'..='\u{42F}' => char::from_u32(c as u32 + 0x20),
            '\u{400}'..='\u{40F}' => char::from_u32(c as u32 + 0x50),
            '\0'..='\u{7F}' | '\u{430}'..='\u{45F}' => Some(c),
            _ => None,
        }
    }
    let (mut x, mut y) = (a.chars(), b.chars());
    loop {
        match (x.next(), y.next()) {
            (None, None) => return true,
            (Some(p), Some(q)) => match (fold(p), fold(q)) {
                (Some(p), Some(q)) if p == q => continue,
                (Some(_), Some(_)) => return false,
                _ => break,
            },
            // one is longer: only simple chars so far, but the rest may hold chars that lower to two
            _ => break,
        }
    }
    a.chars().flat_map(char::to_lowercase).eq(b.chars().flat_map(char::to_lowercase))
}

/// Uses of the variable `name` in `scope`, in text order: every identifier with that name
/// except method names (`Имя(...)`, `x.Имя(...)`) and declarations.
pub fn var_refs<'a>(m: &Module, scope: Node<'a>, name: &str) -> Vec<Node<'a>> {
    let mut out = Vec::new();
    for l in m.identifiers_in(scope.start_byte(), scope.end_byte()) {
        if !eq_ci(m.src(l), name) {
            continue;
        }
        // Same tree: the index holds nodes of m.tree, and scope is one of them.
        let l: Node<'a> = unsafe { std::mem::transmute(l) };
        let Some(p) = l.parent() else { continue };
        // `#Область Имя`: a region's name is not a variable
        if p.kind() == "preprocessor" || p.parent().is_some_and(|g| g.kind() == "preprocessor" && g.child(0).is_some_and(|c| c.kind() == "PREPROC_REGION_KEYWORD" || c.kind() == "preprocessor")) {
            continue;
        }
        let is_field = |f: &str| p.child_by_field_name(f) == Some(l);
        if (p.kind() == "method_call" && is_field("name"))
            || (matches!(p.kind(), "procedure_definition" | "function_definition" | "parameter") && is_field("name"))
            || matches!(p.kind(), "variable_spec" | "var_statement")
        {
            continue;
        }
        out.push(l);
    }
    out
}

/// `n` is the variable assigned by `n = ...` (not `n.x = ...`).
pub fn is_definition(n: Node) -> bool {
    n.parent().is_some_and(|p| p.kind() == "assignment_statement" && p.child_by_field_name("left") == Some(n))
}

/// Identifiers that create a variable by assignment (`Имя = ...` where no `Перем`, parameter or earlier
/// assignment of the scope declared it), in text order: in methods and in the module body.
pub fn implicit_definitions<'a>(m: &'a Module) -> Vec<Node<'a>> {
    fn preorder(n: Node) -> Vec<Node> {
        let mut out = Vec::new();
        let mut stack = vec![n];
        while let Some(x) = stack.pop() {
            out.push(x);
            let mut c = x.walk();
            let ks: Vec<Node> = x.named_children(&mut c).collect();
            stack.extend(ks.into_iter().rev());
        }
        out
    }
    let root = m.tree.root_node();
    let in_method = |n: Node| ancestors(n).any(|a| matches!(a.kind(), "procedure_definition" | "function_definition"));
    let mut module_vars = std::collections::HashSet::new();
    for d in m.of_kind(&["var_definition"]) {
        if in_method(d) {
            continue;
        }
        for spec in kids(d).into_iter().filter(|k| k.kind() == "variable_spec") {
            if let Some(n) = spec.child_by_field_name("name") {
                module_vars.insert(m.src(n).to_lowercase());
            }
        }
    }
    let mut out = Vec::new();
    for f in m.methods() {
        let mut known = module_vars.clone();
        for p in f.params() {
            if let Some(n) = p.child_by_field_name("name") {
                known.insert(m.src(n).to_lowercase());
            }
        }
        for x in preorder(f.0) {
            if x.kind() == "var_statement" {
                let mut c = x.walk();
                for n in x.children_by_field_name("var_name", &mut c) {
                    known.insert(m.src(n).to_lowercase());
                }
            } else if x.kind() == "identifier" && is_definition(x) && known.insert(m.src(x).to_lowercase()) {
                out.push(x);
            }
        }
    }
    let mut known = module_vars;
    let mut stack = vec![root];
    while let Some(x) = stack.pop() {
        if matches!(x.kind(), "procedure_definition" | "function_definition") {
            continue;
        }
        if x.kind() == "identifier" && is_definition(x) && known.insert(m.src(x).to_lowercase()) {
            out.push(x);
        }
        let mut c = x.walk();
        let ks: Vec<Node> = x.named_children(&mut c).collect();
        stack.extend(ks.into_iter().rev());
    }
    out.sort_by_key(|n| n.start_byte());
    out
}

#[cfg(test)]
mod eq_ci_tests {
    use super::eq_ci;

    fn slow(a: &str, b: &str) -> bool {
        a.chars().flat_map(char::to_lowercase).eq(b.chars().flat_map(char::to_lowercase))
    }

    #[test]
    fn fast_path_agrees_with_unicode_lowering() {
        let words = [
            "Если", "ЕСЛИ", "если", "ЕслИ", "Ёлка", "ёЛКА", "елка", "КонецЕсли", "КонецЕсли_", "Тогда", "ТОГДА1", "If", "IF",
            "", "А", "a", "Ђ", "ђ", "Ѐ", "ѐ", "İ", "i\u{307}", "ǅ", "ǆ", "Σ", "σ", "ς", "Straße", "STRASSE", "ẞ", "ß",
            "ПЕРЕМЕННАЯ_X", "переменная_x", "КонецПроцедуры", "КонецПроцедурыИ",
        ];
        for a in words {
            for b in words {
                assert_eq!(eq_ci(a, b), slow(a, b), "{a:?} vs {b:?}");
            }
        }
    }
}
