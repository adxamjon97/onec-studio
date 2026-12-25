//! Проверка BSL для edtconv: правила BSL Language Server, перенесённые на tree-sitter-bsl.
//! Лицензия крейта - LGPL-3.0-or-later (см. NOTICE.md).
//!
//! * [`module`]: один разобранный модуль (текст, дерево, позиции UTF-16) и общие помощники правил
//! * [`diag`]: замечание и его уровень (ошибка / предложение)
//! * [`rules`]: правила, каждое в своём файле
pub mod config;
pub mod diag;
pub mod module;
pub mod plugin;
pub use tree_sitter;
pub mod rules;
pub mod settings;
pub mod sdbl;
pub mod spell;

pub use diag::{Diagnostic, Level, Severity};
pub use module::Module;

/// Все правила по одному модулю (или только `only`, если не пусто).
pub fn check(m: &Module, only: &[String]) -> Vec<Diagnostic> {
    let mut out: Vec<Diagnostic> = rules::ALL
        .iter()
        .filter(|r| {
            if only.is_empty() {
                settings::on(r.key, r.default_on)
            } else {
                only.iter().any(|k| k == r.key)
            }
        })
        // A rule only for some kinds of modules (or only for OneScript) is skipped elsewhere.
        .filter(|r| rules::applies(r.key, &m.path))
        .flat_map(|r| (r.check)(m, r))
        .collect();
    out.sort_by_key(|d| (d.range.0, d.range.1));
    out
}

/// Ошибки разбора текста модуля (ParseError).
pub fn parse_errors(text: &str) -> Vec<Diagnostic> {
    check(&Module::parse("", text), &["ParseError".to_string()])
}
pub mod types;
