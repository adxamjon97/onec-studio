//! Rules about query texts (1C query language), on the SDBL tree of [`crate::sdbl`]: ports of BSL LS's
//! SelectTopWithoutOrderBy, AssignAliasFieldsInQuery, QueryNestedFieldsByDot.
use super::Rule;
use crate::sdbl::{queries, Query};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

fn kids<'a>(n: Node<'a>) -> Vec<Node<'a>> {
    let mut c = n.walk();
    n.children(&mut c).collect()
}

fn kid<'a>(n: Node<'a>, kind: &str) -> Option<Node<'a>> {
    kids(n).into_iter().find(|k| k.kind() == kind)
}

fn each(m: &Module, f: &mut dyn FnMut(&Query)) {
    for q in queries(m).iter() {
        f(q);
    }
}

pub mod select_top_without_order_by {
    use super::*;
    pub static RULE: Rule = Rule { key: "SelectTopWithoutOrderBy", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        // BSL LS parameter skipSelectTopOne: ПЕРВЫЕ 1 without УПОРЯДОЧИТЬ is fine
        let skip_one = !matches!(crate::settings::current().param(RULE.key, "skipSelectTopOne"), Some(serde_json::Value::Bool(false)));
        let mut out = Vec::new();
        each(m, &mut |q| {
            for query in q.of_kind(&["query"]) {
                let ks = kids(query);
                let unions: Vec<Node> = ks.iter().filter(|k| k.kind() == "union_clause").copied().collect();
                let first = ks.iter().find(|k| k.kind() == "select_section").copied();
                let mut test = |s: Option<Node>, can_one: bool| {
                    let Some(s) = s else { return };
                    let Some(top) = kid(s, "top_clause") else { return };
                    let Some(n) = top.child_by_field_name("count") else { return };
                    let one = matches!(q.src(n), "1" | "0");
                    if !(one && (can_one || kid(s, "where_clause").is_some())) {
                        out.push(r.at(m, q.range(m, top), "Нужно изменить запрос, добавив упорядочивание"));
                    }
                };
                if !unions.is_empty() {
                    test(first, false);
                    for u in unions {
                        test(kid(u, "select_section"), false);
                    }
                } else if kid(query, "order_by_clause").is_none() {
                    test(first, skip_one);
                }
            }
        });
        out
    }
}

pub mod assign_alias_fields_in_query {
    use super::*;
    pub static RULE: Rule = Rule { key: "AssignAliasFieldsInQuery", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        each(m, &mut |q| {
            // a broken text (cut by `" + ... + "`): BSL LS reads nothing reliable from it
            if q.tree.root_node().has_error() {
                return;
            }
            for query in q.of_kind(&["query"]) {
                // only the first part: the parts after ОБЪЕДИНИТЬ take the names of the first
                let Some(list) = kid(query, "select_section").and_then(|s| kid(s, "field_list")) else { continue };
                for f in kids(list).into_iter().filter(|k| k.kind() == "field") {
                    let ok = kid(f, "field_alias").is_some_and(|a| kid(a, "AS_KEYWORD").is_some());
                    if !ok {
                        let text: String = q.src(f).split_whitespace().collect();
                        out.push(r.at(m, q.range(m, f), format!("Полю \"{text}\" не назначен псевдоним или пропущено ключевое слово КАК")));
                    }
                }
            }
        });
        out
    }
}

pub mod query_nested_fields_by_dot {
    use super::*;
    pub static RULE: Rule = Rule { key: "QueryNestedFieldsByDot", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };
    const MSG: &str = "Обнаружено разыменование ссылочного поля";

    /// Parents where a dotted name is not a field: names of tables and types.
    const NOT_FIELD: &[&str] = &["table_source", "virtual_table_source", "join_clause", "nested_table_field_expression", "reference_check_expression", "into_clause", "destroy_statement"];
    const IN_LITERAL: &[&str] = &["predefined_value_literal", "type_literal", "cast_type", "date_time_literal"];

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        each(m, &mut |q| {
            for d in q.of_kind(&["dotted_identifier"]) {
                if d.parent().is_some_and(|p| NOT_FIELD.contains(&p.kind())) {
                    continue;
                }
                // up to the nearest query: in a literal? in the parameters of a virtual table?
                let (mut literal, mut virtual_table) = (false, false);
                let mut a = d.parent();
                while let Some(x) = a {
                    if x.kind() == "query" {
                        break;
                    }
                    literal |= IN_LITERAL.contains(&x.kind());
                    virtual_table |= x.kind() == "virtual_table_parameters";
                    a = x.parent();
                }
                if literal {
                    continue;
                }
                let names = kids(d).into_iter().filter(|k| k.kind() == "identifier").count();
                if names > 2 || (virtual_table && names > 1) {
                    out.push(r.at(m, q.range(m, d), MSG));
                }
            }
            // ВЫРАЗИТЬ(...).Поле.Поле
            for c in q.of_kind(&["cast_dereference"]) {
                if kids(c).into_iter().filter(|k| k.kind() == "identifier").count() > 1 {
                    out.push(r.at(m, q.range(m, c), MSG));
                }
            }
        });
        out
    }
}

fn has(n: Node, kind: &str) -> bool {
    kid(n, kind).is_some()
}

pub mod full_outer_join_query {
    use super::*;
    pub static RULE: Rule = Rule { key: "FullOuterJoinQuery", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        each(m, &mut |q| {
            for j in q.of_kind(&["join_clause"]) {
                let Some(k) = j.child_by_field_name("kind").filter(|k| has(*k, "FULL_KEYWORD")) else { continue };
                let Some(end) = kid(j, "JOIN_KEYWORD") else { continue };
                out.push(r.at(m, q.span(m, k, end), "Перепишите запрос без использования \"ПОЛНОЕ ВНЕШНЕЕ СОЕДИНЕНИЕ\""));
            }
        });
        out
    }
}

