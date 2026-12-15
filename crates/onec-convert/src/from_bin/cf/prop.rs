//! property(tag, rule, rec, ctx): a descriptor's property by its rule, with the records the rules
//! cannot say alone (characteristics, contents, extended types of an extension...).
use super::conv::*;
use super::ctx::Ctx;
use super::rec::{at, at_path, belong, head_path, is_digits, is_uuid, list, so, st, sv, tok, Rec, NIL};
use crate::to_bin::brace::B;
use crate::to_bin::cf::data::r;
use serde_json::Value;
use super::super::Val;

const CHARACTERISTIC: &str = "fe839d42-d094-40ba-b903-75bccc21ba30";

pub fn extended_type_property(kind: &str, tag: &str) -> Option<&'static str> {
    if tag == "Type" {
        return Some(EXTENDED_TYPE_PROPERTY);
    }
    (kind == "CommonCommand" && tag == "CommandParameterType").then_some(COMMAND_PARAMETER_TYPE_PROPERTY)
}
pub fn extended_type<'a>(nb: &'a [B], id: Option<&str>, state: Option<&str>) -> Option<&'a B> {
    if !matches!(tok(nb.first()), Some("3" | "4")) || tok(nb.get(5)) != Some("1") || !tok(nb.get(6)).is_some_and(is_digits) {
        return None;
    }
    let start = 8 + 2 * tok(nb.get(6))?.parse::<usize>().ok()?;
    let count: usize = tok(nb.get(start)).filter(|t| is_digits(t))?.parse().ok()?;
    if start + 3 * count >= nb.len() {
        return None;
    }
    let mut i = start + 1;
    while i <= start + 3 * count {
        let value = nb.get(i + 2);
        if tok(nb.get(i)) == Some(id.unwrap_or(EXTENDED_TYPE_PROPERTY)) && tok(nb.get(i + 1)) == Some(state.unwrap_or("3")) {
            if let Some(v) = list(value) {
                if st(v.first()) == Some("#") && tok(v.get(1)) == Some(TYPE_DESCRIPTION) {
                    if let Some(p) = list(v.get(2)) {
                        if st(p.first()) == Some("Pattern") {
                            return v.get(2);
                        }
                    }
                }
            }
        }
        i += 3;
    }
    None
}
pub fn type_property_state<'a>(nb: &'a [B], id: &str) -> Option<&'a B> {
    let n: usize = tok(nb.get(6)).and_then(|t| t.parse().ok()).unwrap_or(0);
    (0..n).find(|i| tok(nb.get(7 + 2 * i)) == Some(id)).and_then(|i| nb.get(8 + 2 * i))
}
pub fn type_checked_pub(nb: &[B], id: &str) -> bool {
    type_checked(nb, id)
}
pub fn type_checked_manually_pub(nb: &[B], id: &str) -> bool {
    type_checked_manually(nb, id)
}
fn type_checked(nb: &[B], id: &str) -> bool {
    let s = type_property_state(nb, id).map(sv);
    s.as_deref() == Some("2") || id == EXTENDED_TYPE_PROPERTY && s.is_some() && s.as_deref() != Some("4")
}
pub fn extension_check_count_index(nb: &[B]) -> Option<usize> {
    let n: usize = tok(nb.get(6))?.parse().ok()?;
    let ci = 8 + 2 * n;
    let count: usize = tok(nb.get(ci))?.parse().ok()?;
    Some(ci + 1 + 3 * count)
}
pub fn extension_object_action_index(nb: &[B]) -> Option<usize> {
    let start = extension_check_count_index(nb)?;
    let count: usize = match nb.get(start) {
        None => 0,
        Some(x) => tok(Some(x))?.parse().ok()?,
    };
    Some(start + 1 + count)
}
fn type_checked_manually(nb: &[B], id: &str) -> bool {
    if tok(nb.first()) != Some("4") {
        return false;
    }
    match (extension_check_count_index(nb), extension_object_action_index(nb)) {
        (Some(s), Some(e)) if e > s => nb[s + 1..e.min(nb.len())].iter().any(|x| tok(Some(x)) == Some(id)),
        _ => false,
    }
}
pub fn adopted_type_needs_state(kind: &str) -> bool {
    matches!(kind, "Constant" | "SessionParameter" | "CommonAttribute" | "ChartOfAccounts/AccountingFlag")
        || crate::re!(r"/(Attribute|Dimension|Resource|AddressingAttribute)$").is_match(kind)
}
pub fn member_type_visible(ext: bool, kind: &str, rec: &Rec) -> bool {
    if !ext || !adopted_type_needs_state(kind) || belong(rec).map(sv).as_deref() != Some("1") {
        return true;
    }
    extended_type(rec.nb, None, None).is_some() || at(rec, &format!("@ps:{EXTENDED_TYPE_PROPERTY}")).is_some()
}
fn extended_type_xml(tag: &str, xml: Option<&str>) -> Vec<String> {
    let Some(xml) = xml.filter(|x| !x.is_empty()) else { return vec![] };
    let lines: Vec<&str> = xml.split(NL).collect();
    let mut out = vec![format!("<xr:{tag} xsi:type=\"v8:TypeDescription\">")];
    if lines.len() >= 2 {
        out.extend(lines[1..lines.len() - 1].iter().map(|s| s.to_string()));
    }
    out.push(format!("</xr:{tag}>"));
    out
}

