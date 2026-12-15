//! The fields a configuration's list query names that its tables do not have (port of query-builder-core.js
//! checkQuery with { whole, fieldsOnly }, as queryHasUnavailableTableOrField of v8-form-export.js calls it).
use super::ctx::{Opts, TableSchema};
use super::query::kind_by_name;
use super::sdbl::{Expr, FromClause, InValues, Select, Source, Statement};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// A source of a scope: what it reads.
#[derive(Default, Debug)]
struct Desc {
    fields: Option<HashMap<String, String>>,
    types: HashMap<String, Vec<String>>,
    tabular: HashMap<String, Vec<String>>,
    physical: bool,
}

#[derive(Default)]
struct Scope {
    map: Vec<(String, Rc<Desc>)>,
    outer: Option<Rc<RefCell<Scope>>>,
    complete: bool,
    check_undefined: bool,
    columns: Option<HashMap<String, String>>,
    union_branches: Vec<(Select, Rc<RefCell<Scope>>)>,
}
type S = Rc<RefCell<Scope>>;

impl Scope {
    fn get(&self, k: &str) -> Option<Rc<Desc>> {
        self.map.iter().find(|(n, _)| n == k).map(|(_, d)| d.clone())
    }
    fn set(&mut self, k: String, d: Rc<Desc>) {
        if let Some(e) = self.map.iter_mut().find(|(n, _)| *n == k) {
            e.1 = d;
        } else {
            self.map.push((k, d));
        }
    }
}

#[derive(Clone, Default)]
struct Member {
    types: Option<Vec<String>>,
    tabular: Vec<String>,
}

fn templated(s: &str) -> bool {
    s.contains(['#', '%', '{', '}', '&'])
}

const KINDS: &[(&str, &str, &str)] = &[
    ("Справочник", "Catalog", "Catalog"),
    ("Документ", "Document", "Document"),
    ("РегистрСведений", "InformationRegister", "InformationRegister"),
    ("РегистрНакопления", "AccumulationRegister", "AccumulationRegister"),
    ("РегистрБухгалтерии", "AccountingRegister", "AccountingRegister"),
    ("РегистрРасчета", "CalculationRegister", "CalculationRegister"),
    ("ПланВидовХарактеристик", "ChartOfCharacteristicTypes", "ChartOfCharacteristicTypes"),
    ("ПланСчетов", "ChartOfAccounts", "ChartOfAccounts"),
    ("ПланВидовРасчета", "ChartOfCalculationTypes", "ChartOfCalculationTypes"),
    ("Перечисление", "Enum", "Enum"),
    ("ПланОбмена", "ExchangePlan", "ExchangePlan"),
    ("БизнесПроцесс", "BusinessProcess", "BusinessProcess"),
    ("Задача", "Task", "Task"),
    ("ЖурналДокументов", "DocumentJournal", ""),
    ("Константа", "Constant", ""),
    ("Последовательность", "Sequence", ""),
    ("КритерийОтбора", "FilterCriterion", ""),
];
/// KIND: a table kind word (either language) → its object kind ("" for none).
fn kind(word: &str) -> Option<&'static str> {
    let l = word.to_lowercase();
    KINDS.iter().find(|k| k.0.to_lowercase() == l || k.1.to_lowercase() == l).map(|k| k.2)
}
const REF_TABLE: &[(&str, &str)] = &[
    ("CatalogRef", "Справочник"),
    ("DocumentRef", "Документ"),
    ("ChartOfCharacteristicTypesRef", "ПланВидовХарактеристик"),
    ("ChartOfAccountsRef", "ПланСчетов"),
    ("ChartOfCalculationTypesRef", "ПланВидовРасчета"),
    ("ExchangePlanRef", "ПланОбмена"),
    ("BusinessProcessRef", "БизнесПроцесс"),
    ("TaskRef", "Задача"),
];
fn ref_table(ty: &str) -> Option<String> {
    let m = crate::re!(r"^cfg:([A-Za-z]+)\.([^.]+)$").captures(ty)?;
    REF_TABLE.iter().find(|(k, _)| *k == &m[1]).map(|(_, ru)| format!("{ru}.{}", &m[2]))
}
fn period_word(w: &str) -> bool {
    const P: &[&str] = &["секунда", "минута", "час", "день", "неделя", "декада", "месяц", "квартал", "полугодие", "год", "second", "minute", "hour", "day", "week", "tendays", "month", "quarter", "halfyear", "year", "деньгода", "деньнедели", "деньмесяца", "dayofyear", "weekday"];
    P.contains(&w)
}

