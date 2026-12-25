//! Элементы формы и команды (перенос v8-form-build.js: buildCompanion, buildItem, listExtra, tableRowActions,
//! eventsAt, standardCommandId, commandRef, commandSetList, shortcutCell, rowPicturePath, borderProp, fieldList,
//! rolesCell, functionalOptionsCell; из v8-form-export: formCommandAliases, isComposerStructureTable, associatedTableAt).
use super::cells::*;
use super::ctx::Ctx;
use super::data::{item_uuid, names, t, KIND};
use super::datapath::*;
use super::events::{event_id, events_block, EVENT_AT_OF};
use super::props::*;
use super::rules::*;
use crate::to_bin::brace::B;
use crate::tree::parse::Element;
use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

pub const COMMAND: &str = "409b9a53-7f7e-4178-86c1-33176c7c7a7a";
pub const TYPE_DESCRIPTION: &str = "f5c65050-3bbb-11d5-b988-0050bae0a95d";
const NIL: &str = "00000000-0000-0000-0000-000000000000";
const ADDITION_TAGS: [&str; 3] = ["SearchStringAddition", "ViewStatusAddition", "SearchControlAddition"];
const ROW_ACTION_PANEL_SUFFIX: &str = "ПанельДействийВыделенныхСтрок";
const ROW_ACTION_BAR_SUFFIX: &str = "ДействияСтроки";
const ROW_ACTION_MENU_SUFFIX: &str = "КонтекстноеМеню";
const ROW_ACTION_TOOLTIP_SUFFIX: &str = "РасширеннаяПодсказка";
const SEARCH_STRING_SUFFIX: &str = "СтрокаПоиска";
const SEARCH_CONTROL_SUFFIX: &str = "УправлениеПоиском";
const LIST_PROPS: [&str; 11] = [
    "AutoRefresh", "AutoRefreshPeriod", "Period", "ChoiceFoldersAndItems", "RestoreCurrentRow", "TopLevelParent", "ShowRoot",
    "AllowRootChoice", "UpdateOnDataChange", "UserSettingsGroup", "AllowGettingCurrentRowURL",
];

fn companion_key(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "ContextMenu" => "ContextMenu",
        "ExtendedTooltip" => "ExtendedTooltip",
        "AutoCommandBar" => "AutoCommandBar",
        "SearchStringAddition" => "Addition0",
        "ViewStatusAddition" => "Addition1",
        "SearchControlAddition" => "Addition2",
        _ => return None,
    })
}
fn class_version(cls: &str) -> Option<&'static str> {
    Some(match cls {
        "77ffcc29-7f2d-4223-b22f-19666e7250ba" => "37",
        "cd5394d0-7dda-4b56-8927-93ccbe967a01" => "22",
        "3d3cb80c-508b-41fa-8a18-680cdf5f1712" => "12",
        _ => return None,
    })
}
fn bwa_cell(n: &str) -> bool {
    matches!(n, "HorizontalLines" | "VerticalLines" | "UseAlternationRowColor")
}
fn l(v: Vec<B>) -> B {
    B::L(v)
}
fn ts(v: &[&str]) -> B {
    B::L(v.iter().map(|x| tk(*x)).collect())
}
fn is_uuid(s: &str) -> bool {
    static R: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$").unwrap());
    R.is_match(s)
}
fn lst(c: &B) -> &Vec<B> {
    c.list().unwrap()
}
fn lst_mut(c: &mut B) -> &mut Vec<B> {
    c.list_mut().unwrap()
}
fn at_mut(c: &mut B, i: usize) -> &mut B {
    let v = lst_mut(c);
    while v.len() <= i {
        v.push(crate::to_bin::brace::hole());
    }
    &mut v[i]
}
fn set_comp(comps: &mut Vec<(String, B)>, k: &str, v: B) {
    match comps.iter_mut().find(|(x, _)| x == k) {
        Some(e) => e.1 = v,
        None => comps.push((k.into(), v)),
    }
}

/// Текст без разметки форматированной строки.
pub fn plain_formatted(s: &str) -> String {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)<<|>>|</>|<(?:b|i|u|s|color|colorstyle|bgcolor|bgcolorstyle|font|fontsize|link|img|vpos|hpos)(?:\s[^<>]*)?>").unwrap()
    });
    R.replace_all(s, |c: &regex::Captures| {
        let m = &c[0];
        if m == "<<" || m == ">>" { m[..1].to_string() } else { String::new() }
    })
    .into_owned()
}
fn plain_block(lb: &B) -> B {
    B::L(
        lst(lb)
            .iter()
            .enumerate()
            .map(|(i, x)| {
                if i < 2 {
                    return x.clone();
                }
                let p = lst(x);
                let s = match &p[1] {
                    B::S(s) => s.clone(),
                    _ => String::new(),
                };
                l(vec![p[0].clone(), B::S(plain_formatted(&s))])
            })
            .collect(),
    )
}

fn invert(v: &Value) -> HashMap<String, String> {
    v.as_object()
        .map(|m| m.iter().filter_map(|(k, x)| x.as_str().map(|x| (x.to_string(), k.clone()))).collect())
        .unwrap_or_default()
}

/// `<Border>`: линия или ссылка на стиль.
pub fn border_prop(c: &mut B, tag: &str, el: &Element, ctx: &mut Ctx) {
    let bp: Vec<usize> = path_of(&t("BORDER_PATHS")[tag]);
    let styles = invert(t("BORDER_STYLES"));
    let has_b = get_at(c, &bp).is_some_and(|b| b.list().is_some());
    let rf = attr(el, "ref").unwrap_or("");
    if has_b && rf == "0" {
        set_at(c, &bp, l(vec![tk("3"), tk("1"), ts(&["0"]), tk("0"), tk("0"), tk("0")]));
        return;
    }
    if has_b {
        if let Some(name) = rf.strip_prefix("style:") {
            let code = invert(t("BORDER_REFS")).get(name).cloned();
            let id = if code.is_none() { style_id(name, ctx) } else { None };
            if code.is_some() || id.is_some() {
                let inner = match id {
                    Some(id) => ts(&["0", &id]),
                    None => ts(&[&code.unwrap()]),
                };
                set_at(c, &bp, l(vec![tk("3"), tk("1"), inner, tk("0"), tk("0"), tk("0")]));
                return;
            }
        }
    }
    let st = styles.get(&text(Some(el), "style")).cloned();
    let width = attr(el, "width").unwrap_or("");
    if !has_b || st.is_none() || width.is_empty() || !width.bytes().all(|b| b.is_ascii_digit()) {
        ctx.note(format!("{tag}.Border"));
        return;
    }
    let b = get_at_mut(c, &bp).unwrap();
    let v = lst_mut(b);
    v[1] = tk("0");
    v[3] = tk(st.unwrap());
    v[4] = tk(width);
}
fn style_id(name: &str, ctx: &Ctx) -> Option<String> {
    if crate::re!(r"^[0-9a-f-]{36}$").is_match(name) {
        return Some(name.into());
    }
    ctx.opts.style_id.as_ref().and_then(|f| f(name))
}
pub fn get_at_mut<'a>(c: &'a mut B, path: &[usize]) -> Option<&'a mut B> {
    let mut a = c;
    for &i in path {
        a = a.list_mut()?.get_mut(i)?;
    }
    Some(a)
}

// ---------------------------------------------------------------- события

fn is_events(x: &B) -> bool {
    static EV: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{8}-[0-9a-f-]{27}$").unwrap());
    let Some(v) = x.list() else { return false };
    if v.len() < 3 {
        return false;
    }
    let Some(n) = v[0].token().filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) else { return false };
    let n: usize = n.parse().unwrap();
    if v.get(1 + 2 * n).and_then(|x| x.token()) != Some("1") || v.get(2 + 2 * n).and_then(|x| x.token()) != Some("0") {
        return false;
    }
    (0..n).all(|j| v[1 + 2 * j].token().is_some_and(|u| EV.is_match(u)) && matches!(v[2 + 2 * j], B::S(_)))
}
/// Блок событий: первый {n, (событие, обработчик)×n, 1, 0, …} в ширину вне записей.
pub fn events_at(c: &B) -> Option<Vec<usize>> {
    let mut queue: Vec<(&B, Vec<usize>)> = vec![(c, vec![])];
    for depth in 0..3 {
        let mut next = Vec::new();
        for (a, p) in &queue {
            let Some(v) = a.list() else { continue };
            for (i, x) in v.iter().enumerate().skip(if depth > 0 { 0 } else { 2 }) {
                if x.list().is_none() || is_record(x) {
                    continue;
                }
                let mut pp = p.clone();
                pp.push(i);
                if is_events(x) {
                    return Some(pp);
                }
                next.push((x, pp));
            }
        }
        queue = next;
    }
    None
}

// ---------------------------------------------------------------- спутники и элементы

