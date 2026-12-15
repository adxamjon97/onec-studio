//! A property of a record as its XML line(s): the converters (v8-cf-export.js CONV, valueXml, property).
use super::ctx::Ctx;
use super::rec::{at, belong, is_digits, is_uuid, list, so, st, sv, tok, Rec, NIL};
use crate::to_bin::brace::B;
use crate::to_bin::cf::data::r;
use serde_json::Value;

pub const NL: &str = "\n";
pub const TEXT_LF: char = '\u{1}';
pub const TEXT_CRLF: char = '\u{2}';
pub const MD_REF: &str = "157fa490-4ce9-11d4-9415-008048da11f9";
pub const FIXED_ARRAY: &str = "4500381b-db30-4a10-9db4-990038032acf";
pub const ANY_REF: &str = "280f5f0e-9c8a-49cc-bf6d-4d296cc17a63";
pub const TYPE_DESCRIPTION: &str = "f5c65050-3bbb-11d5-b988-0050bae0a95d";
pub const EXTENDED_TYPE_PROPERTY: &str = "b1053250-abe6-11d4-9434-004095e12fc7";
pub const STYLE_ITEM_TYPE_PROPERTY: &str = "1ab4ba03-e4e6-4bf0-93e9-fcc28cc67567";
pub const COMMAND_PARAMETER_TYPE_PROPERTY: &str = "7d14f63a-87e8-4188-a28b-02da93f6bcbd";
pub const ACCOUNT_TYPE_ID: &str = "872f7198-7083-4e3e-b57e-a2a9802c769e";

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
/// A text's own line breaks kept apart from the file's lines until the file goes out.
pub fn text(s: &str) -> String {
    esc(&s.replace("\r\r\n", "\u{2}").replace("\r\n", "\u{1}"))
}
pub fn text_breaks(d: &str) -> String {
    d.replace('\u{1}', "\n").replace('\u{2}', "\r\n")
}
fn el(tag: &str, inner: &str) -> String {
    format!("<{tag}>{inner}</{tag}>")
}
fn empty(tag: &str) -> String {
    format!("<{tag}/>")
}

pub fn loc(tag: &str, v: Option<&B>) -> Option<String> {
    let l = list(v)?;
    let n: usize = tok(l.first()).filter(|t| is_digits(t))?.parse().ok()?;
    if l.len() != 1 + 2 * n {
        return None;
    }
    if n == 0 {
        return Some(empty(tag));
    }
    let mut out = vec![format!("<{tag}>")];
    for k in (1..l.len()).step_by(2) {
        let (lang, content) = (st(l.get(k))?, st(l.get(k + 1))?);
        out.push("<v8:item>".into());
        out.push(if lang.is_empty() { "<v8:lang/>".into() } else { el("v8:lang", &esc(lang)) });
        out.push(el("v8:content", &text(content)));
        out.push("</v8:item>".into());
    }
    out.push(format!("</{tag}>"));
    Some(out.join(NL))
}

pub(crate) fn ref_owner(t: Option<&String>) -> Option<String> {
    let t = t?;
    let i = t.find("Ref.")?;
    Some(format!("{}.{}", &t[..i], &t[i + 4..]))
}

pub fn value_xml(tag: &str, v: Option<&B>, ctx: &Ctx) -> Option<String> {
    let l = list(v)?;
    let t = st(l.first())?;
    match t {
        "U" => (l.len() == 1).then(|| format!("<{tag} xsi:nil=\"true\"/>")),
        "S" => {
            let s = st(l.get(1))?;
            Some(if s.is_empty() { format!("<{tag} xsi:type=\"xs:string\"/>") } else { format!("<{tag} xsi:type=\"xs:string\">{}</{tag}>", text(s)) })
        }
        "B" => Some(format!("<{tag} xsi:type=\"xs:boolean\">{}</{tag}>", if tok(l.get(1)) == Some("1") { "true" } else { "false" })),
        "N" => Some(format!("<{tag} xsi:type=\"xs:decimal\">{}</{tag}>", so(l.get(1)))),
        "D" => {
            let d = so(l.get(1));
            if d.len() != 14 || !is_digits(&d) {
                return None;
            }
            Some(format!(
                "<{tag} xsi:type=\"xs:dateTime\">{}-{}-{}T{}:{}:{}</{tag}>",
                &d[0..4], &d[4..6], &d[6..8], &d[8..10], &d[10..12], &d[12..14]
            ))
        }
        "#" => {
            let inner = l.get(2);
            let id = tok(l.get(1)).unwrap_or("");
            if id == TYPE_DESCRIPTION && l.len() == 3 {
                let types = conv_type(tag, inner, ctx)?;
                return Some(types.replacen(&format!("<{tag}"), &format!("<{tag} xsi:type=\"v8:TypeDescription\""), 1));
            }
            if id == ACCOUNT_TYPE_ID {
                let a = match tok(inner) {
                    Some("0") => Some("Active"),
                    Some("1") => Some("Passive"),
                    Some("2") => Some("ActivePassive"),
                    _ => None,
                };
                if let Some(a) = a {
                    return Some(format!("<{tag} xsi:type=\"ent:AccountType\">{a}</{tag}>"));
                }
            }
            if id == FIXED_ARRAY {
                if let Some(il) = list(inner).filter(|il| tok(il.first()).is_some_and(is_digits)) {
                    if tok(il.first()) == Some("0") {
                        return Some(format!("<{tag} xsi:type=\"v8:FixedArray\"/>"));
                    }
                    let mut out = vec![format!("<{tag} xsi:type=\"v8:FixedArray\">")];
                    for x in &il[1..] {
                        out.push(value_xml("v8:Value", Some(x), ctx)?);
                    }
                    out.push(format!("</{tag}>"));
                    return Some(out.join(NL));
                }
            }
            if let Some(il) = list(inner) {
                if tok(il.first()) == Some("0") && il.len() == 3 {
                    if let (Some(a), Some(b)) = (tok(il.get(1)), tok(il.get(2))) {
                        if is_uuid(a) && is_uuid(b) {
                            return Some(design_ref(tag, a, b, ctx));
                        }
                    }
                }
            }
            None
        }
        _ => None,
    }
}
fn design_ref(tag: &str, a: &str, b: &str, ctx: &Ctx) -> String {
    let raw = format!("{a}.{b}");
    let shadowed = ctx.shadowed_design_reference_ids.contains(a) || ctx.shadowed_design_reference_ids.contains(b);
    if shadowed {
        return format!("<{tag} xsi:type=\"xr:DesignTimeRef\">{raw}</{tag}>");
    }
    if a == NIL && b == NIL {
        return format!("<{tag} xsi:type=\"xr:DesignTimeRef\"/>");
    }
    let mut o = ctx.names.get(a).cloned().or_else(|| ref_owner(ctx.types.get(a)));
    let mut val = ctx.names.get(b).cloned().or_else(|| ctx.predefined.get(b).cloned());
    if o.is_none() {
        val = None;
    }
    if let (Some(v), Some(ow)) = (&val, &o) {
        if !ctx.names.contains_key(b) && !v.starts_with(&format!("{ow}.")) {
            val = match ctx.predefined_by.get(b) {
                Some(by) => by.get(ow).cloned(),
                None => Some(format!("{ow}.{}", v.rsplit('.').next().unwrap_or(""))),
            };
        }
    }
    if b == NIL {
        if let Some(ow) = &o {
            if let Some(rest) = ow.strip_prefix("BusinessProcessRoutePoint.") {
                o = Some(format!("BusinessProcess.{rest}"));
            }
        }
    }
    let s = if b == NIL { o.map(|o| format!("{o}.EmptyRef")).unwrap_or(raw) } else { val.unwrap_or(raw) };
    format!("<{tag} xsi:type=\"xr:DesignTimeRef\">{s}</{tag}>")
}

