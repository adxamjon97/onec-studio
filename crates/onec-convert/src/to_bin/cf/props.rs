//! Properties back into cells (v8conv web/v8-cf-build.js writeProps, writePresence and INV).
//! The JS reads each value back with the export's converter to report losses; that check changes no
//! byte of the result (verified on the corpus), so it is left out here.
use super::ctx::Ctx;
use super::data::r;
use super::record::*;
use super::rules::*;
use super::tree::*;
use crate::to_bin::brace::{s, B};
use crate::to_bin::values::{attr, kid, kids, pattern, t};
use crate::tree::parse::Element;
use serde_json::Value;
use std::collections::HashMap;

fn handler_record(current: Option<&B>, id: &str, name: &str) -> Option<B> {
    let cur = current?.list()?;
    let offset = if tok(&cur[0]) == "1" && cur.len() == 6 {
        4
    } else if tok(&cur[0]) == "2" && cur.len() == 10 {
        6
    } else {
        return None;
    };
    let mut out = cur.clone();
    out[offset] = B::from(id);
    out[offset + 1] = s(name);
    Some(B::L(out))
}

/// A path of the owner's members as ids (fieldPath).
fn field_path(path: &str, ctx: &Ctx) -> Option<Vec<B>> {
    if path.starts_with('-') && is_digits(&path[1..]) {
        return Some(vec![B::L(vec![B::from(path)])]);
    }
    if path.contains(':') && !path.starts_with(':') && path.chars().all(|c| c.is_ascii_hexdigit() || c == ':' || c == '/' || c == '-') {
        return Some(path.split('/').map(|p| B::L(p.split(':').map(B::from).collect())).collect());
    }
    if path.starts_with("Constant.") && path.matches('.').count() == 1 {
        if let Some(id) = ctx.ids.get(path) {
            return Some(vec![B::L(vec![B::from("0"), B::from(id.as_str())])]);
        }
    }
    let prefix = format!("{}.", ctx.cur_full);
    let rest = path.strip_prefix(&prefix)?;
    let parts: Vec<&str> = rest.split('.').collect();
    if parts.len() % 2 == 1 {
        return None;
    }
    if parts.len() == 2 && parts[0] == "StandardAttribute" {
        let codes = r(&["bag", "codes", &ctx.cur_kind]).as_object()?;
        let code = codes.iter().find(|(_, v)| v.as_str() == Some(parts[1]))?.0;
        return Some(vec![key_value(code)]);
    }
    let mut ids = Vec::new();
    let mut j = 2;
    while j <= parts.len() {
        let id = ctx.ids.get(&format!("{}.{}", ctx.cur_full, parts[..j].join(".")))?;
        ids.push(B::L(vec![B::from("0"), B::from(id.as_str())]));
        j += 2;
    }
    Some(ids)
}

fn design_reference(ctx: &Ctx, name: &str) -> Option<(String, String)> {
    if name.is_empty() {
        return Some((NIL.into(), NIL.into()));
    }
    if let Some((a, b)) = name.split_once('.') {
        if is_uuid(a) && is_uuid(b) {
            return Some((a.into(), b.into()));
        }
    }
    let empty = name.ends_with(".EmptyRef");
    let object: Vec<&str> = name.split('.').take(2).collect();
    let type_name = format!("cfg:{}Ref.{}", object[0], object.get(1).unwrap_or(&""));
    let type_id = ctx.own_types.get(&type_name)?.clone();
    let value_id = if empty { NIL.to_string() } else { ctx.ids.get(name).cloned().or_else(|| ctx.predefined_ids.get(name).cloned())? };
    Some((type_id, value_id))
}

/// A typed value: {"U"} {"S","x"} {"B",1} {"N",5} {"D",…} {"#", design ref, {0, type, value}} (typedValue).
pub fn typed_value(el: Option<&Element>, ctx: &Ctx) -> Option<B> {
    let el = el?;
    let ty = attr(el, "xsi:type").unwrap_or("");
    let v = &el.text;
    if ty == "v8:TypeDescription" {
        let mut unknown = false;
        let p = pattern(Some(el), &ctx.own_types, &mut |_| unknown = true);
        return (!unknown).then(|| B::L(vec![s("#"), B::from(TYPE_DESCRIPTION), p]));
    }
    if ty == "v8:FixedArray" {
        let vs = kids(Some(el), "Value");
        let mut arr = vec![B::from(vs.len())];
        for x in vs {
            arr.push(typed_value(Some(x), ctx)?);
        }
        return Some(B::L(vec![s("#"), B::from(FIXED_ARRAY), B::L(arr)]));
    }
    if attr(el, "xsi:nil") == Some("true") {
        return Some(B::L(vec![s("U")]));
    }
    match ty {
        "xs:string" => Some(B::L(vec![s("S"), s(rec_text(v))])),
        "xs:boolean" => Some(B::L(vec![s("B"), B::from(if v.trim() == "true" { "1" } else { "0" })])),
        "xs:decimal" => Some(B::L(vec![s("N"), B::from(v.trim())])),
        "xs:dateTime" => Some(B::L(vec![s("D"), B::from(v.trim().replace(['-', 'T', ':'], ""))])),
        "ent:AccountType" => {
            let at = r(&["consts", "ACCOUNT_TYPE"]).as_object()?;
            let code = at.iter().find(|(_, x)| x.as_str() == Some(v.trim()))?.0;
            Some(B::L(vec![s("#"), B::from("872f7198-7083-4e3e-b57e-a2a9802c769e"), B::from(code.as_str())]))
        }
        "xr:DesignTimeRef" => {
            let (a, b) = design_reference(ctx, v.trim())?;
            Some(B::L(vec![s("#"), B::from(DESIGN_REF), B::L(vec![B::from("0"), B::from(a), B::from(b)])]))
        }
        _ => None,
    }
}

const DESIGN_REF: &str = "5c14e26f-099b-4d37-84a6-b433d87400da";
const FIXED_ARRAY: &str = "4500381b-db30-4a10-9db4-990038032acf";

fn shortcut(el: &Element) -> Option<B> {
    let v = el.text.trim();
    if v.is_empty() {
        return Some(B::L(vec![B::from("0"), B::from("0"), B::from("0")]));
    }
    let mut parts: Vec<&str> = v.split('+').collect();
    let mut key = parts.pop().unwrap_or("").to_string();
    if key.is_empty() && !parts.is_empty() {
        parts.pop();
        key = "+".into();
    }
    let mods: u32 = parts.iter().map(|p| match *p {
        "Shift" => 4,
        "Ctrl" => 8,
        "Alt" => 16,
        _ => 0,
    }).fold(0, |a, b| a | b);
    let code: Option<u32> = if key.len() == 1 && key.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
        Some(key.chars().next().unwrap() as u32)
    } else if let Some(n) = key.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=12).contains(n)) {
        Some(111 + n)
    } else {
        let table = [("Break", 3), ("BackSpace", 8), ("Tab", 9), ("Enter", 13), ("Pause", 19), ("Esc", 27), ("Space", 32), ("End", 35), ("Home", 36), ("Left", 37), ("Up", 38), ("Right", 39), ("Down", 40), ("Ins", 45), ("Del", 46), (",", 188), ("-", 189), (".", 190), ("`", 192)];
        table.iter().find(|(k, _)| *k == key).map(|(_, c)| *c)
    };
    code.map(|c| B::L(vec![B::from("0"), B::from(c.to_string()), B::from(mods.to_string())]))
}

