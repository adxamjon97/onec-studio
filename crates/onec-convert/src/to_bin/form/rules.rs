//! Records from their learned skeletons, and properties put into cells by the rules
//! the export reads them with (port of v8-form-build.js: skeleton, rulesOf, applyRule, to85, post85).
use super::cells::*;
use super::ctx::Ctx;
use super::data::{cell, item_uuid, t, RULES, SK};
use crate::to_bin::brace::B;
use crate::tree::parse::Element;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// A learned bare record and where its parts go.
#[derive(Clone, Default)]
pub struct Skel {
    pub c: B,
    /// companion tag -> the index of its flag
    pub flags: Vec<(String, usize)>,
    /// the index of the children count (-1: none)
    pub items: i64,
    /// the path of the events block
    pub events: Option<Vec<usize>>,
    pub event_at: HashMap<String, Vec<usize>>,
    pub event_ids: Vec<String>,
    /// 8.5: a block an 8.5 field keeps after a flag
    pub inline: Option<Value>,
}

impl Skel {
    pub fn flag(&self, tag: &str) -> Option<usize> {
        self.flags.iter().find(|(k, _)| k == tag).map(|(_, v)| *v)
    }
}

fn skel_of(v: &Value) -> Skel {
    Skel {
        c: cell(v.get("c").unwrap_or(&Value::Null)),
        flags: v
            .get("flags")
            .and_then(|f| f.as_object())
            .map(|m| {
                m.iter()
                    .filter_map(|(k, x)| Some((k.clone(), x.as_u64()? as usize)))
                    .collect()
            })
            .unwrap_or_default(),
        items: v.get("items").and_then(|x| x.as_i64()).unwrap_or(-1),
        events: v.get("events").filter(|x| x.is_array()).map(path_of),
        event_at: v
            .get("eventAt")
            .and_then(|m| m.as_object())
            .map(|m| m.iter().map(|(k, p)| (k.clone(), path_of(p))).collect())
            .unwrap_or_default(),
        event_ids: v
            .get("eventIds")
            .and_then(|a| a.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default(),
        inline: v.get("inline").cloned(),
    }
}

const SKELETON_LIKE: [(&str, &str); 2] =
    [("DendrogramField", "13"), ("GeographicalSchemaField", "16")];
pub fn skeleton_like(tag: &str) -> Option<&'static str> {
    SKELETON_LIKE
        .iter()
        .find(|(k, _)| *k == tag)
        .map(|(_, v)| *v)
}
const TAG_RULES: [(&str, &str); 3] = [
    ("Addition0", "SearchStringAddition"),
    ("Addition1", "ViewStatusAddition"),
    ("Addition2", "SearchControlAddition"),
];

static NEWER_FIRST_85: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"^(Tree|Attribute|Column|Command|AutoCommandBar|ContextMenu|ExtendedTooltip|Page|ColumnGroup|CommandBar) ").unwrap()
});

/// The learned bare record of a part at the version its rules describe.
pub fn skeleton(key: &str, fmt: &str, notes: &mut Vec<String>) -> Option<Skel> {
    let get = |k: String| SK.get(&k);
    let mut s = if fmt == "85" && NEWER_FIRST_85.is_match(key) {
        get(format!("85 {key}")).or_else(|| get(format!("83 {key}")))
    } else {
        get(format!("83 {key}")).or_else(|| get(format!("85 {key}")))
    }
    .map(skel_of);
    let mut parts = key.split(' ');
    let tag = parts.next().unwrap_or("").to_string();
    let ver = parts.next().unwrap_or("").to_string();
    if s.is_none() {
        if let Some(like) = skeleton_like(&tag) {
            if let Some(v) =
                get(format!("83 ChartField {ver}")).or_else(|| get(format!("85 ChartField {ver}")))
            {
                let mut k = skel_of(v);
                if let Some(l) = k.c.list_mut() {
                    if l.len() > 5 {
                        l[5] = B::from(like);
                    }
                    if like == "16" && l.len() > 39 {
                        l[39] = crate::to_bin::brace::parse(
                            "{2,50,10,1,1,0,{0,1,0},{3,4,{0}},1,0,0,1,0}",
                        )
                        .unwrap();
                    }
                }
                s = Some(k);
            }
        }
    }
    let Some(mut s) = s else {
        notes.push(format!("нет записи-образца для {key}"));
        return None;
    };
    let rule_tag = TAG_RULES
        .iter()
        .find(|(k, _)| *k == tag)
        .map(|(_, v)| *v)
        .unwrap_or(&tag);
    let rules = rules_of(rule_tag);
    let version_ok = rules
        .get("_version")
        .and_then(|v| v.as_str())
        .is_none_or(|v| v == ver);
    if version_ok {
        let c0 = head(&s.c).to_string();
        for (n, r) in rules.iter() {
            if n.starts_with('_') {
                continue;
            }
            let Some(at) = r.get("at").filter(|a| a.is_array()).map(path_of) else {
                continue;
            };
            let Some(base) = r.get("base").and_then(|b| b.as_str()) else {
                continue;
            };
            if base.contains("never")
                || truthy(r.get("ext"))
                || r.get("multi").is_some_and(|m| !m.is_null())
            {
                continue;
            }
            if r.get("rawVersion")
                .and_then(|v| v.as_str())
                .is_some_and(|v| v != c0)
            {
                continue;
            }
            if at.len() > 2 && get_at(&s.c, &at).is_none() {
                continue;
            }
            if truthy(r.get("inBlock")) && get_at(&s.c, &at).is_none() {
                continue;
            }
            set_at(&mut s.c, &at, cell_of(base));
        }
    }
    Some(s)
}

