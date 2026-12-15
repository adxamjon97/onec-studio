//! An external data processor or report (.epf/.erf) built without the platform
//! (port of `buildExternal`, v8conv web/v8-build.js).
//!
//! Not built yet (each one is reported, never guessed): managed forms, spreadsheet,
//! data composition, geographical and graphical templates.
use super::brace::{self, br, brace, count, s, B};
use super::files::{b64, new_id, with_bom, Data, Files};
use super::tables::table;
use super::values::*;
use crate::container::format::{deflate, Container, Entry};
use crate::tree::parse::{self, Element};
use anyhow::{bail, Result};
use regex::Regex;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

// ---------------------------------------------------------------- declarative tables

struct Groups {
    attributes: &'static str,
    tabular: &'static str,
    forms: &'static str,
    templates: &'static str,
    ts_attributes: &'static str,
}

/// The kinds of external objects: class id and the ids of their child groups.
fn kind_of(kind: &str) -> Option<(&'static str, Groups)> {
    match kind {
        "ExternalDataProcessor" => Some((
            "c3831ec8-d8d5-4f93-8a22-f9bfae07327f",
            Groups {
                attributes: "ec6bb5e5-b7a8-4d75-bec9-658107a699cf",
                tabular: "2bcef0d1-0981-11d6-b9b8-0050bae0a95d",
                forms: "d5b0e5ed-256d-401c-9c36-f630cafd8a62",
                templates: "3daea016-69b7-4ed4-9453-127911372fe6",
                ts_attributes: "5d24a9d1-098e-11d6-b9b8-0050bae0a95d",
            },
        )),
        "ExternalReport" => Some((
            "e41aff26-25cf-4bb6-b6c1-3f478a75f374",
            Groups {
                attributes: "7e7123e0-29e2-11d6-a3c7-0050bae0a776",
                tabular: "b077d780-29e2-11d6-a3c7-0050bae0a776",
                forms: "a3b368c0-29e2-11d6-a3c7-0050bae0a776",
                templates: "3daea016-69b7-4ed4-9453-127911372fe6",
                ts_attributes: "c339c860-29e2-11d6-a3c7-0050bae0a776",
            },
        )),
        _ => None,
    }
}

const STORAGE_CLASS: &str = "46b4cd97-fd13-4eaa-aba2-3bddd7699218";
const STYLE_CLASS: &str = "58848766-36ea-4076-8800-e91eb49590d7";
/// Form purposes: `{"#", PURPOSE, 1}` desktop, `2` mobile; `PURPOSE_NIL` an empty one.
const PURPOSE: &str = "1708fdaa-cbce-4289-b373-07a5a74bee91";
const PURPOSE_NIL: &str = "1708fdaa-cbce-4289-b373-07a5a74bee92";
const COMMON_FORM_CLASS: &str = "07ee8426-87f1-11d5-b99c-0050bae0a95d";

const TEMPLATE_TYPE: &[(&str, u8)] = &[
    ("SpreadsheetDocument", 0),
    ("BinaryData", 1),
    ("ActiveDocument", 2),
    ("HTMLDocument", 3),
    ("TextDocument", 4),
    ("GeographicalSchema", 5),
    ("DataCompositionSchema", 6),
    ("DataCompositionAppearanceTemplate", 7),
    ("GraphicalSchema", 8),
    ("AddIn", 9),
    ("AnalyticsSystemSchema", 10),
];

const CHECKING: &[(&str, &str)] = &[("DontCheck", "0"), ("ShowError", "1")];
const CHOICE_FOLDERS: &[(&str, &str)] =
    &[("Items", "0"), ("Folders", "1"), ("FoldersAndItems", "2")];
const QUICK_CHOICE: &[(&str, &str)] = &[("DontUse", "0"), ("Use", "1"), ("Auto", "2")];
const CREATE_ON_INPUT: &[(&str, &str)] = &[("Auto", "0"), ("DontUse", "1"), ("Use", "2")];
const CHOICE_HISTORY: &[(&str, &str)] = &[("Auto", "0"), ("DontUse", "1")];

/// The platform format of the build: 8.3.27 ("83"), 8.5.1 ("85"), 8.5.4 ("854").
/// An exact 8.3 release ("8.3.25") builds the 8.3 records with that release's stamp, as its ibcmd writes it.
fn version_stamp(format: &str) -> Option<String> {
    static REL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^8\.3\.(\d{1,2})$").unwrap());
    match format {
        "83" => Some("80327".into()),
        "85" => Some("80501".into()),
        "854" => Some("80504".into()),
        f => REL.captures(f).map(|m| format!("803{:02}", m[1].parse::<u32>().unwrap())),
    }
}

static UUID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$").unwrap()
});

// ---------------------------------------------------------------- result

pub struct Built {
    pub bytes: Vec<u8>,
    pub notes: Vec<String>,
    /// stream name -> stored bytes (before compression)
    pub streams: BTreeMap<String, Vec<u8>>,
}

// ---------------------------------------------------------------- generated types

#[derive(Clone)]
struct Generated {
    type_id: String,
    value_id: String,
    category: String,
}

fn generated_types(el: &Element) -> Vec<(String, Generated)> {
    kids(kid(Some(el), "InternalInfo"), "GeneratedType")
        .into_iter()
        .map(|g| {
            (
                format!("cfg:{}", g.attr("name").unwrap_or("")),
                Generated {
                    type_id: t(Some(g), "TypeId"),
                    value_id: t(Some(g), "ValueId"),
                    category: g.attr("category").unwrap_or("").into(),
                },
            )
        })
        .collect()
}

// ---------------------------------------------------------------- attributes

/// What a record needs to resolve references to the object's members and forms.
struct Refs<'a> {
    kind: &'a str,
    name: &'a str,
    by_name: &'a HashMap<String, String>,
    form_ids: &'a dyn Fn(&str) -> Option<String>,
    own: &'a OwnTypes,
}

impl Refs<'_> {
    /// A qualified metadata path -> member ids (and the row number code).
    fn members(&self, p: &str) -> Option<Vec<B>> {
        static KEPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^0:[0-9a-f-]{36}$").unwrap());
        if KEPT.is_match(p) {
            return Some(vec![br!["0", &p[2..]]]);
        }
        let head = format!("{}.{}.", self.kind, self.name);
        let rest = p.strip_prefix(&head)?;
        let parts: Vec<&str> = rest.split('.').collect();
        if parts.len() % 2 == 1 {
            return None;
        }
        let mut refs = Vec::new();
        let mut key = String::new();
        let mut i = 0;
        while i < parts.len() {
            if i == 2
                && parts.len() == 4
                && parts[0] == "TabularSection"
                && parts[i] == "StandardAttribute"
                && parts[i + 1] == "LineNumber"
            {
                refs.push(br!["-3"]);
                break;
            }
            if !key.is_empty() {
                key.push('.');
            }
            key.push_str(&format!("{}.{}", parts[i], parts[i + 1]));
            refs.push(br!["0", self.by_name.get(&key)?]);
            i += 2;
        }
        (!refs.is_empty()).then_some(refs)
    }

    fn form(&self, reference: &str) -> Option<String> {
        if reference.is_empty() {
            return Some(NIL.into());
        }
        static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f-]{36}$").unwrap());
        if ID.is_match(reference) {
            return Some(reference.into());
        }
        let prefix = format!("{}.{}.Form.", self.kind, self.name);
        (self.form_ids)(reference.strip_prefix(&prefix)?)
    }
}