struct Check<'a> {
    opts: &'a Opts,
    problems: usize,
    unavailable: bool,
    tables: HashMap<String, Option<Rc<Desc>>>,
    temps: HashMap<String, Rc<Desc>>,
}

fn desc_of(s: &TableSchema) -> Desc {
    Desc { fields: Some(s.fields.clone()), types: s.types.clone(), tabular: s.tabular.clone(), physical: false }
}

impl<'a> Check<'a> {
    fn table(&mut self, name: &str) -> Option<Rc<Desc>> {
        let key = name.to_lowercase();
        if let Some(t) = self.tables.get(&key) {
            return t.clone();
        }
        let dot = name.find('.');
        let r = dot.and_then(|d| {
            let class = &name[..d];
            let k = kind_by_name(class)?;
            let schema = self.opts.query_table_fields(&format!("{k}{}", &name[d..]), Some(class))?;
            if schema.unavailable {
                self.unavailable = true;
                return None;
            }
            Some(Rc::new(desc_of(&schema)))
        });
        self.tables.insert(key, r.clone());
        r
    }

    fn scope_of_alias(aliases: &S, name: &str) -> Option<S> {
        let mut s = Some(aliases.clone());
        while let Some(sc) = s {
            if sc.borrow().get(name).is_some() {
                return Some(sc);
            }
            s = sc.borrow().outer.clone();
        }
        None
    }

    fn member_info(d: &Desc, key: &str) -> Member {
        Member { types: d.types.get(key).cloned(), tabular: d.tabular.get(key).cloned().unwrap_or_default() }
    }
    fn combine(members: &[Option<Member>]) -> Member {
        let types = if members.iter().all(|m| m.as_ref().is_some_and(|m| m.types.is_some())) {
            let mut v: Vec<String> = Vec::new();
            for m in members.iter().flatten() {
                for t in m.types.as_ref().unwrap() {
                    if !v.contains(t) {
                        v.push(t.clone());
                    }
                }
            }
            Some(v)
        } else {
            None
        };
        let mut tabular: Vec<String> = Vec::new();
        for m in members.iter().flatten() {
            for t in &m.tabular {
                if !tabular.contains(t) {
                    tabular.push(t.clone());
                }
            }
        }
        Member { types, tabular }
    }

    fn field(&mut self, parts: &[String], aliases: &S, report: bool) -> Option<Member> {
        if templated(&parts.join(".")) {
            return None;
        }
        let p0 = parts[0].to_lowercase();
        let alias_scope = Self::scope_of_alias(aliases, &p0);
        let Some(a) = alias_scope.as_ref().and_then(|s| s.borrow().get(&p0)) else {
            return self.unqualified(&parts[0], aliases, &parts[1..], report);
        };
        let f = &parts[1];
        let mut s = Some(aliases.clone());
        while let Some(sc) = s {
            if sc.borrow().map.iter().any(|(_, d)| d.tabular.contains_key(&p0)) {
                if report {
                    self.problems += 1;
                }
                return None;
            }
            if alias_scope.as_ref().is_some_and(|x| Rc::ptr_eq(x, &sc)) {
                break;
            }
            s = sc.borrow().outer.clone();
        }
        let fields = a.fields.as_ref()?;
        if f == "*" {
            return None;
        }
        if !fields.contains_key(&f.to_lowercase()) {
            if report {
                self.problems += 1;
            }
            return None;
        }
        self.follow(&a, f, &parts[2..], report)
    }

