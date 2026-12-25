//! Form items: an element, its companions (menus, tooltips, additions) and children
//! (port of v8-form-export.js element, companion, defaultCompanion, children, eventsXml,
//! eventPairs, userVisible, displayImportance, pictures, choiceParams, titleDataPath; external files).
use super::commands::*;
use super::core::*;
use super::ctx::*;
use super::datapath::{data_path, filterable, list_tilde, raw_data_path};
use super::props::{color_props, emit_props, Done};
use crate::to_bin::brace::B;
use crate::to_bin::form::data::{names, t, RULES};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

const COMPANIONS: &[&str] = &["ContextMenu", "ExtendedTooltip", "AutoCommandBar", "SearchStringAddition", "ViewStatusAddition", "SearchControlAddition"];
const CONTAINER_TOOLTIPS: &[&str] = &["Button", "ButtonGroup", "CommandBar", "Popup", "UsualGroup", "Pages", "Page", "ColumnGroup"];
const TYPE_DESCRIPTION: &str = "f5c65050-3bbb-11d5-b988-0050bae0a95d";
const CHOICE_ITEM_UUID: &str = "0e704aa2-07bd-48b9-8223-a0212c4d5fc2";
const VALUE_LIST_TYPE: &str = "4772b3b4-f4a3-49c0-a1a5-8cb5961511a3";
const VALUE_LIST_ITEM: &str = "1e512aab-1b41-4ef6-9375-f0137be9dd91";
const PASTE_FORMATTED: &str = "905692d2-c3e7-4433-8f10-8d2ce35f652b";
const TABLE_VIEW_MODE_TYPE: &str = "c04ead79-749a-4981-915e-6fcb144f44e4";
const BUSINESS_PROCESS_BEFORE_START: &str = "36205ca4-af87-4708-b594-00ffb647b887";
const OBJECT_WRITE_EVENTS: &[&str] = &["AfterWrite", "AfterWriteAtServer", "OnReadAtServer", "BeforeWriteAtServer", "OnWriteAtServer", "BeforeWrite", "NewWriteProcessing"];
const FORM_SETTINGS_EVENTS: &[&str] = &[
    "7b15b3db-1cd0-4e1d-a74b-2c972c9e2226", "961ee7c6-0327-422b-adcb-97a90c46753d", "87ce636e-9de6-4e42-9395-f0f189d08397",
    "1dd89674-8b50-4240-9899-e3426b79cb02", "499bb7af-6262-4de4-819f-ef264d1a20ec", "c41e7b98-098c-433e-8ac3-56ec2a2c49e2",
];

fn companion_suffix(tag: &str) -> &'static str {
    match tag {
        "ContextMenu" => "КонтекстноеМеню",
        "AutoCommandBar" => "КоманднаяПанель",
        "ExtendedTooltip" => "РасширеннаяПодсказка",
        "SearchStringAddition" => "СтрокаПоиска",
        "ViewStatusAddition" => "СостояниеПросмотра",
        "SearchControlAddition" => "УправлениеПоиском",
        _ => "",
    }
}
pub fn tstr(table: &str, k: &str) -> Option<&'static str> {
    t(table).get(k)?.as_str()
}
fn tnum(table: &str, k: &str) -> Option<usize> {
    t(table).get(k)?.as_u64().map(|n| n as usize)
}
fn path_of(v: &serde_json::Value) -> Vec<usize> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect()).unwrap_or_default()
}
fn kind_order_has(tag: &str, prop: &str) -> bool {
    t("PROPS").get("kinds").and_then(|k| k.get(tag)).and_then(|k| k.get("order")).and_then(|o| o.as_array()).is_some_and(|o| o.iter().any(|x| x.as_str() == Some(prop)))
}
fn typed(x: Option<&B>) -> Option<&str> {
    let l = list(x)?;
    match l.first() {
        Some(B::S(s)) if matches!(s.as_str(), "U" | "S" | "N" | "B" | "D" | "#") => Some(s.as_str()),
        _ => None,
    }
}
fn s_of(x: Option<&B>) -> Option<&str> {
    match x {
        Some(B::S(s)) => Some(s),
        _ => None,
    }
}
pub const FORM_SOURCE_UUID: &str = "02023637-7868-4a5f-8576-835a76e0c9ba";

/// The properties of a dynamic list's table, mostly at their defaults (listBlock).
fn list_block(ctx: &mut Ctx, w: &mut W, la: &Attr, tp: &[(String, B)]) {
    let cell = |n: &str| ext_get(tp, n).and_then(|v| v.list());
    let c1 = |n: &str| cell(n).and_then(|l| l.get(1)).map(js);
    let bv = |n: &str| if c1(n).as_deref() == Some("1") { "true" } else { "false" };
    w.leaf("AutoRefresh", bv("5"));
    let period = c1("6").filter(|p| digits(p)).unwrap_or_else(|| "60".into());
    w.leaf("AutoRefreshPeriod", &period);
    w.open("Period", "");
    w.leaf_a("v8:variant", "Custom", " xsi:type=\"v8:StandardPeriodVariant\"");
    w.leaf("v8:startDate", "0001-01-01T00:00:00");
    w.leaf("v8:endDate", "0001-01-01T00:00:00");
    w.close("Period");
    let cf = cell("8").and_then(|l| l.get(2)).map(js);
    w.leaf("ChoiceFoldersAndItems", match cf.as_deref() {
        Some("2") => "FoldersAndItems",
        Some("1") => "Folders",
        _ => "Items",
    });
    w.leaf("RestoreCurrentRow", bv("9"));
    w.empty("TopLevelParent", " xsi:nil=\"true\"");
    w.leaf("ShowRoot", if cell("11").is_some() { bv("11") } else { "true" });
    w.leaf("AllowRootChoice", if cell("12").is_some() { bv("12") } else { "false" });
    w.leaf("UpdateOnDataChange", if cell("14").and_then(|l| l.get(2)).map(js).as_deref() == Some("1") { "DontUpdate" } else { "Auto" });
    let mut group_id = c1("16");
    let mut g: Option<String> = None;
    // a configuration's list uses the stored item id; an external object's infers it
    if group_id.as_deref() != Some("0") && ctx.opts.ext.is_none() {
        let auto = format!("{}КомпоновщикНастроекПользовательскиеНастройки", la.name);
        if ctx.items.values().any(|v| *v == auto) {
            g = Some(auto);
        }
    }
    if let Some(id) = group_id.as_deref().filter(|id| *id != "0") {
        if let Some(n) = ctx.items.get(id) {
            g = Some(n.clone());
        }
    }
    if g.is_none() {
        if let Some(id) = group_id.take().filter(|id| crate::re!(r"^[1-9]\d*$").is_match(id)) {
            g = Some(format!("{id}:{FORM_SOURCE_UUID}"));
            if ctx.row_action_panels.is_some() {
                ctx.unresolved_list_groups.push((id, w.lines.len()));
            }
        }
    }
    if let Some(g) = g {
        w.leaf("UserSettingsGroup", &g);
    }
    if cell("20").is_some() {
        w.leaf("AllowGettingCurrentRowURL", bv("20"));
    } else if !la.rec.is_empty() {
        w.leaf("AllowGettingCurrentRowURL", "true");
    }
}

fn ext_get<'a>(ext: &'a [(String, B)], k: &str) -> Option<&'a B> {
    ext.iter().find(|(x, _)| x == k).map(|(_, v)| v)
}
fn re_digits(s: &str) -> bool {
    digits(s)
}
fn path_steps(n: usize, head: &[B], tail: &[B]) -> B {
    let mut v = vec![B::T(n.to_string())];
    v.extend_from_slice(head);
    v.extend_from_slice(tail);
    B::L(v)
}

// ---------------------------------------------------------------- importance, row actions

fn display_importance_index(tag: &str, raw: &[B]) -> Option<usize> {
    let v = tok(raw.first());
    if tag.ends_with("Field") && matches!(v, "34" | "35" | "37" | "48") && raw.len() > 53 {
        return Some(53);
    }
    if matches!(tag, "SearchControlAddition" | "SearchStringAddition" | "ViewStatusAddition") {
        let at = match v {
            "5" => raw.len().checked_sub(1),
            "6" => raw.len().checked_sub(2),
            _ => None,
        };
        if let Some(at) = at.filter(|a| *a >= 21) {
            let s = tok(raw.get(at));
            if s.len() == 1 && ("0"..="5").contains(&s) {
                return Some(at);
            }
        }
    }
    if tag == "Page" && v == "22" {
        return raw.len().checked_sub(1);
    }
    if tag == "ButtonGroup" && v == "22" && (raw.len() == 28 || raw.len() == 29) {
        return Some(raw.len() - 1);
    }
    tnum("DISPLAY_IMPORTANCE_AT", &format!("{tag} {v}"))
}
pub fn display_importance(tag: &str, raw: &[B]) -> String {
    display_importance_index(tag, raw)
        .and_then(|at| tstr("DISPLAY_IMPORTANCE", &js_opt(raw.get(at))))
        .map(|v| format!(" DisplayImportance=\"{v}\""))
        .unwrap_or_default()
}
fn row_actions_start(rec: &[B]) -> Option<usize> {
    rec.iter().position(|r| list(Some(r)).is_some_and(|r| is(r.first(), "22") && (is(r.get(5), "10") || is(r.get(5), "11"))))
}
fn stored_row_actions(rec: &[B], from: Option<usize>, table: bool) -> i64 {
    let Some(from) = from else { return 0 };
    let mut n = 0;
    for r in &rec[from..] {
        if !is_rec(Some(r)) {
            continue;
        }
        let r = r.list().unwrap();
        if is(r.first(), "22") && (is(r.get(5), "10") || (table && is(r.get(5), "11"))) {
            n += 1;
        } else if table && is(r.first(), "6") && (is(r.get(5), "0") || is(r.get(5), "2")) {
            n += 1;
            for (_, ch) in canon_companions(r) {
                if let Some(l) = ch.list() {
                    if matches!(companion_tag(l), Some("ContextMenu" | "ExtendedTooltip")) {
                        n += 1;
                    }
                }
            }
        }
    }
    n
}
/// A stored companion with `{0}` for its id: its id is allocated during export.
fn add_virtual_companions(rec: &[B], comp: &mut HashMap<&'static str, B>, before: Option<usize>, field: bool) {
    for (i, r) in rec.iter().enumerate() {
        if before.is_some_and(|b| i >= b) {
            continue;
        }
        let Some(l) = r.list() else { continue };
        let Some(id) = list(l.get(1)) else { continue };
        if id.len() != 1 || !is(id.first(), "0") || !is_str(l.get(6)) {
            continue;
        }
        if let Some(tag) = companion_tag(l) {
            if !comp.contains_key(tag) && ((i > 0 && is(rec.get(i - 1), "1")) || (field && addition(&js_opt(l.get(5))) == Some(tag))) {
                comp.insert(tag, r.clone());
            }
        }
    }
}
fn addition_source_slot(c: &[B]) -> Option<usize> {
    for i in (7..c.len()).rev() {
        if let Some(s) = list(c.get(i)).filter(|s| s.len() == 2) {
            if (digits(tok(s.first())) && js(&s[1]) == js_opt(c.get(5))) || (is(s.first(), "-1") && is(s.get(1), "-1")) {
                return Some(i);
            }
        }
    }
    None
}
fn nearest_table(ctx: &Ctx, id: &str) -> String {
    let mut order: Vec<(String, bool)> = Vec::new();
    fn walk(rec: &[B], order: &mut Vec<(String, bool)>) {
        for (cls, ch) in canon_children(rec) {
            let Some(r) = ch.list() else { continue };
            order.push((js_opt(at_c(r, &[1, 0])), cls.starts_with("143c00f7")));
            walk(r, order);
        }
    }
    if let Some(r) = list(ctx.tree.get(1)) {
        walk(r, &mut order);
    }
    let at = order.iter().position(|e| e.0 == id);
    let (after, before): (Vec<_>, Vec<_>) = match at {
        Some(a) => (order[a + 1..].to_vec(), order[..a].iter().rev().cloned().collect()),
        None => (order.clone(), Vec::new()),
    };
    after.into_iter().chain(before).find(|e| e.1).and_then(|e| ctx.items.get(&e.0).cloned()).unwrap_or_default()
}