/// A value for a rule's cell from the property's element (INV[conv]).
fn inv(conv: &str, el: &Element, ctx: &mut Ctx, where_: &str, current: Option<&B>, kind: &str) -> Option<B> {
    let text = el.text.trim().to_string();
    match conv {
        "str" => Some(s(rec_text(&el.text))),
        "lit" => Some(B::from(text)),
        "loc" => {
            let items = kids(Some(el), "item");
            let mut out = vec![B::from(items.len())];
            for i in items {
                let c = kid(Some(i), "content");
                out.push(s(t(Some(i), "lang")));
                out.push(s(rec_text(c.map(|c| c.text.as_str()).unwrap_or(""))));
            }
            Some(B::L(out))
        }
        "ref" => {
            if text.is_empty() {
                Some(B::from(NIL))
            } else if is_uuid(&text) {
                Some(B::from(text))
            } else {
                ctx.ids.get(&text).map(|x| B::from(x.as_str()))
            }
        }
        "compat" => {
            let re = crate::re!(r"^Version(\d+)_(\d+)_(\d+)$");
            let m = re.captures(&text)?;
            let n = m[1].parse::<u32>().ok()? * 10000 + m[2].parse::<u32>().ok()? * 100 + m[3].parse::<u32>().ok()?;
            Some(B::from(n.to_string()))
        }
        "event" => {
            let ev = r(&["consts", "SUBSCRIPTION_EVENTS", &text]).as_str()?;
            Some(s(format!("{text}_{ev}")))
        }
        "handler" => {
            let re = crate::re!(r"^(CommonModule\.[^.]+|[0-9a-f-]{36})\.([^.]+)$");
            let m = re.captures(&text)?;
            let id = ctx.ids.get(&m[1]).cloned().or_else(|| is_uuid(&m[1]).then(|| m[1].to_string()))?;
            handler_record(current, &id, &m[2])
        }
        "color" => {
            let fctx = form_ctx(ctx);
            crate::to_bin::form::props::color_cell(&text, &fctx)
        }
        "functionalities" => {
            use crate::from_bin::cf::conv::{MESSAGE_PERMISSION_CODES, MOBILE_FUNCTIONS};
            let mut uses: Vec<(u32, &str)> = Vec::new();
            let mut said: Vec<(u32, B)> = Vec::new();
            for f in kids(Some(el), "functionality") {
                let name = t(Some(f), "functionality");
                let code = MOBILE_FUNCTIONS.iter().find(|x| x.0 == name)?.1.parse().ok()?;
                uses.push((code, if t(Some(f), "use") == "true" { "1" } else { "0" }));
            }
            for m in kids(Some(el), "permissionMessage") {
                let name = t(Some(m), "permission");
                let code = MESSAGE_PERMISSION_CODES.iter().find(|x| x.0 == name)?.1.parse().ok()?;
                said.push((code, inv("loc", kid(Some(m), "description")?, ctx, where_, None, kind)?));
            }
            uses.sort_by_key(|x| x.0);
            said.sort_by_key(|x| x.0);
            let mut out = vec![B::from("2"), B::from(uses.len())];
            out.extend(uses.into_iter().map(|(c, u)| B::L(vec![B::from(c.to_string()), B::from(u)])));
            // the count of permission messages is always there: without it (no messages) ibcmd 8.3.25 and 8.5
            // refuse the cf, «Ошибка формата потока»
            out.push(B::from(said.len()));
            out.extend(said.into_iter().map(|(c, l)| B::L(vec![B::from(c.to_string()), l])));
            Some(B::L(out))
        }
        "shareTypes" => {
            let vs = kids(Some(el), "Value");
            let mut out = vec![B::from(vs.len())];
            for v in vs {
                let pv = t(Some(v), "processingVariant");
                out.push(B::L(vec![
                    s("#"),
                    B::from("f251d17e-94e0-4f9b-974e-d642cf9cb6e4"),
                    B::L(vec![B::from("0"), s(t(Some(v), "mime")), s(t(Some(v), "uti")), s(t(Some(v), "ext")), B::from(if pv.is_empty() { "0".to_string() } else { pv }), B::from(if t(Some(v), "isCustom") == "true" { "1" } else { "0" })]),
                ]));
            }
            Some(B::L(out))
        }
        "purposes" => {
            let vs = kids(Some(el), "Value");
            let mut out = vec![B::from(vs.len())];
            for (i, v) in vs.iter().enumerate() {
                let tv = v.text.trim();
                if attr(v, "xsi:nil") == Some("true") {
                    if kind == "Form" && i < 2 {
                        out.push(B::L(vec![s("#"), B::from("1708fdaa-cbce-4289-b373-07a5a74bee92"), B::from((i + 1).to_string())]));
                    } else {
                        out.push(B::L(vec![s("U")]));
                    }
                    continue;
                }
                let code = match tv {
                    "PlatformApplication" => "1",
                    "MobilePlatformApplication" => "2",
                    _ => "0",
                };
                out.push(B::L(vec![s("#"), B::from(PURPOSE), B::from(code)]));
            }
            Some(B::L(out))
        }
        "type" => {
            let mut notes = Vec::new();
            let p = pattern(Some(el), &ctx.own_types, &mut |m| notes.push(format!("{where_}: {m}")));
            ctx.notes.extend(notes);
            Some(p)
        }
        "picture" => {
            let rf = t(Some(el), "Ref");
            if let Some(B::T(cur)) = current {
                if is_uuid(cur) {
                    if rf.is_empty() {
                        return Some(B::from(NIL));
                    }
                    return rf.strip_prefix("CommonPicture.").and_then(|_| ctx.ids.get(&rf)).map(|x| B::from(x.as_str()));
                }
            }
            if rf.is_empty() && t(Some(el), "Abs").is_empty() {
                // no picture: the record keeps its empty cell
                return current.filter(|c| matches!(c, B::L(x) if x.first().map(tok) == Some("4"))).cloned();
            }
            // the picture cell of a form item (FB._.pictureCell); a picture file of its own is not read here
            let px = kid(Some(el), "TransparentPixel");
            let lt = if t(Some(el), "LoadTransparent") == "true" { "1" } else { "0" };
            let x = px.and_then(|p| p.attr("x")).unwrap_or("-1").to_string();
            let y = px.and_then(|p| p.attr("y")).unwrap_or("-1").to_string();
            if rf.is_empty() {
                ctx.note(format!("{where_}: нет файла картинки {}", t(Some(el), "Abs")));
                return None;
            }
            let reference: Option<Vec<B>> = if rf == "0" {
                Some(vec![B::from("0")])
            } else if let Some(n) = rf.strip_prefix("StdPicture.") {
                crate::to_bin::form::props::STD_PIC.get(n).map(|v| v.iter().map(B::from).collect())
            } else if let Some(id) = rf.strip_prefix("0:").filter(|i| i.len() == 36 && i.bytes().all(|b| b == b'-' || b.is_ascii_digit() || (b'a'..=b'f').contains(&b))) {
                Some(vec![B::from("0"), B::from(id)])
            } else if rf.starts_with("CommonPicture.") {
                ctx.ids.get(&rf).map(|id| vec![B::from("0"), B::from(id.as_str())])
            } else {
                None
            };
            let Some(reference) = reference else {
                ctx.note(format!("{where_}: картинка {rf}"));
                return None;
            };
            Some(B::L(vec![B::from("4"), B::from("1"), B::L(reference), s(""), B::from(x), B::from(y), B::from(lt), B::from("0"), s("")]))
        }
        "shortcut" => shortcut(el),
        "fill" | "value" => typed_value(Some(el), ctx),
        "params" => {
            let items = kids(Some(el), "item");
            let mut out = vec![B::from("0"), B::from(items.len())];
            for i in items {
                let v = typed_value(kid(Some(i), "value"), ctx)?;
                out.push(s(attr(i, "name").unwrap_or("")));
                out.push(v);
            }
            Some(B::L(out))
        }
        "links" | "linksStd" => {
            let ls = kids(Some(el), "Link");
            let head = match current {
                Some(B::L(c)) if c.first().map(|x| tok(x).len() == 4 && tok(x).starts_with("50") && is_digits(tok(x))).unwrap_or(false) => tok(&c[0]).to_string(),
                _ => "5006".into(),
            };
            let mut out = vec![B::from(head), B::from(ls.len())];
            for l in ls {
                let path = t(Some(l), "DataPath");
                let zero = !path.is_empty() && path.split('/').all(|p| p == "0");
                let ids = if zero { Some(path.split('/').map(|id| B::L(vec![B::from(id)])).collect()) } else { field_path(&path, ctx) };
                let ch = match t(Some(l), "ValueChange").as_str() {
                    "Clear" => "0",
                    "DontChange" => "1",
                    _ => return None,
                };
                let ids = ids.filter(|v: &Vec<B>| !v.is_empty())?;
                out.push(s(t(Some(l), "Name")));
                out.push(B::from(ids.len()));
                out.extend(ids);
                out.push(B::from(ch));
            }
            Some(B::L(out))
        }
        "linkType" => {
            if el.children.is_empty() && text.is_empty() {
                return Some(B::L(vec![B::from("3"), B::from("0"), B::from("0")]));
            }
            let path = t(Some(el), "DataPath");
            let ids = if path == "0" { Some(vec![B::L(vec![B::from("0")])]) } else { field_path(&path, ctx) };
            let item = t(Some(el), "LinkItem");
            let ids = ids.filter(|v| !v.is_empty())?;
            if !is_digits(&item) {
                return None;
            }
            let mut out = vec![B::from("3"), B::from(ids.len())];
            out.extend(ids);
            out.push(B::from(item));
            Some(B::L(out))
        }
        "mdrefs" | "mdrefsSorted" => {
            let items = kids(Some(el), "Item");
            let mut out = vec![B::from("0"), B::from(items.len())];
            for i in items {
                let name = i.text.trim();
                let id = ctx.ids.get(name).cloned().or_else(|| is_uuid(name).then(|| name.to_string()))?;
                out.push(B::L(vec![s("#"), B::from(MD_REF), B::L(vec![B::from("1"), B::from(id)])]));
            }
            Some(B::L(out))
        }
        "fields" => {
            let fields = kids(Some(el), "Field");
            let mut out = vec![B::from("0"), B::from(fields.len())];
            let prefix = format!("{}.StandardAttribute.", ctx.cur_full);
            let codes = r(&["bag", "codes", &ctx.cur_kind]).as_object().cloned().unwrap_or_default();
            let key_fields = el.local == "KeyFields";
            for f in fields {
                let name = f.text.trim();
                let target = if let Some(standard) = name.strip_prefix(&prefix) {
                    codes
                        .iter()
                        .find(|(k, v)| v.as_str() == Some(standard) && k.starts_with("{-") && k.ends_with('}'))
                        .map(|(k, _)| B::L(vec![B::from(&k[1..k.len() - 1])]))
                } else {
                    ctx.ids.get(name).map(|id| B::L(vec![B::from(if key_fields { "1" } else { "0" }), B::from(id.as_str())]))
                }?;
                out.push(B::L(vec![s("#"), B::from(if key_fields { MD_REF } else { "60ea359f-3a6e-48bb-8e71-d2a457572918" }), target]));
            }
            Some(B::L(out))
        }
        _ => None,
    }
}

fn standard_attribute_slot(rec: &Rec, rule: Option<&Value>) -> Option<String> {
    let rule = rule?;
    if sget(rule, "conv") != Some("stdattrs") {
        return None;
    }
    let p = sget(rule, "path")?.strip_suffix(".1")?;
    let cur = get_at(&rec.root, p)?.list()?;
    ((cur.len() == 1 && tok(&cur[0]) == "0") || (cur.len() == 2 && tok(&cur[0]) == "1")).then(|| p.to_string())
}

