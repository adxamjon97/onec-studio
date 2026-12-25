//! One record from its skeleton: the name block, InternalInfo, the properties and their states
//! (v8conv web/v8-cf-build.js writeHead, writeInternal, writeProps, writePresence and INV).
use super::ctx::Ctx;
use super::data::r;
use super::rules::*;
use super::tree::*;
use crate::to_bin::brace::{s, B};
use crate::to_bin::values::{attr, kid, kids, pattern, t};
use crate::tree::parse::Element;
use serde_json::Value;
use std::collections::HashMap;

pub const EXTENDED: &str = "9595ddd6-e72c-47ad-a156-672db811628c";
pub const EXTENDED_TYPE_PROPERTY: &str = "b1053250-abe6-11d4-9434-004095e12fc7";
pub const STYLE_ITEM_TYPE_PROPERTY: &str = "1ab4ba03-e4e6-4bf0-93e9-fcc28cc67567";
pub const COMMAND_PARAMETER_TYPE_PROPERTY: &str = "7d14f63a-87e8-4188-a28b-02da93f6bcbd";
pub const FORM_TYPE_PROPERTY: &str = "e3331ed0-3854-478d-b6b5-4f14acdd6edb";
pub const TYPE_DESCRIPTION: &str = "f5c65050-3bbb-11d5-b988-0050bae0a95d";
pub const PURPOSE: &str = "1708fdaa-cbce-4289-b373-07a5a74bee91";
pub const MD_REF: &str = "157fa490-4ce9-11d4-9415-008048da11f9";
pub const SYNONYM_STATE: &str = "cf4abea3-37b2-11d4-940f-008048da11f9";
pub const EXTENSION_ACTIONS: [&str; 4] = ["Error", "Warning", "Ignore", "Auto"];

pub fn belong_of(ctx: &Ctx, el: &Element) -> &'static str {
    if ctx.ext && t(kid(Some(el), "Properties"), "ObjectBelonging") == "Adopted" {
        "1"
    } else {
        "0"
    }
}
pub fn prop_tags(el: &Element, ctx: &Ctx, kind: &str, belong: &str) -> Tags {
    let ps: Vec<&Element> = kid(Some(el), "Properties").map(|p| p.children.iter().collect()).unwrap_or_default();
    let ps: Vec<&Element> = ps
        .into_iter()
        .filter(|k| {
            !(ctx.ext
                && ctx.profile == "854"
                && (k.name == "ActionOnConfigurationObjectMissing"
                    || (k.name == "ActionOnConfigurationExtensionChangeError" && belong == "1" && matches!(kind, "Form" | "CommonForm" | "Template" | "CommonTemplate"))))
        })
        .collect();
    // only 8.3 keeps older records of a kind with another members' order (8.5 exports some kinds swapped)
    let command_first = (ctx.fmt == "83" && !ctx.ext && !matches!(kind, "Enum" | "InformationRegister"))
        .then(|| {
            let co = kid(Some(el), "ChildObjects")?;
            let at = |n: &str| co.children.iter().position(|c| c.local == n);
            Some(at("Command")? < at("Template")?)
        })
        .flatten();
    Tags {
        tags: ps.iter().map(|k| k.name.clone()).collect(),
        empty: ps.iter().filter(|k| k.children.is_empty() && k.text.trim().is_empty()).map(|k| k.name.clone()).collect(),
        command_first,
    }
}

/// The lines of each property as the export writes them (propLines): indentation dropped, inner line ends kept.
pub fn prop_lines(src: &str) -> HashMap<String, String> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    // split keeping separators: \r\n, \n, \r before an indented tag
    let mut parts: Vec<(String, String)> = Vec::new();
    let b = src.as_bytes();
    let (mut i, mut start) = (0, 0);
    while i < b.len() {
        let sep = if b[i] == b'\r' && b.get(i + 1) == Some(&b'\n') {
            2
        } else if b[i] == b'\n' {
            1
        } else if b[i] == b'\r' && {
            let mut j = i + 1;
            while j < b.len() && (b[j] == b' ' || b[j] == b'\t') {
                j += 1;
            }
            b.get(j) == Some(&b'<')
        } {
            1
        } else {
            0
        };
        if sep > 0 {
            parts.push((src[start..i].to_string(), src[i..i + sep].to_string()));
            i += sep;
            start = i;
        } else {
            i += 1;
        }
    }
    parts.push((src[start..].to_string(), String::new()));
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut props_indent: Option<String> = None;
    let mut depth: i64 = -1;
    let mut cur: Option<String> = None;
    let mut tab_indented = false;
    let tag_re = crate::re!(r"^<([^\s/!?<>]+)");
    for (n, (l, _)) in parts.iter().enumerate() {
        let indent_len = l
            .bytes()
            .take_while(|c| if tab_indented { *c == b'\t' } else { *c == b' ' || *c == b'\t' })
            .count();
        let (indent, body) = l.split_at(indent_len);
        if props_indent.is_none() {
            if body == "<Properties>" || (body.starts_with("<Properties ") && body.ends_with('>')) {
                props_indent = Some(indent.to_string());
                tab_indented = !indent.is_empty() && indent.bytes().all(|c| c == b'\t');
            }
            continue;
        }
        let pi = props_indent.as_deref().unwrap();
        if indent == pi && body == "</Properties>" {
            break;
        }
        let m = tag_re.captures(body);
        if depth < 0 && m.is_some() && indent.len() > pi.len() {
            depth = indent.len() as i64;
        }
        if indent.len() as i64 == depth && m.is_some() {
            let name = m.unwrap()[1].to_string();
            if !out.contains_key(&name) {
                order.push(name.clone());
            }
            out.insert(name.clone(), vec![body.to_string()]);
            cur = Some(name);
            continue;
        }
        let Some(c) = &cur else { continue };
        let v = out.get_mut(c).unwrap();
        if indent.len() as i64 >= depth && (tab_indented || body.starts_with('<')) {
            v.push(body.to_string());
        } else {
            let prev_sep = &parts[n - 1].1;
            let last = v.last_mut().unwrap();
            last.push_str(prev_sep);
            last.push_str(l);
        }
    }
    out.into_iter()
        .map(|(k, v)| {
            let j = v.join("\n");
            (k, j.trim_end_matches([' ', '\t', '\r', '\n']).to_string())
        })
        .collect()
}

