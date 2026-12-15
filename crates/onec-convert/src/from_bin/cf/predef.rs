//! Predefined items: the index of their names (indexPredefined) and Ext/Predefined.xml (predefXml),
//! a port of v8-cf-export.js.
use super::conv::{conv_type, esc, text};
use super::ctx::Ctx;
use super::rec::{is_uuid, list, st, tok};
use super::unpack::{document_of, ext_version};
use crate::to_bin::brace::B;
use crate::to_bin::cf::data::r;
use serde_json::Value;
use std::collections::HashMap;

const NIL: &str = "00000000-0000-0000-0000-000000000000";

pub struct Row {
    pub by: HashMap<String, B>,
    pub kids: Vec<Row>,
}
pub struct Table {
    pub columns: Vec<B>,
    pub cols: Vec<String>,
    /// column → the flag id it holds
    pub named: HashMap<String, String>,
    pub rows: Vec<Row>,
}

fn num(v: Option<&B>) -> Option<usize> {
    tok(v).and_then(|t| t.parse().ok())
}
fn is_pattern_col(x: &B) -> bool {
    list(Some(x)).and_then(|x| list(x.get(2))).is_some_and(|p| st(p.first()) == Some("Pattern"))
}
fn find_table(v: &B) -> Option<(Vec<B>, Vec<B>)> {
    let l = list(Some(v))?;
    for i in 0..l.len().saturating_sub(1) {
        let (Some(c), Some(d)) = (list(l.get(i)), list(l.get(i + 1))) else { continue };
        if c.len() > 1 && tok(c.first()).is_some_and(|t| t.chars().all(|ch| ch.is_ascii_digit()) && t.parse::<usize>().ok() == Some(c.len() - 1))
            && tok(d.first()) == Some("2")
            && c[1..].iter().all(is_pattern_col)
        {
            return Some((c.clone(), d.clone()));
        }
    }
    l.iter().find_map(find_table)
}
/// predefTable: the value table of the items: its columns and rows (with their children)
pub fn predef_table(t: &B) -> Option<Table> {
    let (cols, data) = find_table(t)?;
    let k = num(data.get(1)).unwrap_or(0);
    let mut at: Vec<(String, usize)> = Vec::new();
    for q in 0..k {
        let col = data.get(3 + 2 * q).and_then(|c| tok(Some(c))).unwrap_or("").to_string();
        let idx = num(data.get(2 + 2 * q)).unwrap_or(0);
        at.retain(|(c, _)| *c != col);
        at.push((col, idx));
    }
    fn rows(l: Option<&B>, at: &[(String, usize)]) -> Vec<Row> {
        let mut out = Vec::new();
        let Some(l) = list(l) else { return out };
        let n = num(l.get(1)).unwrap_or(0);
        for i in 2..2 + n {
            let Some(r) = list(l.get(i)) else { continue };
            let k = num(r.get(2)).unwrap_or(0);
            let vals: Vec<B> = r.iter().skip(3).take(k).cloned().collect();
            let by = at.iter().filter_map(|(c, i)| vals.get(*i).map(|v| (c.clone(), v.clone()))).collect();
            let kids = if tok(r.get(3 + k)) == Some("1") { rows(r.get(4 + k), at) } else { Vec::new() };
            out.push(Row { by, kids });
        }
        out
    }
    let columns: Vec<B> = cols[1..].to_vec();
    let col_ids: Vec<String> = columns.iter().map(|x| list(Some(x)).and_then(|x| tok(x.first())).unwrap_or("").to_string()).collect();
    let mut named = HashMap::new();
    for (x, id) in columns.iter().zip(&col_ids) {
        if let Some(s) = list(Some(x)).and_then(|x| st(x.get(1))).filter(|s| is_uuid(s)) {
            named.insert(id.clone(), s.to_string());
        }
    }
    let rows = rows(data.get(2 + 2 * k), &at);
    Some(Table { columns, cols: col_ids, named, rows })
}

const ACCOUNT_COLS: &[(&str, &str)] = &[("0", "@ref"), ("1", "Name"), ("2", "Code"), ("3", "Description"), ("4", "AccountType"), ("5", "OffBalance"), ("6", "ExtDimensionTypes"), ("10000", "Order")];

fn predef_cols(kind: &str, pd: &Value, tb: &Table) -> HashMap<String, String> {
    if kind == "ChartOfAccounts" {
        return tb
            .cols
            .iter()
            .filter_map(|c| {
                let v = if tb.named.contains_key(c) { Some("@flag") } else { ACCOUNT_COLS.iter().find(|(k, _)| k == c).map(|(_, v)| *v) };
                v.map(|v| (c.clone(), v.to_string()))
            })
            .collect();
    }
    pd["cols"].as_object().map(|m| m.iter().filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string()))).collect()).unwrap_or_default()
}
fn ref_id(v: Option<&B>) -> Option<String> {
    list(v).and_then(|v| list(v.get(2))).and_then(|v| v.get(1)).and_then(|x| tok(Some(x))).map(String::from)
}

