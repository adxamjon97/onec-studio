//! The element records of a managed form taken apart (port of v8conv web/v8-form-export.js, MIT:
//! canon, canonForm, upgrade, tagOf, companionTag, the W writer). A record keeps the JS semantics:
//! a missing cell after an upgrade is [`UNDEF`], compared as JS compares `undefined`.
use crate::to_bin::brace::B;
use crate::to_bin::form::data::{cell, t};
use serde_json::Value;

pub const ITEM: &str = "02023637-7868-4a5f-8576-835a76e0c9ba";
pub const NIL: &str = "00000000-0000-0000-0000-000000000000";
pub const TABLE_CLASS: &str = "143c00f7-a42d-4cd7-9189-88e4467dc768";
pub const COMMAND: &str = "409b9a53-7f7e-4178-86c1-33176c7c7a7a";
pub const COLLECTION_ROW_SOURCE: &str = "e67e2953-cebe-4d97-bb93-12b17e6384f8";
/// A cell an older record version lacks (JS `undefined`).
pub const UNDEF: &str = "\u{0}undefined";

pub fn undef() -> B {
    B::T(UNDEF.into())
}

// ---------------------------------------------------------------- JS-like reading of a brace value

/// `x` as JS `String(x)` gives it: a list joins its items with commas, a string is an object.
pub fn js(x: &B) -> String {
    match x {
        B::T(s) if s == UNDEF => "undefined".into(),
        B::T(s) => s.clone(),
        B::S(_) | B::B64(_) => "[object Object]".into(),
        B::L(v) => v.iter().map(js).collect::<Vec<_>>().join(","),
    }
}
pub fn js_opt(x: Option<&B>) -> String {
    x.map_or("undefined".into(), js)
}
/// `+x`: the number JS reads (NaN as None).
pub fn num(x: Option<&B>) -> Option<f64> {
    let s = js_opt(x);
    let s = s.trim();
    if s.is_empty() {
        return Some(0.0);
    }
    s.parse::<f64>().ok()
}
/// `s(y)` of the export: `{a,b}`, a string quoted, a blob `#b64`.
pub fn ser(y: &B) -> String {
    match y {
        B::L(v) => format!("{{{}}}", v.iter().map(ser).collect::<Vec<_>>().join(",")),
        B::S(s) => serde_json::to_string(s).unwrap_or_default(),
        B::B64(_) => "#b64".into(),
        B::T(s) if s == UNDEF => "undefined".into(),
        B::T(s) => s.clone(),
    }
}
pub fn ser_opt(y: Option<&B>) -> String {
    y.map_or("undefined".into(), ser)
}
/// A cell that is there (not past the record, not an upgrade's gap).
pub fn get(c: &[B], i: usize) -> Option<&B> {
    c.get(i).filter(|x| !matches!(x, B::T(s) if s == UNDEF))
}
pub fn at<'a>(c: &'a B, path: &[usize]) -> Option<&'a B> {
    let mut v = c;
    for &i in path {
        v = get(v.list()?, i)?;
    }
    Some(v)
}
pub fn at_c<'a>(c: &'a [B], path: &[usize]) -> Option<&'a B> {
    let (first, rest) = path.split_first()?;
    at(get(c, *first)?, rest)
}
/// Is the cell the token `v`?
pub fn is(x: Option<&B>, v: &str) -> bool {
    matches!(x, Some(B::T(s)) if s == v)
}
pub fn tok(x: Option<&B>) -> &str {
    match x {
        Some(B::T(s)) if s != UNDEF => s,
        _ => "",
    }
}
pub fn is_str(x: Option<&B>) -> bool {
    matches!(x, Some(B::S(_)))
}
pub fn str_of(x: Option<&B>) -> Option<&str> {
    match x {
        Some(B::S(s)) => Some(s),
        _ => None,
    }
}
pub fn list(x: Option<&B>) -> Option<&Vec<B>> {
    x.and_then(|b| b.list())
}
pub fn is_list(x: Option<&B>) -> bool {
    list(x).is_some()
}
pub fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
pub fn is_uuid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, &c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            _ => c.is_ascii_digit() || (b'a'..=b'f').contains(&c),
        })
}
/// Every uuid inside a value, in order (JSON.stringify(x).match(UUID_g)).
pub fn uuids(x: &B, out: &mut Vec<String>) {
    match x {
        B::T(s) if is_uuid(s) => out.push(s.clone()),
        B::S(s) => {
            // a uuid inside a string counts too, as in the JSON text
            let b = s.as_bytes();
            let mut i = 0;
            while i + 36 <= b.len() {
                if s.is_char_boundary(i) && s.is_char_boundary(i + 36) && is_uuid(&s[i..i + 36]) {
                    out.push(s[i..i + 36].to_string());
                    i += 36;
                } else {
                    i += 1;
                }
            }
        }
        B::L(v) => v.iter().for_each(|y| uuids(y, out)),
        _ => {}
    }
}
/// JSON.stringify(x).indexOf(uuid) >= 0 for a slice of a record.
pub fn holds(c: &[B], uuid: &str) -> bool {
    c.iter().any(|x| match x {
        B::T(s) => s == uuid,
        B::S(s) => s.contains(uuid),
        B::L(v) => holds(v, uuid),
        _ => false,
    })
}