/// LF of the file is CRLF in a record, CRLF is CR CRLF (recText).
pub fn rec_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\r' && it.peek() == Some(&'\n') {
            it.next();
            out.push_str("\r\r\n");
        } else if c == '\n' {
            out.push_str("\r\n");
        } else {
            out.push(c);
        }
    }
    out
}

// ---------------------------------------------------------------- name block

fn at_rec(rec: &Rec, path: &str) -> Option<B> {
    let nb = rec.nb();
    if let Some(id) = path.strip_prefix("@ps:") {
        let k: usize = nb.get(6).map(tok).filter(|x| is_digits(x))?.parse().ok()?;
        return (0..k).find(|q| tok(&nb[7 + 2 * q]) == id).map(|q| nb[8 + 2 * q].clone());
    }
    if path == "@belong" || path == "@eco" {
        if !nb.get(5).map(|x| is_digits(tok(x))).unwrap_or(false) || !nb.get(6).map(|x| is_digits(tok(x))).unwrap_or(false) {
            return None;
        }
        if path == "@belong" {
            return Some(nb[5].clone());
        }
        let k = 7 + 2 * tok(&nb[6]).parse::<usize>().unwrap();
        return nb.get(k).cloned();
    }
    get_at(&rec.root, path).cloned()
}

pub fn present_of_pub(rule: &Value, rec: &Rec) -> bool {
    let Some(pr) = rule.get("presence") else { return true };
    let Some(ppath) = sget(pr, "path") else { return true };
    if let Some(ad) = pr.get("adopted") {
        if let Some(own) = at_rec(rec, "@belong") {
            if sv(&own) != "0" {
                return present_of_pub(&serde_json::json!({ "presence": ad }), rec);
            }
        }
    }
    let belong = sarr(pr.get("belong"));
    let has_belong = pr.get("belong").is_some();
    let b = if has_belong && ppath != "@belong" { at_rec(rec, "@belong") } else { None };
    if let Some(b) = &b {
        if belong.contains(&sv(b)) {
            return true;
        }
    }
    if has_belong && b.is_none() && rec.nb().len() <= 5 && belong.iter().any(|x| x == "0") {
        return true;
    }
    let present = sarr(pr.get("present"));
    let v = at_rec(rec, ppath);
    if v.as_ref().map(sv).as_deref() == Some("4") && ppath.starts_with("@ps:") && (present.iter().any(|x| x == "2" || x == "3")) {
        return true;
    }
    if v.is_none() && ppath == "@belong" && present.iter().any(|x| x == "0") {
        return true;
    }
    let key = v.as_ref().map(sv).unwrap_or_else(|| "undef".into());
    if present.contains(&key) {
        return true;
    }
    pr.get("any").and_then(Value::as_array).map_or(false, |any| {
        any.iter().any(|x| {
            let p = x.get(0).and_then(Value::as_str).unwrap_or("");
            let want = x.get(1).and_then(Value::as_str).unwrap_or("");
            at_rec(rec, p).map_or(false, |w| sv(&w) != want)
        })
    })
}

pub fn extension_check_count_index(nb: &[B]) -> Option<usize> {
    let count_index = 8 + 2 * tok(nb.get(6)?).parse::<usize>().ok()?;
    let count: usize = tok(nb.get(count_index)?).parse().ok()?;
    Some(count_index + 1 + 3 * count)
}
pub fn extension_object_action_index(nb: &[B]) -> Option<usize> {
    let start = extension_check_count_index(nb)?;
    let count: usize = nb.get(start).map(tok).unwrap_or("0").parse().ok()?;
    Some(start + 1 + count)
}