/// indexPredefined: the predefined items of an object by id → "Kind.Object.Name"
pub fn index_predefined(ctx: &mut Ctx, kind: &str, full: &str, t: &B) {
    let pd = r(&["predef", kind]);
    if !pd.is_object() {
        return;
    }
    let Some(tb) = predef_table(t) else { return };
    let cols = predef_cols(kind, pd, &tb);
    let ref_col = cols.iter().find(|(_, v)| *v == "@ref").map(|(k, _)| k.clone());
    let name_col = cols.iter().find(|(_, v)| *v == "Name").map(|(k, _)| k.clone());
    fn walk(ctx: &mut Ctx, rows: &[Row], full: &str, rc: &Option<String>, nc: &Option<String>) {
        for r in rows {
            let id = rc.as_ref().and_then(|c| ref_id(r.by.get(c)));
            let name = nc.as_ref().and_then(|c| list(r.by.get(c))).and_then(|n| st(n.get(1))).filter(|s| !s.is_empty());
            if let (Some(id), Some(n)) = (id.filter(|i| i != NIL), name) {
                let v = format!("{full}.{n}");
                ctx.predefined.insert(id.clone(), v.clone());
                ctx.predefined_by.entry(id).or_default().insert(full.to_string(), v);
            }
            walk(ctx, &r.kids, full, rc, nc);
        }
    }
    walk(ctx, &tb.rows, full, &ref_col, &name_col);
}

#[derive(Default)]
pub struct PredefOptions {
    pub code_length: Option<usize>,
    pub fixed_code: bool,
    pub flag_order: Option<Vec<String>>,
    pub accounting_flags: Vec<String>,
}

fn predefined_rows<'a>(kind: &str, tb: &'a Table) -> &'a [Row] {
    if kind != "ChartOfCalculationTypes" && tb.rows.len() == 1 {
        &tb.rows[0].kids
    } else {
        &tb.rows
    }
}