// ---------------------------------------------------------------- companions

fn default_companion(ctx: &mut Ctx, w: &mut W, tag: &str, owner: &str, generated_child: bool, legacy_owner: bool) {
    let expected = if owner.is_empty() { String::new() } else { format!("{owner}{}", companion_suffix(tag)) };
    if ctx.item_by_name.is_none() {
        let mut m: HashMap<String, String> = HashMap::new();
        let mut keys: Vec<&String> = ctx.items.keys().filter(|k| digits(k)).collect();
        keys.sort_by(|a, b| key_order(a, b));
        for k in keys {
            m.entry(ctx.items[k].clone()).or_insert_with(|| k.clone());
        }
        ctx.item_by_name = Some(m);
    }
    let kept = if expected.is_empty() { None } else { ctx.item_by_name.as_mut().unwrap().remove(&expected) };
    let legacy = legacy_owner;
    let mut name = if kept.is_some() || legacy { expected.clone() } else { String::new() };
    if name.is_empty() && kept.is_none() && generated_child {
        if ctx.companion_names.is_none() {
            ctx.companion_names = Some(ctx.items.values().cloned().collect());
        }
        let mut next = ctx.next_companion_name.unwrap_or(1);
        let names = ctx.companion_names.as_mut().unwrap();
        while names.contains(&next.to_string()) {
            next += 1;
        }
        name = next.to_string();
        names.insert(name.clone());
        ctx.next_companion_name = Some(next + 1);
    }
    let id = match &kept {
        Some(k) => k.clone(),
        None => {
            let n = ctx.next_companion_id.unwrap_or(0) + 1;
            ctx.next_companion_id = Some(n);
            n.to_string()
        }
    };
    let attrs = format!(" name=\"{}\" id=\"{id}\"", esc_attr(&name));
    let Some(kind) = ["0", "1", "2"].into_iter().find(|k| addition(k) == Some(tag)) else {
        w.empty(tag, &attrs);
        return;
    };
    w.open(tag, &attrs);
    w.open("AdditionSource", "");
    w.leaf("Item", owner);
    w.leaf("Type", addition_type(kind).unwrap_or(""));
    w.close("AdditionSource");
    default_companion(ctx, w, "ContextMenu", &name, kept.is_none(), legacy_owner);
    default_companion(ctx, w, "ExtendedTooltip", &name, kept.is_none(), legacy_owner);
    w.close(tag);
}

pub fn companion(ctx: &mut Ctx, w: &mut W, tag: &str, rec: &[B], owner: Option<&str>) {
    // copied only when the id has to be replaced (before: two full copies of the record on every call)
    let mut owned: Option<Vec<B>> = None;
    if !is_rec_list(rec) {
        if let Some(n) = ctx.next_companion_id {
            ctx.next_companion_id = Some(n + 1);
            if rec.len() > 1 {
                let mut v = rec.to_vec();
                v[1] = B::L(vec![B::T((n + 1).to_string()), B::T(ITEM.into())]);
                owned = Some(v);
            }
        }
    }
    let rec: &[B] = owned.as_deref().unwrap_or(rec);
    let k = Rc::new(canon_of(rec));
    let mut c = k.c.clone();
    if is(c.first(), "21") {
        c = upgrade("cd5394d0", &c);
    }
    if is(c.first(), "10") || is(c.first(), "11") {
        c = upgrade("3d3cb80c", &c);
    }
    if is(c.first(), "4") && addition(&js_opt(c.get(5))).is_some() {
        c[0] = B::T("5".into());
        c.push(B::T("0".into()));
    }
    let c = Rc::new(c);
    let name = name_of(&c);
    let id = js_opt(at_c(rec, &[1, 0]));
    let attrs = format!(" name=\"{}\" id=\"{id}\"{}", esc_attr(&name), display_importance(tag, &k.c));
    let before = w.lines.len();
    w.open(tag, &attrs);
    let mark = w.lines.len();
    let mut d = Done::default();
    // the canonical record is shared (Rc): its children are not copied again for the closure (ST-38c)
    let kids = k.clone();
    d.set("ChildItems", move |ctx, w| children(ctx, w, &kids.children));
    color_props(ctx, tag, &c, &mut d, &k.c);
    let mut comp: HashMap<&'static str, B> = HashMap::new();
    for (_, r) in &k.companions {
        if let Some(t) = r.list().and_then(|l| companion_tag(l)) {
            comp.entry(t).or_insert_with(|| r.clone());
        }
    }
    if ctx.next_companion_id.is_some() {
        add_virtual_companions(rec, &mut comp, None, false);
    }
    let is_addition = addition(&js_opt(c.get(5))) == Some(tag);
    for t in ["ContextMenu", "ExtendedTooltip"] {
        let r = comp.get(t).cloned();
        let nm = name.clone();
        d.set(t, move |ctx, w| {
            if let Some(r) = r.as_ref().and_then(|r| r.list()) {
                companion(ctx, w, t, r, Some(&nm));
            } else if ctx.next_companion_id.is_some() && is_addition {
                default_companion(ctx, w, t, &nm, false, false);
            }
        });
    }
    if is_addition {
        let (c2, owner) = (c.clone(), owner.unwrap_or("").to_string());
        d.set("AdditionSource", move |ctx, w| {
            let source_id = addition_source_slot(&c2).map(|s| js_opt(at_c(&c2, &[s, 0])));
            if source_id.as_deref() == Some("-1") {
                return;
            }
            let source = match &source_id {
                None => owner.clone(),
                Some(s) => ctx.items.get(s).cloned().unwrap_or_else(|| format!("{s}:{ITEM}")),
            };
            w.open("AdditionSource", "");
            w.leaf("Item", &source);
            w.leaf("Type", addition_type(&js_opt(c2.get(5))).unwrap_or(""));
            w.close("AdditionSource");
        });
    }
    if let Some(uv) = k.user_visible.clone() {
        d.set("UserVisible", move |ctx, w| user_visible(ctx, w, &uv));
    }
    if is(c.first(), "12") || is(k.c.first(), "10") {
        let v = if is(k.c.first(), "10") { k.c.clone() } else { (*c).clone() };
        d.set("Title", move |_, w| decoration_title(w, &v));
    }
    let ev = if tag == "ExtendedTooltip" && is(k.c.first(), "10") { k.c.clone() } else { (*c).clone() };
    let tg = tag.to_string();
    d.set("Events", move |ctx, w| events_xml(ctx, w, &tg, &ev, Unknown::No));
    emit_props(ctx, w, tag, &c, &mut d, None);
    if w.lines.len() == mark {
        w.lines.truncate(before);
        w.d -= 1;
        w.empty(tag, &attrs);
        return;
    }
    w.close(tag);
}

pub fn children(ctx: &mut Ctx, w: &mut W, list: &[(String, B)]) {
    if list.is_empty() {
        return;
    }
    w.open("ChildItems", "");
    for (cls, rec) in list {
        if let Some(r) = rec.list() {
            element(ctx, w, cls, r);
        }
    }
    w.close("ChildItems");
}

/// A decoration's (and an extended tooltip's) title: `[22] = {1, {text}, formatted}`.
pub fn decoration_title(w: &mut W, c: &[B]) {
    let Some(v) = list(c.get(22)) else { return };
    let f = is(v.get(2), "1");
    if !w.local("Title", v.get(1), &format!(" formatted=\"{f}\""), Some("omit-items")) && f {
        w.empty("Title", " formatted=\"true\"");
    }
}

// ---------------------------------------------------------------- events

/// A table whose list events the export does not know.
#[derive(Clone, Copy, PartialEq)]
pub enum Unknown {
    No,
    All,
    Data,
}

/// `{n, (event, "before")×n, 1, 0, (event, 0, code[, "after", 1])×n}` of a borrowed form.
fn borrowed_events(x: &[B]) -> Option<Vec<(String, String, &'static str)>> {
    let n = if digits(tok(x.first())) { tok(x.first()).parse::<usize>().unwrap_or(0) } else { 0 };
    if x.len() < 3 + 2 * n || !is(x.get(1 + 2 * n), "1") || !is(x.get(2 + 2 * n), "0") {
        return None;
    }
    if n == 0 {
        return (x.len() == 3).then(Vec::new);
    }
    if x.len() < 3 + 5 * n || js(&x[3 + 2 * n]) != js(&x[1]) || !matches!(x[1], B::T(_)) {
        return None;
    }
    for k in 0..n {
        if !(matches!(&x[1 + 2 * k], B::T(s) if is_uuid(s)) && is_str(x.get(2 + 2 * k))) {
            return None;
        }
    }
    let mut after: HashMap<String, String> = HashMap::new();
    let mut mode: HashMap<String, String> = HashMap::new();
    let mut i = 3 + 2 * n;
    while i < x.len() {
        let B::T(u) = &x[i] else { return None };
        if !is_uuid(u) || !(is(x.get(i + 1), "0") || is(x.get(i + 1), "2")) {
            return None;
        }
        mode.insert(u.clone(), js_opt(x.get(i + 1)));
        if is(x.get(i + 2), "2") && is_str(x.get(i + 3)) {
            after.insert(u.clone(), s_of(x.get(i + 3)).unwrap_or("").to_string());
            i += 5;
        } else {
            i += 3;
        }
    }
    let mut out = Vec::new();
    for k in 0..n {
        let u = js(&x[1 + 2 * k]);
        let h = s_of(x.get(2 + 2 * k)).unwrap_or("");
        if !h.is_empty() {
            out.push((u.clone(), h.to_string(), if mode.get(&u).map(String::as_str) == Some("2") { "Override" } else { "Before" }));
        }
        if let Some(a) = after.get(&u).filter(|a| !a.is_empty()) {
            out.push((u.clone(), a.clone(), "After"));
        }
    }
    Some(out)
}
fn is_adopted(c: &[B]) -> bool {
    // plain form: an external file's form is never adopted
    let _ = c;
    false
}
/// The `uuid, "handler"` pairs of a record, breadth first, outside element records.
fn event_pairs(c: &[B], adopted: bool) -> Vec<(String, String, Option<&'static str>)> {
    let mut list = Vec::new();
    if is_adopted(c) {
        return list;
    }
    if adopted {
        // level by level: the record's own events before those of its type block, each with its call type
        let mut all: Option<Vec<(String, String, Option<&'static str>)>> = None;
        let mut level: Vec<&[B]> = vec![c];
        for _ in 0..3 {
            let mut next: Vec<&[B]> = Vec::new();
            for l in level {
                for b in l {
                    if let Some(x) = b.list().filter(|_| !is_rec(Some(b))) {
                        match borrowed_events(x) {
                            Some(be) => all.get_or_insert_with(Vec::new).extend(be.into_iter().map(|e| (e.0, e.1, Some(e.2)))),
                            None => next.push(x),
                        }
                    }
                }
            }
            level = next;
        }
        if let Some(all) = all {
            return all;
        }
    }
    let mut queue: Vec<&Vec<B>> = c.iter().filter(|x| x.list().is_some() && !is_rec(Some(x))).filter_map(|x| x.list()).collect();
    for _ in 0..3 {
        let mut next = Vec::new();
        for x in queue {
            if let Some(composed) = borrowed_events(x) {
                if composed.iter().any(|e| e.2 == "After") {
                    for e in composed {
                        list.push((e.0, e.1, None));
                    }
                    continue;
                }
            }
            let mut got = false;
            for j in 0..x.len().saturating_sub(1) {
                if let (B::T(u), Some(B::S(h))) = (&x[j], x.get(j + 1)) {
                    if is_uuid(u) && !h.is_empty() {
                        list.push((u.clone(), h.clone(), None));
                        got = true;
                    }
                }
            }
            if !got {
                for y in x {
                    if let Some(l) = y.list() {
                        if !is_rec(Some(y)) {
                            next.push(l);
                        }
                    }
                }
            }
        }
        queue = next;
    }
    list
}
fn form_holds_settings(ctx: &Ctx) -> bool {
    ctx.attrs.iter().any(|a| {
        a.fields.is_some()
            || pattern_type_names(ctx, a.rec.get(5)).unwrap_or_default().iter().any(|t| t.as_deref().is_some_and(|t| t.contains("DynamicList") || t.contains("ReportObject")))
    })
}
fn event_name(u: &str) -> Option<&'static str> {
    names("events").get(u)?.as_str()
}

