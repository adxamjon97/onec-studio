//! The form itself: its properties, items, attributes, commands, parameters and command
//! interface (port of v8-form-export.js formBody, attributesXml, attributeColumnsXml, saveXml,
//! useAlwaysXml, rolesXml, functionalOptionsXml, commandsXml, parametersXml,
//! commandInterfaceXml, mobileCommandBarXml, formAttrRef, formXmlOf for an external file).
use super::commands::*;
use super::core::*;
use super::ctx::*;
use super::datapath::{data_path, foreign_member, raw_data_path};
use super::element::{children, companion, events_xml, picture_value, picture_xml, Unknown};
use super::props::{emit_props, Done};
use crate::to_bin::brace::B;
use crate::to_bin::form::data::{names, t};
use std::rc::Rc;

const FORM_NS: &str = r#"xmlns="http://v8.1c.ru/8.3/xcf/logform" xmlns:app="http://v8.1c.ru/8.2/managed-application/core" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:dcscor="http://v8.1c.ru/8.1/data-composition-system/core" xmlns:dcssch="http://v8.1c.ru/8.1/data-composition-system/schema" xmlns:dcsset="http://v8.1c.ru/8.1/data-composition-system/settings" xmlns:ent="http://v8.1c.ru/8.1/data/enterprise" xmlns:lf="http://v8.1c.ru/8.2/managed-application/logform" xmlns:style="http://v8.1c.ru/8.1/data/ui/style" xmlns:sys="http://v8.1c.ru/8.1/data/ui/fonts/system" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:v8ui="http://v8.1c.ru/8.1/data/ui" xmlns:web="http://v8.1c.ru/8.1/data/ui/colors/web" xmlns:win="http://v8.1c.ru/8.1/data/ui/colors/windows" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.20""#;
const CORE_NS: &str = " xmlns=\"http://v8.1c.ru/8.1/data/core\"";
const LIST_TYPE: &str = "65abad24-838b-4987-8b35-ed9e2bd4d9c8";

fn s_of(x: Option<&B>) -> Option<&str> {
    match x {
        Some(B::S(s)) => Some(s),
        _ => None,
    }
}
fn tstr(table: &str, k: &str) -> Option<&'static str> {
    t(table).get(k)?.as_str()
}

/// The result of a form's export: Form.xml, its notes and the files of its pictures.
pub struct FormXml {
    pub text: String,
    pub notes: Vec<String>,
    pub files: Vec<(String, Vec<u8>)>,
}

pub fn form_xml(tree: Vec<B>, opts: Opts) -> FormXml {
    let mut w = W::default();
    let version = if opts.version.is_empty() { (if opts.v85 { "2.21" } else { "2.20" }).to_string() } else { opts.version.clone() };
    let ns = if opts.v85 {
        FORM_NS
            .replace(" xmlns:style=", " xmlns:pal=\"http://v8.1c.ru/8.1/data/ui/colors/palette\" xmlns:style=")
            .replace("version=\"2.20\"", &format!("version=\"{version}\""))
    } else {
        FORM_NS.to_string()
    };
    let ns = if opts.no_dcssch { ns.replace(" xmlns:dcssch=\"http://v8.1c.ru/8.1/data-composition-system/schema\"", "") } else { ns };
    w.lines.push(format!("<Form {ns}>"));
    w.d = 1;
    let ctx = form_body(tree, opts, &mut w);
    w.d = 0;
    w.lines.push("</Form>".into());
    FormXml {
        text: format!("\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n{}", core_prefixed(w.lines).join("\r\n")),
        notes: ctx.notes,
        files: ctx.files,
    }
}

/// An element declared in the core's namespace by default is written under the form's v8: prefix.
fn core_prefixed(lines: Vec<String>) -> Vec<String> {
    let open_re = crate::re!(r"^(\t*)<([A-Za-z][A-Za-z0-9]*)[ >/]");
    let tag_re = crate::re!(r"<(/?)([A-Za-z][A-Za-z0-9]*)([ >/])");
    let mut close: Option<String> = None;
    lines
        .into_iter()
        .map(|l| {
            let opened = if close.is_none() && l.contains(CORE_NS) { open_re.captures(&l).map(|c| (c[1].to_string(), c[2].to_string())) } else { None };
            if opened.is_none() && close.is_none() {
                return l;
            }
            let mut l = l;
            if let Some((ind, tag)) = &opened {
                l = l.replacen(CORE_NS, "", 1);
                if !l.trim_end().ends_with("/>") && !l.contains(&format!("</{tag}>")) {
                    close = Some(format!("{ind}</{tag}>"));
                }
            }
            let x = tag_re.replace_all(&l, "<${1}v8:${2}${3}").into_owned();
            if opened.is_none() && close.as_deref() == Some(l.as_str()) {
                close = None;
            }
            x
        })
        .collect()
}

fn index_form_commands(tree: &[B]) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    if let Some(l) = list(tree.get(5)) {
        let n = num(l.get(1)).unwrap_or(0.0) as usize;
        for i in 0..n {
            if let Some(c) = list(l.get(2 + i)) {
                if let (Some(id), Some(name)) = (list(c.get(1)).and_then(|x| x.first()), s_of(c.get(2))) {
                    out.insert(js(id), name.to_string());
                }
            }
        }
    }
    out
}

fn walk_items(ctx: &mut Ctx, a: &B) {
    let Some(l) = a.list() else { return };
    if is_rec(Some(a)) && l.len() > 6 {
        let cc = canon_c(l);
        let id = js_opt(at_c(l, &[1, 0]));
        let comp = companion_tag(l);
        ctx.items.insert(id.clone(), name_of(&cc));
        if comp == Some("ContextMenu") {
            ctx.context_menus.insert(id.clone());
        }
        if comp == Some("ExtendedTooltip") {
            ctx.tooltips.insert(id.clone());
        }
        if let Some(d) = cc.get(11) {
            ctx.item_data.insert(id.clone(), d.clone());
        }
        if let Some(ex) = table_command_set(&cc) {
            if !ex.names.is_empty() {
                ctx.excluded.insert(id, ex);
            }
        }
    }
    for j in 0..l.len() {
        if j > 0 && is_rec(l.get(j)) && l[j].list().unwrap().len() > 6 {
            if let B::T(cls) = &l[j - 1] {
                if is_uuid(cls) {
                    let r = l[j].list().unwrap();
                    let item_id = js_opt(at_c(r, &[1, 0]));
                    let rec = canon_c(r);
                    let tag = tag_of(cls, &rec);
                    if let Some(tg) = tag {
                        ctx.item_tags.insert(item_id.clone(), tg);
                        if tg == "Table" {
                            ctx.item_cells.insert(item_id.clone(), upgrade(&cls[..8], &rec));
                        }
                        if let Some(fe) = field_command_set(&rec, tg) {
                            ctx.field_excluded.insert(item_id, fe);
                        }
                    }
                }
            }
        }
        walk_items(ctx, &l[j]);
    }
}