/// `{version, {id, 02023637-…}, …}`: an element record.
pub fn is_rec(x: Option<&B>) -> bool {
    list(x).is_some_and(|l| is_rec_list(l))
}
/// [`is_rec`] of the list itself, without wrapping it in a `B::L` (which needs a copy).
pub fn is_rec_list(l: &[B]) -> bool {
    list(l.get(1)).is_some_and(|id| is(id.get(1), ITEM))
}

// ---------------------------------------------------------------- element classes

pub fn class8(x: &str) -> Option<&'static str> {
    if x.len() != 36 {
        return None;
    }
    Some(match &x[..8] {
        "cd5394d0" => "cd5394d0",
        "77ffcc29" => "77ffcc29",
        "3d3cb80c" => "3d3cb80c",
        "a9f3b1ac" => "a9f3b1ac",
        "c5259a1d" => "c5259a1d",
        "143c00f7" => "143c00f7",
        _ => return None,
    })
}
fn class_kind(cls8: &str, kind: &str) -> Option<&'static str> {
    Some(match (cls8, kind) {
        ("cd5394d0", "0") => "CommandBar",
        ("cd5394d0", "1") => "Popup",
        ("cd5394d0", "2") => "ColumnGroup",
        ("cd5394d0", "3") => "Pages",
        ("cd5394d0", "4") => "Page",
        ("cd5394d0", "5") => "UsualGroup",
        ("cd5394d0", "6") => "ButtonGroup",
        ("cd5394d0", "8") => "ContextMenu",
        ("cd5394d0", "9") => "AutoCommandBar",
        ("77ffcc29", k) => match k {
            "1" => "LabelField",
            "2" => "InputField",
            "3" => "CheckBoxField",
            "4" => "PictureField",
            "5" => "RadioButtonField",
            "6" => "SpreadSheetDocumentField",
            "7" => "TextDocumentField",
            "8" => "CalendarField",
            "9" => "ProgressBarField",
            "10" => "TrackBarField",
            "11" => "ChartField",
            "12" => "GanttChartField",
            "13" => "DendrogramField",
            "14" => "GraphicalSchemaField",
            "15" => "HTMLDocumentField",
            "16" => "GeographicalSchemaField",
            "17" => "FormattedDocumentField",
            "18" => "PeriodField",
            "19" => "PlannerField",
            "20" => "PDFDocumentField",
            "21" => "RepresentableDocumentField",
            _ => return None,
        },
        ("3d3cb80c", "0") => "LabelDecoration",
        ("3d3cb80c", "1") => "PictureDecoration",
        ("a9f3b1ac", _) => "Button",
        ("c5259a1d", "0") => "SearchStringAddition",
        ("c5259a1d", "1") => "ViewStatusAddition",
        ("c5259a1d", "2") => "SearchControlAddition",
        ("143c00f7", _) => "Table",
        _ => return None,
    })
}
pub fn addition(kind: &str) -> Option<&'static str> {
    match kind {
        "0" => Some("SearchStringAddition"),
        "1" => Some("ViewStatusAddition"),
        "2" => Some("SearchControlAddition"),
        _ => None,
    }
}
pub fn addition_type(kind: &str) -> Option<&'static str> {
    match kind {
        "0" => Some("SearchStringRepresentation"),
        "1" => Some("ViewStatusRepresentation"),
        "2" => Some("SearchControl"),
        _ => None,
    }
}
/// The element's tag by its class and kind cell.
pub fn tag_of(cls: &str, c: &[B]) -> Option<&'static str> {
    class_kind(class8(cls)?, &js_opt(c.get(5)))
}
pub fn is_class(x: Option<&B>) -> bool {
    matches!(x, Some(B::T(s)) if class8(s).is_some())
}
pub fn name_of(c: &[B]) -> String {
    str_of(c.get(5)).or(str_of(c.get(6))).unwrap_or("").to_string()
}

