//! Port of tools/edt-xml/warn.mjs: conversion warnings (loss / guess / drop), one per file and case.
use std::cell::RefCell;
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct Warning {
    pub file: String,
    pub kind: String,
    pub code: String,
    pub detail: String,
}

thread_local! {
    static CURRENT: RefCell<String> = const { RefCell::new(String::new()) };
    static SEEN: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static LIST: RefCell<Vec<Warning>> = const { RefCell::new(Vec::new()) };
}

pub fn warn_file(rel: &str) {
    CURRENT.with(|c| *c.borrow_mut() = rel.into());
    SEEN.with(|s| s.borrow_mut().clear());
}

pub fn warn(kind: &str, code: &str, detail: &str) {
    let k = format!("{kind} {code} {detail}");
    if !SEEN.with(|s| s.borrow_mut().insert(k)) {
        return;
    }
    let file = CURRENT.with(|c| c.borrow().clone());
    LIST.with(|l| {
        l.borrow_mut().push(Warning {
            file,
            kind: kind.into(),
            code: code.into(),
            detail: detail.into(),
        })
    });
}

/// Предупреждения рабочих потоков - в список этого потока, по порядку файлов.
pub fn extend(ws: Vec<Warning>) {
    LIST.with(|l| l.borrow_mut().extend(ws));
}

pub fn take() -> Vec<Warning> {
    LIST.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

pub fn format(ws: &[Warning], samples: usize) -> Vec<String> {
    if ws.is_empty() {
        return vec![];
    }
    let mut groups: Vec<(String, Vec<&Warning>)> = Vec::new();
    for w in ws {
        let k = format!("{} {}", w.kind, w.code);
        match groups.iter_mut().find(|(g, _)| *g == k) {
            Some((_, v)) => v.push(w),
            None => groups.push((k, vec![w])),
        }
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.1.len()));
    let files: HashSet<&str> = ws.iter().map(|w| w.file.as_str()).collect();
    let mut out = vec![format!("предупреждений: {} (файлов {})", ws.len(), files.len())];
    for (k, g) in groups {
        out.push(format!("  {:>6}  {k}", g.len()));
        for w in g.iter().take(samples) {
            out.push(format!(
                "            {}{}",
                w.file,
                if w.detail.is_empty() {
                    String::new()
                } else {
                    format!(": {}", w.detail)
                }
            ));
        }
    }
    out
}