fn form_body(tree: Vec<B>, opts: Opts, w: &mut W) -> Ctx {
    let mut ctx = Ctx { tree, opts, ..Default::default() };
    read_attributes(&mut ctx);
    ctx.commands = index_form_commands(&ctx.tree);
    if let Some(f) = ctx.tree.get(1).cloned() {
        walk_items(&mut ctx, &f);
    }
    let form = list(ctx.tree.get(1)).cloned().unwrap_or_default();
    let k = Rc::new(canon_form(&form));
    let c = Rc::new(upgrade("Form", &k.c));
    ctx.form83 = num(k.c.first()).unwrap_or(0.0) < 59.0;
    ctx.not_customizable = is(c.get(14), "0");
    ctx.form_excluded = c.get(20).cloned();
    let main = ctx.attrs_sorted().into_iter().position(|a| is(a.rec.get(10), "1"));
    let main_idx = main.map(|i| {
        let id = ctx.attrs_sorted()[i].id.clone();
        ctx.attr_index(&id).unwrap()
    });
    let main_type = main_idx.and_then(|i| pattern_type_names(&ctx, ctx.attrs[i].rec.get(5)));
    ctx.main_attr = main_idx;
    ctx.main_type = main_type.clone();
    let one = |p: &str| main_type.as_ref().is_some_and(|t| t.len() == 1 && t[0].as_deref().is_some_and(|x| x.starts_with(p)));
    let mut form_props: Vec<(String, B)> = k.ext.clone();
    let default = |props: &mut Vec<(String, B)>, key: &str, v: B| {
        if !props.iter().any(|(k, _)| k == key) {
            props.push((key.to_string(), v));
        }
    };
    if one("cfg:DocumentObject.") {
        default(&mut form_props, "2", B::T("3".into()));
        default(&mut form_props, "3", B::T("3".into()));
        default(&mut form_props, "4", B::L(vec![B::S("\u{0}bool".into()), B::T("1".into())]));
    }
    if one("cfg:ReportObject.") {
        default(&mut form_props, "7", B::T("0".into()));
    }
    if one("cfg:CatalogObject.") || one("cfg:ChartOfCharacteristicTypesObject.") {
        default(&mut form_props, "0", B::T("0".into()));
    }
    form_props.sort_by(|a, b| key_order(&a.0, &b.0));
    // An external file's form is its own: its virtual companions are numbered after its items.
    ctx.next_companion_id = Some(ctx.items.keys().filter_map(|id| id.parse::<i64>().ok()).fold(0, i64::max));
    if ctx.opts.v85 {
        ctx.row_action_panels = Some(Vec::new());
    }
    let mut d = Done { raw: Some(k.c.clone()), ..Default::default() };
    {
        let kc = k.c.clone();
        d.set("MobileDeviceCommandBarContent", move |ctx, w| mobile_command_bar_xml(ctx, w, &kc));
        let sid = js_opt(k.c.get(8));
        d.set("SettingsStorage", move |_, w| {
            if is_uuid(&sid) && sid != NIL {
                w.leaf("SettingsStorage", &sid);
            }
        });
        let kc = k.c.clone();
        d.set("CreateButtonsGroupTitle", move |ctx, w| {
            // record 55 that 8.5.1 saved keeps the title in the same cell as 59
            if ctx.opts.v85 && (is(kc.first(), "59") || is(kc.first(), "55")) {
                w.local("CreateButtonsGroupTitle", kc.get(47), "", None);
            }
        });
        let kc = k.c.clone();
        d.set("CreateButtonsGroupPicture", move |ctx, w| {
            if !ctx.opts.v85 || !(is(kc.first(), "59") || is(kc.first(), "55")) {
                return;
            }
            let Some(pic) = picture_value(kc.get(48), "CreateButtonsGroupPicture", ctx.opts.unresolved_type.is_some()) else { return };
            picture_xml(w, &pic, "CreateButtonsGroupPicture");
            if let Some(f) = pic.file {
                ctx.files.push(f);
            }
        });
        let acb = k.auto_command_bar.clone();
        d.set("AutoCommandBar", move |ctx, w| {
            if let Some(r) = acb.as_ref().and_then(|r| r.list()) {
                companion(ctx, w, "AutoCommandBar", r, Some(""));
            } else if ctx.next_companion_id.is_some() {
                w.empty("AutoCommandBar", " name=\"\" id=\"-1\"");
            }
        });
        let kids = k.children.clone();
        d.set("ChildItems", move |ctx, w| children(ctx, w, &kids));
        d.set("Attributes", attributes_xml);
        for (tag, code) in [("ReportResult", "5"), ("DetailsData", "6"), ("VariantAppearance", "20")] {
            let (v, n) = (k.ext(code).cloned(), k.ext_num(code).map(String::from));
            d.set(tag, move |ctx, w| form_attr_ref(ctx, w, tag, v.as_ref(), n.as_deref()));
        }
        let gl = k.ext_num("1").map(String::from);
        d.set("GroupList", move |ctx, w| {
            if let Some(id) = gl.as_deref().filter(|id| *id != "0") {
                let n = ctx.items.get(id).cloned().unwrap_or_else(|| format!("{id}:{ITEM}"));
                w.leaf("GroupList", &n);
            }
        });
        let (v, n) = (k.ext("23").cloned(), k.ext_num("23").map(String::from));
        d.set("CustomSettingsFolder", move |ctx, w| {
            if let Some(s) = s_of(v.as_ref()) {
                w.leaf("CustomSettingsFolder", s);
            } else if let Some(n) = n.as_deref().filter(|n| *n != "0") {
                let x = ctx.items.get(n).cloned().unwrap_or_else(|| format!("{n}:{ITEM}"));
                w.leaf("CustomSettingsFolder", &x);
            }
        });
        d.set("Commands", commands_xml);
        d.set("Parameters", parameters_xml);
        d.set("CommandInterface", command_interface_xml);
        let cc = c.clone();
        d.set("Events", move |ctx, w| events_xml(ctx, w, "Form", &cc, Unknown::No));
        let cc = c.clone();
        d.set("CommandSet", move |ctx, w| form_command_set(ctx, w, &cc));
        if ctx.opts.v85 && is(k.c.first(), "59") {
            // the cell after Group (4th from the end): ChildItemsTitleLocation, 0 = Auto (since 8.5.1)
            let at = k.c.len().checked_sub(4).and_then(|i| k.c.get(i));
            let loc = js_opt(at);
            d.set("ChildItemsTitleLocation", move |_, w| {
                if let Some(x) = child_title_location(&loc) {
                    w.leaf("ChildItemsTitleLocation", x);
                }
            });
            let v = js_opt(k.c.get(57));
            d.set("ShowTitle", move |_, w| {
                if v == "0" || v == "1" {
                    w.leaf("ShowTitle", if v == "1" { "true" } else { "false" });
                }
            });
        }
    }
    emit_props(&mut ctx, w, "Form", &c, &mut d, Some(&form_props));
    if let Some(panels) = ctx.row_action_panels.clone() {
        for (id, line) in std::mem::take(&mut ctx.unresolved_list_groups) {
            if let (Some((_, name)), Some(l)) = (panels.iter().find(|(k, _)| *k == id), w.lines.get_mut(line)) {
                *l = l.replace(&format!("{id}:{}", super::element::FORM_SOURCE_UUID), &esc(name));
            }
        }
    }
    ctx
}

