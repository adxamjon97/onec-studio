//! An external data processor or report (.epf/.erf) as the Designer's XML export, read from the file
//! itself (port of v8conv web/v8-export.js `unpackExternal`, MIT). What is not translated yet is
//! reported in `notes`, never guessed.
use super::types::type_lines;
use super::{b64, document, local_string, name_block, utf8, OptVal, Val, Xml, BOM};
use crate::at;
use crate::codes;
use crate::container::format::{inflate, Container};
use crate::to_bin::brace::{parse, B};
use crate::to_bin::tables::table;
use anyhow::{anyhow, bail, Result};
use std::collections::{BTreeMap, HashMap};

const NIL: &str = "00000000-0000-0000-0000-000000000000";

pub struct Export {
    pub name: String,
    pub kind: &'static str,
    pub format: String,
    /// Relative path → bytes, as in a dump: `<Name>.xml`, `<Name>/Ext/ObjectModule.bsl`, …
    pub files: BTreeMap<String, Vec<u8>>,
    pub notes: Vec<String>,
}

codes!(fn class_kind: "c3831ec8-d8d5-4f93-8a22-f9bfae07327f" => "ExternalDataProcessor",
    "e41aff26-25cf-4bb6-b6c1-3f478a75f374" => "ExternalReport");
codes!(fn checking: "0" => "DontCheck", "1" => "ShowError");
codes!(fn choice_folders: "0" => "Items", "1" => "Folders", "2" => "FoldersAndItems");
codes!(fn quick_choice: "0" => "DontUse", "1" => "Use", "2" => "Auto");
codes!(fn create_on_input: "0" => "Auto", "1" => "DontUse", "2" => "Use");
codes!(fn choice_history: "0" => "Auto", "1" => "DontUse");
codes!(fn account_type: "0" => "Active", "1" => "Passive", "2" => "ActivePassive");
codes!(fn ui_mode: "0" => "Any", "1" => "Taxi", "2" => "Version85");
codes!(fn template_type: "0" => "SpreadsheetDocument", "1" => "BinaryData", "2" => "ActiveDocument",
    "3" => "HTMLDocument", "4" => "TextDocument", "5" => "GeographicalSchema", "6" => "DataCompositionSchema",
    "7" => "DataCompositionAppearanceTemplate", "8" => "GraphicalSchema", "9" => "AddIn", "10" => "AnalyticsSystemSchema");

/// The member groups of the object: attributes, tabular sections, forms, templates.
struct Groups {
    attributes: &'static str,
    tabular: &'static str,
    forms: &'static str,
    templates: &'static str,
}
fn groups(kind: &str) -> Groups {
    if kind == "ExternalReport" {
        Groups {
            attributes: "7e7123e0-29e2-11d6-a3c7-0050bae0a776",
            tabular: "b077d780-29e2-11d6-a3c7-0050bae0a776",
            forms: "a3b368c0-29e2-11d6-a3c7-0050bae0a776",
            templates: "3daea016-69b7-4ed4-9453-127911372fe6",
        }
    } else {
        Groups {
            attributes: "ec6bb5e5-b7a8-4d75-bec9-658107a699cf",
            tabular: "2bcef0d1-0981-11d6-b9b8-0050bae0a95d",
            forms: "d5b0e5ed-256d-401c-9c36-f630cafd8a62",
            templates: "3daea016-69b7-4ed4-9453-127911372fe6",
        }
    }
}
/// The object's properties after its name block: (tag, index in the record, what it refers to).
fn props(kind: &str, v85: bool) -> Vec<(&'static str, usize, &'static str)> {
    if kind == "ExternalReport" {
        let mut p = vec![
            ("DefaultForm", 4, "form"),
            ("AuxiliaryForm", 11, "form"),
            ("MainDataCompositionSchema", 5, "template"),
            ("DefaultSettingsForm", 6, "form"),
            ("AuxiliarySettingsForm", 12, "form"),
            ("DefaultVariantForm", 9, "form"),
            ("VariantsStorage", 7, "id"),
            ("SettingsStorage", 8, "id"),
        ];
        // 8.5 keeps one more form of a report in the object's record.
        if v85 {
            p.insert(6, ("AuxiliaryVariantForm", 13, "form"));
        }
        p
    } else {
        vec![("DefaultForm", 4, "form"), ("AuxiliaryForm", 6, "form")]
    }
}
fn ts_prefix(kind: &str) -> &'static str {
    if kind == "ExternalReport" { "Report" } else { "DataProcessor" }
}