pub fn events_xml(ctx: &mut Ctx, w: &mut W, tag: &str, c: &[B], unknown_list: Unknown) {
    let list = event_pairs(c, ctx.opts.adopted);
    if list.is_empty() {
        return;
    }
    w.open("Events", "");
    let mut used: HashMap<String, String> = HashMap::new();
    const BW_DOC: &str = "8a5894c9-d2ff-4c1d-b433-89cc352bbfbc";
    const BW_CAT: &str = "9cc34712-da5f-4faa-a653-343d2085fbe8";
    let main_object = if tag == "Form" { ctx.attrs_sorted().into_iter().find(|a| is(a.rec.get(10), "1")).cloned() } else { None };
    let main_types = main_object.as_ref().and_then(|a| pattern_type_names(ctx, a.rec.get(5)));
    let one = |re: &str| main_types.as_ref().is_some_and(|t| t.len() == 1 && t[0].as_deref().is_some_and(|x| x.starts_with(re)));
    let process_form = one("cfg:BusinessProcessObject.");
    let table_source = if tag == "Table" && is(at_c(c, &[11, 0]), "1") { ctx.attr(&js_opt(at_c(c, &[11, 1, 0]))) } else { None };
    let table_types = table_source.and_then(|a| pattern_type_names(ctx, a.rec.get(5)));
    let value_collection = table_types.as_ref().is_some_and(|t| t.len() == 1 && matches!(t[0].as_deref(), Some("v8:ValueTable" | "v8:ValueTree")));
    let document_form = one("cfg:DocumentObject.");
    let processor_form = one("cfg:DataProcessorObject.");
    let catalog_form = one("cfg:CatalogObject.");
    let unresolved_external_type = main_types.as_ref().is_some_and(|t| t.len() == 1 && t[0].is_none());
    const WRITE_AT_SERVER: &str = "bf0ac0e1-bcbb-4dfe-8fc4-0b1923b461a6";
    const OTHER_WRITE_AT_SERVER: &str = "8f42e083-be92-4102-b1f0-fa58452c1a63";
    if tag == "Form" && list.iter().any(|e| e.0 == WRITE_AT_SERVER) && list.iter().any(|e| e.0 == OTHER_WRITE_AT_SERVER) {
        used.insert("BeforeWriteAtServer".into(), (if document_form { OTHER_WRITE_AT_SERVER } else { WRITE_AT_SERVER }).into());
    }
    if catalog_form && list.iter().any(|e| e.0 == BW_DOC) && list.iter().any(|e| e.0 == BW_CAT) {
        used.insert("BeforeWrite".into(), BW_CAT.into());
    }
    const SPREADSHEET_WRITE: &str = "b7646583-04d3-4905-8f04-8985914bd1b7";
    let holds = |u: &str| list_contains(c.get(40), u);
    let mut top_spreadsheet_write = tag == "SpreadSheetDocumentField" && holds(SPREADSHEET_WRITE);
    const INSIDE_DRAG_CHECK: &str = "42e99a57-7fb6-4457-a5c9-7087fb362737";
    let mut planner_outer = tag == "PlannerField" && holds(INSIDE_DRAG_CHECK);
    let has_main = ctx.main_attr.is_some() || main_object.is_some();
    for (u, h, call) in &list {
        let u = u.as_str();
        let mut name: Option<String> = (if tag == "PlannerField" { tstr("PLANNER_EVENTS", u) } else { None })
            .or_else(|| event_name(u))
            .or_else(|| tstr("EXTRA_EVENTS", u))
            .map(String::from);
        if top_spreadsheet_write && u == SPREADSHEET_WRITE {
            name = Some(u.into());
            top_spreadsheet_write = false;
        }
        if planner_outer && u == INSIDE_DRAG_CHECK {
            name = Some(u.into());
            planner_outer = false;
        }
        if ctx.opts.v85 && document_form && u == BW_CAT {
            name = Some(u.into());
        }
        if tag == "Form" && u == OTHER_WRITE_AT_SERVER && catalog_form {
            name = Some(u.into());
        }
        if event_name(u).is_none() {
            if let Some(n) = &name {
                if used.get(n).is_some_and(|x| x != u) {
                    name = Some(u.into());
                }
            }
        }
        if let Some(n) = &name {
            used.entry(n.clone()).or_insert_with(|| u.to_string());
        }
        if tag == "CalendarField" && u == "2feb1ee9-b750-4352-bb4c-67ba1c608dc6" {
            name = Some("Selection".into());
        }
        if tag == "ChartField" && u == "97b47b15-7987-4fb4-915f-3ed53d69adfa" {
            name = Some("OnActivate".into());
        }
        if tag == "GraphicalSchemaField" && u == "83c14f85-ab1f-4c77-bd3b-81970b72543b" {
            name = Some("OnActivate".into());
        }
        if tag == "Form" && event_name(u).is_none() && tstr("EXTRA_EVENTS", u).is_some_and(|e| OBJECT_WRITE_EVENTS.contains(&e)) && (processor_form || unresolved_external_type || !has_main) {
            name = Some(u.into());
        }
        if tag == "Form" && FORM_SETTINGS_EVENTS.contains(&u) && event_name(u).is_none() && !form_holds_settings(ctx) {
            name = Some(u.into());
        }
        if u == BUSINESS_PROCESS_BEFORE_START && (tag != "Form" || !process_form) {
            name = Some(u.into());
        }
        if value_collection && name.as_deref() == Some("OnGetDataAtServer") {
            name = Some(u.into());
        }
        if tag == "Table" && name.as_deref() == Some("OnHover") && !ctx.opts.v85 {
            name = Some(u.into());
        }
        if unknown_list == Unknown::All || (unknown_list == Unknown::Data && name.as_deref() != Some("OnChange")) {
            name = Some(u.into());
        }
        if name.is_none() {
            ctx.note(format!("{tag}: событие {u}"));
        }
        let n = name.unwrap_or_else(|| u.to_string());
        let ct = call.map(|c| format!(" callType=\"{c}\"")).unwrap_or_default();
        w.leaf_a("Event", h, &format!(" name=\"{}\"{ct}", esc_attr(&n)));
    }
    w.close("Events");
}
fn list_contains(x: Option<&B>, u: &str) -> bool {
    list(x).is_some_and(|l| l.iter().any(|y| matches!(y, B::T(s) if s == u)))
}

pub fn user_visible(ctx: &mut Ctx, w: &mut W, v: &B) {
    fn bool_of(cell: Option<&B>) -> Option<&'static str> {
        let c = list(cell)?;
        if c.len() == 2 && s_of(c.first()) == Some("B") {
            return match tok(c.get(1)) {
                "1" => Some("true"),
                "0" => Some("false"),
                _ => None,
            };
        }
        None
    }
    let bad = |ctx: &mut Ctx| ctx.note(format!("UserVisible {}", ser(v)));
    let Some(vl) = v.list() else { return bad(ctx) };
    let block = list(vl.get(1));
    let common = block.and_then(|b| bool_of(b.get(1)));
    let ok = is(vl.first(), "0") && vl.len() == 2 && common.is_some() && block.is_some_and(|b| is(b.first(), "0") && digits(tok(b.get(2))) && b.len() == 3 + 2 * tok(b.get(2)).parse::<usize>().unwrap_or(usize::MAX / 4));
    if !ok {
        return bad(ctx);
    }
    let block = block.unwrap();
    let mut roles = Vec::new();
    let mut i = 3;
    while i < block.len() {
        let empty_role = is(block.get(i), NIL);
        let id = js(&block[i]);
        let name = ctx.opts.ref_name(&id).or_else(|| if is_uuid(&id) { Some(id.clone()) } else { None });
        let value = bool_of(block.get(i + 1));
        if value.is_none() || (!empty_role && !name.as_deref().is_some_and(|n| n.starts_with("Role.") || is_uuid(n))) {
            return bad(ctx);
        }
        roles.push((if empty_role { String::new() } else { name.unwrap() }, value.unwrap()));
        i += 2;
    }
    let common = common.unwrap();
    if common == "true" && roles.is_empty() {
        return;
    }
    w.open("UserVisible", "");
    w.leaf("xr:Common", common);
    for (r, v) in roles {
        w.leaf_a("xr:Value", v, &format!(" name=\"{}\"", esc_attr(&r)));
    }
    w.close("UserVisible");
}

// ---------------------------------------------------------------- pictures

