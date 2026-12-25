//! Simple properties by the learned rules (port of v8-form-export.js emitProps, mergedRules,
//! colorProps, borderProp for an external file's form): a property is read in the canonical record
//! at the rule's cell and written when it differs from the default.
use super::core::*;
use super::ctx::*;
use super::style::{color_text, font_text};
use crate::to_bin::brace::B;
use crate::to_bin::form::data::{t, RULES};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

pub type Act = Box<dyn FnMut(&mut Ctx, &mut W)>;

/// What an element writes itself instead of by the rules, and the record as stored.
#[derive(Default)]
pub struct Done {
    pub acts: Vec<(String, Act)>,
    /// the record as stored (`__raw`) and its canonical cells (`__rawc`)
    pub raw: Option<Vec<B>>,
    pub rawc: Option<Vec<B>>,
    /// the line the element's properties begin at
    pub from: Option<usize>,
}
impl Done {
    pub fn set(&mut self, name: &str, f: impl FnMut(&mut Ctx, &mut W) + 'static) {
        if let Some(e) = self.acts.iter_mut().find(|(n, _)| n == name) {
            e.1 = Box::new(f);
        } else {
            self.acts.push((name.to_string(), Box::new(f)));
        }
    }
    pub fn has(&self, name: &str) -> bool {
        self.acts.iter().any(|(n, _)| n == name)
    }
    fn take(&mut self, name: &str) -> Option<Act> {
        let i = self.acts.iter().position(|(n, _)| n == name)?;
        Some(self.acts.remove(i).1)
    }
}

fn obj(v: &Value) -> Option<&Map<String, Value>> {
    v.as_object()
}
fn sv(v: &Value) -> Option<&str> {
    v.as_str()
}
pub fn path(v: &Value) -> Vec<usize> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect()).unwrap_or_default()
}
fn tget(table: &str, k: &str) -> Option<&'static Value> {
    t(table).get(k)
}

type Rules = Arc<Map<String, Value>>;
static MERGED: LazyLock<Mutex<HashMap<String, Rules>>> = LazyLock::new(Default::default);
/// The rules of a kind with the ones the generated table lacks.
pub fn rules_of(tag: &str) -> Arc<Map<String, Value>> {
    if let Some(r) = MERGED.lock().unwrap().get(tag) {
        return r.clone();
    }
    let shared = tget("SHARED_RULES", tag).and_then(sv);
    let base = RULES.get(tag).or_else(|| shared.and_then(|s| RULES.get(s))).and_then(obj).cloned().unwrap_or_default();
    let extra = tget("EXTRA_RULES", tag).and_then(obj);
    let over = tget("OVERRIDE_RULES", tag).and_then(obj);
    let merged = if extra.is_none() && over.is_none() {
        base
    } else {
        let mut m = extra.cloned().unwrap_or_default();
        for (k, v) in base {
            m.insert(k, v);
        }
        if let (Some(o), true) = (over, m.contains_key("_version")) {
            for (k, v) in o {
                m.insert(k.clone(), v.clone());
            }
        }
        m
    };
    let a = Arc::new(merged);
    MERGED.lock().unwrap().insert(tag.to_string(), a.clone());
    a
}
fn raw_rules(tag: &str) -> Map<String, Value> {
    let shared = tget("SHARED_RULES", tag).and_then(sv);
    RULES.get(tag).or_else(|| shared.and_then(|s| RULES.get(s))).and_then(obj).cloned().unwrap_or_default()
}

