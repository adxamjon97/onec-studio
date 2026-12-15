//! Пути к данным формы и связи выбора (перенос v8-form-build.js: dataPathCell, composerStep, composerCode,
//! correspondenceCell, nestedPrefixes, choiceLinks*, choiceParamsProp, choiceValueCell, typedLiteral, choiceListCell).
use super::cells::*;
use super::ctx::{Ctx, ListFields, Nested};
use super::data::{item_uuid, t};
use super::props::{picture_cell, tk};
use crate::to_bin::brace::B;
use crate::tree::parse::Element;
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

pub const ROW_UUID: &str = "e67e2953-cebe-4d97-bb93-12b17e6384f8";
pub const ADDED_COLUMN: &str = "5bdad865-f2c5-434b-8041-ba4aad3b6687";
const COMPOSER_TYPE: &str = "cab0d12b-3c88-4993-8edc-8c3827cadc7d";
const SETTINGS_TYPE: &str = "3c72ff56-7e04-4385-bc03-92d4bd6c351c";
const STANDARD_PERIOD_TYPE: &str = "2fdc88ec-7c9b-43cd-8ba5-873f043bdd88";
const STANDARD_BEGINNING_DATE_TYPE: &str = "0387f3a2-7df5-4804-948b-4580a51e4a15";
const GANTT_VALUE: &str = "3a6e63bf-16aa-42eb-b48c-2fff9670ad2f";
pub const CHOICE_ITEM: &str = "0e704aa2-07bd-48b9-8223-a0212c4d5fc2";
const FIXED_ARRAY: &str = "4500381b-db30-4a10-9db4-990038032acf";
const NIL: &str = "00000000-0000-0000-0000-000000000000";
const EXT_DIM_DR: &str = "1ab44b24-3315-40a9-b495-f1f1227ac205";
const EXT_DIM_CR: &str = "f77758c9-9fcd-490f-9bbd-1e446541f536";

pub fn value_list_column(n: &str) -> Option<&'static str> {
    Some(match n {
        "Value" => "0",
        "Presentation" => "1",
        "Check" => "2",
        "Picture" => "3",
        "ValueType" => "-1",
        _ => return None,
    })
}
fn gantt_column(n: &str) -> Option<&'static str> {
    Some(match n {
        "Point" => "0",
        "Text" => "1",
        _ => return None,
    })
}
fn dynamic_list_path(n: &str) -> Option<&'static str> {
    Some(match n {
        "Order" => "-1",
        "Filter" => "-2",
        "Group" => "-3",
        "Parameters" => "-5",
        "SettingsComposer" => "-6",
        _ => return None,
    })
}
static ROW_INDEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.+)\[(\d+)\]$").unwrap());
fn l(v: Vec<B>) -> B {
    B::L(v)
}
fn ts(v: &[&str]) -> B {
    B::L(v.iter().map(|x| tk(*x)).collect())
}
fn get_str<'a>(m: &'a Value, k: &str) -> Option<&'a str> {
    m.get(k).and_then(|v| v.as_str())
}
/// Ключ таблицы по значению.
fn key_of(m: &Value, v: &str) -> Option<String> {
    m.as_object().and_then(|o| o.iter().find(|(_, x)| x.as_str() == Some(v)).map(|(k, _)| k.clone()))
}
fn add_copy_path(ctx: &mut Ctx, p: B) {
    ctx.copy_path(p);
}

fn accounting_dimension_slot(name: &str) -> Option<B> {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(ExtDimension(?:Type)?)([1-9][0-9]*)$").unwrap());
    let m = R.captures(name)?;
    let n: u64 = m[2].parse().ok()?;
    let fam = super::data::t("ACCOUNTING_DIMENSION_FAMILIES").get(&m[1]).and_then(|v| v.as_str())?;
    Some(l(vec![tk((n - 1).to_string()), tk(fam)]))
}

fn correspondence_cell(name: &str, ty: Option<&str>, ctx: &Ctx) -> Option<B> {
    static SET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^cfg:(?:Information|Accounting)RegisterRecordSet\.").unwrap());
    static ACC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^cfg:AccountingRegisterRecordSet\.(.+)$").unwrap());
    static ED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^ExtDimension(Dr|Cr)(\d+)$").unwrap());
    static SIDE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.+)(Dr|Cr)$").unwrap());
    let ty = ty.unwrap_or("");
    if name == "Filter" && SET.is_match(ty) {
        return Some(ts(&["-60001"]));
    }
    let t = ACC.captures(ty)?;
    match name {
        "AccountDr" => return Some(ts(&["-6"])),
        "AccountCr" => return Some(ts(&["-7"])),
        _ => {}
    }
    if let Some(d) = accounting_dimension_slot(name) {
        return Some(d);
    }
    if let Some(ed) = ED.captures(name) {
        let n: i64 = ed[2].parse().unwrap_or(1);
        return Some(l(vec![tk((n - 1).to_string()), tk(if &ed[1] == "Dr" { EXT_DIM_DR } else { EXT_DIM_CR })]));
    }
    let m = SIDE.captures(name)?;
    let f = ctx.opts.ref_id.as_ref()?;
    let id = f(&format!("AccountingRegister.{}.Dimension.{}", &t[1], &m[1]))
        .or_else(|| f(&format!("AccountingRegister.{}.Resource.{}", &t[1], &m[1])))?;
    Some(l(vec![tk(if &m[2] == "Dr" { "2" } else { "3" }), tk(id)]))
}

