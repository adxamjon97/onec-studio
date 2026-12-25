//! WrongHttpServiceHandler / WrongWebServiceHandler: the handlers named in the service's metadata (URL
//! template methods, web service operations) exist in its module; an HTTP handler has one parameter.
use super::Rule;
use crate::types::meta::for_path;
use crate::{Diagnostic, Module};
use std::path::Path;

/// A handler in the metadata: (URL template or "", method or operation, handler; None or "" = not set).
type Entry = (String, String, Option<String>);

const CONTAINERS: &[&str] = &["URLTemplate", "urlTemplates", "Method", "methods", "Operation", "operations"];

/// The elements of an XML text: (start, end, closing, name, self-closing); not `<?…>`, `<!…>`.
fn tags(text: &str) -> Vec<(usize, usize, bool, String, bool)> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(p) = text[i..].find('<') {
        let start = i + p;
        let Some(q) = text[start..].find('>') else { break };
        let end = start + q + 1;
        let inner = &text[start + 1..end - 1];
        if !inner.starts_with(['?', '!']) {
            let close = inner.starts_with('/');
            let empty = inner.ends_with('/');
            let name: String = inner.trim_start_matches('/').chars().take_while(|c| !c.is_whitespace() && *c != '/').collect();
            out.push((start, end, close, name, empty));
        }
        i = end;
    }
    out
}

/// The handlers of an HTTP or web service object file (XML dump or EDT).
fn entries(text: &str) -> Vec<Entry> {
    // tag, name, handler
    let mut stack: Vec<(String, Option<String>, Option<String>)> = Vec::new();
    let mut out = Vec::new();
    let mut last = 0;
    for (start, end, close, name, empty) in tags(text) {
        let value = || text[last..start].trim().to_string();
        let container = |stack: &[(String, Option<String>, Option<String>)], ops: bool| {
            stack.iter().rposition(|f| CONTAINERS.contains(&f.0.as_str()) && (!ops || matches!(f.0.as_str(), "Method" | "methods" | "Operation" | "operations")))
        };
        if close || empty {
            let v = if empty { String::new() } else { value() };
            match name.as_str() {
                "Name" | "name" => {
                    if let Some(i) = container(&stack, false) {
                        stack[i].1.get_or_insert(v);
                    }
                }
                "Handler" | "handler" | "ProcedureName" | "procedureName" => {
                    if let Some(i) = container(&stack, true) {
                        stack[i].2 = Some(v);
                    }
                }
                _ => {}
            }
            if close {
                if let Some(i) = stack.iter().rposition(|f| f.0 == name) {
                    let f = stack[i].clone();
                    stack.truncate(i);
                    if matches!(f.0.as_str(), "Method" | "methods" | "Operation" | "operations") {
                        let tpl = stack.iter().rev().find(|t| matches!(t.0.as_str(), "URLTemplate" | "urlTemplates")).and_then(|t| t.1.clone()).unwrap_or_default();
                        out.push((tpl, f.1.unwrap_or_default(), f.2));
                    }
                }
            }
        } else if !name.starts_with('?') {
            stack.push((name, None, None));
        }
        last = end;
    }
    out
}

/// The service of a module file: its folder kind, name and object file.
fn service(m: &Module, dir: &str) -> Option<(String, Vec<Entry>)> {
    let meta = for_path(&m.path)?;
    let p = Path::new(&m.path);
    let folder = if meta.edt { p.parent()? } else { p.parent()?.parent()? };
    if folder.parent()?.file_name()? != dir || p.file_name()? != "Module.bsl" {
        return None;
    }
    let name = folder.file_name()?.to_string_lossy().to_string();
    let file = if meta.edt { folder.join(format!("{name}.mdo")) } else { folder.with_extension("xml") };
    let text = std::fs::read_to_string(file).ok()?;
    Some((name, entries(&text)))
}

fn method<'a>(m: &'a Module, name: &str) -> Option<crate::module::Method<'a>> {
    m.methods().into_iter().find(|f| m.src(f.name()).to_lowercase() == name.to_lowercase())
}

const START: ((usize, usize), (usize, usize)) = ((0, 0), (0, 1));

pub mod http {
    use super::*;
    pub static RULE: Rule = Rule { key: "WrongHttpServiceHandler", kind: "ERROR", severity: "CRITICAL", default_on: true, check };

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        let Some((svc, list)) = service(m, "HTTPServices") else { return out };
        for (tpl, meth, handler) in list {
            let reference = format!("HTTPService.{svc}.URLTemplate.{tpl}.Method.{meth}");
            match handler.filter(|h| !h.is_empty()) {
                None => out.push(r.at(m, START, format!("Задайте обработчик http-сервиса \"{reference}\""))),
                Some(h) => match method(m, &h) {
                    None => out.push(r.at(m, START, format!("Создайте функцию-обработчик \"{h}\" или исправьте некорректный обработчик http-сервиса \"{reference}\""))),
                    Some(f) if f.params().len() != 1 => {
                        out.push(r.node(m, f.name(), format!("Задайте всего один параметр у обработчика \"{h}\" для http-сервиса \"{reference}\"")))
                    }
                    _ => {}
                },
            }
        }
        out
    }
}

pub mod web {
    use super::*;
    pub static RULE: Rule = Rule { key: "WrongWebServiceHandler", kind: "ERROR", severity: "CRITICAL", default_on: true, check };

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        let Some((svc, list)) = service(m, "WebServices") else { return out };
        for (_, op, handler) in list {
            match handler.filter(|h| !h.is_empty()) {
                None => out.push(r.at(m, START, format!("Задайте обработчик операции \"{op}\" web-сервиса \"{svc}\""))),
                Some(h) if method(m, &h).is_none() => {
                    out.push(r.at(m, START, format!("Создайте функцию-обработчик \"{h}\" или исправьте некорректный обработчик операции \"{op}\" web-сервиса \"{svc}\"")))
                }
                _ => {}
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edt_entries() {
        let t = "<mdclass:HTTPService>\n<name>С</name>\n<urlTemplates>\n<name>Т</name>\n<template>/t</template>\n<methods>\n<name>GET</name>\n<handler>ТGET</handler>\n</methods>\n<methods>\n<name>POST</name>\n</methods>\n</urlTemplates>\n</mdclass:HTTPService>";
        assert_eq!(entries(t), vec![("Т".into(), "GET".into(), Some("ТGET".into())), ("Т".into(), "POST".into(), None)]);
        let w = "<mdclass:WebService>\n<name>W</name>\n<operations>\n<name>Оп</name>\n<procedureName>П</procedureName>\n<parameters>\n<name>Пар</name>\n</parameters>\n</operations>\n</mdclass:WebService>";
        assert_eq!(entries(w), vec![(String::new(), "Оп".into(), Some("П".into()))]);
    }
}