pub fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        _ => true,
    }
}

static MERGED: LazyLock<Mutex<HashMap<String, &'static Map<String, Value>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// The rules of a kind as the export merges them.
pub fn rules_of(tag: &str) -> &'static Map<String, Value> {
    if let Some(r) = MERGED.lock().unwrap().get(tag) {
        return r;
    }
    let shared_default = match tag {
        "AutoCommandBar" | "ContextMenu" => Some("CommandBar"),
        _ => None,
    };
    let shared = t("SHARED_RULES")
        .get(tag)
        .and_then(|v| v.as_str())
        .or(shared_default);
    let mut r: Map<String, Value> = RULES
        .get(tag)
        .or_else(|| shared.and_then(|s| RULES.get(s)))
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    if let Some(extra) = t("EXTRA_RULES").get(tag).and_then(|v| v.as_object()) {
        let mut m = extra.clone();
        for (k, v) in r {
            m.insert(k, v);
        }
        r = m;
    }
    if let Some(over) = t("OVERRIDE_RULES").get(tag).and_then(|v| v.as_object()) {
        if r.contains_key("_version") {
            for (k, v) in over {
                r.insert(k.clone(), v.clone());
            }
        }
    }
    let leaked: &'static Map<String, Value> = Box::leak(Box::new(r));
    MERGED.lock().unwrap().insert(tag.into(), leaked);
    leaked
}

pub fn rule_version(tag: &str) -> Option<String> {
    let alt = match tag {
        "AutoCommandBar" | "ContextMenu" => Some("CommandBar"),
        _ => None,
    };
    RULES
        .get(tag)
        .or_else(|| alt.and_then(|a| RULES.get(a)))
        .and_then(|r| r.get("_version"))
        .and_then(|v| v.as_str())
        .map(String::from)
}

fn values_of(r: &Value) -> Vec<(String, Option<String>)> {
    r.get("values")
        .and_then(|v| v.as_object())
        .map(|m| {
            m.iter()
                .map(|(k, v)| (k.clone(), v.as_str().map(String::from)))
                .collect()
        })
        .unwrap_or_default()
}
fn multi_of(r: &Value) -> Option<Vec<Vec<usize>>> {
    r.get("multi")
        .and_then(|m| m.as_array())
        .map(|a| a.iter().map(path_of).collect())
}

/// A property of several cells the XML leaves out: the cells of the first value not written instead.
pub fn absent_defaults(c: &mut B, tag: &str, el: &Element) {
    for (name, r) in rules_of(tag).iter() {
        let Some(multi) = multi_of(r) else { continue };
        let skip: Vec<String> = r
            .get("skip")
            .and_then(|s| s.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        if skip.is_empty() || truthy(r.get("v85")) || el.kid(name).is_some() {
            continue;
        }
        if multi.iter().any(|p| get_at(c, p).is_none()) {
            continue;
        }
        let key = multi
            .iter()
            .map(|p| ser_opt(get_at(c, p)))
            .collect::<Vec<_>>()
            .join("|");
        let vals = values_of(r);
        if vals.is_empty() || !vals.iter().any(|(k, _)| *k == key) || skip.contains(&key) {
            continue;
        }
        let parts: Vec<&str> = skip[0].split('|').collect();
        if parts.contains(&"undefined") {
            continue;
        }
        for (i, p) in multi.iter().enumerate() {
            set_at(c, p, cell_of(parts.get(i).copied().unwrap_or("")));
        }
    }
}

/// The definition of a property in the export's property model.
fn prop_def(tag: &str, name: &str) -> Option<&'static Value> {
    t("PROPS").get("kinds")?.get(tag)?.get("props")?.get(name)
}