/// Вставить в путь `out` префиксы поля поля (A, A.B для A.B.C), которые уже есть в карте, вместо `had` прежних.
pub fn nested_prefixes(out: &mut B, list: &ListFields, field: &str, had: usize) -> usize {
    let segs: Vec<&str> = field.split('.').collect();
    let mut prefixes = Vec::new();
    for k in 1..segs.len() {
        let pre = segs[..k].join(".");
        if let Some(id) = list.get(&pre) {
            prefixes.push(l(vec![tk(id)]));
        }
    }
    let n = prefixes.len();
    let o = out.list_mut().unwrap();
    let at = o.len() - 1 - had;
    o.splice(at..at + had, prefixes);
    let len = o.len();
    o[0] = tk((len - 1).to_string());
    n
}

fn composer_step(parts: &[String], at: usize, id: &str) -> Option<String> {
    let tt = |n: &str| t(n);
    let bare = |x: &str| ROW_INDEX.replace(x, "$1").into_owned();
    let get = |m: &Value, k: &str| get_str(m, k).map(String::from);
    let depth = parts.len() - at;
    if depth == 0 {
        return get(tt("COMPOSER_SETS"), id);
    }
    if bare(&parts[at]) == "UserSettings" {
        if depth == 1 {
            return get(tt("USER_SETTINGS_COLUMNS"), id).or_else(|| get(tt("USER_SETTINGS_ROW_PARTS"), id));
        }
        let av = get(tt("COMPOSER_AVAILABLE"), &parts[at + 1]);
        if depth == 2 && av.is_some() {
            return if id == "0" { av } else { get(&tt("COMPOSER_COLUMNS")[parts[at + 1].as_str()], id) };
        }
        if depth == 3 && av.as_deref() == Some(parts[at + 2].as_str()) {
            return get(tt("COMPOSER_AVAILABLE_COLUMNS"), id);
        }
        return None;
    }
    if parts[at] != "Settings" && parts[at] != "FixedSettings" {
        return None;
    }
    if depth == 1 {
        return get(tt("COMPOSER_FIELDS"), id);
    }
    let part = bare(&parts[at + 1]);
    let av = get(tt("COMPOSER_AVAILABLE"), &part);
    if depth == 2 {
        return if id == "0" && av.is_some() && parts[at + 1] == part { av } else { get(&tt("COMPOSER_COLUMNS")[part.as_str()], id) };
    }
    if depth == 3 {
        if av.as_deref() == Some(parts[at + 2].as_str()) {
            return get(tt("COMPOSER_AVAILABLE_COLUMNS"), id);
        }
        if part == "ConditionalAppearance" && parts[at + 1] != part {
            return get(&tt("COMPOSER_ITEM_COLUMNS")[parts[at + 2].as_str()], id);
        }
    }
    None
}
static COMPOSER_IDS: LazyLock<Vec<String>> = LazyLock::new(|| {
    // порядок ключей как у объекта JS: сначала целые неотрицательные по возрастанию, потом остальные по вставке
    let mut ids: Vec<String> = vec!["0".into()];
    let mut add = |m: &Value| {
        if let Some(o) = m.as_object() {
            for k in o.keys() {
                if !ids.contains(k) {
                    ids.push(k.clone());
                }
            }
        }
    };
    for k in ["COMPOSER_SETS", "COMPOSER_FIELDS", "COMPOSER_AVAILABLE_COLUMNS", "USER_SETTINGS_ROW_PARTS", "USER_SETTINGS_COLUMNS"] {
        add(t(k));
    }
    for k in ["COMPOSER_COLUMNS", "COMPOSER_ITEM_COLUMNS"] {
        if let Some(o) = t(k).as_object() {
            for v in o.values() {
                add(v);
            }
        }
    }
    js_key_order(ids)
});
/// Порядок ключей объекта JS.
pub fn js_key_order(keys: Vec<String>) -> Vec<String> {
    let is_index = |k: &str| k == "0" || (!k.starts_with('0') && !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit()) && k.len() < 10);
    let mut idx: Vec<String> = keys.iter().filter(|k| is_index(k)).cloned().collect();
    idx.sort_by_key(|k| k.parse::<u64>().unwrap_or(0));
    idx.extend(keys.into_iter().filter(|k| !is_index(k)));
    idx
}
fn composer_code(named: &[String], at: usize, name: &str) -> Option<String> {
    COMPOSER_IDS.iter().find(|id| composer_step(named, at, id).as_deref() == Some(name)).cloned()
}

static RAW_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^-?\d+(?::[0-9a-f-]{36})?(?:/-?\d+(?::[0-9a-f-]{36})?)*$").unwrap());
fn steps_cells(path: &str) -> Vec<B> {
    path.split('/').map(|st| B::L(st.split(':').map(tk).collect())).collect()
}