/// How this export is written: by the format asked for, ibcmd's or Designer's way.
struct Mode {
    v85: bool,
    /// a file saved by 8.5 exported as 8.3: what 8.3 has no name for is left out
    newer_file: bool,
    version: &'static str,
    designer: bool,
}
impl Mode {
    fn md_ns(&self) -> String {
        let mut ns = String::from(r#"xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:app="http://v8.1c.ru/8.2/managed-application/core" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:cmi="http://v8.1c.ru/8.2/managed-application/cmi" xmlns:ent="http://v8.1c.ru/8.1/data/enterprise" xmlns:lf="http://v8.1c.ru/8.2/managed-application/logform" xmlns:style="http://v8.1c.ru/8.1/data/ui/style" xmlns:sys="http://v8.1c.ru/8.1/data/ui/fonts/system" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:v8ui="http://v8.1c.ru/8.1/data/ui" xmlns:web="http://v8.1c.ru/8.1/data/ui/colors/web" xmlns:win="http://v8.1c.ru/8.1/data/ui/colors/windows" xmlns:xen="http://v8.1c.ru/8.3/xcf/enums" xmlns:xpr="http://v8.1c.ru/8.3/xcf/predef" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.20""#);
        if self.v85 {
            ns = ns
                .replace(" xmlns:style=", " xmlns:pal=\"http://v8.1c.ru/8.1/data/ui/colors/palette\" xmlns:style=")
                .replace("version=\"2.20\"", &format!("version=\"{}\"", self.version));
        }
        ns
    }
}

/// What a form or a member needs to know of its object: member names by uuid, the XML names of the
/// object's generated types, which members are tabular sections.
pub struct Info {
    pub kind: &'static str,
    pub name: String,
    pub members: HashMap<String, String>,
    pub types: HashMap<String, String>,
    pub tabular: HashMap<String, bool>,
    pub composers: HashMap<String, bool>,
    pub form_names: HashMap<String, String>,
}

fn object_info(main: &B, kind: &'static str) -> Info {
    let body = at!(main; 3, 1, 1).cloned().unwrap_or_default();
    let name = name_block(at!(body; 3, 1)).name;
    let mut info = Info { kind, name: name.clone(), members: HashMap::new(), types: HashMap::new(), tabular: HashMap::new(), composers: HashMap::new(), form_names: HashMap::new() };
    info.types.insert(at!(body; 1).t().to_string(), format!("cfg:{kind}Object.{name}"));
    let g = groups(kind);
    fn walk(x: &B, up: Option<&[B]>, info: &mut Info, prefix: &str, name: &str) {
        let Some(l) = x.list() else { return };
        // A name block: {2..4,{1,0,uuid},"Name",...} or the oldest {1,{0,0,uuid},"Name"}.
        if let (Some(r), Some(B::S(n))) = (l.get(1).and_then(|r| r.list()), l.get(2)) {
            let k = l[0].t();
            if r.get(1).t() == "0"
                && ((matches!(k, "2" | "3" | "4") && r.first().t() == "1") || (k == "1" && r.first().t() == "0" && r.len() == 3))
            {
                info.members.insert(r.get(2).t().to_string(), n.clone());
                // an attribute of the settings composer type (its record holds the type's id)
                if up.is_some_and(|u| super::form::core::holds(u, "cab0d12b-3c88-4993-8edc-8c3827cadc7d")) {
                    info.composers.insert(r.get(2).t().to_string(), true);
                }
                return;
            }
        }
        // A tabular section: {11, TypeId, ValueId, RowTypeId, RowValueId, {0, {name block}}…}.
        if l.first().t() == "11" && at!(x; 5, 1).is_some_and(|b| b.list().is_some()) {
            let ts = at!(x; 5, 1, 2).s().to_string();
            if let Some(id) = at!(x; 5, 1, 1, 2) {
                info.tabular.insert(id.t().to_string(), true);
            }
            info.types.insert(l[1].t().to_string(), format!("cfg:{prefix}TabularSection.{name}.{ts}"));
            info.types.insert(l[3].t().to_string(), format!("cfg:{prefix}TabularSectionRow.{name}.{ts}"));
        }
        for y in l {
            walk(y, Some(l), info, prefix, name);
        }
    }
    for gr in at!(main; 3, 1).items().iter().skip(3) {
        if matches!(gr.items().first().t(), id if id == g.attributes || id == g.tabular) {
            walk(gr, None, &mut info, ts_prefix(kind), &name);
        }
    }
    info
}

fn date_value(v: &str) -> String {
    crate::re!(r"^(\d{4})(\d\d)(\d\d)(\d\d)(\d\d)(\d\d)$").replace(v, "$1-$2-$3T$4:$5:$6").into_owned()
}

const TYPE_DESIGN_REF: &str = "5c14e26f-099b-4d37-84a6-b433d87400da";
const TYPE_FIXED_ARRAY: &str = "4500381b-db30-4a10-9db4-990038032acf";
const VALUE_MAP: &str = "3d48feae-a9c6-4c5a-a099-9eb6477630c6";
const VALUE_ACCOUNT: &str = "872f7198-7083-4e3e-b57e-a2a9802c769e";
const VALUE_DESCRIPTION: &str = "f5c65050-3bbb-11d5-b988-0050bae0a95d";

/// A typed value `{"N",5}` `{"S","x"}` `{"B",1}` `{"U"}` `{"D",…}` `{"#",type,…}` as an element.
fn typed_value(x: &mut Xml, tag: &str, v: Option<&B>, info: &Info, m: &Mode, bad: &mut Vec<String>) {
    let l = v.items();
    let t = l.first().filter(|b| b.is_s()).map(|b| b.s()).unwrap_or("");
    match t {
        "U" => {
            x.raw(&format!("<{tag} xsi:nil=\"true\"/>"));
        }
        "N" => {
            x.leaf_a(tag, l.get(1).t(), &[("xsi:type", "xs:decimal")]);
        }
        "S" => {
            x.leaf_a(tag, l.get(1).s(), &[("xsi:type", "xs:string")]);
        }
        "B" => {
            x.leaf_a(tag, if l.get(1).t() == "1" { "true" } else { "false" }, &[("xsi:type", "xs:boolean")]);
        }
        "D" => {
            x.leaf_a(tag, &date_value(l.get(1).t()), &[("xsi:type", "xs:dateTime")]);
        }
        "#" if l.get(1).t() == TYPE_DESIGN_REF && l.get(2).is_some_and(|b| b.list().is_some()) => {
            let r = l[2].items();
            let text = if r.len() == 3 {
                format!("{}.{}", r[1].t(), r[2].t())
            } else {
                r[1..].iter().map(|b| b.t()).collect::<Vec<_>>().join(".")
            };
            x.leaf_a(tag, &text, &[("xsi:type", "xr:DesignTimeRef")]);
        }
        "#" if l.get(1).t() == VALUE_ACCOUNT && account_type(l.get(2).t()).is_some() => {
            x.leaf_a(tag, account_type(l.get(2).t()).unwrap(), &[("xsi:type", "ent:AccountType")]);
        }
        "#" if l.get(1).t() == VALUE_DESCRIPTION && l.get(2).is_some_and(|b| b.list().is_some()) => {
            let tn = |id: &str| info.types.get(id).cloned();
            match type_lines(l.get(2), &tn, x.depth, tag, if m.designer { Some("10") } else { None }) {
                Some(mut lines) if !lines.is_empty() => {
                    lines[0] = lines[0].replacen(&format!("<{tag}"), &format!("<{tag} xsi:type=\"v8:TypeDescription\""), 1);
                    x.lines.extend(lines.into_iter().map(|l| local_namespaces(&l)));
                }
                _ => {
                    bad.push(format!("значение {}", crate::to_bin::brace::write_compact(v.unwrap())));
                    x.raw(&format!("<{tag} xsi:nil=\"true\"/>"));
                }
            }
        }
        "#" if l.get(1).t() == VALUE_MAP && l.get(2).is_some_and(|b| b.list().is_some()) => {
            let pairs = l[2].items();
            if pairs.len() <= 1 {
                x.leaf_a(tag, "", &[("xsi:type", "v8:Map")]);
            } else {
                x.open(tag, &[("xsi:type", "v8:Map")]);
                for p in &pairs[1..] {
                    x.open("v8:pair", &[]);
                    typed_value(x, "v8:Key", at!(p; 0), info, m, bad);
                    typed_value(x, "v8:Value", at!(p; 1), info, m, bad);
                    x.close("v8:pair");
                }
                x.close(tag);
            }
        }
        "#" if l.get(1).t() == TYPE_FIXED_ARRAY && l.get(2).is_some_and(|b| b.list().is_some()) => {
            x.open(tag, &[("xsi:type", "v8:FixedArray")]);
            for v in &l[2].items()[1..] {
                typed_value(x, "v8:Value", Some(v), info, m, bad);
            }
            x.close(tag);
        }
        _ => {
            bad.push(format!("значение {}", v.map(crate::to_bin::brace::write_compact).unwrap_or_default()));
            x.raw(&format!("<{tag} xsi:nil=\"true\"/>"));
        }
    }
}

/// A type line of a form names the settings namespace by the root's prefix; an object's XML declares it where used.
fn local_namespaces(line: &str) -> String {
    crate::re!(r"^(\t*)<v8:(Type|TypeSet)>dcsset:([^<]*)</v8:(Type|TypeSet)>$")
        .replace(line, "$1<v8:$2 xmlns:dcsset=\"http://v8.1c.ru/8.1/data-composition-system/settings\">dcsset:$3</v8:$4>")
        .into_owned()
}

fn is_member_ref(r: &B) -> bool {
    let l = r.items();
    (l.len() == 1 && l[0].t() == "-3") || (l.len() == 2 && l[0].t() == "0" && l[1].t().len() == 36)
}

/// The path of a member in a data path: `{0,id}` → `Attribute.X` or `TabularSection.T.Attribute.X`.
fn member_path(info: &Info, refs: &[B], object: &str) -> Option<String> {
    let mut names = Vec::new();
    for (k, r) in refs.iter().enumerate() {
        let l = r.items();
        let id = l.get(1).t();
        if l.len() == 1 {
            if l[0].t() != "-3" || k != 1 || refs.len() != 2 || !info.tabular.contains_key(at!(refs[0]; 1).t()) {
                return None;
            }
            names.push("StandardAttribute.LineNumber".to_string());
            continue;
        }
        match info.members.get(id) {
            Some(n) => names.push(if info.tabular.contains_key(id) { format!("TabularSection.{n}") } else { format!("Attribute.{n}") }),
            None if refs.len() == 1 && !id.is_empty() => return Some(format!("0:{id}")),
            None => return None,
        }
    }
    Some(format!("{object}.{}", names.join(".")))
}

fn form_reference(id: &str, info: &Info, m: &Mode) -> Option<String> {
    if id == NIL {
        return Some(String::new());
    }
    if id.len() != 36 {
        return None;
    }
    Some(match info.form_names.get(id) {
        Some(f) => format!("{}.{}.Form.{f}", info.kind, info.name),
        None if m.designer => String::new(),
        None => id.to_string(),
    })
}

fn link_by_type(x: &mut Xml, tag: &str, data: Option<&B>, info: &Info) -> bool {
    let l = data.items();
    if l.first().t() != "3" {
        return false;
    }
    let Ok(count) = l.get(1).t().parse::<usize>() else { return false };
    let item = l.get(count + 2).t();
    if l.len() != count + 3 || item.is_empty() || !item.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    if count == 0 {
        if item != "0" {
            return false;
        }
        x.leaf(tag, "");
        return true;
    }
    let refs = &l[2..2 + count];
    let path = if count == 1 && refs[0].items().len() == 1 && refs[0].items()[0].t() == "0" {
        Some("0".to_string())
    } else if refs.iter().all(is_member_ref) {
        member_path(info, refs, &format!("{}.{}", info.kind, info.name))
    } else {
        None
    };
    let Some(path) = path else { return false };
    x.open(tag, &[]).leaf("xr:DataPath", &path).leaf("xr:LinkItem", item).close(tag);
    true
}

fn choice_links(x: &mut Xml, tag: &str, data: Option<&B>, info: &Info, m: &Mode) -> bool {
    let l = data.items();
    if !matches!(l.first().t(), "5004" | "5006") {
        return false;
    }
    let Ok(count) = l.get(1).t().parse::<usize>() else { return false };
    let mut at = 2;
    let mut links = Vec::new();
    for _ in 0..count {
        let (Some(B::S(name)), Ok(len)) = (l.get(at), l.get(at + 1).t().parse::<usize>()) else { return false };
        if len == 0 || at + 2 + len >= l.len() + 1 {
            return false;
        }
        let end = at + 2 + len;
        let refs = &l[at + 2..end.min(l.len())];
        let flag = l.get(end).t();
        if !refs.iter().all(is_member_ref) || !matches!(flag, "0" | "1") {
            return false;
        }
        let path = member_path(info, refs, &format!("{}.{}", info.kind, info.name)).or_else(|| {
            refs.iter().all(|r| r.items().first().t() == "0").then(|| refs.iter().map(|r| format!("0:{}", at!(r; 1).t())).collect::<Vec<_>>().join("/"))
        });
        let Some(path) = path else { return false };
        if !m.designer || !path.starts_with("0:") {
            links.push((name.clone(), path, flag.to_string()));
        }
        at = end + 1;
    }
    if at != l.len() {
        return false;
    }
    if links.is_empty() {
        x.leaf(tag, "");
        return true;
    }
    x.open(tag, &[]);
    for (name, path, flag) in links {
        x.open("xr:Link", &[])
            .leaf("xr:Name", &name)
            .leaf_a("xr:DataPath", &path, &[("xsi:type", "xs:string")])
            .leaf("xr:ValueChange", if flag == "1" { "DontChange" } else { "Clear" })
            .close("xr:Link");
    }
    x.close(tag);
    true
}

fn choice_parameters(x: &mut Xml, tag: &str, data: Option<&B>, info: &Info, m: &Mode) -> bool {
    let l = data.items();
    let Ok(n) = l.get(1).t().parse::<usize>() else { return false };
    if l.first().t() != "0" || l.len() != 2 + 2 * n {
        return false;
    }
    if n == 0 {
        x.leaf(tag, "");
        return true;
    }
    let mut y = Xml::new(x.depth);
    let mut bad = Vec::new();
    y.open(tag, &[]);
    for i in (2..l.len()).step_by(2) {
        let B::S(name) = &l[i] else { return false };
        y.open("app:item", &[("name", name)]);
        typed_value(&mut y, "app:value", l.get(i + 1), info, m, &mut bad);
        y.close("app:item");
    }
    y.close(tag);
    if !bad.is_empty() {
        return false;
    }
    x.lines.extend(y.lines);
    true
}

/// One `<Attribute>` of the object or of a tabular section.
fn attribute_xml(x: &mut Xml, rec: &B, info: &Info, m: &Mode, column: bool, notes: &mut Vec<String>) {
    let head = name_block(at!(rec; 1, 1));
    let mut note = |s: String| notes.push(format!("Реквизит {}: {s}", head.name));
    let r = |i: usize| at!(rec; i);
    let yes = |i: usize| r(i).t() == "1";
    x.open("Attribute", &[("uuid", &head.id)]).open("Properties", &[]);
    x.leaf("Name", &head.name).local("Synonym", &head.synonym).leaf("Comment", &head.comment);
    let tn = |id: &str| info.types.get(id).cloned();
    let tl = type_lines(at!(rec; 1, 2), &tn, x.depth, "Type", if m.designer { Some("10") } else { None });
    match &tl {
        Some(lines) => x.lines.extend(lines.iter().map(|l| local_namespaces(l))),
        None => {
            note("тип не переведён".into());
            x.leaf("Type", "");
        }
    }
    x.bool("PasswordMode", yes(2));
    x.local("Format", &local_string(r(3))).local("EditFormat", &local_string(r(18))).local("ToolTip", &local_string(r(4)));
    x.bool("MarkNegatives", yes(5)).leaf("Mask", r(6).s()).bool("MultiLine", yes(7)).bool("ExtendedEdit", yes(17));
    let mut bad = Vec::new();
    typed_value(x, "MinValue", r(8), info, m, &mut bad);
    typed_value(x, "MaxValue", r(9), info, m, &mut bad);
    if column {
        x.bool("FillFromFillingValue", yes(20));
        let fv = r(19);
        let is_string = at!(rec; 1, 2).map(crate::to_bin::brace::write_compact).unwrap_or_default().contains("{\"S\"")
            || tl.as_ref().is_some_and(|l| l.iter().any(|l| l.contains("<v8:Type>xs:string</v8:Type>")));
        if fv.items().first().s() == "S" && fv.items().get(1).s().is_empty() && fv.items().first().is_s() {
            x.raw(if is_string { "<FillValue xsi:type=\"xs:string\"/>" } else { "<FillValue xsi:nil=\"true\"/>" });
        } else {
            typed_value(x, "FillValue", fv, info, m, &mut bad);
        }
    }
    for b in bad {
        note(b);
    }
    let code = |f: fn(&str) -> Option<&'static str>, i: usize, def: &'static str, what: &str, note: &mut dyn FnMut(String)| {
        f(r(i).t()).unwrap_or_else(|| {
            note(format!("{what} {}", r(i).t()));
            def
        })
    };
    x.leaf("FillChecking", code(checking, 13, "DontCheck", "FillChecking", &mut note));
    x.leaf("ChoiceFoldersAndItems", code(choice_folders, 10, "Items", "ChoiceFoldersAndItems", &mut note));
    if !choice_links(x, "ChoiceParameterLinks", r(14), info, m) {
        note("ChoiceParameterLinks не переведено".into());
        x.leaf("ChoiceParameterLinks", "");
    }
    if !choice_parameters(x, "ChoiceParameters", r(16), info, m) {
        note("ChoiceParameters не переведено".into());
        x.leaf("ChoiceParameters", "");
    }
    x.leaf("QuickChoice", code(quick_choice, 12, "Auto", "QuickChoice", &mut note));
    x.leaf("CreateOnInput", code(create_on_input, 21, "Auto", "CreateOnInput", &mut note));
    let form = form_reference(r(11).t(), info, m);
    if form.is_none() {
        note(format!("форма выбора {}", r(11).t()));
    }
    x.leaf("ChoiceForm", form.as_deref().unwrap_or(""));
    if !link_by_type(x, "LinkByType", r(15), info) {
        note("связь по типу".into());
        x.leaf("LinkByType", "");
    }
    x.leaf("ChoiceHistoryOnInput", code(choice_history, 22, "Auto", "ChoiceHistoryOnInput", &mut note));
    x.close("Properties").close("Attribute");
}

/// The records of a group `{uuid, n, {{0, record}, 0}…}`.
fn group_records(gr: Option<&B>) -> Vec<&B> {
    gr.items().iter().skip(2).filter(|e| e.items().first().is_some_and(|f| f.list().is_some())).collect()
}

fn tabular_section_xml(x: &mut Xml, entry: &B, info: &Info, m: &Mode, notes: &mut Vec<String>) {
    let rec = at!(entry; 0, 1).cloned().unwrap_or_default();
    let head = name_block(at!(rec; 5, 1));
    let prefix = ts_prefix(info.kind);
    x.open("TabularSection", &[("uuid", &head.id)]).open("InternalInfo", &[]);
    x.open("xr:GeneratedType", &[("name", &format!("{prefix}TabularSection.{}.{}", info.name, head.name)), ("category", "TabularSection")])
        .leaf("xr:TypeId", at!(rec; 1).t())
        .leaf("xr:ValueId", at!(rec; 2).t())
        .close("xr:GeneratedType");
    x.open("xr:GeneratedType", &[("name", &format!("{prefix}TabularSectionRow.{}.{}", info.name, head.name)), ("category", "TabularSectionRow")])
        .leaf("xr:TypeId", at!(rec; 3).t())
        .leaf("xr:ValueId", at!(rec; 4).t())
        .close("xr:GeneratedType");
    x.close("InternalInfo");
    x.open("Properties", &[]).leaf("Name", &head.name).local("Synonym", &head.synonym).leaf("Comment", &head.comment);
    x.local("ToolTip", &local_string(at!(rec; 8)));
    x.leaf("FillChecking", checking(at!(rec; 6).t()).unwrap_or("DontCheck"));
    // Standard attributes: the shapes ibcmd writes as the default block.
    let mut std = at!(rec; 7).map(crate::to_bin::brace::write_compact).unwrap_or_default();
    if std.contains("{13,25,") && std.contains(",3b10624f-1e3d-495d-8093-25225efc5313,{\"U\"}") {
        std = std.replacen("{13,25,", "{13,24,", 1).replacen(",3b10624f-1e3d-495d-8093-25225efc5313,{\"U\"}", "", 1);
    }
    let shapes = table("TS_STANDARD_SHAPES");
    let known = shapes.as_object().is_some_and(|o| o.contains_key(&std)) || shapes.as_array().is_some_and(|a| a.iter().any(|s| s.as_str() == Some(&std)));
    if std == "{0}" && !m.designer {
    } else if std == "{0}" || known {
        let pad = x.pad();
        for l in table("TS_STANDARD_XML").as_array().into_iter().flatten() {
            x.lines.push(format!("{pad}{}", l.as_str().unwrap_or("")));
        }
    } else {
        notes.push(format!("Табличная часть {}: стандартные реквизиты не переведены", head.name));
    }
    x.close("Properties");
    let cols = group_records(at!(entry; 2));
    if cols.is_empty() {
        x.leaf("ChildObjects", "");
    } else {
        x.open("ChildObjects", &[]);
        for c in cols {
            if let Some(r) = at!(c; 0, 1) {
                attribute_xml(x, r, info, m, true, notes);
            }
        }
        x.close("ChildObjects");
    }
    x.close("TabularSection");
}

/// A module: a container of `text` (and `info`), or the text itself; `None` for a text kept encrypted.
pub(crate) fn module_text(bytes: &[u8]) -> Option<String> {
    if Container::is_container(bytes) {
        let c = Container::parse_any(bytes).ok()?;
        let read = |n: &str| c.entries.iter().find(|e| e.name == n).map(|e| inflate(&e.data).filter(|_| !e.data.is_empty()).unwrap_or_else(|| e.data.clone()));
        if let Some(i) = read("info") {
            if crate::re!(r#"^\{\d+,\d+,1,"[^"]+""#).is_match(&utf8(&i)) {
                return None;
            }
        }
        return read("text").map(|t| format!("{BOM}{}", utf8(&t)));
    }
    Some(format!("{BOM}{}", utf8(bytes)))
}

struct FormDesc {
    id: String,
    name: String,
    xml: String,
}
fn form_descriptor(id: &str, v: &B, m: &Mode, notes: &mut Vec<String>) -> FormDesc {
    let d = at!(v; 1, 1).cloned().unwrap_or_default();
    let inner = at!(d; 1).cloned().unwrap_or_default();
    // The 7/3 ordinary form keeps its name block itself at index 1.
    let ordinary = at!(d; 0).t() == "7" && d.items().len() == 3 && at!(inner; 0).t() == "0" && inner.items().len() == 5;
    let head = name_block(if ordinary { Some(&inner) } else { at!(inner; 1) });
    let managed = !ordinary && at!(inner; 3).t() == "1";
    let mut x = Xml::new(0);
    x.raw(&format!("<MetaDataObject {}>", m.md_ns()));
    x.depth = 1;
    x.open("Form", &[("uuid", id)]).open("Properties", &[]).leaf("Name", &head.name).local("Synonym", &head.synonym).leaf("Comment", &head.comment);
    x.leaf("FormType", if managed { "Managed" } else { "Ordinary" });
    x.bool("IncludeHelpInContents", if ordinary { at!(d; 2).t() == "1" } else { at!(inner; 2).t() == "1" });
    let defaults = ordinary || (at!(inner; 0).t() == "9" && inner.items().len() == 4);
    let purposes: Vec<Option<String>> = if defaults {
        vec![Some("1".into()), Some("2".into())]
    } else {
        at!(inner; 4)
            .items()
            .iter()
            .skip(1)
            .map(|p| (at!(p; 1).t() == "1708fdaa-cbce-4289-b373-07a5a74bee91").then(|| at!(p; 2).t().to_string()))
            .collect()
    };
    if purposes.is_empty() {
        x.leaf("UsePurposes", "");
    } else {
        x.open("UsePurposes", &[]);
        for p in purposes {
            match p.as_deref() {
                None => {
                    x.leaf_a("v8:Value", "", &[("xsi:nil", "true")]);
                }
                Some(code) => {
                    let v = match code {
                        "1" => "PlatformApplication".to_string(),
                        "2" => "MobilePlatformApplication".to_string(),
                        c => format!("Unknown{c}"),
                    };
                    x.leaf_a("v8:Value", &v, &[("xsi:type", "app:ApplicationUsePurpose")]);
                }
            }
        }
        x.close("UsePurposes");
    }
    if m.v85 {
        let mode = if ordinary { None } else { at!(inner; 5).map(|b| b.t().to_string()) };
        if let Some(md) = &mode {
            if ui_mode(md).is_none() {
                notes.push(format!("Форма {}: UseInInterfaceCompatibilityMode {md}", head.name));
            }
        }
        x.leaf("UseInInterfaceCompatibilityMode", mode.as_deref().and_then(ui_mode).unwrap_or("Any"));
    }
    x.local("ExtendedPresentation", &local_string(at!(d; 2)));
    x.close("Properties").close("Form");
    x.depth = 0;
    x.raw("</MetaDataObject>");
    FormDesc { id: id.to_string(), name: head.name, xml: document(&x.text()) }
}

/// The kind of a form is its content: a managed form is the text of a list.
pub(crate) fn managed_content(b: &[u8]) -> bool {
    let k = if b.starts_with(&[0xef, 0xbb, 0xbf]) { 3 } else { 0 };
    b.get(k) == Some(&b'{')
}
pub(crate) fn with_form_type(xml: &str, managed: bool) -> String {
    let tag = format!("<FormType>{}</FormType>", if managed { "Managed" } else { "Ordinary" });
    crate::re!(r"<FormType>[^<]*</FormType>").replace(xml, tag.as_str()).into_owned()
}

struct TemplateDesc {
    id: String,
    name: String,
    kind: String,
    xml: String,
}
fn template_descriptor(id: &str, v: &B, m: &Mode) -> TemplateDesc {
    let head = name_block(at!(v; 1, 2));
    let code = at!(v; 1, 1).t();
    let kind = template_type(code).map(str::to_string).unwrap_or_else(|| format!("Unknown{code}"));
    let mut x = Xml::new(0);
    x.raw(&format!("<MetaDataObject {}>", m.md_ns()));
    x.depth = 1;
    x.open("Template", &[("uuid", id)])
        .open("Properties", &[])
        .leaf("Name", &head.name)
        .local("Synonym", &head.synonym)
        .leaf("Comment", &head.comment)
        .leaf("TemplateType", &kind)
        .close("Properties")
        .close("Template");
    x.depth = 0;
    x.raw("</MetaDataObject>");
    TemplateDesc { id: id.to_string(), name: head.name, kind, xml: document(&x.text()) }
}

/// The pages of help or of an HTML template: `{5, n, ("lang", {#base64})×n, m, ("file", 1, {#base64})×m}`.
pub(crate) fn html_pages(name: &str, bytes: &[u8], version: &str, notes: &mut Vec<String>) -> Vec<(String, Vec<u8>)> {
    let Ok(h) = parse(&utf8(bytes)) else {
        notes.push(format!("Макет {name}: непонятная раскладка HTML"));
        return Vec::new();
    };
    let l = h.items();
    let n: usize = l.get(1).t().parse().unwrap_or(0);
    let end = 2 + 2 * n;
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    let mut k = 2;
    while k + 1 < l.len() && k < end {
        let (B::S(lang), B::B64(data)) = (&l[k], &l[k + 1]) else {
            notes.push(format!("Макет {name}: непонятная раскладка HTML"));
            return Vec::new();
        };
        let page = b64(data);
        let bom = page.starts_with(&[0xef, 0xbb, 0xbf]);
        let text = utf8(&page).replace("\r\n", "\n");
        let text = text.strip_suffix('\n').unwrap_or(&text).to_string();
        // the page as the parser of 8.3 reads it: a page kept so already is returned as is
        let text = match super::html::normalize(&text) {
            Some(n) => n.strip_prefix('\u{feff}').map(String::from).unwrap_or(n),
            None => text,
        };
        out.push((format!("Template/{lang}.html"), format!("{}{text}", if bom { BOM } else { "" }).into_bytes()));
        k += 2;
    }
    let mut pics = Vec::new();
    let mut q = end + 1;
    while q + 2 < l.len() {
        let (B::S(file), B::B64(data)) = (&l[q], &l[q + 2]) else {
            notes.push(format!("Макет {name}: непонятная раскладка файлов HTML"));
            break;
        };
        pics.push((format!("Template/_files/{}", file.trim_end_matches('.')), b64(data)));
        q += 3;
    }
    // a page can keep the name of its resources' original folder: the dump writes them under _files
    let resources: std::collections::HashSet<String> = pics.iter().map(|(f, _)| f["Template/_files/".len()..].to_string()).collect();
    for (_, data) in out.iter_mut() {
        let page = String::from_utf8_lossy(data).into_owned();
        let fixed = html_resource_paths(&page, |folder, file| {
            let name = percent_decode(file).unwrap_or_else(|| file.to_string());
            if resources.contains(name.trim_end_matches('.')) { "_files".to_string() } else { folder.to_string() }
        });
        if fixed != page {
            *data = fixed.into_bytes();
        }
    }
    if !out.is_empty() {
        let mut x = Xml::new(0);
        x.raw(&format!("<Help xmlns=\"http://v8.1c.ru/8.3/xcf/extrnprops\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"{version}\">"));
        x.depth = 1;
        for (f, _) in &out {
            let page = &f["Template/".len()..];
            x.leaf("Page", page.strip_suffix(".html").unwrap_or(page));
        }
        x.depth = 0;
        x.raw("</Help>");
        out.push(("Template.xml".into(), document(&x.text()).into_bytes()));
    }
    out.extend(pics);
    out
}

/// Help: `Help.xml` and `Help/<lang>.html`; the platform's pictures of its pages by their names.
pub(crate) fn add_help(files: &mut BTreeMap<String, Vec<u8>>, dir: &str, bytes: &[u8], version: &str, notes: &mut Vec<String>) {
    let pages = html_pages("Справка", bytes, version, notes);
    let codes = table("HELP_STD_PICTURES");
    let ids = table("STD_PICTURE_UUID");
    for (f, data) in pages {
        if let Some(rest) = f.strip_prefix("Template/") {
            let mut data = data;
            if rest.ends_with(".html") && !rest.starts_with("_files/") {
                let s = String::from_utf8_lossy(&data).into_owned();
                let s = crate::re!(r#"src="\.\./\.\./mdpicture/id(?:n(-\d+)|([0-9a-f-]{36})/0{8}-0{4}-0{4}-0{4}-0{12})""#).replace_all(&s, |c: &regex::Captures| {
                    let std = match (c.get(1), c.get(2)) {
                        (Some(code), _) => codes.get(code.as_str()).and_then(|v| v.as_str()),
                        (_, Some(id)) => ids.get(id.as_str()).and_then(|v| v.as_str()),
                        _ => None,
                    };
                    std.map_or_else(|| c[0].to_string(), |s| format!("src=\"StdPicture.{s}\""))
                });
                data = s.into_owned().into_bytes();
            }
            files.insert(format!("{dir}Help/{rest}"), data);
        } else if f == "Template.xml" {
            files.insert(format!("{dir}Help.xml"), data);
        }
    }
}

