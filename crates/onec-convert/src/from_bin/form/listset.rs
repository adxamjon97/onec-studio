//! `<Settings xsi:type="DynamicList">` of a configuration's list (port of v8-form-export.js
//! listSettingsXml for a list over its main table whose settings parts hold no items; a manual query,
//! a server state or a part with items is not written here yet and keeps the list without settings).
use super::core::*;
use super::ctx::*;
use crate::to_bin::brace::B;
use crate::to_bin::form::data::t;

const NIL: &str = "00000000-0000-0000-0000-000000000000";
const SETTINGS_ROOTS: &[&str] = &["Filter", "DataParameterValues", "Order", "ConditionalAppearance", "GroupItems"];

pub fn virtual_table(kind: &str, cat: &str) -> Option<&'static str> {
    Some(match (kind, cat) {
        ("AccumulationRegister", "3") => "Balance",
        ("AccumulationRegister", "4") => "Turnovers",
        ("InformationRegister", "2") => "SliceFirst",
        ("InformationRegister", "3") => "SliceLast",
        ("AccountingRegister", "3") => "RecordsWithExtDimensions",
        ("AccountingRegister", "4") => "Balance",
        ("Task", "2") => "TasksByExecutive",
        _ => return None,
    })
}
fn dynamic_list_member(id: &str) -> Option<&'static str> {
    Some(match id {
        "-1" => "Order",
        "-2" => "Filter",
        "-3" => "Group",
        "-5" => "Parameters",
        "-6" => "SettingsComposer",
        _ => return None,
    })
}
fn b64_text(x: Option<&B>) -> Option<String> {
    let B::B64(s) = x? else { return None };
    let bytes = crate::from_bin::b64(s);
    Some(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').to_string())
}
/// a settings part of a list saved as a root without content
fn empty_settings_part(v: &B) -> bool {
    b64_text(v.list().and_then(|l| l.get(2))).is_some_and(|t| crate::re!(r"^[^<]*<\?xml[^>]*\?>\s*<[A-Za-z]+\b[^<>]*/>\s*$").is_match(&t))
}
/// the settings parts the record keeps as XML: root → it holds content
fn settings_parts(rec: &[B], out: &mut Vec<(String, bool)>) {
    for x in rec {
        if let B::L(l) = x {
            settings_parts(l, out);
            continue;
        }
        let Some(text) = b64_text(Some(x)) else { continue };
        let Some(m) = crate::re!(r"^<\?xml[^>]*\?>\s*<([A-Za-z]+)\b").captures(&text) else { continue };
        let root = m[1].to_string();
        if !SETTINGS_ROOTS.contains(&root.as_str()) || out.iter().any(|(r, _)| *r == root) {
            continue;
        }
        let lines: Vec<&str> = crate::re!(r"\r?\n").split(&text).skip(1).collect();
        let empty = lines.first().is_some_and(|l| l.ends_with("/>"));
        out.push((root, !empty));
    }
}
const ROOT_PREFIX: &[(&str, &str)] = &[
    ("http://v8.1c.ru/8.1/data/core", "v8"),
    ("http://v8.1c.ru/8.1/data-composition-system/core", "dcscor"),
    ("http://v8.1c.ru/8.1/data-composition-system/settings", "dcsset"),
    ("http://www.w3.org/2001/XMLSchema", "xs"),
    ("http://v8.1c.ru/8.1/data/enterprise/current-config", "cfg"),
    ("http://v8.1c.ru/8.1/data/enterprise", "ent"),
    ("http://v8.1c.ru/8.1/data/ui", "v8ui"),
    ("http://v8.1c.ru/8.3/xcf/readable", "xr"),
    ("http://v8.1c.ru/8.1/data/ui/fonts/system", "sys"),
    ("http://v8.1c.ru/8.1/data/ui/colors/web", "web"),
    ("http://v8.1c.ru/8.1/data/ui/colors/windows", "win"),
    ("http://v8.1c.ru/8.1/data/ui/style", "style"),
    ("http://v8.1c.ru/8.2/managed-application/logform", "lf"),
];
fn settings_root_tag(root: &str) -> Option<&'static str> {
    Some(match root {
        "Filter" => "dcsset:filter",
        "DataParameterValues" => "dcsset:dataParameters",
        "Order" => "dcsset:order",
        "ConditionalAppearance" => "dcsset:conditionalAppearance",
        "GroupItems" => "dcsset:groupItems",
        _ => return None,
    })
}
/// rootDecls: the prefix declarations of a root line, as a line of their own
fn root_decls(line: &str) -> String {
    let d: Vec<&str> = crate::re!(r#" xmlns:[A-Za-z][A-Za-z0-9]*="[^"]*""#).find_iter(line).map(|m| m.as_str()).collect();
    format!("<_{}>", d.concat())
}
pub fn root_decls_pub(line: &str) -> String {
    root_decls(line)
}
/// rootPrefixes: the namespaces a settings XML declares are used under the form root's prefixes
pub fn root_prefixes(lines: Vec<String>, v85: bool) -> Vec<String> {
    let re = crate::re!(r#" xmlns:([A-Za-z][A-Za-z0-9]*)="([^"]*)""#);
    let known = |uri: &str| -> Option<&'static str> {
        if v85 && uri == "http://v8.1c.ru/8.1/data/ui/colors/palette" {
            return Some("pal");
        }
        ROOT_PREFIX.iter().find(|(u, _)| *u == uri).map(|(_, p)| *p)
    };
    let mut map: Vec<(String, &'static str)> = Vec::new();
    lines
        .into_iter()
        .map(|l| {
            for c in re.captures_iter(&l) {
                let key = c[1].to_string();
                map.retain(|(k, _)| *k != key);
                if let Some(p) = known(&c[2]) {
                    map.push((key, p));
                }
            }
            if map.is_empty() {
                return l;
            }
            let l = re.replace_all(&l, |c: &regex::Captures| if known(&c[2]).is_some() { String::new() } else { c[0].to_string() }).into_owned();
            let keys: Vec<String> = map.iter().map(|(k, _)| regex::escape(k)).collect();
            let Ok(r) = crate::from_bin::dyn_re(&format!(r#"(^|[<\s"/>])({}):"#, keys.join("|"))) else { return l };
            r.replace_all(&l, |c: &regex::Captures| format!("{}{}:", &c[1], map.iter().find(|(k, _)| *k == c[2]).map(|(_, p)| *p).unwrap_or(""))).into_owned()
        })
        .collect()
}
/// localTypesPrefix: the namespace of primitive type names has a local prefix by its depth in Form.xml
pub fn local_types_prefix(line: String, depth: usize) -> String {
    let Some(c) = crate::re!(r#" xmlns:(d\d+p\d+)="http://v8\.1c\.ru/8\.2/data/types""#).captures(&line) else { return line };
    let old = c[1].to_string();
    let tabs = line.len() - line.trim_start_matches('\t').len();
    let prefix = format!("d{}p1", depth + tabs + 1);
    let l = line.replacen(&format!("xmlns:{old}="), &format!("xmlns:{prefix}="), 1);
    match crate::from_bin::dyn_re(&format!(r#"(^|[<\s"/>]){}:"#, regex::escape(&old))) {
        Ok(r) => r.replace_all(&l, |c: &regex::Captures| format!("{}{prefix}:", &c[1])).into_owned(),
        Err(_) => l,
    }
}
/// settingsTags: a settings XML under the form's prefixes; a style of the configuration by its name
pub fn settings_tags(ctx: &Ctx, lines: &[String], default_prefix: Option<&str>) -> Vec<String> {
    let core_ns = " xmlns=\"http://v8.1c.ru/8.1/data-composition-system/core\"";
    let open_re = crate::re!(r#"^(\t*)<([A-Za-z][A-Za-z0-9]*) xmlns="http://v8\.1c\.ru/8\.1/data-composition-system/core""#);
    let style_name = |id: &str| -> Option<String> {
        let n = if ctx.opts.ext == Some(true) && ctx.opts.version == "2.22" { ctx.opts.local_ref_name(id) } else { ctx.opts.ref_name(id) };
        n.map(|n| format!("style:{}", n.rsplit('.').next().unwrap_or("")))
    };
    let mut core: Option<String> = None;
    lines
        .iter()
        .map(|l| {
            let mut l = l.clone();
            let mut closing = 0; // 1: one-line core element, 2: the core element closes
            if core.is_none() {
                if let Some(c) = open_re.captures(&l) {
                    let (ind, tag) = (c[1].to_string(), c[2].to_string());
                    l = l.replacen(core_ns, "", 1);
                    if crate::re!(r"/>\s*$").is_match(&l) {
                        closing = 1;
                    } else {
                        core = Some(format!("{ind}</{tag}>"));
                    }
                }
            } else if core.as_deref() == Some(l.as_str()) {
                closing = 2;
            }
            let prefix = if core.is_some() || closing == 1 { Some("dcscor") } else { Some(default_prefix.unwrap_or("dcsset")) };
            let Some(prefix) = prefix.filter(|p| !p.is_empty()) else { return l };
            let x = crate::re!(r"<(/?)([A-Za-z][A-Za-z0-9]*)([ >/])").replace_all(&l, |c: &regex::Captures| format!("<{}{prefix}:{}{}", &c[1], &c[2], &c[3])).into_owned();
            // the lookahead of the original: a tag at the very end of the line is not renamed
            let x = crate::re!(r#"xsi:type="([A-Za-z][A-Za-z0-9]*)""#).replace_all(&x, |c: &regex::Captures| format!("xsi:type=\"{prefix}:{}\"", &c[1])).into_owned();
            let x = match crate::re!(r">0:([0-9a-f-]{36})<").captures(&x) {
                Some(c) => match style_name(&c[1]) {
                    Some(n) => x.replacen(&c[0], &format!(">{n}<"), 1),
                    None => x.clone(),
                },
                None => x,
            };
            let x = match crate::re!(r#"ref="0:([0-9a-f-]{36})""#).captures(&x) {
                Some(c) => match style_name(&c[1]) {
                    Some(n) => x.replacen(&c[0], &format!("ref=\"{}\"", super::core::esc_attr(&n)), 1),
                    None => x.clone(),
                },
                None => x,
            };
            if closing == 2 {
                core = None;
            }
            x
        })
        .collect()
}
fn list_collection_parameters(query: &str) -> std::collections::HashSet<String> {
    let q = crate::re!(r#""(?:""|[^"])*"|//[^\r\n]*"#).replace_all(query, "");
    crate::re!(r"(?i)(?:^|[^\p{L}\p{N}_.])(?:В|IN)\s*\(\s*&([\p{L}_][\p{L}\p{N}_]*)\s*\)").captures_iter(&q).map(|c| c[1].to_lowercase()).collect()
}
fn unused_collection_value(i: usize, lines: &[String], names: &std::collections::HashSet<String>) -> bool {
    let Some(v) = crate::re!(r#"^(\t+)<dcscor:value xsi:nil="true"/>$"#).captures(&lines[i]) else { return false };
    let indent = v[1].to_string();
    let parent = &indent[1..];
    let get = |k: isize| -> &str { if k < 0 { "" } else { lines.get(k as usize).map(String::as_str).unwrap_or("") } };
    let i = i as isize;
    let Some(n) = crate::re!(r"^\t+<dcscor:parameter>([\p{L}_][\p{L}\p{N}_]*)</dcscor:parameter>$").captures(get(i - 1)) else { return false };
    names.contains(&n[1].to_lowercase())
        && get(i - 3) == format!("{parent}<dcscor:item xsi:type=\"dcsset:SettingsParameterValue\">")
        && get(i - 2) == format!("{indent}<dcscor:use>false</dcscor:use>")
        && get(i + 1) == format!("{parent}</dcscor:item>")
}
/// settingsParts: the parts of the list's settings kept as XML, as the form writes them (empty: a root without content)
pub fn settings_part_lines(ctx: &Ctx, rec: &[B], depth: usize, query: Option<&str>) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    fn walk(ctx: &Ctx, a: &[B], depth: usize, query: Option<&str>, out: &mut Vec<(String, Vec<String>)>) {
        for x in a {
            if let B::L(l) = x {
                walk(ctx, l, depth, query, out);
                continue;
            }
            let Some(text) = b64_text(Some(x)) else { continue };
            let Some(m) = crate::re!(r"^<\?xml[^>]*\?>\s*<([A-Za-z]+)\b").captures(&text) else { continue };
            let root = m[1].to_string();
            let Some(tag) = settings_root_tag(&root) else { continue };
            if out.iter().any(|(r, _)| *r == root) {
                continue;
            }
            let lines: Vec<String> = crate::re!(r"\r?\n").split(&text).skip(1).map(String::from).collect();
            if lines.first().is_some_and(|l| l.ends_with("/>")) {
                out.push((root, Vec::new()));
                continue;
            }
            let mut body = Vec::new();
            for l in lines.iter().skip(1) {
                if crate::re!(r"^</[A-Za-z]+>$").is_match(l) {
                    break;
                }
                body.push(l.clone());
            }
            let part_depth = depth + usize::from(root == "GroupItems");
            let mut all = vec![root_decls(lines.first().map(String::as_str).unwrap_or("")), format!("<{tag}>")];
            all.extend(settings_tags(ctx, &body, None));
            all.push(format!("</{tag}>"));
            let mut res: Vec<String> = root_prefixes(all, ctx.opts.v85)
                .into_iter()
                .skip(1)
                .map(|l| local_types_prefix(l, part_depth))
                .map(|l| crate::re!(r#"^(\t*<dcscor:value) xsi:type="v8ui:Picture"/>$"#).replace(&l, "$1 xsi:type=\"xr:Picture\"/>").into_owned())
                .collect();
            if root == "DataParameterValues" {
                if let Some(q) = query {
                    let names = list_collection_parameters(q);
                    if !names.is_empty() {
                        let keep: Vec<bool> = (0..res.len()).map(|i| !unused_collection_value(i, &res, &names)).collect();
                        res = res.into_iter().zip(keep).filter(|(_, k)| *k).map(|(l, _)| l).collect();
                    }
                }
            }
            out.push((root, res));
        }
    }
    walk(ctx, rec, depth, query, &mut out);
    out
}
/// nestedGroupItems: each next grouping field nested in the one before
fn nested_group_items(lines: &[String]) -> Vec<String> {
    if lines.len() < 2 {
        return lines.to_vec();
    }
    let (head, tail) = (&lines[0], &lines[lines.len() - 1]);
    let mut items: Vec<Vec<String>> = Vec::new();
    let mut cur = false;
    for l in &lines[1..lines.len() - 1] {
        if crate::re!(r"^\t<dcsset:item[ >]").is_match(l) {
            items.push(vec![l.clone()]);
            cur = !l.ends_with("/>");
            continue;
        }
        if !cur {
            return lines.to_vec();
        }
        items.last_mut().unwrap().push(l.clone());
        if l == "\t</dcsset:item>" {
            cur = false;
        }
    }
    if items.len() < 2 || !items.iter().all(|x| x[0].contains("xsi:type=\"dcsset:GroupItemField\"")) {
        return lines.to_vec();
    }
    fn chain(k: usize, head: &str, tail: &str, items: &[Vec<String>]) -> Vec<String> {
        let mut out = vec![head.to_string()];
        out.extend(items[k].iter().cloned());
        out.push(tail.to_string());
        if k + 1 < items.len() {
            out.push("<dcsset:item xsi:type=\"dcsset:StructureItemGroup\">".into());
            out.extend(chain(k + 1, head, tail, items).into_iter().map(|l| format!("\t{l}")));
            out.push("</dcsset:item>".into());
        }
        out
    }
    chain(0, head, tail, &items)
}
/// the names of the record's properties in the order it keeps them (Object.keys of listProps)
fn prop_order(a: &[B], out: &mut Vec<String>) {
    for (i, x) in a.iter().enumerate() {
        if let B::L(l) = x {
            prop_order(l, out);
            continue;
        }
        if let (B::S(k), Some(B::L(_))) = (x, a.get(i + 1)) {
            if crate::re!(r"^[A-Z][A-Za-z0-9]+$").is_match(k) && !out.contains(k) {
                out.push(k.clone());
            }
        }
    }
}

/// Writes the list's UseAlways and Settings; false: nothing written, the caller writes what comes
/// before the settings itself.
fn datapath_std_english(name: &str) -> bool {
    t("STD_FIELD_NAMES").as_object().is_some_and(|m| m.values().any(|v| v.as_str() == Some(name)))
}

pub fn list_settings_xml(ctx: &mut Ctx, w: &mut W, rec: &[B], after_always: &mut dyn FnMut(&mut Ctx, &mut W)) -> bool {
    if ctx.opts.hooks.is_none() {
        return false;
    }
    let p = list_props(rec);
    let cell = |k: &str, i: usize| p.get(k).and_then(|v| list(Some(v))).and_then(|l| l.get(i)).map(js);
    let (Some(manual), Some(dyn_)) = (cell("ManualQuery", 1), cell("DynamicalDataSelection", 1)) else { return false };
    let ln = str_of(rec.get(3)).unwrap_or("").to_string();
    let mt = p.get("MainTable").and_then(|v| list(Some(v)));
    let cat = cell("MainTableCategory", 1);
    let has_table = mt.is_some_and(|m| m.len() >= 3 && js(&m[2]) != NIL) && cat.is_some();
    let mt2 = mt.and_then(|m| m.get(2)).map(js).unwrap_or_default();
    let cat1 = cat.clone().unwrap_or_default();
    // the fields and parameters the list declares itself (8.5 keeps them in the server state)
    let mut declared: Vec<crate::tree::parse::Element> = Vec::new();
    if let Some(st) = p.get("ServerState") {
        let doc = list(Some(st)).and_then(|l| str_of(l.get(1))).and_then(super::ctx::server_state_text).and_then(|x| crate::tree::parse::parse(&x).ok());
        match doc {
            Some(d) if !d.children.iter().any(|c| c.local != "Field" && c.local != "ExpressionField" && c.local != "Parameter") => {
                // a type by its id → its name, as the export writes it
                fn names(n: &mut crate::tree::parse::Element, ctx: &Ctx) -> bool {
                    if n.local == "TypeId" {
                        let id = n.text.trim().to_string();
                        let set = t("TYPE_SETS").get(&id).and_then(|v| v.as_str()).map(String::from);
                        let (tag, name) = match (ctx.opts.type_name(&id), set) {
                            (Some(x), _) => ("v8:Type", x),
                            (None, Some(x)) => ("v8:TypeSet", x),
                            _ => return false,
                        };
                        n.name = tag.into();
                        n.local = tag[3..].into();
                        n.text = name;
                        n.attrs.retain(|a| a.name != "xmlns");
                        return true;
                    }
                    n.children.iter_mut().all(|c| names(c, ctx))
                }
                let mut kids = d.children.clone();
                if !kids.iter_mut().all(|k| names(k, ctx)) {
                    ctx.note(format!("{ln}: состояние сервера динамического списка: неизвестный тип"));
                    return false;
                }
                declared = kids;
            }
            _ => {
                ctx.note(format!("{ln}: состояние сервера динамического списка пока не переводится"));
                return false;
            }
        }
    }
    let mut parts = Vec::new();
    settings_parts(rec, &mut parts);
    if ctx.opts.hooks.is_none() && parts.iter().any(|(_, content)| *content) {
        ctx.note(format!("{ln}: настройки динамического списка с отбором, порядком или оформлением пока не переводятся"));
        return false;
    }
    let mut name = if has_table { ctx.opts.ref_name(&mt2) } else { None };
    if let Some(n) = &name {
        if cat1 != "1" {
            let Some(v) = virtual_table(n.split('.').next().unwrap_or(""), &cat1) else {
                ctx.note(format!("{ln}: виртуальная таблица {cat1} у {n} неизвестна"));
                return false;
            };
            name = Some(format!("{n}.{v}"));
        }
    }
    if has_table && name.is_none() {
        if !is_uuid(&mt2) || !digits(&cat1) {
            return false;
        }
        name = Some(format!("{cat1}:{mt2}"));
    }
    // the fields the list always reads: ReqMapFieldId<n> = the id of a field of the field table
    let attribute = rec.get(1).and_then(|r| list(Some(r))).and_then(|r| r.first()).map(js).unwrap_or_default();
    let own = ctx.attr(&attribute).cloned();
    let fields = own.as_ref().and_then(|o| o.fields.clone());
    let mut always: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut ri = 0;
    while let Some(v) = p.get(&format!("ReqMapFieldId{ri}")) {
        ri += 1;
        let rid = list(Some(v)).and_then(|l| l.get(1)).map(js).unwrap_or_default();
        if !seen.insert(rid.clone()) {
            continue;
        }
        let mut fname = fields.as_ref().and_then(|f| f.get(&rid)).map(String::from).or_else(|| {
            if rid == "10000000" {
                Some("DefaultPicture".into())
            } else {
                dynamic_list_member(&rid).map(String::from)
            }
        });
        if fname.is_none() && rid == "1000000001" && cat1 == "1"
            && ctx.opts.ref_name(&mt2).is_some_and(|n| n.starts_with("Catalog."))
            && ctx.opts.table_has_field(&mt2, "DeletionMark") == Some(true)
        {
            always.push(format!("{ln}.DeletionMark"));
            continue;
        }
        let first_id = fname.as_ref().and_then(|n| fields.as_ref().and_then(|f| f.map.iter().find(|(_, x)| x == n).map(|(id, _)| id.clone())));
        let displaced = first_id.is_some_and(|f| f != rid);
        let in_fields = fields.as_ref().and_then(|f| f.get(&rid)).is_some();
        let secondary = fields.as_ref().and_then(|x| x.second.get(&rid)).cloned();
        let projected = match (&own, &fname) {
            (Some(o), Some(f)) if !displaced && in_fields => super::listproj::projected_list_field_case(ctx, o, f, secondary.as_deref()),
            _ => None,
        };
        if !displaced && in_fields {
            if let Some(pc) = &projected {
                fname = Some(pc.clone());
            } else if let Some(o) = own.as_ref().and_then(|o| o.fields.as_ref()).and_then(|f| f.get(&rid)) {
                fname = Some(o.to_string());
            }
        }
        let unavailable = match &fname {
            Some(f) if Some(f.as_str()) == dynamic_list_member(&rid) => false,
            Some(_) if displaced => true,
            Some(f) if projected.is_none() => {
                let props = super::listproj::Props { lp: p.clone() };
                super::listproj::required_list_field_unavailable(ctx, own.as_ref(), &props, f, secondary.as_deref())
            }
            _ => false,
        };
        if !unavailable {
            if let (Some(o), Some(f)) = (&own, &fname) {
                if let Some(i) = super::listproj::list_implicit_catalog_field(ctx, o, f).filter(|i| !i.is_empty()) {
                    fname = Some(i);
                }
            }
        }
        let Some(f) = fname else {
            if rid != "0" {
                ctx.note(format!("UseAlways: поле {rid}"));
            }
            continue;
        };
        let sec = if unavailable && (!own.as_ref().is_some_and(|o| o.manual) || datapath_std_english(&f)) { fields.as_ref().and_then(|x| x.second.get(&rid)).cloned() } else { None };
        let f = crate::re!(r"^\[[^\]]*\]\.").replace(&f, "").to_string();
        always.push(format!("{}{ln}.{f}{}", if unavailable { "~" } else { "" }, sec.map(|s| format!("~{ln}.{s}")).unwrap_or_default()));
    }
    if !always.is_empty() {
        always.sort();
        w.open("UseAlways", "");
        for f in &always {
            w.leaf("Field", f);
        }
        w.close("UseAlways");
    }
    after_always(ctx, w);
    w.open("Settings", " xsi:type=\"DynamicList\"");
    if cell("AutoFillAvailableFields", 1).as_deref() == Some("0") {
        w.leaf("AutoFillAvailableFields", "false");
    }
    w.leaf("ManualQuery", if manual == "1" { "true" } else { "false" });
    w.leaf("DynamicDataRead", if dyn_ == "1" { "false" } else { "true" });
    if let Some(q) = p.get("QueryText").and_then(|v| list(Some(v))).and_then(|l| str_of(l.get(1))).filter(|q| !q.is_empty()) {
        w.leaf("QueryText", q);
    }
    for n in &declared {
        match n.local.as_str() {
            "Field" => put_node(w, n, "Field", &attrs_of(n)),
            "ExpressionField" => put_node(w, n, "CalculatedField", ""),
            _ => put_node(w, n, "Parameter", ""),
        }
    }
    // the main table and the key come after the fields and parameters the list declares (the export's order)
    if let Some(n) = &name {
        w.leaf("MainTable", n);
    }
    if let Some(k) = cell("KeyType", 1).and_then(|k| match k.as_str() {
        "1" => Some("FieldValue"),
        "2" => Some("RowKey"),
        "3" => Some("RowNumber"),
        _ => None,
    }) {
        w.leaf("KeyType", k);
    }
    if let Some(kl) = p.get("KeyFields").and_then(|v| list(Some(v))).and_then(|l| list(l.get(2))) {
        for k in kl.iter().skip(1) {
            if let Some(s) = list(Some(k)).and_then(|k| str_of(k.get(1))) {
                w.leaf("KeyField", s);
            }
        }
    }
    let mut order = Vec::new();
    prop_order(rec, &mut order);
    for k in order.iter().filter(|k| *k == "GetInvisibleFieldPresentations" || *k == "AutoSaveUserSettings") {
        if cell(k, 1).as_deref() == Some("0") {
            w.leaf(k, "false");
        }
    }
    let presentation = p.get("GroupSelectedSettingPresentation").and_then(|v| list(Some(v))).and_then(|l| list(l.get(2)));
    let has_presentation = presentation.is_some_and(|l| num(l.first()).unwrap_or(0.0) > 0.0);
    let empty = |k: &str| p.get(k).is_some_and(empty_settings_part);
    if p.contains_key("GroupSelectedSettingViewMode") && !has_presentation && (!p.contains_key("Group") || empty("Group"))
        && (!p.contains_key("DataParameters") || empty("DataParameters"))
        && ["Filter", "Order", "Appearance"].iter().all(|n| empty(n))
    {
        w.empty("ListSettings", "");
        w.close("Settings");
        return true;
    }
    w.open("ListSettings", "");
    let query = if manual == "1" { p.get("QueryText").and_then(|v| list(Some(v))).and_then(|l| str_of(l.get(1))).map(String::from) } else { None };
    let plines = settings_part_lines(ctx, rec, w.d, query.as_deref());
    let legacy_settings = ctx.opts.compat > 0 && ctx.opts.compat < 80300;
    let legacy_list_defaults = is(at_c(&ctx.tree, &[1, 0]), "28") && ctx.opts.compat >= 80300 && ctx.opts.compat <= 80308;
    let legacy_implicit = !p.contains_key("AutoSaveUserSettings");
    let part = |w: &mut W, root: &str, tag: &str, id: &str| {
        if let Some((_, lines)) = plines.iter().find(|(r, _)| r == root) {
            let mut lines = lines.clone();
            if root == "DataParameterValues" && ctx.opts.v85 {
                lines = drop_unset_parameters(lines);
            }
            if root == "Filter" {
                let normalize = ctx.opts.ext == Some(false) && (ctx.opts.v85 || legacy_settings);
                let explicit_id = lines.iter().any(|l| crate::re!(r"^\t<dcsset:userSettingID>[^<]+").is_match(l));
                lines.retain(|l| {
                    if crate::re!(r#"^\s*<dcsset:right xsi:type="dcscor:DesignTimeValue"/>$"#).is_match(l) {
                        return false;
                    }
                    if !normalize || !l.starts_with("\t<dcsset:viewMode>") {
                        return true;
                    }
                    !(legacy_settings && !explicit_id) && l != "\t<dcsset:viewMode>QuickAccess</dcsset:viewMode>"
                });
            }
            let write_defaults = match root {
                "Filter" => legacy_list_defaults || legacy_settings && ctx.opts.ext == Some(false),
                "Order" => legacy_settings || legacy_list_defaults || legacy_implicit,
                "ConditionalAppearance" => legacy_settings || legacy_list_defaults || legacy_implicit,
                _ => false,
            };
            if write_defaults && lines.iter().any(|l| l.contains("<dcsset:item")) && !lines.iter().any(|l| crate::re!(r"^\t<dcsset:(viewMode|userSettingID)>").is_match(l)) && !lines.is_empty() {
                let end = lines.len() - 1;
                lines.insert(end, format!("\t<dcsset:userSettingID>{id}</dcsset:userSettingID>"));
                lines.insert(end, "\t<dcsset:viewMode>Normal</dcsset:viewMode>".into());
            }
            let pd = "\t".repeat(w.d);
            for l in lines {
                w.lines.push(format!("{pd}{l}"));
            }
            return;
        }
        let key = if root == "ConditionalAppearance" { "Appearance" } else { root };
        if let Some(own) = p.get(key).and_then(|v| b64_text(list(Some(v)).and_then(|l| l.get(2)))) {
            let vm = crate::re!(r"<viewMode>([^<]+)<").captures(&own).map(|c| c[1].to_string());
            let uid = crate::re!(r"<userSettingID>([^<]+)<").captures(&own).map(|c| c[1].to_string());
            if vm.is_none() && uid.is_none() {
                return;
            }
            w.open(tag, "");
            if let Some(v) = vm {
                w.leaf("dcsset:viewMode", &v);
            }
            if let Some(u) = uid {
                w.leaf("dcsset:userSettingID", &u);
            }
            w.close(tag);
            return;
        }
        w.open(tag, "");
        w.leaf("dcsset:viewMode", "Normal");
        w.leaf("dcsset:userSettingID", id);
        w.close(tag);
    };
    part(w, "Filter", "dcsset:filter", "dfcece9d-5077-440b-b6b3-45a5cb4538eb");
    if plines.iter().any(|(r, _)| r == "DataParameterValues") {
        part(w, "DataParameterValues", "dcsset:dataParameters", "");
    }
    part(w, "Order", "dcsset:order", "88619765-ccb3-46c6-ac52-38e9c992ebd4");
    part(w, "ConditionalAppearance", "dcsset:conditionalAppearance", "b75fecce-942b-4aed-abc9-e6a02e460fb3");
    let group_items = plines.iter().find(|(r, _)| r == "GroupItems").map(|(_, l)| l.clone()).filter(|l| l.len() > 1);
    let has_group_items = group_items.is_some();
    if let Some(gi) = group_items {
        w.open("dcsset:item", " xsi:type=\"dcsset:StructureItemGroup\"");
        let pad = "\t".repeat(w.d);
        for l in nested_group_items(&gi) {
            w.lines.push(format!("{pad}{l}"));
        }
        w.close("dcsset:item");
    }
    let gvm = p.get("GroupSelectedSettingViewMode").and_then(|v| list(Some(v)));
    let write_group_defaults = !legacy_settings;
    if gvm.map_or(write_group_defaults, |g| g.get(1).map(js).as_deref() == Some("0")) {
        w.leaf("dcsset:itemsViewMode", "Normal");
    }
    match p.get("GroupSelectedSettingId").and_then(|v| list(Some(v))) {
        Some(g) => {
            if let Some(s) = str_of(g.get(1)).filter(|s| !s.is_empty()) {
                w.leaf("dcsset:itemsUserSettingID", s);
            }
        }
        None => {
            if write_group_defaults && (!has_group_items || legacy_implicit) {
                w.leaf("dcsset:itemsUserSettingID", "911b6018-f537-43e8-a417-da56b22f9aec");
            }
        }
    }
    if let Some(pr) = presentation.filter(|_| has_presentation) {
        w.open("dcsset:itemsUserSettingPresentation", " xsi:type=\"v8:LocalStringType\"");
        for li in 0..num(pr.first()).unwrap_or(0.0) as usize {
            let (Some(lang), Some(content)) = (str_of(pr.get(1 + li * 2)), str_of(pr.get(2 + li * 2))) else { continue };
            w.open("v8:item", "");
            w.leaf("v8:lang", lang);
            w.leaf("v8:content", content);
            w.close("v8:item");
        }
        w.close("dcsset:itemsUserSettingPresentation");
    }
    w.close("ListSettings");
    w.close("Settings");
    true
}

// the prefixes of the form's root for the namespaces the state declares itself (d3p1 → v8)
pub(crate) fn std_name(n: &crate::tree::parse::Element, name: &str) -> String {
    // an element in a default namespace of its own (<Type xmlns="…/data/core">) takes the prefix of the form's root:
    // in the form the default namespace is logform, and ibcmd rejects <Type> there (ED-8)
    let (p, local) = match name.split_once(':') {
        Some(x) => x,
        None if name == n.name && !n.ns.is_empty() => ("", name),
        None => return name.to_string(),
    };
    let prefix = match n.nsmap.get(p).map(String::as_str) {
        Some("http://v8.1c.ru/8.1/data/core") => "v8",
        Some("http://v8.1c.ru/8.1/data-composition-system/schema") => "dcssch",
        Some("http://v8.1c.ru/8.1/data-composition-system/core") => "dcscor",
        Some("http://v8.1c.ru/8.1/data-composition-system/settings") => "dcsset",
        Some("http://www.w3.org/2001/XMLSchema") => "xs",
        Some("http://www.w3.org/2001/XMLSchema-instance") => "xsi",
        _ if p.is_empty() => return local.to_string(),
        _ => p,
    };
    format!("{prefix}:{local}")
}
pub(crate) fn attrs_of(n: &crate::tree::parse::Element) -> String {
    n.attrs
        .iter()
        .filter(|a| !a.name.starts_with("xmlns"))
        .map(|a| {
            let v = if a.name == "xsi:type" { std_name(n, &a.value) } else { a.value.clone() };
            format!(" {}=\"{}\"", std_name(n, &a.name), v)
        })
        .collect()
}
pub(crate) fn put_node(w: &mut W, n: &crate::tree::parse::Element, tag: &str, attrs: &str) {
    // an empty value of a reference parameter: the export writes it nil, as in a schema of its own
    if n.children.is_empty() && n.text.is_empty() && attrs == " xsi:type=\"dcscor:DesignTimeValue\"" {
        w.empty(tag, " xsi:nil=\"true\"");
        return;
    }
    if n.children.is_empty() {
        if n.text.is_empty() {
            w.empty(tag, attrs);
        } else {
            w.leaf_a(tag, &n.text, attrs);
        }
        return;
    }
    w.open(tag, attrs);
    for c in &n.children {
        let name = if c.name.starts_with("v8:") { c.name.clone() } else { std_name(c, &c.name) };
        put_node(w, c, &name, &attrs_of(c));
    }
    w.close(tag);
}

/// 8.5 does not export a data parameter that is off and has no value: `<dcsset:dataParameters/>` stays.
fn drop_unset_parameters(lines: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        let t = |k: usize| lines.get(i + k).map(|l| l.trim()).unwrap_or("");
        if t(0) == r#"<dcscor:item xsi:type="dcsset:SettingsParameterValue">"# && t(1) == "<dcscor:use>false</dcscor:use>"
            && t(2).starts_with("<dcscor:parameter>") && t(3) == r#"<dcscor:value xsi:nil="true"/>"# && t(4) == "</dcscor:item>"
        {
            i += 5;
            continue;
        }
        out.push(lines[i].clone());
        i += 1;
    }
    if out.len() == 2 && out[0].trim() == "<dcsset:dataParameters>" && out[1].trim() == "</dcsset:dataParameters>" {
        let pad: String = out[0].chars().take_while(|c| *c == '\t').collect();
        return vec![format!("{pad}<dcsset:dataParameters/>")];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ED-8c: 8.5 drops a data parameter that is off and has no value, and keeps the empty element.
    #[test]
    fn unset_data_parameter_is_dropped() {
        let l = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let lines = l(&[
            "\t<dcsset:dataParameters>",
            "\t\t<dcscor:item xsi:type=\"dcsset:SettingsParameterValue\">",
            "\t\t\t<dcscor:use>false</dcscor:use>",
            "\t\t\t<dcscor:parameter>Склад</dcscor:parameter>",
            "\t\t\t<dcscor:value xsi:nil=\"true\"/>",
            "\t\t</dcscor:item>",
            "\t</dcsset:dataParameters>",
        ]);
        assert_eq!(drop_unset_parameters(lines), l(&["\t<dcsset:dataParameters/>"]));
        // a parameter with a value stays
        let kept = l(&[
            "\t<dcsset:dataParameters>",
            "\t\t<dcscor:item xsi:type=\"dcsset:SettingsParameterValue\">",
            "\t\t\t<dcscor:use>false</dcscor:use>",
            "\t\t\t<dcscor:parameter>Склад</dcscor:parameter>",
            "\t\t\t<dcscor:value xsi:type=\"xs:boolean\">true</dcscor:value>",
            "\t\t</dcscor:item>",
            "\t</dcsset:dataParameters>",
        ]);
        assert_eq!(drop_unset_parameters(kept.clone()), kept);
    }

    /// ED-8: a parameter a dynamic list declares in its server state (8.5) keeps its type in the namespace v8.
    /// Without the prefix ibcmd 8.5.4 rejects the form: «Ошибка преобразования данных XDTO: … TypeDescription».
    #[test]
    fn declared_parameter_type_keeps_v8_prefix() {
        let x = r#"<State xmlns="http://v8.1c.ru/8.1/data-composition-system/schema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:dcscor="http://v8.1c.ru/8.1/data-composition-system/core"><Parameter><name>Дата</name><valueType><Type xmlns="http://v8.1c.ru/8.1/data/core">xs:dateTime</Type><DateQualifiers xmlns="http://v8.1c.ru/8.1/data/core"><DateFractions>DateTime</DateFractions></DateQualifiers></valueType><value xsi:type="dcscor:DesignTimeValue"/></Parameter></State>"#;
        let d = crate::tree::parse::parse(x).unwrap();
        let mut w = W { lines: vec![], d: 0 };
        put_node(&mut w, &d.children[0], "Parameter", "");
        let out = w.lines.join("\n");
        assert!(out.contains("<dcssch:valueType>\n\t\t<v8:Type>xs:dateTime</v8:Type>"), "{out}");
        assert!(out.contains("<v8:DateQualifiers>\n\t\t\t<v8:DateFractions>DateTime</v8:DateFractions>"), "{out}");
        assert!(out.contains("<dcssch:value xsi:nil=\"true\"/>"), "{out}");
        assert!(!out.contains("<Type>") && !out.contains("<DateQualifiers>"), "{out}");
    }
}
