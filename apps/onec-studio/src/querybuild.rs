//! The query builder of «Редактор» (ED-4): the tables a project offers to a query (objects, their tabular
//! sections, the virtual tables of registers) with their fields, a model of one query (fields, tables, joins,
//! conditions, grouping, order), the text of the query from the model, and the model back from a text the
//! builder can show (a query it cannot show is left to the code editor, never changed).

use std::path::Path;

/// A table kind of the query language by the folder of its collection: the Russian prefix of the table name.
pub fn table_prefix(folder: &str) -> Option<&'static str> {
    Some(match folder {
        "Catalogs" => "Справочник",
        "Documents" => "Документ",
        "Enums" => "Перечисление",
        "InformationRegisters" => "РегистрСведений",
        "AccumulationRegisters" => "РегистрНакопления",
        "AccountingRegisters" => "РегистрБухгалтерии",
        "CalculationRegisters" => "РегистрРасчета",
        "ChartsOfCharacteristicTypes" => "ПланВидовХарактеристик",
        "ChartsOfAccounts" => "ПланСчетов",
        "ChartsOfCalculationTypes" => "ПланВидовРасчета",
        "ExchangePlans" => "ПланОбмена",
        "BusinessProcesses" => "БизнесПроцесс",
        "Tasks" => "Задача",
        "DocumentJournals" => "ЖурналДокументов",
        "Constants" => "Константа",
        _ => return None,
    })
}

/// A field of a table: its name and type in words.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: String,
    pub ty: String,
}

fn f(name: &str, ty: &str) -> Field {
    Field { name: name.into(), ty: ty.into() }
}

/// A table the query can read.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// `Справочник.Номенклатура`, `Документ.Заказ.Товары`, `РегистрНакопления.Продажи.Обороты`.
    pub name: String,
    pub fields: Vec<Field>,
    /// Parameters of a virtual table (`&Период`…), shown, not required.
    pub virtual_params: &'static str,
}

/// The metadata of one object read from its XML: attributes, dimensions, resources, tabular sections.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjectMeta {
    pub attributes: Vec<Field>,
    pub dimensions: Vec<Field>,
    pub resources: Vec<Field>,
    /// Tabular sections with their attributes.
    pub sections: Vec<(String, Vec<Field>)>,
    /// A register of balances (`<RegisterType>Balance`).
    pub balance: bool,
    /// A periodical information register.
    pub periodical: bool,
}

fn tag_value(lines: &[&str], from: usize, to: usize, tag: &str) -> Option<String> {
    let (o, c) = (format!("<{tag}>"), format!("</{tag}>"));
    (from..to).find_map(|i| lines[i].trim().strip_prefix(o.as_str()).and_then(|x| x.strip_suffix(c.as_str())).map(str::to_string))
}

fn type_words(t: &str) -> String {
    let t = t.split_once(':').map(|x| x.1).unwrap_or(t);
    match t {
        "boolean" => "Булево".into(),
        "string" => "Строка".into(),
        "decimal" => "Число".into(),
        "dateTime" => "Дата".into(),
        _ => t.replace("CatalogRef.", "Справочник ").replace("DocumentRef.", "Документ ").replace("EnumRef.", "Перечисление "),
    }
}

fn end_of(lines: &[&str], i: usize, tag: &str) -> usize {
    let close = format!("</{tag}>");
    let d = lines[i].len() - lines[i].trim_start().len();
    (i + 1..lines.len()).find(|&k| lines[k].trim() == close && lines[k].len() - lines[k].trim_start().len() == d).unwrap_or(lines.len() - 1)
}

/// Reads the XML of an object of a Designer dump (`Catalogs/X.xml`).
pub fn object_meta(xml: &str) -> ObjectMeta {
    let lines: Vec<&str> = xml.split('\n').collect();
    let mut m = ObjectMeta { balance: xml.contains("<RegisterType>Balance</RegisterType>"), periodical: xml.contains("<InformationRegisterPeriodicity>") && !xml.contains("<InformationRegisterPeriodicity>Nonperiodical<"), ..Default::default() };
    let field_at = |i: usize, tag: &str| -> (Field, usize) {
        let e = end_of(&lines, i, tag);
        let name = tag_value(&lines, i, e, "Name").unwrap_or_default();
        let ty = (i..e).find_map(|k| lines[k].trim().strip_prefix("<v8:Type>").and_then(|x| x.strip_suffix("</v8:Type>")).map(type_words)).unwrap_or_default();
        (Field { name, ty }, e)
    };
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].trim_start();
        let tag = ["Attribute", "Dimension", "Resource", "TabularSection"].into_iter().find(|k| t.starts_with(&format!("<{k} uuid=")) && !t.ends_with("/>"));
        match tag {
            Some("TabularSection") => {
                let e = end_of(&lines, i, "TabularSection");
                let name = tag_value(&lines, i, e, "Name").unwrap_or_default();
                let mut fields = Vec::new();
                let mut k = i + 1;
                while k < e {
                    if lines[k].trim_start().starts_with("<Attribute uuid=") {
                        let (fl, ke) = field_at(k, "Attribute");
                        fields.push(fl);
                        k = ke;
                    }
                    k += 1;
                }
                m.sections.push((name, fields));
                i = e;
            }
            Some(tag) => {
                let (fl, e) = field_at(i, tag);
                match tag {
                    "Attribute" => m.attributes.push(fl),
                    "Dimension" => m.dimensions.push(fl),
                    _ => m.resources.push(fl),
                }
                i = e;
            }
            None => {}
        }
        i += 1;
    }
    m
}