pub fn is_picture(a: &B) -> bool {
    let Some(a) = a.list() else { return false };
    let v = tok(a.first());
    let shape = (v == "4" && a.len() >= 9) || (v == "3" && (a.len() == 8 || (a.len() == 9 && is(a.get(1), "3") && is(a.get(8), "0"))));
    let int = |x: Option<&B>| {
        let s = tok(x);
        let s = s.strip_prefix('-').unwrap_or(s);
        !s.is_empty() && digits(s)
    };
    shape && int(a.get(4)) && int(a.get(5)) && matches!(a.get(1), Some(B::T(_))) && is_list(a.get(2))
}
pub fn picture_ext_pub(b: &[u8]) -> &'static str {
    picture_ext(b)
}
fn picture_ext(b: &[u8]) -> &'static str {
    let h = |i: usize| b.get(i).copied().unwrap_or(0xFFFF_u16 as u8);
    if b.len() >= 4 && h(0) == 0x89 && h(1) == 0x50 && h(2) == 0x4e && h(3) == 0x47 {
        return "png";
    }
    if b.len() >= 3 && h(0) == 0x47 && h(1) == 0x49 && h(2) == 0x46 {
        return "gif";
    }
    if b.len() >= 2 && h(0) == 0xff && h(1) == 0xd8 {
        return "jpg";
    }
    if b.len() >= 2 && h(0) == 0x42 && h(1) == 0x4d {
        return "bmp";
    }
    if b.len() >= 4 && h(0) == 0 && h(1) == 0 && h(2) == 1 && h(3) == 0 {
        return "ico";
    }
    if b.len() >= 2 && h(0) == 0x50 && h(1) == 0x4b {
        return "zip";
    }
    let head: String = b.iter().take(200).map(|&c| c as char).collect();
    if head.contains("<svg") || (head.contains("<?xml") && head.contains("svg")) {
        return "svg";
    }
    "png"
}
#[derive(Clone)]
pub struct Pic {
    pub r#ref: Option<String>,
    pub file: Option<(String, Vec<u8>)>,
    pub transparent: bool,
    pub pixel: Option<(String, String)>,
}
fn std_picture(id: &str) -> Option<&'static str> {
    tstr("STD_PICTURE_NUM", id).or_else(|| tstr("STD_PICTURE_UUID", id))
}
pub fn picture_value(p: Option<&B>, prop: &str, no_config: bool) -> Option<Pic> {
    let pb = p?;
    if !is_picture(pb) {
        return None;
    }
    let p = pb.list()?;
    if is(p.get(1), "0") {
        return None;
    }
    let transparent = is(p.get(6), "1");
    let pixel = (digits(tok(p.get(4))) && digits(tok(p.get(5)))).then(|| (js_opt(p.get(4)), js_opt(p.get(5))));
    match tok(p.get(1)) {
        "1" => {
            let r = list(p.get(2))?;
            if r.len() == 1 && is(r.first(), "0") {
                return Some(Pic { r#ref: Some("0".into()), file: None, transparent, pixel });
            }
            let rf = if r.len() == 1 {
                std_picture(&js(&r[0])).map(|n| format!("StdPicture.{n}"))
            } else {
                let u = js_opt(r.get(1));
                Some(match tstr("STD_PICTURE_UUID", &u) {
                    Some(n) => format!("StdPicture.{n}"),
                    None => format!("0:{u}"),
                })
            };
            if no_config && rf.as_deref().is_some_and(|r| r.starts_with("0:")) {
                return None;
            }
            rf.map(|r| Pic { r#ref: Some(r), file: None, transparent, pixel })
        }
        "3" => {
            fn find(x: &B) -> Option<&str> {
                match x {
                    B::B64(s) => Some(s),
                    B::L(l) => l.iter().find_map(find),
                    _ => None,
                }
            }
            let blob = p.get(7).and_then(find)?;
            let data = crate::from_bin::b64(blob);
            let name = format!("{prop}.{}", picture_ext(&data));
            Some(Pic { r#ref: None, file: Some((name, data)), transparent, pixel })
        }
        _ => None,
    }
}
pub fn picture_xml(w: &mut W, v: &Pic, tag: &str) {
    w.open(tag, "");
    match (&v.r#ref, &v.file) {
        (Some(r), _) => w.leaf("xr:Ref", r),
        (None, Some((n, _))) => w.leaf("xr:Abs", n),
        _ => {}
    }
    w.leaf("xr:LoadTransparent", if v.transparent { "true" } else { "false" });
    if let Some((x, y)) = &v.pixel {
        let tabs = "\t".repeat(w.d);
        w.lines.push(format!("{tabs}<xr:TransparentPixel x=\"{x}\" y=\"{y}\"/>"));
    }
    w.close(tag);
}
fn picture_props(tag: &str) -> Vec<String> {
    let Some(kind) = t("PROPS").get("kinds").and_then(|k| k.get(tag)) else { return Vec::new() };
    let props = kind.get("props");
    kind.get("order")
        .and_then(|o| o.as_array())
        .map(|o| {
            o.iter()
                .filter_map(|x| x.as_str())
                .filter(|n| n.ends_with("Picture") && *n != "PictureColor" && props.and_then(|p| p.get(*n)).and_then(|p| p.get("kind")).and_then(|k| k.as_str()) == Some("complex"))
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}
fn picture_cells(tag: &str, count: usize, pn: &str) -> Option<Option<usize>> {
    match (tag, count) {
        ("PictureField", 3) => Some(match pn {
            "HeaderPicture" => Some(0),
            "ValuesPicture" => Some(2),
            _ => None,
        }),
        ("CheckBoxField", 2) => Some((pn == "HeaderPicture").then_some(0)),
        _ => None,
    }
}

// ---------------------------------------------------------------- choice values

#[derive(Clone, Debug)]
pub enum Choice {
    Nil,
    Lit(String, String),
    Array(Vec<(Option<B>, Choice)>),
    ValueList(Vec<(String, String, Choice)>),
    Period(String, String, String),
}
fn choice_date(v: Option<&B>) -> Option<String> {
    let s = tok(v);
    (s.len() == 14 && digits(s)).then(|| format!("{}-{}-{}T{}:{}:{}", &s[0..4], &s[4..6], &s[6..8], &s[8..10], &s[10..12], &s[12..14]))
}
const STANDARD_PERIOD_VARIANTS: &[&str] = &[
    "Custom", "Today", "ThisWeek", "ThisTenDays", "ThisMonth", "ThisQuarter", "ThisHalfYear", "ThisYear",
    "FromBeginningOfThisWeek", "FromBeginningOfThisTenDays", "FromBeginningOfThisMonth",
    "FromBeginningOfThisQuarter", "FromBeginningOfThisHalfYear", "FromBeginningOfThisYear",
    "Yesterday", "LastWeek", "LastTenDays", "LastMonth", "LastQuarter", "LastHalfYear", "LastYear",
    "LastWeekTillSameWeekDay", "LastTenDaysTillSameDayNumber", "LastMonthTillSameDate",
    "LastQuarterTillSameDate", "LastHalfYearTillSameDate", "LastYearTillSameDate", "Tomorrow",
    "NextWeek", "NextTenDays", "NextMonth", "NextQuarter", "NextHalfYear", "NextYear",
    "NextWeekTillSameWeekDay", "NextTenDaysTillSameDayNumber", "NextMonthTillSameDate",
    "NextQuarterTillSameDate", "NextHalfYearTillSameDate", "NextYearTillSameDate",
    "TillEndOfThisWeek", "TillEndOfThisTenDays", "TillEndOfThisMonth", "TillEndOfThisQuarter",
    "TillEndOfThisHalfYear", "TillEndOfThisYear", "Last7Days", "Next7Days", "Month",
];
fn choice_literal(val: Option<&B>) -> Option<Choice> {
    let v = list(val)?;
    let k = s_of(v.first())?;
    match k {
        "S" => s_of(v.get(1)).map(|s| Choice::Lit("xs:string".into(), s.into())),
        "N" => Some(Choice::Lit("xs:decimal".into(), js_opt(v.get(1)))),
        "B" => Some(Choice::Lit("xs:boolean".into(), (if is(v.get(1), "1") { "true" } else { "false" }).into())),
        "D" => choice_date(v.get(1)).map(|d| Choice::Lit("xs:dateTime".into(), d)),
        "U" => Some(Choice::Nil),
        "#" => {
            let u = js_opt(v.get(1));
            if u == VALUE_LIST_TYPE {
                let l = list(v.get(2))?;
                if !is(l.first(), "6") || !is(l.get(1), VALUE_LIST_ITEM) {
                    return None;
                }
                let rows = list(l.get(4))?;
                if js_opt(rows.first()) != (rows.len() - 1).to_string() {
                    return None;
                }
                let mut items = Vec::new();
                for row in &rows[1..] {
                    let row = row.list()?;
                    if !is(row.first(), VALUE_LIST_ITEM) {
                        return None;
                    }
                    let e = list(row.get(1))?;
                    let pres = s_of(e.first())?;
                    if !digits(tok(e.get(1))) {
                        return None;
                    }
                    items.push((pres.to_string(), js_opt(e.get(1)), choice_literal(e.get(2))?));
                }
                return Some(Choice::ValueList(items));
            }
            if u == "2fdc88ec-7c9b-43cd-8ba5-873f043bdd88" {
                let p = list(v.get(2)).filter(|p| p.len() == 3)?;
                let variant = STANDARD_PERIOD_VARIANTS.get(tok(p.first()).parse::<usize>().ok()?)?;
                let start = choice_date(p.get(1))?;
                let mut end = choice_date(p.get(2))?;
                if !is(p.get(2), "00010101000000") {
                    end = format!("{}23:59:59", &end[..11]);
                }
                return Some(Choice::Period(variant.to_string(), format!("{}00:00:00", &start[..11]), end));
            }
            let e = t("SYSTEM_ENUM_VALUES").get(&u)?;
            let ty = e.get("type")?.as_str()?;
            let vals = e.get("values")?;
            let key = js_opt(v.get(2));
            let name = match vals {
                serde_json::Value::Array(a) => key.parse::<usize>().ok().and_then(|i| a.get(i)).and_then(|x| x.as_str()),
                o => o.get(&key).and_then(|x| x.as_str()),
            }?;
            Some(Choice::Lit(ty.into(), name.into()))
        }
        _ => None,
    }
}
fn choice_value(ctx: &Ctx, v: &[B]) -> Option<Choice> {
    let (lit, val, ty, u) = (v.get(1), v.get(2), js_opt(v.get(3)), js_opt(v.get(4)));
    let vl = list(val)?;
    if s_of(vl.first()) == Some("#") && is(vl.get(1), "4500381b-db30-4a10-9db4-990038032acf") {
        if let Some(arr) = list(vl.get(2)) {
            let n = num(arr.first()).unwrap_or(0.0) as usize;
            let mut out = Vec::new();
            for i in 0..n {
                let e = list(arr.get(1 + i))?;
                let inner = list(e.get(2))?;
                out.push((inner.get(5).cloned(), choice_value(ctx, inner)?));
            }
            return Some(Choice::Array(out));
        }
    }
    if is(lit, "1") || (vl.len() == 2 && is_str(vl.first()) && s_of(vl.first()) != Some("U") && ty == NIL) {
        return choice_literal(val);
    }
    let k0 = s_of(vl.first());
    let reference = k0 == Some("U") || (is(lit, "0") && matches!(k0, Some("S" | "N")) && ty != NIL && u != NIL && is_uuid(&ty) && is_uuid(&u));
    if k0 == Some("U") && ty == NIL && u == NIL {
        return Some(Choice::Lit("xr:DesignTimeRef".into(), String::new()));
    }
    if reference && ctx.opts.has_ref_names() {
        if let Some(rn) = ctx.opts.ref_name_typed(&u, &ty) {
            return Some(Choice::Lit("xr:DesignTimeRef".into(), rn));
        }
    }
    if reference && u == NIL {
        let etn = ctx.opts.type_name(&ty);
        let een = ctx.opts.member(&[B::T("0".into()), B::T(ty.clone())]).or_else(|| etn.as_deref().and_then(|t| t.strip_prefix("cfg:EnumRef.")).map(String::from));
        if let Some(e) = een {
            return Some(Choice::Lit("xr:DesignTimeRef".into(), format!("Enum.{e}.EmptyRef")));
        }
        if let Some(c) = etn.as_deref().and_then(|t| crate::re!(r"^cfg:([A-Za-z]+)Ref\.(.+)$").captures(t)) {
            return Some(Choice::Lit("xr:DesignTimeRef".into(), format!("{}.{}.EmptyRef", &c[1], &c[2])));
        }
    }
    if reference {
        let en = ctx.opts.member(&[B::T("0".into()), B::T(ty.clone())]);
        let ev = ctx.opts.member(&[B::T("0".into()), B::T(u.clone())]);
        if let (Some(en), Some(ev)) = (en, ev) {
            return Some(Choice::Lit("xr:DesignTimeRef".into(), format!("Enum.{en}.EnumValue.{ev}")));
        }
        if ty != NIL && is_uuid(&ty) && is_uuid(&u) {
            return Some(Choice::Lit("xr:DesignTimeRef".into(), format!("{ty}.{u}")));
        }
    }
    None
}
fn choice_value_xml(w: &mut W, presentation: Option<&B>, cv: &Choice) {
    if !w.local("Presentation", presentation, "", Some("omit-property")) {
        w.empty("Presentation", "");
    }
    choice_inner_xml(w, "Value", cv);
}
fn choice_inner_xml(w: &mut W, tag: &str, cv: &Choice) {
    match cv {
        Choice::Nil => w.empty(tag, " xsi:nil=\"true\""),
        Choice::Array(a) => {
            w.open(tag, " xsi:type=\"v8:FixedArray\"");
            for (p, v) in a {
                w.open("v8:Value", " xsi:type=\"FormChoiceListDesTimeValue\"");
                choice_value_xml(w, p.as_ref(), v);
                w.close("v8:Value");
            }
            w.close(tag);
        }
        Choice::ValueList(items) => {
            if items.is_empty() {
                return w.empty(tag, " xsi:type=\"xr:ValueList\"");
            }
            w.open(tag, " xsi:type=\"xr:ValueList\"");
            for (p, check, v) in items {
                w.open("xr:Item", "");
                w.leaf("xr:Presentation", p);
                w.leaf("xr:CheckState", check);
                choice_inner_xml(w, "xr:Value", v);
                w.close("xr:Item");
            }
            w.close(tag);
        }
        Choice::Period(variant, s, e) => {
            w.open(tag, " xsi:type=\"v8:StandardPeriod\"");
            w.leaf_a("v8:variant", variant, " xsi:type=\"v8:StandardPeriodVariant\"");
            if variant == "Custom" {
                w.leaf("v8:startDate", s);
                w.leaf("v8:endDate", e);
            }
            w.close(tag);
        }
        Choice::Lit(ty, v) => w.leaf_a(tag, v, &format!(" xsi:type=\"{ty}\"")),
    }
}
fn choice_list_cell(c: &[B], tag: &str) -> Option<Vec<B>> {
    let radio = tag == "RadioButtonField";
    let flat = if radio && is(at_c(c, &[39, 0]), "8") && is(at_c(c, &[39, 1, 0]), "3") { list(at_c(c, &[39, 1])).cloned() } else { None };
    if (radio && (is(c.first(), "30") || is(c.first(), "32"))) || (tag == "InputField" && is(c.first(), "30") && is(at_c(c, &[39, 0]), "26")) {
        if let Some(l) = list(at_c(c, &[39, 1])) {
            let n = tok(l.get(1));
            if is(l.first(), "1") && digits(n) && l.len() == 2 + 2 * n.parse::<usize>().unwrap_or(0) && s_of(l.get(2)) == Some("") && is(at_c(l, &[3, 1]), CHOICE_ITEM_UUID) {
                return Some(l.clone());
            }
        }
    }
    for x in c {
        let mut a = x.list().cloned();
        if let Some(l) = &a {
            if digits(tok(l.first())) && is(at_c(l, &[1, 0]), "3") && !is(l.first(), "3") && is_list(l.get(1)) {
                a = list(l.get(1)).cloned();
            }
        }
        if let (Some(f), Some(l)) = (&flat, &a) {
            if f == l {
                if let Some(inner) = list(l.get(2)) {
                    let mut v = vec![l[0].clone(), l[1].clone()];
                    v.extend(inner.iter().cloned());
                    a = Some(v);
                }
            }
        }
        if let Some(a) = a {
            if is(a.first(), "3") && digits(tok(a.get(1))) && s_of(a.get(2)) == Some("") && list(a.get(3)).is_some_and(|x| is_str(x.first()) && is(x.get(1), CHOICE_ITEM_UUID)) {
                return Some(a);
            }
        }
    }
    None
}
fn choice_list_xml(ctx: &mut Ctx, w: &mut W, cell: &[B], item: &str) -> bool {
    let n = num(cell.get(1)).unwrap_or(0.0) as usize;
    let mut items = Vec::new();
    for i in 0..n {
        let Some(it) = list(cell.get(3 + 2 * i)) else { return false };
        let Some(inner) = list(it.get(2)) else { return false };
        let Some(cv) = choice_value(ctx, inner) else { return false };
        items.push((inner.get(5).cloned(), cv, picture_value(inner.get(6), "Picture", ctx.opts.unresolved_type.is_some())));
    }
    w.open("ChoiceList", "");
    for (p, cv, pic) in items {
        w.open("xr:Item", "");
        w.empty("xr:Presentation", "");
        w.leaf("xr:CheckState", "0");
        w.open("xr:Value", " xsi:type=\"FormChoiceListDesTimeValue\"");
        choice_value_xml(w, p.as_ref(), &cv);
        if let Some(pic) = pic {
            picture_xml(w, &pic, "Picture");
            if let Some((n, d)) = pic.file {
                ctx.files.push((format!("Items/{item}/{n}"), d));
            }
        }
        w.close("xr:Value");
        w.close("xr:Item");
    }
    w.close("ChoiceList");
    true
}

// ---------------------------------------------------------------- links, titles

fn cells_text(cells: &[B]) -> String {
    cells.iter().map(|x| x.list().map(|l| l.iter().map(js).collect::<Vec<_>>().join(":")).unwrap_or_default()).collect::<Vec<_>>().join("/")
}
fn choice_params(ctx: &Ctx, c0: &[B], d: &mut Done) {
    let mut found: Option<(Vec<B>, usize)> = None;
    'o: for sub in c0 {
        let Some(sub) = sub.list() else { continue };
        if is_rec_list(sub) {
            continue;
        }
        for (i, x) in sub.iter().enumerate() {
            if let Some(l) = x.list() {
                if (is(l.first(), "5006") || is(l.first(), "5004")) && digits(tok(l.get(1))) {
                    found = Some((sub.clone(), i));
                    break 'o;
                }
            }
        }
    }
    let Some((c, k)) = found else { return };
    let links = c[k].list().unwrap().clone();
    let n = num(links.get(1)).unwrap_or(0.0) as usize;
    if n > 0 {
        let mut items = Some(Vec::new());
        let mut p = 2;
        for _ in 0..n {
            let m = num(links.get(p + 1)).unwrap_or(0.0) as usize;
            let cells: Vec<B> = links.iter().skip(p + 2).take(m).cloned().collect();
            let change = js_opt(links.get(p + 2 + m));
            if !(is_str(links.get(p)) && m > 0 && cells.len() == m && cells.iter().all(|x| x.list().is_some()) && (change == "0" || change == "1")) {
                items = None;
                break;
            }
            let steps = path_steps(m, &cells, &[]);
            let path = data_path(ctx, Some(&steps)).unwrap_or_else(|| cells_text(&cells));
            items.as_mut().unwrap().push((s_of(links.get(p)).unwrap_or("").to_string(), path, if change == "1" { "DontChange" } else { "Clear" }));
            p += 3 + m;
        }
        if let Some(items) = items {
            d.set("ChoiceParameterLinks", move |_, w| {
                w.open("ChoiceParameterLinks", "");
                for (n, p, ch) in &items {
                    w.open("xr:Link", "");
                    w.leaf("xr:Name", n);
                    w.leaf_a("xr:DataPath", p, " xsi:type=\"xs:string\"");
                    w.leaf("xr:ValueChange", ch);
                    w.close("xr:Link");
                }
                w.close("ChoiceParameterLinks");
            });
        }
    }
    if let Some(pr) = list(c.get(k + 1)) {
        let np = num(pr.get(1)).unwrap_or(0.0) as usize;
        if is(pr.first(), "0") && digits(tok(pr.get(1))) && np > 0 {
            type Param = (String, Option<B>, Option<Choice>);
            let mut out: Option<Vec<Param>> = Some(Vec::new());
            for q in 0..np {
                let (nm, it) = (s_of(pr.get(2 + 2 * q)), list(pr.get(3 + 2 * q)));
                let (Some(nm), Some(it)) = (nm, it) else {
                    out = None;
                    break;
                };
                if it.len() == 1 && s_of(it.first()) == Some("U") {
                    out.as_mut().unwrap().push((nm.into(), None, None));
                    continue;
                }
                let Some(inner) = list(it.get(2)) else {
                    out = None;
                    break;
                };
                let Some(cv) = choice_value(ctx, inner) else {
                    out = None;
                    break;
                };
                out.as_mut().unwrap().push((nm.into(), inner.get(5).cloned(), Some(cv)));
            }
            if let Some(list) = out {
                d.set("ChoiceParameters", move |_, w| {
                    w.open("ChoiceParameters", "");
                    for (n, p, cv) in &list {
                        w.open("app:item", &format!(" name=\"{}\"", esc_attr(n)));
                        match cv {
                            None => w.empty("app:value", " xsi:nil=\"true\""),
                            Some(cv) => {
                                w.open("app:value", " xsi:type=\"FormChoiceListDesTimeValue\"");
                                choice_value_xml(w, p.as_ref(), cv);
                                w.close("app:value");
                            }
                        }
                        w.close("app:item");
                    }
                    w.close("ChoiceParameters");
                });
            }
        }
    }
    if let Some(tl) = list(c.get(k + 16)) {
        let tm = num(tl.get(1)).unwrap_or(0.0);
        if is(tl.first(), "3") && tm > 0.0 {
            let tm = tm as usize;
            let cells: Vec<B> = tl.iter().skip(2).take(tm).cloned().collect();
            let item = js_opt(tl.get(2 + tm));
            if cells.len() == tm && cells.iter().all(|x| x.list().is_some()) && digits(&item) && matches!(tl.get(2 + tm), Some(B::T(_))) {
                let steps = path_steps(tm, &cells, &[]);
                let path = data_path(ctx, Some(&steps)).unwrap_or_else(|| cells_text(&cells));
                d.set("TypeLink", move |_, w| {
                    w.open("TypeLink", "");
                    w.leaf("xr:DataPath", &path);
                    w.leaf("xr:LinkItem", &item);
                    w.close("TypeLink");
                });
            }
        }
    }
}
fn title_data_path(ctx: &Ctx, tag: &str, c: &[B], d: &mut Done) {
    let Some(sub) = list(c.get(20)) else { return };
    if is_rec(c.get(20)) {
        return;
    }
    let at = tnum("TITLE_PATH_AT", tag).unwrap_or(usize::MAX);
    if let Some(path) = list(sub.get(at)) {
        let n0 = tok(path.first());
        if !n0.is_empty() && !n0.starts_with('0') && digits(n0) && path.len() == n0.parse::<usize>().unwrap_or(0) + 1 && is_list(path.get(1)) {
            let mut title = data_path(ctx, sub.get(at));
            if title.is_none() && n0 == "1" && list(path.get(1)).is_some_and(|l| l.len() == 1 && digits(tok(l.first()))) {
                title = Some(js_opt(at_c(path, &[1, 0])));
            }
            if let Some(t) = title {
                d.set("TitleDataPath", move |_, w| w.leaf("TitleDataPath", &t));
                return;
            }
        }
    }
    for x in sub {
        let Some(l) = x.list() else { continue };
        if l.len() < 3 || !digits(tok(l.first())) || !list(l.get(1)).is_some_and(|i| i.len() == 1) {
            continue;
        }
        if !list(l.last()).is_some_and(|last| is(last.first(), "100000000")) {
            continue;
        }
        if let Some(p) = data_path(ctx, Some(x)) {
            d.set("TitleDataPath", move |_, w| w.leaf("TitleDataPath", &p));
        }
        return;
    }
}

// ---------------------------------------------------------------- an element

fn field_command_name(tag: &str, u: &str) -> Option<&'static str> {
    t("FIELD_COMMANDS").get(tag).and_then(|m| m.get(u)).and_then(|v| v.as_str()).or_else(|| named_command(u)).or_else(|| extra_command(u)).or_else(|| learned_command(u))
}

pub fn element(ctx: &mut Ctx, w: &mut W, cls: &str, rec: &[B]) {
    let k = Rc::new(canon_of(rec));
    let cls8 = &cls[..cls.len().min(8)];
    let mut c = upgrade(cls8, &k.c);
    let tag = tag_of(cls, &c);
    let csrc = if matches!(tag, Some("ButtonGroup" | "CommandBar" | "Popup")) { command_source(ctx, rec) } else { None };
    if csrc.is_some() && !is_list(c.get(20)) {
        let at = c.len().min(20);
        c.insert(at, B::T("0".into()));
    }
    let c = Rc::new(c);
    let name = name_of(&c);
    let id = js_opt(at_c(rec, &[1, 0]));
    let Some(tag) = tag else {
        ctx.note(format!("элемент «{name}» неизвестного вида ({cls} {}) пропущен", js_opt(c.get(5))));
        return;
    };
    if tag == "ContextMenu" || tag == "AutoCommandBar" {
        return companion(ctx, w, tag, rec, None);
    }
    if tag == "RepresentableDocumentField" {
        if !ctx.opts.version.is_empty() && ctx.opts.version != "2.22" {
            return ctx.note(format!("{tag} требует формат 2.22"));
        }
        if !is(k.c.first(), "48") || !is(at_c(&k.c, &[39, 0]), "0") || list(k.c.get(39)).map_or(0, |l| l.len()) != 13 {
            return ctx.note(format!("{tag}: неподдерживаемая запись"));
        }
    }
    if addition(&js_opt(c.get(5))) == Some(tag) && cls8 == "c5259a1d" {
        let owner = nearest_table(ctx, &id);
        return companion(ctx, w, tag, rec, Some(&owner));
    }
    w.open(tag, &format!(" name=\"{}\" id=\"{id}\"{}", esc_attr(&name), display_importance(tag, &k.c)));
    let field = tag.ends_with("Field");
    let decoration = tag.ends_with("Decoration");
    let table = tag == "Table";
    let action_start = if ctx.opts.v85 && (field || table) { row_actions_start(rec) } else { None };
    let mut comp: HashMap<&'static str, B> = HashMap::new();
    for (i, r) in &k.companions {
        if let Some(t) = r.list().and_then(|l| companion_tag(l)) {
            if !comp.contains_key(t) && action_start.is_none_or(|a| *i < a) {
                comp.insert(t, r.clone());
            }
        }
    }
    if ctx.next_companion_id.is_some() {
        add_virtual_companions(rec, &mut comp, action_start, field);
    }
    let mut d = Done::default();
    let pic_props = picture_props(tag);
    if !pic_props.is_empty() {
        let mut found: Vec<B> = Vec::new();
        if tag != "InputField" {
            fn scan(a: &[B], found: &mut Vec<B>) {
                for v in a {
                    if is_picture(v) {
                        found.push(v.clone());
                    } else if let Some(l) = v.list() {
                        if !is_rec(Some(v)) {
                            scan(l, found);
                        }
                    }
                }
            }
            scan(rec, &mut found);
        }
        let no_config = ctx.opts.unresolved_type.is_some() && tag != "PictureDecoration";
        for (j, pn) in pic_props.iter().enumerate() {
            let cell = if tag == "InputField" {
                t("INPUT_FIELD_PICTURES").get(pn).map(path_of).and_then(|p| at_c(&k.c, &p))
            } else {
                let idx = match picture_cells(tag, found.len(), pn) {
                    Some(i) => i,
                    None => Some(j),
                };
                idx.and_then(|i| found.get(i))
            };
            let pv = picture_value(cell, pn, no_config);
            let (pn2, nm) = (pn.clone(), name.clone());
            d.set(pn, move |ctx, w| {
                let Some(pv) = &pv else { return };
                picture_xml(w, pv, &pn2);
                if let Some((n, data)) = &pv.file {
                    ctx.files.push((format!("Items/{nm}/{n}"), data.clone()));
                }
            });
        }
    }
    if tag != "Button" && !table && !decoration && cls8 == "77ffcc29" {
        let (c2, tg) = (c.clone(), tag.to_string());
        d.set("DataPath", move |ctx, w| {
            let path = c2.get(11);
            if let Some(p) = data_path(ctx, path).or_else(|| raw_data_path(ctx, path)) {
                w.leaf("DataPath", &p);
            } else if list(path).is_some_and(|p| !is(p.first(), "0")) {
                ctx.note(format!("{tg}.DataPath {}", ser_opt(path)));
            }
        });
        let (c2, tg) = (c.clone(), tag.to_string());
        d.set("FooterDataPath", move |ctx, w| {
            if let Some(p) = data_path(ctx, c2.get(12)).or_else(|| raw_data_path(ctx, c2.get(12))) {
                w.leaf("FooterDataPath", &p);
            } else if list(c2.get(12)).is_some_and(|p| !is(p.first(), "0")) {
                ctx.note(format!("{tg}.FooterDataPath {}", ser_opt(c2.get(12))));
            }
        });
    }
    if tag == "InputField" && is(at_c(&c, &[39, 62, 0]), "1") {
        if let Some(m) = t("MULTIPLE_VALUE_PATHS").as_object() {
            for (prop, at) in m {
                let Some(at) = at.as_u64() else { continue };
                let relative = at_c(&c, &[39, 62, at as usize]).cloned();
                let Some(rel) = relative.as_ref().and_then(|r| r.list()).cloned() else { continue };
                if is(rel.first(), "0") {
                    continue;
                }
                let (base, prop2) = (c.get(11).cloned(), prop.clone());
                d.set(prop, move |ctx, w| {
                    if let Some(b) = base.as_ref().and_then(|b| b.list()) {
                        let (nb, nr) = (num(b.first()).unwrap_or(0.0), num(rel.first()).unwrap_or(0.0));
                        if nb > 0.0 && nr > 0.0 {
                            let full = path_steps((nb + nr) as usize, &b[1..(nb as usize + 1).min(b.len())], &rel[1..(nr as usize + 1).min(rel.len())]);
                            if let Some(p) = data_path(ctx, Some(&full)).or_else(|| raw_data_path(ctx, Some(&full))) {
                                w.leaf(&prop2, &p);
                                return;
                            }
                        }
                    }
                    ctx.note(format!("InputField.{prop2} {}", ser(&B::L(rel.clone()))));
                });
            }
        }
    }
    if kind_order_has(tag, "ChoiceList") {
        if let Some(clc) = choice_list_cell(&c, tag).or_else(|| choice_list_cell(&k.c, tag)) {
            let (nm, tg) = (name.clone(), tag.to_string());
            d.set("ChoiceList", move |ctx, w| {
                if !choice_list_xml(ctx, w, &clc, &nm) {
                    ctx.note(format!("{tg}.ChoiceList не разобран"));
                }
            });
        }
    }
    if tag == "InputField" && ctx.opts.has_ref_names() {
        let cf = at_c(&k.c, &[39, 25]).map(js).unwrap_or_default();
        if is_uuid(&cf) && cf != NIL {
            d.set("ChoiceForm", move |ctx, w| {
                let n = ctx.opts.local_ref_name(&cf).unwrap_or_else(|| cf.clone());
                w.leaf("ChoiceForm", &n);
            });
        }
    }
    d.from = Some(w.lines.len());
    color_props(ctx, tag, &c, &mut d, &k.c);
    if let Some(gb) = list(k.c.get(20)) {
        if let Some(title_at) = tnum("GROUP_TITLE_85", &format!("{tag} {}", js_opt(gb.first()))) {
            if ctx.opts.v85 {
                let st = js_opt(gb.get(title_at));
                d.set("ShowTitle", move |_, w| {
                    if st == "0" || st == "1" {
                        w.leaf("ShowTitle", if st == "1" { "true" } else { "false" });
                    }
                });
            }
        }
    }
    if ctx.opts.v85 && tag == "UsualGroup" && is(at_c(&k.c, &[20, 0]), "38") {
        let on = is(at_c(&k.c, &[20, 29]), "1");
        d.set("ShowAsCard", move |_, w| {
            if on {
                w.leaf("ShowAsCard", "true");
            }
        });
    }
    if tag == "Page" || tag == "UsualGroup" {
        title_data_path(ctx, tag, &c, &mut d);
    }
    if kind_order_has(tag, "ChoiceParameterLinks") {
        choice_params(ctx, &c, &mut d);
    }
    if let Some(s) = csrc.clone() {
        d.set("CommandSource", move |_, w| w.leaf("CommandSource", &s));
    }
    const LIST_PROPS: &[&str] = &["AutoRefreshPeriod", "Period", "ChoiceFoldersAndItems", "RestoreCurrentRow", "TopLevelParent", "ShowRoot", "AllowRootChoice", "UpdateOnDataChange", "UserSettingsGroup", "AllowGettingCurrentRowURL"];
    let mut is_list_table = false;
    if table && is(at_c(&c, &[11, 0]), "1") && is_list(at_c(&c, &[11, 1])) {
        if let Some(la) = ctx.attr(&js_opt(at_c(&c, &[11, 1, 0]))) {
            if la.is_dynamic_list() {
                let la = la.clone();
                let tp: Vec<(String, B)> = k.ext.clone();
                d.set("AutoRefresh", move |ctx, w| list_block(ctx, w, &la, &tp));
                for n in LIST_PROPS {
                    d.set(n, |_, _| {});
                }
                is_list_table = true;
            }
        }
    }
    if table && !is_list_table {
        let le: Vec<(String, B)> = k.ext.clone();
        let lb = |le: &[(String, B)], n: &str| if is(ext_get(le, n).and_then(|v| list(Some(v))).and_then(|l| l.get(1)), "1") { "true" } else { "false" };
        let own: [(&str, &str); 8] = [
            ("AutoRefresh", "5"),
            ("AutoRefreshPeriod", "6"),
            ("ChoiceFoldersAndItems", "8"),
            ("RestoreCurrentRow", "9"),
            ("ShowRoot", "11"),
            ("AllowRootChoice", "12"),
            ("UpdateOnDataChange", "14"),
            ("AllowGettingCurrentRowURL", "20"),
        ];
        for (n, code) in own {
            let Some(cell) = ext_get(&le, code).and_then(|v| v.list()).cloned() else { continue };
            let le2 = le.clone();
            d.set(n, move |_, w| {
                let v: Option<String> = match n {
                    "AutoRefreshPeriod" => digits(tok(cell.get(1))).then(|| js_opt(cell.get(1))),
                    "ChoiceFoldersAndItems" => match tok(cell.get(2)) {
                        "0" => Some("Items".into()),
                        "1" => Some("Folders".into()),
                        "2" => Some("FoldersAndItems".into()),
                        _ => None,
                    },
                    "UpdateOnDataChange" => match tok(cell.get(2)) {
                        "0" => Some("Auto".into()),
                        "1" => Some("DontUpdate".into()),
                        _ => None,
                    },
                    _ => Some(lb(&le2, code).into()),
                };
                if let Some(v) = v {
                    w.leaf(n, &v);
                }
            });
        }
    }
    if tag == "InputField" {
        if let Some(b) = list(k.c.get(39)).cloned() {
            for (pi, pn) in ["MinValue", "MaxValue"].into_iter().enumerate() {
                let tv = b.get(16 + pi).cloned();
                d.set(pn, move |ctx, w| {
                    let l = tv.as_ref().and_then(|x| x.list());
                    let k0 = l.and_then(|l| s_of(l.first()));
                    match (l, k0) {
                        (Some(l), Some("N")) if l.len() == 2 => w.leaf_a(pn, &js(&l[1]), " xsi:type=\"xs:decimal\""),
                        (Some(l), Some("S")) if l.len() == 2 && is_str(l.get(1)) => {
                            let s = s_of(l.get(1)).unwrap_or("");
                            if s.is_empty() {
                                w.empty(pn, " xsi:type=\"xs:string\"");
                            } else {
                                w.leaf_a(pn, s, " xsi:type=\"xs:string\"");
                            }
                        }
                        (Some(_), Some("U")) => {}
                        _ => ctx.note(format!("InputField.{pn} {}", ser_opt(tv.as_ref()))),
                    }
                });
            }
        }
    }
    if tag == "SpreadSheetDocumentField" && is_list(c.get(39)) {
        let (kc, cc) = (k.c.clone(), c.clone());
        d.set("SelectionShowMode", move |_, w| {
            let b = list(cc.get(39)).unwrap();
            let g = |i: usize| tok(b.get(i));
            let legacy = ((is(kc.first(), "30") || is(kc.first(), "32")) && is(at_c(&kc, &[39, 0]), "7")) || (is(kc.first(), "33") && is(at_c(&kc, &[39, 0]), "9"));
            if legacy && is(at_c(&kc, &[39, 11]), "0") {
                w.leaf("SelectionShowMode", "WhenActive");
            } else if g(30) == "2" {
                w.leaf("SelectionShowMode", "DontShow");
            } else if (g(0) == "15" || (g(0) == "13" && b.len() > 31) || (g(0) == "12" && g(11) == "0")) && matches!(g(30), "0" | "3" | "4") {
                w.leaf("SelectionShowMode", match g(30) {
                    "0" => "WhenActive",
                    "3" => "WhenMultipleCellsSelected",
                    _ => "WhenMultipleCellsSelectedWhenActive",
                });
            }
            if (g(0) == "13" || g(0) == "15") && b.len() > 31 && matches!(g(31), "0" | "1") {
                w.leaf("DrawingSelectionShowMode", if g(31) == "0" { "Show" } else { "DontShow" });
            }
            if g(27) == "1" {
                w.leaf("PointerType", "Regular");
            }
        });
        let cc = c.clone();
        d.set("ShowGroups", move |_, w| {
            let b = list(cc.get(39)).unwrap();
            if matches!(tok(b.first()), "9" | "13" | "15") && is(b.get(14), "0") {
                w.leaf("ShowGroups", "false");
            }
        });
    }
    if tag == "CheckBoxField" && is(k.c.first(), "30") && is(k.c.get(16), "1") {
        d.set("DefaultItem", |_, w| w.leaf("DefaultItem", "true"));
    }
    if let Some(at) = tnum("SHORTCUT_AT", tag) {
        let cell = k.c.get(at).cloned();
        d.set("Shortcut", move |ctx, w| {
            if let Some(s) = shortcut_text(ctx, cell.as_ref()) {
                w.leaf("Shortcut", &s);
            }
        });
    }
    if tag == "Button" && (is(k.c.first(), "28") || is(k.c.first(), "29") || (!ctx.opts.v85 && is(k.c.first(), "34"))) {
        let on = is(k.c.get(39), "1");
        d.set("VerticalStretch", move |_, w| {
            if on {
                w.leaf("VerticalStretch", "true");
            }
        });
    }
    if tag == "InputField" && list(at_c(&c, &[39, 34])).is_some_and(|l| l.len() > 1) {
        let p = at_c(&c, &[39, 34]).cloned();
        d.set("AvailableTypes", move |ctx, w| type_xml(ctx, w, p.as_ref(), "AvailableTypes", ""));
    }
    if table && (is(k.c.first(), "73") || is(k.c.first(), "55")) && is_list(k.c.get(51)) {
        let cell = k.c.get(51).cloned();
        d.set("Shortcut", move |ctx, w| {
            if let Some(s) = shortcut_text(ctx, cell.as_ref()) {
                w.leaf("Shortcut", &s);
            }
        });
    }
    if table && ctx.opts.v85 && tok(k.c.first()).parse::<u32>().is_ok_and(|v| v < 73) {
        // a table stored before 8.5: the platform shows its command bar unless the bar has no place
        // (no place: the platform writes false only for a choice table, cell 22 — demo 8.5.1, 3 tables)
        let vis = if is(c.get(8), "0") { if is(c.get(22), "1") { "false" } else { "" } } else { "auto" };
        d.set("ShowCommandBar", move |_, w| {
            if !vis.is_empty() {
                w.leaf("ShowCommandBar", vis)
            }
        });
    }
    if table && is(k.c.first(), "73") && is(k.c.get(103), "1") && ctx.opts.v85 {
        let vis = if is(k.c.get(8), "0") {
            Some("false")
        } else {
            match tok(k.c.get(104)) {
                "0" => Some("false"),
                "1" => Some("true"),
                "2" => Some("auto"),
                _ => None,
            }
        };
        if let Some(vis) = vis {
            let bottom = is(k.c.get(8), "3");
            d.set("ShowCommandBar", move |_, w| w.leaf("ShowCommandBar", vis));
            d.set("CommandBarLocation", move |_, w| {
                if vis == "false" {
                    w.leaf("CommandBarLocation", "None");
                } else if vis == "true" {
                    w.leaf("CommandBarLocation", if bottom { "Bottom" } else { "Top" });
                }
            });
        }
    }
    if table {
        let (kc, cc) = (k.c.clone(), c.clone());
        d.set("CommandSet", move |ctx, w| {
            let Some(ns) = table_command_set(&kc) else { return };
            let ns = table_commands_shown(ctx, &kc, ns, Some(&cc), false);
            if !ns.is_empty() {
                w.open("CommandSet", "");
                for n in ns {
                    w.leaf("ExcludedCommand", &n);
                }
                w.close("CommandSet");
            }
        });
    }
    if t("FIELD_COMMAND_SET_TAGS").as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some(tag))) {
        let (kc, tg) = (k.c.clone(), tag.to_string());
        d.set("CommandSet", move |ctx, w| {
            let Some(mut ids) = field_command_set(&kc, &tg) else { return };
            if tg == "SpreadSheetDocumentField" {
                ids.retain(|u| u != PASTE_FORMATTED);
            }
            if ids.is_empty() {
                return;
            }
            let names: Vec<Option<&str>> = ids.iter().map(|u| field_command_name(&tg, u)).collect();
            if names.iter().any(|n| n.is_none()) {
                return ctx.note(format!("{tg}.CommandSet: неизвестная команда"));
            }
            let mut names: Vec<&str> = names.into_iter().flatten().collect();
            names.sort();
            names.dedup();
            w.open("CommandSet", "");
            for n in names {
                w.leaf("ExcludedCommand", n);
            }
            w.close("CommandSet");
        });
    }
    let no_data = Rc::new(Cell::new(false));
    if table {
        let (kc, nd) = (k.c.clone(), no_data.clone());
        d.set("DataPath", move |ctx, w| match data_path(ctx, kc.get(11)).or_else(|| raw_data_path(ctx, kc.get(11))) {
            Some(p) => w.leaf("DataPath", &p),
            None => nd.set(true),
        });
        let drag = is(c.get(91), "1");
        d.set("FileDragMode", move |_, w| {
            if !drag {
                w.leaf("FileDragMode", "AsFile");
            }
        });
    }
    let mut unresolved_source = false;
    if table {
        let path = k.c.get(11);
        let tdp = data_path(ctx, path);
        unresolved_source = num(list(path).and_then(|p| p.first())).is_some_and(|n| n > 0.0) && tdp.is_none();
        let tdp = tdp.unwrap_or_default();
        let filter = tdp.ends_with(".Settings.Filter");
        let user_settings = tdp.ends_with(".UserSettings")
            && list(path).is_some_and(|p| {
                let n = num(p.first()).unwrap_or(0.0) as usize;
                n >= 1 && p.get(n - 1).is_some_and(|x| !matches!(x, B::T(s) if s.is_empty()))
            })
            && (tdp.ends_with(".SettingsComposer.UserSettings")
                || list(path).is_some_and(|p| is(p.first(), "2") && ctx.attr(&js_opt(at_c(p, &[1, 0]))).is_some_and(|a| a.is_settings_composer())));
        let mode = k.ext("3").and_then(|m| m.list()).cloned();
        let detail = k.ext("4").and_then(|m| m.list()).cloned();
        let view_mode = mode.as_ref().filter(|m| s_of(m.first()) == Some("#") && is(m.get(1), TABLE_VIEW_MODE_TYPE)).and_then(|m| tstr("TABLE_VIEW_MODES", &js_opt(m.get(2))));
        let detail_mode = detail.as_ref().is_some_and(|d| s_of(d.first()) == Some("B") && (is(d.get(1), "0") || is(d.get(1), "1")));
        if view_mode.is_some() || filter || user_settings {
            d.set("ViewMode", move |_, w| w.leaf("ViewMode", view_mode.unwrap_or("All")));
        }
        if detail_mode || filter {
            let on = detail_mode && is(detail.as_ref().and_then(|d| d.get(1)), "1");
            d.set("SettingsNamedItemDetailedRepresentation", move |_, w| w.leaf("SettingsNamedItemDetailedRepresentation", if on { "true" } else { "false" }));
        }
        if user_settings && ctx.opts.v85 {
            d.set("ComplexSettingsViewMode", |_, w| w.leaf("ComplexSettingsViewMode", "Show"));
        }
        let kc = k.c.clone();
        d.set("RowPictureDataPath", move |ctx, w| row_picture_data_path(ctx, w, &kc));
        let (kc, cc) = (k.clone(), c.clone());
        d.set("RowFilter", move |ctx, w| {
            let f = kc.ext("13");
            let owner = if is(at_c(&cc, &[11, 0]), "1") && is_list(at_c(&cc, &[11, 1])) { ctx.attr(&js_opt(at_c(&cc, &[11, 1, 0]))) } else { None };
            if let Some(o) = owner {
                let types = pattern_type_names(ctx, o.rec.get(5));
                if o.is_value_list() || types.is_some_and(|t| t.len() == 1 && t[0].as_deref() == Some("v8:ValueTree")) {
                    return;
                }
            }
            if let Some(fl) = f.and_then(|f| f.list()).filter(|l| l.len() == 1 && s_of(l.first()) == Some("U")) {
                let _ = fl;
                w.empty("RowFilter", " xsi:nil=\"true\"");
            } else if let Some(f) = f {
                let s = ser(f);
                ctx.note(format!("Table.RowFilter {s}"));
            } else if data_path(ctx, cc.get(11)).is_some() && list(cc.get(11)).is_some_and(|p| filterable(ctx, p)) {
                w.empty("RowFilter", " xsi:nil=\"true\"");
            }
        });
    }
    if let Some(uv) = k.user_visible.clone() {
        d.set("UserVisible", move |ctx, w| user_visible(ctx, w, &uv));
    }
    {
        let (kc, tg, nd) = (k.c.clone(), tag.to_string(), no_data.clone());
        d.set("Events", move |ctx, w| {
            let unbound = unresolved_source;
            let _ = nd.get();
            events_xml(ctx, w, &tg, &kc, if unbound { Unknown::Data } else { Unknown::No });
        });
    }
    if tag == "Button" {
        if ctx.opts.v85 && is(k.c.first(), "34") {
            let on = is(k.c.get(51), "1");
            d.set("ShowAsCard", move |_, w| {
                if on {
                    w.leaf("ShowAsCard", "true");
                }
            });
        }
        let bt = if k.c.get(45).is_some() { js_opt(k.c.get(45)) } else { js_opt(c.get(4)) };
        d.set("Type", move |ctx, w| match tstr("BUTTON_TYPE", &bt) {
            Some(t) => w.leaf("Type", t),
            None => ctx.note(format!("Button.Type {bt}")),
        });
        let cmd = c.get(8).cloned();
        d.set("CommandName", move |ctx, w| {
            if let Some(n) = command_name(ctx, cmd.as_ref()) {
                w.leaf("CommandName", &n);
            }
        });
        let value = c.get(32).cloned();
        d.set("Parameter", move |ctx, w| {
            let Some(v) = value.as_ref().and_then(|v| v.list()) else { return };
            if typed(Some(value.as_ref().unwrap())) != Some("#") {
                return;
            }
            if is(v.get(1), TYPE_DESCRIPTION) {
                return type_xml(ctx, w, v.get(2), "Parameter", " xsi:type=\"v8:TypeDescription\"");
            }
            if js_opt(v.get(1)) != t("BUTTON_PARAMETER_TYPE").as_str().unwrap_or("") {
                return;
            }
            let u = js_opt(v.get(2));
            let named = if ctx.opts.ext == Some(true) { ctx.opts.local_ref_name(&u) } else { ctx.opts.ref_name(&u) };
            if let Some(n) = named.or_else(|| is_uuid(&u).then(|| u.clone())) {
                w.leaf_a("Parameter", &n, " xsi:type=\"xr:MDObjectRef\"");
            }
        });
        if ctx.opts.v85 && is(k.c.first(), "34") {
            let kc = k.c.clone();
            d.set("ButtonImportance", move |_, w| {
                let mut imp = match tok(kc.get(56)) {
                    "0" => Some("Main"),
                    "2" => Some("Supplementary"),
                    _ => None,
                };
                if is(kc.get(56), "1") && !is(kc.get(45), "2") && is(kc.get(11), "1") && matches!(tok(kc.get(44)), "0" | "1" | "3") {
                    imp = Some("Main");
                }
                if let Some(i) = imp {
                    w.leaf("ButtonImportance", i);
                }
            });
        }
        let kc = k.c.clone();
        d.set("LocationInCommandBar", move |_, w| {
            let mut code = js_opt(kc.get(48));
            if num(kc.first()).unwrap_or(0.0) < 30.0 {
                code = match tok(kc.get(15)) {
                    "0" => "1".into(),
                    "1" => "3".into(),
                    _ => String::new(),
                };
            }
            if let Some(l) = RULES.get("Button").and_then(|r| r.get("LocationInCommandBar")).and_then(|r| r.get("values")).and_then(|v| v.get(&code)).and_then(|v| v.as_str()) {
                w.leaf("LocationInCommandBar", l);
            }
        });
        let dp = c.get(9).cloned();
        d.set("DataPath", move |ctx, w| {
            if let Some(p) = data_path(ctx, dp.as_ref()).or_else(|| raw_data_path(ctx, dp.as_ref())) {
                w.leaf("DataPath", &p);
            }
        });
    }
    for t in COMPANIONS {
        let t: &'static str = t;
        let r = comp.get(t).cloned();
        let (nm, kc0, tg) = (name.clone(), js_opt(k.c.first()), tag);
        d.set(t, move |ctx, w| {
            if tg == "SpreadSheetDocumentField" && t == "ViewStatusAddition" && r.as_ref().is_some_and(|r| !is_rec(Some(r))) {
                return;
            }
            if let Some(r) = r.as_ref().and_then(|r| r.list()) {
                return companion(ctx, w, t, r, Some(&nm));
            }
            if ctx.next_companion_id.is_none() {
                return;
            }
            if table || (t == "ContextMenu" && (field || decoration)) || (t == "ExtendedTooltip" && (field || decoration || CONTAINER_TOOLTIPS.contains(&tg))) {
                let legacy_tooltip = t == "ExtendedTooltip"
                    && ((tg == "Button" && kc0 == "19") || (tg == "HTMLDocumentField" && kc0 == "30") || (tg == "LabelDecoration" && kc0 == "5") || matches!(tok(at_c(&ctx.tree, &[1, 0])), "26" | "27"));
                let legacy = (table && kc0 == "44") || legacy_tooltip;
                default_companion(ctx, w, t, &nm, false, legacy);
            }
        });
    }
    // the canonical record is shared (Rc): its children are not copied again for the closure (ST-38c)
    let kids = k.clone();
    d.set("ChildItems", move |ctx, w| children(ctx, w, &kids.children));
    if tag == "ColumnGroup" {
        let p = at_c(&c, &[20, 7]).cloned();
        d.set("HeaderDataPath", move |ctx, w| {
            if let Some(n) = data_path(ctx, p.as_ref()) {
                w.leaf("HeaderDataPath", &n);
            }
        });
    }
    if tag == "GanttChartField" {
        let gt = k.companions.iter().map(|(_, r)| r).find(|r| {
            r.list().is_some_and(|l| companion_tag(l).is_none() && tag_of(TABLE_CLASS, &canon_c(l)) == Some("Table") && l.len() > 60)
        });
        if let Some(gt) = gt.and_then(|g| g.list()).cloned() {
            d.set("Table", move |ctx, w| element(ctx, w, TABLE_CLASS, &gt));
        }
    }
    let legacy_decoration = decoration && (is(k.c.first(), "8") || is(k.c.first(), "10"));
    if decoration && is(k.c.first(), "5") {
        let v = k.c.get(7).cloned();
        d.set("Title", move |_, w| {
            w.local("Title", v.as_ref(), " formatted=\"false\"", None);
        });
    } else if is(c.first(), "12") || legacy_decoration {
        let v = if legacy_decoration { k.c.clone() } else { (*c).clone() };
        d.set("Title", move |_, w| decoration_title(w, &v));
    }
    if (table && is(k.c.first(), "73")) || tag == "Page" || tag == "UsualGroup" {
        d.raw = Some(k.c.clone());
    }
    d.rawc = Some(k.c.clone());
    emit_props(ctx, w, tag, &c, &mut d, None);
    if let Some(next) = ctx.next_companion_id {
        if ctx.opts.v85 && (field || table) {
            let missing = ((if table { 8 } else { 1 }) - stored_row_actions(rec, action_start, table)).max(0);
            if field && missing > 0 {
                if let Some(panels) = ctx.row_action_panels.as_mut() {
                    let panel = action_start
                        .and_then(|a| list(rec.get(a)))
                        .and_then(|r| s_of(r.get(6)))
                        .map(String::from)
                        .unwrap_or_else(|| format!("{name}ПанельДействийВыделенныхСтрок"));
                    panels.push(((next + 1).to_string(), panel));
                }
            }
            ctx.next_companion_id = Some(next + missing);
        }
    }
    w.close(tag);
}

/// The row picture: a column of the table's attribute (10000000: the list's own picture column).
fn row_picture_data_path(ctx: &mut Ctx, w: &mut W, kc: &[B]) {
    let (Some(v), Some(dp)) = (list(kc.get(43)), list(kc.get(11))) else { return };
    let (v0, d0) = (num(v.first()).unwrap_or(0.0), num(dp.first()).unwrap_or(0.0));
    let dhead = |n: usize| dp[1..(n + 1).min(dp.len())].to_vec();
    if v0 > 1.0 && v.len() == v0 as usize + 1 && d0 > 0.0 {
        let p = path_steps((d0 + v0) as usize, &dhead(d0 as usize), &v[1..]);
        if let Some(p) = data_path(ctx, Some(&p)) {
            w.leaf("RowPictureDataPath", &p);
        }
        return;
    }
    if is(v.first(), "1") && list(v.get(1)).is_some_and(|m| m.len() == 2) && d0 > 0.0 {
        let table_path = data_path(ctx, kc.get(11));
        let member = data_path(ctx, Some(&path_steps(d0 as usize + 1, &dhead(d0 as usize), &v[1..2])));
        if let (Some(t), Some(m)) = (table_path, member) {
            if m.starts_with(&format!("{t}.")) {
                w.leaf("RowPictureDataPath", &m);
            }
        }
        return;
    }
    if is(v.first(), "1") && list(v.get(1)).is_some_and(|m| m.len() == 1 && !is(m.first(), "0")) && is(dp.first(), "0") && dp.len() == 1 {
        w.leaf("RowPictureDataPath", &js_opt(at_c(v, &[1, 0])));
        return;
    }
    let Some(d1) = list(dp.get(1)) else { return };
    if !is(v.first(), "1") || !list(v.get(1)).is_some_and(|m| m.len() == 1) {
        return;
    }
    let col = js_opt(at_c(v, &[1, 0]));
    let vl_col = |c: &str| t("VALUE_LIST_COLUMNS").get(c).and_then(|x| x.as_str());
    if d0 > 1.0 && d1.len() == 1 {
        if let Some(n) = data_path(ctx, Some(&path_steps(d0 as usize + 1, &dhead(d0 as usize), &v[1..2]))) {
            w.leaf("RowPictureDataPath", &n);
            return;
        }
        let owner_path = data_path(ctx, kc.get(11));
        if let (Some(o), Some(vc)) = (owner_path, vl_col(&col)) {
            if is(at_c(dp, &[d0 as usize, 0]), "0") && is_list(dp.get(d0 as usize)) {
                w.leaf("RowPictureDataPath", &format!("{o}.{vc}"));
                return;
            }
        }
    }
    if d1.len() == 2 {
        let lp = data_path(ctx, kc.get(11));
        if let (Some(lp), Some(lc)) = (lp, vl_col(&col)) {
            let p = data_path(ctx, Some(&path_steps(d0 as usize + 1, &dhead(d0 as usize), &[B::L(vec![B::T(col.clone())])])));
            if p.as_deref() == Some(&format!("{lp}.{lc}")) {
                w.leaf("RowPictureDataPath", &format!("{lp}.{lc}"));
            }
        }
        return;
    }
    if d1.len() != 1 {
        return;
    }
    let Some(owner) = ctx.attr(&js(&d1[0])).cloned() else { return };
    if col == "0" {
        return;
    }
    if col.starts_with('-') && digits(&col[1..]) {
        let p = data_path(ctx, Some(&B::L(vec![B::T("2".into()), dp[1].clone(), B::L(vec![B::T(col.clone())])])));
        if let Some(p) = p {
            w.leaf("RowPictureDataPath", &p);
        }
        return;
    }
    if col == "10000000" && owner.fields.is_none() {
        w.leaf("RowPictureDataPath", &format!("{}/{col}", owner.id));
        return;
    }
    let cn: Option<String> = if col == "10000000" {
        Some("DefaultPicture".into())
    } else {
        owner.columns.get(&col).cloned().or_else(|| owner.fields.as_ref().and_then(|f| f.get(&col)).map(String::from)).or_else(|| if owner.is_value_list() { vl_col(&col).map(String::from) } else { None })
    };
    if let Some(cn) = cn {
        let tilde = if list_tilde(ctx, &owner, &cn) { "~" } else { "" };
        w.leaf("RowPictureDataPath", &format!("{tilde}{}.{cn}", owner.name));
    } else if is(dp.first(), "1") && digits(&col) {
        w.leaf("RowPictureDataPath", &format!("{}/{col}", js(&d1[0])));
    }
}

#[allow(unused)]
fn _keep(_: &str) -> bool {
    re_digits("")
}
