//! SingleRecordWithoutTop (1C tip): a query whose result is read only for its first record
//! (`Если Выборка.Следующий() Тогда`, never in a loop) and that has no `ПЕРВЫЕ`: the DBMS reads every row the
//! query selects. `ВЫБРАТЬ ПЕРВЫЕ 1` lets it stop at the first one.
use super::Rule;
use crate::module::{kids, Method};
use crate::sdbl::queries;
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "SingleRecordWithoutTop", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

fn compact(m: &Module, n: Node) -> String {
    m.src(n).chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase()
}

/// The right sides of the assignments to a name in a method (`Имя = ...`), in order.
fn assigned<'a>(m: &'a Module, f: &Method<'a>, name: &str) -> Vec<Node<'a>> {
    let mut out = Vec::new();
    let mut stack = vec![f.0];
    while let Some(n) = stack.pop() {
        if n.kind() == "assignment_statement" {
            if let (Some(l), Some(r)) = (n.child_by_field_name("left"), n.child_by_field_name("right")) {
                if compact(m, l) == name {
                    out.push(r);
                }
            }
        }
        stack.extend(kids(n));
    }
    out.sort_by_key(|n| n.start_byte());
    out
}

/// The variable a `Если/Пока Имя.Следующий()` condition reads, lowercase.
fn next_of(m: &Module, cond: Node) -> Option<String> {
    let t = compact(m, cond);
    let base = t.strip_suffix(".следующий()").or_else(|| t.strip_suffix(".next()"))?;
    (!base.is_empty() && base.chars().all(|c| c.is_alphanumeric() || c == '_')).then(|| base.to_string())
}

fn condition<'a>(n: Node<'a>) -> Option<Node<'a>> {
    kids(n).into_iter().find(|k| k.kind() == "expression")
}

/// The query of a variable of type Запрос: the text given to `Q.Текст = ...` or `Новый Запрос(...)`, directly
/// or through a variable holding the text.
fn query_of<'a>(m: &'a Module, f: &Method<'a>, q: &str) -> Option<(usize, usize)> {
    let mut spots: Vec<Node> = assigned(m, f, &format!("{q}.текст"));
    spots.extend(assigned(m, f, &format!("{q}.text")));
    spots.extend(assigned(m, f, q).into_iter().filter(|r| compact(m, *r).starts_with("новыйзапрос(") || compact(m, *r).starts_with("newquery(")));
    spots.sort_by_key(|n| n.start_byte());
    let r = *spots.last()?;
    let text = compact(m, r);
    // `Запрос.Текст = ТекстЗапроса`: the text's own last assignment
    if text.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return assigned(m, f, &text).last().map(|n| (n.start_byte(), n.end_byte()));
    }
    Some((r.start_byte(), r.end_byte()))
}