fn form_command_set(ctx: &mut Ctx, w: &mut W, c: &[B]) {
    let Some(l) = list(c.get(20)) else { return };
    if !digits(tok(l.first())) || num(l.first()) != Some((l.len() - 1) as f64) || l.len() <= 1 {
        return;
    }
    let main_type = ctx.main_type.clone();
    let one = |p: &str| main_type.as_ref().is_some_and(|t| t.len() == 1 && t[0].as_deref().is_some_and(|x| x.starts_with(p)));
    let task = one("cfg:TaskObject.") && l.iter().any(|u| t("TASK_FORM_COMMANDS").get(js(u)).is_some());
    let processor = one("cfg:DataProcessorObject.");
    // a configuration's form: the commands of its main object or list alone
    let conf = ctx.opts.hooks.is_some() && ctx.opts.ext == Some(false);
    let main_list = ctx.main_attr.filter(|i| ctx.attrs[*i].is_dynamic_list());
    let list_kind = main_list.and_then(|i| {
        let p = list_props(&ctx.attrs[i].rec);
        let id = p.get("MainTable").and_then(|m| list(Some(m))).and_then(|m| m.get(2)).map(js)?;
        ctx.opts.ref_name(&id).map(|n| n.split('.').next().unwrap_or("").to_string())
    });
    let object_main = one("cfg:CatalogObject.") || one("cfg:DocumentObject.");
    let catalog_object = one("cfg:CatalogObject.");
    let doc_type = main_type.as_ref().filter(|t| t.len() == 1).and_then(|t| t[0].clone()).filter(|t| t.starts_with("cfg:DocumentObject."));
    let posting = doc_type.as_deref().and_then(|t| ctx.opts.document_can_post(t));
    let document_context = posting.is_some();
    let mut out: Vec<Option<String>> = Vec::new();
    for u in &l[1..] {
        let u = js(u);
        if processor && (u == "6c7f55f6-9e97-48f6-8a72-002fa0f64dce" || u == "5b7d1639-fd3d-4279-a1ff-78c4a10bca57") {
            continue;
        }
        if conf && list_kind.as_deref() == Some("InformationRegister") && u == "6c7f55f6-9e97-48f6-8a72-002fa0f64dce" {
            continue;
        }
        let name = (if task { tstr("TASK_FORM_COMMANDS", &u) } else { None })
            .or_else(|| names("commands").get(&u).and_then(|v| v.as_str()))
            .or_else(|| extra_command(&u))
            .or_else(|| learned_command(&u))
            .or_else(|| table_command(&u));
        if conf {
            if let Some(n) = name {
                if processor && ctx.opts.ext == Some(false) && OBJECT_FORM_COMMANDS.contains(&n) {
                    continue;
                }
                if n == "CreateFolder" && main_list.is_some_and(|i| !list_allows_create_folder(ctx, &ctx.attrs[i])) {
                    continue;
                }
                if object_main && (u == "bdefa701-6685-453e-a02a-3683d0cc16d3" || n == "LoadDynamicListSettings") {
                    continue;
                }
                if catalog_object && matches!(n, "Post" | "PostAndClose" | "UndoPosting") {
                    continue;
                }
                // documentCommandAvailable: a configuration's document that posts has no unresolved close command
                if document_context && u == "32df4349-2607-4c2b-a4b9-bca4a1a28bd7" && posting == Some(true) {
                    continue;
                }
            }
        }
        out.push(name.map(String::from));
    }
    if out.iter().any(|n| n.is_none()) {
        let ids: Vec<String> = l[1..].iter().map(js).collect();
        return ctx.note(format!("Form: набор команд {}", ids.join(",")));
    }
    let mut names: Vec<String> = out.into_iter().flatten().collect();
    names.sort();
    if names.is_empty() {
        return;
    }
    // the posting commands of a form whose main list cannot post
    if let Some(i) = ctx.attrs.iter().position(|a| is(a.rec.get(10), "1")) {
        if ctx.attrs[i].is_dynamic_list() && list_cannot_post(ctx, &ctx.attrs[i]) {
            names.retain(|n| n != "Post" && n != "UndoPosting");
            if names.is_empty() {
                return;
            }
        }
    }
    if ctx.not_customizable {
        names.retain(|n| n != "CustomizeForm");
        if names.is_empty() {
            return;
        }
    }
    if conf {
        let plain_only = main_type.as_ref().is_some_and(|t| !t.is_empty() && t.iter().all(|x| x.as_deref().is_some_and(|x| x.starts_with("xs:") || x.starts_with("v8:"))));
        let first = main_type.as_ref().and_then(|t| t.first().cloned().flatten());
        if ctx.main_attr.is_none() || plain_only {
            names.retain(|n| PLAIN_FORM_COMMANDS.contains(&n.as_str()));
        } else if let Some(mi) = ctx.main_attr.filter(|_| first.as_deref() == Some("cfg:DynamicList")) {
            let mut tables: Vec<(&String, &Vec<B>)> = ctx
                .item_cells
                .iter()
                .filter(|(_, c)| matches!(table_list_attr(ctx, c.get(11)), ListAttr::List(i) if i == mi))
                .collect();
            tables.sort_by_key(|(id, _)| id.parse::<u64>().unwrap_or(u64::MAX));
            match tables.first().map(|(_, c)| (*c).clone()) {
                Some(mcc) => {
                    let had_history = names.iter().any(|n| n == "SearchHistory");
                    let set = TableSet { names: names.clone(), ..Default::default() };
                    names = table_commands_shown(ctx, &mcc, set, Some(&mcc), true);
                    if had_history && !names.iter().any(|n| n == "SearchHistory") {
                        names.push("SearchHistory".into());
                        names.sort();
                    }
                }
                None => names.retain(|n| PLAIN_FORM_COMMANDS.contains(&n.as_str())),
            }
        } else if let Some(t) = &doc_type {
            if ctx.opts.table_has_field(&t.replace("cfg:DocumentObject.", "Document."), "Posted") == Some(false) {
                names.retain(|n| n != "Post" && n != "UndoPosting" && n != "PostAndClose");
            }
        }
        if names.is_empty() {
            return;
        }
        if names.iter().any(|n| n == "Generate") && !ctx.attrs.iter().any(|a| is(a.rec.get(10), "1")) {
            names.retain(|n| !REPORT_FORM_COMMANDS.contains(&n.as_str()));
            if names.is_empty() {
                return;
            }
        }
    }
    if let Some(i) = ctx.main_attr {
        if ctx.attrs[i].is_dynamic_list() && names.iter().any(|n| n == "Post" || n == "UndoPosting") {
            ctx.note("Form: команды проведения динамического списка");
        }
    }
    w.open("CommandSet", "");
    for n in names {
        w.leaf("ExcludedCommand", &n);
    }
    w.close("CommandSet");
}

fn mobile_command_bar_xml(ctx: &mut Ctx, w: &mut W, c: &[B]) {
    let Some(cell) = list(c.get(45)) else { return };
    if js_opt(cell.first()) != js_opt(c.first()) || is(cell.get(1), "0") {
        return;
    }
    let count = tok(cell.get(1)).parse::<usize>().unwrap_or(0);
    if count < 1 || cell.len() != 2 + 2 * count {
        return ctx.note("Form.MobileDeviceCommandBarContent: неверная длина списка");
    }
    let mut items = Vec::new();
    for i in 0..count {
        let (p, v) = (cell.get(2 + 2 * i), list(cell.get(3 + 2 * i)));
        let ok = s_of(p) == Some("") && v.is_some_and(|v| s_of(v.first()) == Some("N") && digits(tok(v.get(1))));
        if !ok {
            return ctx.note("Form.MobileDeviceCommandBarContent: неизвестный вид элемента");
        }
        let id = js_opt(v.unwrap().get(1));
        items.push(if id == "0" { String::new() } else { ctx.items.get(&id).cloned().unwrap_or_else(|| format!("{id}:{ITEM}")) });
    }
    w.open("MobileDeviceCommandBarContent", "");
    for n in items {
        w.open("xr:Item", "");
        w.empty("xr:Presentation", "");
        w.leaf("xr:CheckState", "0");
        w.leaf_a("xr:Value", &n, " xsi:type=\"xs:string\"");
        w.close("xr:Item");
    }
    w.close("MobileDeviceCommandBarContent");
}

fn form_attr_ref(ctx: &mut Ctx, w: &mut W, tag: &str, v: Option<&B>, number: Option<&str>) {
    if let Some(n) = number.filter(|n| digits(n)) {
        return w.leaf_a(tag, n, " xsi:type=\"xs:decimal\"");
    }
    let Some(l) = list(v) else { return };
    if is(l.first(), "0") {
        return;
    }
    let id = if is(l.first(), "1") && is_list(l.get(1)) { js_opt(at_c(l, &[1, 0])) } else { String::new() };
    let a = if id.is_empty() { None } else { ctx.attr(&id).map(|a| a.name.clone()) };
    let keep_zero = tag == "ReportResult" || tag == "DetailsData";
    if a.is_none() && ((!id.is_empty() && !id.starts_with('0') && digits(&id)) || (id == "0" && keep_zero)) {
        return w.leaf(tag, &id);
    }
    match a {
        Some(n) => w.leaf(tag, &n),
        None => ctx.note(format!("Form.{tag} {}", ser_opt(v))),
    }
}