pub mod union_all {
    use super::*;
    pub static RULE: Rule = Rule { key: "UnionAll", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        each(m, &mut |q| {
            for u in q.of_kind(&["union_clause"]) {
                if has(u, "ALL_KEYWORD") {
                    continue;
                }
                if let Some(k) = kid(u, "UNION_KEYWORD") {
                    out.push(r.at(m, q.range(m, k), "Замените конструкцию ОБЪЕДИНИТЬ на ОБЪЕДИНИТЬ ВСЕ"));
                }
            }
        });
        out
    }
}

/// Sources joined with others: the first source of a FROM item that has joins, and every joined source.
fn joined_sources<'a>(q: &'a Query) -> Vec<Node<'a>> {
    let mut out = Vec::new();
    for t in q.of_kind(&["table_source"]) {
        if has(t, "join_clause") {
            out.extend(t.child_by_field_name("name"));
        }
    }
    for j in q.of_kind(&["join_clause"]) {
        out.extend(j.child_by_field_name("source"));
    }
    out.sort_by_key(|n| n.start_byte());
    out
}

pub mod join_with_sub_query {
    use super::*;
    pub static RULE: Rule = Rule { key: "JoinWithSubQuery", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        each(m, &mut |q| {
            for s in joined_sources(q).into_iter().filter(|s| s.kind() == "nested_query_source") {
                // the query inside the brackets
                let s = kid(s, "query").unwrap_or(s);
                out.push(r.at(m, q.range(m, s), "Не следует использовать соединения с вложенными запросами"));
            }
        });
        out
    }
}

pub mod join_with_virtual_table {
    use super::*;
    pub static RULE: Rule = Rule { key: "JoinWithVirtualTable", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        each(m, &mut |q| {
            for s in joined_sources(q).into_iter().filter(|s| s.kind() == "virtual_table_source" || virtual_by_name(q, *s)) {
                out.push(r.at(m, q.range(m, s), "Не следует использовать соединения с виртуальными таблицами"));
            }
        });
        out
    }
}

/// Virtual tables of registers and others, also written without brackets (`РегистрСведений.Курсы.СрезПоследних`).
const VIRTUAL: &[&str] = &[
    "срезпоследних", "срезпервых", "остатки", "обороты", "остаткииобороты", "субконто", "движенияссубконто",
    "оборотыдткт", "фактическийпериоддействия", "данныеграфика", "задачипоисполнителю", "slicelast", "slicefirst",
    "balance", "turnovers", "balanceandturnovers", "extdimensions", "recordswithextdimensions", "drcrturnovers",
    "actualactionperiod", "scheduledata", "taskbyperformer",
];

fn virtual_by_name(q: &Query, n: Node) -> bool {
    if n.kind() != "dotted_identifier" {
        return false;
    }
    let parts: Vec<Node> = kids(n).into_iter().filter(|k| k.kind() == "identifier").collect();
    parts.len() >= 3 && parts.last().is_some_and(|l| VIRTUAL.contains(&q.src(*l).to_lowercase().as_str()))
}

/// Every `ИЛИ` under a node.
fn ors<'a>(n: Node<'a>) -> Vec<Node<'a>> {
    let mut out = Vec::new();
    let mut stack = vec![n];
    while let Some(x) = stack.pop() {
        if x.kind() == "OR_KEYWORD" {
            out.push(x);
        }
        stack.extend(kids(x));
    }
    out
}

pub mod logical_or_in_the_where_section_of_query {
    use super::*;
    pub static RULE: Rule = Rule { key: "LogicalOrInTheWhereSectionOfQuery", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        each(m, &mut |q| {
            let mut seen = std::collections::HashSet::new();
            for w in q.of_kind(&["where_clause"]) {
                for o in ors(w) {
                    if seen.insert(o.start_byte()) {
                        out.push(r.at(m, q.range(m, o), "Не следует использовать логическое \"ИЛИ\" в секции \"ГДЕ\" запроса"));
                    }
                }
            }
        });
        out
    }
}

pub mod logical_or_in_join_query_section {
    use super::*;
    pub static RULE: Rule = Rule { key: "LogicalOrInJoinQuerySection", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

    /// The operands of the top И/ИЛИ chain of a condition.
    fn operands<'a>(n: Node<'a>, out: &mut Vec<Node<'a>>) {
        let n = if n.kind() == "query_expression" && n.named_child_count() == 1 { n.named_child(0).unwrap() } else { n };
        if n.kind() == "binary_expression" && n.child_by_field_name("operator").is_some_and(|o| matches!(o.kind(), "AND_KEYWORD" | "OR_KEYWORD")) {
            for f in ["left", "right"] {
                if let Some(x) = n.child_by_field_name(f) {
                    operands(x, out);
                }
            }
        } else {
            out.push(n);
        }
    }

    fn columns(q: &Query, n: Node) -> std::collections::HashSet<String> {
        let mut out = std::collections::HashSet::new();
        let mut stack = vec![n];
        while let Some(x) = stack.pop() {
            if x.kind() == "dotted_identifier" || (x.kind() == "identifier" && x.parent().is_some_and(|p| p.kind() == "query_expression")) {
                out.insert(q.src(x).split_whitespace().collect::<String>().to_lowercase());
                continue;
            }
            stack.extend(kids(x));
        }
        out
    }

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        each(m, &mut |q| {
            for j in q.of_kind(&["join_clause"]) {
                let Some(c) = j.child_by_field_name("condition") else { continue };
                let mut ops = Vec::new();
                operands(c, &mut ops);
                for p in ops.into_iter().filter(|p| p.kind() == "parenthesized_expression") {
                    if columns(q, p).len() > 1 {
                        for o in ors(p) {
                            out.push(r.at(m, q.range(m, o), "Обнаружен оператор 'ИЛИ' в условии соединения"));
                        }
                    }
                }
            }
        });
        out
    }
}

