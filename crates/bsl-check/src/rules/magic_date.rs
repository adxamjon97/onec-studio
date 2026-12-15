//! MagicDate: a date literal (or a date in a string) in the code instead of a named value.
use super::magic::{argument_of, date_call, in_default_value, into_structure_or_map};
use super::Rule;
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "MagicDate", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };
const AUTHORIZED: &[&str] = &["00010101", "00010101000000", "000101010000"];

fn num(s: &str) -> u32 {
    s.trim_start_matches('0').parse().unwrap_or(0)
}

/// `"ГГГГММДД"` or `"ГГГГММДДччммсс"` that is a real date.
fn date_string(s: &str) -> bool {
    let d = &s[1..s.len() - 1];
    if !(d.len() == 8 || d.len() == 14) || !d.bytes().all(|b| b.is_ascii_digit()) || !(b'0'..=b'3').contains(&d.as_bytes()[0]) {
        return false;
    }
    let (y, mo, da) = (num(&d[0..4]), num(&d[4..6]), num(&d[6..8]));
    if !(1..=9999).contains(&y) || !(1..=12).contains(&mo) || !(1..=31).contains(&da) {
        return false;
    }
    d.len() == 8 || (num(&d[8..10]) <= 24 && num(&d[10..12]) <= 60 && num(&d[12..14]) <= 60)
}

/// `Х = Дата("20200101");`: a date written through `Дата()` straight into a variable.
fn assigned_date(m: &Module, e: Node) -> bool {
    let Some((call, _, args)) = argument_of(e) else { return false };
    if !date_call(m, call) || args.len() != 1 {
        return false;
    }
    let Some(ce) = call.parent().filter(|p| p.kind() == "expression") else { return false };
    ce.parent().is_some_and(|p| p.kind() == "assignment_statement")
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for n in m.of_kind(&["date", "string"]) {
        let text = m.src(n);
        let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
        if text.is_empty() || AUTHORIZED.contains(&digits.as_str()) {
            continue;
        }
        if n.kind() == "string" && !date_string(text) {
            continue;
        }
        if in_default_value(n) {
            continue;
        }
        let Some(c) = n.parent().filter(|c| c.kind() == "const_expression") else { continue };
        // The literal alone in its expression; inside a longer expression there is no exception.
        let e = c.parent().filter(|e| e.kind() == "expression" && !e.parent().is_some_and(|p| matches!(p.kind(), "binary_expression" | "unary_expression")));
        if let Some(e) = e {
            if into_structure_or_map(m, e)
                || e.parent().is_some_and(|p| matches!(p.kind(), "assignment_statement" | "return_statement"))
                || assigned_date(m, e)
            {
                continue;
            }
        }
        out.push(r.node(
            m,
            n,
            format!("Создайте переменную с понятным названием, присвойте ей значение \"{text}\" и используйте эту константу вместо магической даты."),
        ));
    }
    out
}