pub fn extended_type_property(kind: &str, tag: &str) -> Option<&'static str> {
    if tag == "Type" {
        Some(EXTENDED_TYPE_PROPERTY)
    } else if kind == "CommonCommand" && tag == "CommandParameterType" {
        Some(COMMAND_PARAMETER_TYPE_PROPERTY)
    } else {
        None
    }
}
pub fn adopted_type_needs_state(kind: &str) -> bool {
    matches!(kind, "Constant" | "SessionParameter" | "CommonAttribute" | "ChartOfAccounts/AccountingFlag")
        || ["/Attribute", "/Dimension", "/Resource", "/AddressingAttribute"].iter().any(|s| kind.ends_with(s))
}
fn extended_type(nb: &[B]) -> bool {
    if !matches!(tok(&nb[0]), "3" | "4") || nb.get(5).map(tok) != Some("1") {
        return false;
    }
    let Some(k) = nb.get(6).map(tok).and_then(|x| x.parse::<usize>().ok()) else { return false };
    let start = 8 + 2 * k;
    let Some(count) = nb.get(start).map(tok).and_then(|x| x.parse::<usize>().ok()) else { return false };
    if start + 3 * count >= nb.len() {
        return false;
    }
    (0..count).any(|n| {
        let i = start + 1 + 3 * n;
        tok(&nb[i]) == EXTENDED_TYPE_PROPERTY
            && tok(&nb[i + 1]) == "3"
            && matches!(&nb[i + 2], B::L(v) if v.len() >= 3 && str_of(&v[0]) == Some("#") && tok(&v[1]) == TYPE_DESCRIPTION
                && matches!(&v[2], B::L(p) if p.first().and_then(str_of) == Some("Pattern")))
    })
}
pub fn member_type_visible_pub(ext: bool, kind: &str, rec: &Rec) -> bool {
    if !ext || !adopted_type_needs_state(kind) || at_rec(rec, "@belong").map(|b| sv(&b)) != Some("1".into()) {
        return true;
    }
    extended_type(rec.nb()) || at_rec(rec, &format!("@ps:{EXTENDED_TYPE_PROPERTY}")).is_some()
}

/// The form descriptor body {12..15, name, help, type, purposes...} of a form record (formDescriptorBody).
pub fn form_descriptor_body_path(rec: &Rec) -> Option<Vec<usize>> {
    let chain = head_path(&rec.root, Some(&rec.id.to_lowercase()))?;
    if chain.is_empty() {
        return None;
    }
    let body_at = chain[..chain.len() - 1].to_vec();
    let body = get_idx(&rec.root, &body_at)?.list()?;
    (matches!(tok(&body[0]), "12" | "13" | "14" | "15") && matches!(body.get(3).map(tok), Some("0" | "1"))).then_some(body_at)
}

fn order_imported_states(nb: &mut Vec<B>, pairs: &[(B, B)], state_ids: &[Option<String>]) {
    let rank: HashMap<&str, usize> = state_ids
        .iter()
        .enumerate()
        .rev()
        .filter_map(|(i, id)| id.as_deref().map(|x| (x, i)))
        .collect();
    let mut ordered: Vec<&(B, B)> = pairs.iter().filter(|p| rank.contains_key(tok(&p.0))).collect();
    ordered.sort_by_key(|p| rank[tok(&p.0)]);
    let mut next = 0;
    let out: Vec<(B, B)> = pairs
        .iter()
        .map(|p| {
            if rank.contains_key(tok(&p.0)) {
                next += 1;
                ordered[next - 1].clone()
            } else {
                p.clone()
            }
        })
        .collect();
    set_pairs(nb, &out, None);
}