pub fn build_companion(el: &Element, tag: &str, ctx: &mut Ctx) -> Option<B> {
    let key = companion_key(tag)?;
    let ver = rule_version(tag).or_else(|| rule_version(key)).unwrap_or_default();
    let fmt = ctx.opts.format.clone();
    let mut sk = skeleton(&format!("{key} {ver}"), &fmt, &mut ctx.notes)?;
    let mut c = sk.c.clone();
    let id = attr(el, "id").unwrap_or("").to_string();
    let name = attr(el, "name").unwrap_or("").to_string();
    *at_mut(&mut c, 1) = l(vec![tk(id), tk(item_uuid())]);
    *at_mut(&mut c, 6) = super::cells::fs(name.clone());
    let addition = ADDITION_TAGS.contains(&tag);
    if !addition {
        display_importance(&mut c, tag, el);
    }
    let mut comps: Vec<(String, B)> = Vec::new();
    let mut children: Vec<Child> = Vec::new();
    let mut uv: Option<B> = None;
    for p in &el.children {
        let pt = p.local.as_str();
        if pt == "UserVisible" {
            uv = build_user_visible(p, tag, ctx);
            continue;
        }
        if pt == "ChildItems" {
            for ch in &p.children {
                if let Some(b) = build_item(ch, ctx) {
                    children.push(b);
                }
            }
            continue;
        }
        if pt == "ContextMenu" || pt == "ExtendedTooltip" {
            if virtual_companion(p, el, false) {
                continue;
            }
            if let Some(r) = build_companion(p, pt, ctx) {
                set_comp(&mut comps, pt, r);
            }
            continue;
        }
        if pt == "Events" && tag == "ExtendedTooltip" {
            let at = sk.events.clone().or_else(|| events_at(&c));
            let evs: Vec<&Element> = p.kids_named("Event").collect();
            let blk = events_block(&evs, ctx, tag, Some(tag));
            if at.is_none() || !set_at(&mut c, at.as_ref().unwrap(), blk) {
                ctx.note(format!("{tag}.Events: нет места"));
            }
            continue;
        }
        if pt == "AdditionSource" {
            let item = text(Some(p), "Item");
            let mut src_id = ctx.all_item_ids.get(&item).cloned();
            static RAW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+:").unwrap());
            if src_id.is_none() && RAW.is_match(&item) && item.ends_with(&format!(":{}", item_uuid())) {
                src_id = item.split(':').next().map(String::from);
            }
            if let Some(slot) = addition_source_slot(&c) {
                match src_id {
                    Some(s) => {
                        let k = lst(&c)[5].clone();
                        lst_mut(&mut c)[slot] = l(vec![tk(s), k]);
                    }
                    None => ctx.note(format!("{tag}.AdditionSource {item}")),
                }
            }
            continue;
        }
        if pt == "Title" && tag == "ExtendedTooltip" {
            if lst(&c).get(22).and_then(|x| x.list()).is_none() {
                ctx.note(format!("{tag}.Title"));
                continue;
            }
            let tb = local_block(Some(p));
            let tf = attr(p, "formatted") == Some("true");
            lst_mut(&mut c)[22] = l(vec![tk("1"), tb.clone(), tk(if tf { "1" } else { "0" })]);
            if lst(&c).get(7).and_then(|x| x.list()).is_some() {
                lst_mut(&mut c)[7] = if tf { plain_block(&tb) } else { tb };
            }
            continue;
        }
        if pt == "Title" && addition {
            *at_mut(&mut c, 7) = local_block(Some(p));
            continue;
        }
        if pt == "Border" && t("BORDER_PATHS").get(tag).is_some() {
            border_prop(&mut c, tag, p, ctx);
            continue;
        }
        if color_prop(&mut c, tag, pt, p, ctx) {
            continue;
        }
        if !apply_rule(&mut c, tag, pt, p, ctx, false) {
            ctx.note(format!("{tag}.{pt} не переводится"));
        }
    }
    if addition && !el.children.iter().any(|p| p.local == "AdditionSource") {
        if let Some(slot) = addition_source_slot(&c) {
            lst_mut(&mut c)[slot] = ts(&["-1", "-1"]);
        }
    }
    if ctx.opts.format == "85" && head(&c) == "5" && addition {
        lst_mut(&mut c)[0] = tk("6");
        lst_mut(&mut c).push(super::cells::fs(String::new()));
    }
    if tag == "SearchControlAddition" && !children.is_empty() && sk.items < 0 {
        if let Some(sa) = addition_source_slot(&c) {
            if lst(&c).get(sa + 1).and_then(|x| x.token()) == Some("0") {
                sk.items = (sa + 1) as i64;
            }
        }
    }
    let record = assemble(&c, &sk, &children, &comps, uv, 4);
    let Some(mut record) = record else {
        ctx.note(format!("{tag} {name}: нет места дочерним элементам"));
        return None;
    };
    if addition && attr(el, "DisplayImportance").is_some() {
        display_importance(&mut record, tag, el);
    }
    Some(record)
}

/// Ячейка источника дополнения: {id, вид} ближе к концу записи.
pub fn addition_source_slot(c: &B) -> Option<usize> {
    let v = lst(c);
    let k5 = v.get(5);
    (7..v.len()).rev().find(|&i| {
        v[i].list().is_some_and(|s| {
            s.len() == 2
                && ((s[0].token().is_some_and(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit())) && Some(&s[1]) == k5)
                    || (s[0].token() == Some("-1") && s[1].token() == Some("-1")))
        })
    })
}
fn associated_table_at(tag: &str, block: &B) -> Option<usize> {
    let h = block.list()?.first()?.token()?;
    match (tag, h) {
        ("UsualGroup", "28" | "29" | "38") => Some(26),
        ("Pages", "4") => Some(4),
        _ => None,
    }
}
fn picture_color_mirror(tag: &str) -> Option<Vec<usize>> {
    t("PICTURE_COLOR_MIRROR").get(tag).map(path_of)
}