pub mod query_parse_error {
    use super::*;
    pub static RULE: Rule = Rule { key: "QueryParseError", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        each(m, &mut |q| {
            if q.template {
                return;
            }
            // each query of the text (split at `;` outside strings and comments) is checked on its own
            let t = q.text.as_bytes();
            let mut errs = Vec::new();
            let mut stack = vec![q.tree.root_node()];
            while let Some(n) = stack.pop() {
                if n.is_error() || n.is_missing() {
                    errs.push(n.start_byte());
                } else if n.has_error() {
                    stack.extend(kids(n));
                }
            }
            if errs.is_empty() {
                return;
            }
            let mut cuts = vec![0];
            let (mut i, mut quote) = (0, false);
            while i < t.len() {
                match t[i] {
                    b'"' => quote = !quote,
                    b'/' if !quote && t.get(i + 1) == Some(&b'/') => {
                        while i < t.len() && t[i] != b'\n' {
                            i += 1;
                        }
                        continue;
                    }
                    b';' if !quote => cuts.push(i + 1),
                    _ => {}
                }
                i += 1;
            }
            cuts.push(t.len());
            let word = |b: &u8| !b.is_ascii_whitespace() && *b != b'"' && *b != b';';
            for w in cuts.windows(2) {
                let (a, z) = (w[0], w[1]);
                if !errs.iter().any(|e| (a..z).contains(e) || (*e == t.len() && z == t.len())) {
                    continue;
                }
                let Some(s0) = t[a..z].iter().position(word) else { continue };
                let e0 = t[a..z].iter().rposition(word).unwrap() + 1;
                out.push(r.at(m, (m.pos_of_byte(q.base + a + s0), m.pos_of_byte(q.base + a + e0)), "Текст запроса должен быть корректным и открываться конструктором запросов"));
            }
        });
        out
    }
}

pub mod multiline_string_in_query {
    use super::*;
    pub static RULE: Rule = Rule { key: "MultilineStringInQuery", kind: "ERROR", severity: "CRITICAL", default_on: true, check };

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        each(m, &mut |q| {
            for (a, z) in &q.multiline {
                out.push(r.at(m, (m.pos_of_byte(q.base + a), m.pos_of_byte(q.base + z)), "Проверьте корректность многострочного литерала"));
            }
        });
        out
    }
}

/// `ПОДОБНО` expressions.
fn likes<'a>(q: &'a Query) -> Vec<Node<'a>> {
    q.of_kind(&["like_expression"])
}

pub mod using_like_in_query {
    use super::*;
    pub static RULE: Rule = Rule { key: "UsingLikeInQuery", kind: "ERROR", severity: "MAJOR", default_on: false, check };

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        each(m, &mut |q| {
            for l in likes(q) {
                out.push(r.at(m, q.range(m, l), "Измените выражение, чтобы не использовать 'ПОДОБНО'"));
            }
        });
        out
    }
}

pub mod incorrect_use_like_in_query {
    use super::*;
    pub static RULE: Rule = Rule { key: "IncorrectUseLikeInQuery", kind: "ERROR", severity: "MAJOR", default_on: true, check };

    /// The first plain value of an expression, as BSL LS's first primitiveExpression.
    fn first_primitive<'a>(n: Node<'a>) -> Option<Node<'a>> {
        let mut stack = vec![n];
        while let Some(x) = stack.pop() {
            match x.kind() {
                "parameter" | "string" | "number" | "boolean" | "NULL_KEYWORD" | "UNDEFINED_KEYWORD" => return Some(x),
                "dotted_identifier" | "identifier" => {}
                _ => stack.extend(kids(x).into_iter().rev()),
            }
        }
        None
    }

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        each(m, &mut |q| {
            for l in likes(q) {
                let Some(p) = l.child_by_field_name("pattern") else { continue };
                if first_primitive(p).is_some_and(|x| matches!(x.kind(), "parameter" | "string")) {
                    continue;
                }
                out.push(r.at(m, q.range(m, l), "Нужно исправить выражение в соответствии со стандартом"));
            }
        });
        out
    }
}

pub mod virtual_table_call_without_parameters {
    use super::*;
    pub static RULE: Rule = Rule { key: "VirtualTableCallWithoutParameters", kind: "ERROR", severity: "MAJOR", default_on: true, check };
    const MSG: &str = "Не следует использовать виртуальные таблицы без параметров";

    /// The parameters split at top-level commas (blank ones kept).
    fn params(t: &str) -> Vec<String> {
        let inner = t.trim().trim_start_matches('(').trim_end_matches(')');
        let (mut out, mut cur, mut depth, mut quote) = (Vec::new(), String::new(), 0, false);
        for c in inner.chars() {
            match c {
                '"' => quote = !quote,
                '(' if !quote => depth += 1,
                ')' if !quote => depth -= 1,
                ',' if !quote && depth == 0 => {
                    out.push(std::mem::take(&mut cur));
                    continue;
                }
                _ => {}
            }
            cur.push(c);
        }
        out.push(cur);
        out
    }

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        each(m, &mut |q| {
            for s in q.of_kind(&["table_source", "join_clause"]) {
                let Some(n) = s.child_by_field_name(if s.kind() == "join_clause" { "source" } else { "name" }) else { continue };
                if n.kind() == "dotted_identifier" && virtual_by_name(q, n) {
                    out.push(r.at(m, q.range(m, n), MSG));
                    continue;
                }
                if n.kind() != "virtual_table_source" {
                    continue;
                }
                let Some(ps) = kid(n, "virtual_table_parameters") else { continue };
                let name = n.child_by_field_name("name").map_or("", |x| q.src(x)).to_lowercase();
                if name.starts_with("критерийотбора.") || name.starts_with("filtercriterion.") {
                    if !q.src(ps).contains('&') {
                        out.push(r.at(m, q.range(m, n), MSG));
                    }
                    continue;
                }
                let mut ps = params(q.src(ps));
                if ps.len() > 1 {
                    ps.remove(0);
                }
                if ps.iter().all(|p| p.trim().is_empty()) {
                    out.push(r.at(m, q.range(m, n), MSG));
                }
            }
        });
        out
    }
}