/// The name block: id, belonging, the property states the XML names, the extended object (writeHead).
pub fn write_head(ctx: &mut Ctx, kind: &str, rec: &mut Rec, el: &Element, where_: &str, content_base: Option<&str>) {
    let props = kid(Some(el), "Properties");
    let uuid = attr(el, "uuid").unwrap_or("").to_string();
    {
        let nb = rec.nb_mut();
        if let Some(h) = nb[1].list_mut() {
            h[2] = B::from(uuid.as_str());
        }
    }
    rec.id = uuid.clone();
    rec.name = t(props, "Name");
    if kind == "Enum" && ctx.fresh_metadata_import && belong_of(ctx, el) == "0" {
        let nb = rec.nb_mut();
        nb[0] = B::from("3");
        if let Some(h) = nb[1].list_mut() {
            h[0] = B::from("1");
        }
        nb.resize(9, B::from(""));
        nb[7] = B::from(NIL);
        nb[8] = B::from("0");
    }
    if !ctx.ext {
        if ctx.profile == "854" && ctx.fresh_metadata_import && kind != "Configuration" {
            upgrade_owned_name_block(rec.nb_mut());
        }
        return;
    }
    let adopted = t(props, "ObjectBelonging") == "Adopted";
    rec.nb_mut()[5] = B::from(if adopted { "1" } else { "0" });
    let names = pstate_names(kind);
    let by_name: HashMap<String, String> = names.iter().map(|(id, n)| (n.clone(), id.clone())).collect();
    let rk = kind_rules(&ctx.fmt, kind, &rec.sig, "");
    // statePropertyNames(kind, rules, '4'): the checked-property ids also name notifications
    let mut notify_names: Vec<(String, String)> = names.clone();
    if let Some(rk) = &rk {
        for (tag, rule) in props_of(rk) {
            let mut pr = rule.get("presence");
            while let Some(p) = pr {
                if let Some(path) = sget(p, "path").and_then(|x| x.strip_prefix("@ps:")) {
                    if !notify_names.iter().any(|(id, _)| id == path) {
                        notify_names.push((path.to_string(), tag.clone()));
                    }
                }
                pr = p.get("adopted");
            }
        }
    }
    let notify_by_name: HashMap<String, String> = notify_names.iter().map(|(id, n)| (n.clone(), id.clone())).collect();
    let by_state: HashMap<String, String> = pstate_states().into_iter().map(|(c, n)| (n, c)).collect();
    let mut pairs: Vec<(B, B)> = Vec::new();
    let ii = kid(Some(el), "InternalInfo");
    let mut ext_values: Vec<(String, String, B)> = Vec::new();
    let mut manual_type_state = false;
    let mut multi_state_type = false;
    for st_el in kids(ii, "PropertyState") {
        let pname = t(Some(st_el), "Property");
        let state = t(Some(st_el), "State");
        let mut st = by_state.get(&state).cloned();
        let mut pid = if st.as_deref() == Some("4") { notify_by_name.get(&pname).cloned() } else { by_name.get(&pname).cloned() };
        let type_property = extended_type_property(kind, &pname);
        if state == "MultiState" && type_property.is_some() {
            let tp = type_property.unwrap();
            let ep = kid(props, &pname);
            let pe = kid(ep, "ExtendValue");
            let notify = kid(ep, "NotifyValue");
            let checked = kid(ep, "CheckValue").or(kid(ep, "AutoCheckValue")).or(kid(ep, "ManualCheckValue"));
            let td = |e: Option<&Element>| e.and_then(|e| attr(e, "xsi:type")) == Some("v8:TypeDescription");
            let bad = if pe.is_some() { !td(pe) } else { !td(notify) && !td(checked) };
            if bad {
                ctx.note(format!("{where_}: значение {pname} MultiState не переводится"));
                continue;
            }
            if let Some(pe) = pe {
                let mut notes = Vec::new();
                let p = pattern(Some(pe), &ctx.own_types, &mut |m| notes.push(format!("{where_}: {m}")));
                ctx.notes.extend(notes);
                ext_values.push((tp.into(), "3".into(), B::L(vec![s("#"), B::from(TYPE_DESCRIPTION), p])));
            }
            if checked.is_some() && td(notify) {
                let mut notes = Vec::new();
                let p = pattern(notify, &ctx.own_types, &mut |m| notes.push(format!("{where_}: {m}")));
                ctx.notes.extend(notes);
                ext_values.push((tp.into(), "4".into(), B::L(vec![s("#"), B::from(TYPE_DESCRIPTION), p])));
            }
            multi_state_type = true;
            continue;
        }
        let value = kid(props, &pname);
        if ctx.profile == "854"
            && adopted
            && type_property.is_some()
            && value.map_or(false, |v| attr(v, "xsi:type") != Some("xr:ExtendedProperty"))
            && (state == "CheckedAuto" || state == "CheckedManual")
        {
            pid = type_property.map(str::to_string);
            st = Some("2".into());
            manual_type_state = state == "CheckedManual";
        }
        let (Some(pid), Some(st)) = (pid, st) else {
            ctx.note(format!("{where_}: состояние свойства {pname} не переводится"));
            continue;
        };
        pairs.retain(|p| tok(&p.0) != pid);
        pairs.push((B::from(pid.as_str()), B::from(st.as_str())));
    }
    let has = |pairs: &Vec<(B, B)>, id: &str| pairs.iter().any(|p| tok(&p.0) == id);
    let form_id = by_name.get("Form").cloned();
    let adopted_form = adopted && (kind == "Form" || kind == "CommonForm") && form_id.is_some();
    if ctx.import_extension_xml && adopted_form && !has(&pairs, form_id.as_deref().unwrap()) {
        pairs.push((B::from(form_id.as_deref().unwrap()), B::from("3")));
    }
    let eco = t(props, "ExtendedConfigurationObject");
    if !eco.is_empty() && !has(&pairs, EXTENDED) {
        pairs.insert(0, (B::from(EXTENDED), B::from("2")));
    }
    if eco.is_empty() {
        pairs.retain(|p| tok(&p.0) != EXTENDED);
    }
    let type_tag = if kind == "CommonCommand" { "CommandParameterType" } else { "Type" };
    let type_element = kid(props, type_tag);
    let manual_type_check = kid(type_element, "ManualCheckValue");
    let checked_type = kid(type_element, "CheckValue").or(kid(type_element, "AutoCheckValue")).or(manual_type_check);
    if multi_state_type {
        let type_id = extended_type_property(kind, type_tag).unwrap_or("");
        pairs.retain(|p| tok(&p.0) != type_id);
        let ms_notify = kid(type_element, "NotifyValue").and_then(|e| attr(e, "xsi:type")) == Some("v8:TypeDescription");
        if checked_type.is_some() || ms_notify || kind == "CommonCommand" {
            pairs.push((B::from(type_id), B::from(if checked_type.is_some() { "2" } else if ms_notify { "4" } else { "3" })));
        }
    } else if adopted && adopted_type_needs_state(kind) {
        let type_el = kid(props, "Type");
        let has_type = has(&pairs, EXTENDED_TYPE_PROPERTY);
        if type_el.map_or(false, |e| attr(e, "xsi:type") != Some("xr:ExtendedProperty")) && !has_type {
            pairs.push((B::from(EXTENDED_TYPE_PROPERTY), B::from("2")));
        }
        if type_el.is_none() && has_type {
            pairs.retain(|p| tok(&p.0) != EXTENDED_TYPE_PROPERTY);
        }
    }
    if adopted && kind == "StyleItem" && kid(props, "Type").is_some() {
        pairs.push((B::from(STYLE_ITEM_TYPE_PROPERTY), B::from("2")));
    }
    if adopted && (ctx.import_extension_xml || ctx.profile == "854") && kind == "CommonForm" && kid(props, "FormType").is_some() && !has(&pairs, FORM_TYPE_PROPERTY) {
        pairs.push((B::from(FORM_TYPE_PROPERTY), B::from("2")));
    }
    if adopted {
        infer_extended_files(ctx, kind, content_base, &by_name, &mut pairs);
    }
    let rights_id = by_name.get("Rights").cloned();
    let imported_role = ctx.fresh_extension_import && adopted && kind == "Role" && rights_id.is_some();
    if imported_role && !has(&pairs, rights_id.as_deref().unwrap()) {
        pairs.insert(0, (B::from(rights_id.as_deref().unwrap()), B::from("3")));
    }
    let eco_or_nil = if eco.is_empty() { NIL.to_string() } else { eco.clone() };
    set_pairs(rec.nb_mut(), &pairs, Some(&eco_or_nil));
    let tail = 7 + 2 * tok(&rec.nb()[6]).parse::<usize>().unwrap_or(0) + 1;
    if imported_role && pairs.iter().any(|p| Some(tok(&p.0)) == rights_id.as_deref() && tok(&p.1) == "3") {
        order_imported_states(rec.nb_mut(), &pairs, &[rights_id.clone(), Some(EXTENDED.into())]);
        let nb = rec.nb_mut();
        if ctx.profile != "854" && tok(&nb[0]) == "1" && nb.len() == tail - 1 {
            nb[0] = B::from("3");
            if let Some(h) = nb[1].list_mut() {
                h[0] = B::from("1");
            }
            nb.push(B::from(NIL));
            nb.push(B::from("0"));
        } else if ctx.profile != "854" && tok(&nb[0]) == "2" && nb.len() == tail {
            nb[0] = B::from("3");
            nb.push(B::from("0"));
        }
    }
    if ctx.fresh_extension_import && adopted_form {
        let pairs_now = nb_pairs(rec.nb());
        let _ = pairs_now;
        order_imported_states(rec.nb_mut(), &pairs, &[form_id.clone(), Some(EXTENDED.into()), Some(FORM_TYPE_PROPERTY.into())]);
        let nb = rec.nb_mut();
        if ctx.profile != "854" && !eco.is_empty() && tok(&nb[0]) == "2" && nb.len() == tail {
            nb[0] = B::from("3");
            nb.push(B::from("0"));
        }
        if kid(props, "FormType").is_none() {
            if let Some(p) = form_descriptor_body_path(rec) {
                if let Some(body) = get_idx_mut(&mut rec.root, &p).and_then(|b| b.list_mut()) {
                    body[3] = B::from("0");
                }
            }
        }
    }
    if !ext_values.is_empty() {
        let nb = rec.nb_mut();
        let old = nb.get(tail).map(tok).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
        let rest: Vec<B> = nb.get(tail + 1 + 3 * old..).map(|x| x.to_vec()).unwrap_or_default();
        if tok(&nb[0]) != "4" {
            nb[0] = B::from("3");
        }
        nb.truncate(tail);
        nb.push(B::from(ext_values.len()));
        for (a, b, c) in ext_values {
            nb.push(B::from(a));
            nb.push(B::from(b));
            nb.push(c);
        }
        nb.extend(rest);
    }
    if ctx.import_extension_xml && kind == "CommonModule" && adopted {
        let nb = rec.nb_mut();
        if ctx.profile != "854" && tok(&nb[0]) == "1" && nb.len() == tail - 1 {
            nb[0] = B::from("3");
            if let Some(h) = nb[1].list_mut() {
                h[0] = B::from("1");
            }
            nb.push(B::from(NIL));
            nb.push(B::from("0"));
        } else if tok(&nb[0]) == "2" && nb.len() == tail {
            nb[0] = B::from("3");
            nb.push(B::from("0"));
        }
    }
    if ctx.profile == "854" && adopted && kind == "Enum/EnumValue" {
        // 8.5.4 keeps an adopted enum value in the record 1 with its color, auto
        let at = rec.nb_at[..rec.nb_at.len().saturating_sub(1)].to_vec();
        if let Some(body) = get_idx_mut(&mut rec.root, &at).and_then(|b| b.list_mut()) {
            if body.len() == 2 && tok(&body[0]) == "0" {
                body[0] = B::from("1");
                body.push(B::L(vec![B::from("4"), B::from("4"), B::L(vec![B::from("0")]), B::from("4")]));
            }
        }
    }
    if ctx.profile == "854" && adopted && kind == "StyleItem" {
        // the empty color of an adopted style item: {4,0,{0},0} in 8.5.4 ({3,0,{0}} before)
        fn upgrade(x: &mut B) {
            if let B::L(v) = x {
                if v.len() == 4 && v[0] == s("#") && tok(&v[1]) == "9cd510c7-abfc-11d4-9434-004095e12fc7" {
                    if let B::L(c) = &mut v[3] {
                        if c.len() == 3 && tok(&c[0]) == "3" && tok(&c[1]) == "0" && matches!(&c[2], B::L(z) if z.len() == 1 && tok(&z[0]) == "0") {
                            c[0] = B::from("4");
                            c.push(B::from("0"));
                        }
                    }
                }
                for y in v.iter_mut() {
                    upgrade(y);
                }
            }
        }
        upgrade(&mut rec.root);
    }
    if ctx.profile == "854" && adopted && kind == "Report" {
        // 8.5.4 keeps an adopted report in the record 21: two more cells, empty
        if let Some(body) = rec.root.list_mut().and_then(|l| l.get_mut(1)).and_then(|b| b.list_mut()) {
            if tok(&body[0]) == "19" && body.len() == 18 {
                body[0] = B::from("21");
                body.push(B::from(NIL));
                body.push(B::from(NIL));
            }
        }
    }
    if ctx.profile == "854" && (adopted || ctx.import_extension_xml && kind != "Configuration") {
        let requested = if adopted { t(props, "ActionOnConfigurationObjectMissing") } else { String::new() };
        let action = EXTENSION_ACTIONS.iter().position(|a| *a == if requested.is_empty() { "Auto" } else { requested.as_str() });
        let nb = rec.nb_mut();
        if nb.len() == tail - 1 {
            nb.push(B::from(eco_or_nil.as_str()));
        }
        if nb.len() == tail {
            nb.push(B::from("0"));
        }
        // the object's own record of 8.5 ends at the extension values: 8.5.4 adds the count of the
        // checked properties (none yet) and the action
        if extension_check_count_index(nb) == Some(nb.len()) {
            nb.push(B::from("0"));
            nb.push(B::from("3"));
        }
        let cci = extension_check_count_index(nb);
        let ai = extension_object_action_index(nb);
        match (action, cci, ai) {
            (Some(action), Some(cci), Some(ai)) if ai < nb.len() => {
                nb[0] = B::from("4");
                if let Some(h) = nb[1].list_mut() {
                    h[0] = B::from("1");
                }
                let check_type = extended_type_property(kind, type_tag);
                let mut manual: Vec<B> = nb[cci + 1..ai].iter().filter(|x| Some(tok(x)) != check_type).cloned().collect();
                if let Some(ct) = check_type {
                    if manual_type_state || manual_type_check.is_some() && multi_state_type {
                        manual.push(B::from(ct));
                    }
                }
                let mut repl = vec![B::from(manual.len())];
                repl.extend(manual);
                repl.push(B::from(action));
                nb.splice(cci..=ai, repl);
            }
            _ => ctx.note(format!("{where_}: не собирается ActionOnConfigurationObjectMissing (записей свойств {}, ждали больше)", nb.len())),
        }
    }
}