/// The content of a template, as files under its `Ext/`.
fn template_content(t: &TemplateDesc, bytes: &[u8], m: &Mode, format: &str, notes: &mut Vec<String>) -> Vec<(String, Vec<u8>)> {
    let version = m.version;
    match t.kind.as_str() {
        "DataCompositionSchema" => {
            let opts = super::dcs::DcsOpts { v85: m.v85, format: format.to_string(), designer: m.designer, ..Default::default() };
            super::dcs::schema_files(&t.name, bytes, &opts, notes)
        }
        "DataCompositionAppearanceTemplate" => {
            let s = utf8(bytes);
            match s.find("<?xml") {
                Some(at) => vec![("Template.xml".into(), format!("{BOM}{}", super::dcs::normalize_appearance_template(&s[at..], m.v85, format)).into_bytes())],
                None => {
                    notes.push(format!("Макет {}: нет XML", t.name));
                    Vec::new()
                }
            }
        }
        "TextDocument" => vec![("Template.txt".into(), bytes.to_vec())],
        "ActiveDocument" => vec![("Template.bin".into(), bytes.to_vec())],
        "HTMLDocument" => html_pages(&t.name, bytes, version, notes),
        "BinaryData" | "AddIn" | "AnalyticsSystemSchema" => {
            fn find(b: &B) -> Option<&str> {
                match b {
                    B::B64(s) => Some(s),
                    B::L(l) => l.iter().find_map(find),
                    _ => None,
                }
            }
            let data = crate::from_bin::first_base64(bytes).or_else(|| parse(&utf8(bytes)).ok().as_ref().and_then(|v| find(v).map(b64)));
            match data {
                Some(d) => vec![("Template.bin".into(), d)],
                None => {
                    notes.push(format!("Макет {}: нет данных", t.name));
                    Vec::new()
                }
            }
        }
        "SpreadsheetDocument" => {
            let opts = super::mxl::MxlOpts { format: if m.v85 { "85".into() } else { "83".into() }, version: m.version.to_string(), ..Default::default() };
            match super::mxl::spreadsheet_xml(bytes, &opts) {
                Ok((text, ns)) => {
                    notes.extend(ns.into_iter().map(|n| format!("Макет {}: {n}", t.name)));
                    vec![("Template.xml".into(), text.into_bytes())]
                }
                Err(e) => {
                    notes.push(format!("Макет {}: {e}", t.name));
                    Vec::new()
                }
            }
        }
        k => {
            notes.push(format!("Макет {} ({k}) пока не переводится", t.name));
            Vec::new()
        }
    }
}