pub fn build_item(el: &Element, ctx: &mut Ctx) -> Option<Child> {
    let tag0 = el.local.as_str();
    let tag = match tag0 {
        "LableField" => "LabelField",
        "LableDecoration" => "LabelDecoration",
        x => x,
    };
    let Some(k) = KIND.get(tag) else {
        ctx.note(format!("элемент {tag} не переводится"));
        return None;
    };
    let cls = k.cls.clone();
    let id = attr(el, "id").unwrap_or("").to_string();
    let name = attr(el, "name").unwrap_or("").to_string();
    let representable = tag == "RepresentableDocumentField";
    if representable && !ctx.opts.v854 {
        ctx.note(format!("{tag} требует формат 2.22"));
        return None;
    }
    if ADDITION_TAGS.contains(&tag) || tag == "ContextMenu" || tag == "AutoCommandBar" {
        let a = build_companion(el, tag, ctx)?;
        ctx.item_ids.insert(name, id);
        return Some(Child { cls, rec: a });
    }
    let ver = if representable { Some("48".to_string()) } else { rule_version(tag).or_else(|| class_version(&cls).map(String::from)) };
    let fmt = ctx.opts.format.clone();
    let mut sk = skeleton(&format!("{tag} {}", ver.unwrap_or_default()), &fmt, &mut ctx.notes)?;
    let mut c = sk.c.clone();
    let name_at = if matches!(lst(&c).get(5), Some(B::S(_))) { 5 } else { 6 };
    let mut uv: Option<B> = None;
    if tag == "GeographicalSchemaField" {
        if let Some(b39) = lst_mut(&mut c).get_mut(39).and_then(|x| x.list_mut()) {
            if b39.first().and_then(|x| x.token()) == Some("2") && b39.get(7).and_then(|x| x.list()).is_none() {
                while b39.len() <= 7 {
                    b39.push(crate::to_bin::brace::hole());
                }
                b39[7] = l(vec![tk("3"), tk("4"), ts(&["0"])]);
            }
        }
    }
    let pcm = if ctx.opts.format == "85" { picture_color_mirror(tag) } else { None };
    clear_command_source(&mut c, tag);
    clear_choice_links(&mut c);
    display_importance(&mut c, tag, el);
    let field_cls = cls == "77ffcc29-7f2d-4223-b22f-19666e7250ba";
    if (field_cls || tag == "Table") && lst(&c).get(11).and_then(|x| x.list()).is_some_and(|x| x.first().and_then(|y| y.token()) != Some("0")) {
        lst_mut(&mut c)[11] = ts(&["0"]);
    }
    if tag == "Button" {
        *at_mut(&mut c, 8) = ts(&["0"]);
        *at_mut(&mut c, 9) = ts(&["0"]);
    }
    if let Some(b39) = lst_mut(&mut c).get_mut(39).and_then(|x| x.list_mut()) {
        if let Some(b1) = b39.get(1).and_then(|x| x.list()) {
            if b1.first().and_then(|x| x.token()) == Some("3") && b1.get(1).and_then(|x| x.token()).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
                b39[1] = ts(&["3", "0"]);
            }
        }
    }
    *at_mut(&mut c, 1) = l(vec![tk(id.clone()), tk(item_uuid())]);
    *at_mut(&mut c, name_at) = super::cells::fs(name.clone());
    ctx.item_ids.insert(name.clone(), id.clone());
    let mut comps: Vec<(String, B)> = Vec::new();
    let mut children: Vec<Child> = Vec::new();
    let outer_raw = std::mem::take(&mut ctx.raw85);
    let mut table_extra: Vec<(i64, B)> = Vec::new();
    let mut list_props: Vec<(String, &Element)> = Vec::new();
    let own = format!("{tag} {name}");
    for p in &el.children {
        let pt = p.local.as_str();
        if pt == "ChildItems" {
            for ch in &p.children {
                if let Some(b) = build_item(ch, ctx) {
                    children.push(b);
                }
            }
            continue;
        }
        if let Some(ck) = companion_key(pt) {
            if virtual_companion(p, el, false) {
                continue;
            }
            if let Some(r) = build_companion(p, pt, ctx) {
                set_comp(&mut comps, if ADDITION_TAGS.contains(&pt) { ck } else { pt }, r);
            }
            continue;
        }
        if pt == "Table" && tag == "GanttChartField" {
            match build_item(p, ctx) {
                Some(gt) => set_comp(&mut comps, "companion?", gt.rec),
                None => ctx.note(format!("GanttChartField.Table {}", attr(p, "name").unwrap_or(""))),
            }
            continue;
        }
        if pt == "DataPath" {
            if let Some(dp) = data_path_cell(&text(Some(p), ""), ctx, &own) {
                *at_mut(&mut c, if tag == "Button" { 9 } else { 11 }) = dp;
            }
            continue;
        }
        if pt == "TitleDataPath" {
            if let Some(at) = t("TITLE_PATH_AT").get(tag).and_then(|v| v.as_u64()) {
                if let Some(tp) = data_path_cell(&text(Some(p), ""), ctx, &format!("{own}.TitleDataPath")) {
                    set_at(&mut c, &[20, at as usize], tp);
                }
                continue;
            }
        }
        if pt == "HeaderDataPath" && tag == "ColumnGroup" {
            if let Some(hp) = data_path_cell(&text(Some(p), ""), ctx, &format!("{own}.HeaderDataPath")) {
                set_at(&mut c, &[20, 7], hp);
            }
            continue;
        }
        if pt == "AssociatedTableElementId" && (tag == "UsualGroup" || tag == "Pages") {
            continue;
        }
        if pt == "Shortcut" {
            if let Some(sa) = t("SHORTCUT_AT").get(tag).and_then(|v| v.as_u64()).map(|v| v as usize) {
                if lst(&c).get(sa).and_then(|x| x.list()).is_some() {
                    match shortcut_cell(&text(Some(p), "")) {
                        Some(s) => lst_mut(&mut c)[sa] = s,
                        None => ctx.note(format!("{tag}.Shortcut {}", text(Some(p), ""))),
                    }
                    continue;
                }
            }
            if tag == "Table" && (head(&c) == "73" || head(&c) == "55") && lst(&c).get(51).and_then(|x| x.list()).is_some() {
                match shortcut_cell(&text(Some(p), "")) {
                    Some(s) => lst_mut(&mut c)[51] = s,
                    None => ctx.note(format!("{tag}.Shortcut {}", text(Some(p), ""))),
                }
                continue;
            }
        }
        if pt == "UserVisible" {
            uv = build_user_visible(p, tag, ctx);
            continue;
        }
        if pt == "FooterDataPath" {
            if let Some(fp) = data_path_cell(&text(Some(p), ""), ctx, &own) {
                *at_mut(&mut c, 12) = fp;
            }
            continue;
        }
        if tag == "InputField" {
            if let Some(mv) = t("MULTIPLE_VALUE_PATHS").get(pt).and_then(|v| v.as_u64()) {
                let where_ = format!("{own}.{pt}");
                let parent = data_path_cell(&text(Some(el), "DataPath"), ctx, &where_);
                let full = data_path_cell(&text(Some(p), ""), ctx, &where_);
                let (Some(parent), Some(full)) = (parent, full) else { continue };
                let pn: usize = head(&parent).parse().unwrap_or(0);
                let fnn: usize = head(&full).parse().unwrap_or(0);
                let (pl, fl) = (lst(&parent), lst(&full));
                if fnn <= pn || pl[1..].iter().enumerate().any(|(i, st)| ser(st) != ser_opt(fl.get(i + 1))) {
                    ctx.note(format!("{where_}: путь вне DataPath поля"));
                    continue;
                }
                let slot = [39, 62, mv as usize];
                if ensure_parent(&mut c, &slot, t("MULTIPLE_VALUES_DEFAULT").as_str().unwrap_or("")) {
                    let mut v = vec![tk((fnn - pn).to_string())];
                    v.extend(fl[pn + 1..].iter().cloned());
                    set_at(&mut c, &slot, B::L(v));
                } else {
                    ctx.note(format!("{where_}: нет блока множественных значений"));
                }
                continue;
            }
        }
        if pt == "RowPictureDataPath" && tag == "Table" {
            match row_picture_path(&text(Some(p), ""), &text(Some(el), "DataPath"), ctx) {
                Some(rp) => *at_mut(&mut c, 43) = rp,
                None => ctx.note(format!("Table.RowPictureDataPath {}", text(Some(p), ""))),
            }
            continue;
        }
        if pt == "Events" {
            let at = if tag == "PlannerField" { Some(vec![39, 7]) } else { sk.events.clone().or_else(|| events_at(&c)) };
            let Some(at) = at else {
                ctx.note(format!("{tag}.Events: нет места"));
                continue;
            };
            let mut groups: Vec<(Vec<usize>, Vec<&Element>)> = Vec::new();
            for e in p.kids_named("Event") {
                let en = attr(e, "name").unwrap_or("");
                let u = if crate::re!(r"^[0-9a-f-]{36}$").is_match(en) { Some(en.to_string()) } else { event_id(en, tag, ctx) };
                let local = u.as_ref().and_then(|u| {
                    sk.event_at.get(u).cloned().or_else(|| if sk.event_ids.contains(u) { sk.events.clone() } else { None })
                });
                let raw_sheet = tag == "SpreadSheetDocumentField" && en == "b7646583-04d3-4905-8f04-8985914bd1b7";
                let raw_planner = tag == "PlannerField" && super::events::kind_event_ids("PlannerField").iter().any(|(n, id)| n == "InsideDragCheck" && id == en);
                let path = if raw_sheet || raw_planner {
                    vec![40]
                } else {
                    local
                        .or_else(|| u.as_ref().and_then(|u| EVENT_AT_OF.get(tag).and_then(|m| m.get(u)).cloned()))
                        .unwrap_or_else(|| at.clone())
                };
                match groups.iter_mut().find(|(k, _)| *k == path) {
                    Some(g) => g.1.push(e),
                    None => groups.push((path, vec![e])),
                }
            }
            for (path, kids) in groups {
                let blk = events_block(&kids, ctx, tag, Some(tag));
                set_at(&mut c, &path, blk);
            }
            continue;
        }
        if pt == "Type" && tag == "Button" {
            let bt = match text(Some(p), "").as_str() {
                "CommandBarButton" => Some("0"),
                "UsualButton" => Some("1"),
                "Hyperlink" => Some("2"),
                "CommandBarHyperlink" => Some("3"),
                _ => None,
            };
            match bt {
                Some(b) => *at_mut(&mut c, 45) = tk(b),
                None => ctx.note(format!("Button.Type {}", text(Some(p), ""))),
            }
            continue;
        }
        if tag == "Button" && pt == "Parameter" && attr(p, "xsi:type") == Some("v8:TypeDescription") {
            let tp = type_pattern(Some(p), ctx, "Button.Parameter");
            *at_mut(&mut c, 32) = l(vec![super::cells::fs("#"), tk(TYPE_DESCRIPTION), tp]);
            continue;
        }
        if tag == "Button" && pt == "Parameter" && attr(p, "xsi:type") == Some("xr:MDObjectRef") {
            let v = text(Some(p), "");
            let r = ctx.opts.ref_id.as_ref().and_then(|f| f(&v)).or_else(|| is_uuid(&v).then(|| v.clone()));
            match r {
                Some(r) => *at_mut(&mut c, 32) = l(vec![super::cells::fs("#"), tk(t("BUTTON_PARAMETER_TYPE").as_str().unwrap_or("")), tk(r)]),
                None => ctx.note(format!("Button.Parameter: {v}")),
            }
            continue;
        }
        if pt == "RowFilter" && tag == "Table" && attr(p, "xsi:nil") == Some("true") {
            table_extra.push((13, l(vec![super::cells::fs("U")])));
            continue;
        }
        if tag == "Table" && pt == "ViewMode" {
            let v = text(Some(p), "");
            let mode = t("TABLE_VIEW_MODES").as_object().and_then(|m| m.iter().find(|(_, x)| x.as_str() == Some(v.as_str())).map(|(k, _)| k.clone()));
            match mode {
                Some(m) => table_extra.push((3, l(vec![super::cells::fs("#"), tk(t("TABLE_VIEW_MODE_TYPE").as_str().unwrap_or("")), tk(m)]))),
                None => ctx.note(format!("Table.ViewMode {v}")),
            }
            continue;
        }
        if tag == "Table" && pt == "SettingsNamedItemDetailedRepresentation" {
            let d = text(Some(p), "");
            if d == "true" || d == "false" {
                table_extra.push((4, l(vec![super::cells::fs("B"), tk(if d == "true" { "1" } else { "0" })])));
            } else {
                ctx.note(format!("Table.SettingsNamedItemDetailedRepresentation {d}"));
            }
            continue;
        }
        if tag == "Table" && pt == "ComplexSettingsViewMode" && ctx.opts.format == "85" && text(Some(p), "") == "Show" && text(Some(el), "DataPath").ends_with(".UserSettings") {
            continue;
        }
        if tag == "Table" && LIST_PROPS.contains(&pt) {
            list_props.retain(|(n, _)| n != pt);
            list_props.push((pt.to_string(), p));
            continue;
        }
        if pt == "Title" && (tag == "LabelDecoration" || tag == "PictureDecoration") {
            let lb = local_block(Some(p));
            let f = attr(p, "formatted") == Some("true");
            *at_mut(&mut c, 7) = if f { plain_block(&lb) } else { lb.clone() };
            *at_mut(&mut c, 22) = l(vec![tk("1"), lb, tk(if f { "1" } else { "0" })]);
            continue;
        }
        if pt == "CommandName" {
            match command_ref(&text(Some(p), ""), ctx) {
                Some(cmd) => *at_mut(&mut c, 8) = cmd,
                None => ctx.note(format!("{tag}.CommandName {}", text(Some(p), ""))),
            }
            continue;
        }
        if pt == "PictureColor" && pcm.is_some() {
            continue;
        }
        if color_prop(&mut c, tag, pt, p, ctx) {
            continue;
        }
        if pt == "ChoiceParameters" {
            choice_params_prop(&mut c, tag, p, ctx, &own);
            continue;
        }
        if pt == "ChoiceForm" && tag == "InputField" {
            let fname = text(Some(p), "");
            let fid = if fname.is_empty() {
                Some(NIL.to_string())
            } else if is_uuid(&fname) {
                Some(fname.clone())
            } else {
                ctx.opts.ref_id.as_ref().and_then(|f| f(&fname))
            };
            if fid.is_none() || !set_at(&mut c, &[39, 25], tk(fid.unwrap())) {
                ctx.note(format!("{tag}.ChoiceForm {fname}"));
            }
            continue;
        }
        if pt == "ChoiceParameterLinks" || pt == "TypeLink" {
            choice_links_prop(&mut c, tag, p, ctx, &own);
            continue;
        }
        if pt == "CommandSource" {
            command_source_prop(&mut c, tag, &text(Some(p), ""), ctx);
            continue;
        }
        if pt == "Border" && tag == "HTMLDocumentField" {
            continue;
        }
        if pt == "Border" && t("BORDER_PATHS").get(tag).is_some() {
            border_prop(&mut c, tag, p, ctx);
            continue;
        }
        if pt == "ChoiceList" && lst(&c).get(39).and_then(|x| x.list()).is_some() {
            if let Some(cl) = choice_list_cell(p, ctx, tag, &name) {
                lst_mut(&mut c)[39].list_mut().unwrap()[1] = cl;
            }
            continue;
        }
        if (pt == "MinValue" || pt == "MaxValue") && tag == "InputField" && lst(&c).get(39).and_then(|x| x.list()).is_some() {
            match typed_literal(Some(p)) {
                Some(mv) => {
                    let b = lst_mut(&mut c)[39].list_mut().unwrap();
                    let i = if pt == "MinValue" { 16 } else { 17 };
                    while b.len() <= i {
                        b.push(crate::to_bin::brace::hole());
                    }
                    b[i] = mv;
                }
                None => ctx.note(format!("{tag}.{pt} {}", attr(p, "xsi:type").unwrap_or("undefined"))),
            }
            continue;
        }
        if pt == "CommandSet" && tag == "Table" {
            if let Some(tl) = command_set_list(p, ctx, "table", &text(Some(el), "DataPath")) {
                *at_mut(&mut c, 56) = tl;
            }
            continue;
        }
        let b39_len = lst(&c).get(39).and_then(|x| x.list()).map(|x| x.len());
        let b39_head = lst(&c).get(39).and_then(|x| x.list()).and_then(|x| x.first()).and_then(|x| x.token()).map(String::from);
        if tag == "SpreadSheetDocumentField" {
            let v = text(Some(p), "");
            let set39 = |c: &mut B, i: usize, x: &str| lst_mut(c)[39].list_mut().unwrap()[i] = tk(x);
            if pt == "SelectionShowMode" && b39_len.is_some_and(|n| n > 30) {
                let m = match v.as_str() {
                    "WhenActive" => Some("0"),
                    "Always" => Some("1"),
                    "DontShow" => Some("2"),
                    "WhenMultipleCellsSelected" => Some("3"),
                    "WhenMultipleCellsSelectedWhenActive" => Some("4"),
                    _ => None,
                };
                match m {
                    Some(m) => {
                        set39(&mut c, 30, m);
                        set39(&mut c, 11, if m == "0" { "0" } else { "1" });
                    }
                    None => ctx.note(format!("{tag}.SelectionShowMode {v}")),
                }
                continue;
            }
            if (pt == "VerticalScrollBar" || pt == "HorizontalScrollBar")
                && b39_len.is_some_and(|n| n > 29)
                && matches!(b39_head.as_deref(), Some("13" | "15"))
            {
                let vert = pt == "VerticalScrollBar";
                match v.as_str() {
                    "false" | "true" => {
                        let sb = if v == "true" { "1" } else { "0" };
                        set39(&mut c, if vert { 28 } else { 29 }, sb);
                        set39(&mut c, if vert { 7 } else { 8 }, sb);
                    }
                    _ => ctx.note(format!("{tag}.{pt} {v}")),
                }
                continue;
            }
            if pt == "DrawingSelectionShowMode" && b39_len.is_some_and(|n| n > 31) {
                match v.as_str() {
                    "Auto" => set39(&mut c, 31, "2"),
                    "Show" => set39(&mut c, 31, "0"),
                    "DontShow" => set39(&mut c, 31, "1"),
                    _ => ctx.note(format!("{tag}.DrawingSelectionShowMode {v}")),
                }
                continue;
            }
            if pt == "ShowGroups" && matches!(b39_head.as_deref(), Some("13" | "15")) {
                if v == "false" {
                    set39(&mut c, 14, "0");
                } else if v != "true" {
                    ctx.note(format!("{tag}.ShowGroups {v}"));
                }
                continue;
            }
            if pt == "PointerType" && b39_len.is_some_and(|n| n > 27) {
                if v == "Regular" {
                    set39(&mut c, 27, "1");
                } else {
                    ctx.note(format!("{tag}.PointerType {v}"));
                }
                continue;
            }
        }
        if pt == "CommandSet" && t("FIELD_COMMAND_SET_TAGS").as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some(tag))) {
            if let Some(ex) = command_set_list(p, ctx, tag, "") {
                *at_mut(&mut c, 47) = ex;
            }
            continue;
        }
        if pt == "Picture" && tag == "InputField" {
            continue;
        }
        if ctx.opts.format == "85" && tag == "Button" && pt == "BackPicture" {
            continue;
        }
        if picture_prop(&mut c, tag, pt, p, ctx, &name) {
            continue;
        }
        if tag == "Table" && pt == "ShowCommandBar" {
            continue;
        }
        if tag == "InputField" && pt == "AvailableTypes" && ctx.opts.pattern.is_some() && b39_len.is_some_and(|n| n > 34) {
            let tp = type_pattern(Some(p), ctx, &format!("{tag} {name}"));
            lst_mut(&mut c)[39].list_mut().unwrap()[34] = tp;
            continue;
        }
        let f85 = ctx.opts.format == "85";
        if !f85 && tag == "Button" && pt == "VerticalStretch" && newer_83("Button", el) {
            continue;
        }
        if f85 && tag == "UsualGroup" && (pt == "ShowAsCard" || pt == "CollapsedRepresentationItem") {
            continue;
        }
        if f85 && tag == "ColumnGroup" && pt == "ShowTitle" && get_at(&c, &[20, 0]).and_then(|x| x.token()) == Some("5") {
            continue;
        }
        if f85 && tag == "Button" && (pt == "ButtonImportance" || pt == "ShowAsCard") {
            continue;
        }
        if f85 && pt.ends_with("BWA") && bwa_cell(&pt[..pt.len() - 3]) {
            continue;
        }
        if !apply_rule(&mut c, tag, pt, p, ctx, false) {
            ctx.note(format!("{tag}.{pt} не переводится"));
        }
    }
    absent_defaults(&mut c, tag, el);
    let raws = std::mem::replace(&mut ctx.raw85, outer_raw);
    let moved = to85(&cls[..8], tag, &mut c, raws, ctx, el);
    let was_moved = moved.is_some();
    if let Some((mc, msk)) = moved {
        c = mc;
        sk = msk;
    }
    if tag == "HTMLDocumentField" && ctx.opts.format == "85" {
        if let Some(b) = el.kid("Border") {
            border_prop(&mut c, tag, b, ctx);
        }
    }
    if tag == "Button" && ctx.opts.format == "85" {
        if let Some(bp) = el.kid("BackPicture") {
            picture_prop(&mut c, tag, "BackPicture", bp, ctx, &name);
        }
    }
    if let Some(mirror) = &pcm {
        if let Some(pc) = el.kid("PictureColor") {
            color_prop(&mut c, tag, "TextColor", pc, ctx);
        }
        let tcp = path_of(&t("COLOR_PATHS")[tag]["TextColor"]);
        let tc = get_at(&c, &tcp).filter(|x| x.list().is_some()).cloned();
        if let Some(tc) = tc {
            if get_at(&c, mirror).is_some() {
                set_at(&mut c, mirror, tc);
            }
        }
    }
    if tag == "Button" {
        let v = match lst(&c).get(48).and_then(|x| x.token()) {
            Some("1") => "0",
            Some("2") | Some("3") => "1",
            _ => "2",
        };
        *at_mut(&mut c, 15) = tk(v);
    }
    if tag == "InputField" {
        if let Some(ip) = el.kid("Picture") {
            picture_prop(&mut c, tag, "Picture", ip, ctx, &name);
        }
    }
    if tag == "UsualGroup" {
        let ok = lst(&c).get(20).and_then(|x| x.list()).is_some_and(|g| g.first().and_then(|x| x.token()) == Some("38") && g.len() > 41);
        if ok {
            let show_card = text(Some(el), "ShowAsCard") == "true";
            let f85_old = ctx.opts.format == "85" && ctx.opts.compat > 0 && ctx.opts.compat < 80320 && el.kid("Behavior").is_none();
            let collapsed = el.kid("CollapsedRepresentationItem").map(|e| text(Some(e), ""));
            let collapsed_id = collapsed.as_ref().map(|n| {
                static RAW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([1-9]\d*):").unwrap());
                ctx.all_item_ids.get(n).cloned().or_else(|| RAW.captures(n).map(|m| m[1].to_string()))
            });
            let tf = el.kid("TitleFont");
            let auto_font = ctx.opts.format == "85"
                && ctx.opts.compat > 0
                && ctx.opts.compat < 80300
                && tf.is_some_and(|f| attr(f, "kind") == Some("AutoFont") && f.attrs.iter().filter(|a| !a.name.starts_with("xmlns")).count() == 1);
            let gb = lst_mut(&mut c)[20].list_mut().unwrap();
            let g27 = gb[27].token().unwrap_or("").to_string();
            let gk = match g27.as_str() {
                "0" => Some("0"),
                "1" => Some("1"),
                "2" => Some("2"),
                "3" => Some("1"),
                _ => None,
            };
            if let Some(gk) = gk {
                gb[22] = tk(if gb[36].token() == Some("5") { "1" } else { gk });
                gb[1] = tk(if g27 == "0" { "0" } else { "1" });
            }
            gb[29] = tk(if show_card { "1" } else { "0" });
            if f85_old {
                gb[28] = tk("0");
            }
            if let Some(cn) = collapsed {
                match collapsed_id.flatten() {
                    Some(cid) => gb[40] = tk(cid),
                    None => ctx.note(format!("{tag}.CollapsedRepresentationItem {cn}")),
                }
            }
            if auto_font {
                *at_mut(&mut c, 17) = ts(&["6", "3", "0", "0"]);
            }
        }
    }
    if let Some(assoc) = el.kid("AssociatedTableElementId") {
        if tag == "UsualGroup" || tag == "Pages" {
            let an = text(Some(assoc), "");
            static RAW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([1-9]\d*):").unwrap());
            let aid = ctx.all_item_ids.get(&an).cloned().or_else(|| RAW.captures(&an).map(|m| m[1].to_string()));
            let at = lst(&c).get(20).and_then(|g| associated_table_at(tag, g));
            match (at, aid) {
                (Some(at), Some(aid)) => lst_mut(&mut c)[20].list_mut().unwrap()[at] = tk(aid),
                _ => ctx.note(format!("{tag}.AssociatedTableElementId {an}")),
            }
        }
    }
    if ctx.opts.format == "85" && tag == "Popup" {
        if let Some(g) = lst_mut(&mut c).get_mut(20).and_then(|x| x.list_mut()) {
            if g.first().and_then(|x| x.token()) == Some("7") && g.len() == 10 {
                g[0] = tk("8");
            }
        }
    }
    let gh = lst(&c).get(20).and_then(|x| x.list()).and_then(|g| g.first()).and_then(|x| x.token()).map(String::from);
    if let Some(gh) = gh {
        if let Some(title_at) = t("GROUP_TITLE_85").get(format!("{tag} {gh}")).and_then(|v| v.as_u64()) {
            if ctx.opts.format == "85" {
                let st = text(Some(el), "ShowTitle");
                lst_mut(&mut c)[20].list_mut().unwrap()[title_at as usize] = tk(match st.as_str() {
                    "true" => "1",
                    "false" => "0",
                    _ => "2",
                });
            }
        }
    }
    if was_moved && el.kid("DataPath").is_none() && (field_cls || tag == "Table")
        && lst(&c).get(11).and_then(|x| x.list()).is_some_and(|x| x.first().and_then(|y| y.token()) != Some("0")) {
            lst_mut(&mut c)[11] = ts(&["0"]);
        }
    if tag == "GanttChartField" && head(&c) == "48" && comps.iter().any(|(k, _)| k == "companion?") {
        sk.flags.retain(|(k, _)| k != "companion?");
        sk.flags.push(("companion?".into(), 56));
    }
    if was_moved {
        if let Some(inl) = sk.inline.clone() {
            let mut blk = super::data::cell(&inl["block"]);
            *at_mut(&mut blk, 6) = super::cells::fs(format!("{name}{}", inl["suffix"].as_str().unwrap_or("")));
            set_comp(&mut comps, "__inline", blk);
            sk.flags.retain(|(k, _)| k != "__inline");
            sk.flags.push(("__inline".into(), inl["at"].as_u64().unwrap_or(0) as usize));
        }
    }
    let ev_block = sk.events.as_ref().filter(|e| e.len() == 1).and_then(|e| lst(&c).get(e[0]).cloned());
    let Some(mut rec) = assemble(&c, &sk, &children, &comps, uv, if tag == "Button" { 3 } else { 4 }) else {
        ctx.note(format!("{tag}: дети некуда поставить"));
        return None;
    };
    let inline = comps.iter().find(|(k, _)| k == "__inline").map(|x| x.1.clone());
    if let Some(inline) = inline.as_ref().filter(|_| tag == "Table" && head(&rec) == "73") {
        table_row_actions(&mut rec, inline, el, ctx, &comps);
    }
    let mut extra = table_extra;
    if !list_props.is_empty() {
        extra.extend(list_extra(&list_props, ctx, &own));
    }
    if tag == "Table" && inline.is_some() && head(&rec) == "73" && !extra.iter().any(|x| x.0 == 19) {
        extra.push((19, l(vec![super::cells::fs("S"), super::cells::fs(String::new())])));
    }
    if !extra.is_empty() {
        match ev_block {
            Some(evb) => {
                extra.sort_by_key(|x| x.0);
                let v = lst_mut(&mut rec);
                let ei = v.iter().position(|x| *x == evb);
                match ei {
                    Some(ei) if ei > 0 && v[ei - 1].token() == Some("0") => {
                        let mut ins = vec![tk(extra.len().to_string())];
                        for (code, val) in extra {
                            ins.push(tk(code.to_string()));
                            ins.push(val);
                        }
                        v.splice(ei - 1..ei, ins);
                    }
                    _ => ctx.note(format!("{tag}: дополнительным свойствам нет места")),
                }
            }
            None => ctx.note(format!("{tag}: дополнительным свойствам нет места")),
        }
    }
    Some(Child { cls, rec })
}