/// The tables of one object, with standard fields first.
pub fn tables_of(folder: &str, name: &str, m: &ObjectMeta) -> Vec<Table> {
    let Some(p) = table_prefix(folder) else { return vec![] };
    let main = format!("{p}.{name}");
    let refty = |s: &str| format!("{s} {name}");
    let with = |mut std: Vec<Field>, extra: &[&Vec<Field>]| {
        for e in extra {
            std.extend(e.iter().cloned());
        }
        std
    };
    let mut out = Vec::new();
    match folder {
        "Catalogs" | "ChartsOfCharacteristicTypes" | "ChartsOfAccounts" | "ChartsOfCalculationTypes" | "ExchangePlans" | "Tasks" => {
            let std = vec![f("Ссылка", &refty(p)), f("Код", "Строка"), f("Наименование", "Строка"), f("ПометкаУдаления", "Булево"), f("Предопределенный", "Булево")];
            out.push(Table { name: main.clone(), fields: with(std, &[&m.attributes]), virtual_params: "" });
        }
        "Documents" | "BusinessProcesses" => {
            let std = vec![f("Ссылка", &refty(p)), f("Номер", "Строка"), f("Дата", "Дата"), f("Проведен", "Булево"), f("ПометкаУдаления", "Булево")];
            out.push(Table { name: main.clone(), fields: with(std, &[&m.attributes]), virtual_params: "" });
        }
        "Enums" => out.push(Table { name: main.clone(), fields: vec![f("Ссылка", &refty(p)), f("Порядок", "Число")], virtual_params: "" }),
        "InformationRegisters" => {
            let mut std = vec![];
            if m.periodical {
                std.push(f("Период", "Дата"));
            }
            out.push(Table { name: main.clone(), fields: with(std.clone(), &[&m.dimensions, &m.resources, &m.attributes]), virtual_params: "" });
            if m.periodical {
                let v = with(vec![f("Период", "Дата")], &[&m.dimensions, &m.resources]);
                out.push(Table { name: format!("{main}.СрезПоследних"), fields: v.clone(), virtual_params: "&Период, Отбор" });
                out.push(Table { name: format!("{main}.СрезПервых"), fields: v, virtual_params: "&Период, Отбор" });
            }
        }
        "AccumulationRegisters" => {
            let std = vec![f("Период", "Дата"), f("Регистратор", "Документ"), f("НомерСтроки", "Число"), f("Активность", "Булево")];
            out.push(Table { name: main.clone(), fields: with(std, &[&m.dimensions, &m.resources, &m.attributes]), virtual_params: "" });
            let suffixed = |s: &str| m.resources.iter().map(|r| f(&format!("{}{s}", r.name), &r.ty)).collect::<Vec<_>>();
            if m.balance {
                out.push(Table { name: format!("{main}.Остатки"), fields: with(m.dimensions.clone(), &[&suffixed("Остаток")]), virtual_params: "&Период, Отбор" });
                let mut both = suffixed("НачальныйОстаток");
                both.extend(suffixed("Приход"));
                both.extend(suffixed("Расход"));
                both.extend(suffixed("КонечныйОстаток"));
                out.push(Table { name: format!("{main}.ОстаткиИОбороты"), fields: with(m.dimensions.clone(), &[&both]), virtual_params: "&НачалоПериода, &КонецПериода, Периодичность, Отбор" });
            }
            out.push(Table { name: format!("{main}.Обороты"), fields: with(m.dimensions.clone(), &[&suffixed("Оборот")]), virtual_params: "&НачалоПериода, &КонецПериода, Периодичность, Отбор" });
        }
        "Constants" => out.push(Table { name: main.clone(), fields: vec![f("Значение", "")], virtual_params: "" }),
        _ => out.push(Table { name: main.clone(), fields: with(vec![], &[&m.dimensions, &m.resources, &m.attributes]), virtual_params: "" }),
    }
    for (s, fields) in &m.sections {
        let std = vec![f("Ссылка", &refty(p)), f("НомерСтроки", "Число")];
        out.push(Table { name: format!("{main}.{s}"), fields: with(std, &[fields]), virtual_params: "" });
    }
    out
}

/// The tables of a Designer dump: every object of the collections the query language reads.
pub fn project_tables(root: &Path) -> Vec<Table> {
    let mut out = Vec::new();
    for folder in ["Catalogs", "Documents", "Enums", "InformationRegisters", "AccumulationRegisters", "AccountingRegisters", "ChartsOfCharacteristicTypes", "ChartsOfAccounts", "ExchangePlans", "BusinessProcesses", "Tasks", "Constants"] {
        let Ok(rd) = std::fs::read_dir(root.join(folder)) else { continue };
        let mut names: Vec<_> = rd.flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".xml").map(str::to_string)).collect();
        names.sort();
        for n in names {
            let xml = std::fs::read_to_string(root.join(folder).join(format!("{n}.xml"))).unwrap_or_default();
            out.extend(tables_of(folder, &n, &object_meta(&xml)));
        }
    }
    out
}

/// Aggregate of a selected field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agg {
    None,
    Sum,
    Count,
    CountDistinct,
    Max,
    Min,
    Avg,
}

impl Agg {
    pub const ALL: [Agg; 7] = [Agg::None, Agg::Sum, Agg::Count, Agg::CountDistinct, Agg::Max, Agg::Min, Agg::Avg];
    pub fn word(self) -> &'static str {
        match self {
            Agg::None => "",
            Agg::Sum => "СУММА",
            Agg::Count | Agg::CountDistinct => "КОЛИЧЕСТВО",
            Agg::Max => "МАКСИМУМ",
            Agg::Min => "МИНИМУМ",
            Agg::Avg => "СРЕДНЕЕ",
        }
    }
}

