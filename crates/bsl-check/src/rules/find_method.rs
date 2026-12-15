//! Shared by the rules that look for calls of certain methods (as AbstractFindMethodDiagnostic of BSL LS).
use crate::Module;
use tree_sitter::Node;

/// A call `Name(...)` or `x.Name(...)`: (its name node, is it global).
pub fn calls(m: &Module) -> Vec<(Node<'_>, bool)> {
    m.calls().to_vec()
}

/// Calls whose name is one of `names` (any case).
pub fn named_calls<'a>(m: &'a Module, names: &[&str]) -> Vec<(Node<'a>, bool)> {
    m.calls().iter().filter(|(n, _)| crate::module::is_name(m.src(*n), names)).copied().collect()
}

/// A rule that marks the name of every call of one of `names`: global calls (`global`), calls on an object
/// (`member`), or both.
pub fn mark_calls(
    m: &Module,
    r: &super::Rule,
    names: &[&str],
    global: bool,
    member: bool,
    msg: &str,
) -> Vec<crate::Diagnostic> {
    named_calls(m, names)
        .into_iter()
        .filter(|(_, g)| if *g { global } else { member })
        .map(|(n, _)| r.node(m, n, msg))
        .collect()
}