static NUMBER: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^-?\d+(\.\d+)?$").unwrap());

/// A property by its rule: the cell whose value the export writes as this text. False when not put.
#[allow(clippy::neg_cmp_op_on_partial_ord)] // JS semantics: a NaN must fail the comparison too
pub fn apply_rule(
    c: &mut B,
    tag: &str,
    name: &str,
    el: &Element,
    ctx: &mut Ctx,
    on_raw85: bool,
) -> bool {
    let v0 = text(Some(el), "");
    if ctx.is85()
        && name == "Group"
        && t("V85_UNSET").get(format!("{tag}.Group")).is_some()
        && v0 == "AutoScreenTypeSensitive"
    {
        return true;
    }
    if tag == "Form" && name == "SettingsStorage" {
        // the storage's id in cell 8 (a uuid as it stands when the file does not hold it)
        static UUID: LazyLock<regex::Regex> =
            LazyLock::new(|| regex::Regex::new(r"(?i)^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$").unwrap());
        let sid = if UUID.is_match(&v0) { Some(v0.clone()) } else { ctx.opts.ref_id.as_ref().and_then(|f| f(&v0)) };
        let c8 = c.list().and_then(|l| l.get(8)).and_then(|x| x.token()).unwrap_or("").to_string();
        let Some(sid) = sid.filter(|s| !s.is_empty()) else { return false };
        if !UUID.is_match(&c8) {
            return false;
        }
        c.list_mut().unwrap()[8] = B::from(sid.as_str());
        return true;
    }
    let mut r = rules_of(tag).get(name);
    if ctx.is85() && tag == "UsualGroup" && name == "Behavior" && v0 == "Auto" {
        if let Some(r) = r {
            let at = path_of(r.get("at").unwrap_or(&Value::Null));
            return set_at(
                c,
                &at,
                B::from(r.get("base").and_then(|b| b.as_str()).unwrap_or("")),
            );
        }
    }
    if r.is_none() && !ctx.is85() {
        r = t("VERSION_RULES")
            .get(format!("{tag} {}", head(c)))
            .and_then(|m| m.get(name));
    }
    let Some(r) = r else { return false };
    if r.get("always").is_some() {
        return true;
    }
    if truthy(r.get("ext")) {
        return false;
    }
    if truthy(r.get("v85")) && !ctx.is85() {
        return false;
    }
    if truthy(r.get("v85")) && truthy(r.get("raw")) && !on_raw85 {
        ctx.raw85.push((tag.into(), name.into(), el.clone()));
        return true;
    }
    if r.get("rawVersion")
        .and_then(|v| v.as_str())
        .is_some_and(|v| v != head(c))
    {
        return false;
    }
    let at = r.get("at").map(path_of).unwrap_or_default();
    let base = r.get("base").and_then(|b| b.as_str());
    if let Some(older) = r.get("older").filter(|o| !o.is_null()) {
        let below = older.get("below").and_then(|b| b.as_f64()).unwrap_or(0.0);
        let ver: f64 = head(c).parse().unwrap_or(f64::NAN);
        if !(ver < below) {
            if multi_of(r).is_none() {
                return false;
            }
        } else {
            let mut ok = None;
            if let Some(m) = older.get("values").and_then(|v| v.as_object()) {
                for (k, v) in m {
                    if v.as_str() == Some(v0.as_str()) {
                        ok = Some(k.clone());
                    }
                }
            }
            let oat = path_of(older.get("at").unwrap_or(&Value::Null));
            return ok.is_some_and(|k| set_at(c, &oat, cell_of(&k)));
        }
    }
    let vals = values_of(r);
    if let Some(multi) = multi_of(r) {
        let mk = vals
            .iter()
            .find(|(k, v)| {
                v.as_deref() == Some(v0.as_str()) && !k.split('|').any(|p| p == "undefined")
            })
            .map(|(k, _)| k.clone());
        let Some(mk) = mk else { return false };
        let parts: Vec<&str> = mk.split('|').collect();
        return multi
            .iter()
            .enumerate()
            .all(|(i, p)| set_at(c, p, cell_of(parts.get(i).copied().unwrap_or(""))));
    }
    let def = prop_def(tag, name);
    let pk = def
        .and_then(|d| d.get("kind"))
        .and_then(|k| k.as_str())
        .unwrap_or("");
    let mut v = v0.clone();
    if ctx.is85() || ctx.source_schema_minor == 21.0 || ctx.source_schema_minor == 22.0 {
        if let Some(sp) = t("V85_VALUES").get(name).and_then(|m| m.as_object()) {
            for (k, x) in sp {
                if x.as_str() == Some(v.as_str()) {
                    v = k.clone();
                }
            }
        }
        if let Some(df) = t("V85_DEFAULTS").get(tag) {
            if df.get(name).and_then(|x| x.as_str()) == Some(v.as_str())
                && !at.is_empty()
                && base.is_some_and(|b| !b.contains("never"))
            {
                return set_at(c, &at, cell_of(base.unwrap()));
            }
        }
    }
    if pk == "localString" || vals.iter().any(|(_, x)| x.is_none()) {
        return set_at(c, &at, local_block(Some(el)));
    }
    if pk == "number" && NUMBER.is_match(&v) {
        return set_at(c, &at, B::from(v));
    }
    if pk == "string" {
        return set_at(c, &at, fs(&el.text));
    }
    if let Some(extra) = t("EXTRA_VALUES")
        .get(tag)
        .and_then(|m| m.get(name))
        .and_then(|m| m.as_object())
    {
        for (ek, x) in extra {
            if x.as_str() == Some(v.as_str()) {
                return set_at(c, &at, cell_of(ek));
            }
        }
    }
    if r.get("baseXml").and_then(|b| b.as_str()) == Some(v.as_str()) {
        if let Some(b) = base {
            return set_at(c, &at, cell_of(b));
        }
    }
    if pk == "boolean" {
        let dflt = def.and_then(|d| d.get("default")).and_then(|d| d.as_str());
        if let Some(b) = base {
            if dflt == Some(v.as_str())
                && !at.is_empty()
                && (b == "0" || b == "1")
                && v == (if b == "1" { "true" } else { "false" })
            {
                let other = if b == "1" { "0" } else { "1" };
                let want = if v == "true" { "false" } else { "true" };
                if vals
                    .iter()
                    .any(|(k, x)| k == other && x.as_deref() == Some(want))
                {
                    return set_at(c, &at, cell_of(b));
                }
            }
        }
    }
    let now = ser_opt(get_at(c, &at));
    let mut chosen = vals
        .iter()
        .find(|(k, x)| x.as_deref() == Some(v.as_str()) && ser(&cell_of(k)) == now)
        .map(|(k, _)| k.clone());
    if chosen.is_none() {
        chosen = vals
            .iter()
            .find(|(_, x)| x.as_deref() == Some(v.as_str()))
            .map(|(k, _)| k.clone());
    }
    if let Some(k) = chosen {
        if let Some(pd) = r.get("parentDefault").and_then(|p| p.as_str()) {
            if !ensure_parent(c, &at, pd) {
                return false;
            }
        }
        return set_at(c, &at, cell_of(&k));
    }
    let numeric = truthy(r.get("numeric"))
        || (!vals.is_empty() && vals.iter().all(|(k, x)| x.as_deref() == Some(k.as_str())));
    if numeric && NUMBER.is_match(&v) {
        return set_at(c, &at, B::from(v));
    }
    false
}