fn legacy_document_fields(sig: &str) -> &'static [&'static str] {
    match sig {
        "34/46>0/2" => &["CheckUnique", "Autonumbering", "ObjectPresentation", "ExtendedObjectPresentation", "ListPresentation"],
        "37/50>0/2" => &["SequenceFilling"],
        "38/51>0/2" => &["BasedOn", "DefaultChoiceForm", "RealTimePosting", "CheckUnique", "Autonumbering"],
        _ => &[],
    }
}

/// The body of a form's descriptor {12..15, …, help, type}.
pub fn form_descriptor_body<'a>(rec: &Rec<'a>) -> Option<&'a [B]> {
    let chain = head_path(rec.root, Some(&rec.id))?;
    let body = chain.get(chain.len().checked_sub(2)?)?.items();
    (matches!(tok(body.first()), Some("12" | "13" | "14" | "15")) && matches!(tok(body.get(3)), Some("0" | "1"))).then_some(body)
}

fn rule_str<'a>(rule: &'a Value, k: &str) -> Option<&'a str> {
    rule.get(k).and_then(Value::as_str)
}

/// The property's XML, or None (then a note).
pub fn property(tag: &str, rule: &Value, rec: &Rec, ctx: &Ctx) -> Option<String> {
    let mut rule = rule;
    if !ctx.ext && rec.kind == "Document" && legacy_document_fields(&rec.sig).contains(&tag) {
        rule = &r(&["kinds", &ctx.fmt, "Document", "40/53>0/2", "props", tag]);
    }
    if let Some(tp) = extended_type_property(&rec.kind, tag) {
        if ctx.ext && !ctx.own_type.get() {
            let added = extended_type(rec.nb, Some(tp), None);
            let notified = extended_type(rec.nb, Some(tp), Some("4"));
            if added.is_some() || notified.is_some() {
                let checked = type_checked(rec.nb, tp);
                let own_notification = notified.is_none() && type_property_state(rec.nb, tp).map(sv).as_deref() == Some("4");
                let mut own = None;
                if checked || own_notification {
                    ctx.own_type.set(true);
                    own = property(tag, rule, rec, ctx);
                    ctx.own_type.set(false);
                    own.as_ref()?;
                }
                let manual = checked && ctx.profile == "854" && type_checked_manually(rec.nb, tp);
                let notify = match notified {
                    Some(n) => conv_type("Type", Some(n), ctx),
                    None if own_notification => own.clone(),
                    None => None,
                };
                let mut out = vec![format!("<{tag} xsi:type=\"xr:ExtendedProperty\">")];
                out.extend(extended_type_xml("CheckValue", if checked && !manual { own.as_deref() } else { None }));
                out.extend(extended_type_xml("ExtendValue", added.and_then(|a| conv_type("Type", Some(a), ctx)).as_deref()));
                out.extend(extended_type_xml("NotifyValue", notify.as_deref()));
                out.extend(extended_type_xml("ManualCheckValue", if manual { own.as_deref() } else { None }));
                out.push(format!("</{tag}>"));
                return Some(out.join(NL));
            }
        }
    }
    if !ctx.ext && matches!(tag, "FormType" | "Comment" | "IncludeHelpInContents") && matches!(rec.kind.as_str(), "Form" | "CommonForm") {
        if let Some(body) = form_descriptor_body(rec) {
            if tag == "FormType" {
                return Some(format!("<FormType>{}</FormType>", if tok(body.get(3)) == Some("0") { "Ordinary" } else { "Managed" }));
            }
            if tag == "Comment" {
                if let Some(c) = st(rec.nb.get(4)) {
                    return Some(if c.is_empty() { "<Comment/>".into() } else { format!("<Comment>{}</Comment>", text(c)) });
                }
            }
            if tag == "IncludeHelpInContents" {
                if let Some(h @ ("0" | "1")) = tok(body.get(2)) {
                    return Some(format!("<IncludeHelpInContents>{}</IncludeHelpInContents>", h == "1"));
                }
            }
        }
    }
    if !ctx.ext && rec.kind == "DocumentNumerator" && rec.sig == "3/7" {
        let field: Option<(&str, &[(&str, &str)])> = match tag {
            "NumberType" => Some((".1.2", &[("0", "Number"), ("1", "String")])),
            "NumberLength" => Some((".1.3", &[])),
            "NumberPeriodicity" => Some((".1.4", &[("0", "Nonperiodical"), ("1", "Year"), ("2", "Quarter"), ("3", "Month"), ("4", "Day")])),
            "CheckUnique" => Some((".1.5", &[("0", "false"), ("1", "true")])),
            "NumberAllowedLength" => Some((".1.6", &[("0", "Fixed"), ("1", "Variable")])),
            _ => None,
        };
        if let Some((path, map)) = field {
            let code = so(at(rec, path));
            let value = if tag == "NumberLength" { is_digits(&code).then(|| code.clone()) } else { map.iter().find(|m| m.0 == code).map(|m| m.1.to_string()) };
            return value.map(|v| format!("<{tag}>{v}</{tag}>"));
        }
    }
    if !ctx.ext && rec.kind == "AccountingRegister" && (rec.sig == "20/29>0/2" || rec.sig == "21/30>0/2") && tag == "PeriodAdjustmentLength" {
        return Some("<PeriodAdjustmentLength>0</PeriodAdjustmentLength>".into());
    }
    if tag == "Characteristics" {
        return characteristics_xml(rec, ctx);
    }
    if tag == "StandardTabularSections" {
        if let Some(s) = standard_tabular(rec, ctx) {
            return s;
        }
    }
    let special = if tag == "Content" && rec.kind == "FunctionalOption" {
        option_content(rec, ctx)
    } else if tag == "Content" && rec.kind == "CommonAttribute" {
        attribute_content(rec, ctx)
    } else if tag == "XDTOPackages" && rec.kind == "WebService" {
        service_packages(rec, ctx)
    } else if tag == "Value" && rec.kind == "StyleItem" {
        style_value(rec, ctx)
    } else if (tag == "XDTOReturningValueType" || tag == "XDTOValueType") && rule_str(rule, "path").is_some_and(|p| !p.is_empty()) {
        xdto_type(tag, rule, rec)
    } else {
        None
    };
    if let Some(s) = special {
        return s;
    }
    let conv = rule_str(rule, "conv").unwrap_or("");
    if conv == "const" {
        return rule.get("value").map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()));
    }
    if conv == "unknown" {
        return None;
    }
    if let Some(rs) = rule_str(rule, "recordSignature") {
        if rec.sig != rs {
            return rule.get("signatureDefault").and_then(Value::as_str).map(str::to_string);
        }
    }
    let path = rule_str(rule, "path").unwrap_or("");
    let v = at(rec, path);
    if rule.get("requireKnownRef").is_some_and(|x| x.as_bool() != Some(false) && !x.is_null()) && !tok(v).is_some_and(|t| ctx.names.contains_key(t)) {
        return Some(format!("<{tag}/>"));
    }
    let older = rule.get("older").and_then(Value::as_str);
    if v.is_none() {
        return match older {
            Some(o) => Some(o.into()),
            None if conv == "functionalities" => convert(conv, tag, None, ctx, Some(rec), &rec.kind),
            None => None,
        };
    }
    if let Some(over) = rule.get("over").filter(|o| o.is_object()) {
        let key = so(at(rec, over["path"].as_str().unwrap_or("")));
        if let Some(x) = map_get(&over["map"], &key) {
            return Some(x.into());
        }
    }
    if conv == "map" {
        let map = &rule["map"];
        if let Some(t) = tok(v).filter(|t| is_uuid(t)) {
            if let (Some(n), Some(_)) = (ctx.names.get(t), map.get("@ref")) {
                return Some(format!("<{tag}>{n}</{tag}>"));
            }
        }
        let key = so(v);
        return map_get(map, &key).or(older).map(str::to_string);
    }
    convert(conv, tag, v, ctx, Some(rec), &rec.kind)
}