fn row_actions_bar(name: &str) -> B {
    let p4 = || l(vec![tk("4"), tk("4"), ts(&["0"]), tk("4")]);
    l(vec![
        tk("22"), ts(&["0"]), tk("1"), tk("0"), tk("0"), tk("11"), super::cells::fs(format!("{name}{ROW_ACTION_BAR_SUFFIX}")),
        ts(&["1", "0"]), ts(&["1", "0"]), tk("0"), tk("1"), tk("0"), tk("0"), tk("0"), tk("2"), tk("2"), p4(),
        ts(&["8", "3", "0", "1", "100"]), ts(&["0", "0", "0"]), tk("1"), ts(&["0", "1", "0", "1"]), tk("0"), tk("1"),
        tk("0"), tk("0"), tk("0"), tk("3"), tk("3"), tk("0"),
    ])
}
fn row_action_addition(kind: &str, name: &str, table_id: &str, source: &str) -> B {
    let p4 = || l(vec![tk("4"), tk("4"), ts(&["0"]), tk("4")]);
    let font = || ts(&["8", "3", "0", "1", "100"]);
    let view = if kind == "0" {
        l(vec![tk("1"), tk("0"), tk("2"), p4(), p4(), p4(), font(), ts(&["0", "1", "0"]), tk("1"), tk("0"), tk("0")])
    } else {
        l(vec![tk("1"), tk("0"), p4(), p4(), p4(), font(), ts(&["0", "1", "0"]), tk("1"), tk("0"), tk("0"), tk("2")])
    };
    let menu = l(vec![
        tk("22"), ts(&["0"]), tk("0"), tk("0"), tk("0"), tk("8"), super::cells::fs(format!("{name}{ROW_ACTION_MENU_SUFFIX}")), ts(&["1", "0"]),
        ts(&["1", "0"]), tk("0"), tk("1"), tk("0"), tk("0"), tk("0"), tk("2"), tk("2"), p4(), font(), ts(&["0", "0", "0"]), tk("1"),
        ts(&["1", "1"]), tk("0"), tk("1"), tk("0"), tk("0"), tk("0"), tk("3"), tk("3"), tk("0"),
    ]);
    let tip = l(vec![
        tk("12"), ts(&["0"]), tk("0"), tk("0"), tk("0"), tk("0"), super::cells::fs(format!("{name}{ROW_ACTION_TOOLTIP_SUFFIX}")), ts(&["1", "0"]),
        ts(&["1", "0"]), tk("1"), tk("0"), tk("0"), tk("2"), tk("2"), p4(), font(), ts(&["0", "0", "0"]), tk("1"),
        l(vec![
            tk("5"), tk("0"), tk("0"), tk("3"), tk("0"), ts(&["0", "1", "0"]), p4(), p4(),
            l(vec![tk("3"), tk("0"), ts(&["0"]), tk("0"), tk("1"), tk("0"), tk("48312c09-257f-4b29-b280-284dd89efc1e")]),
        ]),
        tk("0"), tk("1"), tk("2"), l(vec![tk("1"), ts(&["1", "0"]), tk("0")]), tk("0"), tk("0"), tk("1"), tk("0"), tk("0"), tk("1"),
        tk("0"), tk("3"), tk("3"), tk("0"), tk("0"),
    ]);
    l(vec![
        tk("6"), ts(&["0"]), tk("0"), tk("0"), tk("0"), tk(kind), super::cells::fs(name), ts(&["1", "0"]), ts(&["1", "0"]), tk("1"), tk("1"),
        tk("0"), tk("1"), view, tk("1"), menu, tk("1"), tip, tk("2"), l(vec![tk(table_id), tk(kind)]), tk("0"), tk("3"), tk("3"),
        tk("0"), super::cells::fs(source),
    ])
}
fn table_row_actions(rec: &mut B, panel: &B, el: &Element, ctx: &mut Ctx, comps: &[(String, B)]) {
    let name = attr(el, "name").unwrap_or("").to_string();
    let panel_name = format!("{name}{ROW_ACTION_PANEL_SUFFIX}");
    let v = lst_mut(rec);
    let Some(p) = v.iter().position(|x| x == panel) else {
        ctx.note(format!("Table {name}: нет места действиям строки"));
        return;
    };
    if v.len() != p + 17 || v[p + 5].token() != Some("0") || v[p + 15].token() != Some("0") || v[p + 16].token() != Some("0") {
        ctx.note(format!("Table {name}: нет места действиям строки"));
        return;
    }
    let bar = row_actions_bar(&name);
    let has = |k: &str| comps.iter().any(|(x, _)| x == k);
    let search = if has("Addition0") { el.kid("SearchStringAddition") } else { None };
    let control = if has("Addition2") { el.kid("SearchControlAddition") } else { None };
    let id = attr(el, "id").unwrap_or("");
    if let Some(ctl) = control {
        v[p + 16] = tk("1");
        v.push(row_action_addition("2", &format!("{panel_name}{SEARCH_CONTROL_SUFFIX}"), id, attr(ctl, "name").unwrap_or("")));
    }
    if let Some(s) = search {
        v[p + 15] = tk("1");
        v.insert(p + 16, row_action_addition("0", &format!("{panel_name}{SEARCH_STRING_SUFFIX}"), id, attr(s, "name").unwrap_or("")));
    }
    if text(Some(el), "CommandBarLocation") == "None" {
        v[p + 4] = tk("0");
    }
    v[p + 5] = tk("1");
    v.insert(p + 6, bar);
}