    fn follow(&mut self, a: &Desc, f: &str, parts: &[String], report: bool) -> Option<Member> {
        if report && parts.is_empty() {
            return None;
        }
        let mut member = Self::member_info(a, &f.to_lowercase());
        for (i, n) in parts.iter().enumerate() {
            let types = member.types.clone()?;
            if n == "*" {
                return None;
            }
            let key = n.to_lowercase();
            let mut uniq: Vec<String> = Vec::new();
            for t in types {
                if !uniq.contains(&t) {
                    uniq.push(t);
                }
            }
            let mut targets = Vec::new();
            for t in &uniq {
                let target = ref_table(t).and_then(|rt| self.table(&rt));
                match target {
                    Some(d) if d.fields.is_some() => targets.push(d),
                    _ => return None,
                }
            }
            let matches: Vec<Rc<Desc>> = targets.into_iter().filter(|d| d.fields.as_ref().unwrap().contains_key(&key)).collect();
            if matches.is_empty() {
                if report {
                    self.problems += 1;
                }
                return None;
            }
            if report && i == parts.len() - 1 {
                return None;
            }
            member = Self::combine(&matches.iter().map(|d| Some(Self::member_info(d, &key))).collect::<Vec<_>>());
        }
        Some(member)
    }

    fn unqualified(&mut self, name: &str, aliases: &S, tail: &[String], report: bool) -> Option<Member> {
        if name.is_empty() || name == "*" || templated(name) {
            return None;
        }
        let key = name.to_lowercase();
        if kind(&key).is_some() || period_word(&key) {
            return None;
        }
        let mut s = Some(aliases.clone());
        while let Some(sc) = s {
            let b = sc.borrow();
            if !b.complete || !b.check_undefined || report && b.columns.as_ref().is_some_and(|c| c.contains_key(&key)) {
                return None;
            }
            let sources: Vec<Rc<Desc>> = b.map.iter().filter(|(_, d)| d.fields.as_ref().is_some_and(|f| f.contains_key(&key))).map(|(_, d)| d.clone()).collect();
            if !sources.is_empty() {
                drop(b);
                return if sources.len() == 1 { self.follow(&sources[0], name, tail, report) } else { None };
            }
            s = b.outer.clone();
        }
        if report {
            self.problems += 1;
        }
        None
    }

    fn projected_reference(target: Option<&Expr>, len: usize) -> Option<Member> {
        let Some(Expr::Compound(p)) = target else { return None };
        if p.len() != len {
            return None;
        }
        let ok = kind(&p[0]).filter(|k| !k.is_empty())?;
        let k = format!("{ok}Ref");
        REF_TABLE.iter().any(|(r, _)| *r == k).then(|| Member { types: Some(vec![format!("cfg:{k}.{}", p[1])]), tabular: vec![] })
    }

    fn projected_member(&mut self, e: &Expr, aliases: &S) -> Option<Member> {
        let plain = || Some(Member { types: Some(vec![]), tabular: vec![] });
        match e {
            Expr::Ident(n) => self.unqualified(n, aliases, &[], false),
            Expr::Compound(p) => self.field(p, aliases, false),
            Expr::Literal(..) | Expr::Param(_) => plain(),
            Expr::TableProjection(x, _) => self.projected_member(x, aliases),
            Expr::Func(name, args) if crate::re!(r"(?i)^(выразить|cast)$").is_match(name) => {
                let target = args.get(1);
                if let Some(r) = Self::projected_reference(target, 2) {
                    return Some(r);
                }
                if let Some(Expr::Ident(n)) = target {
                    if crate::re!(r"(?i)^(число|number|строка|string|булево|boolean|дата|date|datetime)$").is_match(n) {
                        return plain();
                    }
                }
                None
            }
            Expr::Case(cases, els) => {
                let mut r: Vec<Option<Member>> = Vec::new();
                for (_, t) in cases {
                    r.push(self.projected_member(t, aliases));
                }
                if let Some(x) = els {
                    r.push(self.projected_member(x, aliases));
                }
                Some(Self::combine(&r))
            }
            Expr::Aggregate(k, x) => match k.as_str() {
                "MIN" | "MAX" => self.projected_member(x, aliases),
                _ => plain(),
            },
            Expr::Func(name, args) if crate::re!(r"(?i)^(значение|value)$").is_match(name) => Self::projected_reference(args.first(), 3),
            Expr::Func(name, args) if crate::re!(r"(?i)^(естьnull|isnull)$").is_match(name) && args.len() == 2 => {
                let r: Vec<Option<Member>> = args.iter().map(|a| self.projected_member(a, aliases)).collect();
                Some(Self::combine(&r))
            }
            _ => None,
        }
    }

