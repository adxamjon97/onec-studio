//! AllFunctionPathMustHaveReturn: a function that returns somewhere, but can also run off its end.
//! BSL LS builds a control flow graph and looks at what reaches the exit; here the same is done on the
//! syntax tree: what the last statement of a block leaves behind (default settings: loops run at least
//! once, an `ИначеЕсли` without `Иначе` counts, `#Если` without `#Иначе` counts).
use super::Rule;
use crate::module::{ancestors, kids};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "AllFunctionPathMustHaveReturn", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };
const MSG: &str = "Не все пути выполнения функции возвращают значение";
const LOOPS: &[&str] = &["for_statement", "for_each_statement", "while_statement"];

/// A whole `#Если ... #КонецЕсли` among statements. One that wraps `ИначеЕсли` branches is cut by the
/// grammar (its `#КонецЕсли` is missing): BSL LS does not see it as a branch either.
fn is_preproc_if(n: Node) -> bool {
    n.kind() == "preprocessor"
        && n.child(0).is_some_and(|c| c.kind() == "PREPROC_IF_KEYWORD")
        && kids(n).iter().any(|c| c.kind() == "PREPROC_ENDIF_KEYWORD" && c.end_byte() > c.start_byte())
}

/// Statements of a block, `#Область` lines being transparent.
fn block(nodes: Vec<Node>) -> Vec<Node> {
    let mut out = Vec::new();
    for k in nodes {
        if k.kind() == "preprocessor" && !is_preproc_if(k) {
            out.extend(block(kids(k)));
        } else if is_preproc_if(k) || (k.kind().ends_with("_statement") && k.kind() != "empty_statement") {
            out.push(k);
        }
    }
    out
}

/// Can the code after this block's last statement be reached by falling off the end, in a way
/// BSL LS reports?
fn falls(stmts: &[Node]) -> bool {
    stmts.last().is_some_and(|s| falls_after(*s))
}

fn falls_after(n: Node) -> bool {
    match n.kind() {
        "return_statement" | "rise_error_statement" | "goto_statement" | "continue_statement" => false,
        "if_statement" => {
            let ks = kids(n);
            let then: Vec<Node> = ks.iter().copied().take_while(|k| !matches!(k.kind(), "elseif_clause" | "else_clause")).collect();
            let elifs: Vec<Node> = ks.iter().copied().filter(|k| k.kind() == "elseif_clause").collect();
            let els = ks.iter().copied().find(|k| k.kind() == "else_clause");
            falls(&block(then))
                || elifs.iter().any(|e| falls(&block(kids(*e))))
                || els.is_some_and(|e| falls(&block(kids(e))))
                || (els.is_none() && !elifs.is_empty())
        }
        "for_statement" | "for_each_statement" | "while_statement" => {
            // The loop itself never counts; a `Прервать` of this loop leads to the exit.
            let mut found = false;
            let mut stack = kids(n);
            while let Some(x) = stack.pop() {
                if x.kind() == "break_statement" && ancestors(x).find(|a| LOOPS.contains(&a.kind())) == Some(n) {
                    found = true;
                }
                stack.extend(kids(x));
            }
            found
        }
        "try_statement" => {
            let ks = kids(n);
            let at = ks.iter().position(|k| k.kind() == "EXCEPT_KEYWORD").unwrap_or(ks.len());
            falls(&block(ks[..at].to_vec())) || falls(&block(ks[at..].to_vec()))
        }
        "preprocessor" => {
            let mut parts: Vec<Vec<Node>> = vec![Vec::new()];
            let mut has_else = false;
            for k in kids(n) {
                match k.kind() {
                    "PREPROC_ELSIF_KEYWORD" => parts.push(Vec::new()),
                    "PREPROC_ELSE_KEYWORD" => {
                        has_else = true;
                        parts.push(Vec::new())
                    }
                    _ => parts.last_mut().unwrap().push(k),
                }
            }
            !has_else || parts.into_iter().any(|p| falls(&block(p)))
        }
        _ => true,
    }
}

fn broken(n: Node) -> bool {
    let mut stack = vec![n];
    while let Some(x) = stack.pop() {
        if x.kind() == "PREPROC_ENDIF_KEYWORD" && x.end_byte() == x.start_byte() || x.kind() == "ERROR" {
            return true;
        }
        stack.extend(kids(x));
    }
    false
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods().into_iter().filter(|f| f.is_function()) {
        let node = f.0;
        let ks = kids(node);
        if !ks.iter().any(|k| k.kind() == "ENDFUNCTION_KEYWORD") {
            continue;
        }
        let mut has_return = false;
        let mut stack = ks.clone();
        while let Some(x) = stack.pop() {
            has_return |= x.kind() == "RETURN_KEYWORD";
            stack.extend(kids(x));
        }
        if !has_return {
            continue;
        }
        // `#Если` around `ИначеЕсли` branches breaks the tree; BSL LS ignores such lines, so read the
        // function again without its `#Если`/`#Иначе`/`#КонецЕсли` lines.
        let fall = if broken(node) {
            let mut bytes = m.text.clone().into_bytes();
            let (a, b) = (node.start_byte(), node.end_byte());
            let mut pos = 0;
            for line in m.text.split_inclusive('\n') {
                let t = line.trim_start().to_lowercase();
                let preproc = ["#если", "#иначе", "#конецесли", "#if", "#else", "#endif"].iter().any(|p| t.starts_with(p));
                if preproc && pos >= a && pos < b {
                    for x in &mut bytes[pos..pos + line.trim_end().len()] {
                        *x = b' ';
                    }
                }
                pos += line.len();
            }
            let again = Module::parse(m.path.clone(), &String::from_utf8(bytes).unwrap_or_default());
            let f2 = again.methods().into_iter().find(|x| x.0.start_byte() == a);
            f2.is_some_and(|f2| falls(&block(kids(f2.0))))
        } else {
            falls(&block(ks))
        };
        if fall {
            out.push(r.node(m, f.name(), MSG));
        }
    }
    out
}