// ---------------------------------------------------------------- canonical records

#[derive(Clone, Default, Debug)]
pub struct Canon {
    /// the entries with the user-visibility block, the children and inline records taken out
    pub c: Vec<B>,
    /// raw index -> canonical index (-1 removed)
    pub map: Vec<i64>,
    pub user_visible: Option<B>,
    pub children: Vec<(String, B)>,
    /// inline records: (raw index, record)
    pub companions: Vec<(usize, B)>,
    /// extra properties of the kind by code
    pub ext: Vec<(String, B)>,
    /// the form: numbers kept apart, the command bar record
    pub ext_num: Vec<(String, String)>,
    pub auto_command_bar: Option<B>,
}
impl Canon {
    pub fn ext(&self, k: &str) -> Option<&B> {
        self.ext.iter().find(|(x, _)| x == k).map(|(_, v)| v)
    }
    pub fn ext_num(&self, k: &str) -> Option<&str> {
        self.ext_num.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str())
    }
}

fn typed(x: Option<&B>) -> bool {
    list(x).is_some_and(|l| {
        matches!(l.first(), Some(B::S(s)) if matches!(s.as_str(), "U" | "S" | "N" | "B" | "D" | "#"))
    })
}
fn inline(x: Option<&B>) -> bool {
    let Some(l) = list(x) else { return false };
    if !digits(tok(l.first())) {
        return false;
    }
    let Some(id) = list(l.get(1)) else { return false };
    (is(id.get(1), ITEM) && l.len() > 5) || (id.len() == 1 && is(id.first(), "0") && l.len() > 6)
}
fn flag_at(rec: &[B]) -> usize {
    if is(rec.first(), "31") || (is(rec.get(3), "1") && is_list(rec.get(4))) {
        3
    } else {
        4
    }
}
fn counted(x: Option<&B>) -> bool {
    // /^[1-9]\d*$/ on String(x), an array of more than one item never
    if let Some(l) = list(x) {
        if l.len() != 1 {
            return false;
        }
    }
    let s = js_opt(x);
    !s.is_empty() && s.as_bytes()[0] != b'0' && digits(&s)
}

#[derive(Clone, Copy, PartialEq)]
enum Skip {
    No,
    Visible,
    Flag,
    Ext,
    Count,
}

pub fn canon_of(rec: &[B]) -> Canon {
    canon_with(rec, Want::ALL)
}

/// Only the canonical entries ([`Canon::c`]): no copies of the children, inline records and extra
/// properties (whole subtrees of the form, copied again at every level of a walk).
pub fn canon_c(rec: &[B]) -> Vec<B> {
    canon_with(rec, Want { children: false, companions: false, ext: false }).c
}

/// Only the children ([`Canon::children`]).
pub fn canon_children(rec: &[B]) -> Vec<(String, B)> {
    canon_with(rec, Want { children: true, companions: false, ext: false }).children
}

/// Only the inline records ([`Canon::companions`]).
pub fn canon_companions(rec: &[B]) -> Vec<(usize, B)> {
    canon_with(rec, Want { children: false, companions: true, ext: false }).companions
}

/// Which parts of [`Canon`] to fill; the rest stay empty (the indexes and `c` are always the same).
#[derive(Clone, Copy)]
struct Want {
    children: bool,
    companions: bool,
    ext: bool,
}
impl Want {
    const ALL: Want = Want { children: true, companions: true, ext: true };
}

/// Where the parts of a record lie: what [`canon_with`] copies out, as indexes only.
struct Layout {
    fi: usize,
    visible: bool,
    skip: Vec<Skip>,
    first: i64,
    from: i64,
    to: i64,
    /// (count index, number of extra properties) — the pairs follow it
    exts: Vec<(usize, usize)>,
}
impl Layout {
    fn in_children(&self, m: i64) -> bool {
        self.from >= 0 && m > self.from && m <= self.to
    }
}