// ---------------------------------------------------------------- attributes

fn roles_xml(ctx: &mut Ctx, w: &mut W, tag: &str, cell: Option<&B>) {
    let b = list(cell).filter(|c| is(c.first(), "0")).and_then(|c| list(c.get(1)));
    let Some(b) = b else { return };
    if !is(b.first(), "0") || !is_list(b.get(1)) || !digits(tok(b.get(2))) {
        return;
    }
    let common = is(at_c(b, &[1, 1]), "1");
    let n = tok(b.get(2)).parse::<usize>().unwrap_or(0);
    if common && n == 0 {
        return;
    }
    let mut roles = Vec::new();
    for i in 0..n {
        let role = js_opt(b.get(3 + 2 * i));
        let rv = list(b.get(4 + 2 * i));
        let rn = if role == NIL {
            Some(String::new())
        } else if ctx.opts.has_ref_names() {
            let named = if ctx.opts.ext == Some(true) && ctx.opts.version == "2.22" { ctx.opts.local_ref_name(&role) } else { ctx.opts.ref_name(&role) };
            named.or_else(|| is_uuid(&role).then(|| role.clone()))
        } else if is_uuid(&role) {
            Some(role.clone())
        } else {
            None
        };
        let (Some(rn), Some(rv)) = (rn, rv) else {
            return ctx.note(format!("{tag}: роль {}", js_opt(b.get(3 + 2 * i))));
        };
        roles.push((rn, is(rv.get(1), "1")));
    }
    w.open(tag, "");
    w.leaf("xr:Common", if common { "true" } else { "false" });
    for (r, v) in roles {
        w.leaf_a("xr:Value", if v { "true" } else { "false" }, &format!(" name=\"{}\"", esc_attr(&r)));
    }
    w.close(tag);
}

#[allow(clippy::neg_cmp_op_on_partial_ord)] // JS semantics: a NaN must fail the comparison too
fn functional_options_xml(ctx: &mut Ctx, w: &mut W, cell: Option<&B>) {
    let Some(c) = list(cell) else { return };
    if !is(c.first(), "0") || !(num(c.get(1)).unwrap_or(0.0) > 0.0) {
        return;
    }
    let mut items = Vec::new();
    for i in 0..num(c.get(1)).unwrap_or(0.0) as usize {
        let id = js_opt(c.get(2 + i));
        if id == NIL {
            items.push(String::new());
            continue;
        }
        if ctx.opts.has_ref_names() {
            let name = if ctx.opts.ext == Some(true) { ctx.opts.local_ref_name(&id) } else { ctx.opts.ref_name(&id) };
            match name.or_else(|| is_uuid(&id).then(|| id.clone())) {
                Some(n) => items.push(n),
                None => return ctx.note(format!("FunctionalOptions {id}")),
            }
            continue;
        }
        if ctx.opts.option_ids && is_uuid(&id) {
            items.push(id);
            continue;
        }
        return;
    }
    w.open("FunctionalOptions", "");
    for n in items {
        if n.is_empty() {
            w.empty("Item", "");
        } else {
            w.leaf("Item", &n);
        }
    }
    w.close("FunctionalOptions");
}

fn attr_type_name(ctx: &Ctx, rec: &[B]) -> String {
    let Some(p) = rec.get(5).filter(|p| p.list().is_some()) else { return String::new() };
    let mut ids = Vec::new();
    uuids(p, &mut ids);
    if ids.len() == 1 {
        ctx.opts.type_name(&ids[0]).unwrap_or_default()
    } else {
        String::new()
    }
}

#[allow(clippy::neg_cmp_op_on_partial_ord)] // JS semantics: a NaN must fail the comparison too
fn use_always_xml(ctx: &mut Ctx, w: &mut W, r: &[B]) {
    let id = js_opt(at_c(r, &[1, 0]));
    if ctx.attr(&id).is_none() {
        return;
    }
    // a constants set keeps what differs from the default: the constants read always by default, each one the form names turned over
    let is_set = r.get(5).is_some_and(|p| ser(p).contains("dcfc3784-a14f-4786-ac7b-c82db5ba275f"));
    if is_set {
        if let (Some(set), Some(l)) = (ctx.opts.constants_use_always(ctx.opts.v85), list(r.get(8))) {
            let own = ctx.attr(&id).map(|a| a.name.clone()).unwrap_or_default();
            let mut flip: Vec<(String, bool)> = Vec::new();
            let mut turn = |n: &str| match flip.iter_mut().find(|x| x.0 == n) {
                Some(x) => x.1 = !x.1,
                None => flip.push((n.to_string(), true)),
            };
            for n in &set {
                turn(n);
            }
            for si in 0..num(l.get(1)).unwrap_or(0.0).max(0.0) as usize {
                let Some(sit) = list(l.get(2 + si)) else { continue };
                if !is(sit.first(), "1") || !list(sit.get(1)).is_some_and(|m| is(m.first(), "0")) {
                    continue;
                }
                let cid = js_opt(at_c(sit, &[1, 1]));
                if !ctx.opts.v85 && ctx.opts.constant_value_is_storage(&cid) {
                    continue;
                }
                let cn = ctx.opts.ref_name(&cid).unwrap_or_default();
                if let Some(short) = cn.strip_prefix("Constant.").filter(|x| !x.contains('.')) {
                    turn(short);
                }
            }
            let mut out: Vec<String> = flip.into_iter().filter(|x| x.1).map(|x| format!("{own}.{}", x.0)).collect();
            out.sort();
            if out.is_empty() {
                return;
            }
            w.open("UseAlways", "");
            for f in out {
                w.leaf("Field", &f);
            }
            w.close("UseAlways");
            return;
        }
    }
    let Some(l) = list(r.get(8)) else { return };
    let n = num(l.get(1)).unwrap_or(0.0);
    if !(n > 0.0) {
        return;
    }
    let types = pattern_type_names(ctx, r.get(5));
    let unresolved = types.is_some_and(|t| t.len() == 1 && t[0].is_none());
    let mut out = Vec::new();
    for i in 0..n as usize {
        let Some(it) = list(l.get(2 + i)) else { return };
        if constant_member(ctx, it) {
            continue;
        }
        let mut v = vec![B::T(((num(it.first()).unwrap_or(0.0)) as i64 + 1).to_string()), B::L(vec![B::T(id.clone())])];
        v.extend(it.iter().skip(1).cloned());
        let up = B::L(v);
        let path = if unresolved { raw_data_path(ctx, Some(&up)).or_else(|| data_path(ctx, Some(&up))) } else { data_path(ctx, Some(&up)).or_else(|| raw_data_path(ctx, Some(&up))) };
        let Some(path) = path else {
            return ctx.note(format!("UseAlways: поле {}", ser(&B::L(it.clone()))));
        };
        out.push(path);
    }
    if out.is_empty() {
        return;
    }
    out.sort();
    w.open("UseAlways", "");
    for f in out {
        w.leaf("Field", &f);
    }
    w.close("UseAlways");
}