const MD_OBJECT_REF: &str = "157fa490-4ce9-11d4-9415-008048da11f9";
const OPTION_ITEM: &str = "3ea29ea5-66f6-4e3b-8595-d8940db766a2";
const COLOR_VALUE: &str = "9cd510c7-abfc-11d4-9434-004095e12fc7";
const FONT_VALUE: &str = "9cd510c8-abfc-11d4-9434-004095e12fc7";
const BORDER_VALUE: &str = "4d10ca00-111a-4d43-9c96-92cd773716de";

fn md_ref(id: &str) -> B {
    B::L(vec![s("#"), B::from(MD_OBJECT_REF), B::L(vec![B::from("1"), B::from(id)])])
}

/// Properties with their own layout (the reverse of from_bin prop.rs option_content, attribute_content,
/// service_packages, style_value): None — not such a property; Some(None) — not built.
fn special_property(ctx: &mut Ctx, kind: &str, tag: &str, p: &Element) -> Option<Option<Vec<(&'static str, B)>>> {
    let id_of = |ctx: &Ctx, n: &str| ctx.ids.get(n.trim()).cloned();
    Some(match (kind, tag) {
        ("FunctionalOption", "Content") => (|| {
            let objs = kids(Some(p), "Object");
            let mut v = vec![B::from("0"), B::from(objs.len())];
            for o in objs {
                let id = id_of(ctx, &o.text)?;
                v.push(B::L(vec![s("#"), B::from(OPTION_ITEM), B::L(vec![B::from("0"), md_ref(&id)])]));
            }
            Some(vec![(".1.3", B::L(v))])
        })(),
        ("CommonAttribute", "Content") => (|| {
            let items = kids(Some(p), "Item");
            let mut v = vec![B::from("3"), B::from(items.len())];
            for i in items {
                let id = id_of(ctx, &t(Some(i), "Metadata"))?;
                let usev = match t(Some(i), "Use").as_str() {
                    "Auto" => "0",
                    "Use" => "1",
                    "DontUse" => "2",
                    _ => return None,
                };
                let cond = t(Some(i), "ConditionalSeparation");
                let cond = if cond.is_empty() { crate::to_bin::values::NIL.to_string() } else { id_of(ctx, &cond)? };
                v.push(B::from(id));
                v.push(B::L(vec![B::from("2"), B::from(usev), B::from(cond)]));
            }
            Some(vec![(".1.2", B::L(v))])
        })(),
        ("WebService", "XDTOPackages") => (|| {
            let mut refs = Vec::new();
            let mut uris = Vec::new();
            for i in kids(Some(p), "Item") {
                let val = kid(Some(i), "Value")?;
                match attr(val, "xsi:type").unwrap_or("") {
                    "xr:MDObjectRef" => refs.push(md_ref(&id_of(ctx, &val.text)?)),
                    "xs:string" => uris.push(s(rec_text(&val.text))),
                    _ => return None,
                }
            }
            let mut a = vec![B::from("0"), B::from(refs.len())];
            a.extend(refs);
            let mut u = vec![B::from(uris.len())];
            u.extend(uris);
            Some(vec![(".1.3", B::L(a)), (".1.5", B::L(u))])
        })(),
        ("StyleItem", "Value") => (|| {
            let ty = attr(p, "xsi:type").unwrap_or("");
            if ty == "xs:string" {
                return Some(vec![(".1.2", B::L(vec![s("S"), s(rec_text(&p.text))]))]);
            }
            let fctx = form_ctx(ctx);
            let v = match ty {
                "v8ui:Color" => B::L(vec![s("#"), B::from(COLOR_VALUE), B::from("2"), crate::to_bin::form::props::color_cell(p.text.trim(), &fctx)?]),
                "v8ui:Font" => B::L(vec![s("#"), B::from(FONT_VALUE), B::from("1"), B::L(crate::to_bin::form::props::font_cell(p, &fctx)?), B::from("0")]),
                "v8ui:Border" => {
                    let style = match t(Some(p), "style").as_str() {
                        "WithoutBorder" => "0",
                        "Single" => "1",
                        "Embossed" => "2",
                        "Indented" => "3",
                        "Underline" => "4",
                        _ => return None,
                    };
                    let w = attr(p, "width").unwrap_or("0");
                    B::L(vec![s("#"), B::from(BORDER_VALUE), B::from("1"), B::L(vec![B::from("0"), B::from("0"), B::from("0"), B::from(style), B::from(w)])])
                }
                _ => return None,
            };
            Some(vec![(".1.2", v)])
        })(),
        _ => return None,
    })
}

/// A form context for the colors and fonts of metadata properties: style items and palette colors by name.
fn form_ctx<'a>(ctx: &'a Ctx) -> crate::to_bin::form::ctx::Ctx<'a> {
    let ids = &ctx.ids;
    let mut fo = crate::to_bin::form::ctx::Opts::default();
    fo.format = ctx.fmt.clone();
    fo.release = ctx.release;
    let ext = ctx.ext;
    fo.style_id = Some(Box::new(move |n: &str| ids.get(&format!("StyleItem.{n}")).cloned().or_else(|| if ext { super::build::base_style(n) } else { None })));
    fo.palette_id = Some(Box::new(move |n: &str| ids.get(&format!("PaletteColor.{n}")).cloned()));
    crate::to_bin::form::ctx::Ctx::new(fo)
}