fn reads_one(m: &Module, f: &Method, sel: &str) -> bool {
    let (mut ifs, mut loops) = (0, 0);
    let mut stack = vec![f.0];
    while let Some(n) = stack.pop() {
        match n.kind() {
            "if_statement" | "elseif_clause" if condition(n).and_then(|c| next_of(m, c)).as_deref() == Some(sel) => ifs += 1,
            "while_statement" if condition(n).and_then(|c| next_of(m, c)).as_deref() == Some(sel) => loops += 1,
            _ => {}
        }
        stack.extend(kids(n));
    }
    ifs == 1 && loops == 0
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let qs = queries(m);
    for f in m.methods() {
        let mut stack = vec![f.0];
        while let Some(n) = stack.pop() {
            stack.extend(kids(n));
            if n.kind() != "if_statement" {
                continue;
            }
            let Some(cond) = condition(n) else { continue };
            let Some(sel) = next_of(m, cond) else { continue };
            if !reads_one(m, &f, &sel) {
                continue;
            }
            // Выборка = Запрос.Выполнить().Выбрать() / Результат.Выбрать()
            let Some(def) = assigned(m, &f, &sel).into_iter().rfind(|d| d.start_byte() < n.start_byte()) else { continue };
            let d = compact(m, def);
            let query_var = if let Some(q) = d.strip_suffix(".выполнить().выбрать()") {
                q.to_string()
            } else if let Some(res) = d.strip_suffix(".выбрать()") {
                let Some(rd) = assigned(m, &f, res).into_iter().rfind(|x| x.start_byte() < def.start_byte()) else { continue };
                let Some(q) = compact(m, rd).strip_suffix(".выполнить()").map(str::to_string) else { continue };
                q
            } else {
                continue;
            };
            if !query_var.chars().all(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let Some((a, z)) = query_of(m, &f, &query_var) else { continue };
            let Some(q) = qs.iter().filter(|q| !q.template && q.of_kind(&["query"]).first().is_some_and(|n| { let at = q.base + n.start_byte(); at >= a && at < z })).last() else { continue };
            let pkg = q.of_kind(&["query_package"]).into_iter().next().unwrap_or(q.tree.root_node());
            let Some(last) = kids(pkg).into_iter().filter(|k| k.kind() == "query").last() else { continue };
            // the result: one SELECT, without ПЕРВЫЕ, not a total over the whole table
            if kids(last).iter().any(|k| k.kind() == "union_clause") {
                continue;
            }
            let Some(sec) = kids(last).into_iter().find(|k| k.kind() == "select_section") else { continue };
            let has = |kind: &str| kids(sec).iter().any(|k| k.kind() == kind);
            if has("top_clause") || has("into_clause") {
                continue;
            }
            let fields = kids(sec).into_iter().find(|k| k.kind() == "field_list").map(|f| q.src(f).to_lowercase()).unwrap_or_default();
            let aggregate = ["сумма(", "количество(", "максимум(", "минимум(", "среднее(", "sum(", "count(", "max(", "min(", "avg("].iter().any(|a| fields.replace(' ', "").contains(a));
            if aggregate && !has("group_by_clause") {
                continue;
            }
            out.push(r.at(m, m.range(cond), "Из результата запроса читается только первая запись: добавьте в запрос ВЫБРАТЬ ПЕРВЫЕ 1 — СУБД остановится на первой найденной".to_string()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> usize {
        check(&Module::parse("a.bsl", text), &RULE).len()
    }

    #[test]
    fn first_record() {
        let one = "Функция А()\n\tЗапрос = Новый Запрос;\n\tЗапрос.Текст = \"ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Т КАК Т ГДЕ Т.Код = &Код\";\n\tВыборка = Запрос.Выполнить().Выбрать();\n\tЕсли Выборка.Следующий() Тогда\n\t\tВозврат Выборка.Ссылка;\n\tКонецЕсли;\nКонецФункции\n";
        assert_eq!(run(one), 1);
        assert_eq!(run(&one.replace("ВЫБРАТЬ Т", "ВЫБРАТЬ ПЕРВЫЕ 1 Т")), 0);
        // a total over the table is one row anyway
        assert_eq!(run(&one.replace("Т.Ссылка ИЗ", "СУММА(Т.Сумма) КАК С ИЗ")), 0);
        // read in a loop too
        let both = one.replace("\tКонецЕсли;\n", "\tКонецЕсли;\n\tПока Выборка.Следующий() Цикл\n\tКонецЦикла;\n");
        assert_eq!(run(&both), 0);
        // through a result variable and a text variable
        let via = "Функция Б()\n\tТекст = \"ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Т КАК Т\";\n\tЗапрос = Новый Запрос(Текст);\n\tРезультат = Запрос.Выполнить();\n\tВыборка = Результат.Выбрать();\n\tЕсли Выборка.Следующий() Тогда\n\tКонецЕсли;\nКонецФункции\n";
        assert_eq!(run(via), 0, "Новый Запрос(Текст) is not followed: the text is a variable given to the constructor");
    }
}