/// One attribute record `{27, {2, nameBlock, pattern}, ...}`.
fn attribute_record(a: &Element, column: bool, notes: &mut Vec<String>, refs: &Refs) -> B {
    let p = a.kid("Properties");
    let name = t(p, "Name");
    let mut note = |m: String| notes.push(format!("Реквизит {name}: {m}"));
    let x = Prop::new(p, refs.own, &mut note);
    let members = |v: &str| refs.members(v);

    let choice_form = x.text("ChoiceForm");
    let choice_form_id = match choice_form.as_str() {
        "" => Some(NIL.to_string()),
        f => refs.form(f),
    };
    if choice_form_id.is_none() {
        x.note(format!("форма выбора {choice_form} не переводится"));
    }
    let type_link = link_by_type(x.kid("LinkByType"), &members);
    if type_link.is_none() {
        x.note("связь по типу не переводится");
    }
    let uuid = a.attr("uuid").unwrap_or("");

    brace! {27,
        {2, name_block(uuid, p), x.pattern("Type")},
        x.bool("PasswordMode"),
        x.local("Format"),
        x.local("ToolTip"),
        x.bool("MarkNegatives"),
        x.str("Mask"),
        x.bool("MultiLine"),
        x.value("MinValue"),
        x.value("MaxValue"),
        x.pick("ChoiceFoldersAndItems", CHOICE_FOLDERS),
        choice_form_id => {NIL},
        x.pick("QuickChoice", QUICK_CHOICE),
        x.pick("FillChecking", CHECKING),
        choice_parameter_links(&x, &members),
        type_link => {3, 0, 0},
        choice_parameter_values(&x),
        x.bool("ExtendedEdit"),
        x.local("EditFormat"),
        if column { x.value("FillValue") } else { brace! {"S", ""} },
        if column { x.bool("FillFromFillingValue") } else { B::from("0") },
        x.pick("CreateOnInput", CREATE_ON_INPUT),
        x.pick("ChoiceHistoryOnInput", CHOICE_HISTORY),
    }
}

/// `{5006, count, name, refCount, refs..., dontChange, ...}`
fn choice_parameter_links(x: &Prop, members: &Members) -> B {
    let links = x
        .kid("ChoiceParameterLinks")
        .map(|l| kids(Some(l), "Link"))
        .unwrap_or_default();
    let mut out = vec![B::from("5006"), B::from(links.len())];
    for l in links {
        let path = t(Some(l), "DataPath");
        let refs = choice_member_refs(&path, members).unwrap_or_else(|| {
            x.note(format!("связь параметров выбора {path}"));
            vec![]
        });
        out.push(s(t(Some(l), "Name")));
        out.push(B::from(refs.len()));
        out.extend(refs);
        out.push(B::from(if t(Some(l), "ValueChange") == "DontChange" {
            "1"
        } else {
            "0"
        }));
    }
    B::L(out)
}

/// `{0, count, name, value, ...}`
fn choice_parameter_values(x: &Prop) -> B {
    let items = x
        .kid("ChoiceParameters")
        .map(|l| kids(Some(l), "item"))
        .unwrap_or_default();
    let mut out = vec![B::from("0"), B::from(items.len())];
    for i in items {
        out.push(s(i.attr("name").unwrap_or("")));
        out.push(x.value_of(i.kid("value")));
    }
    B::L(out)
}

// ---- the standard attributes of a tabular section

static STANDARD: LazyLock<(Vec<B>, Element)> = LazyLock::new(|| {
    let shapes: Vec<B> = table("TS_STANDARD_SHAPES")
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| brace::parse(v.as_str()?).ok())
                .collect()
        })
        .unwrap_or_default();
    let xml: Vec<String> = table("TS_STANDARD_XML")
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    let src = xml.join("\n").replacen(
        "<StandardAttributes>",
        "<StandardAttributes xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">",
        1,
    );
    let line = parse::parse(&src)
        .ok()
        .and_then(|e| e.children.into_iter().next())
        .unwrap_or_default();
    (shapes, line)
});

fn bag_of(v: &mut B) -> Option<&mut Vec<B>> {
    v.list_mut()?.get_mut(1)?.list_mut()?.get_mut(4)?.list_mut()
}

fn line_rule(
    tag: &str,
) -> Option<(
    String,
    String,
    Option<serde_json::Map<String, serde_json::Value>>,
)> {
    let r = table("TS_LINE_PROPERTIES").get(tag)?.as_array()?;
    Some((
        r.first()?.as_str()?.into(),
        r.get(1)?.as_str()?.into(),
        r.get(2).and_then(|m| m.as_object()).cloned(),
    ))
}

fn esc_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
/// An element back to XML: a leaf keeps its text, an element with children only its children.
fn xml_of(el: &Element, depth: usize, rename: Option<&str>) -> String {
    let pad = "\t".repeat(depth);
    let name = rename.unwrap_or(&el.name);
    let a: String = el
        .attrs
        .iter()
        .filter(|a| !a.name.starts_with("xmlns"))
        .map(|a| {
            format!(
                " {}=\"{}\"",
                a.name,
                esc_text(&a.value).replace('"', "&quot;")
            )
        })
        .collect();
    if el.children.is_empty() {
        return if el.text.is_empty() {
            format!("{pad}<{name}{a}/>")
        } else {
            format!("{pad}<{name}{a}>{}</{name}>", esc_text(&el.text))
        };
    }
    let inner: Vec<String> = el
        .children
        .iter()
        .map(|k| xml_of(k, depth + 1, None))
        .collect();
    format!(
        "{pad}<{name}{a}>\r\n{}\r\n{pad}</{name}>",
        inner.join("\r\n")
    )
}