pub mod ref_overuse {
    //! RefOveruse: `Таблица.Поле.Ссылка` — the field already is the reference.
    use super::*;
    use std::collections::HashMap;
    pub static RULE: Rule = Rule { key: "RefOveruse", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };
    const MSG: &str = "Избавьтесь от получения поля \"Ссылка\" в запросе.";

    /// Query table kinds: (ru, en, folder of the configuration).
    pub(super) const KINDS: &[(&str, &str, &str)] = &[
        ("справочник", "catalog", "Catalogs"), ("документ", "document", "Documents"), ("перечисление", "enum", "Enums"),
        ("планвидовхарактеристик", "chartofcharacteristictypes", "ChartsOfCharacteristicTypes"),
        ("плансчетов", "chartofaccounts", "ChartsOfAccounts"), ("планвидоврасчета", "chartofcalculationtypes", "ChartsOfCalculationTypes"),
        ("планобмена", "exchangeplan", "ExchangePlans"), ("бизнеспроцесс", "businessprocess", "BusinessProcesses"),
        ("задача", "task", "Tasks"), ("регистрсведений", "informationregister", "InformationRegisters"),
        ("регистрнакопления", "accumulationregister", "AccumulationRegisters"),
        ("регистрбухгалтерии", "accountingregister", "AccountingRegisters"), ("регистррасчета", "calculationregister", "CalculationRegisters"),
        ("константа", "constant", "Constants"), ("критерийотбора", "filtercriterion", "FilterCriteria"),
        ("последовательность", "sequence", "Sequences"), ("журналдокументов", "documentjournal", "DocumentJournals"),
        ("внешнийисточникданных", "externaldatasource", "ExternalDataSources"),
    ];

    fn kind(name: &str) -> Option<&'static str> {
        let l = name.to_lowercase();
        KINDS.iter().find(|k| k.0 == l || k.1 == l).map(|k| k.2)
    }

    fn is_ref(s: &str) -> bool {
        let l = s.to_lowercase();
        l == "ссылка" || l == "reference"
    }

    fn parts<'a>(q: &'a Query, n: Node) -> Vec<&'a str> {
        kids(n).into_iter().filter(|k| k.kind() == "identifier").map(|k| q.src(k)).collect()
    }

    /// The tabular sections of an object of the configuration (none without one).
    fn tables(meta: Option<&crate::types::meta::Meta>, kind_dir: &str, name: &str) -> Vec<String> {
        let Some(meta) = meta else { return Vec::new() };
        let Some(k) = crate::types::meta::KINDS.iter().find(|k| k.dir == kind_dir) else { return Vec::new() };
        meta.object(k, name).map(|o| o.tables.iter().map(|t| t.0.clone()).collect()).unwrap_or_default()
    }

    /// The sources of a FROM: name or alias → tabular sections ("" for a table that has rows of its own).
    fn sources(q: &Query, query: Node, meta: Option<&crate::types::meta::Meta>) -> HashMap<String, Vec<String>> {
        let mut out = HashMap::new();
        let Some(from) = kid(query, "from_clause") else { return out };
        let mut stack = vec![from];
        while let Some(n) = stack.pop() {
            match n.kind() {
                "table_source" | "join_clause" => {
                    let src = n.child_by_field_name(if n.kind() == "join_clause" { "source" } else { "name" });
                    let alias = kid(n, "source_alias").and_then(|a| kid(a, "identifier")).map(|a| q.src(a).to_string());
                    if let Some(s) = src {
                        let (name, list) = match s.kind() {
                            "virtual_table_source" => (s.child_by_field_name("name").map_or("", |x| q.src(x)).to_string(), vec![String::new()]),
                            "dotted_identifier" => {
                                let p = parts(q, s);
                                let list = match (p.first().and_then(|k| kind(k)), p.len()) {
                                    (Some(_), 3..) => vec![String::new()],
                                    (Some(dir), 2) => tables(meta, dir, p[1]),
                                    _ => vec![String::new()],
                                };
                                (q.src(s).to_string(), list)
                            }
                            "identifier" => (q.src(s).to_string(), vec![String::new()]),
                            _ => (q.src(s).to_string(), vec![]),
                        };
                        out.entry(alias.unwrap_or(name)).or_insert(list);
                    }
                    stack.extend(kids(n).into_iter().filter(|k| k.kind() == "join_clause"));
                }
                "nested_query_source" => {}
                _ => stack.extend(kids(n)),
            }
        }
        out
    }

    /// The field references of a query itself (not of its nested queries, not inside `Таблица.(...)`).
    fn columns<'a>(query: Node<'a>) -> Vec<Node<'a>> {
        let mut out = Vec::new();
        let mut stack = kids(query);
        while let Some(n) = stack.pop() {
            match n.kind() {
                "query" | "select_section" | "nested_table_field_expression" | "from_clause" | "into_clause" => continue,
                "dotted_identifier" => {
                    let skip = n.parent().is_some_and(|p| matches!(p.kind(), "predefined_value_literal" | "type_literal" | "cast_type" | "reference_check_expression"));
                    if !skip {
                        out.push(n);
                    }
                    continue;
                }
                _ => stack.extend(kids(n)),
            }
        }
        out
    }

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        let meta = crate::types::meta::for_path(&m.path);
        each(m, &mut |q| {
            // a broken text: BSL LS reads no fields from it
            if q.template || q.tree.root_node().has_error() {
                return;
            }
            let mut maps: Vec<(Node, HashMap<String, Vec<String>>)> = Vec::new();
            // each SELECT (a part of ОБЪЕДИНИТЬ too) with its own sources, as BSL LS's query
            for query in q.of_kind(&["select_section"]) {
                let cols = columns(query);
                if cols.is_empty() {
                    continue;
                }
                let mut map = sources(q, query, meta.as_deref());
                // a nested query also sees the sources of the query around it
                if let Some((_, outer)) = maps.iter().rev().find(|(o, _)| o.start_byte() <= query.start_byte() && query.end_byte() <= o.end_byte()) {
                    for (k, v) in outer {
                        map.insert(k.clone(), v.clone());
                    }
                }
                maps.push((query, map.clone()));
                for c in cols {
                    let p = parts(q, c);
                    // `Документ.Имя.Поле...`: the table counts as one name
                    let mdo = p.len() >= 3 && kind(p[0]).is_some();
                    let table = format!("{}.{}", p[0], p.get(1).copied().unwrap_or(""));
                    let tokens: Vec<&str> = if mdo { std::iter::once(table.as_str()).chain(p[2..].iter().copied()).collect() } else { p.clone() };
                    let count = tokens.len() * 2 - 1;
                    let bad = if map.is_empty() {
                        count > 3 && is_ref(tokens[tokens.len() - 1])
                    } else if count < 3 {
                        false
                    } else {
                        // children as BSL LS sees them: names at even places, dots between
                        let mut children: Vec<&str> = Vec::new();
                        for (i, t) in tokens.iter().enumerate() {
                            if i > 0 {
                                children.push(".");
                            }
                            children.push(t);
                        }
                        if mdo && count >= 5 {
                            children = children[1..children.len() - 1].to_vec();
                        }
                        let last = children.len() - 1;
                        match children.iter().rposition(|c| is_ref(c)) {
                            None => false,
                            Some(i) if i == last => last >= 2 && !map.contains_key(children[last - 2]),
                            Some(i) if i < 2 => false,
                            Some(i) if i > 2 => true,
                            Some(_) => map.get(children[0]).is_none_or(|l| l.is_empty()),
                        }
                    };
                    if bad {
                        out.push(r.at(m, q.range(m, c), MSG));
                    }
                }
            }
        });
        out
    }
}

