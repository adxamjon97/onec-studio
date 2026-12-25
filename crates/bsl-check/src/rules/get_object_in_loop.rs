//! GetObjectInLoop (1C tip): `ПолучитьОбъект()` in a loop where the object is only read (never written,
//! posted or deleted there): every pass loads the whole object with its tabular sections from the base. A query
//! before the loop reads the needed fields of all of them at once.
use super::Rule;
use crate::module::{ancestors, is_name, kids};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "GetObjectInLoop", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };

const LOOPS: &[&str] = &["for_statement", "for_each_statement", "while_statement"];
/// What an object is loaded for: changing it.
const WRITE: &[&str] = &[
    "Записать", "Write", "Удалить", "Delete", "УстановитьПометкуУдаления", "SetDeletionMark", "Заблокировать", "Lock",
    "Заполнить", "Fill", "ПроверитьЗаполнение", "CheckFilling", "Скопировать", "Copy", "СгенерироватьКодНомер",
];

fn compact(m: &Module, n: Node) -> String {
    m.src(n).chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase()
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for call in m.of_kind(&["method_call"]) {
        let Some(name) = call.child_by_field_name("name") else { continue };
        if !is_name(m.src(name), &["ПолучитьОбъект", "GetObject"]) {
            continue;
        }
        let Some(lp) = ancestors(call).find(|a| LOOPS.contains(&a.kind())) else { continue };
        // `О = Х.ПолучитьОбъект()`: is О changed, passed on or returned in the loop?
        let stmt = ancestors(call).find(|a| a.kind() == "assignment_statement");
        let var = stmt.filter(|s| s.child_by_field_name("right").is_some_and(|rt| rt.start_byte() <= call.start_byte() && call.end_byte() <= rt.end_byte())).and_then(|s| s.child_by_field_name("left")).filter(|l| l.kind() == "identifier").map(|l| compact(m, l));
        let Some(var) = var else {
            // `Х.ПолучитьОбъект().Метод()` — a method may change it; `.Реквизит` — only read
            let after = &m.text[call.end_byte()..];
            let next: String = after.chars().skip_while(|c| *c == ')' || c.is_whitespace()).take_while(|c| *c == '.' || c.is_alphanumeric() || *c == '_' || *c == '(').collect();
            if next.starts_with('.') && !next.contains('(') {
                out.push(diag(m, r, name));
            }
            continue;
        };
        let mut used_for_change = false;
        let mut stack = vec![lp];
        while let Some(n) = stack.pop() {
            match n.kind() {
                // О.Записать(...) and the like
                "method_call" if n.start_byte() != call.start_byte() => {
                    let before: String = m.text[..n.start_byte()].trim_end().trim_end_matches('.').chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<String>().chars().rev().collect();
                    if before.to_lowercase() == var && n.child_by_field_name("name").is_some_and(|x| is_name(m.src(x), WRITE)) {
                        used_for_change = true;
                    }
                    // passed as an argument: the callee may change or keep it
                    if n.child_by_field_name("arguments").is_some_and(|a| kids(a).iter().any(|k| compact(m, *k) == var)) {
                        used_for_change = true;
                    }
                }
                // О.Реквизит = ...: changed; Возврат О: given away
                "assignment_statement" => {
                    if n.child_by_field_name("left").is_some_and(|l| compact(m, l).starts_with(&format!("{var}."))) {
                        used_for_change = true;
                    }
                }
                "return_statement" if compact(m, n).contains(&var) => used_for_change = true,
                _ => {}
            }
            stack.extend(kids(n));
        }
        if !used_for_change {
            out.push(diag(m, r, name));
        }
    }
    out
}

fn diag(m: &Module, r: &Rule, name: Node) -> Diagnostic {
    r.node(m, name, "Объект загружается в цикле только для чтения: прочитайте нужные поля одним запросом до цикла (через точку или ВЫРАЗИТЬ)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objects_in_loops() {
        let text = "Процедура А(Список)\n\tДля Каждого С Из Список Цикл\n\t\tО = С.Ссылка.ПолучитьОбъект();\n\t\tИмя = О.Наименование;\n\tКонецЦикла;\n\tДля Каждого С Из Список Цикл\n\t\tО = С.Ссылка.ПолучитьОбъект();\n\t\tО.Комментарий = \"\";\n\t\tО.Записать();\n\tКонецЦикла;\n\tДля Каждого С Из Список Цикл\n\t\tД = С.ПолучитьОбъект().Дата;\n\tКонецЦикла;\n\tО = Список.ПолучитьОбъект();\nКонецПроцедуры\n";
        let m = Module::parse("a.bsl", text);
        let got: Vec<_> = check(&m, &RULE).into_iter().map(|d| d.range.0 .0).collect();
        assert_eq!(got, vec![2, 11]);
    }
}