/// `xs:string`, `v8:UUID`, `<T xmlns:d6p1="ns">d6p1:Name</T>` → {0, ns, name}.
fn xdto_type_value(line: &str, p: &Element) -> Option<B> {
    let text = p.text.trim();
    let (pfx, name) = text.split_once(':')?;
    let ns = match pfx {
        "xs" => "http://www.w3.org/2001/XMLSchema".to_string(),
        "v8" => "http://v8.1c.ru/8.1/data/core".to_string(),
        "mxl" if !line.contains("xmlns:mxl") => "http://v8.1c.ru/8.2/data/spreadsheet".to_string(),
        _ => {
            let re = regex::Regex::new(&format!(r#"xmlns:{}="([^"]*)""#, regex::escape(pfx))).ok()?;
            re.captures(line)?[1].replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
        }
    };
    Some(B::L(vec![B::from("0"), s(ns), s(rec_text(name))]))
}

const CHARACTERISTIC: &str = "fe839d42-d094-40ba-b903-75bccc21ba30";

/// A field of a characteristic: `-1`, `X.Y.StandardAttribute.Ref`, `X.Y.Dimension.Z`, `0:uuid` → {1, {..}, 0}.
fn characteristic_field(ctx: &Ctx, text: &str, owner: &str) -> Option<B> {
    let text = text.trim();
    let inner = if crate::re!(r"^-?\d+$").is_match(text) {
        vec![B::from(text)]
    } else if let Some(id) = text.strip_prefix("0:") {
        vec![B::from("0"), B::from(id)]
    } else if let Some(std) = text.strip_prefix(&format!("{owner}.StandardAttribute.")) {
        let kind = owner.split('.').enumerate().filter(|(i, _)| i % 2 == 0).map(|(_, x)| x).collect::<Vec<_>>().join("/");
        let codes = r(&["bag", "codes", &kind]).as_object()?;
        let code = codes.iter().find(|(_, v)| v.as_str() == Some(std)).map(|(k, _)| k.clone()).or_else(|| match std {
            "Ref" if kind.ends_with("/TabularSection") => Some("{-2}".into()),
            "LineNumber" => Some("{-2}".into()),
            _ => None,
        })?;
        return Some(B::L(vec![B::from("1"), key_value(&code), B::from("0")]));
    } else {
        vec![B::from("0"), B::from(ctx.ids.get(text)?.as_str())]
    };
    Some(B::L(vec![B::from("1"), B::L(inner), B::from("0")]))
}

/// Characteristics: {n, ({"#", CHARACTERISTIC, {4, {1, types}, {1, values}, fields×10}})×n} (the reverse of
/// from_bin prop.rs characteristics_xml).
fn characteristics(ctx: &mut Ctx, p: &Element) -> Option<B> {
    let items = kids(Some(p), "Characteristic");
    let mut out = vec![B::from(items.len())];
    for c in items {
        let types = kid(Some(c), "CharacteristicTypes")?;
        let vals = kid(Some(c), "CharacteristicValues")?;
        let tf = attr(types, "from").unwrap_or("").to_string();
        let vf = attr(vals, "from").unwrap_or("").to_string();
        let src = |n: &str| -> Option<B> {
            let id = if n.is_empty() { crate::to_bin::values::NIL.to_string() } else { ctx.ids.get(n).cloned().or_else(|| is_uuid(n).then(|| n.to_string()))? };
            Some(B::L(vec![B::from("1"), B::from(id)]))
        };
        let f = |el: &Element, name: &str, owner: &str| -> Option<B> { characteristic_field(ctx, &t(Some(el), name), owner) };
        let filter_value = kid(Some(types), "TypesFilterValue");
        let fv = match filter_value {
            Some(v) if attr(v, "xsi:nil") != Some("true") => typed_value(Some(v), ctx)?,
            _ => B::L(vec![s("U")]),
        };
        let body = vec![
            B::from("4"),
            src(&tf)?,
            src(&vf)?,
            f(vals, "ObjectField", &vf)?,
            f(vals, "TypeField", &vf)?,
            f(vals, "ValueField", &vf)?,
            f(types, "TypesFilterField", &tf)?,
            fv,
            f(types, "KeyField", &tf)?,
            f(types, "DataPathField", &tf)?,
            f(types, "MultipleValuesUseField", &tf)?,
            f(vals, "MultipleValuesKeyField", &vf)?,
            f(vals, "MultipleValuesOrderField", &vf)?,
        ];
        out.push(B::L(vec![s("#"), B::from(CHARACTERISTIC), B::L(body)]));
    }
    Some(B::L(out))
}

const STDATTR_CLASS: &str = "510405d3-2a0c-4fea-960a-7fee59b32f9b";
/// The type of a `{"#", type, value}` property of a standard attribute by its converter.
fn stdattr_type(conv: &str) -> Option<&'static str> {
    Some(match conv {
        "loc@2" => "87024738-fc2a-4436-ada1-df79d395c424",
        "linkType@2" => "9ad557b1-249e-48dc-824b-3e149ecf10a6",
        "links@2" => "b76a58b9-2a56-4e46-bb31-8e04ad9f31ae",
        "params@2" => "f2eaae14-91a7-47b9-9d69-097877f41580",
        _ => return None,
    })
}
const CHOICE_FORM: &str = "157fa490-4ce9-11d4-9415-008048da11f9";

/// A property of a standard attribute as one line of XML (the key of the rules' maps).
fn stdattr_line(block: &str, tag: &str) -> Option<String> {
    let start = block.find(&format!("<{tag}"))?;
    let rest = &block[start..];
    let after = &rest[tag.len() + 1..];
    if !after.starts_with(|c: char| c == ' ' || c == '>' || c == '/') {
        return None;
    }
    let gt = rest.find('>')?;
    if rest[..gt].ends_with('/') {
        return Some(rest[..=gt].to_string());
    }
    let close = format!("</{tag}>");
    let end = rest.find(&close)? + close.len();
    Some(rest[..end].to_string())
}

/// StandardAttributes: {1, n, ({code}, class, {14, 25, (property, value)×25})×n} (the reverse of
/// from_bin conv::stdattrs).
fn standard_attributes(ctx: &mut Ctx, kind: &str, el: &Element, raw: &str, where_: &str) -> Option<B> {
    let bag = r(&["bag"]);
    let props = bag["props"].as_object()?;
    let codes = bag["codes"].get(kind).and_then(Value::as_object);
    let attrs = kids(Some(el), "StandardAttribute");
    let blocks: Vec<&str> = raw.split("<xr:StandardAttribute ").skip(1).collect();
    let mut out = vec![B::from("1"), B::from(attrs.len())];
    let mut sorted: Vec<(&String, &Value)> = props.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    for (i, a) in attrs.iter().enumerate() {
        let name = attr(a, "name").unwrap_or("");
        let Some(code) = codes.and_then(|c| c.iter().find(|(_, v)| v.as_str() == Some(name)).map(|(k, _)| k.clone())) else {
            ctx.note(format!("{where_}: стандартный реквизит {name} не собирается"));
            return None;
        };
        let block = blocks.get(i).copied().unwrap_or("");
        let mut bag_items = vec![B::from("14"), B::from(sorted.len())];
        for (u, rule) in &sorted {
            let tag = rule["tag"].as_str().unwrap_or("");
            let local = tag.trim_start_matches("xr:");
            let conv = rule["conv"].as_str().unwrap_or("");
            let line = stdattr_line(block, tag).or_else(|| crate::from_bin::cf::conv::stdattr_default_line(tag).map(str::to_string));
            let child = kid(Some(a), local);
            let v = stdattr_value(ctx, rule, conv, tag, line.as_deref().unwrap_or(""), child);
            let Some(v) = v else {
                ctx.note(format!("{where_}: стандартный реквизит {name}: {tag} не собирается ({})", line.unwrap_or_default()));
                return None;
            };
            bag_items.push(B::from(u.as_str()));
            bag_items.push(v);
        }
        out.push(key_value(&code));
        out.push(B::from(STDATTR_CLASS));
        out.push(B::L(bag_items));
    }
    Some(B::L(out))
}

fn stdattr_value(ctx: &mut Ctx, rule: &Value, conv: &str, tag: &str, line: &str, child: Option<&Element>) -> Option<B> {
    if let Some(k) = map_key(rule, line) {
        return Some(key_value(&k));
    }
    let text = child.map(|c| c.text.trim().to_string()).unwrap_or_default();
    let nil = child.is_some_and(|c| attr(c, "xsi:nil") == Some("true"));
    match conv {
        "map" => {
            if line.ends_with("/>") && !line.contains(' ') {
                return Some(B::L(vec![s("S"), s("")]));
            }
            if tag == "xr:ChoiceForm" {
                let id = ctx.ids.get(&text)?.clone();
                return Some(B::L(vec![s("#"), B::from(CHOICE_FORM), B::L(vec![B::from("1"), B::from(id)])]));
            }
            match text.as_str() {
                "true" => Some(B::L(vec![s("B"), B::from("1")])),
                "false" => Some(B::L(vec![s("B"), B::from("0")])),
                _ => Some(B::L(vec![s("S"), s(rec_text(&child?.text))])),
            }
        }
        "value" => {
            if nil || child.is_none() {
                return Some(B::L(vec![s("U")]));
            }
            typed_value(child, ctx)
        }
        _ => {
            let base = conv.trim_end_matches("@2");
            let v = match child {
                Some(c) => inv(base, c, ctx, "", None, ""),
                None => inv(base, &crate::tree::parse::parse(&format!("<{0} xmlns:xr=\"x\"/>", tag)).ok()?, ctx, "", None, ""),
            }?;
            match stdattr_type(conv) {
                Some(ty) => Some(B::L(vec![s("#"), B::from(ty), v])),
                None => Some(v),
            }
        }
    }
}

/// The defaults the platform writes for properties the XML leaves out (cfObjectDefaults), as XML elements.
fn cf_object_defaults(ctx: &Ctx, kind: &str, props: Option<&Element>, rules: &serde_json::Map<String, Value>) -> Vec<String> {
    let defs = r(&["consts", "CF_OBJECT_DEFAULTS"]);
    let Some(kd) = defs.get(kind).and_then(Value::as_object) else { return vec![] };
    let mut values: Vec<(String, String)> = if kind == "Configuration" && ctx.ext {
        let c = r(&["consts", "CF_COMPATIBILITY_DEFAULT", &ctx.profile]).as_str().unwrap_or("").to_string();
        vec![("ConfigurationExtensionCompatibilityMode".into(), c)]
    } else {
        kd.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()
    };
    if let Some(fields) = r(&["consts", "CF_DEFAULT_INPUT_FIELDS", kind]).as_array() {
        if kid(props, "InputByString").is_none() {
            let prefix = format!("{kind}.{}.StandardAttribute.", crate::to_bin::form::lists::escape_xml(&t(props, "Name"), false));
            let v: String = fields.iter().filter_map(Value::as_str).map(|n| format!("<xr:Field>{prefix}{n}</xr:Field>")).collect();
            values.push(("InputByString".into(), v));
        }
    }
    let mut out: Vec<String> = values
        .into_iter()
        .filter(|(tag, _)| rules.contains_key(tag) && kid(props, tag).is_none())
        .map(|(tag, v)| if v.is_empty() { format!("<{tag}/>") } else { format!("<{tag}>{v}</{tag}>") })
        .collect();
    if matches!(kind, "Catalog/Attribute" | "InformationRegister/Attribute" | "InformationRegister/Dimension" | "InformationRegister/Resource")
        && rules.contains_key("FillValue")
        && kid(props, "FillValue").is_none()
    {
        let d = kid(props, "Type");
        let allows = d.is_none() || kids(d, "Type").iter().any(|x| x.text.trim() == "xs:string");
        out.push(if allows { "<FillValue xsi:type=\"xs:string\"/>".into() } else { "<FillValue xsi:nil=\"true\"/>".into() });
    }
    if kind == "StyleItem" && rules.contains_key("Value") && kid(props, "Value").is_none() {
        let ty = if kid(props, "Type").is_some() { t(props, "Type") } else { kd.get("Type").and_then(Value::as_str).unwrap_or("").to_string() };
        if let Some(x) = r(&["consts", "CF_STYLE_VALUE_DEFAULTS", &ty]).as_str() {
            out.push(x.to_string());
        }
    }
    out
}

/// One property element: from the descriptor, or a default made from XML text.
enum P<'e> {
    El(&'e Element),
    Own(Element),
}
impl P<'_> {
    fn el(&self) -> &Element {
        match self {
            P::El(e) => e,
            P::Own(e) => e,
        }
    }
}

fn parse_default(xml: &str) -> Option<Element> {
    // the defaults name xsi and xr prefixes: declare them for the parser
    let wrapped = format!(
        "<Properties xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:app=\"http://v8.1c.ru/8.2/managed-application/core\">{xml}</Properties>"
    );
    crate::tree::parse::parse(&wrapped).ok()?.children.into_iter().next()
}

/// The properties of the XML into the record's cells (writeProps).
pub fn write_props(ctx: &mut Ctx, kind: &str, rec: &mut Rec, el: &Element, src: &str, where_: &str) {
    write_props_of(ctx, kind, rec, el, src, where_);
    if ctx.fmt == "83" && !ctx.ext && kind != "Configuration" {
        older_record(ctx, kind, rec, el);
    }
}