/// One selected field: `alias.field`, how it is aggregated, its name in the result.
#[derive(Clone, Debug, PartialEq)]
pub struct Sel {
    /// `Продажи.Количество` (a source alias and a field path), or any expression.
    pub expr: String,
    pub agg: Agg,
    /// `КАК …`; empty: none.
    pub alias: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinKind {
    Left,
    Inner,
    Right,
    Full,
}

impl JoinKind {
    pub fn words(self) -> &'static str {
        match self {
            JoinKind::Left => "ЛЕВОЕ СОЕДИНЕНИЕ",
            JoinKind::Inner => "ВНУТРЕННЕЕ СОЕДИНЕНИЕ",
            JoinKind::Right => "ПРАВОЕ СОЕДИНЕНИЕ",
            JoinKind::Full => "ПОЛНОЕ СОЕДИНЕНИЕ",
        }
    }
}

/// A source: a table with its alias and the parameters of a virtual table.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub table: String,
    pub alias: String,
    /// `(&Период, Номенклатура = &Товар)`; empty: none.
    pub params: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Join {
    pub kind: JoinKind,
    pub source: Source,
    pub on: String,
}

/// The query the builder edits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    pub distinct: bool,
    /// `ПЕРВЫЕ n`; 0: none.
    pub first: usize,
    pub fields: Vec<Sel>,
    pub from: Option<Source>,
    pub joins: Vec<Join>,
    /// Conditions joined by `И`.
    pub conditions: Vec<String>,
    /// `УПОРЯДОЧИТЬ ПО`: (expression, descending).
    pub order: Vec<(String, bool)>,
    /// `ИТОГИ` are not edited here: a query with them is left to the code.
    pub totals: bool,
}

/// The alias a table gets in the query: its last part (`Справочник.Номенклатура` → `Номенклатура`,
/// `РегистрНакопления.Продажи.Обороты` → `ПродажиОбороты`), made unique.
pub fn alias_for(table: &str, taken: &[String]) -> String {
    let parts: Vec<&str> = table.split('.').collect();
    let base = match parts.len() {
        0 | 1 => table.to_string(),
        2 => parts[1].to_string(),
        _ => format!("{}{}", parts[1], parts[2..].concat()),
    };
    if !taken.contains(&base) {
        return base;
    }
    (1..).map(|k| format!("{base}{k}")).find(|n| !taken.contains(n)).unwrap()
}

impl Query {
    /// The fields that are not aggregated, while some are: they go to `СГРУППИРОВАТЬ ПО`.
    pub fn group_by(&self) -> Vec<String> {
        if !self.fields.iter().any(|s| s.agg != Agg::None) {
            return vec![];
        }
        self.fields.iter().filter(|s| s.agg == Agg::None).map(|s| s.expr.clone()).collect()
    }

    pub fn aliases(&self) -> Vec<String> {
        self.from.iter().map(|s| s.alias.clone()).chain(self.joins.iter().map(|j| j.source.alias.clone())).collect()
    }

    /// Adds a table: the first one is `ИЗ`, the next ones a left join with the condition still to write.
    pub fn add_table(&mut self, table: &str) -> String {
        let alias = alias_for(table, &self.aliases());
        let source = Source { table: table.into(), alias: alias.clone(), params: String::new() };
        if self.from.is_none() {
            self.from = Some(source);
        } else {
            self.joins.push(Join { kind: JoinKind::Left, source, on: "ИСТИНА".into() });
        }
        alias
    }

    /// The text of the query, laid out as the platform's builder does: keywords at the line start, the rest
    /// one tab in.
    pub fn text(&self) -> String {
        let mut s = String::from("ВЫБРАТЬ");
        if self.distinct {
            s.push_str(" РАЗЛИЧНЫЕ");
        }
        if self.first > 0 {
            s.push_str(&format!(" ПЕРВЫЕ {}", self.first));
        }
        let sel: Vec<String> = self
            .fields
            .iter()
            .map(|f| {
                let e = match f.agg {
                    Agg::None => f.expr.clone(),
                    Agg::CountDistinct => format!("КОЛИЧЕСТВО(РАЗЛИЧНЫЕ {})", f.expr),
                    a => format!("{}({})", a.word(), f.expr),
                };
                if f.alias.is_empty() {
                    e
                } else {
                    format!("{e} КАК {}", f.alias)
                }
            })
            .collect();
        s.push_str("\n\t");
        s.push_str(&if sel.is_empty() { "*".to_string() } else { sel.join(",\n\t") });
        let src = |x: &Source| format!("{}{} КАК {}", x.table, if x.params.is_empty() { String::new() } else { format!("({})", x.params) }, x.alias);
        if let Some(from) = &self.from {
            s.push_str("\nИЗ\n\t");
            s.push_str(&src(from));
            for j in &self.joins {
                s.push_str(&format!("\n\t\t{} {}\n\t\tПО {}", j.kind.words(), src(&j.source), j.on));
            }
        }
        let conds: Vec<&String> = self.conditions.iter().filter(|c| !c.trim().is_empty()).collect();
        if !conds.is_empty() {
            s.push_str("\nГДЕ\n\t");
            s.push_str(&conds.iter().map(|c| if conds.len() > 1 && c.contains(" ИЛИ ") { format!("({c})") } else { c.to_string() }).collect::<Vec<_>>().join("\n\t И "));
        }
        let g = self.group_by();
        if !g.is_empty() {
            s.push_str("\nСГРУППИРОВАТЬ ПО\n\t");
            s.push_str(&g.join(",\n\t"));
        }
        if !self.order.is_empty() {
            s.push_str("\nУПОРЯДОЧИТЬ ПО\n\t");
            s.push_str(&self.order.iter().map(|(e, d)| if *d { format!("{e} УБЫВ") } else { e.clone() }).collect::<Vec<_>>().join(",\n\t"));
        }
        s
    }