fn layout(rec: &[B]) -> Layout {
    let fi = flag_at(rec);
    let mut skip = vec![Skip::No; rec.len() + 1];
    let visible = is(rec.get(fi), "1") && is_list(rec.get(fi + 1));
    if visible {
        skip[fi + 1] = Skip::Visible;
    }
    let mut first: i64 = -1;
    let mut i = 2;
    while i + 1 < rec.len() {
        if is_rec(rec.get(i + 1)) && is_class(rec.get(i)) {
            first = i as i64;
            break;
        }
        i += 1;
    }
    let (mut from, mut to): (i64, i64) = (-1, -1);
    if first > 0 {
        from = first - 1;
        match num(rec.get(from as usize)) {
            Some(n) if n >= 0.0 => to = from + 2 * n as i64,
            _ => to = i64::MIN, // NaN: no index lies in it
        }
    }
    let in_children = |m: i64| from >= 0 && m > from && m <= to;
    #[allow(clippy::needless_range_loop)] // `m` is a position in `rec` and in `skip` both
    for m in 3..rec.len() {
        if skip[m] == Skip::No && !in_children(m as i64) && is(rec.get(m - 1), "1") && inline(rec.get(m)) {
            skip[m] = Skip::Flag;
        }
    }
    let mut exts = Vec::new();
    let mut e = 5;
    while e + 2 < rec.len() {
        if skip[e] != Skip::No || (from >= 0 && e as i64 >= from && e as i64 <= to) || !typed(rec.get(e + 2)) {
            e += 1;
            continue;
        }
        if !counted(rec.get(e)) {
            e += 1;
            continue;
        }
        let cnt = num(rec.get(e)).unwrap_or(0.0) as usize;
        let mut ok = e + 2 * cnt < rec.len() && digits(&js_opt(rec.get(e + 1)));
        let mut q = 1;
        while ok && q < cnt {
            ok = digits(&js_opt(rec.get(e + 1 + 2 * q))) && typed(rec.get(e + 2 + 2 * q));
            q += 1;
        }
        if !ok {
            e += 1;
            continue;
        }
        for q in 0..cnt {
            skip[e + 1 + 2 * q] = Skip::Ext;
            skip[e + 2 + 2 * q] = Skip::Ext;
        }
        skip[e] = Skip::Count;
        exts.push((e, cnt));
        e += 2 * cnt + 1;
    }
    Layout { fi, visible, skip, first, from, to, exts }
}

/// One canonical entry ([`Canon::c`]`[idx]`) as text, without copying the record (ST-38c: the walks asked for
/// whole canonical copies of every record just to read one cell).
pub fn canon_text(rec: &[B], idx: usize) -> String {
    let l = layout(rec);
    let mut k = 0usize;
    for (j, x) in rec.iter().enumerate() {
        let v: Option<&B> = if l.skip[j] == Skip::Count {
            None
        } else if l.skip[j] != Skip::No || l.in_children(j as i64) {
            continue;
        } else if j == l.fi && l.visible {
            None
        } else if j as i64 == l.from {
            if k == idx {
                return "ITEMS".into();
            }
            k += 1;
            continue;
        } else if l.skip[j + 1] == Skip::Flag {
            None
        } else {
            Some(x)
        };
        if k == idx {
            return match v {
                Some(b) => js_opt(Some(b)),
                None => "0".into(),
            };
        }
        k += 1;
    }
    js_opt(None)
}