/// An 8.3 export without the last properties of a record was made from its older version: the same
/// cells without the tail, the version number lower by as many cells (37/51 → 34/47).
fn older_record(ctx: &Ctx, kind: &str, rec: &mut Rec, el: &Element) {
    let Some(rk) = kind_rules(&ctx.fmt, kind, &rec.sig, "") else { return };
    let tags: std::collections::HashSet<&str> = kid(Some(el), "Properties").map(|p| p.children.iter().map(|c| c.local.as_str()).collect()).unwrap_or_default();
    if tags.is_empty() {
        return;
    }
    // per list: index → (the property, written in the export)
    let belong = belong_of(ctx, el);
    let props_el = kid(Some(el), "Properties");
    let mut lists: HashMap<String, Vec<(usize, bool, bool)>> = HashMap::new();
    for (name, rule) in props(&rk) {
        let Some(path) = sget(rule, "path").filter(|p| p.starts_with('.') && p[1..].split('.').all(|x| x.parse::<usize>().is_ok())) else { continue };
        let by_belong = rule.get("presence").is_some_and(|pr| sget(pr, "path") == Some("@belong") && sarr(pr.get("present")).iter().any(|x| x == belong));
        let conditional = rule.get("presence").is_some() && !by_belong || sget(rule, "conv") == Some("const");
        // the export writes this default for a record without the cell
        if let Some(d) = sget(rule, "signatureDefault") {
            let got = kid(props_el, name).map(|k| format!("<{name}>{}</{name}>", k.text.trim()));
            if got.as_deref() == Some(d) {
                let idx = cell_path(path);
                for depth in 1..idx.len() + 1 {
                    let parent: String = idx[..depth - 1].iter().map(|i| format!(".{i}")).collect();
                    lists.entry(parent).or_default().push((idx[depth - 1], false, false));
                }
                continue;
            }
        }
        let idx = cell_path(path);
        // the property's cell in every list on its way
        for depth in 1..idx.len() + 1 {
            let parent: String = idx[..depth - 1].iter().map(|i| format!(".{i}")).collect();
            lists.entry(parent).or_default().push((idx[depth - 1], tags.contains(name.as_str()), conditional));
        }
    }
    for (parent, cells) in lists {
        let Some(B::L(l)) = get_at_mut(&mut rec.root, &parent) else { continue };
        if parent.is_empty() || !is_digits(tok(&l[0])) {
            continue;
        }
        // the first cell from which every property is missing in the export
        let mut start = l.len();
        let mut sorted: Vec<usize> = cells.iter().map(|c| c.0).collect();
        sorted.sort();
        sorted.dedup();
        for &i in sorted.iter().rev() {
            let at: Vec<&(usize, bool, bool)> = cells.iter().filter(|c| c.0 == i).collect();
            if at.iter().any(|c| c.1 || c.2) {
                break;
            }
            start = i;
        }
        let Ok(v) = tok(&l[0]).parse::<usize>() else { continue };
        // not against a learned shape of that version with another number of cells: a Catalog 56 has
        // the 61 cells of a 57, and a 56 with 60 cells breaks «config apply» of 8.3.25
        let known = |v: usize, n: usize| {
            let segs: Vec<String> = super::data::SK
                .get(&ctx.fmt)
                .and_then(|f| f.get(kind))
                .and_then(Value::as_object)
                .map(|m| m.keys().flat_map(|k| k.split_once('|').map_or(k.as_str(), |x| x.1).split('>').map(str::to_string).collect::<Vec<_>>()).collect())
                .unwrap_or_default();
            let same_version: Vec<&String> = segs.iter().filter(|s| s.split('/').next() == Some(v.to_string().as_str())).collect();
            same_version.is_empty() || same_version.iter().any(|s| **s == format!("{v}/{n}"))
        };
        if start < l.len() && start >= 2 && v >= l.len() - start && known(v - (l.len() - start), start) {
            let v = v - (l.len() - start);
            l.truncate(start);
            l[0] = B::from(v.to_string().as_str());
        }
    }
}

