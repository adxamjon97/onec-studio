//! SelectionLoopBreak (1C tip): `Пока Выборка.Следующий() Цикл ... Прервать; КонецЦикла` — a loop over a
//! selection that always stops after the first record. `Если Выборка.Следующий() Тогда ... КонецЕсли` says that
//! only one record is expected.
use super::Rule;
use crate::module::{kids, statements};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "SelectionLoopBreak", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };

/// `Выборка.Следующий()` (or `.Next()`), alone.
fn next_call(m: &Module, n: Node) -> Option<String> {
    let t: String = m.src(n).chars().filter(|c| !c.is_whitespace()).collect();
    let l = t.to_lowercase();
    let base = l.strip_suffix(".следующий()").or_else(|| l.strip_suffix(".next()"))?;
    (!base.is_empty() && base.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.')).then(|| t[..t.len() - (l.len() - base.len())].to_string())
}

/// A `Продолжить` of this loop (not of a loop inside it).
fn continues(n: Node) -> bool {
    kids(n).into_iter().any(|k| match k.kind() {
        "continue_statement" => true,
        "while_statement" | "for_statement" | "for_each_statement" => false,
        _ => continues(k),
    })
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for w in m.of_kind(&["while_statement"]) {
        let Some(cond) = kids(w).into_iter().find(|k| k.kind() == "expression") else { continue };
        let Some(sel) = next_call(m, cond) else { continue };
        let body = statements(w);
        if body.last().is_some_and(|s| s.kind() == "break_statement") && !continues(w) {
            out.push(r.at(
                m,
                (m.pos_of_byte(w.start_byte()), m.range(cond).1),
                format!("Цикл по выборке всегда прерывается на первой записи: прочитайте её через «Если {sel}.Следующий() Тогда»"),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_record_loop() {
        let text = "Процедура А(Выборка)\n\tПока Выборка.Следующий() Цикл\n\t\tА = Выборка.Поле;\n\t\tПрервать;\n\tКонецЦикла;\n\tПока Выборка.Следующий() Цикл\n\t\tЕсли Выборка.Поле = 1 Тогда\n\t\t\tПрервать;\n\t\tКонецЕсли;\n\tКонецЦикла;\n\tПока Выборка.Следующий() Цикл\n\t\tЕсли А Тогда\n\t\t\tПродолжить;\n\t\tКонецЕсли;\n\t\tПрервать;\n\tКонецЦикла;\nКонецПроцедуры\n";
        let m = Module::parse("a.bsl", text);
        let got: Vec<_> = check(&m, &RULE).into_iter().map(|d| (d.range.0, d.message)).collect();
        assert_eq!(got, vec![((1, 1), "Цикл по выборке всегда прерывается на первой записи: прочитайте её через «Если Выборка.Следующий() Тогда»".to_string())]);
    }
}