pub fn holds_string(ctx: &Ctx, type_xml: &str) -> bool {
    if type_xml.contains("xs:string") {
        return true;
    }
    crate::re!(r"cfg:(DefinedType\.[^<]+)<").captures(type_xml).is_some_and(|m| ctx.string_sets.contains(&m[1]))
}
fn string_fill_is_incompatible(tag: &str, v: Option<&B>, ctx: &Ctx, rec: Option<&Rec>) -> bool {
    let Some(l) = list(v) else { return false };
    if st(l.first()) != Some("S") {
        return false;
    }
    let Some(s) = st(l.get(1)) else { return false };
    let Some(tx) = rec.and_then(|r| r.type_xml.as_deref()) else { return false };
    if holds_string(ctx, tx) {
        return false;
    }
    s.is_empty() || tag == "FillValue" && crate::re!(r"<v8:Type[ >]").is_match(tx) && !crate::re!(r"<v8:Type(?:Id|Set)[ >]").is_match(tx)
}

/// typeEntry: a configuration's own type by its id, `[v8:Type|TypeSet|TypeId, value]`.
pub fn type_entry(ctx: &Ctx, id: &str) -> Option<(String, String)> {
    if ctx.ext && ctx.parent_types.as_ref().is_some_and(|p| p.contains_key(id)) {
        return Some(("v8:TypeId".into(), id.into()));
    }
    if let Some(n) = ctx.types.get(id) {
        let set = n.starts_with("DefinedType.") || n.starts_with("Characteristic.");
        return Some((if set { "v8:TypeSet" } else { "v8:Type" }.into(), format!("cfg:{n}")));
    }
    if id == ANY_REF {
        return Some(("v8:TypeSet".into(), if ctx.any_ib { "cfg:AnyIBRef" } else { "cfg:AnyRef" }.into()));
    }
    let t = r(&["platformTypes", id]).as_array()?;
    Some((t.first()?.as_str()?.into(), t.get(1)?.as_str()?.into()))
}

const SOURCE_SETS: &[&str] = &[
    "BusinessProcessObject", "InformationRegisterRecordSet", "AccountingRegisterRecordSet", "AccumulationRegisterRecordSet",
    "CalculationRegisterRecordSet", "ChartOfCalculationTypesObject", "ChartOfAccountsObject", "ChartOfCharacteristicTypesObject",
    "ExchangePlanObject", "SequenceRecordSet", "RecalculationRecordSet", "ConstantValueManager", "CatalogObject", "TaskObject", "DocumentObject",
];

pub fn conv_type(tag: &str, v: Option<&B>, ctx: &Ctx) -> Option<String> {
    let l = list(v)?;
    if st(l.first()) != Some("Pattern") {
        return None;
    }
    let mut lines = crate::from_bin::types::type_lines_with(v, &|_| None, &|id| type_entry(ctx, id), 0, tag, None)?;
    if tag == "Source" && lines.len() >= 2 {
        let rank = |x: &str| -> usize {
            if x.contains("<v8:Type>") {
                return 0;
            }
            let m = crate::re!(r"<v8:TypeSet>cfg:([A-Z][A-Za-z]+)<").captures(x);
            1 + m.and_then(|m| SOURCE_SETS.iter().position(|s| *s == &m[1])).unwrap_or(SOURCE_SETS.len())
        };
        let n = lines.len();
        let mut inner: Vec<(usize, String)> = lines[1..n - 1].iter().cloned().enumerate().collect();
        inner.sort_by(|a, b| rank(&a.1).cmp(&rank(&b.1)).then(a.0.cmp(&b.0)));
        let mut out = vec![lines[0].clone()];
        out.extend(inner.into_iter().map(|e| e.1));
        out.push(lines[n - 1].clone());
        lines = out;
    }
    Some(
        lines
            .iter()
            .map(|x| {
                x.trim_start_matches('\t').replacen(
                    "<v8:Type>dcsset:",
                    "<v8:Type xmlns:dcsset=\"http://v8.1c.ru/8.1/data-composition-system/settings\">dcsset:",
                    1,
                )
            })
            .collect::<Vec<_>>()
            .join(NL),
    )
}

pub fn mdref_ids(v: Option<&B>) -> Option<Vec<String>> {
    let l = list(v)?;
    if tok(l.first()) != Some("0") {
        return None;
    }
    let n: usize = tok(l.get(1)).filter(|t| is_digits(t))?.parse().ok()?;
    if l.len() != 2 + n {
        return None;
    }
    let mut ids = Vec::new();
    for it in &l[2..] {
        let il = it.list()?;
        if tok(il.get(1)) != Some(MD_REF) {
            return None;
        }
        let r = list(il.get(2))?;
        ids.push(r.get(1).map(super::rec::js_str).unwrap_or_else(|| "undefined".into()));
    }
    Some(ids)
}
pub fn mdrefs(tag: &str, v: Option<&B>, ctx: &Ctx, sorted: bool) -> Option<String> {
    let ids = mdref_ids(v)?;
    let mut items: Vec<(String, String)> = Vec::new();
    for id in ids {
        if let Some(n) = ctx.names.get(&id) {
            items.push((id.clone(), n.clone()));
        } else if !ctx.has(&id) {
            items.push((id.clone(), id));
        }
    }
    if items.is_empty() {
        return Some(empty(tag));
    }
    if sorted {
        items.sort_by(|a, b| a.0.cmp(&b.0));
    }
    let mut out = vec![format!("<{tag}>")];
    out.extend(items.into_iter().map(|x| format!("<xr:Item xsi:type=\"xr:MDObjectRef\">{}</xr:Item>", x.1)));
    out.push(format!("</{tag}>"));
    Some(out.join(NL))
}

