//! UsingFindElementByString: `НайтиПоНаименованию("...")`, `НайтиПоКоду("...")`, `НайтиПоНомеру(...)` with a literal.
use super::{find_method::named_calls, Rule};
use crate::module::{kids, named};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "UsingFindElementByString", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let names = ["НайтиПоНаименованию", "FindByDescription", "НайтиПоКоду", "FindByCode", "НайтиПоНомеру", "FindByNumber"];
    let mut out = Vec::new();
    for (n, g) in named_calls(m, &names) {
        if g {
            continue;
        }
        let call = n.parent().unwrap();
        let Some(args) = call.child_by_field_name("arguments") else { continue };
        let first = kids(args).into_iter().nth(1);
        let literal = match first {
            None => true,
            Some(f) if f.kind() == ")" || f.kind() == "," || f.kind() == "omitted_argument" => true,
            Some(f) => {
                let mut t = Vec::new();
                crate::module::leaves(f, &mut |l| t.push(l));
                t.first().is_some_and(|l| l.kind() == "\"" || l.kind() == "number" || l.kind() == "string" || l.parent().is_some_and(|p| p.kind() == "string"))
            }
        };
        let _ = named;
        if literal {
            out.push(r.node(m, call, format!("Не следует использовать  метод \"{}\" и поиск по строке", m.src(n))));
        }
    }
    out
}