/// JS map[key]: an object by its key, an array by the index the key spells.
pub fn map_get<'v>(map: &'v Value, key: &str) -> Option<&'v str> {
    match map {
        Value::Array(a) => key.parse::<usize>().ok().filter(|_| crate::from_bin::cf::rec::is_digits(key) && (key == "0" || !key.starts_with('0'))).and_then(|i| a.get(i)).and_then(Value::as_str),
        _ => map.get(key).and_then(Value::as_str),
    }
}

fn characteristics_node(v: &B, depth: usize) -> Option<&[B]> {
    let l = v.list()?;
    if depth > 3 {
        return None;
    }
    for c in l {
        let Some(cl) = c.list() else { continue };
        if tok(cl.first()).is_some_and(is_digits) {
            if let Some(h) = list(cl.get(1)) {
                if st(h.first()) == Some("#") && tok(h.get(1)) == Some(CHARACTERISTIC) {
                    return Some(cl);
                }
            }
        }
        if let Some(r) = characteristics_node(c, depth + 1) {
            return Some(r);
        }
    }
    None
}
fn kind_of_name(full: &str) -> String {
    full.split('.').enumerate().filter(|(i, _)| i % 2 == 0).map(|(_, x)| x).collect::<Vec<_>>().join(".")
}
fn characteristic_field(ctx: &Ctx, cell: Option<&B>, owner_full: &str) -> Option<String> {
    let Some(cell) = cell else { return Some("-1".into()) };
    let r = list(cell.list().and_then(|c| c.get(1)))?;
    if r.len() == 2 {
        if let Some(id) = tok(r.get(1)).filter(|t| is_uuid(t)) {
            if owner_full.is_empty() {
                return Some(format!("0:{id}"));
            }
            return ctx.names.get(id).cloned().or_else(|| is_uuid(owner_full).then(|| format!("0:{id}")));
        }
    }
    let r0 = so(r.first());
    if r0 == "-1" || r0 == "0" {
        return Some(r0);
    }
    let neg = crate::re!(r"^-\d+$").is_match(&r0);
    if (owner_full.is_empty() || is_uuid(owner_full)) && neg {
        return Some(r0);
    }
    let kind = kind_of_name(owner_full).replace('.', "/");
    let codes = bag_codes(&kind);
    let key = sv(&B::L(r.clone()));
    let mut n = codes.iter().find(|c| c.0 == key).map(|c| c.1.clone());
    if n.is_none() && r0 == "-2" && crate::re!(r"\.TabularSection\.[^.]+$").is_match(owner_full) && codes.iter().any(|c| c.1 == "LineNumber" && c.0 != "{-2}") {
        n = Some("Ref".into());
    }
    let n = n.or_else(|| match r0.as_str() {
        "-2" => Some("LineNumber".into()),
        "-5" | "-8" => Some("Ref".into()),
        _ => None,
    })?;
    Some(format!("{owner_full}.StandardAttribute.{n}"))
}
fn characteristics_xml(rec: &Rec, ctx: &Ctx) -> Option<String> {
    let Some(node) = characteristics_node(rec.root, 0) else { return Some("<Characteristics/>".into()) };
    let mut out = vec!["<Characteristics>".to_string()];
    for item in &node[1..] {
        let c = list(item.list().and_then(|i| i.get(2)))?;
        let source = |x: Option<&B>| -> Option<String> {
            let id = list(x).and_then(|l| l.get(1)).map(super::rec::js_str).unwrap_or_else(|| "undefined".into());
            if id == NIL {
                return Some(String::new());
            }
            ctx.names.get(&id).cloned().or_else(|| is_uuid(&id).then(|| id.clone()))
        };
        let types = source(c.get(1))?;
        let vals = source(c.get(2))?;
        let f = |name: &str, k: usize, owner: &str| -> Option<String> {
            let step = list(c.get(k)).and_then(|x| list(x.get(1)));
            let raw = ctx.fmt == "85" && name == "DataPathField" && kind_of_name(owner) == "Catalog.TabularSection" && step.is_some_and(|s| s.len() == 1 && tok(s.first()) == Some("-2"));
            let mut t = if raw { Some("-2".to_string()) } else { characteristic_field(ctx, c.get(k), owner) };
            if t.is_none() && k == 3 && crate::re!(r"\.TabularSection\.[^.]+$").is_match(owner) && step.is_some_and(|s| tok(s.first()).is_some_and(|x| crate::re!(r"^-\d+$").is_match(x))) {
                t = Some(format!("{owner}.StandardAttribute.Ref"));
            }
            t.map(|t| format!("<xr:{name}>{t}</xr:{name}>"))
        };
        let lines = vec![
            Some("<xr:Characteristic>".to_string()),
            Some(format!("<xr:CharacteristicTypes from=\"{types}\">")),
            f("KeyField", 8, &types),
            f("TypesFilterField", 6, &types),
            value_xml("xr:TypesFilterValue", c.get(7), ctx),
            f("DataPathField", 9, &types),
            f("MultipleValuesUseField", 10, &types),
            Some("</xr:CharacteristicTypes>".into()),
            Some(format!("<xr:CharacteristicValues from=\"{vals}\">")),
            f("ObjectField", 3, &vals),
            f("TypeField", 4, &vals),
            f("ValueField", 5, &vals),
            f("MultipleValuesKeyField", 11, &vals),
            f("MultipleValuesOrderField", 12, &vals),
            Some("</xr:CharacteristicValues>".into()),
            Some("</xr:Characteristic>".into()),
        ];
        let lines: Option<Vec<String>> = lines.into_iter().collect();
        out.push(lines?.join(NL));
    }
    out.push("</Characteristics>".into());
    Some(out.join(NL))
}