fn write_props_of(ctx: &mut Ctx, kind: &str, rec: &mut Rec, el: &Element, src: &str, where_: &str) {
    let variant = match kind {
        "Configuration" => {
            if ctx.ext {
                "cfe"
            } else {
                "cf"
            }
        }
        "Report" => ctx.profile.as_str(),
        _ => "",
    }
    .to_string();
    let Some(rk) = kind_rules(&ctx.fmt, kind, &rec.sig, &variant) else {
        ctx.note(format!("{where_}: нет правил формы записи {}", rec.sig));
        return;
    };
    let rp = props(&rk).clone();
    let explicit = kid(Some(el), "Properties");
    let mut lines = prop_lines(src);
    rec.kind = kind.to_string();
    let belong = belong_of(ctx, el);
    if kind == "Configuration" || belong == "0" {
        let mut optional = vec!["Synonym", "Comment"];
        if kind == "Configuration" {
            optional.extend(["NamePrefix", "Version", "Vendor", "Copyright", "BriefInformation", "DetailedInformation", "VendorInformationAddress", "ConfigurationInformationAddress"]);
        }
        for tag in optional {
            if kid(explicit, tag).is_some() {
                continue;
            }
            let Some(rule) = rp.get(tag) else { continue };
            let Some(path) = sget(rule, "path").filter(|p| p.starts_with('.')) else { continue };
            let cur = get_at(&rec.root, path).cloned();
            match (sget(rule, "conv"), cur) {
                (Some("str"), Some(B::S(_))) => {
                    set_at(&mut rec.root, path, s(""));
                }
                (Some("loc"), Some(B::L(_))) => {
                    set_at(&mut rec.root, path, B::L(vec![B::from("0")]));
                }
                _ => {}
            }
        }
    }
    if kind == "Configuration" {
        for (tag, rule) in &rp {
            if let Some(omit) = rule.get("omitCell").and_then(Value::as_str) {
                if kid(explicit, tag).is_none() {
                    set_at(&mut rec.root, sget(rule, "path").unwrap_or(""), B::from(omit));
                }
            }
        }
        if kid(explicit, "DefaultLanguage").is_none() {
            if let Some(lang) = rp.get("DefaultLanguage").filter(|r| sget(r, "conv") == Some("ref")) {
                let v = ctx.default_extension_language.clone().unwrap_or_else(|| NIL.into());
                set_at(&mut rec.root, sget(lang, "path").unwrap_or(""), B::from(v));
            }
        }
        if kid(explicit, "DefaultRoles").is_none() {
            if let Some(roles) = rp.get("DefaultRoles").filter(|r| sget(r, "conv") == Some("mdrefs")) {
                set_at(&mut rec.root, sget(roles, "path").unwrap_or(""), B::L(vec![B::from("0"), B::from("0")]));
            }
        }
    }
    if kind == "XDTOPackage" && belong == "1" && kid(explicit, "Namespace").is_none() {
        if let Some(ns) = rp.get("Namespace").filter(|r| sget(r, "conv") == Some("str")) {
            let v = r(&["consts", "CF_OBJECT_DEFAULTS", "XDTOPackage", "Namespace"]).as_str().unwrap_or("");
            set_at(&mut rec.root, sget(ns, "path").unwrap_or(""), s(v));
        }
    }
    if kind == "FunctionalOption" && belong == "1" && kid(explicit, "Location").is_none() {
        if let Some(l) = rp.get("Location").filter(|r| sget(r, "conv") == Some("ref")) {
            set_at(&mut rec.root, sget(l, "path").unwrap_or(""), B::from(NIL));
        }
    }
    if ctx.fresh_extension_import && belong == "1" && kind.ends_with("/Command") && rec.sig.ends_with(">9/13") && kid(explicit, "Group").is_none() {
        if let Some(p) = rp.get("Group").and_then(|g| sget(g, "path")) {
            set_at(&mut rec.root, p, B::from(NIL));
        }
    }
    if belong == "0" {
        if let Some(req) = r(&["consts", "CF_REQUIRED_OBJECT_PROPERTIES", kind]).as_array() {
            for tag in req.iter().filter_map(Value::as_str) {
                let prop = kid(explicit, tag);
                let Some(rule) = rp.get(tag) else { continue };
                let conv = sget(rule, "conv").unwrap_or("");
                if prop.map_or(false, |p| !p.text.trim().is_empty() || conv == "type" && !p.children.is_empty()) {
                    continue;
                }
                ctx.note(format!("{where_}: не задано обязательное свойство {tag}"));
                let path = sget(rule, "path").unwrap_or("");
                let value = match conv {
                    "handler" => handler_record(get_at(&rec.root, path), NIL, ""),
                    "type" => Some(B::L(vec![s("Pattern")])),
                    "map" | "ref" => Some(B::from(NIL)),
                    _ => Some(s("")),
                };
                if let Some(v) = value {
                    set_at(&mut rec.root, path, v);
                }
            }
        }
    }
    // the property list: the descriptor's, then the defaults the platform completes
    let mut plist: Vec<P> = explicit.map(|p| p.children.iter().map(P::El).collect()).unwrap_or_default();
    if belong == "0" || kind == "Configuration" {
        if explicit.is_some() {
            let defaults = cf_object_defaults(ctx, kind, explicit, &rp);
            if !defaults.is_empty() {
                let text = format!("<Properties>\n{}\n</Properties>", defaults.iter().map(|d| format!("\t{d}")).collect::<Vec<_>>().join("\n"));
                lines.extend(prop_lines(&text));
                for d in defaults {
                    if let Some(e) = parse_default(&d) {
                        plist.push(P::Own(e));
                    }
                }
            }
        }
    }
    let has_prop = |plist: &Vec<P>, tag: &str| plist.iter().any(|p| p.el().local == tag);
    if kind.ends_with("/TabularSection") && belong == "0" && kid(explicit, "LineNumberLength").is_none() {
        if let Some(ln) = rp.get("LineNumberLength") {
            let rc = ctx.row_number_compatibility;
            let dl = if rc > 0 && rc < 80327 { "5" } else { "9" };
            let dline = format!("<LineNumberLength>{dl}</LineNumberLength>");
            let path = sget(ln, "path").unwrap_or("");
            if sget(ln, "conv") == Some("lit") && path.starts_with('.') {
                if set_at(&mut rec.root, path, B::from(dl)) {
                    lines.insert("LineNumberLength".into(), dline);
                } else {
                    ctx.note(format!("{where_}: нет ячейки default LineNumberLength"));
                }
            } else if sget(ln, "conv") == Some("const") && sget(ln, "value") == Some(dline.as_str()) {
                lines.insert("LineNumberLength".into(), dline);
            }
        }
    }
    let attrs_rule = rp.get("StandardAttributes");
    if (!ctx.ext || belong == "0") && kid(explicit, "StandardAttributes").is_none() {
        if let Some(p) = standard_attribute_slot(rec, attrs_rule) {
            set_at(&mut rec.root, &p, B::L(vec![B::from("0")]));
        }
    }
    if let Some(sp) = r(&["consts", "STANDARD_TABULAR_SLOT", kind, &rec.sig]).as_str() {
        if belong == "0" && kid(explicit, "StandardTabularSections").is_none() {
            if let Some(B::L(slot)) = get_at(&rec.root, sp) {
                if (slot.len() == 1 && tok(&slot[0]) == "0") || (slot.len() == 2 && tok(&slot[0]) == "1") {
                    set_at(&mut rec.root, sp, B::L(vec![B::from("0")]));
                }
            }
        }
    }
    for pe in &plist {
        let p = pe.el();
        let tag = p.name.as_str();
        let rule = rp.get(tag);
        if tag == "ObjectBelonging" || tag == "ExtendedConfigurationObject" || ctx.ext && ctx.profile == "854" && tag == "ActionOnConfigurationObjectMissing"
            // the root's 8.5.4 cells (77-79) are written by build::extension_policy_854
            || ctx.ext && ctx.profile == "854" && kind == "Configuration" && matches!(tag, "DefaultExtensionPropertyCheckAction" | "TypeReductionByConfigurationExtensionMode" | "ActionOnExtendedConfigurationObjectsMissing") {
            continue;
        }
        if tag == "ActionOnConfigurationExtensionChangeError" && ctx.profile == "854" && belong == "1" && matches!(kind, "Form" | "CommonForm" | "Template" | "CommonTemplate") {
            // a form's is written with its descriptor below (write_extension_change_action)
            if !matches!(kind, "Form" | "CommonForm") {
                ctx.note(format!("{where_}: {tag} пока не собирается"));
            }
            continue;
        }
        if attr(p, "xsi:type") == Some("xr:ExtendedProperty") {
            let typed = extended_type_property(kind, tag).is_some() && rule.map_or(false, |r| sget(r, "conv") == Some("type"));
            let checks: Vec<&Element> = p.children.iter().filter(|v| matches!(v.local.as_str(), "CheckValue" | "AutoCheckValue" | "ManualCheckValue")).collect();
            let new_check = checks.iter().find(|v| v.local != "CheckValue").copied();
            let notifications = kids(Some(p), "NotifyValue");
            if new_check.is_some() || !notifications.is_empty() {
                // the multi-state forms of a checked type are not written yet
                ctx.note(format!("{where_}: не собирается {tag} (проверка/уведомление)"));
            }
            if typed {
                let rule = rule.unwrap();
                let check_el = kid(Some(p), "CheckValue").or(new_check).or(notifications.first().copied());
                let path = sget(rule, "path").unwrap_or("").to_string();
                if let Some(c) = check_el {
                    let mut notes = Vec::new();
                    let v = pattern(Some(c), &ctx.own_types, &mut |m| notes.push(format!("{where_}: {m}")));
                    ctx.notes.extend(notes);
                    set_at(&mut rec.root, &path, v);
                    continue;
                }
                set_at(&mut rec.root, &path, B::L(vec![s("Pattern")]));
            }
            continue;
        }
        if !ctx.ext && (tag == "FormType" || tag == "Comment" || tag == "IncludeHelpInContents") && (kind == "Form" || kind == "CommonForm") {
            // configuration forms: not built yet
        }
        if let Some(sets) = special_property(ctx, kind, tag, p) {
            match sets {
                Some(sets) => {
                    for (path, v) in sets {
                        if !set_at(&mut rec.root, path, v) {
                            ctx.note(format!("{where_}: нет ячейки {path} для {tag}"));
                        }
                    }
                }
                None => ctx.note(format!("{where_}: свойство {tag} не собирается")),
            }
            continue;
        }
        if p.local == "Characteristics" && !p.children.is_empty() {
            let path = rule.and_then(|r| sget(r, "path")).and_then(|x| x.strip_suffix(".0")).map(str::to_string);
            match (path, characteristics(ctx, p)) {
                (Some(path), Some(v)) => {
                    if !set_at(&mut rec.root, &path, v) {
                        ctx.note(format!("{where_}: нет ячейки {path} для {tag}"));
                    }
                }
                _ => ctx.note(format!("{where_}: {tag} не собирается")),
            }
            continue;
        }
        let Some(rule) = rule.filter(|r| !(r.get("extensionOnly").and_then(Value::as_bool).unwrap_or(false) && !ctx.ext)) else {
            ctx.note(format!("{where_}: нет правила свойства {tag}"));
            continue;
        };
        let conv = sget(rule, "conv").unwrap_or("");
        if conv == "const" || conv == "unknown" {
            if conv == "unknown" && kind == "Configuration" && tag == "DefaultRoles" && kid(explicit, tag).is_some() {
                ctx.note(format!("{where_}: форма записи не сохраняет заданное значение {tag}"));
            }
            continue;
        }
        let want = lines.get(tag).cloned().unwrap_or_default();
        let mut target = sget(rule, "path").unwrap_or("").to_string();
        if (tag == "XDTOValueType" || tag == "XDTOReturningValueType") && target.starts_with('.') && map_key(rule, &want).is_none() {
            if let Some(v) = xdto_type_value(&want, p) {
                if !set_at(&mut rec.root, &target, v) {
                    ctx.note(format!("{where_}: нет ячейки {target} для {tag}"));
                }
                continue;
            }
        }
        if conv == "stdattrs" {
            let slot = target.strip_suffix(".1").unwrap_or(&target).to_string();
            match standard_attributes(ctx, kind, p, &want, where_) {
                Some(v) => {
                    if !set_at(&mut rec.root, &slot, B::L(vec![B::from("1"), v])) {
                        ctx.note(format!("{where_}: нет ячейки {slot} для {tag}"));
                    }
                }
                None => ctx.note(format!("{where_}: {tag} не собирается")),
            }
            continue;
        }
        let v: Option<B> = if conv == "map" {
            let over = rule.get("over");
            let mut k = over.and_then(|o| map_key(o, &want));
            if k.is_some() {
                target = over.and_then(|o| sget(o, "path")).unwrap_or("").to_string();
            } else {
                k = map_key(rule, &want);
                if let (Some(kk), Some(o)) = (&k, over) {
                    let op = sget(o, "path").unwrap_or("");
                    if get_at(&rec.root, op).is_some() {
                        set_at(&mut rec.root, op, key_value(kk));
                    }
                }
            }
            match k {
                Some(k) => Some(key_value(&k)),
                None => {
                    if rule.get("map").and_then(|m| m.get("@ref")).is_some() {
                        ctx.ids.get(p.text.trim()).map(|x| B::from(x.as_str()))
                    } else {
                        None
                    }
                }
            }
        } else {
            let cur = if target.starts_with('.') { get_at(&rec.root, &target).cloned() } else { None };
            inv(conv, p, ctx, where_, cur.as_ref(), kind)
        };
        let Some(v) = v else {
            ctx.note(format!("{where_}: свойство {tag} ({conv}) не собирается"));
            continue;
        };
        if target.starts_with('@') {
            ctx.note(format!("{where_}: свойство {tag} в {target}"));
            continue;
        }
        if !set_at(&mut rec.root, &target, v) {
            ctx.note(format!("{where_}: нет ячейки {target} для {tag}"));
        }
        let _ = has_prop;
    }
    write_presence(ctx, &rk, rec, &lines, where_);
    let props_el = explicit;
    if ctx.fresh_extension_import && belong == "1" && kind.ends_with("/Command") && rec.sig.ends_with(">9/13") {
        let mut states: Vec<Option<String>> = props_el
            .map(|p| p.children.iter().filter_map(|c| rp.get(&c.name).and_then(|r| r.get("presence")).and_then(|pr| sget(pr, "path")).and_then(|x| x.strip_prefix("@ps:")).map(|x| Some(x.to_string()))).collect())
            .unwrap_or_default();
        if ctx.profile == "854" {
            states.retain(|x| x.as_deref() != Some(EXTENDED));
            states.insert(0, Some(EXTENDED.into()));
        }
        let pairs = nb_pairs(rec.nb());
        order_states(rec.nb_mut(), &pairs, &states);
    }
    if kind == "Catalog" && ctx.fresh_extension_import && belong == "1" {
        order_imported_catalog_states(ctx, rec, el, &rk);
    }
    if kind == "AccumulationRegister" && ctx.fresh_extension_import && belong == "1" {
        if let Some(rt) = rp.get("RegisterType").and_then(|r| r.get("presence")).and_then(|p| sget(p, "path")).and_then(|x| x.strip_prefix("@ps:")) {
            let names = pstate_names("AccumulationRegister");
            let manager = names.iter().find(|(_, n)| n == "ManagerModule").map(|(i, _)| i.clone());
            let record_set = names.iter().find(|(_, n)| n == "RecordSetModule").map(|(i, _)| i.clone());
            let states = nb_pairs(rec.nb());
            let bound = states.iter().any(|p| tok(&p.0) == EXTENDED);
            let declared_manager = kids(kid(Some(el), "InternalInfo"), "PropertyState").iter().any(|s| t(Some(s), "Property") == "ManagerModule");
            let order: Vec<Option<String>> = if bound && ctx.profile != "854" {
                vec![manager, Some(EXTENDED.into()), Some(rt.into()), record_set]
            } else if declared_manager {
                vec![Some(EXTENDED.into()), Some(rt.into()), manager, record_set]
            } else {
                vec![Some(EXTENDED.into()), Some(rt.into()), record_set, manager]
            };
            order_states(rec.nb_mut(), &states, &order);
        }
    }
    if kind == "EventSubscription" && ctx.fresh_extension_import {
        if let Some(path) = rp.get("Source").and_then(|r| sget(r, "path")) {
            if let Some(B::L(src)) = get_at(&rec.root, path).cloned() {
                if src.first().and_then(str_of) == Some("Pattern") {
                    let mut types: Vec<B> = src[1..].to_vec();
                    if types.iter().all(|e| matches!(e, B::L(x) if x.len() == 2 && str_of(&x[0]) == Some("#") && is_uuid(tok(&x[1])))) {
                        types.sort_by(|a, b| tok(&a.list().unwrap()[1]).cmp(tok(&b.list().unwrap()[1])));
                        let mut v = vec![src[0].clone()];
                        v.extend(types);
                        set_at(&mut rec.root, path, B::L(v));
                    }
                }
            }
        }
    }
    if ctx.import_extension_xml && ctx.fmt == "85" && tok(&rec.nb()[5]) == "1" && (kind == "Form" || kind == "CommonForm") {
        if ctx.profile == "85" {
            if let Some(p) = form_descriptor_body_path(rec) {
                upgrade_form_body(&mut rec.root, &p);
            }
        } else {
            let action = kid(props_el, "ActionOnConfigurationExtensionChangeError").map_or("Warning".to_string(), |e| e.text.trim().to_string());
            write_extension_change_action(ctx, kind, rec, &action, where_);
        }
    }
    if ctx.ext && kind == "Catalog" && belong == "1" && kid(props_el, "Hierarchical").is_none() {
        if ctx.form_catalog_hierarchy.is_none() {
            ctx.form_catalog_hierarchy = Some(form_catalog_hierarchy(ctx));
        }
        if let Some(h) = rp.get("Hierarchical") {
            if ctx.form_catalog_hierarchy.as_ref().unwrap().contains_key(&t(props_el, "Name")) {
                if let Some(k) = map_key(h, "<Hierarchical>true</Hierarchical>") {
                    if !set_at(&mut rec.root, sget(h, "path").unwrap_or(""), key_value(&k)) {
                        ctx.note(format!("{where_}: нет ячейки cached Hierarchical"));
                    }
                }
            }
        }
    }
    if ctx.ext && kind == "Document" && belong == "1" && kid(props_el, "Posting").is_none() {
        if ctx.form_document_posting.is_none() {
            let (m, notes) = form_document_posting(ctx);
            ctx.notes.extend(notes);
            ctx.form_document_posting = Some(m);
        }
        let cached = ctx.form_document_posting.as_ref().unwrap().get(&t(props_el, "Name")).cloned();
        if let (Some(pr), Some(c)) = (rp.get("Posting"), cached) {
            if c == "Allow" || c == "Deny" {
                if let Some(k) = map_key(pr, &format!("<Posting>{c}</Posting>")) {
                    if !set_at(&mut rec.root, sget(pr, "path").unwrap_or(""), key_value(&k)) {
                        ctx.note(format!("{where_}: нет ячейки cached Posting"));
                    }
                }
            }
        }
    }
}