fn line_property(
    prop: &Element,
    kind: &str,
    map: Option<&serde_json::Map<String, serde_json::Value>>,
    baseline: &B,
    refs: &Refs,
) -> Option<B> {
    let value = prop.text.trim();
    let base = baseline.list()?;
    let b0 = base.first().cloned().unwrap_or(B::from(""));
    let b1 = base.get(1).cloned().unwrap_or(B::from(""));
    let members = |v: &str| refs.members(v);
    if kind == "value" {
        return external_value(prop, refs.own);
    }
    if !prop.attrs.is_empty() {
        return None;
    }
    match kind {
        "link-by-type" => return Some(br![b0, b1, link_by_type(Some(prop), &members)?]),
        "links" | "parameters" => {
            if !value.is_empty() {
                return None;
            }
            let data = if kind == "links" {
                let v = base.get(2)?.list()?.first()?.token()?.to_string();
                choice_links(prop, &v, &members)?
            } else {
                choice_parameters(prop, refs.own)?
            };
            return Some(br![b0, b1, data]);
        }
        "localized" => {
            let ok = value.is_empty()
                && prop.children.iter().all(|i| {
                    i.local == "item"
                        && i.text.trim().is_empty()
                        && i.attrs.is_empty()
                        && i.children.len() == 2
                        && ["lang", "content"].iter().all(|tg| {
                            i.kid(tg)
                                .is_some_and(|f| f.children.is_empty() && f.attrs.is_empty())
                        })
                });
            return ok.then(|| br![b0, b1, local_string(Some(prop))]);
        }
        _ => {}
    }
    if !prop.children.is_empty() {
        return None;
    }
    match kind {
        "form-reference" => {
            let id = refs.form(value)?;
            let first = base.get(2)?.list()?.first()?.clone();
            Some(br![b0, b1, br![first, id]])
        }
        "text" => Some(br![b0, s(prop.text.clone())]),
        "boolean" if value == "true" || value == "false" => {
            Some(br![b0, if value == "true" { "1" } else { "0" }])
        }
        _ => {
            let token = map?
                .iter()
                .find(|(_, v)| v.as_str() == Some(value))
                .map(|(k, _)| k.clone())?;
            Some(if kind == "typed-enum" {
                br![b0, b1.clone(), br![b1, token]]
            } else {
                br![b0, b1, token]
            })
        }
    }
}

fn standard_attributes(el: &Element, note: &mut dyn FnMut(String), refs: &Refs) -> B {
    let (shapes, line) = &*STANDARD;
    let Some(mut out) = shapes.first().cloned() else {
        return br!["0"];
    };
    if el.children.is_empty() {
        return out;
    }
    let row = &el.children[0];
    if el.children.len() != 1
        || row.local != "StandardAttribute"
        || row.attr("name") != Some("LineNumber")
    {
        note("неизвестный набор стандартных реквизитов".into());
        return out;
    }
    let bag_has =
        |o: &mut B, id: &str| bag_of(o).is_some_and(|b| b.iter().any(|x| x.token() == Some(id)));
    let needs_modern = row.children.iter().any(|p| {
        let Some((id, kind, _)) = line_rule(&p.local) else {
            return false;
        };
        (!bag_has(&mut out.clone(), &id) && p.text.trim() != t(Some(line), &p.local))
            || (kind == "links" && !p.children.is_empty())
    });
    if needs_modern {
        if let Some(m) = shapes
            .iter()
            .find(|v| brace::write_compact(v).contains(",{14,25,"))
        {
            out = m.clone();
        }
    }
    let mut seen = HashSet::new();
    for prop in &row.children {
        let tag = prop.local.clone();
        let rule = line_rule(&tag);
        if let (false, Some((id, kind, map))) = (seen.contains(&tag), &rule) {
            let bag = bag_of(&mut out);
            let slot = bag
                .as_ref()
                .and_then(|b| b.iter().position(|x| x.token() == Some(id)));
            if let (Some(bag), Some(slot)) = (bag, slot) {
                let baseline = bag[slot + 1].clone();
                if let Some(v) = line_property(prop, kind, map.as_ref(), &baseline, refs) {
                    bag[slot + 1] = v;
                    seen.insert(tag);
                    continue;
                }
            }
        }
        let default = line.kid(&tag);
        if seen.contains(&tag)
            || default.is_none()
            || xml_of(prop, 0, None) != xml_of(default.unwrap(), 0, Some(&prop.name))
        {
            note(format!("LineNumber: свойство {tag} не переведено"));
        }
        seen.insert(tag);
    }
    out
}

// ---------------------------------------------------------------- streams

/// A module: a small container of `info` and `text`.
fn module_stream(text: &str) -> Vec<u8> {
    let entries = vec![
        ("info", with_bom("{3,1,0,\"\",0}")),
        ("text", with_bom(&crlf(text))),
    ];
    raw_container(entries)
}

/// A nested container written uncompressed, with the current time.
fn raw_container(entries: Vec<(&str, Vec<u8>)>) -> Vec<u8> {
    let now = now_ticks();
    Container {
        block_size: 0x200,
        revision: 0,
        entries: entries
            .into_iter()
            .map(|(n, d)| Entry {
                name: n.into(),
                created: now,
                modified: now,
                data: d,
            })
            .collect(),
    }
    .serialize()
}

/// 1C time: 0.1 ms ticks from 0001-01-01, local wall clock.
pub fn now_ticks() -> u64 {
    const EPOCH_MS: u64 = 62_135_596_800_000;
    if super::files::test_mode() {
        return (1_767_225_600_000 + EPOCH_MS) * 10; // 2026-01-01 00:00 UTC
    }
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    (ms + EPOCH_MS) * 10
}

/// Fields with base64 parts written as the platform writes a binary template record.
pub fn binary_template_record(fields: &[B]) -> String {
    let body: Vec<String> = fields
        .iter()
        .map(|v| match v {
            B::B64(b) => {
                let mut data = String::new();
                let chars: Vec<char> = b.chars().collect();
                for (i, ch) in chars.chunks(64).enumerate() {
                    if i > 0 {
                        data.push_str("\r\r\n");
                    }
                    data.extend(ch);
                }
                if !b.is_empty() && b.len() % 64 == 0 {
                    data.push_str("\r\r\n");
                }
                format!("\r\n{{#base64:{data}}}")
            }
            other => brace::write(other),
        })
        .collect();
    let tail = if matches!(fields.last(), Some(B::B64(_))) {
        "\r\n"
    } else {
        ""
    };
    format!("{{{}{tail}}}", body.join(","))
}

fn html_resources(fields: &mut Vec<B>, files: &Files, prefix: &str) {
    let res: Vec<&String> = files.keys().filter(|f| f.starts_with(prefix)).collect();
    fields.push(B::from(res.len()));
    for f in res {
        fields.push(s(&f[prefix.len()..]));
        fields.push(B::from("1"));
        fields.push(B::B64(b64(&files[f].bytes())));
    }
}