    /// The parameters (`&Имя`) the text needs, in order of their first use.
    pub fn parameters(&self) -> Vec<String> {
        params_of(&self.text())
    }
}

/// The parameters of a query text (`&Имя`).
pub fn params_of(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let cs: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut in_str = false;
    while i < cs.len() {
        if cs[i] == '"' {
            in_str = !in_str;
        } else if !in_str && cs[i] == '&' {
            let n: String = cs[i + 1..].iter().take_while(|c| c.is_alphanumeric() || **c == '_').collect();
            if !n.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(&n) || o.to_lowercase() == n.to_lowercase()) {
                out.push(n.clone());
            }
            i += n.chars().count();
        }
        i += 1;
    }
    out
}

/// Splits on `sep` (a keyword or `,`) outside parentheses and strings; case-insensitive for words.
fn split_top(s: &str, sep: &str) -> Vec<String> {
    let low: Vec<char> = s.to_lowercase().chars().collect();
    let cs: Vec<char> = s.chars().collect();
    let sepc: Vec<char> = sep.to_lowercase().chars().collect();
    let word = sepc.iter().all(|c| c.is_alphabetic() || *c == ' ');
    let mut out = Vec::new();
    let (mut depth, mut in_str, mut last, mut i) = (0i32, false, 0usize, 0usize);
    while i < cs.len() {
        match cs[i] {
            '"' => in_str = !in_str,
            '(' if !in_str => depth += 1,
            ')' if !in_str => depth -= 1,
            _ => {}
        }
        if !in_str && depth == 0 && low[i..].starts_with(&sepc) {
            let before_ok = !word || i == 0 || !low[i - 1].is_alphanumeric();
            let after = i + sepc.len();
            let after_ok = !word || after >= low.len() || !low[after].is_alphanumeric();
            if before_ok && after_ok {
                out.push(cs[last..i].iter().collect::<String>().trim().to_string());
                last = after;
                i = after;
                continue;
            }
        }
        i += 1;
    }
    out.push(cs[last..].iter().collect::<String>().trim().to_string());
    out
}

fn strip_kw<'a>(s: &'a str, kw: &str) -> Option<&'a str> {
    let n = kw.chars().count();
    let head: String = s.chars().take(n).collect();
    (head.to_lowercase() == kw.to_lowercase() && s.chars().nth(n).is_none_or(|c| !c.is_alphanumeric())).then(|| s[head.len()..].trim_start())
}

fn parse_source(s: &str) -> Option<Source> {
    let parts = split_top(s, "КАК");
    let (head, alias) = match parts.len() {
        1 => (parts[0].clone(), None),
        2 => (parts[0].clone(), Some(parts[1].clone())),
        _ => return None,
    };
    let (table, params) = match head.find('(') {
        Some(p) if head.ends_with(')') => (head[..p].trim().to_string(), head[p + 1..head.len() - 1].trim().to_string()),
        Some(_) => return None,
        None => (head.trim().to_string(), String::new()),
    };
    if table.is_empty() || table.contains(char::is_whitespace) {
        return None;
    }
    let alias = alias.unwrap_or_else(|| alias_for(&table, &[]));
    Some(Source { table, alias, params })
}