fn shortcut_key(k: u32) -> Option<String> {
    if (65..=90).contains(&k) || (48..=57).contains(&k) {
        return Some(char::from_u32(k)?.to_string());
    }
    if (112..=123).contains(&k) {
        return Some(format!("F{}", k - 111));
    }
    Some(
        match k {
            3 => "Break",
            8 => "BackSpace",
            9 => "Tab",
            13 => "Enter",
            19 => "Pause",
            27 => "Esc",
            32 => "Space",
            35 => "End",
            36 => "Home",
            37 => "Left",
            38 => "Up",
            39 => "Right",
            40 => "Down",
            45 => "Ins",
            46 => "Del",
            188 => ",",
            189 => "-",
            190 => ".",
            192 => "`",
            _ => return None,
        }
        .into(),
    )
}

/// A standard attribute of the object being written, by its code {-k}.
pub fn standard_path(ctx: &Ctx, code: &B) -> Option<String> {
    let cur = ctx.cur.as_ref()?;
    let n = bag_code(&cur.kind, &sv(code))?;
    Some(format!("{}.StandardAttribute.{n}", cur.full))
}
/// rules().bag.codes[kind][code], with the standard tabular sections' own attributes.
pub fn bag_code(kind: &str, code: &str) -> Option<String> {
    if let Some(owner) = kind.strip_suffix("/StandardTabularSection") {
        let n = match (owner, code) {
            ("ChartOfAccounts", "{-15}") => "TurnoversOnly",
            ("ChartOfAccounts", "{-14}") => "Predefined",
            ("ChartOfAccounts", "{-13}") => "ExtDimensionType",
            ("ChartOfAccounts", "{-12}") => "LineNumber",
            ("ChartOfCalculationTypes", "{-102}") => "Predefined",
            ("ChartOfCalculationTypes", "{-101}") => "CalculationType",
            ("ChartOfCalculationTypes", "{-100}") => "LineNumber",
            _ => return None,
        };
        return Some(n.into());
    }
    r(&["bag", "codes", kind, code]).as_str().map(str::to_string)
}
pub fn bag_codes(kind: &str) -> Vec<(String, String)> {
    r(&["bag", "codes", kind]).as_object().map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default()
}

/// ownPath: members of another object go by their cells.
fn own_path(ctx: &Ctx, path: String, ids: &[B]) -> String {
    let Some(me) = &ctx.me else { return path };
    if path.starts_with(&format!("{me}.")) || path.starts_with('-') {
        return path;
    }
    if ids.len() == 1 && list(ids.first()).and_then(|l| tok(l.first())) == Some("0") && crate::re!(r"^Constant\.[^.]+$").is_match(&path) {
        return path;
    }
    if ids.iter().all(|x| x.list().is_some_and(|l| l.len() == 2)) {
        ids.iter().map(|x| format!("{}:{}", super::rec::js_str(&x.items()[0]), super::rec::js_str(&x.items()[1]))).collect::<Vec<_>>().join("/")
    } else {
        path
    }
}
use super::super::Val;

fn links(tag: &str, v: Option<&B>, ctx: &Ctx) -> Option<String> {
    let l = list(v)?;
    let n: usize = tok(l.get(1)).filter(|t| is_digits(t))?.parse().ok()?;
    if !tok(l.first()).is_some_and(|t| t.len() == 4 && t.starts_with("50") && is_digits(t)) {
        return None;
    }
    let mut out = vec![format!("<{tag}>")];
    let mut i = 2;
    for _ in 0..n {
        let name = st(l.get(i))?;
        let k: usize = tok(l.get(i + 1)).and_then(|t| t.parse().ok()).unwrap_or(0);
        let ids: Vec<B> = l.get(i + 2..(i + 2 + k).min(l.len())).map(|s| s.to_vec()).unwrap_or_default();
        let ch = l.get(i + 2 + k);
        i += 3 + k;
        if k == 0 {
            continue;
        }
        let last = ids.last()?;
        let ll = last.list()?;
        let path = if ids.iter().all(|id| id.list().is_some_and(|x| x.len() == 1 && tok(x.first()) == Some("0"))) {
            vec!["0"; ids.len()].join("/")
        } else if ll.len() == 1 && tok(ll.first()).is_some_and(|t| crate::re!(r"^-\d+$").is_match(t)) {
            standard_path(ctx, last).unwrap_or_else(|| so(ll.first()))
        } else {
            let id = ll.get(1).map(super::rec::js_str).unwrap_or_else(|| "undefined".into());
            ctx.names.get(&id).cloned().unwrap_or(id)
        };
        let path = own_path(ctx, path, &ids);
        let change = match tok(ch) {
            Some("0") => "Clear".to_string(),
            Some("1") => "DontChange".into(),
            _ => format!("?{}", so(ch)),
        };
        out.push("<xr:Link>".into());
        out.push(el("xr:Name", &esc(name)));
        out.push(format!("<xr:DataPath xsi:type=\"xs:string\">{path}</xr:DataPath>"));
        out.push(el("xr:ValueChange", &change));
        out.push("</xr:Link>".into());
    }
    if out.len() == 1 {
        return Some(empty(tag));
    }
    out.push(format!("</{tag}>"));
    Some(out.join(NL))
}

fn link_type(tag: &str, v: Option<&B>, ctx: &Ctx) -> Option<String> {
    let l = list(v)?;
    if tok(l.first()) != Some("3") {
        return None;
    }
    let k: usize = tok(l.get(1)).filter(|t| is_digits(t))?.parse().ok()?;
    if k == 0 {
        return Some(empty(tag));
    }
    let last = list(l.get(1 + k))?;
    let path = if k == 1 && last.len() == 1 && tok(last.first()) == Some("0") {
        "0".to_string()
    } else if last.len() == 1 && tok(last.first()).is_some_and(|t| crate::re!(r"^-\d+$").is_match(t)) {
        standard_path(ctx, l.get(1 + k)?)?
    } else {
        let id = last.get(1).map(super::rec::js_str).unwrap_or_else(|| "undefined".into());
        ctx.names.get(&id).cloned().unwrap_or(id)
    };
    let ids: Vec<B> = l.get(2..2 + k).map(|s| s.to_vec()).unwrap_or_default();
    let path = own_path(ctx, path, &ids);
    Some([format!("<{tag}>"), el("xr:DataPath", &path), el("xr:LinkItem", &so(l.get(2 + k))), format!("</{tag}>")].join(NL))
}