/// predefXml: Ext/Predefined.xml of an object; None when it has no items
pub fn predef_xml(ctx: &Ctx, kind: &str, t: &B, notes: &mut Vec<String>, place: &str, belong: Option<&str>, options: &PredefOptions) -> Option<String> {
    let pd = r(&["predef", kind]);
    let tb = predef_table(t);
    let (true, Some(tb)) = (pd.is_object(), tb) else {
        notes.push(format!("{place}: предопределённые не распознаны"));
        return None;
    };
    let items = predefined_rows(kind, &tb);
    if items.is_empty() {
        return None;
    }
    let cols = predef_cols(kind, pd, &tb);
    let order: Vec<String> = pd["order"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let ext_map = |k: &str| pd["ext"].get(k).and_then(|v| v.as_str()).map(String::from);
    let mut w = Writer { ctx, kind, tb: &tb, cols, order, out: Vec::new(), bad: 0, options, item_depth: 1 };
    w.out.push(format!(
        "<PredefinedData xmlns=\"http://v8.1c.ru/8.3/xcf/predef\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:type=\"{}\" version=\"{}\">",
        pd["head"].as_str().unwrap_or(""),
        ext_version(ctx)
    ));
    for r in items {
        w.item(r, 1, belong, &ext_map);
    }
    w.out.push("</PredefinedData>".into());
    if w.bad > 0 {
        notes.push(format!("{place}: в предопределённых не переведено значений: {}", w.bad));
    }
    Some(document_of(&w.out))
}

struct Writer<'a> {
    ctx: &'a Ctx,
    kind: &'a str,
    tb: &'a Table,
    cols: HashMap<String, String>,
    order: Vec<String>,
    out: Vec<String>,
    bad: usize,
    options: &'a PredefOptions,
    item_depth: usize,
}
impl Writer<'_> {
    fn value(&mut self, tag: &str, v: Option<&B>) -> Vec<String> {
        if tag == "Type" {
            let inner = list(v).and_then(|v| v.get(2));
            if list(inner).is_some_and(|l| l.len() == 1) {
                return vec!["<Type/>".into()];
            }
            let Some(tl) = conv_type("Type", inner, self.ctx) else {
                self.bad += 1;
                return vec!["<Type/>".into()];
            };
            let pfx = format!("d{}p1", 3 + self.item_depth);
            let mut lv: usize = 0;
            return tl
                .split(super::conv::NL)
                .map(|l| {
                    if l.starts_with("</") {
                        lv = lv.saturating_sub(1);
                    }
                    let line = format!("{}{}", "\t".repeat(lv), l.replacen("<v8:Type>cfg:", &format!("<v8:Type xmlns:{pfx}=\"http://v8.1c.ru/8.1/data/enterprise/current-config\">{pfx}:"), 1));
                    if crate::re!(r"^<[^/?!][^>]*[^/]>$").is_match(l) && !l.contains("</") {
                        lv += 1;
                    }
                    line
                })
                .collect();
        }
        let Some(v) = list(v).filter(|v| st(v.first()).is_some()) else {
            self.bad += 1;
            return Vec::new();
        };
        match st(v.first()) {
            Some("S") => {
                let mut s = st(v.get(1)).unwrap_or("").to_string();
                if tag == "Code" {
                    if let Some(n) = self.options.code_length.filter(|n| *n > 0) {
                        s = s.chars().take(n).collect();
                        if self.options.fixed_code {
                            let len = s.chars().count();
                            if len < n {
                                s.push_str(&" ".repeat(n - len));
                            }
                        }
                    }
                }
                vec![if s.is_empty() { format!("<{tag}/>") } else { format!("<{tag}>{}</{tag}>", text(&s)) }]
            }
            Some("B") => vec![format!("<{tag}>{}</{tag}>", if tok(v.get(1)) == Some("1") { "true" } else { "false" })],
            Some("N") => {
                let n = tok(v.get(1)).unwrap_or("");
                vec![if tag == "Code" { format!("<Code xsi:type=\"xs:decimal\">{n}</Code>") } else { format!("<{tag}>{n}</{tag}>") }]
            }
            _ => {
                self.bad += 1;
                Vec::new()
            }
        }
    }
    fn flag_lines(&mut self, tabs: &str, row: &HashMap<String, B>, named: &HashMap<String, String>, declared: Option<&[String]>) -> Vec<String> {
        let mut values: Vec<(String, Option<B>)> = Vec::new();
        let mut cols: Vec<&String> = named.keys().collect();
        cols.sort_by_key(|c| c.parse::<u64>().unwrap_or(u64::MAX));
        for c in cols {
            let id = &named[c];
            values.retain(|(k, _)| k != id);
            values.push((id.clone(), row.get(c).cloned()));
        }
        for id in declared.unwrap_or(&[]) {
            if !values.iter().any(|(k, _)| k == id) {
                values.push((id.clone(), None));
            }
        }
        if let Some(order) = &self.options.flag_order {
            let pos = |id: &str| order.iter().position(|x| x == id).unwrap_or(order.len());
            values.sort_by_key(|(id, _)| pos(id));
        }
        let mut fl = Vec::new();
        for (id, v) in values {
            let Some(n) = self.ctx.names.get(&id) else {
                self.bad += 1;
                continue;
            };
            let on = list(v.as_ref()).is_some_and(|v| tok(v.get(1)) == Some("1"));
            fl.push(format!("{tabs}\t<Flag ref=\"{}\">{}</Flag>", esc(n), if on { "true" } else { "false" }));
        }
        if fl.is_empty() {
            return vec![format!("{tabs}<AccountingFlags/>")];
        }
        let mut out = vec![format!("{tabs}<AccountingFlags>")];
        out.extend(fl);
        out.push(format!("{tabs}</AccountingFlags>"));
        out
    }
    fn ext_dims(&mut self, tabs: &str, v: Option<&B>) -> Vec<String> {
        let sub = list(v).and_then(|v| v.get(2)).filter(|x| list(Some(x)).is_some()).and_then(predef_table);
        let Some(sub) = sub.filter(|s| !s.rows.is_empty()) else { return vec![format!("{tabs}<ExtDimensionTypes/>")] };
        let mut lines = vec![format!("{tabs}<ExtDimensionTypes>")];
        for r in &sub.rows {
            let id = ref_id(r.by.get("0"));
            let mut n = id.as_ref().and_then(|i| self.ctx.predefined.get(i).cloned());
            if n.is_none() && id.as_deref().is_some_and(is_uuid) {
                n = id.clone();
            }
            if n.is_none() {
                self.bad += 1;
            }
            let turnover = list(r.by.get("1")).is_some_and(|v| tok(v.get(1)) == Some("1"));
            lines.push(format!("{tabs}\t<ExtDimensionType name=\"{}\">", esc(&n.or(id).unwrap_or_default())));
            lines.push(format!("{tabs}\t\t<Turnover>{}</Turnover>", if turnover { "true" } else { "false" }));
            let fl = self.flag_lines(&format!("{tabs}\t\t"), &r.by, &sub.named, None);
            lines.extend(fl);
            lines.push(format!("{tabs}\t</ExtDimensionType>"));
        }
        lines.push(format!("{tabs}</ExtDimensionTypes>"));
        lines
    }
    fn item(&mut self, r: &Row, depth: usize, belong: Option<&str>, ext_map: &dyn Fn(&str) -> Option<String>) {
        let tabs = "\t".repeat(depth);
        let mut by: HashMap<String, Option<B>> = HashMap::new();
        let mut id: Option<String> = None;
        let mut ext: Option<String> = None;
        let mut ext_set = false;
        self.item_depth = depth;
        let cfe = self.ctx.ext;
        for c in &self.tb.cols {
            let v = r.by.get(c);
            match self.cols.get(c).map(String::as_str) {
                Some("@ref") => id = ref_id(v),
                Some("@flag") => {}
                Some(tag) => {
                    by.insert(tag.to_string(), v.cloned());
                }
                None => {
                    if let Some(l) = list(v).filter(|l| st(l.first()) == Some("N")) {
                        let n = tok(l.get(1)).unwrap_or("");
                        ext_set = true;
                        ext = if cfe && belong == Some("1") && n == "0" { Some("Native".into()) } else { ext_map(&format!("{} {n}", if cfe { "cfe" } else { "cf" })) };
                    }
                }
            }
        }
        if !ext_set && cfe && belong.is_some_and(|b| b != "0") {
            ext = ext_map("cfe 2");
        }
        self.out.push(format!("{tabs}<Item id=\"{}\">", id.unwrap_or_default()));
        let order = self.order.clone();
        for tag in &order {
            match tag.as_str() {
                "ExtensionState" => {
                    if let Some(e) = ext.as_ref().filter(|e| *e != "-") {
                        self.out.push(format!("{tabs}\t<ExtensionState>{e}</ExtensionState>"));
                    }
                }
                "AccountType" => {
                    let at = by.get("AccountType").cloned().flatten();
                    let t = match list(at.as_ref()).and_then(|l| tok(l.get(1))) {
                        Some("0") => "Active",
                        Some("1") => "Passive",
                        Some("2") => "ActivePassive",
                        _ => "?",
                    };
                    self.out.push(format!("{tabs}\t<AccountType>{t}</AccountType>"));
                }
                "AccountingFlags" => {
                    let declared = if cfe { None } else { Some(self.options.accounting_flags.clone()) };
                    let named = self.tb.named.clone();
                    let fl = self.flag_lines(&format!("{tabs}\t"), &r.by, &named, declared.as_deref());
                    self.out.extend(fl);
                }
                "ExtDimensionTypes" => {
                    let d = by.get("ExtDimensionTypes").cloned().flatten();
                    if list(d.as_ref()).is_some_and(|l| l.len() == 1 && st(l.first()) == Some("U")) {
                        continue;
                    }
                    let lines = self.ext_dims(&format!("{tabs}\t"), d.as_ref());
                    self.out.extend(lines);
                }
                "ChildItems" => {
                    if r.kids.is_empty() {
                        continue;
                    }
                    self.out.push(format!("{tabs}\t<ChildItems>"));
                    for k in &r.kids {
                        self.item(k, depth + 2, belong, ext_map);
                    }
                    self.item_depth = depth;
                    self.out.push(format!("{tabs}\t</ChildItems>"));
                }
                _ => {
                    let Some(v) = by.get(tag.as_str()) else { continue };
                    let v = v.clone();
                    for l in self.value(tag, v.as_ref()) {
                        self.out.push(format!("{tabs}\t{l}"));
                    }
                    if tag == "ActionPeriodIsBase" && self.kind == "ChartOfCalculationTypes" {
                        for (li, name) in ["Displaced", "Base", "Leading"].iter().enumerate() {
                            let lv = r.by.get(&(6 + li).to_string());
                            let Some(sub) = list(lv).and_then(|l| l.get(2)).filter(|x| list(Some(x)).is_some()).and_then(predef_table) else { continue };
                            if sub.rows.is_empty() {
                                continue;
                            }
                            self.out.push(format!("{tabs}\t<{name}>"));
                            for sr in &sub.rows {
                                let rid = sub.cols.first().and_then(|c| ref_id(sr.by.get(c)));
                                let rn = rid.as_ref().and_then(|i| self.ctx.predefined.get(i).cloned());
                                if rn.is_none() {
                                    self.bad += 1;
                                }
                                self.out.push(format!("{tabs}\t\t<CalculationType>{}</CalculationType>", esc(&rn.or(rid).unwrap_or_default())));
                            }
                            self.out.push(format!("{tabs}\t</{name}>"));
                        }
                    }
                }
            }
        }
        self.out.push(format!("{tabs}</Item>"));
    }
}