/// A platform picture of a help page (`StdPicture.Name`) back to its link.
pub(crate) fn std_help_picture(name: &str) -> Option<String> {
    let find = |m: &serde_json::Value| m.as_object().and_then(|o| o.iter().find(|(_, v)| v.as_str() == Some(name)).map(|(k, _)| k.clone()));
    if let Some(code) = find(table("HELP_STD_PICTURES")) {
        return Some(format!("../../mdpicture/idn{code}"));
    }
    find(table("STD_PICTURE_UUID")).map(|id| format!("../../mdpicture/id{id}/{NIL}"))
}

/// The platform's pictures of a help page back to their links.
fn std_help_picture_page(page: &str) -> String {
    static SRC: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"src="StdPicture\.([^"/#]+)""#).unwrap());
    SRC.replace_all(page, |c: &regex::Captures| match std_help_picture(&c[1]) {
        Some(l) => format!("src=\"{l}\""),
        None => c[0].to_string(),
    })
    .into_owned()
}

fn crlf(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\r' && it.peek() == Some(&'\n') {
            continue;
        }
        if c == '\n' {
            out.push_str("\r\n");
        } else {
            out.push(c);
        }
    }
    out
}

fn help_stream(files: &Files, dir: &str, notes: &mut Vec<String>) -> Result<String> {
    help_stream_with(files, dir, notes, &std_help_picture_page)
}

/// The help stream (`Help.xml` + `Help/<lang>.html` + `Help/_files/`), each page through `page_links`.
pub(crate) fn help_stream_with(files: &Files, dir: &str, notes: &mut Vec<String>, page_links: &dyn Fn(&str) -> String) -> Result<String> {
    let help = parse::parse(&files[&format!("{dir}Help.xml")].text())?;
    let pages: Vec<&Element> = help.kids_named("Page").collect();
    let mut out = vec![B::from("5"), B::from(pages.len())];
    for p in pages {
        let lang = p.text.trim().to_string();
        let bytes = match files.get(&format!("{dir}Help/{lang}.html")) {
            Some(Data::Text(page)) => crlf(&page_links(page)).into_bytes(),
            Some(Data::Bin(b)) => b.clone(),
            None => {
                notes.push(format!("Справка: нет страницы {lang}"));
                vec![]
            }
        };
        out.push(s(lang));
        out.push(B::B64(b64(&bytes)));
    }
    html_resources(&mut out, files, &format!("{dir}Help/_files/"));
    Ok(binary_template_record(&out))
}

/// A template's content by its type, or None when it is not built (yet).
pub(crate) fn template_stream(
    ty: &str,
    files: &Files,
    dir: &str,
    name: &str,
    notes: &mut Vec<String>,
    refs: Option<&crate::to_bin::dcs::DcsRefs>,
) -> Option<Vec<u8>> {
    let ext = format!("{dir}Ext/");
    let get = |f: &str| files.get(&format!("{ext}{f}"));
    let out = match ty {
        "DataCompositionSchema" => {
            let x = get("Template.xml")?.text();
            let picture_file = |abs: &str| files.get(&format!("{ext}Template/{abs}")).map(|d| d.bytes());
            let own = crate::to_bin::dcs::DcsRefs { picture_file: Some(&picture_file), ..Default::default() };
            let merged = refs.map(|r| crate::to_bin::dcs::DcsRefs { types: r.types, style_id: r.style_id, common_picture_id: r.common_picture_id, picture_file: Some(&picture_file), v85: r.v85, xdto: r.xdto });
            match crate::to_bin::dcs::dcs_stream(&x, Some(merged.as_ref().unwrap_or(&own))) {
                Ok(b) => Some(b),
                Err(e) => {
                    notes.push(format!("Макет {name}: {e}"));
                    None
                }
            }
        }
        "DataCompositionAppearanceTemplate" => get("Template.xml").map(|d| with_bom(&d.text())),
        "TextDocument" => get("Template.txt").map(|d| d.bytes()),
        "ActiveDocument" => get("Template.bin").map(|d| d.bytes()),
        "BinaryData" | "AddIn" | "AnalyticsSystemSchema" => get("Template.bin").map(|d| {
            with_bom(&binary_template_record(&[
                B::from("1"),
                B::B64(b64(&d.bytes())),
            ]))
        }),
        "HTMLDocument" => {
            let x = get("Template.xml")?;
            let doc = parse::parse(&x.text()).ok()?;
            let pages: Vec<&Element> = doc.kids_named("Page").collect();
            let mut out = vec![B::from("5"), B::from(pages.len())];
            for p in pages {
                let lang = p.text.trim().to_string();
                let bytes = match files.get(&format!("{ext}Template/{lang}.html")) {
                    Some(Data::Text(t)) => crlf(t).into_bytes(),
                    Some(Data::Bin(b)) => b.clone(),
                    None => vec![],
                };
                out.push(s(lang));
                out.push(B::B64(b64(&bytes)));
            }
            html_resources(&mut out, files, &format!("{ext}Template/_files/"));
            Some(with_bom(&binary_template_record(&out)))
        }
        _ => {
            notes.push(format!("Макет {name} ({ty}) пока не собирается"));
            None
        }
    };
    if out.is_none()
        && ["Template.xml", "Template.txt", "Template.bin"]
            .iter()
            .any(|f| files.contains_key(&format!("{ext}{f}")))
    {
        notes.push(format!("Макет {name} не собран"));
    }
    out
}

// ---------------------------------------------------------------- copyinfo

/// One step of a path compares numbers as numbers, ids as text; numbers first.
fn cell(x: &str, y: &str) -> std::cmp::Ordering {
    let nx = x
        .trim_start_matches('-')
        .parse::<i64>()
        .ok()
        .filter(|_| !x.is_empty())
        .map(|_| x.parse::<i64>().unwrap());
    let ny = y
        .trim_start_matches('-')
        .parse::<i64>()
        .ok()
        .filter(|_| !y.is_empty())
        .map(|_| y.parse::<i64>().unwrap());
    match (nx, ny) {
        (Some(a), Some(b)) => a.cmp(&b),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        _ => x.cmp(y),
    }
}

struct CopyPath {
    steps: Vec<String>,
    type_id: String,
    tail: Vec<String>,
}
impl CopyPath {
    fn to_brace(&self) -> B {
        brace! {{..&self.steps}, &self.type_id, {..&self.tail}}
    }
}

fn copy_info(
    mut objects: Vec<(String, Vec<B>)>,
    mut types: Vec<[String; 3]>,
    mut paths: Vec<CopyPath>,
) -> B {
    objects.sort_by(|a, b| a.0.cmp(&b.0));
    types.sort_by(|a, b| a[0].cmp(&b[0]));
    paths.sort_by(|p, q| {
        for k in 0..p.steps.len().min(q.steps.len()) {
            let c = cell(&p.steps[k], &q.steps[k]);
            if c.is_ne() {
                return c;
            }
        }
        p.steps
            .len()
            .cmp(&q.steps.len())
            .then_with(|| p.type_id.cmp(&q.type_id))
    });
    if objects.is_empty() {
        return brace! {4, {0}, {0}, {0}, {0, 0}, {0}};
    }
    brace! {4,
        count! { for (id, rest) in objects { {&id, &id, rest.len(), ..rest} } },
        count! { for [a, b, c] in types { {a, b, c} } },
        count! { for p in (&paths) { p.to_brace() } },
        {0, 0},
        {0},
    }
}