const SAME_CELLS: &[&str] = &[
    "AutoCommandBar 17", "AutoCommandBar 19", "ContextMenu 17", "ContextMenu 19", "CommandBar 19", "Table 42", "Pages 19", "Page 19",
    "UsualGroup 19", "ButtonGroup 19", "ColumnGroup 19", "SearchStringAddition 3", "ViewStatusAddition 3", "SearchControlAddition 3",
    "LabelField 30", "InputField 30", "LabelDecoration 5", "PictureDecoration 5", "LabelDecoration 8", "PictureDecoration 8", "ExtendedTooltip 8",
];
/// The canonical record length, the kind block's position, version and length.
fn legacy_layout(key: &str) -> Option<(usize, usize, &'static str, usize)> {
    Some(match key {
        "CommandBar 17" | "ButtonGroup 17" | "Pages 17" => (23, 20, "1", 3),
        "Page 17" => (23, 20, "10", 9),
        "UsualGroup 17" => (23, 20, "12", 9),
        "ColumnGroup 17" => (23, 20, "2", 12),
        "Popup 17" => (23, 20, "6", 5),
        "Popup 19" => (25, 20, "6", 5),
        "InputField 28" => (47, 39, "25", 43),
        "CheckBoxField 30" => (49, 39, "7", 4),
        "RadioButtonField 30" => (49, 39, "5", 7),
        _ => return None,
    })
}
fn vals_get<'a>(r: &'a Value, k: &str) -> Option<&'a Value> {
    r.get("values").and_then(|v| v.get(k))
}
fn has_val(r: &Value, k: &str) -> bool {
    r.get("values").and_then(obj).is_some_and(|m| m.contains_key(k))
}
pub fn v85_value(ctx: &Ctx, name: &str, val: &str) -> String {
    if ctx.opts.v85 {
        if let Some(x) = t("V85_VALUES").get(name).and_then(|m| m.get(val)).and_then(sv) {
            return x.to_string();
        }
    }
    val.to_string()
}
fn v85_default(tag: &str, name: &str) -> Option<&'static str> {
    t("V85_DEFAULTS").get(tag)?.get(name)?.as_str()
}
fn str_vec(v: Option<&Value>) -> Vec<String> {
    v.and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

pub fn emit_props(ctx: &mut Ctx, w: &mut W, tag: &str, c: &[B], done: &mut Done, ext: Option<&[(String, B)]>) {
    // copied only if cell 0 is rewritten below (before: a full copy of the record on every call)
    let mut c: std::borrow::Cow<[B]> = std::borrow::Cow::Borrowed(c);
    let raw_cells = done.rawc.clone().or_else(|| done.raw.clone());
    let rawc_c: Vec<B> = done.rawc.clone().unwrap_or_default();
    let base_rules = raw_rules(tag);
    // a table record older than 8.5 (70; 8.5 writes 73)
    let old_table = tag == "Table" && tok(rawc_c.first()).parse::<u32>().is_ok_and(|v| v < 73);
    let version = base_rules.get("_version").and_then(sv).map(String::from);
    if version.as_deref() == Some("5") && is(c.first(), "6") && get(&c, 5).is_some() && addition(&js_opt(c.get(5))) == Some(tag) {
        c.to_mut()[0] = B::T("5".into());
    }
    let c0 = js_opt(c.first());
    let rules: Arc<Map<String, Value>> = match &version {
        Some(v) if *v != c0 && !SAME_CELLS.contains(&format!("{tag} {c0}").as_str()) => {
            let ok = raw_cells.as_ref().and_then(|rc| {
                let (len, at, ver, blen) = legacy_layout(&format!("{tag} {}", js_opt(rc.first())))?;
                let b = list(rc.get(at))?;
                (rc.len() == len && is(b.first(), ver) && b.len() == blen).then_some(())
            });
            if ok.is_none() {
                ctx.note(format!("{tag}: запись версии {c0}, правила для {v}"));
            }
            Arc::new(Map::new())
        }
        _ => rules_of(tag),
    };
    let kind = t("PROPS").get("kinds").and_then(|k| k.get(tag));
    let mut order: Vec<String> = match kind.and_then(|k| k.get("order")) {
        Some(o) => str_vec(Some(o)),
        None => rules.keys().cloned().collect(),
    };
    let pos = |o: &Vec<String>, n: &str| o.iter().position(|x| x == n);
    if tag == "SpreadSheetDocumentField" && pos(&order, "ShowRowAndColumnNames") > pos(&order, "ViewScalingMode") {
        order.retain(|n| n != "ViewScalingMode");
        let i = pos(&order, "ShowRowAndColumnNames").map_or(order.len(), |i| i + 1);
        order.insert(i, "ViewScalingMode".into());
    }
    let mvp: Vec<String> = t("MULTIPLE_VALUE_PATHS").as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
    let multiple = tag == "InputField" && is(at_c(&c, &[39, 62, 0]), "1");
    if multiple {
        order.retain(|n| n != "MultipleValuesHyperlink" && n != "MultipleValuesPicture" && n != "AllowMultipleValuesDuplicates" && !mvp.contains(n));
        if let Some(i) = pos(&order, "ExtendedEditMultipleValues") {
            order.insert(i, "AllowMultipleValuesDuplicates".into());
        }
        let i = pos(&order, "ShowCheckBoxesInDropList").map_or(order.len(), |i| i + 1);
        let mut add = vec!["MultipleValuesHyperlink".to_string(), "MultipleValuesPicture".to_string()];
        add.extend(mvp.iter().cloned());
        for (k, n) in add.into_iter().enumerate() {
            order.insert(i + k, n);
        }
        if let (Some(a), Some(s)) = (pos(&order, "AutoChoiceIncomplete"), pos(&order, "ShowCheckBoxesInDropList")) {
            if s > a {
                order.retain(|n| n != "AutoChoiceIncomplete");
                let i = pos(&order, "ShowCheckBoxesInDropList").map_or(order.len(), |i| i + 1);
                order.insert(i, "AutoChoiceIncomplete".into());
            }
        }
    }
    if matches!(tag, "ViewStatusAddition" | "SearchControlAddition" | "SearchStringAddition") && pos(&order, "Enabled") < pos(&order, "Visible") {
        for n in order.iter_mut() {
            if n == "Enabled" {
                *n = "Visible".into();
            } else if n == "Visible" {
                *n = "Enabled".into();
            }
        }
    }
    if tag == "ViewStatusAddition" && ctx.opts.version == "2.22" {
        if let (Some(ti), Some(ai)) = (pos(&order, "Title"), pos(&order, "AdditionSource")) {
            if ai > ti {
                order.retain(|n| n != "AdditionSource" && n != "ToolTipRepresentation");
                let i = pos(&order, "Title").unwrap_or(0);
                order.insert(i, "AdditionSource".into());
                order.insert(i, "ToolTipRepresentation".into());
            }
        }
    }
    let rawc0 = done.rawc.as_ref().map(|r| js_opt(r.first()));
    let older_rules = rawc0.as_ref().and_then(|v| tget("VERSION_RULES", &format!("{tag} {v}")));
    let shared_legacy85 = version.is_none()
        && (matches!(tag, "UsualGroup" | "Page" | "Pages" | "ColumnGroup" | "ButtonGroup" | "CommandBar" | "Popup" | "CheckBoxField" | "RadioButtonField")
            || (tag == "Table" && raw_cells.as_ref().is_some_and(|r| is(r.first(), "44"))));
    let ov = if !ctx.opts.v85 || shared_legacy85 { older_rules } else { None };
    let nv = if !ctx.opts.v85 { rawc0.as_ref().and_then(|v| tget("VERSION_NEVER", &format!("{tag} {v}"))).map(|x| str_vec(Some(x))) } else { None };
    let rc = |p: &[usize]| raw_cells.as_ref().and_then(|r| at_c(r, p));
    let rawc_own = done.rawc.clone();
    let rawc_at = |p: &[usize]| rawc_own.as_ref().and_then(|r| at_c(r, p));
    let props_kind = |name: &str| kind.and_then(|k| k.get("props")).and_then(|p| p.get(name)).and_then(|p| p.get("kind")).and_then(sv).unwrap_or("");

    for name in order {
        let name = name.as_str();
        if ctx.opts.v85 && name == "CellHyperlinkRepresentation" && rules.get("AutoEditMode").is_some_and(|r| path(r.get("multi").and_then(|m| m.get(0)).unwrap_or(&Value::Null)) == vec![59]) {
            if let Some(b) = rules.get("OnMainServerUnavalableBehavior").and_then(|r| vals_get(r, &js_opt(c.get(54)))).and_then(sv) {
                w.leaf("OnMainServerUnavalableBehavior", b);
                w.leaf("OnMainServerUnavalableBehavior", b);
            }
        }
        if let Some(mut f) = done.take(name) {
            f(ctx, w);
            continue;
        }
        if tag == "InputField" && name == "EditTextUpdate" && raw_cells.as_ref().is_some_and(|r| is(r.first(), "33")) && is(rc(&[39, 0]), "31") {
            if let Some(u) = RULES.get("InputField").and_then(|r| r.get("EditTextUpdate")).and_then(|r| vals_get(r, &js_opt(rc(&[39, 43])))).and_then(sv) {
                w.leaf(name, u);
            }
            continue;
        }
        if nv.as_ref().is_some_and(|n| n.iter().any(|x| x == name)) {
            continue;
        }
        if tag == "Page" && name == "ScrollOnCompress" && raw_cells.as_ref().is_some_and(|r| is(r.first(), "19")) && is(rc(&[20, 0]), "11") {
            continue;
        }
        if tag == "Table" && raw_cells.as_ref().is_some_and(|r| is(r.first(), "42") || is(r.first(), "44")) && matches!(name, "SearchStringLocation" | "ViewStatusLocation" | "SearchControlLocation") {
            w.leaf(name, "None");
            continue;
        }
        if ctx.opts.v85 && tag == "Table" && name == "SelectionMode" {
            if let Some(raw) = &done.raw {
                if is(raw.get(24), "0") {
                    w.leaf(name, "SingleRow");
                }
                continue;
            }
        }
        if tag == "UsualGroup" && name == "Behavior" && raw_cells.as_ref().is_some_and(|r| is(r.first(), "19")) && is(rc(&[20, 0]), "17") {
            w.leaf(name, "Usual");
            continue;
        }
        if ctx.opts.v85 && tag == "UsualGroup" && name == "Behavior" && raw_cells.is_some() {
            let bb = js_opt(rc(&[20, 0]));
            let r0 = js_opt(rc(&[0]));
            if r0 == "17" && bb == "12" {
                w.leaf(name, "Auto");
                continue;
            }
            if r0 == "21" && bb == "23" && is(rc(&[20, 10]), "1") {
                w.leaf(name, "Collapsible");
                continue;
            }
        }
        if ctx.opts.v85 && tag == "UsualGroup" && name == "ShowTitle" && is(rawc_at(&[20, 41]), "1") {
            w.leaf(name, "true");
            continue;
        }
        if name == "AssociatedTableElementId" {
            if let Some(ab) = done.rawc.as_ref().and_then(|r| list(r.get(20))) {
                let at = if tag == "UsualGroup" && matches!(tok(ab.first()), "28" | "29" | "38") {
                    Some(26)
                } else if tag == "Pages" && is(ab.first(), "4") {
                    Some(4)
                } else {
                    None
                };
                let aid = at.map(|i| js_opt(ab.get(i))).unwrap_or_default();
                if digits(&aid) && !aid.starts_with('0') {
                    let v = ctx.items.get(&aid).cloned().unwrap_or(format!("{aid}:{ITEM}"));
                    w.leaf_a(name, &v, " xsi:type=\"xs:string\"");
                }
                continue;
            }
        }
        if ctx.opts.v85 && tag == "UsualGroup" && name == "CollapsedRepresentationItem" {
            if let Some(cb) = done.rawc.as_ref().and_then(|r| list(r.get(20))) {
                let cid = if is(cb.first(), "38") { js_opt(cb.get(40)) } else { String::new() };
                if digits(&cid) && !cid.starts_with('0') {
                    let v = ctx.items.get(&cid).cloned().unwrap_or(format!("{cid}:{ITEM}"));
                    w.leaf_a(name, &v, " xsi:type=\"xs:string\"");
                }
                continue;
            }
        }
        let mut r: Option<Value> = rules.get(name).cloned();
        let mut cells: &[B] = &c[..];
        if tag == "SpreadSheetDocumentField" && (name == "VerticalScrollBar" || name == "HorizontalScrollBar") {
            if let Some(b) = list(c.get(39)).filter(|b| b.len() <= 28) {
                let v = b.get(if name == "VerticalScrollBar" { 7 } else { 8 });
                w.leaf(name, if is(v, "0") { "false" } else { "true" });
                continue;
            }
        }
        let ov_has = |n: &str| ov.and_then(|o| o.get(n)).is_some();
        if tag == "CheckBoxField" && name == "CheckBoxType" && !ov_has(name) {
            if let Some(b) = list(c.get(39)).filter(|b| b.len() <= 12 && !is(b.get(1), "1")) {
                let legacy = RULES.get("CheckBoxField").and_then(|r| r.get("CheckBoxType")).and_then(|r| vals_get(r, &js_opt(b.get(4)))).and_then(sv);
                if legacy.is_some() || !ctx.opts.v85 {
                    w.leaf(name, legacy.unwrap_or("Auto"));
                    continue;
                }
            }
        }
        let omit_checkbox_auto = !ctx.opts.v85 && name == "CheckBoxType" && is(at_c(&c, &[39, 1]), "1");
        if ctx.opts.v85 && name == "FileDragMode" {
            if let Some(a) = older_rules.and_then(|o| o.get("FileDragMode")).and_then(|f| f.get("always")).and_then(sv) {
                w.leaf(name, a);
                continue;
            }
        }
        if let Some(o) = ov.and_then(|o| o.get(name)) {
            r = Some(o.clone());
            cells = &rawc_c[..];
            if tag == "UsualGroup" && name == "Behavior" && is(at_c(cells, &[20, 0]), "23") {
                r = Some(serde_json::json!({"at": [20, 10], "values": {"0": "Usual", "1": "Collapsible"}}));
            }
            if let Some(a) = r.as_ref().and_then(|r| r.get("always")).and_then(sv) {
                if !omit_checkbox_auto || a != "Auto" {
                    w.leaf(name, a);
                }
                continue;
            }
        }
        let Some(r) = r else { continue };
        if tag == "Form" {
            let obj_kind = matches!(name, "AutoTime" | "UsePostingMode" | "RepostOnWrite" | "UseForFoldersAndItems");
            if obj_kind && ctx.main_type.as_ref().is_some_and(|t| t.len() == 1 && t[0].is_none()) {
                continue;
            }
        }
        if tag == "Button" && name == "VerticalStretch" && raw_cells.as_ref().is_some_and(|r| is(r.first(), "30") || is(r.first(), "31")) {
            if is(rc(&[39]), "1") {
                w.leaf(name, "true");
            }
            continue;
        }
        if r.get("v85").and_then(|x| x.as_bool()) == Some(true) && !ctx.opts.v85 {
            continue;
        }
        if let Some(rv) = r.get("rawVersion").and_then(sv) {
            // the form record 55 that 8.5 wrote keeps the window mode where 59 keeps it
            let form55 = tag == "Form" && name == "WindowViewMode" && raw_cells.as_ref().is_some_and(|rr| is(rr.first(), "55") && rr.len() == 55);
            // a field record 47 whose inner block (39) is already the one of 8.5 (38) keeps that block's cells
            let inner85 = rv == "48" && path(r.get("at").unwrap_or(&Value::Null)).first() == Some(&39) && inner_85(raw_cells.as_deref());
            if !form55 && !inner85 && !raw_cells.as_ref().is_some_and(|rr| is(rr.first(), rv)) {
                continue;
            }
        }
        let bwa = t("V85_BWA").get(name).and_then(sv);
        if ctx.opts.v85 && tag == "Table" && bwa.is_some() {
            // a table stored before 8.5 (record 70) keeps the same cells, 2 when never set
            let old_raw = if old_table { Some(&rawc_c) } else { None };
            if let Some(raw) = old_raw.or(done.raw.as_ref()) {
                let i = match name {
                    "HorizontalLines" => 93,
                    "VerticalLines" => 94,
                    _ => 102,
                };
                if is(raw.get(i), "1") {
                    w.leaf(&format!("{name}BWA"), "true");
                } else if is(raw.get(i), "0") {
                    w.leaf(&format!("{name}BWA"), "false");
                }
                continue;
            }
            if let Some(bv) = at_c(&c, &path(r.get("at").unwrap_or(&Value::Null))) {
                let bs = js(bv);
                if bwa == Some("zero") && bs == "0" {
                    w.leaf(&format!("{name}BWA"), "false");
                    continue;
                }
                if bwa == Some("base") && Some(bs.as_str()) == r.get("base").and_then(sv) {
                    w.leaf(&format!("{name}BWA"), "false");
                    continue;
                }
                if name == "UseAlternationRowColor" && bs == "1" {
                    continue;
                }
            }
        }
        let base = r.get("base").and_then(sv);
        if let Some(code) = r.get("ext").map(|e| e.as_str().map(String::from).unwrap_or_else(|| e.to_string())) {
            let e = |k: &str| ext.and_then(|x| x.iter().find(|(a, _)| a == k)).map(|(_, v)| v);
            if tag == "Form" && e("7").is_some() && e(&code).is_none() && matches!(name, "AutoShowState" | "ReportResultViewMode" | "ViewModeApplicationOnSetReportResult") {
                w.leaf(name, "Auto");
                continue;
            }
            let Some(x) = e(&code) else { continue };
            if let B::S(s) = x {
                w.leaf(name, s);
                continue;
            }
            if let Some(flag) = ext_bool(x) {
                let f = js(flag);
                if r.get("bool").is_some_and(|b| b.as_bool() == Some(true)) && (f == "0" || f == "1") {
                    w.leaf(name, if f == "1" { "true" } else { "false" });
                }
                continue;
            }
            let s = ser(x);
            match vals_get(&r, &s).and_then(sv) {
                Some(v) if has_val(&r, &s) => w.leaf(name, v),
                _ => ctx.note(format!("{tag}.{name} = {s}")),
            }
            continue;
        }
        if let Some(multi) = r.get("multi").and_then(|m| m.as_array()) {
            if let Some(older) = r.get("older") {
                let below = older.get("below").and_then(|b| b.as_f64().or_else(|| b.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0.0);
                if done.rawc.as_ref().is_some_and(|rr| num(rr.first()).unwrap_or(f64::NAN) < below) && !inner_85(done.rawc.as_deref()) {
                    let s = ser_opt(at_c(&c, &path(older.get("at").unwrap_or(&Value::Null))));
                    if let Some(v) = older.get("values").and_then(|v| v.get(&s)).and_then(sv) {
                        w.leaf(name, v);
                    }
                    continue;
                }
            }
            let src: &[B] = if r.get("raw").is_some_and(|x| x.as_bool() == Some(true)) && done.rawc.is_some() { done.rawc.as_deref().unwrap() } else { &c[..] };
            let s = multi.iter().map(|p| ser_opt(at_c(src, &path(p)))).collect::<Vec<_>>().join("|");
            if s == "undefined" {
                if let (Some(u), Some(from)) = (r.get("unrecorded"), done.from) {
                    let line = u.get("line").and_then(sv).unwrap_or("");
                    if w.lines[from.min(w.lines.len())..].iter().any(|l| l.trim() == line) {
                        w.leaf(name, u.get("value").and_then(sv).unwrap_or(""));
                    }
                    continue;
                }
            }
            if Some(s.as_str()) == base || str_vec(r.get("skip")).contains(&s) {
                continue;
            }
            if let Some(u) = r.get("unsetWhen") {
                if s == "undefined" {
                    let src2 = done.rawc.as_deref().unwrap_or(&c[..]);
                    if ser_opt(at_c(src2, &path(u.get("at").unwrap_or(&Value::Null)))) != u.get("eq").and_then(sv).unwrap_or("") {
                        continue;
                    }
                }
            }
            match vals_get(&r, &s).and_then(sv) {
                Some(v) => w.leaf(name, v),
                None => ctx.note(format!("{tag}.{name} = {s}")),
            }
            continue;
        }
        let rpath = path(r.get("at").unwrap_or(&Value::Null));
        let use_raw = r.get("raw").is_some_and(|x| x.as_bool() == Some(true)) && raw_cells.is_some();
        let src: &[B] = if use_raw { raw_cells.as_deref().unwrap() } else { cells };
        let mut v: Option<B> = at_c(src, &rpath).cloned();
        if ctx.opts.v85 {
            if let Some(old) = older_rules.and_then(|o| o.get(name)) {
                if old.get("at").is_some() && old.get("base").and_then(sv) == base {
                    v = done.rawc.as_ref().and_then(|rr| at_c(rr, &path(old.get("at").unwrap()))).cloned();
                }
            }
        }
        let mut s = ser_opt(v.as_ref());
        if ov.and_then(|o| o.get(name)).is_some() && vals_get(&r, &s).and_then(sv) == Some("") {
            continue;
        }
        // a form record 55 (stored before 8.5) has the same tail as 59 without its last 4 cells
        let form55 = tag == "Form" && ctx.form83 && done.raw.as_ref().is_some_and(|r| is(r.first(), "55") && r.len() == 55);
        let unset = if ctx.opts.v85 && (!(tag == "Form" && ctx.form83) || form55) { t("V85_UNSET").get(format!("{tag}.{name}")) } else { None };
        let explicit = unset.and_then(|u| {
            let raw = done.raw.as_ref()?;
            Some(match u.get("end").and_then(|e| e.as_u64()) {
                Some(e) => {
                    let e = if form55 { (e as usize).checked_sub(4)? } else { e as usize };
                    ser_opt(raw.len().checked_sub(e).and_then(|i| get(raw, i)))
                }
                None => ser_opt(at_c(raw, &path(u.get("path").unwrap_or(&Value::Null)))),
            })
        });
        if name == "Group" && explicit.as_deref() == Some("5") {
            w.leaf(name, "AutoScreenTypeSensitive");
            continue;
        }
        if let Some(u) = unset {
            let hit = match u.get("value").and_then(sv) {
                None => false,
                Some(val) => explicit.as_deref() == Some(val),
            };
            if hit {
                continue;
            }
            if tag == "UsualGroup" && is(rc(&[20, 0]), "38") {
                if let Some(m) = rc(&path(u.get("path").unwrap_or(&Value::Null))) {
                    v = Some(m.clone());
                    s = ser(m);
                }
            }
        }
        if v.is_none() && name == "FileDragMode" {
            w.leaf(name, "AsFile");
            continue;
        }
        // a choice table, or one whose cell 108 is 2, keeps the platform's own mode: 8.5 writes no default for it
        let choice_default = old_table && name == "RowSelectionMode" && (is(c.get(22), "1") || is(rawc_c.get(108), "2"));
        let Some(v) = v else {
            if ctx.opts.v85 && !choice_default {
                if let Some(d) = v85_default(tag, name) {
                    w.leaf(name, d);
                }
            }
            continue;
        };
        if Some(s.as_str()) == base {
            let bx = r.get("baseXml").and_then(sv);
            if let Some(bx) = bx.filter(|bx| !(ctx.opts.v85 && name == "CheckBoxType") && !(omit_checkbox_auto && *bx == "Auto")) {
                w.leaf(name, bx);
            } else if ctx.opts.v85 && !choice_default {
                if let Some(d) = v85_default(tag, name) {
                    w.leaf(name, d);
                }
            }
            continue;
        }
        let pk = props_kind(name);
        let null_values = r.get("values").and_then(obj).is_some_and(|m| m.values().any(|x| x.is_null()));
        if pk == "localString" || null_values {
            if !w.local(name, Some(&v), "", None) {
                ctx.note(format!("{tag}.{name}: {s}"));
            }
            continue;
        }
        if pk == "number" && crate::re!(r"^-?\d+(\.\d+)?$").is_match(&s) {
            w.leaf(name, &s);
            continue;
        }
        if pk == "string" {
            if let B::S(x) = &v {
                w.leaf(name, x);
                continue;
            }
        }
        if has_val(&r, &s) {
            if let Some(x) = vals_get(&r, &s).and_then(sv) {
                let attrs = r.get("xsiType").and_then(sv).map(|x| format!(" xsi:type=\"{x}\"")).unwrap_or_default();
                w.leaf_a(name, &v85_value(ctx, name, x), &attrs);
                continue;
            }
        }
        if let Some(x) = t("EXTRA_VALUES").get(tag).and_then(|m| m.get(name)).and_then(|m| m.get(&s)).and_then(sv) {
            w.leaf(name, x);
            continue;
        }
        ctx.note(format!("{tag}.{name} = {s}"));
    }
}

// ---------------------------------------------------------------- colours, fonts, borders

fn no_names(_: &str) -> Option<String> {
    None
}

fn border_prop(ctx: &Ctx, tag: &str, c: &[B], done: &mut Done) {
    if tag == "HTMLDocumentField" && !ctx.opts.v85 {
        return;
    }
    let Some(bp) = t("BORDER_PATHS").get(tag).and_then(|v| v.as_array()) else { return };
    let (i0, i1) = (bp.first().and_then(|x| x.as_u64()).unwrap_or(0) as usize, bp.get(1).and_then(|x| x.as_u64()).unwrap_or(0) as usize);
    let def = bp.get(2).map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string())).unwrap_or_default();
    let Some(block) = list(c.get(i0)) else { return };
    let Some(mut b) = list(block.get(i1)).cloned() else { return };
    if tag == "LabelDecoration" && b.len() == 3 && is(b.get(1), "0") && is_uuid(&js_opt(block.get(i1 + 4))) {
        b.extend(block[i1 + 1..(i1 + 5).min(block.len())].iter().cloned());
    }
    if is(b.get(1), "1") {
        if let Some(r) = list(b.get(2)) {
            if r.len() == 1 && is(r.first(), "0") {
                done.set("Border", |_, w| w.empty("Border", " ref=\"0\""));
                return;
            }
            let name = if r.len() == 1 { t("BORDER_REFS").get(js(&r[0])).and_then(sv).map(String::from) } else { None };
            let bs = ser(&B::L(b.clone()));
            match name {
                Some(n) => done.set("Border", move |_, w| w.empty("Border", &format!(" ref=\"style:{}\"", esc_attr(&n)))),
                None => done.set("Border", move |ctx, _| ctx.note(format!("{}.Border {bs}", "Element"))),
            }
            return;
        }
    }
    if b.len() < 7 {
        return;
    }
    if js_opt(b.get(3)) == def && is(b.get(4), "1") && is(b.get(1), "0") {
        done.set("Border", |_, _| {});
        return;
    }
    let style = t("BORDER_STYLES").get(js_opt(b.get(3))).and_then(sv).map(String::from);
    let (Some(style), true) = (style, is(b.get(1), "0")) else {
        let bs = format!("{tag}.Border {}", ser(&B::L(b.clone())));
        done.set("Border", move |ctx, _| ctx.note(bs.clone()));
        return;
    };
    let width = js_opt(b.get(4));
    done.set("Border", move |_, w| {
        w.open("Border", &format!(" width=\"{width}\""));
        w.leaf_a("v8ui:style", &style, " xsi:type=\"v8ui:ControlBorderType\"");
        w.close("Border");
    });
}