/// A record is a stored item: `{ver, {id, ITEM}, ...}`.
pub fn is_record(x: &B) -> bool {
    x.list()
        .and_then(|l| l.get(1))
        .and_then(|s| s.list())
        .and_then(|s| s.get(1))
        .and_then(|u| u.token())
        == Some(item_uuid())
}

/// The importance of an item for the adaptive layout.
pub fn display_importance_index(tag: &str, raw: &B) -> Option<usize> {
    let l = raw.list()?;
    let v = head(raw);
    let tk = |i: usize| l.get(i).and_then(|x| x.token());
    if tag.ends_with("Field") && matches!(v, "34" | "35" | "37" | "48") && l.len() > 53 {
        return Some(53);
    }
    if matches!(
        tag,
        "SearchControlAddition" | "SearchStringAddition" | "ViewStatusAddition"
    ) {
        let at = match v {
            "5" => l.len() as i64 - 1,
            "6" => l.len() as i64 - 2,
            _ => -1,
        };
        if at >= 21 && tk(at as usize).is_some_and(|x| x.len() == 1 && ("0"..="5").contains(&x)) {
            return Some(at as usize);
        }
    }
    if tag == "Page" && v == "22" {
        return Some(l.len() - 1);
    }
    if tag == "ButtonGroup" && v == "22" && (l.len() == 28 || l.len() == 29) {
        return Some(l.len() - 1);
    }
    t("DISPLAY_IMPORTANCE_AT")
        .get(format!("{tag} {v}"))
        .and_then(|x| x.as_u64())
        .map(|x| x as usize)
}
pub fn display_importance(c: &mut B, tag: &str, el: &Element) {
    let Some(at) = display_importance_index(tag, c) else {
        return;
    };
    let v = attr(el, "DisplayImportance");
    let code = t("DISPLAY_IMPORTANCE").as_object().and_then(|m| {
        m.iter()
            .find(|(_, x)| x.as_str().is_some() && x.as_str() == v)
            .map(|(k, _)| k.clone())
    });
    if let Some(l) = c.list_mut() {
        if at < l.len() {
            l[at] = B::from(code.unwrap_or_else(|| "0".into()));
        }
    }
}