fn params(tag: &str, v: Option<&B>, ctx: &Ctx) -> Option<String> {
    let l = list(v)?;
    if tok(l.first()) != Some("0") {
        return None;
    }
    let n: usize = tok(l.get(1)).filter(|t| is_digits(t))?.parse().ok()?;
    if l.len() != 2 + 2 * n {
        return None;
    }
    if n == 0 {
        return Some(empty(tag));
    }
    let mut out = vec![format!("<{tag}>")];
    for i in (2..l.len()).step_by(2) {
        let name = st(l.get(i))?;
        let x = value_xml("app:value", l.get(i + 1), ctx)?;
        out.push(format!("<app:item name=\"{}\">", esc(name).replace('"', "&quot;")));
        out.push(x);
        out.push("</app:item>".into());
    }
    out.push(format!("</{tag}>"));
    Some(out.join(NL))
}

fn picture(tag: &str, v: Option<&B>, ctx: &Ctx) -> Option<String> {
    if let Some(id) = tok(v).filter(|t| is_uuid(t)) {
        if id == NIL {
            return Some(empty(tag));
        }
        let n = ctx.names.get(id).filter(|n| n.starts_with("CommonPicture."))?;
        return Some([format!("<{tag}>"), el("xr:Ref", n), "<xr:LoadTransparent>false</xr:LoadTransparent>".into(), format!("</{tag}>")].join(NL));
    }
    let mut owned;
    let mut v = v?;
    if let Some(l) = v.list() {
        if tok(l.first()) == Some("3") && l.len() == 8 {
            let mut n = vec![B::T("4".into())];
            n.extend(l[1..].iter().cloned());
            n.push(B::S(String::new()));
            owned = B::L(n);
            v = &owned;
        }
    }
    if !crate::from_bin::form::element::is_picture(v) {
        return None;
    }
    let l = v.items();
    if tok(l.get(1)) == Some("0") {
        return Some(empty(tag));
    }
    let pv = if tok(l.get(1)) == Some("1") && list(l.get(2)).is_some_and(|r| r.len() == 1 && tok(r.first()) == Some("0")) {
        let pixel = (tok(l.get(4)).is_some_and(is_digits) && tok(l.get(5)).is_some_and(is_digits)).then(|| (so(l.get(4)), so(l.get(5))));
        crate::from_bin::form::element::Pic { r#ref: Some("0".into()), file: None, transparent: tok(l.get(6)) == Some("1"), pixel }
    } else {
        crate::from_bin::form::element::picture_value(Some(v), tag, false)?
    };
    let rf = pv.r#ref?;
    let rf = match rf.strip_prefix("0:") {
        Some(id) if id.len() == 36 => match ctx.names.get(id).filter(|n| n.starts_with("CommonPicture.")) {
            Some(n) => n.clone(),
            None => rf.clone(),
        },
        _ => rf,
    };
    if rf.starts_with("0:") {
        return None;
    }
    owned = B::T(String::new());
    let _ = &owned;
    let mut out = vec![format!("<{tag}>"), el("xr:Ref", &rf), el("xr:LoadTransparent", if pv.transparent { "true" } else { "false" })];
    if let Some((x, y)) = pv.pixel {
        out.push(format!("<xr:TransparentPixel x=\"{x}\" y=\"{y}\"/>"));
    }
    out.push(format!("</{tag}>"));
    Some(out.join(NL))
}

fn shortcut(tag: &str, v: Option<&B>) -> Option<String> {
    let l = list(v)?;
    if l.len() != 3 || tok(l.first()) != Some("0") {
        return None;
    }
    let k: u32 = tok(l.get(1)).filter(|t| is_digits(t))?.parse().ok()?;
    let m: u32 = tok(l.get(2)).filter(|t| is_digits(t))?.parse().ok()?;
    if k == 0 {
        return (m == 0).then(|| empty(tag));
    }
    if m & !28 != 0 {
        return None;
    }
    let name = shortcut_key(k)?;
    Some(el(
        tag,
        &format!(
            "{}{}{}{}",
            if m & 8 != 0 { "Ctrl+" } else { "" },
            if m & 16 != 0 { "Alt+" } else { "" },
            if m & 4 != 0 { "Shift+" } else { "" },
            esc(&name)
        ),
    ))
}

fn handler(tag: &str, v: Option<&B>, ctx: &Ctx) -> Option<String> {
    let l = list(v)?;
    for i in 0..l.len().saturating_sub(1) {
        let n = tok(l.get(i)).filter(|t| is_uuid(t)).and_then(|t| ctx.names.get(t));
        if let Some(n) = n.filter(|n| n.starts_with("CommonModule.")) {
            if let Some(m) = st(l.get(i + 1)).filter(|m| !m.is_empty()) {
                return Some(el(tag, &esc(&format!("{n}.{m}"))));
            }
        }
    }
    None
}

pub fn compat(tag: &str, v: Option<&B>) -> Option<String> {
    let v = tok(v)?;
    if v == "0" && tag == "CompatibilityMode" {
        return Some(el(tag, "Version8_2_16"));
    }
    if !crate::re!(r"^80[1-9]\d\d$").is_match(v) {
        return None;
    }
    let d: u32 = v.parse().ok()?;
    Some(el(tag, &format!("Version{}_{}_{}", d / 10000, (d / 100) % 100, d % 100)))
}

pub(crate) const MOBILE_PERMISSIONS: &[(&str, &str)] = &[
    ("Biometrics", "29"), ("Location", "1"), ("BackgroundLocation", "10"), ("BluetoothPrinters", "30"), ("Contacts", "2"), ("Calendars", "3"),
    ("Camera", "22"), ("Microphone", "23"), ("MusicLibrary", "24"), ("PictureAndVideoLibraries", "25"), ("AudioPlaybackAndVibration", "26"),
    ("PermissionGroupPhone", "13"), ("PermissionGroupCallLog", "14"), ("PermissionGroupSMS", "15"), ("PostNotifications", "35"),
];
pub(crate) const MESSAGE_PERMISSION_CODES: &[(&str, &str)] = &[
    ("Biometrics", "0"), ("Location", "1"), ("Contacts", "4"), ("Camera", "12"), ("Microphone", "13"), ("MusicLibrary", "14"),
    ("PictureAndVideoLibraries", "15"), ("AudioPlaybackAndVibration", "16"), ("PostNotifications", "20"),
];
pub(crate) const MOBILE_FUNCTIONS: &[(&str, &str)] = &[
    ("Biometrics", "0"), ("Location", "1"), ("BackgroundLocation", "2"), ("BluetoothPrinters", "3"), ("WiFiPrinters", "4"), ("Contacts", "5"),
    ("Calendars", "6"), ("PushNotifications", "7"), ("LocalNotifications", "8"), ("InAppPurchases", "9"), ("PersonalComputerFileExchange", "10"),
    ("Ads", "11"), ("NumberDialing", "12"), ("CallProcessing", "13"), ("CallLog", "14"), ("AutoSendSMS", "15"), ("ReceiveSMS", "16"),
    ("SMSLog", "17"), ("Camera", "18"), ("Microphone", "19"), ("MusicLibrary", "20"), ("PictureAndVideoLibraries", "21"),
    ("AudioPlaybackAndVibration", "22"), ("BackgroundAudioPlaybackAndVibration", "23"), ("InstallPackages", "24"), ("OSBackup", "25"),
    ("ApplicationUsageStatistics", "26"), ("BarcodeScanning", "27"), ("BackgroundAudioRecording", "32"), ("AllFilesAccess", "33"),
    ("Videoconferences", "34"), ("NFC", "35"), ("DocumentScanning", "36"), ("SpeechToText", "37"), ("Geofences", "38"),
    ("IncomingShareRequests", "39"), ("AllIncomingShareRequestsTypesProcessing", "40"), ("TextToSpeech", "41"),
];

fn functionalities(tag: &str, v: Option<&B>, rec: Option<&Rec>) -> Option<String> {
    use std::collections::HashMap;
    let mut uses: HashMap<String, bool> = HashMap::new();
    let vl = list(v);
    match (v, vl) {
        (None, _) => {
            for f in MOBILE_FUNCTIONS {
                if f.0 == "Biometrics" || f.0 == "OSBackup" {
                    uses.insert(f.1.into(), true);
                }
            }
        }
        (Some(_), Some(l)) if tok(l.get(1)).is_some_and(is_digits) => {
            let n: usize = tok(l.get(1))?.parse().ok()?;
            for i in 0..n {
                let c = list(l.get(2 + i))?;
                uses.insert(so(c.first()), tok(c.get(1)) == Some("1"));
            }
        }
        _ => return None,
    }
    let mut out = vec![format!("<{tag}>")];
    for f in MOBILE_FUNCTIONS {
        out.push("<app:functionality>".into());
        out.push(el("app:functionality", f.0));
        out.push(el("app:use", if uses.get(f.1).copied().unwrap_or(false) { "true" } else { "false" }));
        out.push("</app:functionality>".into());
    }
    let mut said: HashMap<String, B> = HashMap::new();
    let mn = vl.and_then(|l| {
        let n: usize = tok(l.get(1))?.parse().ok()?;
        l.get(2 + n)
    });
    let mn_s = mn.map(super::rec::js_str).unwrap_or_default();
    if crate::re!(r"^[1-9]\d*$").is_match(&mn_s) {
        let l = vl?;
        let n: usize = tok(l.get(1))?.parse().ok()?;
        let m: usize = mn_s.parse().ok()?;
        for mi in 0..m {
            let me = list(l.get(3 + n + mi))?;
            let pn = MESSAGE_PERMISSION_CODES.iter().find(|x| Some(x.1) == tok(me.first()))?.0;
            let code = MOBILE_PERMISSIONS.iter().find(|x| x.0 == pn).map(|x| x.1).unwrap_or("undefined");
            said.insert(code.into(), me.get(1).cloned().unwrap_or(B::T("undefined".into())));
        }
    } else if let Some(pm) = rec.and_then(|r| list(at(r, ".3.1.1.51"))) {
        for e in pm.iter().skip(2) {
            if let Some(e) = e.list() {
                if tok(e.get(2)) == Some("1") {
                    said.insert(so(e.first()), e.get(3).cloned().unwrap_or(B::T("undefined".into())));
                }
            }
        }
    }
    for f in MOBILE_PERMISSIONS {
        if let Some(x) = said.get(f.1) {
            out.push("<app:permissionMessage>".into());
            out.push(el("app:permission", f.0));
            out.push(loc("app:description", Some(x)).unwrap_or_else(|| "null".into()));
            out.push("</app:permissionMessage>".into());
        }
    }
    out.push(format!("</{tag}>"));
    Some(out.join(NL))
}

fn purposes(tag: &str, v: Option<&B>) -> Option<String> {
    let l = list(v)?;
    let n: usize = tok(l.first()).filter(|t| is_digits(t))?.parse().ok()?;
    if l.len() != 1 + n {
        return None;
    }
    if n == 0 {
        return Some(empty(tag));
    }
    let mut out = vec![format!("<{tag}>")];
    for x in &l[1..] {
        let x = x.list()?;
        let k = st(x.first())?;
        if x.len() == 1 && k == "U" || k == "#" && tok(x.get(1)) == Some("1708fdaa-cbce-4289-b373-07a5a74bee92") {
            out.push("<v8:Value xsi:nil=\"true\"/>".into());
            continue;
        }
        if k != "#" || tok(x.get(1)) != Some("1708fdaa-cbce-4289-b373-07a5a74bee91") {
            return None;
        }
        out.push(match tok(x.get(2)) {
            Some("1") => "<v8:Value xsi:type=\"app:ApplicationUsePurpose\">PlatformApplication</v8:Value>".into(),
            Some("2") => "<v8:Value xsi:type=\"app:ApplicationUsePurpose\">MobilePlatformApplication</v8:Value>".into(),
            _ => "<v8:Value xsi:nil=\"true\"/>".to_string(),
        });
    }
    out.push(format!("</{tag}>"));
    Some(out.join(NL))
}

fn share_types(tag: &str, v: Option<&B>) -> Option<String> {
    if !tag.ends_with("AllowedIncomingShareRequestTypes") {
        return None;
    }
    let l = list(v)?;
    let n: usize = tok(l.first()).filter(|t| is_digits(t))?.parse().ok()?;
    if l.len() != 1 + n {
        return None;
    }
    if n == 0 {
        return Some(empty(tag));
    }
    let mut out = vec![format!("<{tag}>")];
    let e = |t: &str, x: &str| if x.is_empty() { format!("<app:{t}/>") } else { format!("<app:{t}>{}</app:{t}>", esc(x)) };
    for x in &l[1..] {
        let x = x.list()?;
        let d = list(x.get(2))?;
        if st(x.first()) != Some("#") || tok(x.get(1)) != Some("f251d17e-94e0-4f9b-974e-d642cf9cb6e4") || d.len() < 6 {
            return None;
        }
        let (a, b, c) = (st(d.get(1))?, st(d.get(2))?, st(d.get(3))?);
        let pv = tok(d.get(4)).filter(|t| crate::re!(r"^-?\d+$").is_match(t))?;
        let custom = tok(d.get(5)).filter(|t| *t == "0" || *t == "1")?;
        out.push("<v8:Value xsi:type=\"app:AllowedIncomingShareRequestType\">".into());
        out.push(e("mime", a));
        out.push(e("uti", b));
        out.push(e("ext", c));
        out.push(format!("<app:processingVariant xsi:type=\"xs:decimal\">{pv}</app:processingVariant>"));
        out.push(el("app:isCustom", if custom == "1" { "true" } else { "false" }));
        out.push("</v8:Value>".into());
    }
    out.push(format!("</{tag}>"));
    Some(out.join(NL))
}

fn web_socket_headers(tag: &str, v: Option<&B>) -> Option<String> {
    let l = list(v)?;
    let n: usize = tok(l.first()).filter(|t| is_digits(t))?.parse().ok()?;
    if l.len() != 1 + 2 * n || !l[1..].iter().all(|x| x.is_s()) {
        return None;
    }
    let start = format!("<{tag} xsi:type=\"xr:ValueList\"");
    if n == 0 {
        return Some(start + "/>");
    }
    let mut lines = vec![start + ">"];
    for i in (1..l.len()).step_by(2) {
        lines.extend([
            "<xr:Item>".to_string(),
            "<xr:Presentation/>".into(),
            "<xr:CheckState>0</xr:CheckState>".into(),
            "<xr:Value xsi:type=\"v8:KeyAndValue\">".into(),
            format!("<v8:Key xsi:type=\"xs:string\">{}</v8:Key>", text(l[i].s())),
            format!("<v8:Value xsi:type=\"xs:string\">{}</v8:Value>", text(l[i + 1].s())),
            "</xr:Value>".into(),
            "</xr:Item>".into(),
        ]);
    }
    lines.push(format!("</{tag}>"));
    Some(lines.join(NL))
}

fn reference(tag: &str, v: Option<&B>, ctx: &Ctx) -> Option<String> {
    let v = tok(v).filter(|t| is_uuid(t))?;
    let parent_only = tag == "ExtendedConfigurationObject" && ctx.parent_names.as_ref().is_some_and(|p| p.contains_key(v));
    if tag == "ExtendedConfigurationObject" && (parent_only || v == NIL) {
        return Some(el(tag, v));
    }
    Some(if v == NIL { empty(tag) } else { el(tag, ctx.name_or(v)) })
}

fn color(tag: &str, v: Option<&B>, ctx: &Ctx) -> Option<String> {
    let names = |id: &str| ctx.names.get(id).cloned();
    let mut value = crate::from_bin::form::style::color_text(v, &names);
    if value.is_none() && v.map(sv).as_deref() == Some("{4,4,{0},4}") {
        value = Some("auto".into());
    }
    value.map(|x| el(tag, &esc(&x)))
}

const EXTENSION_OBJECT_ACTIONS: &[&str] = &["AdoptedObject", "NotifiedObject", "CheckedObject", "ExtendedObject"];
const EXTENSION_ACTIONS: &[&str] = &["Error", "Warning", "Ignore", "Auto"];
const EXTENSION_ACTION_TYPE: &str = "6a4b6382-60b7-4dee-8a24-9c72c8bf7b98";

fn extension_missing_actions(tag: &str, v: Option<&B>) -> Option<String> {
    let l = list(v)?;
    if tok(l.first()) != Some(&(l.len() - 1).to_string()) {
        return None;
    }
    let mut actions: Vec<(&str, &str)> = Vec::new();
    for row in &l[1..] {
        let row = row.list();
        let key = row.and_then(|r| list(r.first()));
        let action = row.and_then(|r| list(r.get(1)));
        let name = key.filter(|k| st(k.first()) == Some("N")).and_then(|k| {
            let n: i64 = tok(k.get(1))?.parse().ok()?;
            EXTENSION_OBJECT_ACTIONS.get(usize::try_from(n - 100).ok()?).copied()
        });
        let code = action.filter(|a| st(a.first()) == Some("#") && tok(a.get(1)) == Some(EXTENSION_ACTION_TYPE)).and_then(|a| {
            let i = list(a.get(2))?;
            if tok(i.first()) != Some(EXTENSION_ACTION_TYPE) {
                return None;
            }
            EXTENSION_ACTIONS.get(tok(i.get(1))?.parse::<usize>().ok()?).copied()
        });
        let (Some(name), Some(code)) = (name, code) else { return None };
        if actions.iter().any(|a| a.0 == name) {
            return None;
        }
        actions.push((name, code));
    }
    if tok(l.first()) == Some("0") {
        return Some(empty(tag));
    }
    let mut out = vec![format!("<{tag}>")];
    out.extend(actions.iter().rev().map(|(n, c)| format!("<xr:{n}>{c}</xr:{n}>")));
    out.push(format!("</{tag}>"));
    Some(out.join(NL))
}

fn fields(tag: &str, v: Option<&B>, ctx: &Ctx) -> Option<String> {
    let l = list(v)?;
    if tok(l.first()) != Some("0") {
        return None;
    }
    let n: usize = tok(l.get(1)).filter(|t| is_digits(t))?.parse().ok()?;
    if l.len() != 2 + n {
        return None;
    }
    if n == 0 {
        return Some(empty(tag));
    }
    let mut out = vec![format!("<{tag}>")];
    for it in &l[2..] {
        let it = it.list()?;
        if st(it.first()) != Some("#") {
            return None;
        }
        let r = list(it.get(2))?;
        let p = if r.len() == 1 && tok(r.first()).is_some_and(|t| crate::re!(r"^-\d+$").is_match(t)) {
            standard_path(ctx, it.get(2)?)
        } else {
            r.last().and_then(|x| tok(Some(x))).and_then(|id| ctx.names.get(id).cloned())
        }?;
        out.push(el("xr:Field", &p));
    }
    out.push(format!("</{tag}>"));
    Some(out.join(NL))
}

fn std_value(tag: &str, v: &B, ctx: &Ctx) -> Option<String> {
    let l = v.list()?;
    let k = st(l.first())?;
    if k == "S" {
        if let Some(s) = st(l.get(1)) {
            return Some(if s.is_empty() { empty(tag) } else { el(tag, &esc(s)) });
        }
    }
    if k == "#" && tag == "xr:LinkByType" {
        return link_type(tag, l.get(2), ctx);
    }
    if k == "#" && tag == "xr:ChoiceForm" {
        if let Some(x) = list(l.get(2)).filter(|x| x.len() == 2 && tok(x.first()) == Some("1")) {
            if let Some(n) = tok(x.get(1)).and_then(|id| ctx.names.get(id)) {
                return Some(el(tag, &esc(n)));
            }
        }
    }
    None
}

/// The default line of a property of a standard attribute (an older XML may leave it out).
pub fn stdattr_default_line(tag: &str) -> Option<&'static str> {
    STDATTR_DEFAULT_LINES.iter().find(|l| l.starts_with(&format!("<{tag}>")) || l.starts_with(&format!("<{tag}/")) || l.starts_with(&format!("<{tag} "))).copied()
}

