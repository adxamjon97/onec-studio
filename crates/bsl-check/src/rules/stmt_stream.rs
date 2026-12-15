//! Statements in the order BSL LS visits them (pre-order), as its `visitStatement` sees them: compound and
//! simple statements, a lone `;`, and preprocessor lines inside code. Used by rules that track "the statement
//! after X".
use crate::module::{is_statement, kids};
use crate::Module;
use tree_sitter::Node;

pub enum Ev<'a> {
    /// A statement (`node`; `start` - its first token kind).
    Stmt(Node<'a>),
    /// A preprocessor line (`#Область`, `#КонецЕсли`...): a statement too.
    #[allow(dead_code)]
    Preproc(Node<'a>),
    /// `Исключение` starts.
    Except,
    /// The body of a method ends.
    MethodEnd,
}

pub fn events(m: &Module) -> Vec<Ev<'_>> {
    fn go<'a>(n: Node<'a>, out: &mut Vec<Ev<'a>>) {
        for k in kids(n) {
            let t = k.kind();
            if t == "preprocessor" {
                if k.child(0).is_some_and(|c| c.kind() == "annotation") {
                    continue;
                }
                out.push(Ev::Preproc(k));
                go(k, out);
                continue;
            }
            if t.starts_with("PREPROC_")
                && t != "PREPROC_REGION_KEYWORD"
                && t != "PREPROC_IF_KEYWORD"
            {
                out.push(Ev::Preproc(k));
                continue;
            }
            if t == "EXCEPT_KEYWORD" {
                out.push(Ev::Except);
                continue;
            }
            if matches!(t, "procedure_definition" | "function_definition") {
                go(k, out);
                out.push(Ev::MethodEnd);
                continue;
            }
            if is_statement(t) && t != "var_definition" && t != "label_statement" {
                out.push(Ev::Stmt(k));
            }
            if !k.is_named() || k.child_count() == 0 {
                continue;
            }
            if is_statement(t) || matches!(t, "elseif_clause" | "else_clause") {
                go(k, out);
            }
        }
    }
    let mut out = Vec::new();
    go(m.tree.root_node(), &mut out);
    out
}

/// A statement that is just a global call: its name.
pub fn global_call_name<'a>(m: &'a Module, s: Node) -> Option<&'a str> {
    if s.kind() != "call_statement" {
        return None;
    }
    let c = s.named_child(0)?;
    (c.kind() == "method_call").then(|| m.src(c.child_by_field_name("name").unwrap()))
}