#[allow(clippy::neg_cmp_op_on_partial_ord)] // JS semantics: a NaN must fail the comparison too
fn save_xml(ctx: &mut Ctx, w: &mut W, r: &[B]) {
    let Some(v) = list(r.get(9)) else { return };
    let n = num(v.get(1)).unwrap_or(0.0);
    if !(n > 0.0) {
        return;
    }
    let name = s_of(r.get(3)).unwrap_or("").to_string();
    let id = js_opt(at_c(r, &[1, 0]));
    let tn = attr_type_name(ctx, r);
    let report = crate::re!(r"^cfg:ReportObject(?:\.([^.]+))?$").captures(&tn).map(|c| c.get(1).map(|m| m.as_str().to_string()));
    let owner = Attr { rec: r.to_vec(), ..Default::default() };
    let mut fields = Vec::new();
    for i in 0..n as usize {
        let Some(p) = list(v.get(2 + i)) else { continue };
        if p.len() == 1 && is(p.first(), "0") {
            fields.push(name.clone());
            continue;
        }
        if constant_member(ctx, p) {
            continue;
        }
        if p.len() == 2 && list(p.get(1)).is_some_and(|m| m.len() == 2 && is(m.first(), "0") && is_uuid(&js(&m[1]))) {
            let member_id = js(&list(p.get(1)).unwrap()[1]);
            // keep the uuid of a saved member the report's own type cannot name
            let report_raw = report.as_ref().is_some_and(|r| {
                let member = r.as_ref().and_then(|r| ctx.opts.ref_name(&member_id).filter(|m| m.starts_with(&format!("Report.{r}.Attribute."))));
                member.is_none()
            });
            if foreign_member(ctx, Some(&owner), &member_id) || report_raw {
                let m = list(p.get(1)).unwrap();
                fields.push(format!("{id}/{}", m.iter().map(js).collect::<Vec<_>>().join(":")));
                continue;
            }
        }
        let full = if ctx.attr(&id).is_some() && digits(tok(p.first())) {
            let mut x = vec![B::T((num(p.first()).unwrap_or(0.0) as i64 + 1).to_string()), B::L(vec![B::T(id.clone())])];
            x.extend(p.iter().skip(1).cloned());
            data_path(ctx, Some(&B::L(x)))
        } else {
            None
        };
        if let Some(f) = full {
            fields.push(f);
            continue;
        }
        let mut parts = vec![Some(name.clone())];
        let mut raw = Vec::new();
        for k in 1..p.len() {
            let m = p[k].list().and_then(|l| ctx.opts.member_at(l, p.get(k - 1)));
            raw.push(p[k].list().map(|l| l.iter().map(js).collect::<Vec<_>>().join(":")).unwrap_or_else(|| js(&p[k])));
            parts.push(m);
        }
        if parts.iter().all(|x| x.is_some()) {
            fields.push(parts.into_iter().flatten().collect::<Vec<_>>().join("."));
        } else {
            fields.push(format!("{id}/{}", raw.join("/")));
        }
    }
    fields.sort();
    w.open("Save", "");
    for f in fields {
        w.leaf("Field", &f);
    }
    w.close("Save");
}

fn value_list_settings_xml(ctx: &mut Ctx, w: &mut W, r: &[B], bag: Option<&B>) {
    let owner = Attr { rec: r.to_vec(), ..Default::default() };
    let Some(b) = list(bag) else { return };
    if !owner.is_value_list() || !is(b.first(), "0") || !is(b.get(1), "1") || s_of(b.get(2)) != Some("ElementType") {
        return;
    }
    let Some(d) = list(b.get(3)).filter(|d| is(d.get(1), "f5c65050-3bbb-11d5-b988-0050bae0a95d")) else {
        return ctx.note(format!("ElementType {}", ser_opt(b.get(3))));
    };
    let was = ctx.opts.unresolved_type.clone();
    if was.is_some() {
        ctx.opts.unresolved_type = Some("none".into());
    }
    type_xml(ctx, w, d.get(2), "Settings", " xsi:type=\"v8:TypeDescription\"");
    ctx.opts.unresolved_type = was;
}

fn compare_added(a: &Added, b: &Added) -> std::cmp::Ordering {
    let (a, b) = (a.path.list().cloned().unwrap_or_default(), b.path.list().cloned().unwrap_or_default());
    for i in 1..a.len().min(b.len()) {
        let (x, y) = (a[i].list().cloned().unwrap_or_default(), b[i].list().cloned().unwrap_or_default());
        let code = num(x.first()).unwrap_or(0.0) - num(y.first()).unwrap_or(0.0);
        if code != 0.0 {
            return code.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal);
        }
        let (xs, ys) = (x.get(1).map(js).unwrap_or_default(), y.get(1).map(js).unwrap_or_default());
        if xs != ys {
            return xs.cmp(&ys);
        }
    }
    a.len().cmp(&b.len())
}

fn column_xml(ctx: &mut Ctx, w: &mut W, col: &[B]) {
    w.open("Column", &format!(" name=\"{}\" id=\"{}\"", esc_attr(s_of(col.get(3)).unwrap_or("")), js_opt(col.get(1))));
    w.local("Title", col.get(4), "", None);
    type_xml(ctx, w, col.get(5), "Type", "");
    roles_xml(ctx, w, "View", col.get(6));
    roles_xml(ctx, w, "Edit", col.get(7));
    if is(col.get(9), "1") {
        w.leaf("FillCheck", "ShowError");
    }
    functional_options_xml(ctx, w, col.get(8));
    w.close("Column");
}

fn attribute_columns_xml(ctx: &mut Ctx, w: &mut W, item: Option<Attr>, is_list: bool) {
    let Some(item) = item else { return };
    if item.cols.is_empty() && item.added.is_empty() {
        return;
    }
    let mut groups: Vec<Added> = item.added.clone();
    groups.sort_by(compare_added);
    groups.retain(|g| {
        let p = g.path.list().cloned().unwrap_or_default();
        let last = list(p.get(num(p.first()).unwrap_or(0.0) as usize)).cloned();
        let table = data_path(ctx, Some(&g.path));
        if let Some(fields) = item.fields.as_ref().filter(|_| table.is_none() && is_list && is(p.first(), "2")) {
            if let Some(l) = last.as_ref().filter(|l| l.len() == 1) {
                let f = js(&l[0]);
                if !f.starts_with('0') && digits(&f) && fields.get(&f).is_none() {
                    return false;
                }
            }
        }
        if let Some(l) = last.as_ref().filter(|l| l.len() == 1) {
            if num(p.first()) == Some(2.0) {
                if let Some(direct) = item.cols.iter().filter_map(|c| c.list()).find(|c| js_opt(c.get(1)) == js(&l[0])) {
                    let d = Attr { rec: direct.clone(), ..Default::default() };
                    if d.is_value_list() && g.cols.is_empty() {
                        return false;
                    }
                    if g.cols.is_empty() {
                        if let Some(t) = pattern_type_names(ctx, direct.get(5)) {
                            if !t.is_empty() && t.iter().all(|x| x.as_deref().is_some_and(|x| x.starts_with("xs:"))) {
                                return false;
                            }
                        }
                    }
                }
            }
        }
        true
    });
    if item.cols.is_empty() && groups.is_empty() {
        return;
    }
    w.open("Columns", "");
    for col in &item.cols {
        if let Some(c) = col.list() {
            column_xml(ctx, w, c);
        }
    }
    for g in &groups {
        let table = data_path(ctx, Some(&g.path)).or_else(|| raw_data_path(ctx, Some(&g.path)));
        if table.is_none() {
            ctx.note("AdditionalColumns: таблица");
        }
        let at = format!(" table=\"{}\"", esc_attr(table.as_deref().unwrap_or("")));
        if g.cols.is_empty() {
            w.empty("AdditionalColumns", &at);
            continue;
        }
        w.open("AdditionalColumns", &at);
        for col in &g.cols {
            if let Some(c) = col.list() {
                column_xml(ctx, w, c);
            }
        }
        w.close("AdditionalColumns");
    }
    w.close("Columns");
}