pub mod fields_from_joins_without_is_null {
    //! FieldsFromJoinsWithoutIsNull: a field of a table joined by ЛЕВОЕ / ПРАВОЕ / ПОЛНОЕ СОЕДИНЕНИЕ is NULL
    //! where no row joins: used without ЕСТЬNULL(...) / ЕСТЬ NULL it gives NULL to the result or the condition.
    use super::*;
    pub static RULE: Rule = Rule { key: "FieldsFromJoinsWithoutIsNull", kind: "ERROR", severity: "CRITICAL", default_on: false, check };
    const MSG: &str = "Для полей из соединений добавьте проверки полей через Есть NULL или используйте приведение через ЕстьNULL или используйте внутреннее соединение";

    fn alias(q: &Query, n: Node) -> Option<String> {
        kid(n, "source_alias").and_then(|a| kid(a, "identifier")).map(|a| q.src(a).to_lowercase())
    }

    fn join_kind(q: &Query, j: Node) -> String {
        j.child_by_field_name("kind").map(|k| q.src(k).to_lowercase()).unwrap_or_default()
    }

    /// The tables whose fields may be NULL after this join.
    fn nullable(q: &Query, j: Node) -> Vec<String> {
        let k = join_kind(q, j);
        let left = k.starts_with("лев") || k.starts_with("left");
        let right = k.starts_with("прав") || k.starts_with("right");
        let full = k.starts_with("полн") || k.starts_with("full");
        let mut out = Vec::new();
        if left || full {
            out.extend(alias(q, j));
        }
        if right || full {
            out.extend(j.parent().and_then(|p| alias(q, p)));
        }
        out
    }

    fn is_null_fn(q: &Query, n: Node) -> bool {
        n.kind() == "function_call" && n.child_by_field_name("name").is_some_and(|x| matches!(q.src(x).to_lowercase().as_str(), "естьnull" | "isnull"))
    }

    /// `НЕ Поле ЕСТЬ NULL`, `Поле ЕСТЬ НЕ NULL`, `НЕ (Поле ЕСТЬ NULL)` in the condition: the rows are checked.
    fn not_null_checked(w: Node) -> bool {
        let mut stack = vec![w];
        while let Some(n) = stack.pop() {
            if n.kind() == "null_check_expression" {
                if n.child_by_field_name("not").is_some() {
                    return true;
                }
                let mut a = n.parent();
                while let Some(p) = a.filter(|p| matches!(p.kind(), "query_expression" | "parenthesized_expression")) {
                    a = p.parent();
                }
                if a.is_some_and(|p| p.kind() == "unary_expression" && kids(p).iter().any(|k| k.kind() == "not_operator")) {
                    return true;
                }
            }
            stack.extend(kids(n));
        }
        false
    }