    fn walk(&mut self, e: &Expr, aliases: Option<&S>) {
        match e {
            Expr::Func(name, args) => {
                if crate::re!(r"(?i)^(значение|value|тип|type)$").is_match(name) {
                    return;
                }
                if crate::re!(r"(?i)^(выразить|cast)$").is_match(name) {
                    if let Some(a) = args.first() {
                        self.walk(a, aliases);
                    }
                    return;
                }
                args.iter().for_each(|a| self.walk(a, aliases));
            }
            Expr::TableProjection(x, fields) => {
                self.walk(x, aliases);
                let Some(al) = aliases else { return };
                let sections = self.projected_member(x, al).map(|m| m.tabular).unwrap_or_default();
                if sections.len() == 1 {
                    if let Some(section) = self.table(&sections[0]).filter(|s| s.fields.is_some()) {
                        let scope = Rc::new(RefCell::new(Scope { map: vec![(String::new(), section)], complete: true, check_undefined: true, outer: Some(al.clone()), ..Default::default() }));
                        for f in fields {
                            self.walk(&f.expr, Some(&scope));
                        }
                    }
                }
            }
            Expr::Binary(op, l, r) => {
                self.walk(l, aliases);
                if op != "REFS" {
                    self.walk(r, aliases);
                }
            }
            Expr::Compound(p) => {
                if let Some(al) = aliases {
                    if p.len() >= 2 {
                        self.field(p, al, true);
                    }
                }
            }
            Expr::Ident(n) => {
                if let Some(al) = aliases {
                    self.unqualified(n, al, &[], true);
                }
            }
            Expr::Unary(_, x) | Expr::Aggregate(_, x) | Expr::Annotated(x, _) | Expr::Member(x, _) => self.walk(x, aliases),
            Expr::Between(a, b, c) => {
                self.walk(a, aliases);
                self.walk(b, aliases);
                self.walk(c, aliases);
            }
            Expr::Like(a, b, c) => {
                self.walk(a, aliases);
                self.walk(b, aliases);
                if let Some(c) = c {
                    self.walk(c, aliases);
                }
            }
            Expr::In(x, v) => {
                self.walk(x, aliases);
                match v {
                    InValues::List(l) => l.iter().for_each(|y| self.walk(y, aliases)),
                    InValues::Select(q) => {
                        self.select(q, aliases.cloned(), None);
                    }
                }
            }
            Expr::Case(cases, els) => {
                for (w, t) in cases {
                    self.walk(w, aliases);
                    self.walk(t, aliases);
                }
                if let Some(x) = els {
                    self.walk(x, aliases);
                }
            }
            Expr::Tuple(v) => v.iter().for_each(|y| self.walk(y, aliases)),
            _ => {}
        }
    }

    fn columns(st: &Select) -> Option<HashMap<String, String>> {
        let mut cols = HashMap::new();
        for f in &st.fields {
            let name = f.alias.clone().or_else(|| match &f.expr {
                Expr::Compound(p) if p.len() == 2 && p[1] != "*" => Some(p[1].clone()),
                Expr::Ident(n) if n != "*" => Some(n.clone()),
                _ => None,
            })?;
            if templated(&name) {
                return None;
            }
            cols.insert(name.to_lowercase(), name);
        }
        (!cols.is_empty()).then_some(cols)
    }

    fn source(&mut self, src: &Source, alias: Option<&str>, on: Option<&Expr>, joins: &[(&Source, Option<&str>, Option<&Expr>)], aliases: &S) {
        let mut alias = alias.map(String::from);
        let mut description: Option<Rc<Desc>> = None;
        let mut physical = false;
        match src {
            Source::Table(name, params) => {
                let parts: Vec<&str> = name.split('.').collect();
                if parts.len() == 1 && !templated(name) {
                    description = self.temps.get(&name.to_lowercase()).cloned();
                } else {
                    physical = true;
                    description = self.table(name);
                    if let Some(p) = params {
                        p.iter().for_each(|e| self.walk(e, None));
                    }
                }
                if alias.is_none() {
                    alias = parts.last().map(|s| s.to_string());
                }
            }
            Source::Subquery(q) => {
                let selected = self.select(q, Some(aliases.clone()), None);
                description = Some(Rc::new(self.projected_table(q, &selected, false)));
            }
            Source::Joined(_) => {}
        }
        if !description.as_ref().is_some_and(|d| d.fields.is_some()) {
            aliases.borrow_mut().complete = false;
        }
        if let Some(a) = alias {
            let d = description.map(|d| Desc { fields: d.fields.clone(), types: d.types.clone(), tabular: d.tabular.clone(), physical }).unwrap_or(Desc { physical, ..Default::default() });
            aliases.borrow_mut().set(a.to_lowercase(), Rc::new(d));
        }
        if let Some(on) = on {
            self.walk(on, Some(aliases));
        }
        for (s, a, o) in joins {
            self.source(s, *a, *o, &[], aliases);
        }
    }