/// 8.3.27 too keeps a newer record where the XML has what only it holds.
pub fn newer_83(tag: &str, el: &Element) -> bool {
    match tag {
        "Table" => el.kid("ShowCommandBar").is_some() || attr(el, "DisplayImportance").is_some(),
        "InputField" => el.kid("Picture").is_some() || attr(el, "DisplayImportance").is_some(),
        "Button" => text(Some(el), "VerticalStretch") == "true",
        _ => false,
    }
}

/// Move a record of the rules' version into the newer record (8.5, or the newer 8.3.27 one).
pub fn to85(
    key: &str,
    tag: &str,
    c: &mut B,
    raws: Vec<(String, String, Element)>,
    ctx: &mut Ctx,
    el: &Element,
) -> Option<(B, Skel)> {
    let pre = if ctx.is85() {
        "85"
    } else if newer_83(tag, el) {
        "83"
    } else {
        return None;
    };
    let versions = t("VERSIONS");
    let nested = t("NESTED_KIND");
    let want_tag = if skeleton_like(tag).is_some() {
        "ChartField"
    } else {
        tag
    };
    let c0 = head(c).to_string();
    let c5 = tok(c, 5).unwrap_or("").to_string();
    let mut best: Option<(String, Value, Skel)> = None;
    for (k, sv) in SK.iter() {
        let mut it = k.split(' ');
        if it.next() != Some(pre) {
            continue;
        }
        let (Some(kt), Some(kv), None) = (it.next(), it.next(), it.next()) else {
            continue;
        };
        if kt != want_tag || kv == c0 || !kv.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let v = versions
            .get(format!("{key} {kv} {c5}"))
            .or_else(|| versions.get(format!("{key} {kv}")));
        let Some(v) = v else { continue };
        if v.get("to").and_then(|x| x.as_str()) != Some(c0.as_str()) {
            continue;
        }
        let better = best.as_ref().is_none_or(|(bv, _, _)| {
            kv.parse::<i64>().unwrap_or(0) > bv.parse::<i64>().unwrap_or(0)
        });
        if better {
            best = Some((
                kv.to_string(),
                v.get("map").cloned().unwrap_or(Value::Null),
                skel_of(sv),
            ));
        }
    }
    let Some((ver, map, bsk)) = best else {
        if pre == "83" {
            ctx.note(format!("{tag}: нет записи новой версии"));
            return None;
        }
        // the record stays at its version: the raw 8.5 properties go to it as they are
        for (rt, rn, re) in raws {
            if !apply_rule(c, &rt, &rn, &re, ctx, true) {
                ctx.note(format!("{rt}.{rn} не переводится"));
            }
        }
        post85(c, tag, el, ctx);
        return None;
    };
    let c = &*c;
    let mut out = bsk.c.clone();
    let own = nested.get(format!("{key} {ver}"));
    if let Some(like) = skeleton_like(tag) {
        if let Some(l) = out.list_mut() {
            l[5] = B::from(like);
        }
    }
    // the 8.5 cells the rules read from the 8.5 record start at their base
    if pre == "85" {
        static NEVER: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new("never").unwrap());
        for (_, r) in rules_of(tag) {
            if !truthy(r.get("v85")) || !truthy(r.get("raw")) {
                continue;
            }
            let Some(base) = r.get("base").filter(|b| !b.is_null()) else { continue };
            let base = js_str(base);
            if NEVER.is_match(&base) {
                continue;
            }
            if let Some(rv) = r.get("rawVersion").filter(|x| truthy(Some(x))) {
                if js_str(rv) != ver {
                    continue;
                }
            }
            if let Some(multi) = r.get("multi").filter(|x| truthy(Some(x))).and_then(|m| m.as_array()) {
                let bs: Vec<&str> = base.split('|').collect();
                for (i, p) in multi.iter().enumerate() {
                    if let Some(b) = bs.get(i) {
                        set_at(&mut out, &path_of(p), cell_of(b));
                    }
                }
            } else if let Some(at) = r.get("at").filter(|x| truthy(Some(x))) {
                set_at(&mut out, &path_of(at), cell_of(&base));
            }
        }
    }
    #[allow(clippy::too_many_arguments)] // a recursive helper: its state is passed down as is
    fn put(
        dst: &mut B,
        src: &B,
        m: &Value,
        top: bool,
        tag: &str,
        c0: &str,
        best_ver: &str,
        c5: &str,
        own: Option<&Value>,
    ) {
        let Some(m) = m.as_array() else { return };
        let Some(srcl) = src.list() else { return };
        for (j, x) in m.iter().enumerate() {
            let Some(val) = srcl.get(j) else { continue };
            if x.is_null() || x.as_i64() == Some(-1) {
                continue;
            }
            let Some(dl) = dst.list_mut() else { return };
            if let Some(xi) = x.as_u64() {
                let xi = xi as usize;
                while dl.len() <= xi {
                    dl.push(crate::to_bin::brace::hole());
                }
                let d = &dl[xi];
                let button_command = top && tag == "Button" && xi == 8;
                if top && tag == "RadioButtonField" && xi == 39 {
                    if let (B::L(dv), B::L(vv)) = (d, val) {
                        if vv.len() >= 12
                            && dv.first().and_then(|z| z.token()) == Some("11")
                            && vv.first().and_then(|z| z.token()) == Some("8")
                        {
                            let mut nd = dv.clone();
                            nd[1..12].clone_from_slice(&vv[1..12]);
                            dl[xi] = B::L(nd);
                            continue;
                        }
                    }
                }
                let digits = |b: &B| {
                    b.list()
                        .and_then(|l| l.first())
                        .and_then(|z| z.token())
                        .is_some_and(|z| !z.is_empty() && z.bytes().all(|c| c.is_ascii_digit()))
                };
                if let (false, B::L(dv), B::L(vv)) = (button_command, d, val) {
                    if !is_record(d)
                        && digits(d)
                        && digits(val)
                        && dv[0] != vv[0]
                        && dv.len() > vv.len()
                    {
                        let mut merged = dv.clone();
                        merged[1..vv.len()].clone_from_slice(&vv[1..]);
                        dl[xi] = B::L(merged);
                        continue;
                    }
                }
                if top
                    && matches!((d, val), (B::L(_), B::L(_)))
                    && head(val) == c0
                    && head(d) == best_ver
                {
                    let mut nv = val.clone();
                    if let Some(l) = nv.list_mut() {
                        l[0] = B::from(best_ver);
                    }
                    dl[xi] = nv;
                } else {
                    dl[xi] = val.clone();
                }
                continue;
            }
            if let Some(pair) = x.as_array() {
                let Some(xi) = pair.first().and_then(|z| z.as_u64()).map(|z| z as usize) else {
                    continue;
                };
                while dl.len() <= xi {
                    dl.push(crate::to_bin::brace::hole());
                }
                if top {
                    if let Some(o) = own
                        .and_then(|o| o.get(xi.to_string()))
                        .and_then(|z| z.as_str())
                    {
                        if o != c5 {
                            dl[xi] = val.clone();
                            continue;
                        }
                    }
                }
                if matches!((&dl[xi], val), (B::L(_), B::L(_))) {
                    let sub = pair.get(1).cloned().unwrap_or(Value::Null);
                    put(&mut dl[xi], val, &sub, false, tag, c0, best_ver, c5, None);
                } else {
                    dl[xi] = val.clone();
                }
                continue;
            }
            if let Some(at) = x.get("at").and_then(|z| z.as_u64()) {
                let at = at as usize;
                while dl.len() <= at {
                    dl.push(crate::to_bin::brace::hole());
                }
                dl[at] = val.clone();
            }
        }
    }
    put(&mut out, c, &map, true, tag, &c0, &ver, &c5, own);
    if let Some(l) = out.list_mut() {
        l[0] = B::from(ver.clone());
    }
    if pre == "83" {
        let shown = match text(Some(el), "ShowCommandBar").as_str() {
            "false" => Some("0"),
            "true" => Some("1"),
            "auto" => Some("2"),
            _ => None,
        };
        if let Some(l) = out.list_mut() {
            if tag == "Table" && l.len() > 104 {
                l[103] = B::from(if shown.is_none() { "0" } else { "1" });
                l[104] = B::from(shown.unwrap_or("2"));
            }
            if tag == "Button" && text(Some(el), "VerticalStretch") == "true" && l.len() > 39 {
                l[39] = B::from("1");
            }
        }
        display_importance(&mut out, tag, el);
        let sk = Skel {
            c: out.clone(),
            ..bsk
        };
        return Some((out, sk));
    }
    for (rt, rn, re) in raws {
        if !apply_rule(&mut out, &rt, &rn, &re, ctx, true) {
            ctx.note(format!("{rt}.{rn} не переводится"));
        }
    }
    post85(&mut out, tag, el, ctx);
    let sk = Skel {
        c: out.clone(),
        ..bsk
    };
    Some((out, sk))
}

