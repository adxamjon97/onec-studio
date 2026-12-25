//! Сборка управляемой формы (перенос v8-form-build.js: buildAttribute, buildCommand, formAppearance, formExt,
//! commandInterfaceSection, mobileCommandBarCell, colors85, buildForm, brace).
use std::collections::HashSet;
use super::cells::*;
use super::ctx::{Ctx, ListFields, Opts};
use super::data::{cell, item_uuid, SK};
use super::datapath::*;
use super::events::events_block;
use super::items::*;
use super::props::*;
use super::rules::*;
use crate::to_bin::brace::B;
use crate::tree::parse::{self, Element};
use base64::Engine;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

const TYPE_DESCRIPTION: &str = "f5c65050-3bbb-11d5-b988-0050bae0a95d";

fn l(v: Vec<B>) -> B {
    B::L(v)
}
fn ts(v: &[&str]) -> B {
    B::L(v.iter().map(|x| tk(*x)).collect())
}
fn lst_mut(c: &mut B) -> &mut Vec<B> {
    c.list_mut().unwrap()
}
fn put(c: &mut B, i: usize, x: B) {
    let v = lst_mut(c);
    while v.len() <= i {
        v.push(crate::to_bin::brace::hole());
    }
    v[i] = x;
}
fn b64(bytes: &[u8]) -> B {
    B::B64(base64::engine::general_purpose::STANDARD.encode(bytes))
}
fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

pub struct Built {
    pub tree: Option<B>,
    pub text: Option<String>,
    pub notes: Vec<String>,
    pub copy_paths: Vec<B>,
    pub has_main_attribute: bool,
}

// ---------------------------------------------------------------- реквизиты и команды

pub fn column_path_type(col: &Element) -> Option<String> {
    let ct = col.kid("Type")?;
    let types: Vec<&Element> = ct.children.iter().filter(|x| matches!(x.local.as_str(), "Type" | "TypeSet" | "TypeId")).collect();
    if types.len() != 1 {
        return None;
    }
    let ty = text(Some(types[0]), "");
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^cfg:(?:\w+Ref|DefinedType)\.").unwrap());
    (ty == "v8:ValueListType" || R.is_match(&ty)).then_some(ty)
}

/// `<Settings xsi:type="prefix:local">` whose prefix is bound to `ns`.
fn settings_of(p: &Element, ns: &str, local: &str) -> bool {
    attr(p, "xsi:type").is_some_and(|t| {
        let (pre, loc) = t.split_once(':').unwrap_or(("", t));
        loc == local && p.nsmap.get(pre).is_some_and(|x| x == ns)
    })
}

/// A planner attribute's settings → `{"#", 43dc7f37…, {8, …}}`: colours and fonts as a form of 8.3 writes
/// them, in the cells of 8.5 where the form is of 8.5 (v8-form-build.js writePlannerSettings).
fn planner_settings(p: &Element, ctx: &mut Ctx) -> Result<B, String> {
    let v85 = ctx.opts.format == "85";
    let saved = std::mem::replace(&mut ctx.opts.format, "83".into());
    let out = {
        let c: &Ctx = ctx;
        let color = |v: &str| color_cell(v, c);
        let font = |e: &Element| font_cell(e, c).map(B::L);
        crate::to_bin::planner::planner_value(p, &crate::to_bin::planner::Cells { color: &color, font: &font, v85 })
    };
    ctx.opts.format = saved;
    out
}

/// A chart attribute's settings → `{"#", 3543ef08…, {11}, chart}`: the chart is the one of a spreadsheet's
/// drawing, so it is made by the spreadsheet's builder from a document holding only that drawing
/// (v8-form-build.js writeChartSettings).
fn chart_settings(p: &Element, ctx: &mut Ctx) -> Result<B, String> {
    let leaf = |name: &str, text: &str| {
        let mut e = p.clone();
        e.children.clear();
        e.attrs.clear();
        e.prefix.clear();
        e.name = name.into();
        e.local = name.into();
        e.text = text.into();
        e
    };
    let mut drawing = leaf("drawing", "");
    for (k, v) in [
        ("drawingType", "Chart"),
        ("id", "1"),
        ("beginRow", "0"),
        ("beginRowOffset", "0"),
        ("endRow", "1"),
        ("endRowOffset", "0"),
        ("beginColumn", "0"),
        ("beginColumnOffset", "0"),
        ("endColumn", "1"),
        ("endColumnOffset", "0"),
    ] {
        drawing.children.push(leaf(k, v));
    }
    let mut object = p.clone();
    object.name = "object".into();
    object.local = "object".into();
    object.prefix.clear();
    drawing.children.push(object);
    let mut doc = leaf("document", "");
    doc.children.push(drawing);
    let id_of = |n: &str| ctx.opts.ref_id.as_ref().and_then(|f| f(n));
    let type_id = |n: &str| ctx.opts.type_id.as_ref().and_then(|f| f(&format!("cfg:{n}")));
    let opts = crate::to_bin::mxl::MxlBuildOpts {
        format: if ctx.opts.format == "85" { "85".into() } else { "83".into() },
        compatibility: ctx.opts.compat.max(0) as u32,
        version: String::new(),
        id_of: Some(&id_of),
        type_id: Some(&type_id),
    };
    let tree = crate::to_bin::mxl::spreadsheet_record(&doc, &opts)?;
    const CHART_OBJECT: &str = "a8b97779-1a4b-4059-b09c-807f86d2a461";
    fn find(a: &B) -> Option<&Vec<B>> {
        let v = a.list()?;
        for i in 0..v.len().saturating_sub(1) {
            if v[i].token() == Some(CHART_OBJECT) {
                if let Some(c) = v[i + 1].list().filter(|c| c.first().and_then(|f| f.list()).is_some_and(|f| f.first().and_then(B::token) == Some("11"))) {
                    return Some(c);
                }
            }
        }
        v.iter().find_map(find)
    }
    let chart = find(&tree).ok_or("диаграмма не найдена в документе")?;
    let mut v = vec![super::cells::fs("#"), tk("3543ef08-3316-4f7e-9447-0cd0a1cbf1d5")];
    v.extend(chart.iter().cloned());
    Ok(l(v))
}