/// `.epf`/`.erf` → the files of its XML dump. `format`: 83, 85 or 854 (by default the one that saved it).
pub fn unpack_external(bytes: &[u8], format: Option<&str>, designer: bool) -> Result<Export> {
    let c = Container::parse_any(bytes)?;
    let mut raw: HashMap<String, Vec<u8>> = HashMap::new();
    for e in &c.entries {
        let d = if e.data.is_empty() { Vec::new() } else { inflate(&e.data).unwrap_or_else(|| e.data.clone()) };
        raw.insert(e.name.clone(), d);
    }
    let text = |n: &str| -> Result<String> { raw.get(n).map(|b| utf8(b)).ok_or_else(|| anyhow!("Нет потока {n}")) };
    let stored: u32 = raw.get("version").and_then(|b| parse(&utf8(b)).ok()).map(|v| at!(v; 0, 2, 0).t().parse().unwrap_or(0)).unwrap_or(0);
    let root = parse(&text("root")?)?;
    let format = format.map(str::to_string).unwrap_or_else(|| if stored >= 80504 { "854" } else if stored >= 80500 { "85" } else { "83" }.into());
    if !matches!(format.as_str(), "83" | "85" | "854") {
        bail!("Неизвестный формат внешнего объекта: {format}");
    }
    if stored >= 80504 && format != "854" {
        bail!("Внешний объект 8.5.4 требует формат выгрузки 854.");
    }
    let m = Mode {
        v85: format != "83",
        newer_file: format == "83" && stored >= 80500,
        version: match format.as_str() {
            "854" => "2.22",
            "85" => "2.21",
            _ => "2.20",
        },
        designer,
    };
    let main_id = at!(root; 1).t().to_string();
    let main = parse(&text(&main_id)?)?;
    let class = at!(main; 3, 0).t().to_string();
    let kind = class_kind(&class).ok_or_else(|| anyhow!("Неизвестный вид объекта {class}"))?;
    let body = at!(main; 3, 1, 1).cloned().unwrap_or_default();
    let head = name_block(at!(body; 3, 1));
    let g = groups(kind);
    let mut grs: HashMap<String, &B> = HashMap::new();
    for gr in at!(main; 3, 1).items().iter().skip(3) {
        if let Some(id) = gr.items().first() {
            grs.insert(id.t().to_string(), gr);
        }
    }
    let ids = |gid: &str| -> Vec<String> { grs.get(gid).map(|g| g.items().iter().skip(2).map(|b| b.t().to_string()).collect()).unwrap_or_default() };
    let name = head.name.clone();
    let base = format!("{name}/");
    let mut info = object_info(&main, kind);
    let mut notes = Vec::new();
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();

    let mut forms = Vec::new();
    for id in ids(g.forms) {
        forms.push(form_descriptor(&id, &parse(&text(&id)?)?, &m, &mut notes));
    }
    for f in &forms {
        info.form_names.insert(f.id.clone(), f.name.clone());
    }
    let mut templates = Vec::new();
    for id in ids(g.templates) {
        templates.push(template_descriptor(&id, &parse(&text(&id)?)?, &m));
    }

    // The object.
    let mut x = Xml::new(0);
    x.raw(&format!("<MetaDataObject {}>", m.md_ns()));
    x.depth = 1;
    x.open(kind, &[("uuid", &main_id)]).open("InternalInfo", &[]).open("xr:ContainedObject", &[]);
    x.leaf("xr:ClassId", &class).leaf("xr:ObjectId", &head.id).close("xr:ContainedObject");
    x.open("xr:GeneratedType", &[("name", &format!("{kind}Object.{name}")), ("category", "Object")])
        .leaf("xr:TypeId", at!(body; 1).t())
        .leaf("xr:ValueId", at!(body; 2).t())
        .close("xr:GeneratedType");
    x.close("InternalInfo");
    x.open("Properties", &[]).leaf("Name", &name).local("Synonym", &head.synonym).leaf("Comment", &head.comment);
    for (tag, i, what) in props(kind, m.v85) {
        let id = at!(body; i);
        let v = match id {
            Some(B::T(id)) if !id.is_empty() && id != NIL => match what {
                "form" => info.form_names.get(id).map(|f| format!("{kind}.{name}.Form.{f}")).unwrap_or_else(|| if m.designer { String::new() } else { id.clone() }),
                "template" => templates.iter().find(|t| &t.id == id).map(|t| format!("{kind}.{name}.Template.{}", t.name)).unwrap_or_else(|| id.clone()),
                _ => if m.designer { String::new() } else { id.clone() },
            },
            _ => String::new(),
        };
        x.leaf(tag, &v);
    }
    x.close("Properties");
    let attrs = group_records(grs.get(g.attributes).copied());
    let sections = group_records(grs.get(g.tabular).copied());
    if forms.is_empty() && templates.is_empty() && attrs.is_empty() && sections.is_empty() {
        x.leaf("ChildObjects", "");
    } else {
        x.open("ChildObjects", &[]);
        for a in attrs {
            if let Some(r) = at!(a; 0, 1) {
                attribute_xml(&mut x, r, &info, &m, false, &mut notes);
            }
        }
        for s in sections {
            tabular_section_xml(&mut x, s, &info, &m, &mut notes);
        }
        for f in &forms {
            x.leaf("Form", &f.name);
        }
        for t in &templates {
            x.leaf("Template", &t.name);
        }
        x.close("ChildObjects");
    }
    x.close(kind);
    x.depth = 0;
    x.raw("</MetaDataObject>");
    files.insert(format!("{name}.xml"), document(&x.text()).into_bytes());

    // The object module and help.
    if let Some(b) = raw.get(&format!("{}.0", head.id)) {
        match module_text(b) {
            Some(t) => files.insert(format!("{base}Ext/ObjectModule.bsl"), t.into_bytes()),
            None => files.insert(format!("{base}Ext/ObjectModule.bin"), b.clone()),
        };
    }
    if let Some(b) = raw.get(&format!("{}.1", head.id)) {
        add_help(&mut files, &format!("{base}Ext/"), b, m.version, &mut notes);
    }

    // Forms.
    for f in &forms {
        let content = raw.get(&format!("{}.0", f.id));
        let managed = content.is_some_and(|c| managed_content(c));
        let xml = if content.is_some() { with_form_type(&f.xml, managed) } else { f.xml.clone() };
        files.insert(format!("{base}Forms/{}.xml", f.name), xml.into_bytes());
        let Some(content) = content else { continue };
        let dir = format!("{base}Forms/{}/Ext/", f.name);
        if let Some(h) = raw.get(&format!("{}.1", f.id)) {
            add_help(&mut files, &dir, h, m.version, &mut notes);
        }
        if !managed {
            // An ordinary form is kept as the platform's own stream.
            files.insert(format!("{dir}Form.bin"), content.clone());
            continue;
        }
        match parse(&utf8(content)) {
            Ok(v) => {
                if let Some(module) = v.items().iter().skip(1).find(|b| b.is_s()) {
                    files.insert(format!("{dir}Form/Module.bsl"), format!("{BOM}{}", module.s()).into_bytes());
                }
                let opts = super::form::ctx::Opts {
                    v85: m.v85,
                    version: m.version.to_string(),
                    newer_file: m.newer_file,
                    unresolved_type: m.designer.then(|| "0".to_string()),
                    option_ids: !m.designer,
                    members: std::sync::Arc::new(info.members.clone()),
                    types: std::sync::Arc::new(info.types.clone()),
                    tabular: std::sync::Arc::new(info.tabular.keys().cloned().collect()),
                    composers: std::sync::Arc::new(info.composers.keys().cloned().collect()),
                    no_dcssch: false,
                    external_object: true,
                    ..Default::default()
                };
                let fx = super::form::form_xml(v.items().to_vec(), opts);
                files.insert(format!("{dir}Form.xml"), fx.text.into_bytes());
                for (p, d) in fx.files {
                    files.insert(format!("{dir}Form/{p}"), d);
                }
                for n in fx.notes {
                    notes.push(format!("Форма {}: {n}", f.name));
                }
            }
            Err(e) => notes.push(format!("Форма {}: {e}", f.name)),
        }
    }

    // Templates.
    for t in &templates {
        let path = format!("{base}Templates/{}", t.name);
        files.insert(format!("{path}.xml"), t.xml.clone().into_bytes());
        if let Some(content) = raw.get(&format!("{}.0", t.id)) {
            for (f, d) in template_content(t, content, &m, &format, &mut notes) {
                files.insert(format!("{path}/Ext/{f}"), d);
            }
        }
    }

    Ok(Export { name, kind, format, files, notes })
}

/// htmlResourcePaths: the folder of each `src`/`href` to `_files/…` (or `<uuid>_files`, `X.Y.Template.Z.Template.W_files`)
pub(crate) fn html_resource_paths(page: &str, visit: impl Fn(&str, &str) -> String) -> String {
    let re = crate::re!(r#"(?i)(\s(?:src|href)\s*=\s*)(["'])((?:[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}|[\p{L}\p{N}_]+\.[\p{L}\p{N}_]+\.(?:Template|Макет)\.[\p{L}\p{N}_]+\.(?:Template|Макет)\.[\p{L}\p{N}_]+)?_files)/([^"'<>]+)(["'])"#);
    re.replace_all(page, |c: &regex::Captures| {
        if c[2] != c[5] {
            return c[0].to_string();
        }
        let rep = visit(&c[3], &c[4]);
        if rep != c[3] { format!("{}{}{rep}/{}{}", &c[1], &c[2], &c[4], &c[2]) } else { c[0].to_string() }
    })
    .into_owned()
}
/// decodeURIComponent; None on a malformed sequence
fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}