    /// The fields `Таблица.Поле` of a part of the query not under ЕСТЬNULL(...) (or ЕСТЬ NULL, where `operator`).
    fn bare<'a>(q: &Query, part: Node<'a>, table: &str, top: Node<'a>, operator: bool, out: &mut Vec<Node<'a>>) {
        let mut stack = vec![part];
        while let Some(n) = stack.pop() {
            if n.kind() == "dotted_identifier" {
                let first = kids(n).into_iter().find(|k| k.kind() == "identifier");
                if first.is_some_and(|f| q.src(f).to_lowercase() == table) && kids(n).iter().filter(|k| k.kind() == "identifier").count() >= 2 {
                    let mut covered = false;
                    let mut a = n.parent();
                    while let Some(p) = a {
                        if p.id() == top.id() {
                            break;
                        }
                        if is_null_fn(q, p) || (operator && p.kind() == "null_check_expression") {
                            covered = true;
                            break;
                        }
                        a = p.parent();
                    }
                    if !covered {
                        out.push(n);
                    }
                }
                continue;
            }
            stack.extend(kids(n));
        }
    }

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        each(m, &mut |q| {
            for j in q.of_kind(&["join_clause"]) {
                let Some(select) = j.parent().and_then(|t| std::iter::successors(Some(t), |x| x.parent()).find(|x| x.kind() == "select_section")) else { continue };
                let wher = kid(select, "where_clause");
                if wher.is_some_and(not_null_checked) {
                    continue;
                }
                let mut fields = Vec::new();
                for table in nullable(q, j) {
                    if let Some(list) = kid(select, "field_list") {
                        for f in kids(list).into_iter().filter(|f| f.kind() == "field") {
                            bare(q, f, &table, f, true, &mut fields);
                        }
                    }
                    if let Some(w) = wher {
                        bare(q, w, &table, select, true, &mut fields);
                    }
                    for other in j.parent().map(kids).unwrap_or_default().into_iter().filter(|o| o.kind() == "join_clause" && o.id() != j.id()) {
                        if let Some(c) = other.child_by_field_name("condition") {
                            bare(q, c, &table, other, false, &mut fields);
                        }
                    }
                }
                if !fields.is_empty() {
                    fields.sort_by_key(|f| f.start_byte());
                    fields.dedup_by_key(|f| f.id());
                    let mut d = r.at(m, q.range(m, j), MSG);
                    d.related = fields.into_iter().map(|f| q.range(m, f)).collect();
                    out.push(d);
                }
            }
        });
        out
    }
}