pub fn upgrade_form_body(root: &mut B, body_at: &[usize]) {
    if let Some(body) = get_idx_mut(root, body_at).and_then(|b| b.list_mut()) {
        if tok(&body[0]) == "13" && body.len() == 5 {
            body[0] = B::from("14");
            body.push(B::from("0"));
        }
    }
}

/// The 8.5.4 policy of a borrowed form on a change of its parent: the descriptor 13 of 5 cells becomes 15 with
/// two more, 0 and the action (Error 0, Warning 1, Ignore 2, Auto 3), as 8.5.4 saves it.
pub fn write_extension_change_action(ctx: &mut Ctx, _kind: &str, rec: &mut Rec, action: &str, where_: &str) {
    let code = super::record::EXTENSION_ACTIONS.iter().position(|a| *a == action);
    let body = form_descriptor_body_path(rec).and_then(|p| get_idx_mut(&mut rec.root, &p)).and_then(|b| b.list_mut());
    match (code, body) {
        (Some(code), Some(body)) if tok(&body[0]) == "13" && body.len() == 5 => {
            body[0] = B::from("15");
            body.push(B::from("0"));
            body.push(B::from(code));
        }
        _ => ctx.note(format!("{where_}: ActionOnConfigurationExtensionChangeError = {action} не собирается")),
    }
}