const STDATTR_DEFAULT_LINES: &[&str] = &[
    "<xr:LinkByType/>", "<xr:FillChecking>DontCheck</xr:FillChecking>", "<xr:MultiLine>false</xr:MultiLine>",
    "<xr:FillFromFillingValue>false</xr:FillFromFillingValue>", "<xr:CreateOnInput>Auto</xr:CreateOnInput>",
    "<xr:TypeReductionMode>TransformValues</xr:TypeReductionMode>", "<xr:MaxValue xsi:nil=\"true\"/>", "<xr:ToolTip/>",
    "<xr:ExtendedEdit>false</xr:ExtendedEdit>", "<xr:Format/>", "<xr:ChoiceForm/>", "<xr:QuickChoice>Auto</xr:QuickChoice>",
    "<xr:ChoiceHistoryOnInput>Auto</xr:ChoiceHistoryOnInput>", "<xr:EditFormat/>", "<xr:PasswordMode>false</xr:PasswordMode>",
    "<xr:DataHistory>Use</xr:DataHistory>", "<xr:MarkNegatives>false</xr:MarkNegatives>", "<xr:MinValue xsi:nil=\"true\"/>", "<xr:Synonym/>",
    "<xr:Comment/>", "<xr:FullTextSearch>Use</xr:FullTextSearch>", "<xr:ChoiceParameterLinks/>", "<xr:FillValue xsi:nil=\"true\"/>",
    "<xr:Mask/>", "<xr:ChoiceParameters/>",
];
fn stdattr_old_default(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "xr:TypeReductionMode" => "TransformValues",
        "xr:CreateOnInput" => "Auto",
        "xr:ChoiceHistoryOnInput" => "Auto",
        "xr:DataHistory" => "Use",
        _ => return None,
    })
}
fn stdattr_fallback(key: &str) -> Option<&'static str> {
    Some(match key {
        "xr:TypeReductionMode {\"U\"}" => "<xr:TypeReductionMode>TransformValues</xr:TypeReductionMode>",
        "xr:ChoiceHistoryOnInput {\"U\"}" => "<xr:ChoiceHistoryOnInput>Auto</xr:ChoiceHistoryOnInput>",
        "xr:CreateOnInput {\"U\"}" => "<xr:CreateOnInput>Auto</xr:CreateOnInput>",
        "xr:DataHistory {\"U\"}" => "<xr:DataHistory>Use</xr:DataHistory>",
        "xr:DataHistory {\"#\",d46ea122-3201-4e5e-bed4-e669c6e463c8,{d46ea122-3201-4e5e-bed4-e669c6e463c8,0}}" => "<xr:DataHistory>DontUse</xr:DataHistory>",
        _ => return None,
    })
}
const JOURNAL_STANDARD_ATTRIBUTES: &[&str] = &["Type", "Ref", "Date", "Posted", "DeletionMark", "Number"];