fn list_extra(props: &[(String, &Element)], ctx: &mut Ctx, owner: &str) -> Vec<(i64, B)> {
    let get = |n: &str| props.iter().find(|(k, _)| k == n).map(|x| x.1);
    let b = |n: &str, def: bool| {
        let v = get(n).map(|p| text(Some(p), "") == "true").unwrap_or(def);
        l(vec![super::cells::fs("B"), tk(if v { "1" } else { "0" })])
    };
    let cfv = get("ChoiceFoldersAndItems").map(|p| text(Some(p), "")).unwrap_or_else(|| "Items".into());
    let cf = match cfv.as_str() {
        "Items" => "0",
        "Folders" => "1",
        "FoldersAndItems" => "2",
        _ => "0",
    };
    let per = get("AutoRefreshPeriod").map(|p| text(Some(p), "")).unwrap_or_else(|| "60".into());
    if let Some(pv) = get("Period") {
        let pvv = text(Some(pv), "variant");
        if pvv != "Custom" || text(Some(pv), "startDate") != "0001-01-01T00:00:00" || text(Some(pv), "endDate") != "0001-01-01T00:00:00" {
            ctx.note(format!("{owner}: период списка {pvv}"));
        }
    }
    if let Some(tp) = get("TopLevelParent") {
        if attr(tp, "xsi:nil") != Some("true") {
            ctx.note(format!("{owner}: TopLevelParent"));
        }
    }
    let update = get("UpdateOnDataChange").map(|p| text(Some(p), "")).unwrap_or_else(|| "Auto".into());
    if update != "Auto" && update != "DontUpdate" {
        ctx.note(format!("{owner}: UpdateOnDataChange {update}"));
    }
    let g = get("UserSettingsGroup").map(|p| text(Some(p), "")).unwrap_or_default();
    let gid = if g.is_empty() { Some("0".to_string()) } else { ctx.all_item_ids.get(&g).cloned() };
    let group_val = match gid {
        Some(gid) => gid,
        None => {
            static GM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+):").unwrap());
            match GM.captures(&g) {
                Some(m) => m[1].to_string(),
                None => {
                    ctx.note(format!("{owner}: группа настроек {g}"));
                    "0".into()
                }
            }
        }
    };
    let group = l(vec![super::cells::fs("N"), tk(group_val)]);
    let per_ok = !per.is_empty() && per.bytes().all(|b| b.is_ascii_digit());
    let mut extra: Vec<(i64, B)> = vec![
        (5, b("AutoRefresh", false)),
        (6, l(vec![super::cells::fs("N"), tk(if per_ok { per.as_str() } else { "60" })])),
        (7, l(vec![super::cells::fs("#"), tk("2fdc88ec-7c9b-43cd-8ba5-873f043bdd88"), ts(&["0", "00010101000000", "00010101000000"])])),
        (8, l(vec![super::cells::fs("#"), tk("59ef2b80-c86b-11d5-a3c1-0050bae0a776"), tk(cf)])),
        (9, b("RestoreCurrentRow", false)),
        (10, l(vec![super::cells::fs("U")])),
        (11, b("ShowRoot", true)),
        (12, b("AllowRootChoice", false)),
        (14, l(vec![super::cells::fs("#"), tk("eac7bfa0-10b4-4369-996c-d258871ad519"), tk(if update == "DontUpdate" { "1" } else { "0" })])),
        (15, l(vec![super::cells::fs("U")])),
        (16, group),
        (19, l(vec![super::cells::fs("S"), super::cells::fs(String::new())])),
    ];
    if get("AllowGettingCurrentRowURL").is_some() {
        extra.push((20, b("AllowGettingCurrentRowURL", false)));
    }
    if get("Period").is_none() {
        let code = |n: &str| -> Option<i64> {
            Some(match n {
                "AutoRefresh" => 5,
                "AutoRefreshPeriod" => 6,
                "TopLevelParent" => 10,
                "ChoiceFoldersAndItems" => 8,
                "RestoreCurrentRow" => 9,
                "ShowRoot" => 11,
                "AllowRootChoice" => 12,
                "UpdateOnDataChange" => 14,
                "UserSettingsGroup" => 16,
                "AllowGettingCurrentRowURL" => 20,
                _ => return None,
            })
        };
        let own: Vec<i64> = props.iter().filter_map(|(n, _)| code(n)).collect();
        extra.retain(|x| own.contains(&x.0));
    }
    extra
}