fn canon_with(rec: &[B], want: Want) -> Canon {
    let mut out = Canon::default();
    let Layout { fi, visible, skip, first, from, to, exts } = layout(rec);
    if visible {
        out.user_visible = rec.get(fi + 1).cloned();
    }
    if first > 0 && to >= from && want.children {
        let n = (to - from) / 2;
        for k in 0..n {
            let ci = (first + 2 * k) as usize;
            out.children.push((js_opt(rec.get(ci)), rec.get(ci + 1).cloned().unwrap_or_else(undef)));
        }
    }
    if want.ext {
        for (e, cnt) in exts {
            for q in 0..cnt {
                out.ext.push((js_opt(rec.get(e + 1 + 2 * q)), rec[e + 2 + 2 * q].clone()));
            }
        }
    }
    let in_children = |m: i64| from >= 0 && m > from && m <= to;
    for (j, x) in rec.iter().enumerate() {
        if skip[j] == Skip::Count {
            out.map.push(out.c.len() as i64);
            out.c.push(B::T("0".into()));
            continue;
        }
        if skip[j] != Skip::No {
            out.map.push(-1);
            if want.companions && skip[j] == Skip::Flag && is_rec(Some(x)) {
                out.companions.push((j, x.clone()));
            }
            continue;
        }
        if in_children(j as i64) {
            out.map.push(-1);
            continue;
        }
        out.map.push(out.c.len() as i64);
        if j == fi && out.user_visible.is_some() {
            out.c.push(B::T("0".into()));
        } else if j as i64 == from {
            out.c.push(B::T("ITEMS".into()));
        } else if skip[j + 1] == Skip::Flag {
            out.c.push(B::T("0".into()));
        } else {
            out.c.push(x.clone());
        }
        if want.companions && is_rec(Some(x)) {
            out.companions.push((j, x.clone()));
        }
    }
    out
}

/// The form record: the kind's properties (cell 18) and the command bar (21) taken out too.
pub fn canon_form(rec: &[B]) -> Canon {
    let mut keep = Vec::new();
    let mut r: Vec<B> = Vec::new();
    let mut ext = Vec::new();
    let mut ext_num = Vec::new();
    let n = if digits(&js_opt(rec.get(18))) { num(rec.get(18)).unwrap_or(0.0) as usize } else { 0 };
    for (i, x) in rec.iter().enumerate() {
        if i > 18 && i <= 18 + 2 * n {
            if (i - 18) % 2 == 0 {
                if let Some(l) = x.list() {
                    let key = js(&rec[i - 1]);
                    if matches!(l.first(), Some(B::S(s)) if s == "B") {
                        ext.push((key.clone(), B::L(vec![B::S("\u{0}bool".into()), l.get(1).cloned().unwrap_or_else(undef)])));
                    } else if let Some(v) = l.get(2) {
                        ext.push((key.clone(), v.clone()));
                    }
                    if matches!(l.first(), Some(B::S(s)) if s == "N") {
                        ext_num.push((key, js_opt(l.get(1))));
                    }
                }
            }
            continue;
        }
        keep.push(i);
        r.push(if i == 18 { B::T("0".into()) } else { x.clone() });
    }
    let mut acb = None;
    if is(r.get(21), "1") && is_rec(r.get(22)) {
        acb = Some(r.remove(22));
        r[21] = B::T("0".into());
        keep.remove(22);
    }
    let mut out = canon_of(&r);
    let mut map = vec![-1; rec.len()];
    for (j, raw) in keep.iter().enumerate() {
        map[*raw] = out.map[j];
    }
    out.map = map;
    out.ext = ext;
    out.ext_num = ext_num;
    out.auto_command_bar = acb;
    out
}

/// A property of the form's kind that is a boolean `{"B", v}`: Some(v).
pub fn ext_bool(v: &B) -> Option<&B> {
    match v.list() {
        Some(l) if matches!(l.first(), Some(B::S(s)) if s == "\u{0}bool") => l.get(1),
        _ => None,
    }
}

// ---------------------------------------------------------------- older record versions

fn versions() -> &'static serde_json::Map<String, Value> {
    static EMPTY: std::sync::LazyLock<serde_json::Map<String, Value>> = std::sync::LazyLock::new(Default::default);
    t("VERSIONS").as_object().unwrap_or(&EMPTY)
}
fn remap(old: &[B], m: &[Value]) -> Vec<B> {
    m.iter()
        .map(|x| match x {
            Value::Number(n) if n.as_i64() == Some(-1) => undef(),
            Value::Number(n) => n.as_u64().and_then(|i| old.get(i as usize)).cloned().unwrap_or_else(undef),
            Value::Object(o) => {
                if let Some(a) = o.get("at").and_then(|a| a.as_u64()) {
                    if let Some(v) = get(old, a as usize) {
                        return v.clone();
                    }
                }
                o.get("fill").map(cell).unwrap_or_else(undef)
            }
            Value::Array(a) => {
                let i = a.first().and_then(|v| v.as_u64()).unwrap_or(u64::MAX) as usize;
                match (list(old.get(i)), a.get(1).and_then(|v| v.as_array())) {
                    (Some(inner), Some(m2)) => B::L(remap(inner, m2)),
                    _ => undef(),
                }
            }
            _ => undef(),
        })
        .collect()
}