/// QueryToMissingMetadata: a query names a metadata object (`РегистрСведений.Имя`, a cube or a dimension
/// table of an external data source) that the configuration does not have. Not in an extension: it uses
/// objects of the base configuration it does not show.
pub mod query_to_missing_metadata {
    use super::*;
    use std::collections::{HashMap, HashSet};
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, OnceLock};
    pub static RULE: Rule = Rule { key: "QueryToMissingMetadata", kind: "ERROR", severity: "BLOCKER", default_on: true, check };

    fn msg(name: &str) -> String {
        format!("Исправьте обращение к несуществующему метаданному \"{name}\" в запросе")
    }

    /// The names in a folder (lowercase): `X.xml` files of a dump, `X` folders of EDT; read once.
    fn names(dir: &Path, edt: bool) -> HashSet<String> {
        static ALL: OnceLock<Mutex<HashMap<PathBuf, HashSet<String>>>> = OnceLock::new();
        let mut g = ALL.get_or_init(Default::default).lock().unwrap();
        g.entry(dir.to_path_buf())
            .or_insert_with(|| {
                std::fs::read_dir(dir)
                    .map(|rd| {
                        rd.flatten()
                            .filter_map(|e| {
                                let p = e.path();
                                if edt {
                                    p.is_dir().then(|| p.file_name().unwrap().to_string_lossy().to_lowercase())
                                } else {
                                    (p.extension()? == "xml").then(|| p.file_stem().unwrap().to_string_lossy().to_lowercase())
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            })
            .clone()
    }

    fn has(dir: &Path, edt: bool, name: &str) -> bool {
        names(dir, edt).contains(&name.to_lowercase())
    }

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        let Some(meta) = crate::types::meta::for_path(&m.path) else { return out };
        if meta.extension {
            return out;
        }
        each(m, &mut |q| {
            if q.template {
                return;
            }
            let mut names_of: Vec<Node> = Vec::new();
            for n in q.of_kind(&["table_source", "join_clause", "virtual_table_source"]) {
                let field = match n.kind() {
                    "join_clause" => "source",
                    _ => "name",
                };
                if let Some(s) = n.child_by_field_name(field).filter(|s| s.kind() == "dotted_identifier") {
                    names_of.push(s);
                }
            }
            for n in q.of_kind(&["cast_type", "type_literal", "reference_check_expression"]) {
                names_of.extend(kids(n).into_iter().filter(|k| k.kind() == "dotted_identifier"));
            }
            for s in names_of {
                let ids: Vec<Node> = kids(s).into_iter().filter(|k| k.kind() == "identifier").collect();
                if ids.len() < 2 {
                    continue;
                }
                let l = q.src(ids[0]).to_lowercase();
                let Some(dir) = super::ref_overuse::KINDS.iter().find(|k| k.0 == l || k.1 == l).map(|k| k.2) else { continue };
                let base = meta.root.join(dir);
                let name = q.src(ids[1]);
                // a placeholder (`%Имя`, `#Имя`, `[Имя`), or a word the module replaces (`СтрЗаменить(Текст, "Имя", …)`)
                let between = q.shown[ids[0].end_byte()..ids[1].start_byte()].trim();
                if name.is_empty() || between != "." || !name.chars().all(|c| c.is_alphanumeric() || c == '_') || m.text.contains(&format!("\"{name}\"")) {
                    continue;
                }
                if !has(&base, meta.edt, name) {
                    out.push(r.at(m, q.span(m, ids[0], ids[1]), msg(&q.shown[ids[0].start_byte()..ids[1].end_byte()])));
                    continue;
                }
                // a cube of an external data source and its dimension table (XML dump)
                let word = |i: usize, w: &[&str]| ids.get(i).is_some_and(|n| w.iter().any(|x| x.eq_ignore_ascii_case(q.src(*n)) || x.to_lowercase() == q.src(*n).to_lowercase()));
                if dir != "ExternalDataSources" || meta.edt || !word(2, &["Куб", "Cube"]) {
                    continue;
                }
                let Some(cube) = ids.get(3) else { continue };
                let cubes = base.join(name).join("Cubes");
                let cube_ok = has(&cubes, false, q.src(*cube));
                if !cube_ok {
                    out.push(r.at(m, q.range(m, *cube), msg(q.src(*cube))));
                }
                if let (true, Some(t)) = (word(4, &["ТаблицаИзмерения", "DimensionTable"]), ids.get(5)) {
                    if !cube_ok || !has(&cubes.join(q.src(*cube)).join("DimensionTables"), false, q.src(*t)) {
                        out.push(r.at(m, q.range(m, *t), msg(q.src(*t))));
                    }
                }
            }
        });
        out
    }
}

/// CompositeFieldDereference (ITS, «Получение данных через точку от полей составного типа»): a field of a
/// reference of several types taken through a dot (`Продажи.Регистратор.Номер`): the query joins the tables of
/// every type the field may have. `ВЫРАЗИТЬ(Продажи.Регистратор КАК Документ.X).Номер` joins one.
/// The types come from the configuration: the attribute's types, or the documents that write the register.
pub mod composite_field_dereference {
    use super::*;
    use crate::types::meta::{Meta, KINDS as META_KINDS};
    use std::collections::HashMap;
    pub static RULE: Rule = Rule { key: "CompositeFieldDereference", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

    /// A source of a FROM: its kind folder, object and tabular section.
    #[derive(Clone)]
    struct Src {
        dir: &'static str,
        name: String,
        table: Option<String>,
    }

    fn kind_dir(word: &str) -> Option<&'static str> {
        let l = word.to_lowercase();
        super::ref_overuse::KINDS.iter().find(|k| k.0 == l || k.1 == l).map(|k| k.2)
    }

    fn ids<'a>(q: &'a Query, n: Node) -> Vec<&'a str> {
        kids(n).into_iter().filter(|k| k.kind() == "identifier").map(|k| q.src(k)).collect()
    }

    fn sources(q: &Query, section: Node) -> HashMap<String, Src> {
        let mut out = HashMap::new();
        let Some(from) = kid(section, "from_clause") else { return out };
        let mut stack = vec![from];
        while let Some(n) = stack.pop() {
            match n.kind() {
                "table_source" | "join_clause" => {
                    let src = n.child_by_field_name(if n.kind() == "join_clause" { "source" } else { "name" });
                    let alias = kid(n, "source_alias").and_then(|a| kid(a, "identifier")).map(|a| q.src(a).to_lowercase());
                    let dotted = src.and_then(|s| match s.kind() {
                        "dotted_identifier" => Some(s),
                        "virtual_table_source" => s.child_by_field_name("name").filter(|x| x.kind() == "dotted_identifier"),
                        _ => None,
                    });
                    if let (Some(d), Some(a)) = (dotted, alias) {
                        let p = ids(q, d);
                        if let Some(dir) = p.first().and_then(|k| kind_dir(k)) {
                            if p.len() >= 2 {
                                // `Документ.X.Товары` — a tabular section; `РегистрНакопления.X.Обороты` — a virtual table
                                let table = (p.len() == 3 && !matches!(src.map(|s| s.kind()), Some("virtual_table_source"))).then(|| p[2].to_string());
                                out.insert(a, Src { dir, name: p[1].to_string(), table });
                            }
                        }
                    }
                    stack.extend(kids(n).into_iter().filter(|k| k.kind() == "join_clause"));
                }
                "nested_query_source" => {}
                _ => stack.extend(kids(n)),
            }
        }
        out
    }

    /// The reference types a field of a source may have (`Документ.X` each).
    fn field_types(meta: &Meta, s: &Src, field: &str) -> Vec<String> {
        let lf = field.to_lowercase();
        if s.table.is_none() && matches!(lf.as_str(), "регистратор" | "recorder") {
            let kind = match s.dir {
                "AccumulationRegisters" => "AccumulationRegister",
                "InformationRegisters" => "InformationRegister",
                "AccountingRegisters" => "AccountingRegister",
                "CalculationRegisters" => "CalculationRegister",
                _ => return vec![],
            };
            return meta.recorders(kind, &s.name).into_iter().map(|d| format!("Документ.{d}")).collect();
        }
        let Some(k) = META_KINDS.iter().find(|k| k.dir == s.dir) else { return vec![] };
        let Some(o) = meta.object(k, &s.name) else { return vec![] };
        let attrs = match &s.table {
            None => Some(&o.attrs),
            Some(t) => o.tables.iter().find(|(n, _)| n.to_lowercase() == t.to_lowercase()).map(|(_, a)| a),
        };
        let Some(ty) = attrs.and_then(|a| a.iter().find(|(n, _)| n.to_lowercase() == lf).map(|(_, t)| t)) else { return vec![] };
        if ty.any {
            return vec![];
        }
        ty.tys.iter().filter(|t| t.name.contains("Ссылка.")).map(|t| t.name.replacen("Ссылка.", ".", 1)).collect()
    }

    /// `Документ.X` → `Document.X`.
    fn english_type(t: &str) -> String {
        const EN: &[(&str, &str)] = &[
            ("Документ", "Document"), ("Справочник", "Catalog"), ("Перечисление", "Enum"),
            ("ПланВидовХарактеристик", "ChartOfCharacteristicTypes"), ("ПланСчетов", "ChartOfAccounts"),
            ("ПланВидовРасчета", "ChartOfCalculationTypes"), ("ПланОбмена", "ExchangePlan"),
            ("БизнесПроцесс", "BusinessProcess"), ("Задача", "Task"),
        ];
        match t.split_once('.') {
            Some((k, n)) => format!("{}.{n}", EN.iter().find(|e| e.0 == k).map_or(k, |e| e.1)),
            None => t.to_string(),
        }
    }

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        let Some(meta) = crate::types::meta::for_path(&m.path) else { return out };
        each(m, &mut |q| {
            if q.template {
                return;
            }
            for section in q.of_kind(&["select_section"]) {
                let srcs = sources(q, section);
                if srcs.is_empty() {
                    continue;
                }
                let mut stack = kids(section);
                while let Some(n) = stack.pop() {
                    match n.kind() {
                        "query" | "select_section" | "from_clause" | "into_clause" => continue,
                        "dotted_identifier" => {
                            let skip = n.parent().is_some_and(|p| matches!(p.kind(), "predefined_value_literal" | "type_literal" | "cast_type" | "reference_check_expression"));
                            let p = ids(q, n);
                            if skip || p.len() < 3 || super::ref_overuse::KINDS.iter().any(|k| k.0 == p[0].to_lowercase() || k.1 == p[0].to_lowercase()) {
                                continue;
                            }
                            let Some(s) = srcs.get(&p[0].to_lowercase()) else { continue };
                            // `.Ссылка` is the field itself (RefOveruse)
                            if matches!(p[2].to_lowercase().as_str(), "ссылка" | "ref") {
                                continue;
                            }
                            let types = field_types(&meta, s, p[1]);
                            if types.len() < 2 {
                                continue;
                            }
                            let rest = p[2..].join(".");
                            // the query in English (`SELECT ... CAST(... AS Document.X)`): the hint too
                            let english = !q.shown.to_lowercase().contains("выбрать");
                            let (cast, as_, ty) = if english { ("CAST", "AS", english_type(&types[0])) } else { ("ВЫРАЗИТЬ", "КАК", types[0].clone()) };
                            out.push(r.at(
                                m,
                                q.range(m, n),
                                format!(
                                    "Поле \"{}\" получено через точку от поля составного типа: запрос соединится с таблицами всех {} его типов. Получите его через {cast}({}.{} {as_} {ty}).{}",
                                    q.src(n), types.len(), p[0], p[1], rest
                                ),
                            ));
                        }
                        _ => stack.extend(kids(n)),
                    }
                }
            }
        });
        out.sort_by_key(|d| d.range);
        out
    }
}