/// The standard attributes: {1, n, ({code}, class, {v, k, (property, value)×k})×n}.
pub fn stdattrs(tag: &str, v: Option<&B>, ctx: &Ctx, kind: &str, sig: &str) -> Option<String> {
    let l = list(v)?;
    if tok(l.first()) != Some("1") {
        return None;
    }
    let n: usize = tok(l.get(1)).filter(|t| is_digits(t))?.parse().ok()?;
    if n == 0 {
        return Some(empty(tag));
    }
    let bag = r(&["bag"]);
    let props = bag["props"].as_object()?;
    let by_tag = |t: &str| props.iter().find(|(_, p)| p["tag"].as_str() == Some(t)).map(|(u, _)| u.clone());
    let code_name = |c: &str| bag_code(kind, c);
    struct Item<'a> {
        code: String,
        slot: Option<&'a B>,
        bag: Option<&'a B>,
        default: bool,
    }
    let mut items: Vec<Item> = (0..n).map(|k| Item { code: so(l.get(2 + 3 * k)), slot: l.get(2 + 3 * k), bag: l.get(4 + 3 * k), default: false }).collect();
    if kind == "DocumentJournal" && !ctx.ext {
        let rank = |c: &str| code_name(c).and_then(|nm| JOURNAL_STANDARD_ATTRIBUTES.iter().position(|x| *x == nm)).unwrap_or(JOURNAL_STANDARD_ATTRIBUTES.len());
        items.sort_by_key(|it| rank(&it.code));
    }
    let new_code = bag_codes(kind).into_iter().find(|(_, n)| n == "PredefinedDataName" || n == "ThisNode").map(|(c, _)| c);
    let first_version = list(items[0].bag).and_then(|b| tok(b.first())).map(str::to_string);
    let legacy_catalog = kind == "Catalog" && sig == "52/58>0/2" && first_version.as_deref() == Some("9");
    if let Some(nc) = &new_code {
        if (first_version.as_deref() == Some("8") || legacy_catalog) && !items.iter().any(|it| &it.code == nc) {
            items.insert(0, Item { code: nc.clone(), slot: None, bag: None, default: true });
        }
    }
    let tag_order: Vec<&str> = bag["tagOrder"].as_array()?.iter().filter_map(Value::as_str).collect();
    let mut out = vec![format!("<{tag}>")];
    for it in &items {
        if it.default {
            out.push(format!("<xr:StandardAttribute name=\"{}\">", code_name(&it.code).unwrap_or_default()));
            out.extend(STDATTR_DEFAULT_LINES.iter().map(|s| s.to_string()));
            out.push("</xr:StandardAttribute>".into());
            continue;
        }
        let name = code_name(&it.code).or_else(|| {
            if kind == "AccountingRegister" {
                accounting_dimension_name(it.slot?)
            } else {
                None
            }
        })?;
        let b = list(it.bag)?;
        let ver: usize = tok(b.first()).filter(|t| is_digits(t))?.parse().ok()?;
        let k: usize = tok(b.get(1)).and_then(|t| t.parse().ok()).unwrap_or(usize::MAX);
        if !(8..=14).contains(&ver) || k == usize::MAX || b.len() != 2 + 2 * k {
            return None;
        }
        let mut vals: Vec<(String, &B)> = Vec::new();
        for q in 0..k {
            let key = so(b.get(2 + 2 * q));
            let val = &b[3 + 2 * q];
            if let Some(e) = vals.iter_mut().find(|e| e.0 == key) {
                e.1 = val;
            } else {
                vals.push((key, val));
            }
        }
        let get = |u: &str| vals.iter().find(|e| e.0 == u).map(|e| e.1);
        out.push(format!("<xr:StandardAttribute name=\"{name}\">"));
        for tg in &tag_order {
            let u = by_tag(tg);
            if let Some(u) = &u {
                if get(u).is_none() && ver < 14 {
                    if let Some(d) = stdattr_old_default(tg) {
                        let d = if name == "Owner" && *tg == "xr:TypeReductionMode" { "Deny" } else { d };
                        out.push(format!("<{tg}>{d}</{tg}>"));
                        continue;
                    }
                }
            }
            let Some(u) = u else { continue };
            let Some(val) = get(&u) else { continue };
            let rule = &props[&u];
            let key = sv(val);
            let mut x = match rule.get("map").and_then(|m| super::prop::map_get(m, &key)) {
                Some(m) => Some(m.to_string()),
                None if rule["conv"].as_str() == Some("map") => std_value(tg, val, ctx),
                None => convert(rule["conv"].as_str().unwrap_or(""), tg, Some(val), ctx, None, kind),
            };
            if x.is_none() && name == "Owner" && *tg == "xr:TypeReductionMode" && key == "{\"U\"}" {
                x = Some("<xr:TypeReductionMode>Deny</xr:TypeReductionMode>".into());
            }
            if x.is_none() {
                x = stdattr_fallback(&format!("{tg} {key}")).map(str::to_string);
            }
            out.push(x?);
        }
        out.push("</xr:StandardAttribute>".into());
    }
    out.push(format!("</{tag}>"));
    Some(out.join(NL))
}

