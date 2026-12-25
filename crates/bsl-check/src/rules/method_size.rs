//! MethodSize: a method longer than 200 lines.
use super::Rule;
use crate::module::kids;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "MethodSize", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };
/// BSL LS parameter `maxMethodSize`, default 200.
fn max() -> usize {
    crate::settings::int("MethodSize", "maxMethodSize", 200)
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods() {
        // The body: from the first token after the parameters (or Экспорт) to the last before the end keyword.
        let ks: Vec<_> = kids(f.0).into_iter().filter(|k| k.kind() != "line_comment").collect();
        let head = ks.iter().position(|k| k.kind() == "parameters").map(|p| if ks.get(p + 1).is_some_and(|k| k.kind() == "EXPORT_KEYWORD") { p + 1 } else { p });
        let Some(h) = head else { continue };
        let body = &ks[h + 1..ks.len().saturating_sub(1)];
        if !body.iter().any(|k| crate::module::is_statement(k.kind()) || k.kind() == "preprocessor") {
            continue;
        }
        let size = body.last().unwrap().end_position().row - body.first().unwrap().start_position().row;
        if size > max() {
            let name = f.name();
            out.push(r.node(m, name, format!("Длина метода \"{}\" равна {size}, что больше установленного лимита в {} строк", m.src(name), max())));
        }
    }
    out
}