/// Запись реквизита и, для динамического списка, индекс ячейки его настроек.
fn build_attribute(el: &Element, ctx: &mut Ctx) -> Option<(B, Option<usize>)> {
    let col_list: Vec<&Element> = el.kid("Columns").map(|c| c.kids_named("Column").collect()).unwrap_or_default();
    let fmt = ctx.opts.format.clone();
    let sk = skeleton(&format!("Attribute 9 {}", if col_list.is_empty() { "plain" } else { "columns" }), &fmt, &mut ctx.notes)?;
    let mut r = sk.c.clone();
    let name = attr(el, "name").unwrap_or("").to_string();
    put(&mut r, 1, ts(&[attr(el, "id").unwrap_or("")]));
    put(&mut r, 3, super::cells::fs(name.clone()));
    put(&mut r, 4, if el.kid("Title").is_some() { local_block(el.kid("Title")) } else { ts(&["1", "0"]) });
    let tp = type_pattern(el.kid("Type"), ctx, &format!("Реквизит {name}"));
    put(&mut r, 5, tp);
    for (i, tag) in ["View", "Edit"].iter().enumerate() {
        if let Some(rs) = el.kid(tag) {
            if let Some(v) = roles_cell(rs, ctx, &format!("Реквизит {name}.{tag}")) {
                put(&mut r, 6 + i, v);
            }
        }
    }
    let flag = |v: bool| tk(if v { "1" } else { "0" });
    put(&mut r, 10, flag(text(Some(el), "MainAttribute") == "true"));
    put(&mut r, 11, flag(text(Some(el), "SavedData") == "true"));
    put(&mut r, 12, flag(text(Some(el), "FillCheck") == "ShowError"));
    let save = field_list(el.kid("Save"), el, ctx);
    put(&mut r, 9, save);
    let is_list = ctx.dynamic_lists.contains_key(&name);
    let mut has_list_settings = false;
    let ua = if is_list { ts(&["0", "0"]) } else { field_list(el.kid("UseAlways"), el, ctx) };
    put(&mut r, 8, ua);
    for p in &el.children {
        let pt = p.local.as_str();
        let xt = attr(p, "xsi:type");
        if pt == "Settings" && xt == Some("DynamicList") && is_list {
            has_list_settings = true;
            continue;
        }
        if pt == "FunctionalOptions" {
            if let Some(fo) = functional_options_cell(p, ctx, &format!("Реквизит {name}")) {
                put(&mut r, 15, fo);
            }
            continue;
        }
        if pt == "Settings" && xt == Some("v8:TypeDescription") {
            let tp = type_pattern(Some(p), ctx, &format!("Реквизит {name}"));
            put(&mut r, 14, l(vec![tk("0"), tk("1"), super::cells::fs("ElementType"), l(vec![super::cells::fs("#"), tk(TYPE_DESCRIPTION), tp])]));
            continue;
        }
        if pt == "Settings" && xt == Some("mxl:SpreadsheetDocument") {
            let built = {
                let id_of = |n: &str| ctx.opts.ref_id.as_ref().and_then(|f| f(n));
                let type_id = |n: &str| ctx.opts.type_id.as_ref().and_then(|f| f(&format!("cfg:{n}")));
                let opts = crate::to_bin::mxl::MxlBuildOpts {
                    format: if ctx.opts.format == "85" { "85".into() } else { "83".into() },
                    compatibility: ctx.opts.compat.max(0) as u32,
                    version: String::new(),
                    id_of: Some(&id_of),
                    type_id: Some(&type_id),
                };
                crate::to_bin::mxl::spreadsheet_record(p, &opts)
            };
            match built {
                Ok(rec) => put(&mut r, 14, l(vec![tk("0"), tk("1"), super::cells::fs("Moxel"), l(vec![super::cells::fs("#"), tk("e603103e-a318-4edc-a014-b1c6cf94d49f"), rec])])),
                Err(e) => ctx.note(format!("Реквизит {name}.Settings: {e}")),
            }
            continue;
        }
        if pt == "Settings" && settings_of(p, "http://v8.1c.ru/8.3/data/planner", "Planner") {
            match planner_settings(p, ctx) {
                Ok(v) => put(&mut r, 14, l(vec![tk("0"), tk("1"), super::cells::fs("Planner"), v])),
                Err(e) => ctx.note(format!("Реквизит {name}.Settings: {e}")),
            }
            continue;
        }
        if pt == "Settings" && settings_of(p, crate::from_bin::planner::CHART_NS, "Chart") {
            match chart_settings(p, ctx) {
                Ok(v) => put(&mut r, 14, l(vec![tk("0"), tk("1"), super::cells::fs("Chart"), v])),
                Err(e) => ctx.note(format!("Реквизит {name}.Settings: {e}")),
            }
            continue;
        }
        if pt == "Settings" {
            // TODO(port v8-form-build.js): writeFlowchartSettings, the Gantt chart of writeChartSettings
            ctx.note(format!("Реквизит {name}.Settings {} пока не собирается", xt.unwrap_or("")));
            continue;
        }
        if !["Title", "Type", "View", "Edit", "MainAttribute", "SavedData", "FillCheck", "Columns", "Save", "UseAlways"].contains(&pt) {
            ctx.note(format!("Реквизит {name}.{pt} не переводится"));
        }
    }
    let col_rec = |col: &Element, ctx: &mut Ctx| -> Option<B> {
        let cs = skeleton("Column 5", &fmt, &mut ctx.notes)?;
        let mut x = cs.c;
        let cn = attr(col, "name").unwrap_or("").to_string();
        put(&mut x, 1, tk(attr(col, "id").unwrap_or("")));
        put(&mut x, 3, super::cells::fs(cn.clone()));
        put(&mut x, 4, if col.kid("Title").is_some() { local_block(col.kid("Title")) } else { ts(&["1", "0"]) });
        let tp = type_pattern(col.kid("Type"), ctx, &format!("Колонка {name}.{cn}"));
        put(&mut x, 5, tp);
        put(&mut x, 9, tk(if text(Some(col), "FillCheck") == "ShowError" { "1" } else { "0" }));
        for (i, tag) in ["View", "Edit"].iter().enumerate() {
            if let Some(rs) = col.kid(tag) {
                if let Some(v) = roles_cell(rs, ctx, &format!("Колонка {cn}.{tag}")) {
                    put(&mut x, 6 + i, v);
                }
            }
        }
        for p in &col.children {
            if p.local == "FunctionalOptions" {
                if let Some(fo) = functional_options_cell(p, ctx, &format!("Колонка {name}.{cn}")) {
                    put(&mut x, 8, fo);
                }
                continue;
            }
            if !["Title", "Type", "FillCheck", "View", "Edit"].contains(&p.local.as_str()) {
                ctx.note(format!("Колонка {cn}.{} не переводится", p.local));
            }
        }
        Some(x)
    };
    let col_recs: Vec<B> = col_list.iter().filter_map(|c| col_rec(c, ctx)).collect();
    if let Some(cols) = el.kid("Columns") {
        for ac in cols.kids_named("AdditionalColumns") {
            let Some(tp) = data_path_cell(attr(ac, "table").unwrap_or(""), ctx, &format!("Реквизит {name}: AdditionalColumns")) else { continue };
            let acs: Vec<B> = ac.kids_named("Column").filter_map(|c| col_rec(c, ctx)).collect();
            let mut g = vec![tk("0"), tp, tk(acs.len().to_string())];
            g.extend(acs);
            ctx.added_groups.push(B::L(g));
        }
    }
    put(&mut r, 13, tk(col_recs.len().to_string()));
    let tid = r.list().unwrap().get(5).and_then(|tp| {
        let v = tp.list()?;
        if v.len() != 2 {
            return None;
        }
        let a = v[1].list()?;
        (a.first() == Some(&super::cells::fs("#"))).then(|| a.get(1).and_then(|x| x.token()).map(String::from)).flatten()
    });
    if let Some(tid) = &tid {
        for x in &col_recs {
            let cid = x.list().unwrap()[1].token().unwrap_or("").to_string();
            ctx.typed_columns.push((name.clone(), cid, tid.clone()));
        }
        ctx.attr_type_ids.insert(name.clone(), tid.clone());
    }
    let rv = r.list().unwrap();
    let ncols = col_recs.len();
    let mut record: Vec<B> = rv[..14.min(rv.len())].to_vec();
    record.extend(col_recs);
    if rv.len() > 14 {
        record.extend(rv[14..].iter().cloned());
    }
    Some((B::L(record), has_list_settings.then_some(14 + ncols)))
}

fn build_command(el: &Element, ctx: &mut Ctx) -> Option<B> {
    let fmt = ctx.opts.format.clone();
    let k11 = format!("{fmt} Command 11");
    // the purpose of the action (cell 19) and the use of the selected rows (cell 20) only a record of version 11 holds
    let key = if (fmt == "85" || el.kid("SelectedRowsUse").is_some() || el.kid("ActionPurpose").is_some()) && SK.contains_key(&k11) {
        "Command 11"
    } else {
        "Command 9"
    };
    let sk = skeleton(key, &fmt, &mut ctx.notes)?;
    let mut r = sk.c;
    let name = attr(el, "name").unwrap_or("").to_string();
    put(&mut r, 1, l(vec![tk(attr(el, "id").unwrap_or("")), tk(COMMAND)]));
    put(&mut r, 2, super::cells::fs(name.clone()));
    put(&mut r, 3, if el.kid("Title").is_some() { local_block(el.kid("Title")) } else { ts(&["1", "0"]) });
    put(&mut r, 4, if el.kid("ToolTip").is_some() { local_block(el.kid("ToolTip")) } else { ts(&["1", "0"]) });
    if let Some(u) = el.kid("Use") {
        if let Some(rights) = roles_cell(u, ctx, &format!("Команда {name}.Use")) {
            put(&mut r, 5, rights);
        }
    }
    put(&mut r, 8, super::cells::fs(text(Some(el), "Action")));
    put(&mut r, 9, tk(match text(Some(el), "Representation").as_str() {
        "Text" => "0",
        "Picture" => "1",
        "TextPicture" => "2",
        _ => "3",
    }));
    put(&mut r, 10, tk(if text(Some(el), "ModifiesSavedData") == "true" { "1" } else { "0" }));
    let cru = text(Some(el), "CurrentRowUse");
    put(&mut r, 18, tk(if cru == "DontUse" { "1" } else if cru == "Use" { "0" } else { "2" }));
    if r.list().unwrap().len() > 19 {
        put(&mut r, 19, tk(match text(Some(el), "ActionPurpose").as_str() {
            "Create" => "1",
            "Finish" => "2",
            _ => "0",
        }));
    }
    let selected = match text(Some(el), "SelectedRowsUse").as_str() {
        "Use" => Some("1"),
        "DontUse" => Some("2"),
        _ => None,
    };
    let stores = head(&r) == "11" && r.list().unwrap().len() == 21;
    if stores {
        put(&mut r, 20, tk(selected.unwrap_or("0")));
    }
    for p in &el.children {
        let pt = p.local.as_str();
        match pt {
            "FunctionalOptions" => {
                if let Some(fo) = functional_options_cell(p, ctx, &format!("Команда {name}")) {
                    put(&mut r, 12, fo);
                }
            }
            "Picture" => {
                if let Some(pc) = picture_cell(p, &format!("Commands/{name}/"), ctx, &format!("Команда {name}")) {
                    put(&mut r, 7, pc);
                }
            }
            "AssociatedTableElementId" => {
                let v = text(Some(p), "");
                static RAW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+):").unwrap());
                match ctx.all_item_ids.get(&v).cloned().or_else(|| RAW.captures(&v).map(|m| m[1].to_string())) {
                    Some(at) => put(&mut r, 14, tk(at)),
                    None => ctx.note(format!("Команда {name}.AssociatedTableElementId {v}")),
                }
            }
            "Shortcut" => match shortcut_cell(&text(Some(p), "")) {
                Some(sc) => put(&mut r, 6, sc),
                None => ctx.note(format!("Команда {name}.Shortcut {}", text(Some(p), ""))),
            },
            "SelectedRowsUse" if stores && selected.is_some() => {}
            _ => {
                if !["Title", "ToolTip", "Use", "Action", "Representation", "ModifiesSavedData", "CurrentRowUse", "ActionPurpose"].contains(&pt) {
                    ctx.note(format!("Команда {name}.{pt} не переводится"));
                }
            }
        }
    }
    let actions: Vec<&Element> = el.kids_named("Action").collect();
    let len = r.list().unwrap().len();
    if actions.len() == 2 && actions.iter().all(|a| attr(a, "callType").is_none()) && len >= 19 {
        let v = lst_mut(&mut r);
        v[15] = tk("2");
        v[16] = tk("0");
        v.splice(17..17, [super::cells::fs(actions[1].text.clone()), tk("1")]);
    } else if actions.iter().any(|a| attr(a, "callType").is_some()) {
        let first = actions.iter().find(|a| matches!(attr(a, "callType"), Some("Before" | "Override")));
        let after = actions.iter().find(|a| attr(a, "callType") == Some("After"));
        if len < 19 {
            ctx.note(format!("Команда {name}: запись без ячеек присоединения обработчика"));
        } else {
            let v = lst_mut(&mut r);
            v[8] = super::cells::fs(first.map(|f| f.text.clone()).unwrap_or_default());
            v[15] = tk(if after.is_some() { "2" } else { "1" });
            v[16] = tk(if first.is_some_and(|f| attr(f, "callType") == Some("Override")) { "2" } else { "0" });
            if let Some(a) = after {
                v.splice(17..17, [super::cells::fs(a.text.clone()), tk("1")]);
            }
        }
    }
    Some(r)
}