    fn select(&mut self, st: &Select, outer: Option<S>, union_columns: Option<Option<HashMap<String, String>>>) -> S {
        let has_sources = !st.from.is_empty();
        let aliases: S = Rc::new(RefCell::new(Scope { outer: if has_sources { outer.clone() } else { None }, complete: true, ..Default::default() }));
        for c in &st.from {
            let FromClause { source, alias, joins } = c;
            let js: Vec<(&Source, Option<&str>, Option<&Expr>)> = joins.iter().map(|j| (&j.source, j.alias.as_deref(), Some(&j.on))).collect();
            self.source(source, alias.as_deref(), None, &js, &aliases);
        }
        aliases.borrow_mut().check_undefined = true;
        let mut cols = HashMap::new();
        for f in &st.fields {
            if let Some(a) = &f.alias {
                cols.insert(a.to_lowercase(), a.clone());
            }
            if let Expr::Compound(p) = &f.expr {
                cols.insert(p.last().unwrap().to_lowercase(), "1".into());
            }
        }
        aliases.borrow_mut().columns = Some(cols);
        // fields
        let projected = aliases.borrow_mut().columns.take();
        for f in &st.fields {
            self.walk(&f.expr, Some(&aliases));
        }
        aliases.borrow_mut().columns = projected;
        for e in st.where_.iter().chain(st.group_by.iter()).chain(st.having.iter()) {
            self.walk(e, Some(&aliases));
        }
        let names = union_columns.clone().unwrap_or_else(|| Self::columns(st));
        aliases.borrow_mut().union_branches.clear();
        for u in &st.unions {
            let scope = self.select(u, outer.clone(), Some(names.clone()));
            aliases.borrow_mut().union_branches.push((u.clone(), scope));
        }
        if let Some(uc) = &union_columns {
            let (projected, complete) = {
                let b = aliases.borrow();
                (b.columns.clone(), b.complete)
            };
            {
                let mut b = aliases.borrow_mut();
                b.columns = uc.clone();
                b.complete = uc.is_some() && complete;
            }
            for e in &st.order_by {
                self.walk(e, Some(&aliases));
            }
            let mut b = aliases.borrow_mut();
            b.columns = projected;
            b.complete = complete;
        } else {
            for e in &st.order_by {
                self.walk(e, Some(&aliases));
            }
        }
        let save = aliases.borrow().check_undefined;
        aliases.borrow_mut().check_undefined = false;
        for e in &st.totals {
            self.walk(e, Some(&aliases));
        }
        aliases.borrow_mut().check_undefined = save;
        aliases
    }