// ---------------------------------------------------------------- команды

static COMMAND_ID: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    let mut m = HashMap::new();
    for src in [t("LEARNED_COMMANDS"), t("TABLE_COMMANDS"), t("EXTRA_COMMANDS"), names("commands")] {
        if let Some(o) = src.as_object() {
            for (u, n) in o {
                if let Some(n) = n.as_str() {
                    m.insert(n.to_string(), u.clone());
                }
            }
        }
    }
    m
});
pub fn standard_command_id(name: &str) -> Option<String> {
    COMMAND_ID.get(name).cloned()
}
fn item_command_ids(kind: &str) -> &'static [(&'static str, &'static str)] {
    match kind {
        "SpreadSheetDocumentField" => &[
            ("Print", "d673d512-f71a-48a6-ae5d-527a64ffd813"),
            ("Save", "d8e20c4d-3519-49aa-80e5-d6d66fee741a"),
            ("Find", "0cf34151-92d3-42fd-954f-5938433908a4"),
            ("FindNext", "29fc1bfc-7bf8-4849-9b4b-3e42d12ebcbb"),
            ("FindPrevious", "474180f3-c5bd-49bf-bfd4-fddb03918295"),
            ("Preview", "5aa38159-2001-42ae-8451-f8cabe0762c3"),
            ("CopyToClipboard", "1ba33890-92e9-42a3-95bd-a5c783f46d55"),
            ("SelectAll", "cca9b248-5f35-477f-a49d-95da3b7becad"),
            ("Picture", "a97ea34e-7af2-412c-aa9d-b3393b1914ac"),
        ],
        "GraphicalSchemaField" => &[("Print", "e2d6f793-b786-4640-a91b-8d77f73860f1")],
        "PDFDocumentField" => &[("ScaleUp", "d9117be6-f436-40fd-9670-8d71b99b2477")],
        _ => &[],
    }
}
pub fn is_composer_structure_table(path: &str, ty: Option<&str>) -> bool {
    static A: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^.]+\.Settings$").unwrap());
    if ty == Some("dcsset:SettingsComposer") {
        return A.is_match(path);
    }
    ty.is_some_and(|t| t.starts_with("cfg:ReportObject.")) && path.ends_with(".SettingsComposer.Settings")
}
fn composer_available_table(path: &str, ctx: &Ctx) -> bool {
    static CUR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(~?)Items\.([^.]+)\.CurrentData\.(.+)$").unwrap());
    let parts: Vec<&str> = path.split('.').collect();
    if parts.len() < 4 || t("COMPOSER_AVAILABLE").get(parts[parts.len() - 2]).and_then(|v| v.as_str()) != Some(parts[parts.len() - 1]) {
        return false;
    }
    if parts[..parts.len() - 2].contains(&"SettingsComposer") {
        return true;
    }
    let source = CUR.captures(path).and_then(|r| ctx.table_paths.get(&r[2]).cloned());
    source.is_some_and(|s| ctx.composers.contains(s.split('.').next().unwrap_or("")) || s.split('.').any(|x| x == "SettingsComposer"))
}
fn named_table_command_id(name: &str, ty: Option<&str>, list_kind: Option<&str>, path: &str, ctx: &Ctx) -> Option<String> {
    if name == "Ungroup" && is_composer_structure_table(path, ty) {
        return t("COMPOSER_UNGROUP_COMMAND").as_str().map(String::from);
    }
    if name == "Delete" {
        return Some(
            // 8.5 deletes the rows of a value table or tree with the command of the object lists
            if ty == Some("cfg:DynamicList") && matches!(list_kind, Some("Catalog" | "Document"))
                || ctx.opts.format == "85" && matches!(ty, Some("v8:ValueTable" | "v8:ValueTree"))
            {
                "ec576e13-1e76-4c33-98aa-a33204514227"
            } else {
                "8d772f97-c0ef-47c0-9cb0-efea28c61341"
            }
            .into(),
        );
    }
    if name == "Choose" && (ty == Some("dcsset:SettingsComposer") || composer_available_table(path, ctx)) {
        return Some("d77e5787-b130-4355-8f8f-01ecec82f843".into());
    }
    if name == "OutputList" && ty.is_some_and(|t| !t.is_empty() && t != "cfg:DynamicList") {
        return Some("49602716-fea6-497f-8047-726404038857".into());
    }
    static TABLE_COMMAND_ID: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
        let mut m = HashMap::new();
        if let Some(o) = t("TABLE_COMMANDS").as_object() {
            for (id, n) in o {
                if let Some(n) = n.as_str() {
                    m.entry(n.to_string()).or_insert_with(|| id.clone());
                }
            }
        }
        m
    });
    TABLE_COMMAND_ID.get(name).cloned()
}

