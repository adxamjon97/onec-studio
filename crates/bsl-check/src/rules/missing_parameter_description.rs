//! MissingParameterDescription: the method description does not describe its parameters one to one.
use super::doc::method_doc;
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "MissingParameterDescription", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods() {
        let Some(doc) = method_doc(m, &f) else { continue };
        let params: Vec<_> = f.params().into_iter().filter_map(|p| p.child_by_field_name("name")).collect();
        let name = f.name();
        if params.is_empty() && doc.params.is_empty() {
            continue;
        }
        let extra_msg = |names: Vec<&str>| format!("Необходимо удалить описания параметров \"{}\", отсутствующих в сигнатуре метода", names.join(", "));
        if params.is_empty() {
            out.push(r.node(m, name, extra_msg(doc.params.iter().map(|p| p.0.as_str()).collect())));
            continue;
        }
        if doc.params.is_empty() {
            if !doc.links {
                out.push(r.node(m, name, "Необходимо добавить описание всех параметров метода"));
            }
            continue;
        }
        let mut left: Vec<Option<&(String, bool)>> = doc.params.iter().map(Some).collect();
        let mut missing = false;
        for p in &params {
            let pn = m.src(*p).to_lowercase();
            // the first description with that name
            let Some(d) = doc.params.iter().find(|d| d.0.to_lowercase() == pn) else {
                out.push(r.node(m, *p, format!("Необходимо добавить описание параметра \"{}\"", m.src(*p))));
                missing = true;
                continue;
            };
            if !d.1 {
                out.push(r.node(m, *p, format!("Необходимо добавить описание типа параметра \"{}\"", m.src(*p))));
            }
            if let Some(slot) = left.iter_mut().find(|x| x.is_some_and(|x| std::ptr::eq(x, d))) {
                *slot = None;
            }
        }
        let extra: Vec<&str> = left.iter().flatten().map(|d| d.0.as_str()).collect();
        if !extra.is_empty() {
            missing = true;
            out.push(r.node(m, name, extra_msg(extra)));
        }
        if !missing {
            let a: Vec<String> = doc.params.iter().map(|d| d.0.to_lowercase()).collect();
            let b: Vec<String> = params.iter().map(|p| m.src(*p).to_lowercase()).collect();
            if a != b {
                out.push(r.node(m, name, "Необходимо исправить порядок описаний параметров"));
            }
        }
    }
    out
}