/// The conditional appearance of the form: settings XML in the last cell of the attribute list.
fn appearance_present(ctx: &Ctx) -> bool {
    let Some(B::B64(x)) = list(ctx.tree.get(3)).and_then(|a| a.last()) else { return false };
    let text = String::from_utf8_lossy(&crate::from_bin::b64(x)).into_owned();
    let lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let from = lines.iter().position(|l| *l == "\t<conditionalAppearance>" || *l == "\u{feff}\t<conditionalAppearance>");
    let to = lines.iter().position(|l| *l == "\t</conditionalAppearance>");
    matches!((from, to), (Some(f), Some(t)) if t > f + 1)
}

/// formAppearanceLines: the items of the form's conditional appearance under the form's prefixes
fn form_appearance_lines(ctx: &Ctx) -> Option<Vec<String>> {
    let Some(B::B64(x)) = list(ctx.tree.get(3)).and_then(|a| a.last()) else { return None };
    let text = String::from_utf8_lossy(&crate::from_bin::b64(x)).trim_start_matches('\u{feff}').to_string();
    let lines: Vec<&str> = crate::re!(r"\r?\n").split(&text).collect();
    let from = lines.iter().position(|l| *l == "\t<conditionalAppearance>")?;
    let to = lines.iter().position(|l| *l == "\t</conditionalAppearance>")?;
    if to <= from + 1 {
        return None;
    }
    let body: Vec<String> = lines[from + 1..to].iter().map(|l| crate::re!(r"^\t{1,2}").replace(l, "").into_owned()).collect();
    let mut all = vec![super::listset::root_decls_pub(&lines[..=from].join(" "))];
    all.extend(super::listset::settings_tags(ctx, &body, None));
    let app: Vec<String> = super::listset::root_prefixes(all, ctx.opts.v85)
        .into_iter()
        .skip(1)
        .map(|l| crate::re!(r#"^(\t*<dcscor:value) xsi:type="v8ui:Picture"/>$"#).replace(&l, "$1 xsi:type=\"xr:Picture\"/>").into_owned())
        .collect();
    if ctx.opts.hooks.as_ref().and_then(|h| h.script_variant()).as_deref() != Some("Russian") {
        return Some(app);
    }
    let mut inside = false;
    Some(
        app.into_iter()
            .map(|l| {
                if l.contains("<dcsset:appearance>") {
                    inside = true;
                }
                if l.contains("</dcsset:appearance>") {
                    inside = false;
                }
                if inside { l.replacen("<dcscor:parameter>TextColor</dcscor:parameter>", "<dcscor:parameter>ЦветТекста</dcscor:parameter>", 1) } else { l }
            })
            .collect(),
    )
}

fn attributes_xml(ctx: &mut Ctx, w: &mut W) {
    let a = list(ctx.tree.get(3)).cloned();
    let appearance = appearance_present(ctx);
    let app_lines = if appearance && ctx.opts.hooks.is_some() { form_appearance_lines(ctx) } else { None };
    if appearance && app_lines.is_none() {
        ctx.note("ConditionalAppearance формы пока не переводится");
    }
    let Some(a) = a else { return };
    if is(a.get(1), "0") && app_lines.is_none() {
        // the form of an external object writes the empty list
        return w.empty("Attributes", "");
    }
    w.open("Attributes", "");
    for i in 0..num(a.get(1)).unwrap_or(0.0) as usize {
        let Some(r) = list(a.get(2 + i)).cloned() else { continue };
        let id = js_opt(at_c(&r, &[1, 0]));
        w.open("Attribute", &format!(" name=\"{}\" id=\"{id}\"", esc_attr(s_of(r.get(3)).unwrap_or(""))));
        w.local("Title", r.get(4), "", None);
        type_xml(ctx, w, r.get(5), "Type", "");
        roles_xml(ctx, w, "View", r.get(6));
        roles_xml(ctx, w, "Edit", r.get(7));
        if is(r.get(10), "1") {
            w.leaf("MainAttribute", "true");
        }
        if is(r.get(11), "1") {
            w.leaf("SavedData", "true");
        }
        if is(r.get(12), "1") {
            w.leaf("FillCheck", "ShowError");
        }
        let is_list = holds(&r[..r.len().min(8)], LIST_TYPE);
        if !is_list {
            use_always_xml(ctx, w, &r);
        }
        save_xml(ctx, w, &r);
        let option_at = 15 + if digits(tok(r.get(13))) { tok(r.get(13)).parse::<usize>().unwrap_or(0) } else { 0 };
        let item = ctx.attr(&id).cloned();
        if is_list {
            let fo_cell = r.get(option_at).cloned();
            let mut before = |ctx: &mut Ctx, w: &mut W| {
                functional_options_xml(ctx, w, fo_cell.as_ref());
                attribute_columns_xml(ctx, w, item.clone(), true);
            };
            if !super::listset::list_settings_xml(ctx, w, &r, &mut before) {
                if ctx.opts.hooks.is_none() {
                    ctx.note(format!("{}: настройки динамического списка пока не переводятся", s_of(r.get(3)).unwrap_or("")));
                }
                before(ctx, w);
            }
            use_always_xml(ctx, w, &r);
        } else {
            functional_options_xml(ctx, w, r.get(option_at));
            attribute_columns_xml(ctx, w, item, false);
            let settings = r.get(option_at - 1);
            let kind = list(settings).and_then(|s| s_of(s.get(2)));
            match kind {
                Some("Moxel") => spreadsheet_attribute_settings(ctx, w, &r, settings),
                Some("Chart") => chart_attribute_settings(ctx, w, &r, settings),
                Some("Planner") => planner_attribute_settings(ctx, w, &r, settings),
                Some(k @ ("GanttChart" | "Flowchart" | "GraphicalSchema")) => {
                    ctx.note(format!("{}.Settings ({k}) пока не переводятся", s_of(r.get(3)).unwrap_or("")));
                }
                _ => value_list_settings_xml(ctx, w, &r, settings),
            }
        }
        w.close("Attribute");
    }
    if let Some(app) = app_lines {
        w.open("ConditionalAppearance", "");
        let pd = "\t".repeat(w.d);
        for l in app {
            w.lines.push(format!("{pd}{l}"));
        }
        w.close("ConditionalAppearance");
    }
    w.close("Attributes");
}

/// constantMember: a member of a constant's value ({2, {0, constant}, …}); the export writes none such.
pub fn constant_member(ctx: &Ctx, it: &[B]) -> bool {
    num(it.first()).unwrap_or(0.0) > 1.0
        && list(it.get(1)).is_some_and(|m| is(m.first(), "0") && m.get(1).and_then(|x| ctx.opts.ref_name(&js(x))).is_some_and(|n| n.starts_with("Constant.")))
}

/// The names of the configuration's objects a value refers to (style items of colours and fonts): id → full name.
fn names_in(ctx: &Ctx, v: &B) -> std::collections::HashMap<String, String> {
    let mut ids = Vec::new();
    uuids(v, &mut ids);
    ids.into_iter().filter_map(|id| ctx.opts.ref_name(&id).map(|n| (id, n))).collect()
}

/// A chart attribute: `{0, 1, "Chart", {"#", 3543ef08…, {11}, chart}}` → `<Settings xsi:type="d4p1:Chart">`
/// (v8-form-export.js: the chart of a spreadsheet's drawing, written by its writer).
fn chart_attribute_settings(ctx: &mut Ctx, w: &mut W, r: &[B], bag: Option<&B>) {
    let name = s_of(r.get(3)).unwrap_or("").to_string();
    let Some(stream) = list(bag).and_then(|b| b.get(3)).and_then(|v| list(Some(v))).and_then(|v| v.get(3)) else {
        return ctx.note(format!("{name}.Settings: неизвестная запись диаграммы"));
    };
    let names = names_in(ctx, stream);
    // the compatibility modes before 8.3 keep the older defaults of the chart (oldMode82)
    let old82 = ctx.opts.ext == Some(false) && ctx.opts.hooks.is_some() && ctx.opts.compat > 0 && ctx.opts.compat < 80300;
    let opts = crate::from_bin::chart::ChartOpts {
        names: Some(&names),
        compatibility: if old82 { ctx.opts.compat } else { 0 },
        spreadsheet_compatibility: if old82 { ctx.opts.compat } else { 0 },
        format: if ctx.opts.v85 { "85".into() } else { "83".into() },
        version: ctx.opts.version.clone(),
        tag: "Settings".into(),
        prefix: "d4p1".into(),
        default_language: String::new(),
        linked_spreadsheet_source: false,
        native_spreadsheet_chart: false,
    };
    match crate::from_bin::chart::chart_settings_xml(stream, w.d, None, None, &opts) {
        Ok(Some(lines)) => w.lines.extend(lines),
        Ok(None) => ctx.note(format!("{name}.Settings: неизвестная версия диаграммы")),
        Err(e) => ctx.note(format!("{name}.Settings: {e}")),
    }
}

/// A planner attribute: `{0, 1, "Planner", {"#", 43dc7f37…, {8, …}}}` → `<Settings xsi:type="pl:Planner">`.
fn planner_attribute_settings(ctx: &mut Ctx, w: &mut W, r: &[B], bag: Option<&B>) {
    let name = s_of(r.get(3)).unwrap_or("").to_string();
    let Some(value) = list(bag).and_then(|b| b.get(3)) else {
        return ctx.note(format!("{name}.Settings: неизвестная запись планировщика"));
    };
    let names = names_in(ctx, value);
    match crate::from_bin::planner::planner_xml(value, w.d, &names) {
        Ok(lines) => w.lines.extend(lines),
        Err(e) => ctx.note(format!("{name}.Settings: {e}")),
    }
}

/// spreadsheetAttributeSettings: a SpreadsheetDocument attribute's `<Settings>` (v8-template-xml.js spreadsheetSettings).
fn spreadsheet_attribute_settings(ctx: &mut Ctx, w: &mut W, r: &[B], bag: Option<&B>) {
    let name = s_of(r.get(3)).unwrap_or("").to_string();
    let value = list(bag).and_then(|b| b.get(3));
    let vl = list(value);
    let record = vl.filter(|v| s_of(v.first()) == Some("#") && is(v.get(1), "e603103e-a318-4edc-a014-b1c6cf94d49f")).and_then(|v| v.get(2));
    let Some(record) = record else {
        ctx.note(format!("{name}.Settings: неизвестная запись табличного документа"));
        return;
    };
    let mut ids = Vec::new();
    uuids(record, &mut ids);
    let mut names = std::collections::HashMap::new();
    let mut types = std::collections::HashMap::new();
    for id in ids {
        if let Some(n) = ctx.opts.ref_name(&id) {
            names.insert(id.clone(), n);
        }
        if let Some(t) = ctx.opts.type_name(&id) {
            types.insert(id.clone(), t.strip_prefix("cfg:").unwrap_or(&t).to_string());
        }
    }
    let opts = crate::from_bin::mxl::MxlOpts {
        format: if ctx.opts.v85 { "85".into() } else { "83".into() },
        names: Some(&names),
        types: Some(&types),
        ..Default::default()
    };
    match crate::from_bin::mxl::spreadsheet_settings(record, &opts, w.d + 1) {
        Ok((lines, notes)) => {
            w.open("Settings", " xmlns:mxl=\"http://v8.1c.ru/8.2/data/spreadsheet\" xsi:type=\"mxl:SpreadsheetDocument\"");
            w.lines.extend(lines);
            w.close("Settings");
            for n in notes {
                ctx.note(format!("{name}.Settings: {n}"));
            }
        }
        Err(e) => ctx.note(format!("{name}.Settings: {e}")),
    }
}

// ---------------------------------------------------------------- commands, parameters, interface

fn commands_xml(ctx: &mut Ctx, w: &mut W) {
    let Some(a) = list(ctx.tree.get(5)).cloned() else { return };
    if is(a.get(1), "0") {
        return;
    }
    w.open("Commands", "");
    for i in 0..num(a.get(1)).unwrap_or(0.0) as usize {
        let Some(r) = list(a.get(2 + i)).cloned() else { continue };
        let cname = s_of(r.get(2)).unwrap_or("").to_string();
        let attrs = format!(" name=\"{}\" id=\"{}\"", esc_attr(&cname), js_opt(at_c(&r, &[1, 0])));
        let before = w.lines.len();
        w.open("Command", &attrs);
        w.local("Title", r.get(3), "", None);
        w.local("ToolTip", r.get(4), "", None);
        roles_xml(ctx, w, "Use", r.get(5));
        if let Some(s) = shortcut_text(ctx, r.get(6)) {
            w.leaf("Shortcut", &s);
        }
        if let Some(pv) = picture_value(r.get(7), "Picture", ctx.opts.unresolved_type.is_some()) {
            picture_xml(w, &pv, "Picture");
            if let Some((n, data)) = pv.file {
                ctx.files.push((format!("Commands/{cname}/{n}"), data));
            }
        }
        // a plain form's command joined after the base handler keeps the handler in 17 or 18
        let after = if is(r.get(15), "2") { [r.get(17), r.get(18)].into_iter().find_map(|x| s_of(x).filter(|s| !s.is_empty())) } else { None };
        // a borrowed command: 15 and 16 say how its handler joins the base's: {1, 2} instead of it, {1, 0} before it,
        // {2, …, handler in 17 or 18} after it (the base form keeps the join too)
        let borrowed_cmd = (ctx.opts.adopted || ctx.opts.base_form) && r.get(15).is_some();
        if let Some(act) = s_of(r.get(8)).filter(|s| !s.is_empty()) {
            let joins = if borrowed_cmd && (is(r.get(15), "1") || is(r.get(15), "2")) { if is(r.get(16), "2") { "Override" } else { "Before" } } else { "" };
            if joins.is_empty() {
                w.leaf("Action", act);
            } else {
                w.leaf_a("Action", act, &format!(" callType=\"{joins}\""));
            }
        }
        if let Some(a) = after {
            if borrowed_cmd {
                w.leaf_a("Action", a, " callType=\"After\"");
            } else {
                w.leaf("Action", a);
            }
        }
        functional_options_xml(ctx, w, r.get(12));
        if let Some(rep) = match tok(r.get(9)) {
            "0" => Some("Text"),
            "1" => Some("Picture"),
            "2" => Some("TextPicture"),
            _ => None,
        } {
            w.leaf("Representation", rep);
        }
        if is(r.get(10), "1") {
            w.leaf("ModifiesSavedData", "true");
        }
        let crc = if matches!(r.get(17), Some(B::S(_) | B::B64(_))) { r.get(20) } else { r.get(18) };
        let v0 = tok(r.first());
        if is(crc, "1") || v0 == "7" || v0 == "8" {
            w.leaf("CurrentRowUse", "DontUse");
        } else if is(crc, "0") && (v0 == "11" || v0 == "9") {
            w.leaf("CurrentRowUse", "Use");
        }
        let t14 = js_opt(r.get(14));
        if v0 != "8" && !t14.starts_with('0') && digits(&t14) && matches!(r.get(14), Some(B::T(_))) {
            let n = ctx.items.get(&t14).cloned().unwrap_or_else(|| format!("{t14}:{ITEM}"));
            w.leaf_a("AssociatedTableElementId", &n, " xsi:type=\"xs:string\"");
        }
        if ctx.opts.v85 {
            if let Some(p) = match tok(r.get(19)) {
                "1" => Some("Create"),
                "2" => Some("Finish"),
                _ => None,
            } {
                w.leaf("ActionPurpose", p);
            }
            if v0 == "11" && r.len() == 21 {
                if let Some(s) = match tok(r.get(20)) {
                    "1" => Some("Use"),
                    "2" => Some("DontUse"),
                    _ => None,
                } {
                    w.leaf("SelectedRowsUse", s);
                }
            }
        }
        if w.lines.len() == before + 1 {
            w.lines.pop();
            w.d -= 1;
            w.empty("Command", &attrs);
        } else {
            w.close("Command");
        }
    }
    w.close("Commands");
}

fn parameters_xml(ctx: &mut Ctx, w: &mut W) {
    let Some(a) = list(ctx.tree.get(4)).cloned() else { return };
    if is(a.get(1), "0") || a.get(1).is_none() {
        return;
    }
    w.open("Parameters", "");
    for i in 0..num(a.get(1)).unwrap_or(0.0) as usize {
        let Some(r) = list(a.get(2 + i)).cloned() else { continue };
        w.open("Parameter", &format!(" name=\"{}\"", esc_attr(s_of(r.get(1)).unwrap_or(""))));
        type_xml(ctx, w, r.get(2), "Type", "");
        if is(r.get(3), "1") {
            w.leaf("KeyParameter", "true");
        }
        w.close("Parameter");
    }
    w.close("Parameters");
}

struct CiItem {
    cmd: String,
    ty: &'static str,
    attr: Option<String>,
    grp: Option<String>,
    index: String,
    hidden: bool,
    visible: B,
}

#[allow(clippy::neg_cmp_op_on_partial_ord)] // JS semantics: a NaN must fail the comparison too
fn command_interface_xml(ctx: &mut Ctx, w: &mut W) {
    let mut out: Vec<(&str, Vec<CiItem>)> = Vec::new();
    for (at, sec) in [(6, "NavigationPanel"), (7, "CommandBar")] {
        let Some(l) = list(ctx.tree.get(at)).cloned() else { continue };
        let n = num(l.get(1)).unwrap_or(0.0);
        if !(n > 0.0) {
            continue;
        }
        let mut items = Vec::new();
        for i in 0..n as usize {
            let Some(r) = list(l.get(2 + i)).filter(|r| is(r.first(), "3")).cloned() else {
                return ctx.note("CommandInterface: элемент");
            };
            let cell = list(r.get(2));
            let cmd: Option<String> = match cell {
                Some(c) if c.len() == 1 && digits(tok(c.first())) => Some(js(&c[0])),
                Some(c) if c.len() == 2 => {
                    let (n, u) = (js(&c[0]), js(&c[1]));
                    let rn = ctx.opts.ref_name(&u);
                    let parts = rn.as_deref().map_or(0, |r| r.split('.').count());
                    let kind = rn.as_deref().map(|r| r.split('.').next().unwrap().to_string()).unwrap_or_default();
                    if u == COMMAND && ctx.commands.contains_key(&n) {
                        Some(format!("Form.Command.{}", ctx.commands[&n]))
                    } else if n == "0" && parts == 2 && super::commands::open_command(&kind).is_some() {
                        Some(if !ctx.opts.has_std_commands(&u) { format!("{n}:{u}") } else { format!("{}.StandardCommand.{}", rn.as_ref().unwrap(), super::commands::open_command(&kind).unwrap()) })
                    } else if n == "0" && (rn.is_some() || learned_command(&u).is_none()) {
                        Some(rn.clone().unwrap_or_else(|| format!("{n}:{u}")))
                    } else if rn.is_some() && n != "0" && parts == 2 && (!ctx.opts.has_std_commands(&u) || !super::commands::object_gives_command(ctx, &u, rn.as_ref().unwrap(), &n)) {
                        Some(format!("{n}:{u}"))
                    } else if let Some(c) = rn.as_ref().and_then(|r| super::commands::object_command(r, &n)) {
                        Some(c)
                    } else if (n == "1" || n == "2") && rn.as_ref().is_some_and(|r| !r.starts_with("Catalog.")) {
                        Some(format!("{}.StandardCommand.{}", rn.as_ref().unwrap(), if n == "1" { "OpenByRecorder" } else { "CreateBasedOn" }))
                    } else if n.parse::<u32>().is_ok_and(|k| k >= 3) && rn.as_ref().is_some_and(|r| r.starts_with("InformationRegister.")) {
                        let k = n.parse::<usize>().unwrap_or(3) - 3;
                        Some(match ctx.opts.master_dimension(&u, k) {
                            Some(d) => format!("{}.StandardCommand.OpenByValue.{d}", rn.as_ref().unwrap()),
                            None => format!("{n}:{u}"),
                        })
                    } else if n == "0" && learned_command(&u).is_none() {
                        Some(format!("{n}:{u}"))
                    } else if n == "0" {
                        Some(format!("Form.StandardCommand.{}", learned_command(&u).unwrap()))
                    } else {
                        Some(format!("{n}:{u}"))
                    }
                }
                _ => None,
            };
            let g = list(r.get(5));
            let g1 = g.and_then(|g| g.get(1)).map(js).filter(|s| !s.is_empty() && s != "0");
            let grp = g1.as_ref().and_then(|u| tstr("CI_GROUPS", u).map(String::from).or_else(|| ctx.opts.ref_name(u)).or_else(|| is_uuid(u).then(|| u.clone())));
            if let (Some(g1), None) = (&g1, &grp) {
                return ctx.note(format!("CommandInterface: группа {g1}"));
            }
            let ty = match tok(r.get(4)) {
                "0" => Some("Auto"),
                "1" => Some("Added"),
                _ => None,
            };
            let path = list(r.get(3));
            let (Some(ty), Some(path)) = (ty, path) else {
                return ctx.note("CommandInterface: тип или реквизит");
            };
            let mut attr = None;
            if !is(path.first(), "0") {
                attr = data_path(ctx, r.get(3)).or_else(|| raw_data_path(ctx, r.get(3)));
                if attr.is_none() {
                    ctx.note(format!("CommandInterface.Attribute: {}", ser_opt(r.get(3))));
                }
            }
            let vis = r.get(8).cloned();
            let vis_ok = vis.as_ref().and_then(|v| v.list()).and_then(|v| list(v.get(1))).is_some_and(|v| v.len() >= 3);
            let (Some(cmd), true, true) = (cmd, vis_ok, is(r.get(7), "0") || is(r.get(7), "1")) else {
                return ctx.note("CommandInterface: видимость");
            };
            items.push(CiItem { cmd, ty, attr, grp, index: js_opt(r.get(6)), hidden: is(r.get(7), "0"), visible: vis.unwrap() });
        }
        out.push((sec, items));
    }
    if out.is_empty() {
        return;
    }
    w.open("CommandInterface", "");
    for (sec, items) in out {
        w.open(sec, "");
        for it in items {
            w.open("Item", "");
            w.leaf("Command", &it.cmd);
            w.leaf("Type", it.ty);
            if let Some(a) = &it.attr {
                w.leaf("Attribute", a);
            }
            if let Some(g) = &it.grp {
                w.leaf("CommandGroup", g);
            }
            if it.index != "0" {
                w.leaf("Index", &it.index);
            }
            if it.hidden {
                w.leaf("DefaultVisible", "false");
            }
            let roles = num(at(&it.visible, &[1, 2])).unwrap_or(0.0);
            if it.hidden || roles > 0.0 {
                roles_xml(ctx, w, "Visible", Some(&it.visible));
            }
            w.close("Item");
        }
        w.close(sec);
    }
    w.close("CommandInterface");
}

/// Form.ChildItemsTitleLocation of a form record 59: the enum's order (Auto, Left, LeftIfPossible, Top).
pub(crate) fn child_title_location(code: &str) -> Option<&'static str> {
    match code {
        "1" => Some("Left"),
        "2" => Some("LeftIfPossible"),
        "3" => Some("Top"),
        _ => None,
    }
}