    /// projection: the shape (sources of each item) and the members of a select list.
    #[allow(clippy::type_complexity)]
    fn projection(&mut self, st: &Select, aliases: &S, into: bool, union_member: bool) -> Option<(Vec<Option<Vec<Rc<Desc>>>>, Vec<(Option<String>, Member)>)> {
        let mut shape = Vec::new();
        let mut members = Vec::new();
        let mut failed = false;
        for f in &st.fields {
            let name = match (&f.alias, &f.expr) {
                (Some(a), _) => Some(a.clone()),
                (None, Expr::Compound(p)) if !p.iter().any(|x| x == "*") => {
                    let from = if Self::scope_of_alias(aliases, &p[0].to_lowercase()).is_some() { 1 } else { 0 };
                    Some(p[from..].concat())
                }
                (None, Expr::Ident(n)) if n != "*" => Some(n.clone()),
                _ => None,
            };
            let sources: Option<Vec<Option<Rc<Desc>>>> = match &f.expr {
                Expr::Ident(n) if n == "*" => Some(aliases.borrow().map.iter().map(|(_, d)| Some(d.clone())).collect()),
                Expr::Compound(p) if p.len() == 2 && p[1] == "*" => Some(vec![aliases.borrow().get(&p[0].to_lowercase())]),
                _ => None,
            };
            match sources {
                None => {
                    let skip = match &name {
                        Some(n) => templated(n),
                        None => !union_member && !(into && matches!(f.expr, Expr::TableProjection(..))),
                    };
                    if skip {
                        failed = true;
                        continue;
                    }
                    shape.push(None);
                    let m = self.projected_member(&f.expr, aliases).unwrap_or_default();
                    members.push((name, m));
                }
                Some(srcs) => {
                    if srcs.is_empty() || srcs.iter().any(|s| !s.as_ref().is_some_and(|d| d.fields.is_some())) {
                        failed = true;
                        continue;
                    }
                    let srcs: Vec<Rc<Desc>> = srcs.into_iter().flatten().collect();
                    shape.push(Some(srcs.clone()));
                    for s in srcs {
                        if into && s.physical {
                            if !s.tabular.is_empty() {
                                self.problems += 1;
                            }
                            continue;
                        }
                        let mut entries: Vec<(&String, &String)> = s.fields.as_ref().unwrap().iter().collect();
                        entries.sort();
                        for (k, n) in entries {
                            members.push((Some(n.clone()), Self::member_info(&s, k)));
                        }
                    }
                }
            }
        }
        if into {
            for (_, m) in &members {
                if !m.tabular.is_empty() {
                    self.problems += 1;
                }
            }
        }
        if failed { None } else { Some((shape, members)) }
    }

    fn projected_table(&mut self, st: &Select, aliases: &S, into: bool) -> Desc {
        let first = self.projection(st, aliases, into, false);
        let branches_src: Vec<(Select, S)> = aliases.borrow().union_branches.iter().map(|(s, sc)| (s.clone(), sc.clone())).collect();
        let branches: Vec<_> = branches_src.iter().map(|(s, sc)| self.projection(s, sc, into, true)).collect();
        let Some((shape, members)) = first else { return Desc::default() };
        let same = branches.iter().all(|b| {
            b.as_ref().is_some_and(|(bs, bm)| {
                bm.len() == members.len() && bs.len() == shape.len() && shape.iter().zip(bs.iter()).all(|(a, o)| match (a, o) {
                    (Some(a), Some(o)) => a.len() == o.len() && a.iter().zip(o.iter()).all(|(x, y)| Rc::ptr_eq(x, y)),
                    (None, None) => true,
                    _ => false,
                })
            })
        });
        let mut d = Desc { fields: Some(HashMap::new()), ..Default::default() };
        for (i, (name, m)) in members.iter().enumerate() {
            let Some(name) = name else { continue };
            let key = name.to_lowercase();
            let merged = if same {
                let mut all = vec![Some(m.clone())];
                for b in &branches {
                    all.push(b.as_ref().and_then(|(_, bm)| bm.get(i).map(|x| x.1.clone())));
                }
                Self::combine(&all)
            } else {
                m.clone()
            };
            d.fields.as_mut().unwrap().insert(key.clone(), name.clone());
            if branches.is_empty() || same {
                if let Some(t) = merged.types {
                    d.types.insert(key.clone(), t);
                }
            }
            if !merged.tabular.is_empty() {
                d.tabular.insert(key, merged.tabular);
            }
        }
        d
    }
}

/// queryHasUnavailableTableOrField: the query reads a table the configuration cannot give or a field it lacks.
pub fn query_has_unavailable_table_or_field(opts: &Opts, query: &str) -> bool {
    let t = query.trim();
    if t.is_empty() {
        return false;
    }
    let Ok(batch) = super::sdbl::parse(t) else { return false };
    let mut c = Check { opts, problems: 0, unavailable: false, tables: HashMap::new(), temps: HashMap::new() };
    for q in &batch {
        match q {
            Statement::Select(s) => {
                let aliases = c.select(s, None, None);
                if let Some(into) = s.into.as_ref().filter(|i| !templated(i)) {
                    let d = c.projected_table(s, &aliases, true);
                    c.temps.insert(into.to_lowercase(), Rc::new(d));
                }
            }
            Statement::Drop(n) => {
                if !templated(n) {
                    c.temps.remove(&n.to_lowercase());
                }
            }
        }
    }
    c.unavailable || c.problems > 0
}