// ---------------------------------------------------------------- условное оформление формы

const SETTINGS_ROOT_83: &str = r#"<Settings xmlns="http://v8.1c.ru/8.1/data-composition-system/settings" xmlns:dcscor="http://v8.1c.ru/8.1/data-composition-system/core" xmlns:style="http://v8.1c.ru/8.1/data/ui/style" xmlns:sys="http://v8.1c.ru/8.1/data/ui/fonts/system" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:v8ui="http://v8.1c.ru/8.1/data/ui" xmlns:web="http://v8.1c.ru/8.1/data/ui/colors/web" xmlns:win="http://v8.1c.ru/8.1/data/ui/colors/windows" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">"#;
const SETTINGS_ROOT_85: &str = r#"<Settings xmlns="http://v8.1c.ru/8.1/data-composition-system/settings" xmlns:dcscor="http://v8.1c.ru/8.1/data-composition-system/core" xmlns:pal="http://v8.1c.ru/8.1/data/ui/colors/palette" xmlns:style="http://v8.1c.ru/8.1/data/ui/style" xmlns:sys="http://v8.1c.ru/8.1/data/ui/fonts/system" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:v8ui="http://v8.1c.ru/8.1/data/ui" xmlns:web="http://v8.1c.ru/8.1/data/ui/colors/web" xmlns:win="http://v8.1c.ru/8.1/data/ui/colors/windows" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">"#;
fn settings_root(fmt: &str) -> &'static str {
    if fmt == "85" { SETTINGS_ROOT_85 } else { SETTINGS_ROOT_83 }
}
pub fn empty_form_settings(fmt: &str, output_parameters: bool) -> B {
    let root = settings_root(fmt);
    let xml = format!(
        "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n{}",
        if output_parameters { format!("{root}\r\n\t<outputParameters/>\r\n</Settings>") } else { format!("{}/>", &root[..root.len() - 1]) }
    );
    b64(xml.as_bytes())
}
fn stored_style_reference(value: &str, ctx: &Ctx) -> String {
    if let Some(n) = value.strip_prefix("style:") {
        if let Some(id) = ctx.opts.style_id.as_ref().and_then(|f| f(n)) {
            return format!("0:{id}");
        }
    }
    value.to_string()
}
/// Блок `<ConditionalAppearance>` на 2 или 3 табуляциях: (отступ, содержимое).
fn find_appearance(xml: &str) -> Option<(String, String)> {
    let mut from = 0;
    while let Some(i) = xml[from..].find("\n\t\t") {
        let at = from + i + 1;
        from = at;
        for indent in ["\t\t\t", "\t\t"] {
            let open = format!("{indent}<ConditionalAppearance>");
            if !xml[at..].starts_with(&open) {
                continue;
            }
            let mut body = at + open.len();
            if xml[body..].starts_with("\r\n") {
                body += 2;
            } else if xml[body..].starts_with('\n') {
                body += 1;
            } else {
                continue;
            }
            let close = format!("\n{indent}</ConditionalAppearance>");
            // ленивое совпадение: первое закрытие (содержимое может быть пустым только с отдельной строкой)
            let mut search = body.saturating_sub(1);
            while let Some(j) = xml[search..].find(&close) {
                let end = search + j;
                if end + 1 > body || end >= body.saturating_sub(1) {
                    let mut content = if end >= body { &xml[body..end] } else { "" };
                    if content.ends_with('\r') {
                        content = &content[..content.len() - 1];
                    }
                    if end >= body {
                        return Some((indent.to_string(), content.to_string()));
                    }
                }
                search = end + 1;
            }
        }
    }
    None
}
fn form_appearance(xml: &str, ctx: &mut Ctx) -> B {
    let fmt = if ctx.opts.format == "85" { "85" } else { "83" };
    let Some((indent, body)) = find_appearance(xml) else {
        // 8.3.27 writes the empty output parameters; 8.3.25 (its ibcmd) and 8.5 an empty root
        return l(vec![tk("0"), tk("0"), empty_form_settings(fmt, fmt == "83" && ctx.opts.release >= 27)]);
    };
    let deeper = &indent[2..];
    static COLOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(xsi:type="v8ui:Color">)(style:[^<]+)<"#).unwrap());
    static FONT_REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"ref="(style:[^"]+)""#).unwrap());
    static PIC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"xsi:type="xr:Picture"/>$"#).unwrap());
    static TP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^(\s*<[\w:]+)( [^>]*?)?xsi:type="(\w+):"#).unwrap());
    static DCS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<(/?)dcsset:").unwrap());
    static FIELD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"xsi:type="dcscor:Field">([^<]*)<"#).unwrap());
    let root = settings_root(fmt);
    let form_head = xml.find("<Form").and_then(|f| xml[f..].find('>').map(|e| &xml[..f + e + 1])).unwrap_or("");
    let lines: Vec<String> = body
        .split('\n')
        .map(|x| x.strip_suffix('\r').unwrap_or(x))
        .map(|line| {
            let mut ln = COLOR
                .replace(line, |c: &regex::Captures| format!("{}{}<", &c[1], stored_style_reference(&c[2], ctx)))
                .into_owned();
            if ln.contains(r#"xsi:type="v8ui:Font""#) && ln.contains(r#"kind="StyleItem""#) {
                ln = FONT_REF.replace(&ln, |c: &regex::Captures| format!("ref=\"{}\"", stored_style_reference(&c[1], ctx))).into_owned();
            }
            if !deeper.is_empty() && ln.starts_with(deeper) {
                ln = ln[deeper.len()..].to_string();
            }
            ln = PIC.replace(&ln, r#"xsi:type="v8ui:Picture"/>"#).into_owned();
            if let Some(tp) = TP.captures(&ln) {
                let pfx = tp[3].to_string();
                let decl_attr = format!(" xmlns:{pfx}=\"");
                if pfx != "dcsset" && !root.contains(&decl_attr) && !ln.contains(&decl_attr) {
                    let re = Regex::new(&format!(r#" xmlns:{}="([^"]*)""#, regex::escape(&pfx))).unwrap();
                    if let Some(d) = re.captures(form_head) {
                        let t1 = tp[1].to_string();
                        ln = format!("{t1}{decl_attr}{}\"{}", &d[1], &ln[t1.len()..]);
                    }
                }
            }
            let ln = ln.strip_prefix("\t\t\t").map(String::from).unwrap_or(ln);
            let ln = DCS.replace_all(&ln, "<$1").replace(r#"xsi:type="dcsset:"#, r#"xsi:type=""#);
            format!("\t\t{ln}")
        })
        .collect();
    let doc = format!(
        "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n{root}\r\n\t<conditionalAppearance>\r\n{}\r\n\t</conditionalAppearance>\r\n{}</Settings>",
        lines.join("\r\n"),
        if fmt == "83" { "\t<outputParameters/>\r\n" } else { "" }
    );
    let mut fields: Vec<String> = Vec::new();
    for line in body.split('\n') {
        if let Some(v) = FIELD.captures(line) {
            if !fields.contains(&v[1].to_string()) {
                fields.push(v[1].to_string());
            }
        }
    }
    let mut out = vec![tk("0"), tk(fields.len().to_string())];
    let was = ctx.quiet;
    ctx.quiet = true;
    for f in fields {
        match data_path_cell(&f, ctx, "") {
            None => out.extend([super::cells::fs(f.clone()), super::cells::fs(String::new()), ts(&["0"]), ts(&["0"])]),
            Some(cells) => {
                let n: usize = head(&cells).parse().unwrap_or(0);
                let via = if n > 1 { l(vec![tk("1"), cells.list().unwrap()[1].clone()]) } else { ts(&["0"]) };
                out.extend([super::cells::fs(f.clone()), super::cells::fs(f), cells, via]);
            }
        }
    }
    ctx.quiet = was;
    out.push(b64(doc.as_bytes()));
    B::L(out)
}

// ---------------------------------------------------------------- свойства отчёта, командный интерфейс

const FORM_EXT: [(&str, &str); 5] =
    [("GroupList", "1"), ("ReportResult", "5"), ("DetailsData", "6"), ("VariantAppearance", "20"), ("CustomSettingsFolder", "23")];
fn form_ext_code(n: &str) -> Option<String> {
    FORM_EXT.iter().find(|(k, _)| *k == n).map(|(_, v)| v.to_string()).or_else(|| {
        rules_of("Form").get(n).and_then(|r| r.get("ext")).and_then(|v| v.as_str().map(String::from).or_else(|| v.as_i64().map(|x| x.to_string())))
    })
}
/// The properties ibcmd 8.3.25 stores for a configuration object's own form: a list form of a dynamic list
/// keeps its group list unset ({1, {"N", 0}}); a catalog's form its use for folders and items and three defaults.
fn object_form_ext_825(form: &Element, props: &[(String, &Element)], owner_kind: &str) -> Option<Vec<B>> {
    let s = super::cells::fs;
    if props.len() == 1 && props[0].0 == "UseForFoldersAndItems" && owner_kind == "Catalog" {
        let code = match text(Some(props[0].1), "") .as_str() {
            "Items" => "0",
            "Folders" => "1",
            "FoldersAndItems" => "2",
            _ => return None,
        };
        return Some(vec![
            tk("0"),
            l(vec![s("#"), tk("59ef2b80-c86b-11d5-a3c1-0050bae0a776"), tk(code)]),
            tk("24"),
            l(vec![s("B"), tk("0")]),
            tk("25"),
            l(vec![s("U")]),
            tk("26"),
            l(vec![s("B"), tk("1")]),
        ]);
    }
    if !props.is_empty() {
        return None;
    }
    let dynamic_main = form.kid("Attributes").is_some_and(|a| {
        a.kids_named("Attribute").any(|x| {
            text(Some(x), "MainAttribute") == "true" && x.kid("Type").is_some_and(|t| t.children.iter().any(|k| k.text.trim().ends_with(":DynamicList")))
        })
    });
    dynamic_main.then(|| vec![tk("1"), l(vec![s("N"), tk("0")])])
}

/// The kind's own properties of an object's form (cell 18): a catalog's use for folders and items, a document's
/// date and posting, then three the platform keeps (24, 25, 26) — none of them for a report or a list.
fn object_form_ext(form: &Element, props: &[(String, &Element)], ver: &str) -> Option<Vec<B>> {
    let s = super::cells::fs;
    let main = form.kid("Attributes")?.kids_named("Attribute").find(|x| text(Some(x), "MainAttribute") == "true")?;
    let ty = main.kid("Type")?.children.iter().map(|k| k.text.trim().to_string()).find(|t| !t.is_empty())?;
    let kind = ty.rsplit(':').next().unwrap_or("").split('.').next().unwrap_or("").to_string();
    let given = |n: &str| props.iter().find(|(k, _)| k == n).map(|(_, e)| text(Some(e), ""));
    if props.iter().any(|(k, _)| !matches!(k.as_str(), "UseForFoldersAndItems" | "AutoTime" | "UsePostingMode" | "RepostOnWrite")) {
        return None;
    }
    let code = |n: &str, v: &str| -> Option<String> {
        let vals = rules_of("Form").get(n)?.get("values")?.as_object()?.clone();
        vals.iter().find(|(_, x)| x.as_str() == Some(v)).map(|(k, _)| k.clone())
    };
    let mut out = Vec::new();
    match kind.as_str() {
        "CatalogObject" | "ChartOfCharacteristicTypesObject" => {
            let v = given("UseForFoldersAndItems").unwrap_or_else(|| "Items".into());
            out.extend([tk("0"), l(vec![s("#"), tk("59ef2b80-c86b-11d5-a3c1-0050bae0a776"), tk(code("UseForFoldersAndItems", &v)?)])]);
        }
        "DocumentObject" => {
            let at = given("AutoTime").unwrap_or_else(|| "CurrentOrLast".into());
            let pm = given("UsePostingMode").unwrap_or_else(|| "Auto".into());
            let rp = given("RepostOnWrite").unwrap_or_else(|| "true".into());
            out.extend([
                tk("2"),
                l(vec![s("#"), tk("adeb08a0-415c-11d6-b9d1-0050bae0a95d"), tk(code("AutoTime", &at)?)]),
                tk("3"),
                l(vec![s("#"), tk("20d89b09-bd04-4304-a8c7-4d07fac6338a"), tk(code("UsePostingMode", &pm)?)]),
                tk("4"),
                l(vec![s("B"), tk(if rp == "true" { "1" } else { "0" })]),
            ]);
        }
        _ => return None,
    }
    out.extend([tk("24"), l(vec![s("B"), tk("0")])]);
    if ver != "55" {
        out.extend([tk("25"), l(vec![s("U")]), tk("26"), l(vec![s("B"), tk("1")])]);
    }
    Some(out)
}

fn form_ext(ver: &str, props: &[(String, &Element)], ctx: &mut Ctx) -> Option<Vec<B>> {
    // TODO(port v8-form-build.js): the configuration's lists (opts.configuration)
    let sk = SK.get(&format!("83 FormExt {ver} 21")).or_else(|| SK.get(&format!("85 FormExt {ver} 21")));
    let Some(sk) = sk else {
        ctx.note(format!("Form: нет записи-образца свойств отчёта {ver}"));
        return None;
    };
    let mut list: Vec<B> = cell(&sk["c"]).list().cloned().unwrap_or_default();
    let at = |list: &[B], code: &str| -> Option<usize> { (0..list.len()).step_by(2).find(|&i| list[i].token() == Some(code)).map(|i| i + 1) };
    static VERSTAMP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"@v=(['"]).*(['"])$"#).unwrap());
    static EXTID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(urn:form:ext:\d+:)[0-9a-f-]{36}").unwrap());
    for v in list.iter_mut() {
        let Some(a) = v.list() else { continue };
        if a.first() != Some(&super::cells::fs("S")) {
            continue;
        }
        let Some(B::S(s)) = a.get(1) else { continue };
        let s = s.clone();
        if s.starts_with("ВнешнийОтчет.") && !ctx.opts.object_name.is_empty() {
            *v = l(vec![super::cells::fs("S"), super::cells::fs(format!("ВнешнийОтчет.{}", ctx.opts.object_name))]);
        } else if s.starts_with("urn:form:ext:") {
            let mut x = s.clone();
            if let Some(c) = VERSTAMP.captures(&s) {
                if c[1] == c[2] {
                    x = format!("{}@v=\"{}\"", &s[..c.get(0).unwrap().start()], "0".repeat(40));
                }
            }
            if !ctx.opts.object_id.is_empty() {
                let oid = ctx.opts.object_id.clone();
                x = EXTID.replace(&x, |c: &regex::Captures| format!("{}{oid}", &c[1])).into_owned();
            }
            *v = l(vec![super::cells::fs("S"), super::cells::fs(x)]);
        }
    }
    for (name, p) in props {
        let v = text(Some(p), "");
        let code = form_ext_code(name).unwrap_or_default();
        let rule = rules_of("Form").get(name.as_str()).cloned();
        let i = at(&list, &code);
        if rule.as_ref().is_some_and(|r| truthy(r.get("bool"))) && (v == "true" || v == "false") {
            let c = l(vec![super::cells::fs("B"), tk(if v == "true" { "1" } else { "0" })]);
            match i {
                Some(i) => list[i] = c,
                None => list.extend([tk(code), c]),
            }
            continue;
        }
        let Some(i) = i else {
            ctx.note(format!("Form.{name}: нет кода {code}"));
            continue;
        };
        if matches!(name.as_str(), "ReportResult" | "DetailsData" | "VariantAppearance") {
            if attr(p, "xsi:type") == Some("xs:decimal") && digits(&v) {
                list[i] = l(vec![super::cells::fs("N"), tk(v)]);
                continue;
            }
            let id = ctx.attr_ids.get(&v).cloned().or_else(|| digits(&v).then(|| v.clone()));
            let Some(id) = id else {
                ctx.note(format!("Form.{name} {v}"));
                continue;
            };
            put(&mut list[i], 2, l(vec![tk("1"), ts(&[&id]), super::cells::fs(String::new())]));
            continue;
        }
        if name == "GroupList" || name == "CustomSettingsFolder" {
            let suffix = format!(":{}", item_uuid());
            let item = ctx.all_item_ids.get(&v).cloned().or_else(|| v.strip_suffix(&suffix).map(String::from));
            match item.filter(|x| digits(x)) {
                Some(it) => list[i] = l(vec![super::cells::fs("N"), tk(it)]),
                None => ctx.note(format!("Form.{name} {v}")),
            }
            continue;
        }
        let key = rule
            .as_ref()
            .and_then(|r| r.get("values"))
            .and_then(|m| m.as_object())
            .and_then(|m| m.iter().find(|(k, x)| x.as_str() == Some(v.as_str()) && *k != "undefined").map(|(k, _)| k.clone()));
        match key {
            Some(k) if list[i].list().is_some_and(|x| x.len() >= 3) => put(&mut list[i], 2, tk(k)),
            _ => ctx.note(format!("Form.{name} {v}")),
        }
    }
    Some(list)
}

fn command_interface_types(t: &str) -> Option<String> {
    super::data::t("CI_TYPES").as_object()?.iter().filter(|(_, v)| v.as_str() == Some(t)).map(|(k, _)| k.clone()).last()
}
fn command_interface_group(g: &str) -> Option<String> {
    super::data::t("CI_GROUPS").as_object()?.iter().filter(|(_, v)| v.as_str() == Some(g)).map(|(k, _)| k.clone()).last()
}
fn command_interface_section(section: Option<&Element>, ctx: &mut Ctx) -> Option<B> {
    let section = section?;
    let mut records = Vec::new();
    let where_ = format!("CommandInterface.{}", section.local);
    static UUID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$").unwrap());
    static INT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-?\d+$").unwrap());
    for (i, item) in section.kids_named("Item").enumerate() {
        let name = text(Some(item), "Command");
        let ty = command_interface_types(&text(Some(item), "Type"));
        let group = text(Some(item), "CommandGroup");
        let mut index = text(Some(item), "Index");
        if index.is_empty() {
            index = "0".into();
        }
        let command = if digits(&name) {
            Some(ts(&[&name]))
        } else {
            ctx.opts.interface_command.as_ref().and_then(|f| f(&name)).or_else(|| command_ref(&name, ctx))
        };
        let group_id = if group.is_empty() {
            None
        } else {
            command_interface_group(&group)
                .or_else(|| ctx.opts.ref_id.as_ref().and_then(|f| f(&group)))
                .or_else(|| UUID.is_match(&group).then(|| group.clone()))
        };
        if command.is_none() || ty.is_none() || (!group.is_empty() && group_id.is_none()) || !INT.is_match(&index) {
            ctx.note(format!("{where_}: {name}"));
            return None;
        }
        let at = text(Some(item), "Attribute");
        let path = if at.is_empty() { Some(ts(&["0"])) } else { data_path_cell(&at, ctx, &format!("{where_}.Attribute")) };
        let vis = match item.kid("Visible") {
            Some(v) => roles_cell(v, ctx, &format!("{where_}.Visible")),
            None => roles_cell(&Element::default(), ctx, &format!("{where_}.Visible")),
        };
        let (Some(path), Some(vis)) = (path, vis) else { return None };
        let dv = if text(Some(item), "DefaultVisible") == "false" { "0" } else { "1" };
        records.push(l(vec![
            tk("3"),
            tk(i.to_string()),
            command.unwrap(),
            path,
            tk(ty.clone().unwrap()),
            match group_id {
                Some(g) => ts(&["0", &g]),
                None => ts(&["0"]),
            },
            tk(index),
            tk(dv),
            vis,
        ]));
    }
    let mut out = vec![tk("0"), tk(records.len().to_string())];
    out.extend(records);
    Some(B::L(out))
}

fn mobile_command_bar_cell(el: &Element, version: &str, ctx: &mut Ctx) -> Option<B> {
    let items: Vec<&Element> = el.kids_named("Item").collect();
    let mut cell = vec![tk(version), tk(items.len().to_string())];
    let suffix = format!(":{}", item_uuid());
    for item in items {
        let value = item.kid("Value");
        let name = text(value, "");
        let id = if name.is_empty() {
            Some("0".to_string())
        } else {
            ctx.all_item_ids.get(&name).cloned().or_else(|| name.strip_suffix(&suffix).map(String::from))
        };
        let pres_kids = item.kid("Presentation").is_some_and(|p| !p.children.is_empty());
        let ok = value.is_some_and(|v| attr(v, "xsi:type") == Some("xs:string"))
            && text(Some(item), "CheckState") == "0"
            && text(Some(item), "Presentation").is_empty()
            && !pres_kids
            && id.as_deref().is_some_and(digits);
        if !ok {
            ctx.note(format!("Form.MobileDeviceCommandBarContent: неизвестный элемент {name}"));
            return None;
        }
        cell.push(super::cells::fs(String::new()));
        cell.push(l(vec![super::cells::fs("N"), tk(id.unwrap())]));
    }
    Some(B::L(cell))
}

pub fn colors85(x: &mut B, keep_legacy_auto_font: bool) {
    static D04: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-4]$").unwrap());
    static D03: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-3]$").unwrap());
    let Some(v) = x.list_mut() else { return };
    for a in v.iter_mut() {
        let Some(al) = a.list() else { continue };
        if al.len() == 3 && al[0].token() == Some("3") && al[1].token().is_some_and(|t| D04.is_match(t)) && al[2].list().is_some() {
            let (k, inner) = (al[1].clone(), al[2].clone());
            *a = l(vec![tk("4"), k.clone(), inner, k]);
            continue;
        }
        if al.first().and_then(|x| x.token()) == Some("7")
            && al.get(1).and_then(|x| x.token()).is_some_and(|t| D03.is_match(t))
            && al.get(2).and_then(|x| x.token()).is_some_and(digits)
            && al.len() >= 5
        {
            let joined = al.iter().map(|x| x.token().unwrap_or("\u{0}").to_string()).collect::<Vec<_>>().join(",");
            if !keep_legacy_auto_font || joined != "7,3,0,0,100" {
                a.list_mut().unwrap()[0] = tk("8");
            }
        }
        colors85(a, keep_legacy_auto_font);
    }
}

// ---------------------------------------------------------------- форма

fn has_main_form_attribute(form: &Element) -> bool {
    form.kid("Attributes").is_some_and(|a| a.kids_named("Attribute").any(|x| text(Some(x), "MainAttribute") == "true"))
}

fn replace_all_eq(x: &mut B, from: &B, to: &B) {
    if x == from {
        *x = to.clone();
        return;
    }
    if let Some(v) = x.list_mut() {
        for y in v {
            replace_all_eq(y, from, to);
        }
    }
}

pub fn build_form(xml: &str, opts: Opts) -> Built {
    static BASE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<(?:[\w.-]+:)?BaseForm[\s/>]").unwrap());
    if !BASE.is_match(xml) {
        return build_one(xml, opts).0;
    }
    // a borrowed form of an extension: its own form, then the flag 1 and the base configuration's form (BaseForm)
    // as a form stream of its own, built from the same names
    let Some((own, base)) = split_base_form(xml) else {
        return Built { tree: None, text: None, notes: vec!["заимствованная форма: исходная форма (BaseForm) не разобрана".into()], copy_paths: vec![], has_main_attribute: false };
    };
    // the base form has no module of its own: the extension's module is the form's
    let mut opts = opts;
    let module = std::mem::take(&mut opts.module);
    let (mut bb, mut opts) = build_one(&base, opts);
    opts.module = module;
    let v854 = opts.v854;
    let (mut b, _) = build_one(&own, opts);
    if v854 {
        // 8.5.4 marks what the form inherits (3 in the third cell): the base form and its items, and the same
        // items in the extension's form; its own items stay 0
        if let (Some(base_t), Some(own_t)) = (bb.tree.as_mut(), b.tree.as_mut()) {
            if let Some(u) = items_uuid(base_t) {
                let mut ids = HashSet::new();
                mark_inherited(base_t, &u, None, &mut ids);
                mark_inherited(own_t, &u, Some(&ids), &mut HashSet::new());
            }
        }
    }
    b.notes.extend(bb.notes.into_iter().map(|n| format!("BaseForm: {n}")));
    let (Some(B::L(mut items)), Some(base_tree)) = (b.tree.take(), bb.tree) else {
        return Built { tree: None, text: None, notes: b.notes, copy_paths: vec![], has_main_attribute: false };
    };
    if items.len() == 10 && items[8] == tk("0") {
        items[8] = tk("1");
        items.insert(9, base_tree);
    } else {
        b.notes.push(format!("заимствованная форма: поток формы из {} частей, исходная форма (BaseForm) не добавлена", items.len()));
    }
    for p in bb.copy_paths {
        if !b.copy_paths.contains(&p) {
            b.copy_paths.push(p);
        }
    }
    let tree = B::L(items);
    b.text = Some(format!("\u{feff}{}", brace(&tree)));
    b.tree = Some(tree);
    b
}

/// The id the items of a form are numbered under: the one of its command bar ({-1, uuid}).
fn items_uuid(tree: &B) -> Option<String> {
    match tree {
        B::L(x) => {
            if let [k, B::T(u)] = x.as_slice() {
                if k == &tk("-1") && u.len() == 36 {
                    return Some(u.clone());
                }
            }
            x.iter().find_map(items_uuid)
        }
        _ => None,
    }
}

/// Sets the inherited mark: the form record's cell 1 and the cell 2 of every item numbered {n, uuid} (all of
/// them in the base form, those the base form has in the extension's form); `seen` collects the numbers.
fn mark_inherited(tree: &mut B, u: &str, only: Option<&HashSet<String>>, seen: &mut HashSet<String>) {
    fn walk(x: &mut B, u: &str, only: Option<&HashSet<String>>, seen: &mut HashSet<String>) {
        let B::L(v) = x else { return };
        let id = match v.get(1) {
            Some(B::L(k)) if k.len() == 2 && k[1] == tk(u) => k[0].token().map(str::to_string),
            _ => None,
        };
        if let Some(id) = id {
            if v.len() > 6 && v[2] == tk("0") && only.map_or(true, |o| o.contains(&id)) {
                v[2] = tk("3");
            }
            seen.insert(id);
        }
        for y in v.iter_mut() {
            walk(y, u, only, seen);
        }
    }
    if let Some(form) = tree.list_mut().and_then(|t| t.get_mut(1)).and_then(|f| f.list_mut()) {
        if form.len() > 1 && form[1] == tk("0") {
            form[1] = tk("3");
        }
    }
    walk(tree, u, only, seen);
}

/// A borrowed form's XML as two forms: its own (without <BaseForm>) and the base one (the <BaseForm> body
/// one tab shallower, under the form's root element with the base form's version).
fn split_base_form(xml: &str) -> Option<(String, String)> {
    let start = xml.find("<BaseForm")?;
    let line_start = xml[..start].rfind('\n').map_or(0, |i| i + 1);
    let open_end = start + xml[start..].find('>')? + 1;
    let close = xml.rfind("</BaseForm>")?;
    let close_end = close + "</BaseForm>".len();
    let after = if xml[close_end..].starts_with("\r\n") { close_end + 2 } else if xml[close_end..].starts_with('\n') { close_end + 1 } else { close_end };
    let own = format!("{}{}", &xml[..line_start], &xml[after..]);
    let version = crate::re!(r#"version="([^"]+)""#).captures(&xml[start..open_end]).map(|c| c[1].to_string());
    let root = xml.find("<Form ")?;
    let root_end = root + xml[root..].find('>')? + 1;
    let mut root_tag = xml[root..root_end].to_string();
    if let Some(v) = version {
        root_tag = crate::re!(r#" version="[^"]*""#).replace(&root_tag, format!(" version=\"{v}\"").as_str()).into_owned();
    }
    let body_start = if xml[open_end..].starts_with("\r\n") { open_end + 2 } else if xml[open_end..].starts_with('\n') { open_end + 1 } else { open_end };
    let close_line = xml[..close].rfind('\n').map_or(0, |i| i + 1);
    let nl = if xml.contains("\r\n") { "\r\n" } else { "\n" };
    let mut base = format!("{}{root_tag}{nl}", &xml[..root]);
    for line in xml[body_start..close_line].split_inclusive('\n') {
        base.push_str(line.strip_prefix('\t').unwrap_or(line));
    }
    base.push_str("</Form>");
    base.push_str(nl);
    Some((own, base))
}

fn build_one<'a>(xml: &str, opts: Opts<'a>) -> (Built, Opts<'a>) {
    let fail = |notes: Vec<String>| Built { tree: None, text: None, notes, copy_paths: vec![], has_main_attribute: false };
    let doc = match parse::parse_with_xmlns(xml.trim_start_matches('\u{feff}')) {
        Ok(d) => d,
        Err(e) => return (fail(vec![format!("не форма: {e}")]), opts),
    };
    let form = if doc.local == "Form" { &doc } else {
        match doc.kid("Form") {
            Some(f) => f,
            None => return (fail(vec!["не форма".into()]), opts),
        }
    };
    let mut ctx = Ctx::new(opts);
    for m in crate::re!(r"[>~]~?([^<>~\s]+\.[^<>~\s.]+)").captures_iter(xml) {
        if m[0].contains('~') {
            ctx.tilde_paths.insert(m[1].to_string());
        }
    }
    let fmt = if ctx.opts.format == "85" { "85".to_string() } else { "83".to_string() };
    static SCHEMA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^2\.(\d+)$").unwrap());
    ctx.source_schema_minor = SCHEMA.captures(attr(form, "version").unwrap_or("")).map(|m| m[1].parse().unwrap()).unwrap_or(f64::INFINITY);
    let has_main = has_main_form_attribute(form);
    ctx.attribute_scope.extend_attrs(&doc.attrs);
    ctx.attribute_scope.extend_attrs(&form.attrs);
    if let Some(ae) = form.kid("Attributes") {
        ctx.attribute_scope.extend_attrs(&ae.attrs);
    }
    let attrs_el = form.kid("Attributes");
    let cmds_el = form.kid("Commands");
    for a in attrs_el.iter().flat_map(|x| x.kids_named("Attribute")) {
        let an = attr(a, "name").unwrap_or("").to_string();
        ctx.attr_ids.insert(an.clone(), attr(a, "id").unwrap_or("").to_string());
        let cl = a.kid("Columns");
        let ty = a.kid("Type");
        let tys: Vec<String> = ty.map(|t| t.kids_named("Type").map(|x| text(Some(x), "")).collect()).unwrap_or_default();
        let path_types: Vec<&Element> =
            ty.map(|t| t.children.iter().filter(|x| matches!(x.local.as_str(), "Type" | "TypeSet" | "TypeId")).collect()).unwrap_or_default();
        if path_types.len() == 1 {
            ctx.attr_types.insert(an.clone(), text(Some(path_types[0]), ""));
        }
        let one = |s: &str| tys.len() == 1 && tys[0] == s;
        if one("v8:ValueListType") {
            ctx.value_lists.insert(an.clone());
        }
        if tys.len() == 1 && text(Some(a), "MainAttribute") == "true" {
            ctx.main_type = Some(tys[0].clone());
            ctx.main_attr = Some(an.clone());
        }
        if one("v8:StandardPeriod") {
            ctx.standard_periods.insert(an.clone());
        }
        if let Some(settings) = a.kid("Settings") {
            if one("cfg:DynamicList") {
                let mut lf = ListFields::default();
                if text(Some(settings), "ManualQuery") == "true" {
                    for f in a.kid("UseAlways").iter().flat_map(|u| u.kids_named("Field")) {
                        let Some(e) = text(Some(f), "").strip_prefix(&format!("{an}.")).map(String::from) else { continue };
                        if let Some(r) = super::lists::std_russian(&e) {
                            lf.std_names.push((r, e));
                        }
                    }
                }
                // a list of the main table (no manual query): its standard fields named in Russian (EDT keeps the
                // name as written, `Список.Период`) are the English ones the platform keeps (`Список.Period`)
                if text(Some(settings), "ManualQuery") != "true" {
                    let kind = text(Some(settings), "MainTable").split('.').next().unwrap_or("").to_string();
                    lf.std_names.extend(crate::from_edt::form_paths::std_names(&kind));
                }
                ctx.dynamic_lists.insert(an.clone(), lf);
                ctx.list_main_kinds.insert(an.clone(), text(Some(settings), "MainTable").split('.').next().unwrap_or("").to_string());
            }
        }
        if tys.len() == 1 && tys[0].ends_with(":SettingsComposer") {
            ctx.composers.insert(an.clone());
        }
        if let Some(cl) = cl {
            let mut m = HashMap::new();
            let mut types = HashMap::new();
            for col in cl.kids_named("Column") {
                let cn = attr(col, "name").unwrap_or("").to_string();
                m.insert(cn.clone(), attr(col, "id").unwrap_or("").to_string());
                if let Some(t) = column_path_type(col) {
                    types.insert(cn, t);
                }
            }
            ctx.column_ids.insert(an.clone(), m);
            ctx.column_types.insert(an.clone(), types);
            for ac in cl.kids_named("AdditionalColumns") {
                let table = attr(ac, "table").unwrap_or("").to_string();
                for col in ac.kids_named("Column") {
                    let cn = attr(col, "name").unwrap_or("").to_string();
                    ctx.added.entry(table.clone()).or_default().insert(cn.clone(), attr(col, "id").unwrap_or("").to_string());
                    let path = format!("{table}.{cn}");
                    if let Some(t) = column_path_type(col) {
                        ctx.added_types.insert(path.clone(), t);
                    }
                    let types: Vec<&Element> = col.kid("Type").map(|t| t.kids_named("Type").collect()).unwrap_or_default();
                    if types.len() == 1 && text(Some(types[0]), "") == "v8:ValueListType" {
                        ctx.added_value_lists.insert(path);
                    }
                }
            }
        }
    }
    for c in cmds_el.iter().flat_map(|x| x.kids_named("Command")) {
        ctx.command_ids.insert(attr(c, "name").unwrap_or("").into(), attr(c, "id").unwrap_or("").into());
    }
    fn walk(el: &Element, ctx: &mut Ctx) {
        for k in &el.children {
            if matches!(k.local.as_str(), "Attributes" | "Commands" | "Parameters") {
                continue;
            }
            if let Some(name) = attr(k, "name") {
                if let Some(id) = attr(k, "id") {
                    ctx.all_item_ids.insert(name.into(), id.into());
                }
                let tag = k.local.as_str();
                if super::data::t("FIELD_COMMANDS").get(tag).is_some()
                    || matches!(tag, "SpreadSheetDocumentField" | "GraphicalSchemaField" | "PDFDocumentField")
                {
                    ctx.item_command_kinds.insert(name.into(), tag.into());
                }
                if k.kid("DataPath").is_some() {
                    ctx.item_paths.insert(name.into(), text(Some(k), "DataPath"));
                }
                if tag == "Table" {
                    ctx.table_paths.insert(name.into(), text(Some(k), "DataPath"));
                }
            }
            walk(k, ctx);
        }
    }
    walk(form, &mut ctx);

    let ver = rule_version("Form").unwrap_or_default();
    let mut notes_tmp = std::mem::take(&mut ctx.notes);
    let sk = skeleton(&format!("Form {ver}"), &fmt, &mut notes_tmp);
    let tsk = skeleton("Tree 10", &fmt, &mut notes_tmp);
    ctx.notes = notes_tmp;
    let (Some(mut sk), Some(tsk)) = (sk, tsk) else { return (fail(ctx.notes), ctx.opts) };
    let mut c = sk.c.clone();
    let mut children: Vec<Child> = Vec::new();
    let mut comps: Vec<(String, B)> = Vec::new();
    let mut ext_props: Vec<(String, &Element)> = Vec::new();
    ctx.raw85 = Vec::new();
    for p in &form.children {
        let t = p.local.as_str();
        if t == "Title" {
            put(&mut c, 10, local_block(Some(p)));
            continue;
        }
        if (t == "CreateButtonsGroupTitle" || t == "CreateButtonsGroupPicture") && ctx.opts.format == "85" {
            continue;
        }
        if t == "AutoCommandBar" {
            if let Some(r) = build_companion(p, "AutoCommandBar", &mut ctx) {
                comps.retain(|(k, _)| k != "AutoCommandBar");
                comps.push(("AutoCommandBar".into(), r));
            }
            continue;
        }
        if t == "Events" {
            let evs: Vec<&Element> = p.kids_named("Event").collect();
            let blk = events_block(&evs, &mut ctx, "Form", None);
            put(&mut c, 19, blk);
            continue;
        }
        if t == "ChildItems" {
            for ch in &p.children {
                if let Some(b) = build_item(ch, &mut ctx) {
                    children.push(b);
                }
            }
            continue;
        }
        if matches!(t, "Attributes" | "Commands" | "Parameters" | "CommandInterface" | "MobileDeviceCommandBarContent") {
            continue;
        }
        if t == "CommandSet" {
            if let Some(fl) = command_set_list(p, &mut ctx, "form", "") {
                put(&mut c, 20, fl);
            }
            continue;
        }
        if form_ext_code(t).is_some() {
            // TODO(port): borrowed/imported defaults (inheritedFormKind, legacyOverlayDefaults) of an extension's form
            ext_props.retain(|(k, _)| k != t);
            ext_props.push((t.to_string(), p));
            continue;
        }
        if ctx.opts.format == "85" && t == "ShowTitle" {
            ctx.raw85.push(("Form".into(), "ShowTitle85".into(), p.clone()));
            continue;
        }
        if !apply_rule(&mut c, "Form", t, p, &mut ctx, false) {
            ctx.note(format!("Form.{t} не переводится"));
        }
    }
    let raws = std::mem::take(&mut ctx.raw85);
    if let Some((mc, msk)) = to85("Form", "Form", &mut c, raws, &mut ctx, form) {
        c = mc;
        sk = msk;
    }
    if ctx.opts.format == "85" && head(&c) == "59" {
        if let Some(ct) = form.kid("CreateButtonsGroupTitle") {
            put(&mut c, 47, local_block(Some(ct)));
        }
        if let Some(cp) = form.kid("CreateButtonsGroupPicture") {
            if let Some(gp) = picture_cell(cp, "", &mut ctx, "Form.CreateButtonsGroupPicture") {
                put(&mut c, 48, gp);
            }
        }
    }
    if let Some(mb) = form.kid("MobileDeviceCommandBarContent") {
        let v = head(&c).to_string();
        if let Some(mc) = mobile_command_bar_cell(mb, &v, &mut ctx) {
            put(&mut c, 45, mc);
        }
    }
    let mut form_rec = assemble(&c, &sk, &children, &comps, None, 4);
    if let Some(fr) = form_rec.as_mut() {
        if ctx.opts.format == "85" {
            let keep = ctx.opts.compat > 0 && ctx.opts.compat < 80300;
            colors85(fr, keep);
        }
        let owner_kind = ctx.opts.object_name.split('.').next().unwrap_or("").to_string();
        let own_form_825 = ctx.opts.format == "83" && ctx.opts.release <= 25 && ctx.opts.object_name.contains('.')
            && !matches!(owner_kind.as_str(), "DataProcessor" | "Report" | "CommonForm");
        if own_form_825 {
            if let Some(ext) = object_form_ext_825(form, &ext_props, &owner_kind) {
                let v = lst_mut(fr);
                v[18] = tk((ext.len() / 2).to_string());
                v.splice(19..19, ext);
                ext_props.clear();
            }
        }
        if !own_form_825 && ctx.opts.object_name.contains('.') {
            let rv = head(&B::L(lst_mut(fr).clone())).to_string();
            if let Some(ext) = object_form_ext(form, &ext_props, &rv) {
                let v = lst_mut(fr);
                v[18] = tk((ext.len() / 2).to_string());
                v.splice(19..19, ext);
                ext_props.clear();
            }
        }
        // a form not of a report: only its group list or settings folder, an item by its id
        if !ext_props.is_empty() && ext_props.iter().all(|(k, _)| k == "GroupList" || k == "CustomSettingsFolder") {
            let suffix = format!(":{}", item_uuid());
            let mut ext = Vec::new();
            for (k, p) in &ext_props {
                let v = text(Some(p), "");
                let item = ctx.all_item_ids.get(&v).cloned().or_else(|| v.strip_suffix(&suffix).map(String::from)).filter(|x| digits(x));
                match item {
                    Some(it) => ext.extend([tk(if k == "GroupList" { "1" } else { "23" }), l(vec![super::cells::fs("N"), tk(it)])]),
                    None => ctx.note(format!("Form.{k} {v}")),
                }
            }
            let v = lst_mut(fr);
            v[18] = tk((ext.len() / 2).to_string());
            v.splice(19..19, ext);
            ext_props.clear();
        }
        if !ext_props.is_empty() {
            if let Some(ext) = form_ext(&ver, &ext_props, &mut ctx) {
                let v = lst_mut(fr);
                v[18] = tk((ext.len() / 2).to_string());
                v.splice(19..19, ext);
            }
        }
    }
    let Some(form_rec) = form_rec else {
        ctx.note("Form: дети некуда поставить");
        return (fail(ctx.notes), ctx.opts);
    };
    let mut tree = tsk.c.clone();
    put(&mut tree, 1, form_rec);
    put(&mut tree, 2, B::S(ctx.opts.module.clone()));
    if let Some(ci) = form.kid("CommandInterface") {
        for (i, n) in ["NavigationPanel", "CommandBar"].iter().enumerate() {
            if let Some(s) = command_interface_section(ci.kid(n), &mut ctx) {
                put(&mut tree, 6 + i, s);
            }
        }
    }
    let mut attrs: Vec<B> = Vec::new();
    let mut pending: Vec<(usize, &Element, usize)> = Vec::new();
    for a in attrs_el.iter().flat_map(|x| x.kids_named("Attribute")) {
        if let Some((rec, idx)) = build_attribute(a, &mut ctx) {
            if let Some(i) = idx {
                pending.push((attrs.len(), a, i));
            }
            attrs.push(rec);
        }
    }
    let lcs = ctx.list_columns.clone();
    for (a, col) in lcs {
        if let Some(tid) = ctx.attr_type_ids.get(&a).cloned() {
            ctx.copy_path(l(vec![ts(&[&col]), tk(tid), ts(&[&col])]));
        }
    }
    let ca = form_appearance(xml, &mut ctx);
    for (k, a, i) in pending {
        let an = attr(a, "name").unwrap_or("").to_string();
        if let Some(bag) = super::lists::dynamic_list_settings(a, a.kids_named("Settings").filter(|x| attr(x, "xsi:type") == Some("DynamicList")).last().unwrap(), &an, &mut ctx) {
            lst_mut(&mut attrs[k])[i] = bag;
        }
    }
    for n in std::mem::take(&mut ctx.nested_list_paths) {
        if let Some(list) = ctx.dynamic_lists.get(&n.list) {
            let mut fixed = n.out.clone();
            nested_prefixes(&mut fixed, list, &n.field, n.pre);
            if fixed != n.out {
                replace_all_eq(&mut tree, &n.out, &fixed);
                // the attributes are not in the tree yet
                ctx.nested_fixups.push((n.out, fixed));
            }
        }
    }
    let mut tail = vec![tk(ctx.added_groups.len().to_string())];
    tail.extend(ctx.added_groups.iter().cloned());
    tail.extend(ca.list().unwrap()[1..].iter().cloned());
    let mut t3 = vec![tk("4"), tk(attrs.len().to_string())];
    t3.extend(attrs);
    t3.extend(tail);
    put(&mut tree, 3, B::L(t3));
    let cmds: Vec<B> = cmds_el.iter().flat_map(|x| x.kids_named("Command")).filter_map(|x| build_command(x, &mut ctx)).collect();
    let mut t5 = vec![tk("0"), tk(cmds.len().to_string())];
    t5.extend(cmds);
    put(&mut tree, 5, B::L(t5));
    let mut params = Vec::new();
    for pe in form.kid("Parameters").iter().flat_map(|x| x.kids_named("Parameter")) {
        let pn = attr(pe, "name").unwrap_or("").to_string();
        for q in &pe.children {
            if q.local != "Type" && q.local != "KeyParameter" {
                ctx.note(format!("Параметр {pn}.{} не переводится", q.local));
            }
        }
        let tp = type_pattern(pe.kid("Type"), &mut ctx, &format!("Параметр {pn}"));
        params.push(l(vec![tk("0"), super::cells::fs(pn), tp, tk(if text(Some(pe), "KeyParameter") == "true" { "1" } else { "0" })]));
    }
    let mut t4 = vec![tk("0"), tk(params.len().to_string())];
    t4.extend(params);
    put(&mut tree, 4, B::L(t4));
    let rc = super::data::t("REPORT_COMPOSER").as_str().unwrap_or("").to_string();
    for a in ctx.report_composers.clone() {
        if let Some(tid) = ctx.attr_type_ids.get(&a).cloned() {
            ctx.copy_path(l(vec![ts(&["0", &rc]), tk(tid), ts(&["0", &rc])]));
        }
    }
    for (a, col, tid) in ctx.typed_columns.clone() {
        if ctx.used_columns.contains(&format!("{a}|{col}")) {
            ctx.copy_paths.push(l(vec![ts(&[&col]), tk(tid), ts(&[&col])]));
        }
    }
    for (from, to) in std::mem::take(&mut ctx.nested_fixups) {
        replace_all_eq(&mut tree, &from, &to);
    }
    if ctx.opts.format == "83" && ctx.opts.release <= 25 {
        items_825(&mut tree);
    }
    let text = format!("\u{feff}{}", brace(&tree));
    (Built { tree: Some(tree), text: Some(text), notes: ctx.notes, copy_paths: ctx.copy_paths, has_main_attribute: has_main }, ctx.opts)
}

/// Текст формы: перевод строки перед каждой вложенной скобкой и перед закрывающей после закрывающей,
/// двоичные данные на отдельных строках.
pub fn brace(v: &B) -> String {
    let mut out = String::new();
    fn w(x: &B, out: &mut String) {
        match x {
            B::B64(b) => {
                // the platform wraps binary data at 64 characters, each line ending CRCRLF
                out.push_str("\r\n{#base64:");
                let bytes = b.as_bytes();
                for (i, line) in bytes.chunks(64).enumerate() {
                    if i > 0 {
                        out.push_str("\r\r\n");
                    }
                    out.push_str(std::str::from_utf8(line).unwrap());
                }
                out.push_str("}\r\n");
            }
            B::S(s) => {
                out.push('"');
                out.push_str(&s.replace('"', "\"\""));
                out.push('"');
            }
            B::T(t) => out.push_str(t),
            B::L(items) => {
                out.push('{');
                for (i, y) in items.iter().enumerate() {
                    if matches!(y, B::T(t) if t == crate::to_bin::brace::HOLE) {
                        continue;
                    }
                    if i > 0 {
                        out.push(',');
                    }
                    if matches!(y, B::L(_)) {
                        out.push_str("\r\n");
                    }
                    w(y, out);
                }
                if matches!(items.last(), Some(B::L(_))) {
                    out.push_str("\r\n");
                }
                out.push('}');
            }
        }
    }
    w(v, &mut out);
    out
}

/// The item records ibcmd 8.3.25 writes older than the learned ones: a usual group's properties in
/// version 29 (fonts in version 3), pages without their last cell, a check box's kind and a button's type
/// also in cell 4.
fn items_825(tree: &mut B) {
    const ITEM: &str = "02023637-7868-4a5f-8576-835a76e0c9ba";
    fn font_3(c: &mut B) {
        if let Some(v) = c.list_mut() {
            if v.len() == 4 && v[0].token() == Some("4") && v[2].list().is_some() {
                v[0] = tk("3");
                v.pop();
            }
        }
    }
    fn walk(v: &mut B) {
        let Some(list) = v.list_mut() else { return };
        let item = list.len() > 20
            && list[1].list().is_some_and(|h| h.len() == 2 && h[1].token() == Some(ITEM));
        if item {
            match list[0].token() {
                Some("22") => {
                    if let Some(g) = list[20].list_mut() {
                        if g.len() == 42 && g[0].token() == Some("38") {
                            g.truncate(29);
                            g[0] = tk("29");
                            font_3(&mut g[9]);
                            font_3(&mut g[23]);
                        } else if g.len() == 4 && g[0].token() == Some("1") && g[1].token() == Some("0") && g[3].token() == Some("0") && g[2].list().is_some() {
                            g.pop();
                        }
                    }
                }
                Some("31") => {
                    // a button's type also in cell 4
                    if list.len() > 46 && list[4].token() == Some("0") && list[46].token().is_some() {
                        list[4] = list[46].clone();
                    }
                }
                Some("37") => {
                    if let Some(c) = list.get_mut(39).and_then(|c| c.list_mut()) {
                        if c.len() > 12 && c[0].token() == Some("11") && c[4].token() == Some("0") {
                            let kind = c[12].clone();
                            c[4] = kind;
                        }
                    }
                }
                _ => {}
            }
        }
        for e in list.iter_mut() {
            walk(e);
        }
    }
    walk(tree);
}