/// The colour and font cells hold at the same positions in every record version: read before the upgrade.
pub fn color_props(ctx: &Ctx, tag: &str, c: &[B], done: &mut Done, raw_c: &[B]) {
    border_prop(ctx, tag, if tag == "LabelDecoration" || tag == "PictureDecoration" { raw_c } else { c }, done);
    let c = raw_c;
    let Some(cp) = t("COLOR_PATHS").get(tag).and_then(obj) else { return };
    let mirror = t("PICTURE_COLOR_MIRROR").get(tag);
    for (prop, p) in cp {
        let cell = at_c(c, &path(p)).cloned();
        let prop = prop.clone();
        if prop.ends_with("Font") {
            let font_compat = if ctx.opts.ext == Some(false) { ctx.opts.compat as f64 } else { 0.0 };
            let mut fa = font_text(cell.as_ref(), &|id: &str| ctx.opts.ref_name(id), true, font_compat);
            if let (Some(f), false) = (&fa, ctx.opts.v85) {
                let l = cell.as_ref().and_then(|x| x.list());
                if is(l.and_then(|l| l.get(1)), "2") && list(l.and_then(|l| l.get(3))).is_some_and(|r| r.len() == 1 && is(r.first(), "-48")) {
                    fa = Some(f.replace(" ref=\"style:TitleLevel1\"", " ref=\"-48\""));
                }
            }
            if fa.is_none() {
                if let Some(l) = cell.as_ref().and_then(|x| x.list()) {
                    let font = l.iter().map(js).collect::<Vec<_>>().join(",");
                    if (tag == "RadioButtonField" && prop == "TitleFont" && (font == "7,3,0,0,100" || font == "8,3,0,0,100"))
                        || (tag == "UsualGroup" && prop == "TitleFont" && font == "6,3,0,0" && is(c.first(), "17"))
                    {
                        fa = Some(" kind=\"AutoFont\"".into());
                    }
                }
            }
            match fa {
                Some(fa) => done.set(&prop.clone(), move |_, w| w.empty(&prop, &fa)),
                None => done.set(&prop, |_, _| {}),
            }
            continue;
        }
        let mut txt = color_text(cell.as_ref(), &|id: &str| ctx.opts.ref_name(id));
        let joined = cell.as_ref().and_then(|x| x.list()).map(|l| l.iter().map(js).collect::<Vec<_>>().join(","));
        if ctx.opts.v85 && ctx.opts.version != "2.22" && tag == "PictureDecoration" && prop == "TextColor" && joined.as_deref() == Some("3,3,-3")
            && mirror.is_some_and(|m| at_c(c, &path(m)).is_some()) {
                txt = None;
            }
        if txt.is_none() && tag == "Button" && prop == "BackColor" {
            if let Some(j) = &joined {
                if crate::re!(r"^[34],4,-1(?:,4)?$").is_match(j) && !ctx.opts.v85 {
                    txt = Some("auto".into());
                }
            }
        }
        if txt.as_deref().is_some_and(|x| crate::re!(r"^0:[0-9a-f-]{36}$").is_match(x)) && ctx.opts.unresolved_type.is_some() {
            txt = None;
        }
        if let (Some(x), false) = (&txt, ctx.opts.v85) {
            if x.starts_with("pal:") {
                txt = if x == "pal:FirstBrand" { None } else { Some("auto".into()) };
            }
        }
        if txt.is_none() && !ctx.opts.v85 {
            if let Some(l) = cell.as_ref().and_then(|x| x.list()) {
                if is(l.get(1), "4") && list(l.get(2)).is_some_and(|v| v.len() == 1 && num(v.first()).unwrap_or(0.0) > 0.0) {
                    txt = Some("auto".into());
                }
            }
        }
        if prop == "TextColor" && ctx.opts.v85 && ctx.opts.version != "2.22" && mirror.is_some() {
            if let Some(x) = txt.clone() {
                done.set("PictureColor", move |_, w| w.leaf("PictureColor", &x));
            }
        }
        match txt {
            Some(x) => {
                let p2 = prop.clone();
                done.set(&prop, move |_, w| w.leaf(&p2, &x))
            }
            None => done.set(&prop, |_, _| {}),
        }
    }
}

/// A field record whose inner block (cell 39) is the one 8.5 writes (version 38).
fn inner_85(rawc: Option<&[B]>) -> bool {
    rawc.is_some_and(|r| is(r.first(), "47") && list(r.get(39)).is_some_and(|i| is(i.first(), "38")))
}
