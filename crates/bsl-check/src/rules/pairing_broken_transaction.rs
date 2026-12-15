//! PairingBrokenTransaction: НачатьТранзакцию without ЗафиксироватьТранзакцию / ОтменитьТранзакцию in a method.
use super::find_method::calls;
use super::Rule;
use crate::module::{is_name};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "PairingBrokenTransaction", kind: "ERROR", severity: "MAJOR", default_on: true, check };

const BEGIN: &[&str] = &["НачатьТранзакцию", "BeginTransaction"];

fn pair(name: &str) -> &'static str {
    match name.to_uppercase().as_str() {
        "НАЧАТЬТРАНЗАКЦИЮ" => "",
        "ЗАФИКСИРОВАТЬТРАНЗАКЦИЮ" | "ОТМЕНИТЬТРАНЗАКЦИЮ" => "НачатьТранзакцию",
        "COMMITTRANSACTION" | "ROLLBACKTRANSACTION" => "BeginTransaction",
        _ => "",
    }
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    // Global calls, grouped by method (in order): one pass instead of methods × calls.
    let mut by_method: std::collections::HashMap<usize, Vec<tree_sitter::Node>> = Default::default();
    for (n, g) in calls(m) {
        if let Some(f) = m.method_of(n).filter(|_| g) {
            by_method.entry(f.0.id()).or_default().push(n);
        }
    }
    for f in m.methods() {
        let Some(mine) = by_method.get(&f.0.id()) else { continue };
        for (other, other_en) in [("ЗафиксироватьТранзакцию", "CommitTransaction"), ("ОтменитьТранзакцию", "RollbackTransaction")] {
            let mut begins = std::collections::VecDeque::new();
            for n in mine {
                let name = m.src(*n);
                if is_name(name, BEGIN) {
                    begins.push_back(*n);
                } else if is_name(name, &[other, other_en]) {
                    if begins.pop_front().is_none() {
                        out.push(r.node(m, n.parent().unwrap(), format!("Отсутствует парный вызов \"{}\" для метода \"{name}\"", pair(name))));
                    }
                }
            }
            for b in begins {
                let name = m.src(b);
                let want = if name.chars().next().is_some_and(|c| c.is_ascii()) { other_en } else { other };
                out.push(r.node(m, b.parent().unwrap(), format!("Отсутствует парный вызов \"{want}\" для метода \"{name}\"")));
            }
        }
    }
    out
}