// ---------------------------------------------------------------- the build

pub fn build_external(files: &Files, format: Option<&str>) -> Result<Built> {
    let mut notes: Vec<String> = Vec::new();
    let root_file = files
        .keys()
        .find(|k| !k.contains('/') && k.ends_with(".xml"))
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("Нет корневого файла выгрузки"))?;
    let md = parse::parse(&files[&root_file].text())?;
    let version = md.attr("version").unwrap_or("");
    let platform_format = format.map(String::from).unwrap_or_else(|| {
        match version {
            "2.22" => "854",
            "2.21" => "85",
            _ => "83",
        }
        .into()
    });
    let Some(stamp) = version_stamp(&platform_format) else {
        bail!("Неизвестный формат внешнего объекта: {platform_format}")
    };
    if version == "2.22" && platform_format != "854" {
        bail!("Выгрузка EPF/ERF 2.22 требует формат 854.");
    }
    let v854 = platform_format == "854";
    let format = if v854 { "85" } else if platform_format.starts_with("8.3.") { "83" } else { platform_format.as_str() };
    let obj = md
        .children
        .first()
        .ok_or_else(|| anyhow::anyhow!("пустая выгрузка"))?;
    let kind = obj.local.as_str();
    let Some((class, g)) = kind_of(kind) else {
        bail!("Не внешняя обработка и не отчёт: {kind}")
    };
    let props = obj.kid("Properties");
    let name = t(props, "Name");
    let base = format!("{}/", root_file.trim_end_matches(".xml"));
    let cont = kid(kid(Some(obj), "InternalInfo"), "ContainedObject");
    let main_id = obj.attr("uuid").unwrap_or("").to_string();
    let mut obj_id = t(cont, "ObjectId");
    if obj_id.is_empty() {
        obj_id = new_id();
    }

    let gen = generated_types(obj);
    let own: OwnTypes = gen
        .iter()
        .map(|(k, v)| (k.clone(), v.type_id.clone()))
        .collect();
    let obj_type = gen
        .iter()
        .find(|(k, _)| *k == format!("cfg:{kind}Object.{name}"))
        .map(|(_, v)| v.clone())
        .unwrap_or_else(|| Generated {
            type_id: new_id(),
            value_id: new_id(),
            category: String::new(),
        });
    let child = obj.kid("ChildObjects");
    let mut streams: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut copy_objects: Vec<(String, Vec<B>)> =
        vec![(obj_id.clone(), vec![brace! {class, s(&name)}])];
    let mut copy_types: Vec<[String; 3]> =
        vec![[obj_type.type_id.clone(), obj_id.clone(), "0".into()]];
    let mut copy_paths: Vec<CopyPath> = Vec::new();
    let mut row_number_of: HashMap<String, String> = HashMap::new();

    // members by their qualified names
    let mut by_name: HashMap<String, String> = HashMap::new();
    for a in kids(child, "Attribute") {
        by_name.insert(
            format!("Attribute.{}", t(a.kid("Properties"), "Name")),
            a.attr("uuid").unwrap_or("").into(),
        );
    }
    for ts in kids(child, "TabularSection") {
        let tn = format!("TabularSection.{}", t(ts.kid("Properties"), "Name"));
        by_name.insert(tn.clone(), ts.attr("uuid").unwrap_or("").into());
        for a in kids(ts.kid("ChildObjects"), "Attribute") {
            by_name.insert(
                format!("{tn}.Attribute.{}", t(a.kid("Properties"), "Name")),
                a.attr("uuid").unwrap_or("").into(),
            );
        }
    }

    // a member by its short name: the first of that name
    let mut member_ids: Vec<(String, String)> = Vec::new();
    {
        let mut add = |n: String, id: &str| {
            if !member_ids.iter().any(|(k, _)| *k == n) {
                member_ids.push((n, id.to_string()));
            }
        };
        for a in kids(child, "Attribute") {
            add(t(a.kid("Properties"), "Name"), a.attr("uuid").unwrap_or(""));
        }
        for ts in kids(child, "TabularSection") {
            add(t(ts.kid("Properties"), "Name"), ts.attr("uuid").unwrap_or(""));
            for a in kids(ts.kid("ChildObjects"), "Attribute") {
                add(t(a.kid("Properties"), "Name"), a.attr("uuid").unwrap_or(""));
            }
        }
    }

    // form descriptors (needed by attribute records for a choice form)
    let form_definition = |fname: &str| -> Option<Element> {
        let src = files.get(&format!("{base}Forms/{fname}.xml"))?;
        parse::parse(&src.text()).ok()?.children.into_iter().next()
    };
    let declared_forms: Vec<String> = kids(child, "Form")
        .iter()
        .map(|f| f.text.trim().to_string())
        .collect();
    let form_ref = |fname: &str| -> Option<String> {
        if !declared_forms.iter().any(|f| f == fname) {
            return None;
        }
        let d = form_definition(fname)?;
        let id = d.attr("uuid")?.to_string();
        (d.local == "Form"
            && t(d.kid("Properties"), "Name") == fname
            && UUID.is_match(&id.to_lowercase()))
        .then_some(id)
    };
    let refs = Refs {
        kind,
        name: &name,
        by_name: &by_name,
        form_ids: &form_ref,
        own: &own,
    };

    // attributes and tabular sections
    let attrs: Vec<B> = kids(child, "Attribute")
        .into_iter()
        .map(|a| {
            let id = a.attr("uuid").unwrap_or("").to_string();
            copy_objects.push((
                id.clone(),
                vec![brace! {g.attributes, s(t(a.kid("Properties"), "Name"))}],
            ));
            copy_paths.push(CopyPath {
                steps: vec!["0".into(), id],
                type_id: obj_type.type_id.clone(),
                tail: vec!["-1".into()],
            });
            brace! {{0, attribute_record(a, false, &mut notes, &refs)}, 0}
        })
        .collect();
    let mut table_types: HashMap<String, String> = HashMap::new();
    let mut sections = Vec::new();
    for ts in kids(child, "TabularSection") {
        let tg = generated_types(ts);
        let tp = ts.kid("Properties");
        let tn = t(tp, "Name");
        let ts_id = ts.attr("uuid").unwrap_or("").to_string();
        let mut ts_type = tg
            .iter()
            .find(|(_, v)| v.category == "TabularSection")
            .map(|x| x.1.clone());
        let mut row_type = tg
            .iter()
            .find(|(_, v)| v.category == "TabularSectionRow")
            .map(|x| x.1.clone());
        if ts_type.is_none() || row_type.is_none() {
            notes.push(format!("Табличная часть {tn}: нет сгенерированных типов"));
            let fresh = || Generated {
                type_id: new_id(),
                value_id: new_id(),
                category: String::new(),
            };
            ts_type = ts_type.or_else(|| Some(fresh()));
            row_type = row_type.or_else(|| Some(fresh()));
        }
        let (ts_type, row_type) = (ts_type.unwrap(), row_type.unwrap());
        let mut ts_notes = Vec::new();
        let std = match kid(tp, "StandardAttributes") {
            Some(st) => standard_attributes(st, &mut |m| ts_notes.push(m), &refs),
            None => brace! {0},
        };
        copy_objects.push((ts_id.clone(), vec![brace! {g.tabular, s(&tn)}]));
        copy_types.push([ts_type.type_id.clone(), ts_id.clone(), "0".into()]);
        copy_paths.push(CopyPath {
            steps: vec!["-2".into()],
            type_id: ts_type.type_id.clone(),
            tail: vec!["-2".into()],
        });
        copy_paths.push(CopyPath {
            steps: vec!["0".into(), ts_id.clone()],
            type_id: obj_type.type_id.clone(),
            tail: vec!["-1".into()],
        });
        row_number_of.insert(ts_type.type_id.clone(), ts_id.clone());
        table_types.insert(tn.clone(), ts_type.type_id.clone());
        let cols: Vec<B> = kids(ts.kid("ChildObjects"), "Attribute")
            .into_iter()
            .map(|a| {
                let an = t(a.kid("Properties"), "Name");
                let aid = a.attr("uuid").unwrap_or("").to_string();
                copy_objects.push((
                    aid.clone(),
                    vec![brace! {g.tabular, s(&tn)}, brace! {g.ts_attributes, s(an)}],
                ));
                copy_paths.push(CopyPath {
                    steps: vec!["0".into(), aid],
                    type_id: ts_type.type_id.clone(),
                    tail: vec!["-1".into()],
                });
                brace! {{0, attribute_record(a, true, &mut notes, &refs)}, 0}
            })
            .collect();
        let fill = pick(CHECKING, &t(tp, "FillChecking"), "FillChecking", &mut |m| {
            ts_notes.push(m)
        });
        notes.extend(
            ts_notes
                .into_iter()
                .map(|m| format!("Табличная часть {tn}: {m}")),
        );
        let rec = brace! {11,
            &ts_type.type_id,
            &ts_type.value_id,
            &row_type.type_id,
            &row_type.value_id,
            {0, name_block(&ts_id, tp)},
            fill,
            std,
            local_string(kid(tp, "ToolTip")),
        };
        sections.push(brace! {{0, rec}, 1, B::group(g.ts_attributes, cols)});
    }

    // forms
    struct FormUse {
        id: String,
        text: Option<String>,
        bin: Option<String>,
        paths: usize,
    }
    let mut form_ids: Vec<(String, String)> = Vec::new();
    let mut template_ids: Vec<(String, String)> = Vec::new();
    let mut form_uses: Vec<FormUse> = Vec::new();
    let modes = [("0", "Any"), ("1", "Taxi"), ("2", "Version85")];
    for fname in &declared_forms {
        let Some(fe) = form_definition(fname) else {
            notes.push(format!("Форма {fname}: нет описания"));
            continue;
        };
        let fp = fe.kid("Properties");
        let id = fe.attr("uuid").unwrap_or("").to_string();
        let mode = Some(t(fp, "UseInInterfaceCompatibilityMode"))
            .filter(|m| !m.is_empty())
            .unwrap_or("Any".into());
        let mode_code = modes.iter().find(|(_, m)| *m == mode).map(|(c, _)| *c);
        if mode_code.is_none() || (format != "85" && mode != "Any") {
            notes.push(format!(
                "Форма {fname}: UseInInterfaceCompatibilityMode {mode} не переводится"
            ));
        }
        form_ids.push((fname.clone(), id.clone()));
        copy_objects.push((id.clone(), vec![brace! {g.forms, s(fname)}]));
        let purposes: Vec<B> = kids(kid(fp, "UsePurposes"), "Value")
            .iter()
            .enumerate()
            .map(|(i, v)| {
                if attr(v, "xsi:nil") == Some("true") {
                    return brace! {"#", PURPOSE_NIL, i + 1};
                }
                let p = v.text.trim();
                if p != "PlatformApplication" && p != "MobilePlatformApplication" {
                    notes.push(format!("Форма {fname}: UsePurposes {p} не переводится"));
                }
                let mobile = p == "MobilePlatformApplication";
                brace! {"#", PURPOSE, if mobile { "2" } else { "1" }}
            })
            .collect();
        let ty = t(fp, "FormType");
        let mut inner = brace! {
            if v854 { "15" } else if format == "85" { "14" } else { "13" },
            name_block_for(&id, fp, v854),
            bool_of(fp, "IncludeHelpInContents"),
            ty == "Managed",
            B::counted(purposes),
        };
        if format == "85" {
            inner.push(mode_code.unwrap_or("0"));
        }
        if v854 {
            inner.push("1");
        }
        let desc = brace! {1,
            {1,
                {0, inner, local_string(kid(fp, "ExtendedPresentation"))}},
            0,
        };
        streams.insert(id.clone(), with_bom(&brace::write(&desc)));
        let fdir = format!("{base}Forms/{fname}/Ext/");
        if let Some(bin) = files.get(&format!("{fdir}Form.bin")) {
            let b = bin.bytes();
            form_uses.push(FormUse {
                id: id.clone(),
                text: None,
                bin: Some(String::from_utf8_lossy(&b).into_owned()),
                paths: 0,
            });
            streams.insert(format!("{id}.0"), b);
        } else if let Some(fx) = files.get(&format!("{fdir}Form.xml")) {
            // a managed form: its content by the form builder
            let module = files
                .get(&format!("{fdir}Form/Module.bsl"))
                .map(|m| crlf(m.text().trim_start_matches('\u{feff}')))
                .unwrap_or_default();
            let mut fo = super::form::ctx::Opts::default();
            fo.format = format.to_string();
            fo.v854 = v854;
            fo.release = platform_format.strip_prefix("8.3.").and_then(|r| r.parse().ok()).unwrap_or(27);
            fo.object_name = name.to_string();
            fo.object_id = main_id.clone();
            fo.module = module;
            let own_ref = &own;
            fo.pattern = Some(Box::new(move |el: &Element, note: &mut dyn FnMut(String)| pattern(Some(el), own_ref, note)));
            let tt = &table_types;
            fo.table_type = Some(Box::new(move |n: &str| tt.get(n).cloned()));
            let (bn, mi) = (&by_name, &member_ids);
            fo.member_id = Some(Box::new(move |n: &str, parent: Option<&str>, _: &[String], _: Option<&str>| {
                parent
                    .and_then(|p| bn.get(&format!("TabularSection.{p}.Attribute.{n}")))
                    .or_else(|| mi.iter().find(|(k, _)| k == n).map(|(_, v)| v))
                    .map(|id| br!["0", id])
            }));
            let fdir2 = fdir.clone();
            fo.file = Some(Box::new(move |rel: &str| files.get(&format!("{fdir2}Form/{rel}")).map(|b| b.bytes())));
            let built = super::form::build::build_form(&fx.text(), fo);
            notes.extend(built.notes.iter().map(|m| format!("Форма {fname}: {m}")));
            if let Some(text) = built.text {
                let body = text.trim_start_matches('\u{feff}');
                streams.insert(format!("{id}.0"), with_bom(body));
                form_uses.push(FormUse {
                    id: id.clone(),
                    text: Some(text.replace("\r\n", "").replace('\n', "")),
                    bin: None,
                    paths: built.copy_paths.len(),
                });
            }
            for p in &built.copy_paths {
                let toks = |b: &B| -> Vec<String> {
                    b.list().map(|v| v.iter().map(|x| x.token().unwrap_or("").to_string()).collect()).unwrap_or_default()
                };
                let v = p.list().unwrap();
                let cp = CopyPath { steps: toks(&v[0]), type_id: v[1].token().unwrap_or("").to_string(), tail: toks(&v[2]) };
                let key = brace::write(&cp.to_brace());
                if !copy_paths.iter().any(|q| brace::write(&q.to_brace()) == key) {
                    copy_paths.push(cp);
                }
            }
        }
        if files.contains_key(&format!("{fdir}Help.xml")) {
            let h = help_stream(files, &fdir, &mut notes)?;
            streams.insert(format!("{id}.1"), with_bom(&h));
        }
    }

    // templates
    let mut foreign_objects: Vec<(String, Vec<B>)> = Vec::new();
    let foreign = |id: &str, nm: &str, cls: &str, fo: &mut Vec<(String, Vec<B>)>| -> String {
        if nm.is_empty() && format != "83" {
            return id.into();
        }
        if !fo.iter().any(|o| o.0 == id) {
            fo.push((id.into(), vec![brace! {cls, s(nm)}]));
        }
        id.into()
    };
    let mut unsupported_analytics = None;
    for tpl in kids(child, "Template") {
        let tname = tpl.text.trim().to_string();
        let Some(tx) = files.get(&format!("{base}Templates/{tname}.xml")) else {
            notes.push(format!("Макет {tname}: нет описания"));
            continue;
        };
        let te_doc = parse::parse(&tx.text())?;
        let Some(te) = te_doc.children.first() else {
            continue;
        };
        let tp = te.kid("Properties");
        let id = te.attr("uuid").unwrap_or("").to_string();
        let ty = t(tp, "TemplateType");
        if ty == "AnalyticsSystemSchema" && !v854 {
            unsupported_analytics = Some(tname.clone());
            continue;
        }
        template_ids.push((tname.clone(), id.clone()));
        copy_objects.push((id.clone(), vec![brace! {g.templates, s(&tname)}]));
        let code = TEMPLATE_TYPE
            .iter()
            .find(|(n, _)| *n == ty)
            .map(|(_, c)| *c);
        if code.is_none() {
            notes.push(format!("Макет {tname}: вид {ty}"));
        }
        let head = name_block_for(&id, tp, v854);
        let rec = brace! {
            if v854 { "3" } else { "2" },
            code.unwrap_or(0).to_string(),
            head,
            ..v854.then_some("1"),
        };
        streams.insert(id.clone(), with_bom(&brace::write(&brace! {1, rec, 0})));
        let tdir = format!("{base}Templates/{tname}/");
        if let Some(content) = template_stream(&ty, files, &tdir, &tname, &mut notes, None) {
            streams.insert(format!("{id}.0"), content);
        }
        if let Some(tf) = files.get(&format!("{tdir}Ext/Template.xml")) {
            static STYLE: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r"\b0:([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})\b")
                    .unwrap()
            });
            for c in STYLE.captures_iter(&tf.text()) {
                foreign(&c[1], "", STYLE_CLASS, &mut foreign_objects);
            }
        }
    }
    if let Some(tn) = unsupported_analytics {
        bail!("Макет {tn}: AnalyticsSystemSchema требует формат 854.");
    }

    // the object
    let reference = |prop: &str,
                     ids: &[(String, String)],
                     what: &str,
                     notes: &mut Vec<String>,
                     fo: &mut Vec<(String, Vec<B>)>|
     -> B {
        let v = t(props, prop);
        if v.is_empty() {
            return B::from(NIL);
        }
        static FT: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\.(Form|Template)\.([^.]+)$").unwrap());
        if let Some(c) = FT.captures(&v) {
            if let Some((_, id)) = ids.iter().find(|(n, _)| n == &c[2]) {
                return B::from(id);
            }
        }
        static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f-]{36}$").unwrap());
        if ID.is_match(&v) {
            return B::from(match what {
                "хранилище" => foreign(&v, "", STORAGE_CLASS, fo),
                "форма" => foreign(&v, "", COMMON_FORM_CLASS, fo),
                _ => v,
            });
        }
        if what == "хранилище" {
            if let Some(st) = v
                .strip_prefix("SettingsStorage.")
                .filter(|s| !s.contains('.'))
            {
                return B::from(foreign(&new_id(), st, STORAGE_CLASS, fo));
            }
        }
        notes.push(format!("{prop}: {what} {v} не найден"));
        B::from(NIL)
    };
    let head = brace! {0, name_block_for(&obj_id, props, v854)};
    let fo = &mut foreign_objects;
    let body = if kind == "ExternalDataProcessor" {
        brace! {4,
            &obj_type.type_id,
            &obj_type.value_id,
            head,
            reference("DefaultForm", &form_ids, "форма", &mut notes, fo),
            "",
            reference("AuxiliaryForm", &form_ids, "форма", &mut notes, fo),
        }
    } else {
        let (forms, templates, storages) = (
            (&form_ids[..], "форма"),
            (&template_ids[..], "макет"),
            (&[][..], "хранилище"),
        );
        let mut r = |p: &str, (ids, what): (&[(String, String)], &str)| {
            reference(p, ids, what, &mut notes, fo)
        };
        let b = brace! {4,
            &obj_type.type_id,
            &obj_type.value_id,
            head,
            r("DefaultForm", forms),
            r("MainDataCompositionSchema", templates),
            r("DefaultSettingsForm", forms),
            r("VariantsStorage", storages),
            r("SettingsStorage", storages),
            r("DefaultVariantForm", forms),
            "",
            r("AuxiliaryForm", forms),
            r("AuxiliarySettingsForm", forms),
            ..(format == "85").then(|| r("AuxiliaryVariantForm", forms)),
        };
        b
    };
    let mut groups = vec![
        B::group(g.attributes, attrs),
        B::group(g.tabular, sections),
        B::group(
            g.forms,
            form_ids.iter().map(|(_, id)| B::from(id)).collect(),
        ),
        B::group(
            g.templates,
            template_ids.iter().map(|(_, id)| B::from(id)).collect(),
        ),
    ];
    groups.sort_by(|a, b| {
        let ka = a.list().and_then(|l| l[0].token()).unwrap_or("");
        let kb = b.list().and_then(|l| l[0].token()).unwrap_or("");
        if ka < kb {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        }
    });
    let main = brace! {1, {&main_id}, 1, {class, {1, body.clone(), groups.len(), ..groups}}};
    streams.insert(main_id.clone(), with_bom(&brace::write(&main)));

    // modules and help
    if let Some(m) = files.get(&format!("{base}Ext/ObjectModule.bsl")) {
        streams.insert(format!("{obj_id}.0"), module_stream(&m.text()));
    } else if let Some(m) = files.get(&format!("{base}Ext/ObjectModule.bin")) {
        streams.insert(format!("{obj_id}.0"), m.bytes());
    }
    if files.contains_key(&format!("{base}Ext/Help.xml")) {
        let h = help_stream(files, &format!("{base}Ext/"), &mut notes)?;
        streams.insert(format!("{obj_id}.1"), with_bom(&h));
    }
    streams.insert(
        "root".into(),
        with_bom(&brace::write(&brace! {2, &main_id, B::from("")})),
    );
    streams.insert(
        "version".into(),
        with_bom(&brace::write(&brace! {{216, 0, {stamp, 0}}})),
    );

    // copyinfo: only what the forms use (as Designer writes it)
    let body_text = brace::write_compact(&body);
    let used_by = |f: &FormUse, id: &str| -> bool {
        match (&f.text, &f.bin) {
            (Some(t), _) => t.contains(&format!("{{0,{id}}}")),
            (None, Some(b)) => b.contains(id),
            _ => false,
        }
    };
    let used = |id: &str| form_uses.iter().any(|f| used_by(f, id));
    let member_set: HashSet<&String> = by_name.values().collect();
    let form_kept: HashSet<String> = form_uses
        .iter()
        .filter(|f| f.text.is_some() || f.paths > 0 || member_set.iter().any(|m| used_by(f, m)))
        .map(|f| f.id.clone())
        .collect();
    let template_set: HashSet<&String> = template_ids.iter().map(|(_, id)| id).collect();
    let form_set: HashSet<&String> = form_ids.iter().map(|(_, id)| id).collect();
    let mut kept: Vec<(String, Vec<B>)> = copy_objects
        .into_iter()
        .filter(|(id, _)| {
            if member_set.contains(id) {
                return used(id);
            }
            if form_set.contains(id) {
                return form_kept.contains(id);
            }
            if template_set.contains(id) {
                return body_text.contains(id.as_str());
            }
            true
        })
        .collect();
    let any_member = kept.iter().any(|(id, _)| member_set.contains(id));
    let type_used = form_uses.iter().any(|f| {
        f.text
            .as_deref()
            .or(f.bin.as_deref())
            .unwrap_or("")
            .contains(&obj_type.type_id)
    });
    if !any_member && !type_used {
        kept.retain(|(id, _)| *id != obj_id);
    }
    let kept_ids: HashSet<String> = kept.iter().map(|(id, _)| id.clone()).collect();
    let kept_types: Vec<[String; 3]> = copy_types
        .into_iter()
        .filter(|t| kept_ids.contains(&t[1]))
        .collect();
    let all_text: String = form_uses.iter().filter_map(|f| f.text.clone()).collect();
    let kept_paths: Vec<CopyPath> = copy_paths
        .into_iter()
        .filter(|p| {
            if p.steps[0] == "0" && member_set.contains(&p.steps[1]) {
                return used(&p.steps[1]);
            }
            if p.steps[0] == "-2" {
                if let Some(ts) = row_number_of.get(&p.type_id) {
                    return all_text.contains(&format!("{{0,{ts}}},{{-2}}}}"));
                }
            }
            true
        })
        .collect();
    kept.extend(foreign_objects);
    streams.insert(
        "copyinfo".into(),
        with_bom(&brace::write(&copy_info(kept, kept_types, kept_paths))),
    );

    // versions: every stream with a fresh id
    let mut names: Vec<String> = streams.keys().cloned().collect();
    names.push("versions".into());
    names.sort();
    let mut list = vec![
        B::from("1"),
        B::from(names.len() + 1),
        s(""),
        B::from(new_id()),
    ];
    for n in &names {
        list.push(s(n));
        list.push(B::from(new_id()));
    }
    streams.insert("versions".into(), with_bom(&brace::write(&B::L(list))));

    let now = now_ticks();
    let entries = streams
        .iter()
        .map(|(n, d)| Entry {
            name: n.clone(),
            created: now,
            modified: now,
            data: deflate(d),
        })
        .collect();
    let revision = if v854 {
        36
    } else if format == "85" {
        424
    } else {
        8
    };
    let bytes = Container {
        block_size: 0x200,
        revision,
        entries,
    }
    .serialize();
    let _ = table_types;
    Ok(Built {
        bytes,
        notes,
        streams,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_info_layout() {
        let objects = vec![("i1".to_string(), vec![brace! {"x".to_string(), "N"}])];
        let types = vec![["t".to_string(), "o".to_string(), "0".to_string()]];
        let paths = vec![CopyPath {
            steps: vec!["0".into(), "i1".into()],
            type_id: "t".into(),
            tail: vec!["-1".into()],
        }];
        assert_eq!(
            brace::write_compact(&copy_info(objects, types, paths)),
            "{4,{1,{i1,i1,1,{x,\"N\"}}},{1,{t,o,0}},{1,{{0,i1},t,{-1}}},{0,0},{0}}"
        );
    }
}

/// The name block as the platform release writes it: 8.5.4 extends it to version 4 with ",0,3".
fn name_block_for(id: &str, props: Option<&Element>, v854: bool) -> B {
    let mut head = name_block(id, props);
    if v854 {
        if let Some(l) = head.list_mut() {
            l[0] = B::from("4");
            l.push(B::from("0"));
            l.push(B::from("3"));
        }
    }
    head
}
