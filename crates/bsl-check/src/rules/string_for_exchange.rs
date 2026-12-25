//! StringForExchange (1C tip): `Строка(Дата)` or `Строка(Число)` put into data that goes out (a Структура or
//! Соответствие key, JSON/XML writing, an HTTP body): its text depends on the regional settings of the base.
//! `XMLСтрока()` gives the same text everywhere (and `XMLЗначение()` reads it back). A hint only.
use super::Rule;
use crate::module::{ancestors, is_name};
use crate::types::infer::strings_of_dates_and_numbers;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "StringForExchange", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

/// Methods whose argument becomes data for another system.
const OUT: &[&str] = &[
    "Вставить", "Insert", "ЗаписатьЗначение", "WriteValue", "ЗаписатьТекст", "WriteText", "УстановитьТелоИзСтроки",
    "SetBodyFromString", "ЗаписатьАтрибут", "WriteAttribute", "ЗаписатьJSON", "WriteJSON",
];

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let root = m.tree.root_node();
    for (a, z, ty) in strings_of_dates_and_numbers(m) {
        let Some(call) = root.descendant_for_byte_range(a, z) else { continue };
        // the call is an argument of one of the methods above
        let target = ancestors(call).find(|x| x.kind() == "method_call").filter(|mc| mc.child_by_field_name("arguments").is_some_and(|args| args.start_byte() <= a && z <= args.end_byte()));
        let Some(mc) = target else { continue };
        let name = mc.child_by_field_name("name").map(|n| m.src(n)).unwrap_or("");
        if !is_name(name, OUT) {
            continue;
        }
        out.push(r.at(m, (m.pos_of_byte(a), m.pos_of_byte(z)), format!("Строка() от значения типа {ty} зависит от региональных настроек базы: для обмена используйте XMLСтрока(), а обратно — XMLЗначение()")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_for_exchange() {
        let text = "Процедура А()\n\tД = ТекущаяДата();\n\tС = Новый Структура;\n\tС.Вставить(\"дата\", Строка(Д));\n\tС.Вставить(\"сумма\", Строка(10));\n\tС.Вставить(\"имя\", Строка(\"а\"));\n\tСообщить(Строка(Д));\nКонецПроцедуры\n";
        let m = Module::parse("a.bsl", text);
        let got: Vec<_> = check(&m, &RULE).into_iter().map(|d| d.range.0).collect();
        assert_eq!(got, vec![(3, 20), (4, 21)]);
    }
}