fn js_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        x => x.to_string(),
    }
}
fn find_last(el: &Element, f: impl Fn(&Element) -> bool) -> Option<usize> {
    el.children.iter().rposition(f)
}
fn put_cell(out: &mut B, i: usize, v: &str) {
    if let Some(l) = out.list_mut() {
        while l.len() <= i {
            l.push(crate::to_bin::brace::hole());
        }
        l[i] = B::from(v);
    }
}

/// The cells only an 8.5 record has: the unset marks and a table's switches of lines and row colouring.
pub fn post85(out: &mut B, tag: &str, el: &Element, ctx: &mut Ctx) {
    display_importance(out, tag, el);
    let rules = rules_of(tag);
    let h = head(out).to_string();
    let at = |out: &B, i: usize| out.list().and_then(|l| l.get(i)).and_then(|x| x.token()).map(|s| if s == crate::to_bin::brace::HOLE { "undefined".to_string() } else { s.to_string() });
    if h == "48" && rules.contains_key("AutoEditMode") && el.kid("AutoEditMode").is_none() {
        let a26 = at(out, 26).unwrap_or_else(|| "undefined".into());
        let v = if ctx.source_schema_minor < 21.0 && a26 == "2" { "3".to_string() } else { a26 };
        put_cell(out, 59, &v);
    }
    if h == "48" && rules.contains_key("CellHyperlink") && rules.contains_key("CellHyperlinkRepresentation") {
        let legacy = find_last(el, |p| p.local == "CellHyperlink");
        let representation = find_last(el, |p| p.local == "CellHyperlinkRepresentation");
        let gt = |a: Option<usize>, b: Option<usize>| a.map_or(-1i64, |x| x as i64) > b.map_or(-1i64, |x| x as i64);
        if gt(legacy, representation) {
            let v = if text(Some(&el.children[legacy.unwrap()]), "") == "true" { "1" } else { "0" };
            put_cell(out, 69, v);
        }
        let enabled = find_last(el, |p| p.local == "CellHyperlink" && text(Some(p), "") == "true");
        let display = find_last(el, |p| p.local == "CellHyperlinkDisplayVariant");
        if gt(enabled, display) {
            put_cell(out, 70, "1");
        }
        let v = if at(out, 69).as_deref() == Some("1") { "1" } else { "0" };
        put_cell(out, 22, v);
    }
    if tag == "RadioButtonField" && ctx.source_schema_minor < 19.0 && el.kid("Orientation").is_none() {
        set_at(out, &[39, 13], B::from("2"));
    }
    if tag == "Button" && h == "34" {
        let importance = text(Some(el), "ButtonImportance");
        put_cell(out, 51, if text(Some(el), "ShowAsCard") == "true" { "1" } else { "0" });
        put_cell(out, 56, match importance.as_str() {
            "Main" => "0",
            "Supplementary" => "2",
            _ => "1",
        });
    }
    if tag == "Form" && h == "59" {
        let location = text(Some(el), "CommandBarLocation");
        let show_bar = text(Some(el), "ShowCommandBar");
        let v = if show_bar == "false" || location == "None" {
            "0"
        } else if show_bar == "true" || location == "Top" || location == "Bottom" {
            "1"
        } else {
            "2"
        };
        put_cell(out, 53, v);
        let st = text(Some(el), "ShowTitle");
        put_cell(out, 57, if st == "false" { "0" } else if st == "true" { "1" } else { "2" });
        // ChildItemsTitleLocation: the cell after Group, 4th from the end
        let loc = match text(Some(el), "ChildItemsTitleLocation").as_str() {
            "Left" => "1",
            "LeftIfPossible" => "2",
            "Top" => "3",
            _ => "0",
        };
        if let Some(i) = out.list().map_or(0, |l| l.len()).checked_sub(4) {
            put_cell(out, i, loc);
        }
    }
    let unset = t("V85_UNSET");
    let df = t("V85_DEFAULTS").get(tag).cloned().unwrap_or(Value::Null);
    let sp = t("V85_VALUES");
    if let Some(u_map) = unset.as_object() {
        for (key, u) in u_map {
            let Some(dot) = key.find('.') else { continue };
            if &key[..dot] != tag || u.get("value").is_none() {
                continue;
            }
            let name = &key[dot + 1..];
            let pe = el.kid(name);
            let mut code: Option<String> = u.get("value").map(js_str);
            if pe.is_none() && name == "Group" && ctx.source_schema_minor < 20.0 {
                if tag == "UsualGroup" {
                    code = Some("2".into());
                }
                if tag == "Page" {
                    code = Some("0".into());
                }
            }
            if let Some(pe) = pe {
                let r = rules.get(name).cloned().unwrap_or(Value::Null);
                let mut v = text(Some(pe), "");
                if let Some(spn) = sp.get(name).and_then(|x| x.as_object()) {
                    for (k, x) in spn {
                        if x.as_str() == Some(v.as_str()) {
                            v = k.clone();
                        }
                    }
                }
                code = None;
                if name == "Group" && v == "AutoScreenTypeSensitive" {
                    code = Some("5".into());
                }
                if df.get(name).and_then(|x| x.as_str()) == Some(v.as_str()) || r.get("baseXml").and_then(|x| x.as_str()) == Some(v.as_str()) {
                    code = r.get("base").map(js_str);
                }
                if let Some(vals) = r.get("values").and_then(|x| x.as_object()) {
                    for (k, x) in vals {
                        if code.is_none() && x.as_str() == Some(v.as_str()) {
                            code = Some(k.clone());
                        }
                    }
                }
                if code.as_deref().is_none_or(|c| c == "null" || c.contains("never")) {
                    ctx.note(format!("{tag}.{name} {v}: нет кода 8.5"));
                    continue;
                }
            }
            let code = code.unwrap_or_else(|| "undefined".into());
            if let Some(end) = u.get("end").and_then(|x| x.as_u64()).filter(|e| *e > 0) {
                let len = out.list().map_or(0, |l| l.len());
                if let Some(i) = len.checked_sub(end as usize) {
                    put_cell(out, i, &code);
                }
            } else {
                set_at(out, &path_of(&u["path"]), B::from(code.as_str()));
            }
        }
    }
    if tag == "Table" && h == "73" {
        let vis = match text(Some(el), "ShowCommandBar").as_str() {
            "false" => Some("0"),
            "true" => Some("1"),
            "auto" => Some("2"),
            _ => None,
        };
        put_cell(out, 103, if vis.is_none() { "0" } else { "1" });
        put_cell(out, 104, vis.unwrap_or("2"));
    }
    if tag == "Table" {
        for (name, cell_at, unset_old) in [("HorizontalLines", 93, "1"), ("VerticalLines", 94, "0"), ("UseAlternationRowColor", 102, "0")] {
            let bwa = format!("{name}BWA");
            let pe = el.children.iter().rev().find(|p| p.local == name || p.local == bwa);
            let on = pe.map(|p| if text(Some(p), "") == "true" { "1" } else { "0" });
            put_cell(out, cell_at, on.unwrap_or("2"));
            let r = rules_of("Table").get(name);
            let h2 = head(out).to_string();
            let v = t("VERSIONS").get(format!("143c00f7 {h2}"));
            let x = r
                .and_then(|r| r.get("at"))
                .and_then(|a| a.as_array())
                .and_then(|a| a.first())
                .and_then(|a0| v.and_then(|v| v.get("map")).and_then(|m| m.get(a0.as_u64()? as usize)))
                .and_then(|x| x.as_u64());
            if let Some(x) = x {
                put_cell(out, x as usize, on.unwrap_or(unset_old));
            }
        }
    }
}