/// Some(None): the property is known to fail; None: not this special case.
fn option_content(rec: &Rec, ctx: &Ctx) -> Option<Option<String>> {
    let v = list(at_path(rec.root, ".1.3"))?;
    if tok(v.first()) != Some("0") || !tok(v.get(1)).is_some_and(is_digits) {
        return None;
    }
    if tok(v.get(1)) == Some("0") {
        return Some(Some("<Content/>".into()));
    }
    let mut out = vec!["<Content>".to_string()];
    for x in &v[2..] {
        let rf = x.list().and_then(|x| list(x.get(2))).and_then(|y| list(y.get(1))).and_then(|z| list(z.get(2)));
        let Some(rf) = rf else { return Some(None) };
        if let Some(n) = rf.get(1).and_then(|id| tok(Some(id))).and_then(|id| ctx.names.get(id)) {
            out.push(format!("<xr:Object>{n}</xr:Object>"));
        }
    }
    if out.len() == 1 {
        return Some(Some("<Content/>".into()));
    }
    out.push("</Content>".into());
    Some(Some(out.join(NL)))
}
fn attribute_content(rec: &Rec, ctx: &Ctx) -> Option<Option<String>> {
    let v = list(at_path(rec.root, ".1.2"))?;
    if !tok(v.get(1)).is_some_and(is_digits) {
        return None;
    }
    if tok(v.get(1)) == Some("0") {
        return Some(Some("<Content/>".into()));
    }
    let mut out = vec!["<Content>".to_string()];
    let mut i = 2;
    while i + 1 < v.len() {
        let n = tok(v.get(i)).and_then(|id| ctx.names.get(id));
        let c = v[i + 1].items();
        let usev = match tok(c.get(1)) {
            Some("0") => Some("Auto"),
            Some("1") => Some("Use"),
            Some("2") => Some("DontUse"),
            _ => None,
        };
        let cond_id = c.get(2).map(super::rec::js_str).unwrap_or_default();
        let cond: Option<String> = if c.get(2).is_some() && !cond_id.is_empty() && !crate::re!(r"^0+-").is_match(&cond_id) { ctx.names.get(&cond_id).cloned() } else { Some(String::new()) };
        let (Some(n), Some(usev), Some(cond)) = (n, usev, cond) else { return Some(None) };
        out.push("<xr:Item>".into());
        out.push(format!("<xr:Metadata>{n}</xr:Metadata>"));
        out.push(format!("<xr:Use>{usev}</xr:Use>"));
        out.push(if cond.is_empty() { "<xr:ConditionalSeparation/>".into() } else { format!("<xr:ConditionalSeparation>{cond}</xr:ConditionalSeparation>") });
        out.push("</xr:Item>".into());
        i += 2;
    }
    out.push("</Content>".into());
    Some(Some(out.join(NL)))
}
fn xdto_type(tag: &str, rule: &Value, rec: &Rec) -> Option<Option<String>> {
    let v = list(at(rec, rule_str(rule, "path")?))?;
    if tok(v.first()) != Some("0") {
        return None;
    }
    let ns = st(v.get(1))?;
    let name = st(v.get(2)).filter(|n| !n.is_empty())?;
    let pfx = match ns {
        "http://www.w3.org/2001/XMLSchema" => Some("xs"),
        "http://v8.1c.ru/8.1/data/core" => Some("v8"),
        _ => None,
    };
    if let Some(p) = pfx {
        return Some(Some(format!("<{tag}>{p}:{}</{tag}>", esc(name))));
    }
    let d = if ns == "http://v8.1c.ru/8.2/data/spreadsheet" { "mxl".to_string() } else { format!("d{}p1", if tag == "XDTOReturningValueType" { 6 } else { 8 }) };
    Some(Some(format!("<{tag} xmlns:{d}=\"{}\">{d}:{}</{tag}>", esc(ns).replace('"', "&quot;"), esc(name))))
}
fn service_packages(rec: &Rec, ctx: &Ctx) -> Option<Option<String>> {
    let v = list(at_path(rec.root, ".1.3"))?;
    let uris = list(at_path(rec.root, ".1.5"))?;
    if !tok(v.get(1)).is_some_and(is_digits) {
        return None;
    }
    if tok(v.get(1)) == Some("0") && tok(uris.first()) == Some("0") {
        return Some(Some("<XDTOPackages/>".into()));
    }
    let mut out = vec!["<XDTOPackages>".to_string()];
    let item = |out: &mut Vec<String>, t: &str, value: &str| {
        out.extend([
            "<xr:Item>".to_string(),
            "<xr:Presentation/>".into(),
            "<xr:CheckState>0</xr:CheckState>".into(),
            format!("<xr:Value xsi:type=\"{t}\">{value}</xr:Value>"),
            "</xr:Item>".into(),
        ]);
    };
    for x in &v[2..] {
        let id = x.list().and_then(|x| list(x.get(2))).and_then(|y| tok(y.get(1)));
        let Some(n) = id.and_then(|id| ctx.names.get(id)) else { return Some(None) };
        item(&mut out, "xr:MDObjectRef", n);
    }
    for u in &uris[1..] {
        item(&mut out, "xs:string", &esc(u.s()));
    }
    out.push("</XDTOPackages>".into());
    Some(Some(out.join(NL)))
}