/// `<DataPath>` -> ячейка пути: "Реквизит" -> {1,{id}}, "Реквизит.Колонка" -> {2,{id},{колонка}}...
pub fn data_path_cell(path: &str, ctx: &mut Ctx, owner: &str) -> Option<B> {
    static RAW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+(/(-?\d+|\d+:[0-9a-f-]{36}))*$").unwrap());
    static FIRST_SRC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+:[0-9a-f-]{36}(/|$)").unwrap());
    static CURRENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(~?)Items\.([^.]+)\.CurrentData\.(.+)$").unwrap());
    static TOTAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Total(.+)$").unwrap());
    static OBJ_SET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^cfg:(?:DataProcessor|Report)Object\.").unwrap());
    if RAW.is_match(path) {
        let steps: Vec<&str> = path.split('/').collect();
        let mut out = vec![tk(steps.len().to_string()), l(vec![tk(steps[0])])];
        out.extend(steps[1..].iter().map(|st| B::L(st.split(':').map(tk).collect())));
        return Some(l(out));
    }
    if FIRST_SRC.is_match(path) && RAW_LINK.is_match(path) {
        return link_cells(path, ctx, owner);
    }
    if let Some(cd) = CURRENT.captures(path) {
        let (mark, item, rest0) = (cd[1].to_string(), cd[2].to_string(), cd[3].to_string());
        let tpath = ctx.item_paths.get(&item).cloned();
        let tid = ctx.all_item_ids.get(&item).cloned();
        let rest = tpath.as_ref().map(|tp| rest0.split(&format!("~Items.{item}.CurrentData.")).collect::<Vec<_>>().join(&format!("~{}.", tp.trim_start_matches('~'))));
        let td = match (&tpath, &tid) {
            (Some(tp), Some(_)) => data_path_cell(tp, ctx, owner),
            _ => None,
        };
        let full = match (&td, &tpath) {
            (Some(_), Some(tp)) => data_path_cell(&format!("{mark}{}.{}", tp.trim_start_matches('~'), rest.unwrap()), ctx, owner),
            _ => None,
        };
        let Some(full) = full else {
            if td.is_some() {
                ctx.note(format!("{owner}: путь {path}"));
            }
            return None;
        };
        let td = td.unwrap();
        let tn: usize = head(&td).parse().unwrap_or(0);
        let fl = full.list().unwrap();
        let fnn: usize = fl[0].token().unwrap_or("0").parse().unwrap_or(0);
        let mut res = vec![tk((fnn - tn + 1).to_string()), l(vec![tk(tid.unwrap()), tk(form_source())])];
        res.extend(fl[tn + 1..].iter().cloned());
        let res = B::L(res);
        let extra: Vec<Nested> = ctx
            .nested_list_paths
            .iter()
            .filter(|p| p.out == full)
            .map(|p| Nested { out: res.clone(), list: p.list.clone(), field: p.field.clone(), pre: p.pre })
            .collect();
        ctx.nested_list_paths.extend(extra);
        return Some(res);
    }
    let p0 = if let Some(x) = path.strip_prefix('~') { x } else { path };
    let mut parts: Vec<String> = p0.split('.').map(String::from).collect();
    let first = ROW_INDEX.captures(&parts[0]).map(|c| (c[1].to_string(), c[2].to_string()));
    let root_name = first.as_ref().map(|f| f.0.clone()).unwrap_or_else(|| parts[0].clone());
    let Some(id) = ctx.attr_ids.get(&root_name).cloned() else {
        let root = parts[0].clone();
        if let Some(ids) = &ctx.opts.parent_attribute_ids {
            if let Some(inherited) = ids.get(&root).filter(|x| !x.is_empty()) {
                let inh = inherited.clone();
                if !ctx.attr_ids.values().any(|v| *v == inh)
                    && first.is_none()
                    && (p0 == root || (parts.len() == 2 && p0 == format!("{root}.{}", parts[1])))
                {
                    if parts.len() == 1 {
                        return Some(l(vec![tk("1"), l(vec![tk(inh)])]));
                    }
                    let ty = ctx.opts.parent_attribute_types.as_ref().and_then(|m| m.get(&inh));
                    let m = ty.and_then(|ty| ctx.opts.parent_attribute_members.as_ref().and_then(|mm| mm.get(ty)));
                    if let Some(v) = m.and_then(|m| m.get(&parts[1])) {
                        return Some(l(vec![tk("2"), l(vec![tk(inh)]), B::L(v.split(':').map(tk).collect())]));
                    }
                }
            }
        }
        ctx.note(format!("{owner}: путь {path}"));
        return None;
    };
    let mut out: Vec<B> = vec![tk("0"), l(vec![tk(id)])];
    let mut named: Vec<String> = vec![parts[0].clone()];
    let mut composer_at: i64 = if ctx.composers.contains(&parts[0]) { 1 } else { -1 };
    let mut object_composer = false;
    if let Some((n, r)) = &first {
        out.push(l(vec![tk(r.clone()), tk(ROW_UUID)]));
        parts[0] = n.clone();
    }
    let is_list = ctx.dynamic_lists.contains_key(&parts[0]);
    let indexed_list_member = if is_list { parts.get(1).and_then(|p| ROW_INDEX.captures(p)).map(|c| c[1].to_string()) } else { None };
    let list_member_name = match &indexed_list_member {
        Some(m) if t("COMPOSER_COLUMNS").get(m).is_some() => m.clone(),
        _ => parts.get(1).cloned().unwrap_or_default(),
    };
    let list_member = if is_list { dynamic_list_path(&list_member_name) } else { None };
    if is_list && parts.len() > 1 && list_member.is_none() {
        let prefix = format!("{}.", parts[0]);
        let mut field = p0[prefix.len().min(p0.len())..].to_string();
        let list_name = parts[0].clone();
        if let Some(split) = field.find(&format!("~{prefix}")) {
            let second = field[split + prefix.len() + 1..].to_string();
            let first_half = field[..split].to_string();
            let list = ctx.dynamic_lists.get_mut(&list_name).unwrap();
            list.set_alias(&first_half, &second);
            field = first_half;
            if let Some(dot) = field.find('.') {
                if dot > 0 {
                    if let Some(sd) = second.find('.') {
                        if sd > 0 && second[sd..] == field[dot..] {
                            list.field_id(&field[..dot]);
                        }
                    }
                }
            }
        }
        let list = ctx.dynamic_lists.get_mut(&list_name).unwrap();
        let segs: Vec<&str> = field.split('.').collect();
        for k in 0..segs.len().saturating_sub(1) {
            list.field_id(&segs[..k + 1].join("."));
        }
        out.push(l(vec![tk(list.field_id(&field))]));
        let n = out.len() - 1;
        out[0] = tk(n.to_string());
        let mut res = B::L(out);
        if field.find('.').is_some_and(|i| i > 0) {
            let list = ctx.dynamic_lists.get(&list_name).unwrap();
            let pre = nested_prefixes(&mut res, list, &field, 0);
            ctx.nested_list_paths.push(Nested { out: res.clone(), list: list_name, field, pre });
        }
        return Some(res);
    }
    let mut row: Option<String> = None;
    let mut added_type: Option<String> = None;
    let mut added_type_at = 0usize;
    let mut i = 1;
    while i < parts.len() {
        if let Some(r) = row.take() {
            out.push(l(vec![tk(r), tk(ROW_UUID)]));
        }
        if composer_at >= 0 {
            let ca = composer_at as usize;
            let rm = ROW_INDEX.captures(&parts[i]).map(|c| (c[1].to_string(), c[2].to_string()));
            let nm = rm.as_ref().map(|r| r.0.clone()).unwrap_or_else(|| parts[i].clone());
            let Some(code) = composer_code(&named, ca, &nm) else {
                ctx.note(format!("{owner}: путь {path}"));
                return None;
            };
            let step = i as i64 - composer_at;
            let step_type = if step == 0 {
                Some(COMPOSER_TYPE)
            } else if step == 1 && parts[ca] == "Settings" {
                Some(SETTINGS_TYPE)
            } else {
                None
            };
            if let Some(st) = step_type {
                if ctx.composers.contains(&parts[0]) || object_composer {
                    add_copy_path(ctx, l(vec![ts(&[&code]), tk(st), ts(&[&code])]));
                }
            }
            out.push(ts(&[&code]));
            named.push(parts[i].clone());
            if let Some((_, r)) = rm {
                out.push(l(vec![tk(r), tk(ROW_UUID)]));
            }
            i += 1;
            continue;
        }
        named.push(parts[i].clone());
        if let Some(c) = ROW_INDEX.captures(&parts[i].clone()) {
            parts[i] = c[1].to_string();
            row = Some(c[2].to_string());
        }
        if i == 1 {
            if let Some(lm) = list_member {
                out.push(ts(&[lm]));
                if lm == "-6" {
                    composer_at = 2;
                }
                i += 1;
                continue;
            }
        }
        if i == 2 && list_member.is_some() {
            if let Some(cols) = t("COMPOSER_COLUMNS").get(&list_member_name) {
                if let Some(k) = key_of(cols, &parts[i]) {
                    out.push(ts(&[&k]));
                    i += 1;
                    continue;
                }
            }
        }
        if parts[i] == "SettingsComposer" {
            if let Some(rc) = t("REPORT_COMPOSER").as_str() {
                out.push(ts(&["0", rc]));
                composer_at = i as i64 + 1;
                if i == 1 && !ctx.report_composers.contains(&parts[0]) {
                    ctx.report_composers.push(parts[0].clone());
                }
                i += 1;
                continue;
            }
        }
        let previous_step = out.last().cloned();
        let register_object = i >= 2
            && parts[i - 2] == "RegisterRecords"
            && out.len() >= 2
            && out[out.len() - 2].list().is_some_and(|x| x.len() == 1 && x[0].token() == Some("-8"));
        let set_type: Option<String> = if i == 1 {
            ctx.attr_types.get(&parts[0]).cloned()
        } else {
            match (&previous_step, &ctx.opts.record_set_type) {
                (Some(ps), Some(f)) if ps.list().and_then(|x| x.first()).and_then(|x| x.token()) == Some("0") => f(ps, register_object),
                _ => None,
            }
        };
        if let Some(corr) = correspondence_cell(&parts[i], set_type.as_deref(), ctx) {
            out.push(corr);
            i += 1;
            continue;
        }
        let tok_at = |b: Option<&B>, k: usize| b.and_then(|x| x.list()).and_then(|x| x.get(k)).and_then(|x| x.token()).map(String::from);
        let through_row = tok_at(previous_step.as_ref(), 1).as_deref() == Some(ROW_UUID);
        let member_step = if through_row { out.get(out.len().wrapping_sub(2)).cloned() } else { previous_step.clone() };
        let member_type = if tok_at(member_step.as_ref(), 0).as_deref() == Some("0") {
            let id = tok_at(member_step.as_ref(), 1).unwrap_or_default();
            ctx.opts.metadata_member_type.as_ref().and_then(|f| f(&id))
        } else {
            None
        };
        if !through_row || member_type.as_deref() == Some("v8:ValueListType") {
            if let Some(cols) = member_type.as_ref().and_then(|mt| t("METADATA_MEMBER_COLUMNS").get(mt)) {
                if let Some(k) = key_of(cols, &parts[i]) {
                    out.push(ts(&[&k]));
                    i += 1;
                    continue;
                }
            }
        }
        if i == 1 {
            if let Some(col) = ctx.column_ids.get(&parts[0]).and_then(|c| c.get(&parts[1])).cloned() {
                ctx.used_columns.insert(format!("{}|{col}", parts[0]));
                out.push(l(vec![tk(col)]));
                i += 1;
                continue;
            }
        }
        if i == 2 && ctx.column_types.get(&parts[0]).and_then(|c| c.get(&parts[1])).map(String::as_str) == Some("v8:ValueListType") {
            if let Some(v) = value_list_column(&parts[i]) {
                out.push(ts(&[v]));
                i += 1;
                continue;
            }
        }
        if i == 1 && ctx.value_lists.contains(&parts[0]) {
            if let Some(v) = value_list_column(&parts[1]) {
                out.push(ts(&[v]));
                ctx.list_columns.push((parts[0].clone(), v.into()));
                i += 1;
                continue;
            }
        }
        if let Some(v) = value_list_column(&parts[i]) {
            if ctx.added_value_lists.contains(&parts[..i].join(".")) {
                out.push(ts(&[v]));
                i += 1;
                continue;
            }
        }
        if i == 1 && ctx.attr_types.get(&parts[0]).is_some_and(|x| x.ends_with(":GanttChart")) {
            if let Some(g) = gantt_column(&parts[1]) {
                out.push(ts(&[g]));
                add_copy_path(ctx, l(vec![ts(&[g]), tk(GANTT_VALUE), ts(&[g])]));
                i += 1;
                continue;
            }
        }
        let date_columns: Option<(&[(&str, &str)], &str)> = if ctx.standard_periods.contains(&parts[0]) {
            Some((&[("Variant", "0"), ("StartDate", "1"), ("EndDate", "2")], STANDARD_PERIOD_TYPE))
        } else if ctx.attr_types.get(&parts[0]).map(String::as_str) == Some("v8:StandardBeginningDate") {
            Some((&[("Variant", "0"), ("Date", "1")], STANDARD_BEGINNING_DATE_TYPE))
        } else {
            None
        };
        if i == 1 {
            if let Some((cols, ty)) = date_columns {
                if let Some((_, c)) = cols.iter().find(|(n, _)| *n == parts[1]) {
                    out.push(ts(&[c]));
                    add_copy_path(ctx, l(vec![ts(&[c]), tk(ty), ts(&[c])]));
                    i += 1;
                    continue;
                }
            }
        }
        let head_path = parts[..i].join(".");
        if let Some(aid) = ctx.added.get(&head_path).and_then(|m| m.get(&parts[i])).cloned() {
            out.push(l(vec![tk(aid.clone()), tk(ADDED_COLUMN)]));
            added_type = ctx.added_types.get(&parts[..i + 1].join(".")).cloned();
            added_type_at = i + 1;
            let table_type = if i == 1 {
                ctx.attr_type_ids.get(&parts[0]).cloned()
            } else if i == 2 {
                ctx.opts.table_type.as_ref().and_then(|f| f(&parts[1]))
            } else {
                None
            };
            if let Some(tt) = table_type {
                let cell = l(vec![tk(aid.clone()), tk(ADDED_COLUMN)]);
                add_copy_path(ctx, l(vec![cell.clone(), tk(tt), cell]));
            }
            i += 1;
            continue;
        }
        let column_type = if i > 1 { ctx.column_types.get(&parts[0]).and_then(|c| c.get(&parts[1])).cloned() } else { None };
        let type_at = if added_type.is_some() { added_type_at } else if column_type.is_some() { 2 } else { 1 };
        let chain: Vec<String> = if type_at <= i { parts[type_at..i].to_vec() } else { vec![] };
        let parent = chain.last().cloned();
        let root_type = added_type.clone().or(column_type.clone()).or_else(|| ctx.attr_types.get(&parts[0]).cloned());
        if i == 2 && parts[1] == "RegisterRecords" {
            // a document's record set: {0, register}
            if let Some(rf) = &ctx.opts.ref_id {
                let reg = ["AccumulationRegister", "InformationRegister", "AccountingRegister", "CalculationRegister"].into_iter().find_map(|k| rf(&format!("{k}.{}", parts[2])));
                if let Some(reg) = reg {
                    out.push(l(vec![tk("0"), tk(reg)]));
                    i += 1;
                    continue;
                }
            }
        }
        if i == 3 && parts[1] == "RegisterRecords" {
            if let (Some(rf), Some(sc)) = (&ctx.opts.ref_id, &ctx.opts.standard_code) {
                let rk = ["AccumulationRegister", "InformationRegister", "AccountingRegister", "CalculationRegister"]
                    .into_iter()
                    .find(|k| rf(&format!("{k}.{}", parts[2])).is_some());
                if let Some(code) = rk.and_then(|rk| sc(&parts[i], Some(&format!("cfg:{rk}RecordSet.{}", parts[2])))) {
                    out.push(l(vec![tk(code)]));
                    i += 1;
                    continue;
                }
                let member = rk.and_then(|rk| ["Dimension", "Resource", "Attribute"].into_iter().find_map(|m| rf(&format!("{rk}.{}.{m}.{}", parts[2], parts[i]))));
                if let Some(id) = member {
                    out.push(l(vec![tk("0"), tk(id)]));
                    i += 1;
                    continue;
                }
            }
        }
        let mem = ctx.opts.member_id.as_ref().and_then(|f| f(&parts[i], parent.as_deref(), &chain, root_type.as_deref()));
        if let Some(mem) = mem {
            out.push(mem);
            let sets = t("COMPOSER_SETS");
            if i + 1 < parts.len() {
                let next = ROW_INDEX.replace(&parts[i + 1], "$1").into_owned();
                if sets.as_object().is_some_and(|o| o.values().any(|v| v.as_str() == Some(next.as_str()))) {
                    composer_at = i as i64 + 1;
                    object_composer = true;
                }
            }
            i += 1;
            continue;
        }
        if i == parts.len() - 1 && i >= 2 {
            if let Some(v) = value_list_column(&parts[i]) {
                if root_type.as_deref().is_some_and(|r| OBJ_SET.is_match(r))
                    && out.last().and_then(|x| x.list()).is_some_and(|x| x.len() == 2 && x[0].token() == Some("0"))
                {
                    out.push(ts(&[v]));
                    i += 1;
                    continue;
                }
            }
        }
        if i == 1 && parts[i] == "RegisterRecords" && root_type.as_deref().is_some_and(|r| r.starts_with("cfg:DocumentObject.")) {
            out.push(ts(&["-8"]));
            i += 1;
            continue;
        }
        if i == type_at {
            if let Some(sc) = ctx.opts.standard_code.as_ref().and_then(|f| f(&parts[i], root_type.as_deref())) {
                out.push(l(vec![tk(sc)]));
                i += 1;
                continue;
            }
        }
        if parts[i] == "LineNumber" {
            out.push(ts(&["-2"]));
            i += 1;
            continue;
        }
        if parts[i] == "RowsCount" {
            out.push(ts(&["100000000"]));
            i += 1;
            continue;
        }
        if let Some(tot) = TOTAL.captures(&parts[i].clone()) {
            let tm = ctx.opts.member_id.as_ref().and_then(|f| f(&tot[1], parent.as_deref(), &chain, root_type.as_deref()));
            if let Some(tm) = tm {
                // JS: ['101000000', tm] - tm строка id
                let id = match &tm {
                    B::L(v) if v.len() == 2 => v[1].clone(),
                    other => other.clone(),
                };
                out.push(l(vec![tk("101000000"), id]));
                i += 1;
                continue;
            }
        }
        ctx.note(format!("{owner}: путь {path}"));
        return None;
    }
    if let Some(r) = row {
        out.push(l(vec![tk(r), tk(ROW_UUID)]));
    }
    let n = out.len() - 1;
    out[0] = tk(n.to_string());
    Some(B::L(out))
}