pub fn order_states(nb: &mut Vec<B>, pairs: &[(B, B)], state_ids: &[Option<String>]) {
    let mut rank: HashMap<String, usize> = HashMap::new();
    for (i, id) in state_ids.iter().enumerate() {
        if let Some(id) = id {
            // Map(stateIds.map(...)): a later duplicate wins
            rank.insert(id.clone(), i);
        }
    }
    let mut ordered: Vec<(B, B)> = pairs.iter().filter(|p| rank.contains_key(tok(&p.0))).cloned().collect();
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

fn order_imported_catalog_states(ctx: &Ctx, rec: &mut Rec, el: &Element, rk: &Value) {
    let states = nb_pairs(rec.nb());
    if states.len() < 2 {
        return;
    }
    let props_el = kid(Some(el), "Properties");
    let properties: Vec<&Element> = props_el.map(|p| p.children.iter().collect()).unwrap_or_default();
    let default_form_tags = ["DefaultObjectForm", "DefaultFolderForm", "DefaultListForm", "DefaultChoiceForm", "DefaultFolderChoiceForm"];
    let default_forms: Vec<&Element> = properties.iter().filter(|p| default_form_tags.contains(&p.local.as_str())).copied().collect();
    if default_forms.iter().any(|p| !p.children.is_empty() || !p.text.trim().is_empty()) {
        return;
    }
    let checked: Vec<&str> = if !default_forms.is_empty() {
        let mut v = vec!["Hierarchical"];
        v.extend(default_form_tags);
        v
    } else {
        vec!["CodeLength", "DescriptionLength", "CodeType", "CodeAllowedLength", "Hierarchical", "HierarchyType", "Owners"]
    };
    let names = pstate_names("Catalog");
    let name_to_id: HashMap<String, String> = names.iter().map(|(i, n)| (n.clone(), i.clone())).collect();
    let predefined = name_to_id.get("Predefined").cloned();
    let manager = name_to_id.get("ManagerModule").cloned();
    let object = name_to_id.get("ObjectModule").cloned();
    let rp = props(rk);
    let state_id = |tag: &str| -> Option<String> { rp.get(tag).and_then(|r| r.get("presence")).and_then(|p| sget(p, "path")).map(|p| p.get(4..).unwrap_or("").to_string()) };
    let mut order: Vec<Option<String>> = vec![Some(EXTENDED.into())];
    order.extend(properties.iter().filter(|p| checked.contains(&p.local.as_str())).map(|p| state_id(&p.local)));
    let mut extended: Vec<Option<String>> = vec![predefined.clone(), manager.clone(), object.clone()];
    extended.extend(default_forms.iter().map(|p| state_id(&p.local)));
    if states.iter().any(|(a, b)| {
        let a = Some(tok(a).to_string());
        if extended.contains(&a) {
            tok(b) != "3"
        } else {
            !order.contains(&a) || tok(b) != "2"
        }
    }) {
        return;
    }
    for (l, rr) in [("Hierarchical", "CodeAllowedLength"), ("HierarchyType", "CodeType")] {
        let (li, ri) = (order.iter().position(|x| *x == state_id(l)), order.iter().position(|x| *x == state_id(rr)));
        if let (Some(li), Some(ri)) = (li, ri) {
            let later = li.max(ri);
            let v = order.remove(later);
            order.insert(li.min(ri), v);
        }
    }
    let present: Vec<String> = states.iter().map(|s| tok(&s.0).to_string()).collect();
    let has = |id: &Option<String>| id.as_ref().map_or(false, |i| present.contains(i));
    let bound = present.iter().any(|x| x == EXTENDED);
    if ctx.profile == "854" && bound {
        let d = state_id("DescriptionLength");
        if let Some(at) = order.iter().position(|x| *x == d).filter(|a| *a > 0) {
            let v = order.remove(at);
            order.insert(0, v);
        }
    }
    let deferred_owners = if !kids(kid(props_el, "Owners"), "Item").is_empty() { state_id("Owners") } else { None };
    if deferred_owners.is_some() {
        order.retain(|x| *x != deferred_owners);
    }
    let declared: Vec<Option<String>> = kids(kid(Some(el), "InternalInfo"), "PropertyState").iter().map(|s| name_to_id.get(&t(Some(s), "Property")).cloned()).collect();
    let mut files: Vec<Option<String>> = [manager.clone(), object.clone()].into_iter().filter(|id| declared.contains(id)).collect();
    if deferred_owners.is_some() {
        files.push(deferred_owners.clone());
    }
    files.push(predefined.clone());
    files.extend([object.clone(), manager.clone()].into_iter().filter(|id| !declared.contains(id)));
    let anchors: Vec<(Option<String>, Vec<&str>)> = vec![
        (manager.clone(), vec!["CodeType", "HierarchyType", "DefaultFolderChoiceForm"]),
        (object.clone(), vec!["CodeLength", "DefaultChoiceForm"]),
        (predefined.clone(), vec!["DefaultFolderForm"]),
    ];
    let full_defaults = bound && has(&state_id("Hierarchical")) && default_form_tags.iter().all(|t| has(&state_id(t)));
    let mut limit: usize = if full_defaults { 2 } else { usize::MAX };
    let mut remaining = Vec::new();
    for id in files {
        if !has(&id) {
            continue;
        }
        let anchor = anchors.iter().find(|(a, _)| *a == id).map(|(_, v)| v.clone());
        if limit == 0 || anchor.is_none() {
            remaining.push(id);
            continue;
        }
        let at = anchor.unwrap().iter().map(|tag| order.iter().position(|x| *x == state_id(tag))).find_map(|x| x);
        match at {
            None => remaining.push(id),
            Some(at) => {
                order.insert(at, id);
                limit -= 1;
            }
        }
    }
    order.extend(remaining);
    order_states(rec.nb_mut(), &states, &order);
}

fn form_xmls(ctx: &Ctx) -> Vec<Element> {
    let mut keys: Vec<&String> = ctx.files.keys().filter(|k| k.ends_with("/Ext/Form.xml")).collect();
    keys.sort();
    keys.iter().filter_map(|k| ctx.file_str(k)).filter_map(|s| crate::tree::parse::parse(&s).ok()).collect()
}

fn main_object_type(part: &Element, re: &regex::Regex) -> Option<(String, String)> {
    let main: Vec<&Element> = kids(kid(Some(part), "Attributes"), "Attribute").into_iter().filter(|a| t(Some(a), "MainAttribute") == "true").collect();
    if main.len() != 1 {
        return None;
    }
    let types = kids(kid(Some(main[0]), "Type"), "Type");
    if types.len() != 1 {
        return None;
    }
    let m = re.captures(types[0].text.trim())?;
    Some((m[1].to_string(), attr(main[0], "name").unwrap_or("").to_string()))
}

fn form_catalog_hierarchy(ctx: &Ctx) -> HashMap<String, bool> {
    let mut out = HashMap::new();
    let re = crate::re!(r"^cfg:CatalogObject\.(.+)$");
    for root in form_xmls(ctx) {
        let mut parts = vec![&root];
        parts.extend(kids(Some(&root), "BaseForm"));
        for part in parts {
            let Some((name, attr_name)) = main_object_type(part, &re) else { continue };
            let prefix = format!("{attr_name}.");
            fn visit(n: &Element, prefix: &str, hit: &mut bool) {
                if n.local == "BaseForm" {
                    return;
                }
                if n.local == "DataPath" {
                    if let Some(rest) = n.text.trim().strip_prefix(prefix) {
                        if rest == "Parent" || rest.starts_with("Parent.") || rest == "IsFolder" {
                            *hit = true;
                        }
                    }
                }
                for c in &n.children {
                    visit(c, prefix, hit);
                }
            }
            let mut hit = false;
            for c in &part.children {
                visit(c, &prefix, &mut hit);
            }
            if hit {
                out.insert(name, true);
            }
        }
    }
    out
}

fn form_document_posting(ctx: &Ctx) -> (HashMap<String, String>, Vec<String>) {
    let mut modes: HashMap<String, String> = HashMap::new();
    let mut notes = Vec::new();
    let re = crate::re!(r"^cfg:DocumentObject\.(.+)$");
    for root in form_xmls(ctx) {
        let mut parts = vec![&root];
        parts.extend(kids(Some(&root), "BaseForm"));
        for part in parts {
            let Some((name, _)) = main_object_type(part, &re) else { continue };
            let mut require = |command: &str, modes: &mut HashMap<String, String>| {
                let mode = match command {
                    "Post" | "PostAndClose" | "UndoPosting" => "Allow",
                    "WriteAndClose" => "Deny",
                    _ => return,
                };
                match modes.get(&name) {
                    Some(m) if m != mode => {
                        if m != "conflict" {
                            notes.push(format!("Document.{name}: противоречивые требования команд форм к cached Posting"));
                        }
                        modes.insert(name.clone(), "conflict".into());
                    }
                    _ => {
                        modes.insert(name.clone(), mode.into());
                    }
                }
            };
            for c in kids(kid(Some(part), "CommandSet"), "ExcludedCommand") {
                require(c.text.trim(), &mut modes);
            }
            fn visit(n: &Element, out: &mut Vec<String>) {
                if n.local == "BaseForm" {
                    return;
                }
                if n.local == "CommandName" {
                    if let Some(c) = n.text.trim().strip_prefix("Form.StandardCommand.") {
                        out.push(c.to_string());
                    }
                }
                for c in &n.children {
                    visit(c, out);
                }
            }
            let mut commands = Vec::new();
            for c in &part.children {
                visit(c, &mut commands);
            }
            for c in commands {
                require(&c, &mut modes);
            }
        }
    }
    (modes, notes)
}

/// The export writes a property its presence allows: a state of the name block, or a cell (writePresence).
fn write_presence(ctx: &mut Ctx, rk: &Value, rec: &mut Rec, lines: &HashMap<String, String>, where_: &str) {
    if !ctx.ext {
        return;
    }
    let rp = props(rk).clone();
    let ord = order(rk);
    let adopted_rec = at_rec_belong(rec) != "0";
    let presence_of = |pr: &Value| -> Value {
        if adopted_rec {
            if let Some(a) = pr.get("adopted") {
                return a.clone();
            }
        }
        pr.clone()
    };
    let mut wanted_states: Vec<String> = Vec::new();
    for tag in &ord {
        if let Some(pr) = rp.get(tag).and_then(|r| r.get("presence")) {
            let pp = presence_of(pr);
            if pr.get("path").is_some() && lines.contains_key(tag) {
                if let Some(p) = sget(&pp, "path").filter(|p| p.starts_with("@ps:")) {
                    wanted_states.push(p.to_string());
                }
            }
        }
    }
    for tag in &ord {
        let Some(rule) = rp.get(tag) else { continue };
        let Some(pr) = rule.get("presence") else { continue };
        if pr.get("path").is_none() || tag == "ObjectBelonging" || tag == "ExtendedConfigurationObject" {
            continue;
        }
        if let Some(l) = lines.get(tag) {
            if l.starts_with(&format!("<{tag} xsi:type=\"xr:ExtendedProperty\"")) {
                continue;
            }
        }
        let want = lines.contains_key(tag);
        let mut has = present_of_pub(rule, rec);
        if ctx.fresh_extension_import && adopted_rec && rule.get("omittedOnAdoptedImport").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        if tag == "StandardAttributes" && !want {
            if let Some(slot) = standard_attribute_slot(rec, Some(rule)) {
                if get_at(&rec.root, &slot).and_then(|v| v.list()).map(|l| tok(&l[0]) == "0").unwrap_or(false) {
                    continue;
                }
            }
        }
        if tag == "Type" && !want && !member_type_visible_pub(ctx.ext, &rec.kind, rec) {
            continue;
        }
        if tag == "Synonym" && want && adopted_rec && !nb_pairs(rec.nb()).iter().any(|p| tok(&p.0) == SYNONYM_STATE) {
            let mut pairs = nb_pairs(rec.nb());
            pairs.push((B::from(SYNONYM_STATE), B::from("3")));
            set_pairs(rec.nb_mut(), &pairs, None);
            has = present_of_pub(rule, rec);
        }
        if want == has {
            continue;
        }
        let mut pairs = nb_pairs(rec.nb());
        let ps = presence_of(pr);
        let ppath = sget(&ps, "path").unwrap_or("").to_string();
        let present = sarr(ps.get("present"));
        if !want && !adopted_rec && (ppath == "@belong" || sarr(ps.get("belong")).iter().any(|x| x == "0")) {
            continue;
        }
        if !want && wanted_states.contains(&ppath) {
            continue;
        }
        if ppath.starts_with('.') && ppath.ends_with(".6") && {
            let parent = &ppath[..ppath.len() - 2];
            head_path_is(rec, parent)
        } {
            if tag != "Synonym" {
                ctx.note(format!("{where_}: свойство {tag}{} ({ppath})", if want { " не выводится" } else { " выводится лишним" }));
                continue;
            }
            pairs.retain(|p| tok(&p.0) != SYNONYM_STATE);
            if want {
                pairs.push((B::from(SYNONYM_STATE), B::from("3")));
            }
            set_pairs(rec.nb_mut(), &pairs, None);
            continue;
        }
        if let Some(id) = ppath.strip_prefix("@ps:") {
            pairs.retain(|p| tok(&p.0) != id);
            let root_state = if rec.kind == "Configuration" { r(&["consts", "CONFIGURATION_ROOT_STATES", tag]).as_str() } else { None };
            if want {
                let st = match root_state {
                    Some(rs) if present.iter().any(|x| x == rs) => rs.to_string(),
                    _ => present.first().cloned().unwrap_or_default(),
                };
                pairs.push((B::from(id), B::from(st)));
            }
            set_pairs(rec.nb_mut(), &pairs, None);
        } else if ppath.starts_with('.') && want && !present.is_empty() {
            set_at(&mut rec.root, &ppath, key_value(&present[0]));
        } else if ppath.starts_with('.') && !want && ppath.ends_with(".0") && present.join(",") == "1" {
            set_at(&mut rec.root, &ppath[..ppath.len() - 2], B::L(vec![B::from("0")]));
        }
        if present_of_pub(rule, rec) != want {
            ctx.note(format!("{where_}: свойство {tag}{} ({ppath})", if want { " не выводится" } else { " выводится лишним" }));
        }
    }
}

fn head_path_is(rec: &Rec, path: &str) -> bool {
    let idx: Vec<usize> = cell_path(path);
    idx == rec.nb_at
}
fn at_rec_belong(rec: &Rec) -> String {
    let nb = rec.nb();
    if nb.len() > 6 && is_digits(tok(&nb[5])) && is_digits(tok(&nb[6])) {
        tok(&nb[5]).to_string()
    } else {
        "undef".into()
    }
}
