//! LineWrapStd444 (ITS #std444 «Перенос выражений»):
//! п. 2, 3.2 — when an arithmetic expression or a concatenation goes to the next line, the sign starts the new
//! line (`+ Слагаемое`), it does not end the old one; п. 3.3 allows `+` at the end before a long string
//! constant; п. 3.1 — the text of a message to the user (`СообщениеПользователю.Текст`, `СообщитьПользователю`,
//! `Сообщить`) is not split over lines: it is searched for as a whole.
use super::Rule;
use crate::module::{ancestors, is_name, kids, tokens};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "LineWrapStd444", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

fn is_string(n: Node) -> bool {
    tokens(n).first().is_some_and(|t| t.kind().contains("string") || t.parent().is_some_and(|p| p.kind().contains("string")))
}

/// A message text: the first argument of `Сообщить`/`СообщитьПользователю`, or `X.Текст = ...` of a message.
fn message_text<'a>(m: &Module, s: Node<'a>) -> bool {
    for a in ancestors(s) {
        match a.kind() {
            "method_call" | "call_expression" => {
                let name = a.child_by_field_name("name").map(|n| m.src(n)).unwrap_or("");
                // НСтр("ru = '...'") is the text itself
                if is_name(name, &["НСтр", "NStr"]) {
                    continue;
                }
                let first = a.child_by_field_name("arguments").and_then(|args| kids(args).into_iter().find(|k| k.is_named()));
                return is_name(name, &["Сообщить", "Message", "СообщитьПользователю", "MessageToUser"]) && first.is_some_and(|f| f.start_byte() <= s.start_byte() && s.end_byte() <= f.end_byte());
            }
            "assignment_statement" => {
                let left = a.child_by_field_name("left").map(|l| m.src(l).to_lowercase()).unwrap_or_default();
                return left.contains("сообщени") && (left.ends_with(".текст") || left.ends_with(".text"));
            }
            _ => {}
        }
    }
    false
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for b in m.of_kind(&["binary_expression"]) {
        let (Some(op), Some(left), Some(right)) = (b.child_by_field_name("operator"), b.child_by_field_name("left"), b.child_by_field_name("right")) else { continue };
        let sign = m.src(op);
        if !matches!(sign, "+" | "-" | "*" | "/" | "%") {
            continue;
        }
        // the sign ends its line and the right operand starts on a later one
        if right.start_position().row <= op.end_position().row || op.start_position().row != left.end_position().row {
            continue;
        }
        if sign == "+" && is_string(right) {
            continue; // п. 3.3: before a long string constant
        }
        out.push(r.at(m, m.range(op), format!("Перенос выражения: знак «{sign}» ставьте в начале новой строки, а не в конце (ИТС #std444, п. 2, 3.2)")));
    }
    // п. 3.1: a message text written over several lines
    for s in m.of_kind(&["string", "binary_expression"]) {
        if s.start_position().row == s.end_position().row || ancestors(s).any(|a| a.kind() == "binary_expression") {
            continue;
        }
        if s.kind() == "binary_expression" && !tokens(s).iter().all(|t| t.kind().contains("string") || t.parent().is_some_and(|p| p.kind().contains("string")) || m.src(*t) == "+") {
            continue;
        }
        if message_text(m, s) {
            out.push(r.at(m, m.range(s), "Не переносите текст сообщения пользователю на несколько строк: его ищут по тексту целиком (ИТС #std444, п. 3.1)"));
        }
    }
    out.sort_by_key(|d| d.range);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps() {
        let text = "Процедура А()\n\tС = А +\n\t\tБ;\n\tС = А\n\t\t+ Б;\n\tТ = Т +\n\t\t\"ВЫБРАТЬ\n\t\t|1\";\n\tСообщить(\"Первая часть\n\t\t|вторая часть\");\n\tСообщить(\"Одна строка\");\n\tОбщегоНазначения.СообщитьПользователю(НСтр(\"ru = 'Раз\n\t\t|два'\"));\nКонецПроцедуры\n";
        let m = Module::parse("a.bsl", text);
        let got: Vec<_> = check(&m, &RULE).into_iter().map(|d| d.range.0 .0).collect();
        assert_eq!(got, vec![1, 8, 11]);
    }
}