/// FX._.accountingDimensionName: {number-1, family id} → ExtDimension<n> / ExtDimensionType<n>.
pub fn accounting_dimension_name(slot: &B) -> Option<String> {
    let l = slot.list()?;
    let k = tok(l.first())?;
    if l.len() != 2 || !(k == "0" || is_digits(k) && !k.starts_with('0')) {
        return None;
    }
    let number = k.parse::<u64>().ok()? + 1;
    let fam = crate::to_bin::form::data::t("ACCOUNTING_DIMENSION_FAMILIES");
    let family = fam.as_object()?.iter().find(|(_, id)| id.as_str() == tok(l.get(1)))?.0;
    Some(format!("{family}{number}"))
}

/// A converter by name; "<name>@2" takes the value out of {"#", type, value}.
pub fn convert(name: &str, tag: &str, v: Option<&B>, ctx: &Ctx, rec: Option<&Rec>, kind: &str) -> Option<String> {
    let (name, v) = match name.strip_suffix("@2") {
        Some(n) => {
            let l = list(v)?;
            if st(l.first()) != Some("#") {
                return None;
            }
            (n, l.get(2))
        }
        None => (name, v),
    };
    match name {
        "lit" => tok(v).filter(|t| !t.is_empty()).map(|t| el(tag, t)),
        "str" => st(v).map(|s| if s.is_empty() { empty(tag) } else { el(tag, &text(s)) }),
        "webSocketHeaders" => web_socket_headers(tag, v),
        "loc" => loc(tag, v),
        "type" => conv_type(tag, v, ctx),
        "picture" => picture(tag, v, ctx),
        "shortcut" => shortcut(tag, v),
        "handler" => handler(tag, v, ctx),
        "event" => st(v).filter(|s| crate::re!(r"^[A-Za-z]+_").is_match(s)).map(|s| el(tag, s.split('_').next().unwrap_or(""))),
        "compat" => compat(tag, v),
        "color" => color(tag, v, ctx),
        "functionalities" => functionalities(tag, v, rec),
        "purposes" => purposes(tag, v),
        "shareTypes" => share_types(tag, v),
        "mdrefs" => mdrefs(tag, v, ctx, false),
        "mdrefsSorted" => mdrefs(tag, v, ctx, true),
        "links" | "linksStd" => links(tag, v, ctx),
        "linkType" => link_type(tag, v, ctx),
        "value" if tag == "FillValue" => fill(tag, v, ctx, rec),
        "value" => value_xml(tag, v, ctx),
        "fill" => fill(tag, v, ctx, rec),
        "params" => params(tag, v, ctx),
        "ref" => reference(tag, v, ctx),
        "extensionMissingActions" => extension_missing_actions(tag, v),
        "fields" => fields(tag, v, ctx),
        "stdattrs" => stdattrs(tag, v, ctx, rec.map_or(kind, |r| r.kind.as_str()), rec.map_or("", |r| r.sig.as_str())),
        _ => None,
    }
}
fn fill(tag: &str, v: Option<&B>, ctx: &Ctx, rec: Option<&Rec>) -> Option<String> {
    if string_fill_is_incompatible(tag, v, ctx, rec) {
        Some(format!("<{tag} xsi:nil=\"true\"/>"))
    } else {
        value_xml(tag, v, ctx)
    }
}

pub fn belongs_own(rec: &Rec) -> bool {
    belong(rec).map(sv).as_deref() == Some("0")
}