/// The model of a query text, if the builder can show it: one query (no `;` batch, no `ПОМЕСТИТЬ`, no
/// `ОБЪЕДИНИТЬ`, no nested query, no `ИТОГИ`) whose clauses are the ones the builder edits.
pub fn parse(text: &str) -> Option<Query> {
    let t = text.trim().trim_end_matches(';').trim();
    let lower = t.to_lowercase();
    if t.contains(';') || ["поместить", "объединить", "итоги", "для изменения", "индексировать"].iter().any(|k| split_top(&lower, k).len() > 1) {
        return None;
    }
    // the clauses, by their keywords at the top level
    const KWS: [&str; 5] = ["ИЗ", "ГДЕ", "СГРУППИРОВАТЬ ПО", "ИМЕЮЩИЕ", "УПОРЯДОЧИТЬ ПО"];
    let mut rest = strip_kw(t, "ВЫБРАТЬ")?.to_string();
    let mut clauses: Vec<(&str, String)> = Vec::new();
    let mut current = "ВЫБРАТЬ";
    loop {
        let mut cut: Option<(usize, &str, usize)> = None;
        for kw in KWS {
            let parts = split_top(&rest, kw);
            if parts.len() > 1 {
                let at = parts[0].len();
                let pos = rest.char_indices().map(|(b, _)| b).find(|&b| b >= at && rest[b..].to_lowercase().starts_with(&kw.to_lowercase())).unwrap_or(at);
                if cut.is_none_or(|c| pos < c.0) {
                    cut = Some((pos, kw, kw.len()));
                }
            }
        }
        match cut {
            Some((pos, kw, len)) => {
                clauses.push((current, rest[..pos].trim().to_string()));
                current = kw;
                rest = rest[pos + len..].trim().to_string();
            }
            None => {
                clauses.push((current, rest.trim().to_string()));
                break;
            }
        }
    }
    let mut q = Query::default();
    for (kw, body) in clauses {
        match kw {
            "ВЫБРАТЬ" => {
                let mut b = body.as_str();
                if let Some(x) = strip_kw(b, "РАЗЛИЧНЫЕ") {
                    q.distinct = true;
                    b = x;
                }
                if let Some(x) = strip_kw(b, "ПЕРВЫЕ") {
                    let n: String = x.chars().take_while(|c| c.is_ascii_digit()).collect();
                    q.first = n.parse().ok()?;
                    b = x[n.len()..].trim_start();
                }
                if b.trim() == "*" {
                    continue;
                }
                for item in split_top(b, ",") {
                    let parts = split_top(&item, "КАК");
                    let (e, alias) = match parts.len() {
                        1 => (parts[0].clone(), String::new()),
                        2 => (parts[0].clone(), parts[1].clone()),
                        _ => return None,
                    };
                    let mut sel = Sel { expr: e.clone(), agg: Agg::None, alias };
                    for a in [Agg::Sum, Agg::Count, Agg::Max, Agg::Min, Agg::Avg] {
                        if let Some(inner) = strip_kw(&e, a.word()).and_then(|x| x.strip_prefix('(')).and_then(|x| x.strip_suffix(')')) {
                            sel.agg = a;
                            sel.expr = inner.trim().to_string();
                            if a == Agg::Count {
                                if let Some(d) = strip_kw(inner.trim(), "РАЗЛИЧНЫЕ") {
                                    sel.agg = Agg::CountDistinct;
                                    sel.expr = d.trim().to_string();
                                }
                            }
                        }
                    }
                    if sel.expr.to_lowercase().starts_with("выбрать") {
                        return None;
                    }
                    q.fields.push(sel);
                }
            }
            "ИЗ" => {
                // the first source, then joins: `ЛЕВОЕ СОЕДИНЕНИЕ T КАК A ПО cond`
                let mut items: Vec<(Option<JoinKind>, String)> = vec![];
                let mut rest = body.clone();
                loop {
                    let found = [JoinKind::Left, JoinKind::Inner, JoinKind::Right, JoinKind::Full]
                        .into_iter()
                        .filter_map(|k| {
                            let parts = split_top(&rest, k.words());
                            (parts.len() > 1).then(|| (parts[0].len(), k))
                        })
                        .min_by_key(|x| x.0);
                    match found {
                        Some((_, k)) => {
                            let parts = split_top(&rest, k.words());
                            items.push((None, parts[0].clone()));
                            rest = parts[1..].join(&format!(" {} ", k.words()));
                            items.push((Some(k), String::new()));
                        }
                        None => {
                            items.push((None, rest.clone()));
                            break;
                        }
                    }
                }
                // items: text, (kind), text, (kind), text…: a text after a kind is `source ПО cond`
                let mut kind: Option<JoinKind> = None;
                for (k, txt) in items {
                    if let Some(k) = k {
                        kind = Some(k);
                        continue;
                    }
                    match kind.take() {
                        None => {
                            if q.from.is_some() || split_top(&txt, ",").len() > 1 {
                                return None;
                            }
                            q.from = Some(parse_source(&txt)?);
                        }
                        Some(k) => {
                            let parts = split_top(&txt, "ПО");
                            if parts.len() != 2 {
                                return None;
                            }
                            q.joins.push(Join { kind: k, source: parse_source(&parts[0])?, on: parts[1].clone() });
                        }
                    }
                }
            }
            "ГДЕ" => q.conditions = split_top(&body, "И").into_iter().map(|c| c.strip_prefix('(').and_then(|x| x.strip_suffix(')')).filter(|x| x.contains(" ИЛИ ")).map(str::to_string).unwrap_or(c)).collect(),
            "СГРУППИРОВАТЬ ПО" => {
                // the builder groups by the fields not aggregated: any other grouping stays in the code
                let g: Vec<String> = split_top(&body, ",");
                let want: Vec<String> = q.fields.iter().filter(|s| s.agg == Agg::None).map(|s| s.expr.clone()).collect();
                if g != want {
                    return None;
                }
            }
            "ИМЕЮЩИЕ" => return None,
            "УПОРЯДОЧИТЬ ПО" => {
                for o in split_top(&body, ",") {
                    let parts: Vec<&str> = o.rsplitn(2, char::is_whitespace).collect();
                    match parts.first().map(|w| w.to_lowercase()) {
                        Some(w) if w == "убыв" && parts.len() == 2 => q.order.push((parts[1].trim().to_string(), true)),
                        Some(w) if w == "возр" && parts.len() == 2 => q.order.push((parts[1].trim().to_string(), false)),
                        _ => q.order.push((o.clone(), false)),
                    }
                }
            }
            _ => {}
        }
    }
    q.from.as_ref()?;
    Some(q)
}

