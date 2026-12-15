//! EmptyRegion: a region with no code (only other empty regions and comments).
use super::Rule;
use crate::module::kids;
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "EmptyRegion", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

pub fn is_region(n: Node) -> bool {
    n.kind() == "preprocessor" && n.child(0).is_some_and(|k| k.kind() == "PREPROC_REGION_KEYWORD")
}

/// Does a region hold anything but regions, comments and empty statements?
fn has_code(n: Node) -> bool {
    kids(n).into_iter().skip(1).any(|k| match k.kind() {
        "PREPROC_ENDREGION_KEYWORD" | "PREPROC_REGION_KEYWORD" | "line_comment" | "identifier" => false,
        "empty_statement" | ";" => false,
        _ if is_region(k) => has_code(k),
        _ => true,
    })
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    m.of_kind(&["preprocessor"])
        .into_iter()
        .filter(|n| is_region(*n) && !has_code(*n))
        .map(|n| {
            let name = n.child_by_field_name("name").map_or("", |x| m.src(x));
            r.node(m, n, format!("Область \"{name}\" не содержит функций или процедур"))
        })
        .collect()
}