pub fn upgrade_owned_name_block(nb: &mut Vec<B>) {
    if tok(&nb[0]) == "3" && nb.len() == 9 {
        nb[0] = B::from("4");
        nb.push(B::from("0"));
        nb.push(B::from("3"));
    }
}

fn props_of(rk: &Value) -> Vec<(String, Value)> {
    props(rk).iter().map(|(k, v)| (k.clone(), v.clone())).collect()
}

fn infer_extended_files(ctx: &Ctx, kind: &str, base: Option<&str>, property_ids: &HashMap<String, String>, pairs: &mut Vec<(B, B)>) {
    let Some(base) = base else { return };
    if !ctx.import_extension_xml {
        return;
    }
    let ext = if base.is_empty() { "Ext/".to_string() } else { format!("{base}/Ext/") };
    let has_file = |name: &str| ctx.has_file(&format!("{ext}{name}"));
    let add = |pairs: &mut Vec<(B, B)>, property: &str| {
        if let Some(id) = property_ids.get(property) {
            if !pairs.iter().any(|p| tok(&p.0) == id) {
                pairs.push((B::from(id.as_str()), B::from("3")));
            }
        }
    };
    if let Some(mods) = r(&["modules", kind]).as_array() {
        for m in mods {
            let file = m.get(1).and_then(Value::as_str).unwrap_or("");
            if has_file(file) {
                add(pairs, file.trim_end_matches(".bsl"));
            }
        }
    }
    if has_file("Predefined.xml") {
        add(pairs, "Predefined");
    }
    if has_file("CommandInterface.xml") {
        add(pairs, "CommandInterface");
    }
    if has_file("MainSectionCommandInterface.xml") {
        add(pairs, "MainSectionCommandInterface");
    }
    let has_template = ["Template.xml", "Template.txt", "Template.bin"].iter().any(|f| has_file(f));
    if ctx.profile == "854" && (kind == "Template" || kind == "CommonTemplate") && property_ids.contains_key("Template") {
        let tid = &property_ids["Template"];
        let at = pairs.iter().position(|p| tok(&p.0) == tid);
        let p = match at {
            Some(i) => pairs.remove(i),
            None => (B::from(tid.as_str()), B::from(if has_template { "3" } else { "0" })),
        };
        pairs.insert(0, p);
    } else if has_template {
        add(pairs, "Template");
    }
}