/// The query text in a module around the cursor: the string literal of `Запрос.Текст = "…"` or
/// `Новый Запрос("…")` that holds `offset` (a byte of the module). Its byte range, and the text without
/// the `|` of continued lines and with `""` as `"`.
pub fn literal_at(module: &str, offset: usize) -> Option<(std::ops::Range<usize>, String)> {
    let b = module.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'"' => {
                let start = i;
                i += 1;
                loop {
                    if i >= b.len() {
                        return None;
                    }
                    if b[i] == b'"' {
                        if b.get(i + 1) == Some(&b'"') {
                            i += 2;
                            continue;
                        }
                        break;
                    }
                    i += 1;
                }
                let end = i + 1;
                if (start..end).contains(&offset) {
                    let inner = &module[start + 1..end - 1];
                    let text: Vec<String> = inner.split('\n').enumerate().map(|(k, l)| if k == 0 { l.to_string() } else { l.trim_start().strip_prefix('|').unwrap_or(l.trim_start()).to_string() }).collect();
                    return Some((start..end, text.join("\n").replace("\"\"", "\"")));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// What «Расставить УНИЧТОЖИТЬ» did: the new text, how many destroys it put or moved, and whether the
/// numbers of the batches changed (`ВыполнитьПакет()` results then shift).
#[derive(Debug, PartialEq)]
pub struct Destroys {
    pub text: String,
    pub placed: Vec<String>,
    pub renumbered: bool,
}

/// The batches of a query package: (start, end) of each text without its `;`, and the byte of that `;`
/// (None for the last). Strings (`"..."`) and comments (`// ...`) are skipped.
fn batches(text: &str) -> Vec<(usize, usize, Option<usize>)> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let (mut from, mut i) = (0, 0);
    while i < b.len() {
        match b[i] {
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            b';' => {
                out.push((from, i, Some(i)));
                from = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if !text[from..].trim().is_empty() {
        out.push((from, text.len(), None));
    }
    out
}

/// The words of a batch outside strings and comments, lowercase.
fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = text.chars().peekable();
    let flush = |cur: &mut String, out: &mut Vec<String>| {
        if !cur.is_empty() {
            out.push(cur.to_lowercase());
            cur.clear();
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                flush(&mut cur, &mut out);
                for d in chars.by_ref() {
                    if d == '"' {
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'/') => {
                flush(&mut cur, &mut out);
                for d in chars.by_ref() {
                    if d == '\n' {
                        break;
                    }
                }
            }
            c if c.is_alphanumeric() || c == '_' => cur.push(c),
            _ => flush(&mut cur, &mut out),
        }
    }
    flush(&mut cur, &mut out);
    out
}

/// «Расставить УНИЧТОЖИТЬ» (an idea of the 1C community, written anew): in a query package a temporary
/// table lives to the end of the package unless destroyed; put `УНИЧТОЖИТЬ Т` right after the last batch that
/// uses `Т`, and move an existing one there. Only the text: comments and strings do not count, `ВТ_Товары` is
/// not `ВТ_Товары2`. A table no later batch uses (it may be for a МенеджерВременныхТаблиц) and a table the last
/// batch uses (the result) are left as they are. None when there is nothing to change.
pub fn place_destroys(text: &str) -> Option<Destroys> {
    let parts = batches(text);
    if parts.len() < 2 {
        return None;
    }
    let ws: Vec<Vec<String>> = parts.iter().map(|(a, z, _)| words(&text[*a..*z])).collect();
    let english = ws.iter().flatten().any(|w| w == "select") && !ws.iter().flatten().any(|w| w == "выбрать");
    // a batch that is only `УНИЧТОЖИТЬ Т`
    let destroy_of = |w: &Vec<String>| (w.len() == 2 && (w[0] == "уничтожить" || w[0] == "drop")).then(|| w[1].clone());
    // created tables: the batch, the name as written
    let mut created: Vec<(usize, String)> = Vec::new();
    for (i, w) in ws.iter().enumerate() {
        for (k, x) in w.iter().enumerate() {
            if (x == "поместить" || x == "into") && k + 1 < w.len() {
                let lower = &w[k + 1];
                let (a, z, _) = parts[i];
                let shown = text[a..z].split(|c: char| !(c.is_alphanumeric() || c == '_')).find(|t| t.to_lowercase() == *lower).unwrap_or(lower).to_string();
                created.push((i, shown));
            }
        }
    }
    // the result: the last batch that is not a destroy
    let last = (0..parts.len()).rev().find(|j| destroy_of(&ws[*j]).is_none()).unwrap_or(parts.len() - 1);
    let mut remove: Vec<usize> = Vec::new();
    let mut insert: Vec<(usize, String)> = Vec::new();
    for (i, name) in &created {
        let l = name.to_lowercase();
        let uses: Vec<usize> = ws.iter().enumerate().skip(i + 1).filter(|(_, w)| destroy_of(w).is_none() && w.contains(&l)).map(|(j, _)| j).collect();
        let Some(&last_use) = uses.last() else { continue };
        if last_use == last {
            continue;
        }
        let existing = ws.iter().enumerate().skip(i + 1).find(|(_, w)| destroy_of(w).as_deref() == Some(l.as_str())).map(|(j, _)| j);
        // already right after the last use (only other destroys between)
        if let Some(e) = existing {
            if e > last_use && (last_use + 1..e).all(|j| destroy_of(&ws[j]).is_some()) {
                continue;
            }
            remove.push(e);
        }
        insert.push((last_use, name.clone()));
    }
    if insert.is_empty() {
        return None;
    }
    let kw = if english { "DROP" } else { "УНИЧТОЖИТЬ" };
    let mut out = String::new();
    let mut at = 0;
    for (j, (a, z, semi)) in parts.iter().enumerate() {
        if remove.contains(&j) {
            // the batch with its `;` goes away
            out.push_str(&text[at..*a]);
            at = semi.map_or(*z, |s| s + 1);
            continue;
        }
        let end = semi.map_or(*z, |s| s + 1);
        out.push_str(&text[at..end]);
        at = end;
        for (_, n) in insert.iter().filter(|(lu, _)| *lu == j) {
            out.push_str(&format!("\n\n{kw} {n};"));
        }
    }
    out.push_str(&text[at..]);
    // the last batch was a destroy moved up: no `;` left hanging at the end
    if !text.trim_end().ends_with(';') && out.trim_end().ends_with(';') {
        let t = out.trim_end().len();
        out.truncate(t - 1);
    }
    let renumbered = insert.len() != remove.len() || !remove.is_empty();
    Some(Destroys { text: out, placed: insert.into_iter().map(|(_, n)| n).collect(), renumbered })
}

/// A query text as a literal of the module: `"` doubled, continued lines with `|` under the opening quote.
pub fn to_literal(text: &str, indent: &str) -> String {
    let lines: Vec<String> = text.replace('"', "\"\"").split('\n').map(str::to_string).collect();
    let mut s = String::from("\"");
    for (k, l) in lines.iter().enumerate() {
        if k > 0 {
            s.push('\n');
            s.push_str(indent);
            s.push('|');
        }
        s.push_str(l);
    }
    s.push('"');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const REG: &str = "<MetaDataObject>\n\t<AccumulationRegister uuid=\"r\">\n\t\t<Properties>\n\t\t\t<Name>Продажи</Name>\n\t\t\t<RegisterType>Turnovers</RegisterType>\n\t\t</Properties>\n\t\t<ChildObjects>\n\t\t\t<Resource uuid=\"a\">\n\t\t\t\t<Properties>\n\t\t\t\t\t<Name>Количество</Name>\n\t\t\t\t\t<Type>\n\t\t\t\t\t\t<v8:Type>xs:decimal</v8:Type>\n\t\t\t\t\t</Type>\n\t\t\t\t</Properties>\n\t\t\t</Resource>\n\t\t\t<Dimension uuid=\"b\">\n\t\t\t\t<Properties>\n\t\t\t\t\t<Name>Номенклатура</Name>\n\t\t\t\t\t<Type>\n\t\t\t\t\t\t<v8:Type>cfg:CatalogRef.Номенклатура</v8:Type>\n\t\t\t\t\t</Type>\n\t\t\t\t</Properties>\n\t\t\t</Dimension>\n\t\t</ChildObjects>\n\t</AccumulationRegister>\n</MetaDataObject>";

    #[test]
    fn destroys_after_the_last_use() {
        let q = "ВЫБРАТЬ 1 КАК А ПОМЕСТИТЬ ВТ_Товары;\nВЫБРАТЬ 2 КАК А ПОМЕСТИТЬ ВТ_Товары2;\n// ВТ_Товары в комментарии\nВЫБРАТЬ Т.А ИЗ ВТ_Товары КАК Т ГДЕ \"ВТ_Товары\" <> \"\" ПОМЕСТИТЬ ВТ_Итог;\nВЫБРАТЬ Т.А ИЗ ВТ_Товары2 КАК Т;\nВЫБРАТЬ И.А ИЗ ВТ_Итог КАК И;\nУНИЧТОЖИТЬ ВТ_Товары";
        let d = place_destroys(q).expect("changed");
        assert_eq!(d.placed, ["ВТ_Товары", "ВТ_Товары2"]);
        let want = "ВЫБРАТЬ 1 КАК А ПОМЕСТИТЬ ВТ_Товары;\nВЫБРАТЬ 2 КАК А ПОМЕСТИТЬ ВТ_Товары2;\n// ВТ_Товары в комментарии\nВЫБРАТЬ Т.А ИЗ ВТ_Товары КАК Т ГДЕ \"ВТ_Товары\" <> \"\" ПОМЕСТИТЬ ВТ_Итог;\n\nУНИЧТОЖИТЬ ВТ_Товары;\nВЫБРАТЬ Т.А ИЗ ВТ_Товары2 КАК Т;\n\nУНИЧТОЖИТЬ ВТ_Товары2;\nВЫБРАТЬ И.А ИЗ ВТ_Итог КАК И";
        assert_eq!(d.text, want);
        assert!(d.renumbered);
        // done twice: nothing more to change
        assert_eq!(place_destroys(&d.text), None);
        // a table the result uses, or that no batch uses, stays
        assert_eq!(place_destroys("ВЫБРАТЬ 1 КАК А ПОМЕСТИТЬ ВТ;\nВЫБРАТЬ А ИЗ ВТ"), None);
        assert_eq!(place_destroys("ВЫБРАТЬ 1 КАК А ПОМЕСТИТЬ ВТ;\nВЫБРАТЬ 2"), None);
        // English
        let en = place_destroys("SELECT 1 AS A INTO T;\nSELECT A FROM T INTO R;\nSELECT A FROM R").unwrap();
        assert!(en.text.contains("DROP T;"), "{}", en.text);
    }

    #[test]
    fn tables_of_a_register_and_a_document() {
        let m = object_meta(REG);
        assert_eq!(m.dimensions, [f("Номенклатура", "Справочник Номенклатура")]);
        assert_eq!(m.resources, [f("Количество", "Число")]);
        let t = tables_of("AccumulationRegisters", "Продажи", &m);
        assert_eq!(t.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["РегистрНакопления.Продажи", "РегистрНакопления.Продажи.Обороты"]);
        assert_eq!(t[1].fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Номенклатура", "КоличествоОборот"]);
        let doc = ObjectMeta { attributes: vec![f("Контрагент", "")], sections: vec![("Товары".into(), vec![f("Количество", "Число")])], ..Default::default() };
        let t = tables_of("Documents", "Заказ", &doc);
        assert_eq!(t[1].name, "Документ.Заказ.Товары");
        assert!(t[0].fields.iter().any(|f| f.name == "Контрагент") && t[0].fields[1].name == "Номер");
    }

    #[test]
    fn builds_the_text() {
        let mut q = Query::default();
        let a = q.add_table("РегистрНакопления.Продажи.Обороты");
        assert_eq!(a, "ПродажиОбороты");
        q.from.as_mut().unwrap().params = "&Начало, &Конец".into();
        let n = q.add_table("Справочник.Номенклатура");
        q.joins[0].on = format!("{a}.Номенклатура = {n}.Ссылка");
        q.fields.push(Sel { expr: format!("{n}.Наименование"), agg: Agg::None, alias: "Товар".into() });
        q.fields.push(Sel { expr: format!("{a}.КоличествоОборот"), agg: Agg::Sum, alias: "Количество".into() });
        q.conditions.push(format!("{n}.ЭтоГруппа = ЛОЖЬ"));
        q.order.push(("Количество".into(), true));
        q.first = 10;
        let t = q.text();
        assert_eq!(
            t,
            "ВЫБРАТЬ ПЕРВЫЕ 10\n\tНоменклатура.Наименование КАК Товар,\n\tСУММА(ПродажиОбороты.КоличествоОборот) КАК Количество\nИЗ\n\tРегистрНакопления.Продажи.Обороты(&Начало, &Конец) КАК ПродажиОбороты\n\t\tЛЕВОЕ СОЕДИНЕНИЕ Справочник.Номенклатура КАК Номенклатура\n\t\tПО ПродажиОбороты.Номенклатура = Номенклатура.Ссылка\nГДЕ\n\tНоменклатура.ЭтоГруппа = ЛОЖЬ\nСГРУППИРОВАТЬ ПО\n\tНоменклатура.Наименование\nУПОРЯДОЧИТЬ ПО\n\tКоличество УБЫВ"
        );
        assert_eq!(q.parameters(), ["Начало", "Конец"]);
        // and back
        assert_eq!(parse(&t).unwrap(), q);
    }

    #[test]
    fn reads_hand_written_queries_or_leaves_them() {
        let q = parse("выбрать различные т.Ссылка, количество(различные т.Код) как Н из Справочник.Товары как т где т.Код > 1 и (т.А = 1 ИЛИ т.Б = 2) упорядочить по т.Код возр").unwrap();
        assert!(q.distinct);
        assert_eq!(q.fields[1].agg, Agg::CountDistinct);
        assert_eq!(q.fields[1].expr, "т.Код");
        assert_eq!(q.from.as_ref().unwrap().alias, "т");
        assert_eq!(q.conditions, ["т.Код > 1", "т.А = 1 ИЛИ т.Б = 2"]);
        assert_eq!(q.order, [("т.Код".to_string(), false)]);
        let q = parse("ВЫБРАТЬ Ссылка ИЗ Справочник.Товары").unwrap();
        assert_eq!(q.from.unwrap().alias, "Товары");
        // what the builder does not show stays in the code
        assert!(parse("ВЫБРАТЬ 1 ПОМЕСТИТЬ ВТ; ВЫБРАТЬ * ИЗ ВТ").is_none());
        assert!(parse("ВЫБРАТЬ А ИЗ Т ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ А ИЗ Т2").is_none());
        assert!(parse("ВЫБРАТЬ А, СУММА(Б) ИЗ Т СГРУППИРОВАТЬ ПО А ИМЕЮЩИЕ СУММА(Б) > 0").is_none());
        assert!(parse("ВЫБРАТЬ А ИЗ (ВЫБРАТЬ А ИЗ Т) КАК В").is_none());
        assert!(parse("ВЫБРАТЬ А ИЗ Т1, Т2").is_none());
        // a string with keywords inside is not cut
        let q = parse("ВЫБРАТЬ \"ИЗ ГДЕ\" КАК С ИЗ Т КАК Т ГДЕ Т.Имя = \"А И Б\"").unwrap();
        assert_eq!(q.fields[0].expr, "\"ИЗ ГДЕ\"");
        assert_eq!(q.conditions, ["Т.Имя = \"А И Б\""]);
    }

    #[test]
    fn query_in_a_module() {
        let m = "Запрос = Новый Запрос;\nЗапрос.Текст =\n\t\"ВЫБРАТЬ\n\t|\tТ.Имя КАК \"\"Имя\"\"\n\t|ИЗ\n\t|\tСправочник.Т КАК Т\";\n// \"не это\"\n";
        let at = m.find("ИЗ").unwrap();
        let (r, text) = literal_at(m, at).unwrap();
        assert_eq!(text, "ВЫБРАТЬ\n\tТ.Имя КАК \"Имя\"\nИЗ\n\tСправочник.Т КАК Т");
        assert_eq!(to_literal(&text, "\t"), m[r.clone()]);
        assert!(literal_at(m, m.find("не это").unwrap()).is_none());
        assert_eq!(params_of("ГДЕ А = &П И Б = \"&нет\" И В = &п"), ["П"]);
    }

    /// The tables of the demo configuration of the converter tests.
    #[test]
    fn project_tables_of_a_dump() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/cfg83");
        let t = project_tables(&root);
        assert!(t.len() > 3, "{}", t.len());
        let names: Vec<&str> = t.iter().map(|t| t.name.as_str()).collect();
        assert!(names.contains(&"РегистрНакопления.ТоварыНаСкладах.Остатки") && names.contains(&"РегистрСведений.ЦеныНоменклатуры.СрезПоследних"));
        assert!(t.iter().all(|t| t.name.contains('.')));
    }
}