type Aliases = Vec<(String, Vec<String>)>;
fn put(p: &mut Aliases, k: &str, v: &[&str]) {
    let v: Vec<String> = v.iter().map(|x| x.to_string()).collect();
    match p.iter_mut().find(|(x, _)| x == k) {
        Some(e) => e.1 = v,
        None => p.push((k.into(), v)),
    }
}
fn form_command_ids(ty: Option<&str>, named: bool) -> Aliases {
    let mut p = Aliases::new();
    let ty = ty.unwrap_or("");
    if ty == "cfg:DynamicList" {
        put(&mut p, "Copy", &["342c531d-dc73-458a-8ac4-6a746916a33b"]);
        if named {
            put(&mut p, "Delete", &["1cc781aa-f32b-4dc7-996a-6c38c3deda5c"]);
        } else {
            put(&mut p, "Delete", &["3dd3bd8a-ac1e-44d6-ac83-e7802642a5e2", "1cc781aa-f32b-4dc7-996a-6c38c3deda5c"]);
        }
        put(&mut p, "OutputList", &["9758d344-4b1d-4dc9-80bd-81060bc18b2a"]);
        put(&mut p, "Create", &["4f834c38-add1-45e4-a9f3-cefe3efac5c9"]);
        put(&mut p, "Choose", &["8e2b82cf-d1ea-46b2-afdf-a8d64e66ea2b"]);
        return p;
    }
    static OBJ: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^cfg:\w+(?:Object|RecordManager)\.").unwrap());
    if OBJ.is_match(ty) {
        put(&mut p, "Copy", &["68baa1bc-edd1-4d9b-ad80-1d53fb8a7988"]);
        put(&mut p, "Delete", &["c32d43de-b820-49d0-bf7a-d70829f48f40"]);
    }
    p
}
/// Исключения команд формы: команды её основного реквизита (FX formCommandAliases).
pub fn form_command_aliases(ctx: &Ctx, named: bool) -> Aliases {
    let ty_owned = ctx.main_type.clone().or_else(|| ctx.opts.parent_main_type.clone());
    let ty = ty_owned.as_deref();
    let mut p = form_command_ids(ty, named);
    let tys = ty.unwrap_or("");
    if tys == "cfg:DynamicList" {
        for (k, v) in [
            ("CancelSearch", "96e0bc70-f8ff-4732-8119-060923203629"),
            ("Change", "6886601d-276c-4d3f-af0a-05c586025608"),
            ("CreateFolder", "d8772fd1-a3bf-417d-8334-c49968dbb45e"),
            ("EditList", "a781782f-46c4-49e7-8ad0-16a17e179c58"),
            ("Find", "bdefa701-6685-453e-a02a-3683d0cc16d3"),
            ("FindByCurrentValue", "b520ca45-d8db-4982-b128-bb42a6afd911"),
            ("Tree", "0b83270d-7f95-4cdd-93c3-342d7991fed5"),
            ("HierarchicalList", "ffc5e8d5-40a7-4893-a590-49bd588f9466"),
            ("LevelDown", "aa042316-63ba-4f10-8d39-3935474562d0"),
            ("LevelUp", "e44f9b41-bf53-4837-b4d4-f0ff9cdf0feb"),
            ("List", "a2b927a1-35af-43e3-af73-4af22ac2c0fa"),
            ("ListSettings", "1c00edb8-a826-4855-9bde-94dbc5f620e5"),
            ("SetDeletionMark", "2e86453d-8958-4c9a-a1b4-b15215eedc2e"),
        ] {
            put(&mut p, k, &[v]);
        }
        let kind = ctx.main_attr.as_ref().and_then(|a| ctx.list_main_kinds.get(a)).cloned().unwrap_or_default();
        if named {
            put(&mut p, "ChangeHistory", &["c9abb6b0-eafd-4505-8312-9a7b6888cbf3"]);
        }
        if !named && kind == "InformationRegister" {
            put(&mut p, "Delete", &["1cc781aa-f32b-4dc7-996a-6c38c3deda5c"]);
        }
        if kind == "Catalog" || kind == "Document" || (!named && matches!(kind.as_str(), "ChartOfCharacteristicTypes" | "DocumentJournal" | "ExchangePlan" | "Task")) {
            put(&mut p, "Delete", &["3dd3bd8a-ac1e-44d6-ac83-e7802642a5e2"]);
        }
        if kind == "ExchangePlan" && !named {
            put(&mut p, "CreateInitialImage", &["62778a6d-6114-471c-93f7-e1ccd54bd266"]);
            put(&mut p, "ReadChanges", &["e7ae2a27-60a2-44ae-ab1d-f307d11c85bf"]);
            put(&mut p, "WriteChanges", &["a29c4f3a-3b41-480a-a31e-5f9f73aa3216"]);
        }
        if kind == "Document" || kind == "DocumentJournal" {
            put(&mut p, "Post", &["4c569466-1af5-4fc1-9b63-7bf6493097bf"]);
        }
        if named {
            put(&mut p, "UndoPosting", &["441362c1-0c86-4f73-bf50-6e1048a2db73"]);
        }
    }
    static HIST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^cfg:(?:BusinessProcessObject|CatalogObject|ChartOfCharacteristicTypesObject|DocumentObject|ExchangePlanObject|InformationRegisterRecordManager|TaskObject)\.").unwrap()
    });
    if tys == "cfg:ConstantsSet" || HIST.is_match(tys) {
        put(&mut p, "ChangeHistory", &["174e58ce-82ad-4787-b956-9367937f7971"]);
    }
    if tys.starts_with("cfg:CatalogObject.") || tys.starts_with("cfg:DocumentObject.") {
        put(&mut p, "SetDeletionMark", &["827b541d-30c1-4f06-aecf-92aa496a0835"]);
    }
    if tys.starts_with("cfg:DocumentObject.") {
        put(&mut p, "Post", &["3b8cedbc-8e74-4017-b901-d14b09f32f7a"]);
        put(&mut p, "UndoPosting", &["389ef1f1-97ce-4326-adf5-886b2dead75c"]);
    }
    if tys.starts_with("cfg:ExchangePlanObject.") {
        put(&mut p, "SetDeletionMark", &["827b541d-30c1-4f06-aecf-92aa496a0835"]);
        put(&mut p, "ShowInList", &["3a17e914-ec6a-4280-b4df-78914f40522b"]);
        put(&mut p, "CreateInitialImage", &["d82e191e-f052-40ee-8691-00cac5b34629"]);
        if !named {
            put(&mut p, "ReadChanges", &["3328a951-c3c8-4f22-b99e-814f7cea6b82"]);
            put(&mut p, "WriteChanges", &["8b81add7-25af-4df7-a69c-144e3e3e4c8e"]);
        }
    }
    if tys.starts_with("cfg:TaskObject.") {
        if named {
            put(&mut p, "SetDeletionMark", &["827b541d-30c1-4f06-aecf-92aa496a0835"]);
        } else if let Some(o) = t("TASK_FORM_COMMANDS").as_object() {
            for (id, n) in o {
                if let Some(n) = n.as_str() {
                    put(&mut p, n, &[id]);
                }
            }
        }
    }
    let report = tys == "cfg:ReportObject" || tys.starts_with("cfg:ReportObject.");
    if report || tys == "dcsset:SettingsComposer" {
        put(&mut p, "EndEdit", &["74c1abd6-b274-4654-baf0-7b8418b792ea"]);
    }
    if report {
        put(&mut p, "Print", &["a11fe36e-0b45-4c07-80b3-2346b660a51e"]);
        put(&mut p, "Save", &["a6d73055-3730-42e7-8934-3145ee987141"]);
        if !named {
            put(&mut p, "Preview", &["1ba5803f-cfd6-4fd4-b31f-8f98015de04d"]);
        }
    }
    p
}

/// {N, 409b9a53…} команда формы; {0, uuid} стандартная команда формы; {id элемента, uuid} команда элемента.
pub fn command_ref(name: &str, ctx: &mut Ctx) -> Option<B> {
    static FORM_CMD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Form\.Command\.(.+)$").unwrap());
    static FORM_STD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Form\.StandardCommand\.(.+)$").unwrap());
    static ITEM_STD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Form\.Item\.(.+)\.StandardCommand\.([^.]+)$").unwrap());
    static RAW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+):([0-9a-f-]{36})$").unwrap());
    static OBJ_STD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\w+)\.([^.]+)\.StandardCommand\.([^.]+)$").unwrap());
    if name == "0" {
        return Some(ts(&["0"]));
    }
    if let Some(m) = FORM_CMD.captures(name) {
        let id = ctx.command_ids.get(&m[1]).cloned().or_else(|| ctx.opts.parent_command_ids.as_ref().and_then(|p| p.get(&m[1]).cloned()));
        if let Some(id) = id {
            return Some(l(vec![tk(id), tk(COMMAND)]));
        }
    }
    if let Some(m) = FORM_STD.captures(name) {
        let aliases = form_command_aliases(ctx, true);
        let form_id = aliases.iter().find(|(k, _)| k == &m[1]).map(|(_, v)| v[0].clone()).or_else(|| standard_command_id(&m[1]));
        if let Some(f) = form_id {
            return Some(l(vec![tk("0"), tk(f)]));
        }
    }
    if let Some(m) = ITEM_STD.captures(name) {
        let iid = ctx.item_ids.get(&m[1]).cloned().or_else(|| ctx.all_item_ids.get(&m[1]).cloned());
        if let Some(iid) = iid {
            if &m[2] == "AddMultiple" && ctx.opts.format != "85" {
                return None;
            }
            let table_path = ctx.table_paths.get(&m[1]).cloned();
            let item_kind = ctx.item_command_kinds.get(&m[1]).cloned().unwrap_or_default();
            let commands = item_command_ids(&item_kind);
            let field = &t("FIELD_COMMANDS")[item_kind.as_str()];
            let table_attr = table_path.as_ref().map(|p| p.split('.').next().unwrap_or("").to_string());
            let command = commands
                .iter()
                .find(|(n, _)| *n == &m[2])
                .map(|(_, id)| id.to_string())
                .or_else(|| field.as_object().and_then(|o| o.iter().find(|(_, x)| x.as_str() == Some(&m[2])).map(|(k, _)| k.clone())))
                .or_else(|| {
                    table_attr.as_ref().and_then(|ta| {
                        named_table_command_id(
                            &m[2],
                            ctx.attr_types.get(ta).map(String::as_str),
                            ctx.list_main_kinds.get(ta).map(String::as_str),
                            table_path.as_deref().unwrap_or(""),
                            ctx,
                        )
                    })
                })
                .or_else(|| standard_command_id(&m[2]));
            if let Some(cmd) = command {
                return Some(l(vec![tk(iid), tk(cmd)]));
            }
        }
    }
    if let Some(m) = RAW.captures(name) {
        return Some(ts(&[&m[1], &m[2]]));
    }
    if let Some(rc) = ctx.opts.interface_command.as_ref().and_then(|f| f(name)) {
        return Some(rc);
    }
    if let Some(m) = OBJ_STD.captures(name) {
        let id = ctx.opts.ref_id.as_ref().and_then(|f| f(&format!("{}.{}", &m[1], &m[2])))?;
        let commands = &t("OBJECT_COMMANDS")[&m[1]];
        let code = if t("OPEN_COMMANDS").get(&m[1]).and_then(|v| v.as_str()) == Some(&m[3]) {
            Some("0".to_string())
        } else {
            commands.as_object().and_then(|o| o.iter().find(|(_, x)| x.as_str() == Some(&m[3])).map(|(k, _)| k.clone()))
        };
        return code.map(|c| l(vec![tk(c), tk(id)]));
    }
    ctx.opts.ref_id.as_ref().and_then(|f| f(name)).map(|rid| l(vec![tk("0"), tk(rid)]))
}

/// Ctrl+Alt+Shift+клавиша -> {0, код, модификаторы: 4 Shift, 8 Ctrl, 16 Alt}.
pub fn shortcut_cell(v: &str) -> Option<B> {
    static PRE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:(?:Ctrl|Alt|Shift)\+)*").unwrap());
    static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Num ([0-9*+./-])$").unwrap());
    static FKEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^F([1-9]|1[0-2])$").unwrap());
    let prefix = PRE.find(v).map_or("", |m| m.as_str());
    let key = &v[prefix.len()..];
    let mut m = 0;
    if prefix.contains("Shift+") {
        m |= 4;
    }
    if prefix.contains("Ctrl+") {
        m |= 8;
    }
    if prefix.contains("Alt+") {
        m |= 16;
    }
    let k: Option<i64> = if let Some(x) = t("SHORTCUT_KEYS").get(key) {
        x.as_i64().or_else(|| x.as_str().and_then(|s| s.parse().ok()))
    } else if key.len() == 1 && key.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) {
        Some(key.as_bytes()[0] as i64)
    } else if let Some(f) = FKEY.captures(key) {
        Some(111 + f[1].parse::<i64>().unwrap())
    } else if let Some(n) = NUM.captures(key) {
        let ch = n[1].chars().next().unwrap();
        if ch.is_ascii_digit() {
            Some(96 + ch.to_digit(10).unwrap() as i64)
        } else {
            "*+ -./".find(ch).map(|i| 106 + i as i64)
        }
    } else {
        None
    };
    k.filter(|k| *k != 0).map(|k| l(vec![tk("0"), tk(k.to_string()), tk(m.to_string())]))
}