/// An old record version → the current one by the aligned positions.
pub fn upgrade(key: &str, c: &[B]) -> Vec<B> {
    let vs = versions();
    let c0 = js_opt(c.first());
    let mut v = vs
        .get(&format!("{key} {c0} {}", js_opt(c.get(5))))
        .or_else(|| vs.get(&format!("{key} {c0}")));
    if v.is_none() && key == "Form" && c0 == "27" {
        v = vs.get("Form 28");
    }
    // 8.5 records older than the learned ones: the cells the rules read are the same, the new ones come after
    if v.is_none() {
        let newer = match (key, c0.as_str()) {
            ("Form", "55") => Some("Form 59"),
            ("77ffcc29", "47") => Some("77ffcc29 48"),
            ("143c00f7", "70") => Some("143c00f7 73"),
            _ => None,
        };
        v = newer.and_then(|k| vs.get(k));
    }
    let Some(v) = v else {
        return upgrade_inner(&format!("{key} {c0}"), c);
    };
    let to = v.get("to").and_then(|x| x.as_str()).unwrap_or("");
    let m = v.get("map").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let mut out = remap(c, &m);
    if out.is_empty() {
        out.push(undef());
    }
    out[0] = B::T(to.into());
    let set = |out: &mut Vec<B>, i: usize, x: B| {
        if out.len() <= i {
            out.resize(i + 1, undef());
        }
        out[i] = x;
    };
    if key == "3d3cb80c" && c0 == "10" && c.len() == 32 && to == "12" {
        set(&mut out, 9, c[9].clone());
        set(&mut out, 23, c[23].clone());
        set(&mut out, 33, undef());
        let pic = &c[18];
        if is(c.get(5), "1") {
            if let (Some(p), true) = (pic.list(), is_list(out.get(18))) {
                if is(p.first(), "2") && p.len() == 11 {
                    if let Some(B::L(o)) = out.get_mut(18) {
                        if o.len() > 9 {
                            o[8] = p[8].clone();
                            o[9] = p[9].clone();
                        }
                    }
                }
            }
        }
    }
    if key == "cd5394d0 22.20" && c0 == "28" && (is(c.get(24), "1") || is(c.get(24), "2")) {
        set(&mut out, 28, c[24].clone());
    }
    if key == "143c00f7" && c0 == "54" && to == "55" {
        set(&mut out, 91, c.get(91).cloned().unwrap_or_else(undef));
        set(&mut out, 92, B::T("0".into()));
    }
    upgrade_inner(&format!("{key} {to}"), &out)
}
fn upgrade_inner(prefix: &str, c: &[B]) -> Vec<B> {
    let vs = versions();
    let mut out: Option<Vec<B>> = None;
    for i in 2..c.len() {
        let x = &c[i];
        let Some(l) = x.list() else { continue };
        if is_rec(Some(x)) || !vs.contains_key(&format!("{prefix}.{i} {}", js_opt(l.first()))) {
            continue;
        }
        if l.len() > 1 && l[1..].iter().all(|u| matches!(u, B::T(s) if is_uuid(s))) {
            continue;
        }
        let o = out.get_or_insert_with(|| c.to_vec());
        o[i] = B::L(upgrade(&format!("{prefix}.{i}"), l));
    }
    out.unwrap_or_else(|| c.to_vec())
}

/// The tag of an inline record: a tooltip, a context menu, a command bar or a table addition.
pub fn companion_tag(rec: &[B]) -> Option<&'static str> {
    let v = tok(rec.first());
    let sub = canon_text(rec, 5);
    match v {
        "12" | "11" | "10" | "8" => Some("ExtendedTooltip"),
        "22" | "21" | "19" | "17" => match sub.as_str() {
            "8" => Some("ContextMenu"),
            "9" => Some("AutoCommandBar"),
            _ => None,
        },
        "3" | "4" | "5" | "6" => addition(&sub),
        _ => None,
    }
}

// ---------------------------------------------------------------- the writer