// ---------------------------------------------------------------- InternalInfo

/// The UUID v5-like id 1C derives from an object id and a suffix (E._.constantValueKeyId).
pub fn derived_id(id: &str, suffix: &str) -> String {
    let mut block = [0u8; 64];
    let hex: String = id.chars().filter(|c| *c != '-').collect();
    for i in 0..16 {
        block[i] = u8::from_str_radix(hex.get(i * 2..i * 2 + 2).unwrap_or("00"), 16).unwrap_or(0);
    }
    let sb: Vec<u16> = suffix.encode_utf16().collect();
    for (j, c) in sb.iter().enumerate() {
        if 16 + j < 64 {
            block[16 + j] = *c as u8;
        }
    }
    let length = 16 + sb.len();
    if length < 64 {
        block[length] = 0x80;
    }
    let bits = (length * 8) as u32;
    block[60..64].copy_from_slice(&bits.to_be_bytes());
    let mut w = [0u32; 80];
    for i in 0..16 {
        w[i] = u32::from_be_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
    }
    for i in 16..80 {
        w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
    }
    let h = [0x67452301u32, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
    for (round, wr) in w.iter().enumerate() {
        let (f, k) = match round {
            0..=19 => ((b & c) | (!b & d), 0x5a827999),
            20..=39 => (b ^ c ^ d, 0x6ed9eba1),
            40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
            _ => (b ^ c ^ d, 0xca62c1d6),
        };
        let next = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*wr);
        e = d;
        d = c;
        c = b.rotate_left(30);
        b = a;
        a = next;
    }
    for (i, v) in [a, b, c, d].iter().enumerate() {
        block[i * 4..i * 4 + 4].copy_from_slice(&v.wrapping_add(h[i]).to_be_bytes());
    }
    block[6] = (block[6] & 0x0f) | 0x50;
    block[8] = (block[8] & 0x3f) | 0x80;
    let k: String = block[..16].iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &k[0..8], &k[8..12], &k[12..16], &k[16..20], &k[20..32])
}