/// TempTableWithoutIndex (1C tip): a temporary table that later batches join or filter by two or more times,
/// created without `ИНДЕКСИРОВАТЬ ПО`. Only a hint: an index costs time too, and pays off for a big table used
/// often — never «index every temporary table».
pub mod temp_table_without_index {
    use super::*;
    use std::collections::BTreeSet;
    pub static RULE: Rule = Rule { key: "TempTableWithoutIndex", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

    fn under(n: Node, kinds: &[&str]) -> bool {
        crate::module::ancestors(n).any(|a| kinds.contains(&a.kind()))
    }

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        each(m, &mut |q| {
            if q.template {
                return;
            }
            let Some(pkg) = q.of_kind(&["query_package"]).into_iter().next() else { return };
            let batches: Vec<Node> = kids(pkg).into_iter().filter(|k| matches!(k.kind(), "query" | "destroy_statement")).collect();
            for (i, b) in batches.iter().enumerate() {
                for into in q.of_kind(&["into_clause"]).into_iter().filter(|n| n.start_byte() >= b.start_byte() && n.end_byte() <= b.end_byte()) {
                    let Some(name) = into.child_by_field_name("name") else { continue };
                    let table = q.src(name).to_lowercase();
                    let section = into.parent().unwrap();
                    if kid(section, "index_by_clause").is_some() {
                        continue;
                    }
                    let mut uses = 0;
                    let mut fields = BTreeSet::new();
                    for later in &batches[i + 1..] {
                        if later.kind() == "destroy_statement" {
                            if later.child_by_field_name("name").is_some_and(|n| q.src(n).to_lowercase() == table) {
                                break;
                            }
                            continue;
                        }
                        for n in q.of_kind(&["table_source", "join_clause"]).into_iter().filter(|n| n.start_byte() >= later.start_byte() && n.end_byte() <= later.end_byte()) {
                            let src = n.child_by_field_name(if n.kind() == "join_clause" { "source" } else { "name" });
                            if !src.is_some_and(|s| q.src(s).to_lowercase() == table) {
                                continue;
                            }
                            let joined = n.kind() == "join_clause" || kids(n).iter().any(|k| k.kind() == "join_clause");
                            let filtered = under(n, &["where_clause", "condition"]) || crate::module::ancestors(n).any(|a| a.kind() == "join_clause" && a.child_by_field_name("condition").is_some_and(|c| c.start_byte() <= n.start_byte() && n.end_byte() <= c.end_byte()));
                            if !(joined || filtered) {
                                continue;
                            }
                            uses += 1;
                            // the fields of the table in the join's condition
                            let alias = kid(n, "source_alias").and_then(|a| kid(a, "identifier")).map(|a| q.src(a).to_lowercase()).unwrap_or(table.clone());
                            let joins: Vec<Node> = if n.kind() == "join_clause" { vec![n] } else { kids(n).into_iter().filter(|k| k.kind() == "join_clause").collect() };
                            for j in joins {
                                let Some(c) = j.child_by_field_name("condition") else { continue };
                                let mut stack = vec![c];
                                while let Some(x) = stack.pop() {
                                    if x.kind() == "dotted_identifier" {
                                        let p: Vec<&str> = kids(x).into_iter().filter(|k| k.kind() == "identifier").map(|k| q.src(k)).collect();
                                        if p.len() == 2 && p[0].to_lowercase() == alias {
                                            fields.insert(p[1].to_string());
                                        }
                                        continue;
                                    }
                                    stack.extend(kids(x));
                                }
                            }
                        }
                    }
                    if uses >= 2 {
                        let by = if fields.is_empty() { String::new() } else { format!(" ПО {}", fields.into_iter().collect::<Vec<_>>().join(", ")) };
                        out.push(r.at(
                            m,
                            q.range(m, name),
                            format!("Временная таблица \"{}\" используется в {uses} соединениях и отборах, но создана без индекса: если она большая, добавьте ИНДЕКСИРОВАТЬ{by}", q.src(name)),
                        ));
                    }
                }
            }
        });
        out
    }
}