pub fn esc(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
pub fn esc_attr(t: &str) -> String {
    esc(t).replace('"', "&quot;")
}

/// Lines with tab indents; attributes come as written (` name="x"`).
#[derive(Default)]
pub struct W {
    pub lines: Vec<String>,
    pub d: usize,
}
impl W {
    fn tabs(&self) -> String {
        "\t".repeat(self.d)
    }
    pub fn open(&mut self, tag: &str, attrs: &str) {
        self.lines.push(format!("{}<{tag}{attrs}>", self.tabs()));
        self.d += 1;
    }
    pub fn close(&mut self, tag: &str) {
        self.d -= 1;
        self.lines.push(format!("{}</{tag}>", self.tabs()));
    }
    pub fn empty(&mut self, tag: &str, attrs: &str) {
        self.lines.push(format!("{}<{tag}{attrs}/>", self.tabs()));
    }
    /// A line break of a stream string is CRLF: written as LF.
    pub fn leaf(&mut self, tag: &str, text: &str) {
        self.leaf_a(tag, text, "")
    }
    pub fn leaf_a(&mut self, tag: &str, text: &str, attrs: &str) {
        if text.is_empty() {
            return self.empty(tag, attrs);
        }
        self.lines.push(format!("{}<{tag}{attrs}>{}</{tag}>", self.tabs(), esc(text).replace("\r\n", "\n")));
    }
    /// `{n, count, {lang, text}…}` (or `{n, lang, text, …}`) → `<tag><v8:item>…`; false when it holds nothing.
    pub fn local(&mut self, tag: &str, v: Option<&B>, attrs: &str, empty: Option<&str>) -> bool {
        let mut items: Vec<(String, String)> = Vec::new();
        if let Some(l) = list(v) {
            let n = num(l.get(1)).unwrap_or(0.0).max(0.0) as usize;
            for i in 0..n {
                if let Some(p) = list(l.get(2 + i)) {
                    items.push((
                        str_of(p.first()).map(String::from).unwrap_or_else(|| js_opt(p.first())),
                        str_of(p.get(1)).map(String::from).unwrap_or_else(|| js_opt(p.get(1))),
                    ));
                }
            }
            if items.is_empty() {
                let mut k = 1;
                while k + 1 < l.len() {
                    if let (Some(a), Some(b)) = (str_of(l.get(k)), str_of(l.get(k + 1))) {
                        items.push((a.into(), b.into()));
                    }
                    k += 2;
                }
            }
        }
        if empty == Some("omit-items") {
            items.retain(|i| !i.1.is_empty());
        }
        if items.is_empty() || (empty == Some("omit-property") && items.iter().all(|i| i.1.is_empty())) {
            return false;
        }
        self.open(tag, attrs);
        for (lang, text) in items {
            self.open("v8:item", "");
            self.leaf("v8:lang", &lang);
            self.leaf("v8:content", &text);
            self.close("v8:item");
        }
        self.close(tag);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::to_bin::brace::parse;

    /// canon_text reads the cell canon_of would copy out, on every record of a real form (ST-38c)
    #[test]
    fn canon_text_is_canon_of() {
        let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tool-xml/Tool1C/Forms/Форма/Ext/Form.xml")).unwrap();
        let built = crate::to_bin::form::build::build_form(&xml, Default::default());
        let root = built.tree.expect("the form builds");
        let mut stack = vec![&root];
        let mut seen = 0;
        while let Some(b) = stack.pop() {
            if let Some(l) = b.list() {
                let k = canon_of(l);
                for i in 0..k.c.len() + 2 {
                    assert_eq!(canon_text(l, i), js_opt(k.c.get(i)), "cell {i} of {}", js(b).chars().take(80).collect::<String>());
                }
                seen += 1;
                stack.extend(l.iter());
            }
        }
        assert!(seen > 100, "{seen} records");
    }

    #[test]
    fn canon_takes_children_out() {
        let r = parse(r#"{5,{7,02023637-7868-4a5f-8576-835a76e0c9ba},0,0,0,"Имя",1,a9f3b1ac-f51b-431e-b102-55a69acdecad,{31,{8,02023637-7868-4a5f-8576-835a76e0c9ba},0,0,0,0,0},9}"#).unwrap();
        let k = canon_of(r.list().unwrap());
        assert_eq!(k.children.len(), 1);
        assert_eq!(js(&k.c[6]), "ITEMS");
        assert_eq!(k.c.len(), 8);
        assert_eq!(name_of(&k.c), "Имя");
        assert_eq!(js(&B::L(vec![B::T("3".into())])), "3");
    }
}