/// Исключённые команды {n, ids}: таблицы (ячейка 56), поля (47) или формы.
pub fn command_set_list(el: &Element, ctx: &mut Ctx, kind: &str, data_path: &str) -> Option<B> {
    let names_: Vec<String> = el.kids_named("ExcludedCommand").map(|e| text(Some(e), "")).collect();
    let guessed = kind == "form" && ctx.main_type.is_none() && names_.iter().any(|n| n.contains("DynamicList"));
    if guessed {
        ctx.main_type = Some("cfg:DynamicList".into());
    }
    let mut preferred: Aliases = if kind == "form" { form_command_aliases(ctx, false) } else { vec![] };
    if guessed {
        ctx.main_type = None;
        if ctx.opts.object_name.starts_with("Document.") {
            put(&mut preferred, "Post", &["4c569466-1af5-4fc1-9b63-7bf6493097bf"]);
        }
    }
    if kind == "SpreadSheetDocumentField" {
        for (n, id) in item_command_ids(kind) {
            put(&mut preferred, n, &[id]);
        }
    }
    if kind == "table" {
        static SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.\[]").unwrap());
        static CUR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(~?)Items\.([^.]+)\.CurrentData\.(.+)$").unwrap());
        let a = SPLIT.split(data_path).next().unwrap_or("").to_string();
        let ty = ctx.attr_types.get(&a).cloned();
        let is_list = ty.as_deref() == Some("cfg:DynamicList");
        let nested = CUR.captures(data_path).is_some_and(|r| ctx.table_paths.contains_key(&r[2]));
        let has_attr = ctx.attr_ids.contains_key(&a);
        if (has_attr && !is_list) || nested {
            put(&mut preferred, "OutputList", &["49602716-fea6-497f-8047-726404038857"]);
        }
        if (has_attr && (!is_list || ctx.list_main_kinds.get(&a).map(String::as_str) == Some("InformationRegister"))) || nested {
            put(&mut preferred, "Delete", &["8d772f97-c0ef-47c0-9cb0-efea28c61341"]);
        }
        if ty.as_deref() == Some("dcsset:SettingsComposer") || composer_available_table(data_path, ctx) {
            put(&mut preferred, "Choose", &["d77e5787-b130-4355-8f8f-01ecec82f843"]);
        }
        if is_composer_structure_table(data_path, ty.as_deref()) {
            let u = t("COMPOSER_UNGROUP_COMMAND").as_str().unwrap_or("").to_string();
            put(&mut preferred, "Ungroup", &[&u]);
        }
    }
    let mut by_name: HashMap<String, String> = HashMap::new();
    let mut add = |m: &Value| {
        if let Some(o) = m.as_object() {
            for (u, n) in o {
                if let Some(n) = n.as_str() {
                    by_name.entry(n.to_string()).or_insert_with(|| u.clone());
                }
            }
        }
    };
    if kind == "table" {
        add(t("TABLE_COMMANDS"));
    } else {
        add(&t("FIELD_COMMANDS")[kind]);
        add(names("commands"));
        add(t("EXTRA_COMMANDS"));
        if kind == "form" {
            add(t("LEARNED_COMMANDS"));
            add(t("TABLE_COMMANDS"));
        }
        if kind == "SpreadSheetDocumentField" || kind == "FormattedDocumentField" {
            add(t("LEARNED_COMMANDS"));
        }
    }
    for (n, v) in &preferred {
        by_name.insert(n.clone(), v[0].clone());
    }
    let mut ids: Vec<String> = Vec::new();
    for n in &names_ {
        let Some(id) = by_name.get(n) else {
            let owner = match kind {
                "table" => "Table",
                "form" => "Form",
                k => k,
            };
            ctx.note(format!("{owner}.CommandSet {n}"));
            return None;
        };
        if kind == "SpreadSheetDocumentField" && n == "FormattedString" {
            if let Some(o) = t("FIELD_COMMANDS")[kind].as_object() {
                ids.extend(o.iter().filter(|(_, x)| x.as_str() == Some("FormattedString")).map(|(k, _)| k.clone()));
            }
        } else {
            ids.push(id.clone());
        }
    }
    ids.sort();
    let mut out = vec![tk(ids.len().to_string())];
    out.extend(ids.into_iter().map(tk));
    Some(B::L(out))
}

/// Картинка строки таблицы {1, {колонка}}.
pub fn row_picture_path(v: &str, table_path: &str, ctx: &mut Ctx) -> Option<B> {
    static RAW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)/(\d+)$").unwrap());
    static M: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^~?([^./]+)[./](.+)$").unwrap());
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if digits(v) && table_path.is_empty() {
        return Some(l(vec![tk("1"), ts(&[v])]));
    }
    if table_path.is_empty() && ctx.opts.v854 && ctx.opts.parent_attribute_ids.as_ref().is_some_and(|m| m.contains_key(v)) {
        return data_path_cell(v, ctx, "Table.RowPictureDataPath");
    }
    if let Some(r) = RAW.captures(v) {
        if ctx.attr_ids.get(table_path).map(String::as_str) == Some(&r[1]) || table_path == &r[1] {
            return Some(l(vec![tk("1"), ts(&[&r[2]])]));
        }
    }
    let m = M.captures(v)?;
    let (a, f) = (m[1].to_string(), m[2].to_string());
    if f == "10000000" || f == "DefaultPicture" {
        return Some(l(vec![tk("1"), ts(&["10000000"])]));
    }
    if let Some(list) = ctx.dynamic_lists.get_mut(&a) {
        return Some(l(vec![tk("1"), l(vec![tk(list.field_id(&f))])]));
    }
    if let Some(col) = ctx.column_ids.get(&a).and_then(|c| c.get(&f)).cloned() {
        ctx.used_columns.insert(format!("{a}|{col}"));
        return Some(l(vec![tk("1"), l(vec![tk(col)])]));
    }
    if let Some(vc) = value_list_column(&f) {
        ctx.list_columns.push((a, vc.into()));
        return Some(l(vec![tk("1"), ts(&[vc])]));
    }
    if !table_path.is_empty() && (v.starts_with(&format!("{table_path}.")) || v.starts_with(&format!("{table_path}["))) {
        let base = data_path_cell(table_path, ctx, "Table.RowPictureDataPath");
        let full = data_path_cell(v, ctx, "Table.RowPictureDataPath");
        if let (Some(base), Some(full)) = (base, full) {
            let bn: usize = head(&base).parse().unwrap_or(0);
            let fnn: usize = head(&full).parse().unwrap_or(0);
            if fnn > bn {
                let mut out = vec![tk((fnn - bn).to_string())];
                out.extend(lst(&full)[bn + 1..].iter().cloned());
                return Some(B::L(out));
            }
        }
    }
    None
}

/// Права по ролям: {0, {0, {"B", общее}, n, (роль, {"B", значение})×n}}.
pub fn roles_cell(el: &Element, ctx: &mut Ctx, where_: &str) -> Option<B> {
    let mut common = text(Some(el), "Common");
    if common.is_empty() {
        common = "true".into();
    }
    if common != "true" && common != "false" {
        ctx.note(format!("{where_}: {common}"));
        return None;
    }
    let bv = |v: bool| l(vec![super::cells::fs("B"), tk(if v { "1" } else { "0" })]);
    let entries: Vec<&Element> = el.kids_named("Value").collect();
    let mut b = vec![tk("0"), bv(common == "true"), tk(entries.len().to_string())];
    for e in entries {
        let name = attr(e, "name").unwrap_or("");
        let value = text(Some(e), "");
        let id = if name.is_empty() {
            Some(NIL.to_string())
        } else if is_uuid(name) {
            Some(name.to_string())
        } else {
            ctx.opts.ref_id.as_ref().and_then(|f| f(name))
        };
        match id {
            Some(id) if value == "true" || value == "false" => {
                b.push(tk(id));
                b.push(bv(value == "true"));
            }
            _ => {
                ctx.note(format!("{where_}: роль {name}"));
                return None;
            }
        }
    }
    Some(l(vec![tk("0"), B::L(b)]))
}

pub fn functional_options_cell(el: &Element, ctx: &mut Ctx, owner: &str) -> Option<B> {
    let items: Vec<&Element> = el.kids_named("Item").collect();
    let mut out = vec![tk("0"), tk(items.len().to_string())];
    for it in items {
        let name = text(Some(it), "");
        let id = if name.is_empty() {
            Some(NIL.to_string())
        } else if is_uuid(&name) {
            Some(name.clone())
        } else {
            ctx.opts.ref_id.as_ref().and_then(|f| f(&name))
        };
        let Some(id) = id else {
            ctx.note(format!("{owner}.FunctionalOptions: {name}"));
            return None;
        };
        out.push(tk(id));
    }
    Some(B::L(out))
}

/// Save / UseAlways: {0, n, путь…}, путь от реквизита ({0} - сам реквизит).
pub fn field_list(el: Option<&Element>, a: &Element, ctx: &mut Ctx) -> B {
    let mut out = vec![tk("0"), tk("0")];
    let own = attr(a, "name").unwrap_or("").to_string();
    let aid = attr(a, "id").unwrap_or("").to_string();
    if let Some(el) = el {
        for f in el.kids_named("Field") {
            let path = text(Some(f), "");
            if path == own {
                out.push(ts(&["0"]));
                continue;
            }
            let full = data_path_cell(&path, ctx, &format!("Реквизит {own}"));
            let ok = full.as_ref().is_some_and(|f| lst(f).get(1).and_then(|x| x.list()).and_then(|x| x.first()).and_then(|x| x.token()) == Some(aid.as_str()));
            if !ok {
                if full.is_some() {
                    ctx.note(format!("Реквизит {own}: поле {path}"));
                }
                continue;
            }
            let full = full.unwrap();
            let n: usize = head(&full).parse().unwrap_or(1);
            let mut v = vec![tk((n - 1).to_string())];
            v.extend(lst(&full)[2..].iter().cloned());
            out.push(B::L(v));
        }
    }
    let n = out.len() - 2;
    out[1] = tk(n.to_string());
    B::L(out)
}

/// Описание типа по шаблону объекта.
pub fn type_pattern(el: Option<&Element>, ctx: &mut Ctx, owner: &str) -> B {
    let Some(el) = el else { return l(vec![super::cells::fs("Pattern")]) };
    let mut notes: Vec<String> = Vec::new();
    let r = match &ctx.opts.pattern {
        Some(f) => f(el, &mut |m: String| notes.push(m)),
        None => l(vec![super::cells::fs("Pattern")]),
    };
    for m in notes {
        ctx.note(format!("{owner}: {m}"));
    }
    r
}