fn legacy_membership(rec: &Rec, slot: usize) -> Option<Vec<String>> {
    let t = rec.root.list()?;
    let nb = rec.nb;
    if t.len() != 3 || tok(t.first()) != Some("1") || tok(t.get(2)) != Some("0") || !t[1].list().is_some() {
        return None;
    }
    let h = list(nb.get(1))?;
    if tok(nb.first()) != Some("0") || nb.len() != 5 || tok(h.first()) != Some("0") || tok(h.get(1)) != Some("0") {
        return None;
    }
    let l = list(t[1].items().get(slot))?;
    if tok(l.first()) != Some("0") || tok(l.get(1)) != Some(&(l.len() - 2).to_string()) {
        return None;
    }
    let mut out = Vec::new();
    for rf in &l[2..] {
        let x = rf.list()?;
        let y = list(x.get(2))?;
        if x.len() != 3 || st(x.first()) != Some("#") || tok(x.get(1)) != Some(MD_REF) || y.len() != 2 || tok(y.first()) != Some("1") {
            return None;
        }
        out.push(tok(y.get(1)).filter(|t| is_uuid(t))?.to_string());
    }
    Some(out)
}
pub fn legacy_style_membership(rec: &Rec) -> Option<Vec<String>> {
    if rec.sig == "1/4" && matches!(tok(at_path(rec.root, ".1.1")), Some("0" | "1" | "2")) {
        legacy_membership(rec, 2)
    } else {
        None
    }
}
fn style_value(rec: &Rec, ctx: &Ctx) -> Option<Option<String>> {
    if !ctx.ext && legacy_style_membership(rec).is_some() {
        return Some(Some(match tok(at_path(rec.root, ".1.1")) {
            Some("0") => "<Value xsi:type=\"v8ui:Color\">#000000</Value>".into(),
            Some("1") => "<Value xsi:type=\"v8ui:Font\" ref=\"style:TextFont\" kind=\"StyleItem\"/>".into(),
            _ => ["<Value xsi:type=\"v8ui:Border\" width=\"0\">", "<v8ui:style xsi:type=\"v8ui:ControlBorderType\">WithoutBorder</v8ui:style>", "</Value>"].join(NL),
        }));
    }
    let v = list(at_path(rec.root, ".1.2"));
    if let Some(v) = v {
        if st(v.first()) == Some("S") {
            if let Some(s) = st(v.get(1)) {
                return Some(Some(if s.is_empty() { "<Value xsi:type=\"xs:string\"/>".into() } else { format!("<Value xsi:type=\"xs:string\">{}</Value>", esc(s)) }));
            }
        }
    }
    let v = v?;
    if st(v.first()) != Some("#") {
        return None;
    }
    let names = |id: &str| ctx.names.get(id).cloned();
    match tok(v.get(1)) {
        Some("9cd510c7-abfc-11d4-9434-004095e12fc7") => {
            let color = v.get(3);
            let mut t = crate::from_bin::form::style::color_text(color, &names);
            if t.is_none() {
                if let Some(c) = list(color) {
                    let inner0 = list(c.get(2)).is_some_and(|x| x.len() == 1 && tok(x.first()) == Some("0"));
                    if tok(c.get(1)) == Some("4") && inner0 && (c.len() == 3 && tok(c.first()) == Some("3") || c.len() == 4 && tok(c.first()) == Some("4") && tok(c.get(3)) == Some("4")) {
                        t = Some("auto".into());
                    }
                }
            }
            Some(t.map(|t| format!("<Value xsi:type=\"v8ui:Color\">{t}</Value>")))
        }
        Some("9cd510c8-abfc-11d4-9434-004095e12fc7") => {
            let t = crate::from_bin::form::style::font_text(v.get(3), &names, false, 0.0);
            Some(t.map(|t| {
                let t = crate::re!(r#"^ xmlns:sys="[^"]*""#).replace(&t, "").into_owned();
                format!("<Value xsi:type=\"v8ui:Font\"{t}/>")
            }))
        }
        Some("4d10ca00-111a-4d43-9c96-92cd773716de") => {
            let b = list(v.get(3));
            let style = b.and_then(|b| match tok(b.get(3)) {
                Some("0") => Some("WithoutBorder"),
                Some("1") => Some("Single"),
                Some("2") => Some("Embossed"),
                Some("3") => Some("Indented"),
                Some("4") => Some("Underline"),
                _ => None,
            });
            match (b, style) {
                (Some(b), Some(s)) => Some(Some(
                    [format!("<Value xsi:type=\"v8ui:Border\" width=\"{}\">", so(b.get(4))), format!("<v8ui:style xsi:type=\"v8ui:ControlBorderType\">{s}</v8ui:style>"), "</Value>".into()].join(NL),
                )),
                _ => Some(None),
            }
        }
        _ => Some(None),
    }
}

fn std_tabular_name(kind: &str, code: &str) -> Option<&'static str> {
    Some(match (kind, code) {
        ("ChartOfAccounts", "-12") => "ExtDimensionTypes",
        ("ChartOfCalculationTypes", "-30") => "LeadingCalculationTypes",
        ("ChartOfCalculationTypes", "-20") => "DisplacingCalculationTypes",
        ("ChartOfCalculationTypes", "-10") => "BaseCalculationTypes",
        _ => return None,
    })
}
pub fn standard_tabular_rows<'a>(rec: &Rec<'a>) -> Option<&'a [B]> {
    if !matches!(rec.kind.as_str(), "ChartOfAccounts" | "ChartOfCalculationTypes") {
        return None;
    }
    fn seek<'a>(n: &'a B, d: usize, kind: &str) -> Option<&'a [B]> {
        let l = n.list()?;
        if d > 4 {
            return None;
        }
        if tok(l.first()) == Some("1") && l.len() == 2 {
            if let Some(x) = list(l.get(1)) {
                if tok(x.first()) == Some("0") && tok(x.get(1)).is_some_and(|t| is_digits(t) && t != "0" && t.parse::<u64>().unwrap_or(0) > 0) && tok(x.get(2)).and_then(|c| std_tabular_name(kind, c)).is_some() {
                    return Some(x);
                }
            }
        }
        l.iter().find_map(|c| seek(c, d + 1, kind))
    }
    let found = seek(rec.root, 0, &rec.kind)?;
    let n: usize = tok(found.get(1))?.parse().ok()?;
    (found.len() == 2 + 2 * n).then_some(found)
}
/// Some(x): the property; None: not here (the rule decides).
fn standard_tabular(rec: &Rec, ctx: &Ctx) -> Option<Option<String>> {
    let found = standard_tabular_rows(rec)?;
    let key = format!("{}/StandardTabularSection", rec.kind);
    let mut out = vec!["<StandardTabularSections>".to_string()];
    let n: usize = tok(found.get(1))?.parse().ok()?;
    for k in 0..n {
        let name = tok(found.get(2 + 2 * k)).and_then(|c| std_tabular_name(&rec.kind, c))?;
        let b = list(found.get(3 + 2 * k))?;
        if tok(b.first()) != Some("3") || b.len() < 6 || b.len() > 7 || st(b.get(2)).is_none() || !matches!(tok(b.get(3)), Some("0" | "1")) || tok(b.get(4)) != Some("0") {
            return None;
        }
        let syn = loc("xr:Synonym", b.get(1))?;
        let zero = B::L(vec![B::T("0".into())]);
        let tooltip = loc("xr:ToolTip", if b.len() == 7 { b.get(6) } else { Some(&zero) })?;
        let attrs = stdattrs("xr:StandardAttributes", b.get(5), ctx, &key, "")?;
        let checking = if tok(b.get(3)) == Some("1") { "ShowError" } else { "DontCheck" };
        let comment = st(b.get(2)).map(|s| if s.is_empty() { "<xr:Comment/>".into() } else { format!("<xr:Comment>{}</xr:Comment>", text(s)) }).unwrap_or_default();
        out.extend([format!("<xr:StandardTabularSection name=\"{name}\">"), syn, comment, tooltip, format!("<xr:FillChecking>{checking}</xr:FillChecking>"), attrs, "</xr:StandardTabularSection>".into()]);
    }
    out.push("</StandardTabularSections>".into());
    Some(Some(out.join(NL)))
}