pub struct Generated {
    pub name: String,
    pub type_path: String,
    pub value_path: String,
    pub ty: String,
    pub value: String,
}

fn gen_pattern() -> regex::Regex {
    crate::re!(r#"<xr:GeneratedType name="([^"]+)" category="([^"]+)">\n<xr:TypeId>\{@([^}]+)\}</xr:TypeId>\n<xr:ValueId>\{@([^}]+)\}</xr:ValueId>\n</xr:GeneratedType>"#).clone()
}

/// The generated-type slots of the kind's templates (generatedTypeLayouts): by template, and the common ones if uniform.
fn generated_type_layouts(fmt: &str, kind: &str, tpl: Option<&str>) -> Option<Vec<[String; 4]>> {
    let re = gen_pattern();
    let variants = r(&["kinds", fmt, kind]).as_object()?;
    let mut names: Option<String> = None;
    let mut common: Option<Vec<[String; 4]>> = None;
    let mut uniform = true;
    let only_ws = crate::re!(r"^<InternalInfo>\s*</InternalInfo>$");
    for rule in variants.values() {
        let t = sget(rule, "internalGen").or(sget(rule, "internal")).unwrap_or("");
        let slots: Vec<[String; 4]> = re.captures_iter(t).map(|c| [c[1].into(), c[2].into(), c[3].into(), c[4].into()]).collect();
        let mut sig: Vec<String> = slots.iter().map(|s| format!("{}:{}", s[0], s[1])).collect();
        sig.sort();
        let sig = sig.join("|");
        let mut non_type = re.replace_all(t, "").into_owned();
        if kind == "ExchangePlan" {
            non_type = non_type.replacen("<xr:ThisNode>{@.1.11}</xr:ThisNode>", "", 1);
        }
        if slots.is_empty() || !only_ws.is_match(&non_type) {
            uniform = false;
            continue;
        }
        if let Some(tp) = tpl {
            if tp == t {
                return Some(slots);
            }
        }
        match &names {
            None => {
                names = Some(sig);
                common = Some(slots);
            }
            Some(n) if *n != sig => uniform = false,
            _ => {}
        }
    }
    if tpl.is_some() {
        return None;
    }
    if uniform {
        common
    } else {
        None
    }
}

pub fn generated_types(ctx: &Ctx, kind: &str, el: &Element, owner: Option<&str>, tpl: Option<&str>) -> Option<Vec<Generated>> {
    let adopted = belong_of(ctx, el) == "1";
    let synthesize = adopted && ctx.fresh_extension_import && matches!(kind, "Catalog" | "ChartOfAccounts" | "DefinedType" | "Enum" | "SettingsStorage");
    let uuid = attr(el, "uuid").unwrap_or("");
    if !is_uuid(uuid) || adopted && !synthesize && (kind != "InformationRegister" || tpl.is_none()) {
        return None;
    }
    let slots = generated_type_layouts(&ctx.fmt, kind, tpl)?;
    let ii = kid(Some(el), "InternalInfo");
    let supplied: HashMap<String, &Element> = kids(ii, "GeneratedType").into_iter().map(|g| (attr(g, "name").unwrap_or("").to_string(), g)).collect();
    if adopted && (if synthesize { !supplied.is_empty() } else { supplied.is_empty() }) {
        return None;
    }
    let object_name = t(kid(Some(el), "Properties"), "Name");
    Some(
        slots
            .iter()
            .map(|m| {
                let name = m[0].replace("{owner}", owner.unwrap_or("")).replace("{name}", &object_name);
                let explicit = supplied.get(&name).copied();
                let suffix = format!("{}{}:", if m[1].len() > 23 { "gen:" } else { "generated:" }, m[1]);
                let constant_key = kind == "Constant" && m[1] == "ValueKey";
                let own = |which: &str| -> String {
                    if adopted && !synthesize {
                        String::new()
                    } else if constant_key {
                        derived_id(uuid, &format!("{which}Id"))
                    } else {
                        derived_id(uuid, &format!("{suffix}{which}"))
                    }
                };
                let tid = t(explicit, "TypeId");
                let vid = t(explicit, "ValueId");
                Generated {
                    name,
                    type_path: m[2].clone(),
                    value_path: m[3].clone(),
                    ty: if tid.is_empty() { own("type") } else { tid },
                    value: if vid.is_empty() { own("value") } else { vid },
                }
            })
            .collect(),
    )
}

/// InternalInfo: the ids its template takes from cells go back to them (writeInternal).
pub fn write_internal(ctx: &mut Ctx, kind: &str, rec: &mut Rec, el: &Element, src: &str, owner: Option<&str>, where_: &str) {
    let rk = kind_rules(&ctx.fmt, kind, &rec.sig, "");
    let tpl: Option<String> = rk.as_ref().and_then(|rk| sget(rk, "internalGen").or(sget(rk, "internal")).map(str::to_string));
    let uuid = attr(el, "uuid").unwrap_or("").to_string();
    if let Some(tp) = &tpl {
        if let Some(gen) = generated_types(ctx, kind, el, owner, Some(tp)) {
            if !gen.is_empty() {
                if kind == "ExchangePlan" {
                    let mut node = t(kid(kid(Some(el), "InternalInfo"), "ThisNode"), "");
                    if node.is_empty() {
                        node = derived_id(&uuid, "this-node");
                    }
                    if !is_uuid(&node) || !set_at(&mut rec.root, ".1.11", B::from(node)) {
                        ctx.note(format!("{where_}: неверный идентификатор ThisNode"));
                    }
                }
                for g in gen {
                    if !is_uuid(&g.ty) || !is_uuid(&g.value) {
                        ctx.note(format!("{where_}: неверный идентификатор порождённого типа {}", g.name));
                    } else if !set_at(&mut rec.root, &g.type_path, B::from(g.ty)) || !set_at(&mut rec.root, &g.value_path, B::from(g.value)) {
                        ctx.note(format!("{where_}: нет ячейки для порождённого типа {}", g.name));
                    }
                }
                return;
            }
        }
    }
    let ii = kid(Some(el), "InternalInfo");
    if kind == "Configuration" && tpl.is_some() && is_uuid(&uuid) && kids(ii, "ContainedObject").is_empty() {
        let re = crate::re!(r"<xr:ClassId>(?:\{@([^}]+)\}|([0-9a-f-]{36}))</xr:ClassId>\s*<xr:ObjectId>\{@([^}]+)\}</xr:ObjectId>");
        let mut generated = false;
        for m in re.captures_iter(tpl.as_deref().unwrap()) {
            let class_id = match m.get(2) {
                Some(c) => c.as_str().to_string(),
                None => get_at(&rec.root, &m[1]).map(|v| tok(v).to_string()).unwrap_or_default(),
            };
            if !is_uuid(&class_id) {
                continue;
            }
            if !set_at(&mut rec.root, &m[3], B::from(derived_id(&uuid, &format!("c:{class_id}")))) {
                ctx.note(format!("{where_}: нет ячейки идентификатора раздела {class_id}"));
            }
            generated = true;
        }
        if generated {
            return;
        }
    }
    let Some(tpl) = tpl else { return };
    if ii.map_or(true, |i| i.children.is_empty()) || tpl == "-" || tpl == "<InternalInfo/>" {
        return;
    }
    let tl: Vec<String> = tpl.replace("{name}", &rec.name).replace("{owner}", owner.unwrap_or("")).split('\n').map(str::to_string).collect();
    let body: Vec<String> = src
        .strip_prefix('\u{feff}')
        .unwrap_or(src)
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).trim_start_matches([' ', '\t']).to_string())
        .collect();
    let Some(at) = body.iter().position(|l| l == "<InternalInfo>") else { return };
    let part = crate::re!(r"(\{@[^}]*\}|\{id\}|\{\?[^}]*\})");
    let uuid_src = "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}";
    for i in 0..tl.len().saturating_sub(1) {
        let Some(line) = body.get(at + i) else { break };
        let mut paths = Vec::new();
        let mut pat = String::from("^");
        let mut last = 0;
        for m in part.find_iter(&tl[i]) {
            pat.push_str(&regex::escape(&tl[i][last..m.start()]));
            let p = m.as_str();
            if let Some(x) = p.strip_prefix("{@") {
                paths.push(x.trim_end_matches('}').to_string());
                pat.push_str(&format!("({uuid_src})"));
            } else {
                pat.push_str(uuid_src);
            }
            last = m.end();
        }
        pat.push_str(&regex::escape(&tl[i][last..]));
        pat.push('$');
        let re = regex::Regex::new(&pat).unwrap();
        let Some(mm) = re.captures(line) else {
            ctx.note(format!("{where_}: InternalInfo не совпал со своим шаблоном в строке {}", i + 1));
            return;
        };
        for (j, p) in paths.iter().enumerate() {
            if !set_at(&mut rec.root, p, B::from(&mm[j + 1])) {
                ctx.note(format!("{where_}: нет ячейки {p} для InternalInfo"));
            }
        }
    }
}