fn form_source() -> String {
    t("FORM_SOURCE_UUID").as_str().unwrap_or(item_uuid()).to_string()
}

pub fn link_cells(path: &str, ctx: &mut Ctx, owner: &str) -> Option<B> {
    if RAW_LINK.is_match(path) && path.contains(':') {
        let steps = steps_cells(path);
        let mut out = vec![tk(steps.len().to_string())];
        out.extend(steps);
        return Some(B::L(out));
    }
    data_path_cell(path, ctx, owner)
}

// ---------------------------------------------------------------- связи и параметры выбора

/// Связи выбора поля {5006, n, (имя, путь, изменение)×n} в его подзаписи.
fn choice_links_at(c: &B) -> Option<(usize, usize)> {
    let l = c.list()?;
    for (h, sub) in l.iter().enumerate() {
        let Some(s) = sub.list() else { continue };
        if s.get(1).and_then(|x| x.list()).and_then(|x| x.get(1)).and_then(|x| x.token()) == Some(item_uuid()) {
            continue;
        }
        for (i, x) in s.iter().enumerate() {
            if let Some(v) = x.list() {
                if v.first().and_then(|x| x.token()) == Some("5006") && v.get(1).and_then(|x| x.token()).is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()) && !n.is_empty()) {
                    return Some((h, i));
                }
            }
        }
    }
    None
}
fn sub_mut(c: &mut B, h: usize) -> &mut Vec<B> {
    c.list_mut().unwrap()[h].list_mut().unwrap()
}
fn links7(sub: &[B], k: usize) -> Option<usize> {
    (k + 1..sub.len()).find(|&i| {
        sub[i].list().is_some_and(|v| {
            v.first().and_then(|x| x.token()) == Some("5007") && v.get(1).and_then(|x| x.token()).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
    })
}
pub fn clear_choice_links(c: &mut B) {
    let Some((h, k)) = choice_links_at(c) else { return };
    let sub = sub_mut(c, h);
    if tok(&sub[k], 1) != Some("0") {
        sub[k] = ts(&["5006", "0"]);
    }
    if let Some(k7) = links7(sub, k) {
        if tok(&sub[k7], 1) != Some("0") {
            sub[k7] = ts(&["5007", "0"]);
        }
    }
    if let Some(tl) = sub.get(k + 16) {
        if tok(tl, 0) == Some("3") && tok(tl, 1) != Some("0") {
            sub[k + 16] = ts(&["3", "0", "0"]);
        }
    }
    if let Some(cp) = sub.get(k + 1) {
        if tok(cp, 0) == Some("0") && tok(cp, 1) != Some("0") {
            sub[k + 1] = ts(&["0", "0"]);
        }
    }
}

/// `<ChoiceParameters>`: {0, n, ("имя", {"#", элемент выбора, значение})×n} сразу после связей.
pub fn choice_params_prop(c: &mut B, tag: &str, p: &Element, ctx: &mut Ctx, owner: &str) {
    let Some((h, k)) = choice_links_at(c) else {
        ctx.note(format!("{tag}.ChoiceParameters: нет места"));
        return;
    };
    let items: Vec<&Element> = p.kids_named("item").collect();
    let mut out = vec![tk("0"), tk(items.len().to_string())];
    for it in items {
        let name = attr(it, "name").unwrap_or("").to_string();
        let value = it.kid("value");
        if value.is_some_and(|v| attr(v, "xsi:nil") == Some("true")) {
            out.push(super::cells::fs(name));
            out.push(l(vec![super::cells::fs("U")]));
            continue;
        }
        let Some(cell) = choice_value_cell(value, ctx) else {
            ctx.note(format!("{owner}.ChoiceParameters {name}"));
            return;
        };
        out.push(super::cells::fs(name));
        out.push(l(vec![super::cells::fs("#"), tk(CHOICE_ITEM), cell]));
    }
    let sub = sub_mut(c, h);
    while sub.len() <= k + 1 {
        sub.push(crate::to_bin::brace::hole());
    }
    sub[k + 1] = B::L(out);
}

/// Значение списка или параметра выбора: {0, литерал?, значение, объект, id значения, представление}.
pub fn choice_value_cell(w: Option<&Element>, ctx: &mut Ctx) -> Option<B> {
    let w = w?;
    let v = w.kid("Value")?;
    let pres = local_block(w.kid("Presentation"));
    let xt = attr(v, "xsi:type");
    let u = || l(vec![super::cells::fs("U")]);
    if xt == Some("v8:FixedArray") {
        let vs: Vec<&Element> = v.kids_named("Value").collect();
        let mut arr = vec![tk(vs.len().to_string())];
        for x in vs {
            let e = choice_value_cell(Some(x), ctx)?;
            arr.push(l(vec![super::cells::fs("#"), tk(CHOICE_ITEM), e]));
        }
        return Some(l(vec![tk("0"), tk("1"), l(vec![super::cells::fs("#"), tk(FIXED_ARRAY), B::L(arr)]), tk(NIL), tk(NIL), pres]));
    }
    if xt == Some("xr:DesignTimeRef") {
        let txt = v.text.trim().to_string();
        if txt.is_empty() {
            return Some(l(vec![tk("0"), tk("0"), u(), tk(NIL), tk(NIL), pres]));
        }
        let mut r = ctx.opts.design_ref.as_ref().and_then(|f| f(&txt));
        if r.is_none() {
            static IDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([0-9a-f-]{36})\.([0-9a-f-]{36})$").unwrap());
            r = IDS.captures(&txt).map(|m| (m[1].to_string(), m[2].to_string()));
        }
        let (a, b) = r?;
        return Some(l(vec![tk("0"), tk("0"), u(), tk(a), tk(b), pres]));
    }
    if attr(v, "xsi:nil") == Some("true") {
        return Some(l(vec![tk("0"), tk("1"), u(), tk(NIL), tk(NIL), pres]));
    }
    let val = typed_literal(Some(v))?;
    Some(l(vec![tk("0"), tk("1"), val, tk(NIL), tk(NIL), pres]))
}

pub fn empty_picture() -> B {
    l(vec![tk("4"), tk("0"), ts(&["0"]), super::cells::fs(String::new()), tk("-1"), tk("-1"), tk("1"), tk("0"), super::cells::fs(String::new())])
}
fn choice_date_cell(v: &str) -> Option<String> {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d$").unwrap());
    R.is_match(v).then(|| v.replace(['-', 'T', ':'], ""))
}

/// `<Value xsi:type="xs:string">…` -> {"S", "…"}; nil -> {"U"}.
pub fn typed_literal(v: Option<&Element>) -> Option<B> {
    let v = v?;
    if attr(v, "xsi:nil") == Some("true") {
        return Some(l(vec![super::cells::fs("U")]));
    }
    let ty = attr(v, "xsi:type").unwrap_or("");
    let x = v.text.as_str();
    match ty {
        "xs:string" => return Some(l(vec![super::cells::fs("S"), super::cells::fs(x)])),
        "xs:decimal" => return Some(l(vec![super::cells::fs("N"), tk(x.trim())])),
        "xs:boolean" => return Some(l(vec![super::cells::fs("B"), tk(if x.trim() == "true" { "1" } else { "0" })])),
        "xs:dateTime" => return choice_date_cell(x.trim()).map(|d| l(vec![super::cells::fs("D"), tk(d)])),
        "v8:StandardPeriod" => {
            let codes: Vec<&str> = t("STANDARD_PERIOD_VARIANTS").as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
            let variant = codes.iter().position(|c| *c == text(Some(v), "variant"))?;
            let or0 = |s: String| if s.is_empty() { "0001-01-01T00:00:00".to_string() } else { s };
            let start = choice_date_cell(&or0(text(Some(v), "startDate")))?;
            let end = choice_date_cell(&or0(text(Some(v), "endDate")))?;
            return Some(l(vec![super::cells::fs("#"), tk(STANDARD_PERIOD_TYPE), l(vec![tk(variant.to_string()), tk(start), tk(end)])]));
        }
        "xr:ValueList" => {
            let items: Vec<&Element> = v.kids_named("Item").collect();
            let vli = t("VALUE_LIST_ITEM").as_str().unwrap_or("").to_string();
            let mut rows = vec![tk(items.len().to_string())];
            for (i, item) in items.iter().enumerate() {
                let value = typed_literal(item.kid("Value"))?;
                let checked = { let c = text(Some(item), "CheckState"); if c.is_empty() { "0".to_string() } else { c } };
                if !checked.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let pres = item.kid("Presentation").map(|p| p.text.clone()).unwrap_or_default();
                let mut pic = empty_picture();
                pic.list_mut().unwrap()[6] = tk("0");
                rows.push(l(vec![tk(vli.clone()), l(vec![super::cells::fs(pres), tk(checked), value, pic, tk(i.to_string()), tk("0"), super::cells::fs(String::new())])]));
            }
            let n = items.len() as i64 - 1;
            return Some(l(vec![
                super::cells::fs("#"),
                tk(t("VALUE_LIST_TYPE").as_str().unwrap_or("")),
                l(vec![tk("6"), tk(vli), tk("0"), tk("0"), B::L(rows), l(vec![super::cells::fs("Pattern")]), tk("0"), tk(n.to_string())]),
            ]));
        }
        _ => {}
    }
    let se = t("SYSTEM_ENUM_VALUES");
    let se_type = se.as_object().and_then(|o| o.iter().find(|(_, x)| x["type"].as_str() == Some(ty)).map(|(k, _)| k.clone()))?;
    let code = key_of(&se[se_type.as_str()]["values"], x.trim())?;
    Some(l(vec![super::cells::fs("#"), tk(se_type), tk(code)]))
}

/// `<ChoiceList>` -> {3, n, ("", {"#", элемент, значение})×n, ({0, картинка})×n}.
pub fn choice_list_cell(el: &Element, ctx: &mut Ctx, owner: &str, item_name: &str) -> Option<B> {
    let items: Vec<&Element> = el.kids_named("Item").collect();
    let mut out = vec![tk("3"), tk(items.len().to_string())];
    for it in &items {
        let w = it.kid("Value");
        let Some(mut value) = choice_value_cell(w, ctx) else {
            let wv = w.and_then(|w| w.kid("Value"));
            ctx.note(format!("{owner}.ChoiceList {} {}", wv.and_then(|x| attr(x, "xsi:type")).unwrap_or(if wv.is_some() { "undefined" } else { "?" }), wv.map(|x| x.text.trim()).unwrap_or("")));
            return None;
        };
        let vl = value.list_mut().unwrap();
        match w.and_then(|w| w.kid("Picture")) {
            Some(p) => {
                let cell = picture_cell(p, &format!("Items/{item_name}/"), ctx, &format!("{owner}.ChoiceList.Picture"))?;
                vl.push(cell);
            }
            None => vl.push(empty_picture()),
        }
        vl[0] = tk("1");
        out.push(super::cells::fs(String::new()));
        out.push(l(vec![super::cells::fs("#"), tk(CHOICE_ITEM), value]));
    }
    for _ in &items {
        out.push(l(vec![tk("0"), empty_picture()]));
    }
    Some(B::L(out))
}

/// `<ChoiceParameterLinks>` / `<TypeLink>`.
pub fn choice_links_prop(c: &mut B, tag: &str, p: &Element, ctx: &mut Ctx, owner: &str) {
    let Some((h, k)) = choice_links_at(c) else {
        ctx.note(format!("{tag}.{}: нет места", p.local));
        return;
    };
    if p.local == "TypeLink" {
        let dp_text = p.children.iter().find(|k| k.local == "DataPath").map(|e| text(Some(e), "")).unwrap_or_default();
        let dp = data_path_cell(&dp_text, ctx, owner);
        let li = p.children.iter().find(|k| k.local == "LinkItem").map(|e| text(Some(e), "")).unwrap_or_else(|| "0".into());
        if let Some(dp) = dp {
            let mut v = vec![tk("3")];
            v.extend(dp.list().unwrap().iter().cloned());
            v.push(tk(li));
            let sub = sub_mut(c, h);
            while sub.len() <= k + 16 {
                sub.push(crate::to_bin::brace::hole());
            }
            sub[k + 16] = B::L(v);
        }
        return;
    }
    let mut out = vec![tk("5006"), tk("0")];
    let mut out7 = vec![tk("5007"), tk("0")];
    for lk in p.children.iter().filter(|k| k.local == "Link") {
        let get = |n: &str| lk.children.iter().find(|k| k.local == n).map(|e| text(Some(e), "")).unwrap_or_default();
        let Some(cells) = link_cells(&get("DataPath"), ctx, owner) else { continue };
        let change = tk(if get("ValueChange") == "DontChange" { "1" } else { "0" });
        out.push(super::cells::fs(get("Name")));
        out.extend(cells.list().unwrap().iter().cloned());
        out.push(change.clone());
        let n: usize = out[1].token().unwrap().parse().unwrap();
        out[1] = tk((n + 1).to_string());
        out7.push(super::cells::fs(get("Name")));
        out7.extend(cells.list().unwrap().iter().cloned());
        out7.extend([change, super::cells::fs(String::new()), super::cells::fs(String::new())]);
        let n: usize = out7[1].token().unwrap().parse().unwrap();
        out7[1] = tk((n + 1).to_string());
    }
    let sub = sub_mut(c, h);
    sub[k] = B::L(out);
    if let Some(k7) = links7(sub, k) {
        sub[k7] = B::L(out7);
    }
}
