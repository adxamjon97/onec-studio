//! A data composition schema as the export writes it (port of v8-export.js dcsRewrite, dcsTypeLines,
//! fontScale, legacySettingsVariant, dcsNormalize, reverseMapPairs, renumberPrefixes,
//! normalizeAppearanceTemplate, localizeAppearanceTemplate; MIT, v8conv). The stored schema is
//! XDTO-serialized: a wrapper, a namespace declared on each node, each settings variant a separate
//! document after the schema; the export has one root with the usual prefixes.
use crate::to_bin::tables::table;
use std::collections::{HashMap, HashSet};

const NL: &str = "\r\n";
const TAB: &str = "\t";
const DCS_NS: [(&str, &str); 8] = [
    ("", "http://v8.1c.ru/8.1/data-composition-system/schema"),
    ("dcscom", "http://v8.1c.ru/8.1/data-composition-system/common"),
    ("dcscor", "http://v8.1c.ru/8.1/data-composition-system/core"),
    ("dcsset", "http://v8.1c.ru/8.1/data-composition-system/settings"),
    ("v8", "http://v8.1c.ru/8.1/data/core"),
    ("v8ui", "http://v8.1c.ru/8.1/data/ui"),
    ("xs", "http://www.w3.org/2001/XMLSchema"),
    ("xsi", "http://www.w3.org/2001/XMLSchema-instance"),
];
const DCS_AREA_NAMESPACE: &str = "http://v8.1c.ru/8.1/data-composition-system/area-template";
const PALETTE: &str = "http://v8.1c.ru/8.1/data/ui/colors/palette";
const CURRENT_CONFIG: &str = "http://v8.1c.ru/8.1/data/enterprise/current-config";

/// Does a top-level object (kind, name) exist?
pub type RefExists<'a> = &'a dyn Fn(&str, &str) -> bool;

/// What the export of the schema knows of its configuration.
#[derive(Default)]
pub struct DcsOpts<'a> {
    pub v85: bool,
    /// "83", "85" or "854"
    pub format: String,
    pub names: Option<&'a HashMap<String, String>>,
    /// the configuration's types by id (an export of a configuration)
    pub types: Option<&'a HashMap<String, String>>,
    /// a top-level object exists (kind, name); None: every one does
    pub ref_exists: Option<RefExists<'a>>,
    pub any_ib: Option<bool>,
    pub html82: bool,
    pub script_variant: Option<String>,
    pub compatibility: Option<u32>,
    /// the export of Designer (an external file's); ibcmd's otherwise
    pub designer: bool,
}

/// JavaScript's whitespace (`\s`, `trim`): the byte order mark too.
fn js_ws(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

struct Scope(Vec<(String, String)>);
impl Scope {
    fn get(&self, p: &str) -> Option<&str> {
        self.0.iter().find(|(k, _)| k == p).map(|(_, v)| v.as_str())
    }
}

/// Rewrites one stored document with the canonical prefixes.
fn dcs_rewrite(s: &str, settings: bool, v85: bool, legacy: bool) -> String {
    let mut canon: HashMap<&str, &str> = DCS_NS.iter().map(|(p, u)| (*u, *p)).collect();
    if legacy {
        canon.insert(DCS_AREA_NAMESPACE, "dcsat");
    }
    let root_tag = format!(
        "<DataCompositionSchema{}>",
        DCS_NS.iter().map(|(p, u)| format!(" xmlns{}=\"{u}\"", if p.is_empty() { String::new() } else { format!(":{p}") })).collect::<String>()
    );
    let mut scopes: Vec<Scope> = vec![Scope(vec![("".into(), "".into()), ("xml".into(), "http://www.w3.org/XML/1998/namespace".into())])];
    let mut out: Vec<String> = Vec::new();
    let mut skip_close: Vec<String> = Vec::new();
    let mut root_done = false;
    let mut plain_schema = false;
    let re = crate::re!(r#"<(/?)([^\s>/!?]+)((?:\s+[^\s=>/]+\s*=\s*"[^"]*")*)\s*(/?)>|<[?!][^>]*>|([^<]+)"#);
    let resolve = |scopes: &[Scope], prefix: &str| -> Option<String> { scopes.iter().rev().find_map(|s| s.get(prefix).map(String::from)) };
    let canon_name = |scopes: &[Scope], name: &str, is_attr: bool| -> String {
        let (pre, local) = match name.find(':') {
            Some(c) => (&name[..c], &name[c + 1..]),
            None => ("", name),
        };
        if is_attr && !name.contains(':') {
            return name.to_string();
        }
        match resolve(scopes, pre).and_then(|u| canon.get(u.as_str()).copied()) {
            Some(c) if !c.is_empty() => format!("{c}:{local}"),
            Some(_) => local.to_string(),
            None => name.to_string(),
        }
    };
    let canon_qname = |scopes: &[Scope], val: &str| -> String {
        match val.find(':') {
            None => match resolve(scopes, "").and_then(|u| canon.get(u.as_str()).copied()) {
                Some(c) if !c.is_empty() => format!("{c}:{val}"),
                _ => val.to_string(),
            },
            Some(0) => val.to_string(),
            Some(cc) => match resolve(scopes, &val[..cc]).and_then(|u| canon.get(u.as_str()).copied()) {
                Some(c) if !c.is_empty() => format!("{c}:{}", &val[cc + 1..]),
                _ => val.to_string(),
            },
        }
    };
    let attr_re = crate::re!(r#"\s+([^\s=>/]+)\s*=\s*"([^"]*)""#);
    for m in re.captures_iter(s) {
        if let Some(tx) = m.get(5) {
            let mut tx = tx.as_str().to_string();
            if !tx.chars().any(|c| !js_ws(c)) {
                tx = if settings {
                    tx.split(NL).collect::<Vec<_>>().join(&format!("{NL}{TAB}{TAB}"))
                } else if plain_schema {
                    tx
                } else {
                    tx.split(&format!("{NL}{TAB}")).collect::<Vec<_>>().join(NL)
                };
            } else if skip_close.last().is_some_and(|t| t == "v8:Type" || t == "v8:TypeSet") {
                if let Some(c) = crate::re!(r"^(\s*)([\w.-]+:[^\s]+)(\s*)$").captures(&tx) {
                    tx = format!("{}{}{}", &c[1], canon_qname(&scopes, &c[2]), &c[3]);
                }
            }
            out.push(tx);
            continue;
        }
        let Some(tag) = m.get(2) else { continue };
        let tag = tag.as_str();
        if !m[1].is_empty() {
            let top = skip_close.pop().unwrap_or_default();
            scopes.pop();
            if top != "skip" {
                out.push(format!("</{top}>"));
            }
            continue;
        }
        let self_closing = !m[4].is_empty();
        let mut scope = Vec::new();
        let mut attrs: Vec<(String, String)> = Vec::new();
        for a in attr_re.captures_iter(&m[3]) {
            if &a[1] == "xmlns" {
                scope.push(("".to_string(), a[2].to_string()));
            } else if let Some(p) = a[1].strip_prefix("xmlns:") {
                scope.push((p.to_string(), a[2].to_string()));
            } else {
                attrs.push((a[1].to_string(), a[2].to_string()));
            }
        }
        // a later declaration of the same prefix wins, in the place of the first
        let mut dedup: Vec<(String, String)> = Vec::new();
        for (k, v) in scope {
            if let Some(e) = dedup.iter_mut().find(|e| e.0 == k) {
                e.1 = v;
            } else {
                dedup.push((k, v));
            }
        }
        scopes.push(Scope(dedup));
        if !settings && tag == "SchemaFile" {
            skip_close.push("skip".into());
            continue;
        }
        if !settings && (tag == "dataCompositionSchema" || tag == "DataCompositionSchema") && !root_done {
            root_done = true;
            plain_schema = tag == "DataCompositionSchema";
            if self_closing {
                out.push(format!("{}/>", &root_tag[..root_tag.len() - 1]));
                scopes.pop();
            } else {
                out.push(root_tag.clone());
                skip_close.push("DataCompositionSchema".into());
            }
            continue;
        }
        let mut name = canon_name(&scopes, tag, false);
        let scope = &scopes.last().unwrap().0;
        let mut text = format!("<{}", if settings && !root_done { "dcsset:settings" } else { name.as_str() });
        let has = |p: &str| scope.iter().any(|(k, _)| k == p);
        let declares_display = (name == "settings" || name == "dcsset:settings") && ["style", "sys", "web", "win"].iter().all(|p| has(p));
        if v85
            && (declares_display || settings && !root_done && scope.iter().any(|(_, u)| !canon.contains_key(u.as_str())))
            && !scope.iter().any(|(_, u)| u == PALETTE)
        {
            text.push_str(&format!(" xmlns:pal=\"{PALETTE}\""));
        }
        if settings && !root_done {
            root_done = true;
            name = "dcsset:settings".into();
        }
        for (p, u) in scope {
            if legacy && u == DCS_AREA_NAMESPACE {
                text.push_str(&format!(" xmlns:dcsat=\"{DCS_AREA_NAMESPACE}\""));
            } else if !canon.contains_key(u.as_str()) && (!p.is_empty() || !u.is_empty()) {
                text.push_str(&format!(" xmlns{}=\"{u}\"", if p.is_empty() { String::new() } else { format!(":{p}") }));
            }
        }
        let parent = skip_close.last().map(String::as_str).unwrap_or("");
        if legacy
            && name == "dcscor:item"
            && (parent == "dcsset:outputParameters" || parent == "dcsset:appearance" || parent == "dcscor:item" && skip_close.iter().any(|t| t == "dcsset:outputParameters"))
            && !attrs.iter().any(|a| a.0 == "xsi:type")
        {
            attrs.push(("xsi:type".into(), "dcsset:SettingsParameterValue".into()));
        }
        for (an, av) in &attrs {
            let v = if an == "xsi:type" || an == "ref" && crate::re!(r"^d\d+p\d+:").is_match(av) { canon_qname(&scopes, av) } else { av.clone() };
            text.push_str(&format!(" {}=\"{v}\"", canon_name(&scopes, an, true)));
        }
        if self_closing {
            text.push_str("/>");
            scopes.pop();
        } else {
            skip_close.push(name.clone());
            text.push('>');
        }
        out.push(text);
    }
    let body = out.join("");
    let body = body.trim_matches(js_ws);
    if settings {
        format!("{TAB}{TAB}{body}")
    } else {
        body.to_string()
    }
}

const DCS_PRIMITIVE_TYPE_IDS: [(&str, &str); 5] = [
    ("xs:boolean", "5d4125ad-f6e7-4313-be32-f71d0ab60915"),
    ("xs:string", "9b6abf8b-0173-48e5-b0a0-83b21fcf63c5"),
    ("xs:dateTime", "aae38c48-a877-411c-a6d3-fbaa1f83c4bd"),
    ("xs:decimal", "b0be78f2-0ee6-4d31-a3bb-77dd32ba5bec"),
    ("v8:Null", "af40a278-63bc-478e-91a8-19e0d16b10b5"),
];
fn by_type_id(part: &str, id: &str) -> Option<String> {
    crate::from_bin::types::platform(part, &id.to_lowercase())
}

struct TypeEntry {
    line: String,
    id: Option<String>,
    set: bool,
}
/// Stored type descriptions list primitive names separately from UUIDs. The readable schema merges
/// named types by UUID and then writes type sets.
fn dcs_type_lines(lines: &mut [String], own_types: Option<&HashMap<String, String>>) {
    let type_line = crate::re!(r"^(\t*)<v8:(Type|TypeId|TypeSet)(?: [^>]*)?>([^<]+)</v8:(Type|TypeId|TypeSet)>$");
    let mut platform_ids: HashMap<String, String> = HashMap::new();
    if let Some(m) = table("typeTables").get("platform").and_then(|p| p.as_object()) {
        for (id, n) in m {
            if let Some(n) = n.as_str() {
                platform_ids.insert(n.to_string(), id.clone());
            }
        }
    }
    let matched = |l: &str| type_line.captures(l).filter(|c| c[2] == c[4]).map(|c| (c[1].to_string(), c[2].to_string(), c[3].to_string()));
    let entry = |line: &str, tabs: &str, tag: &str, value: &str| -> TypeEntry {
        if tag == "TypeSet" {
            return TypeEntry { line: line.into(), id: None, set: true };
        }
        if tag == "Type" {
            let id = DCS_PRIMITIVE_TYPE_IDS.iter().find(|p| p.0 == value).map(|p| p.1.to_string()).or_else(|| platform_ids.get(value).cloned());
            return TypeEntry { line: line.into(), id, set: false };
        }
        let mut own = own_types.and_then(|t| t.get(value)).cloned();
        let set = by_type_id("sets", value);
        if own.as_deref().is_some_and(|o| o.starts_with("DefinedType.")) {
            own = None;
        }
        if own.is_some() || set.is_some() {
            let is_set = own.as_deref().is_none_or(|o| o.starts_with("Characteristic."));
            let prefix = format!("d{}p1", tabs.len() + 1);
            let element = if is_set { "v8:TypeSet" } else { "v8:Type" };
            let v = own.unwrap_or_else(|| set.as_deref().map(|s| s[4.min(s.len())..].to_string()).unwrap_or_default());
            return TypeEntry { line: format!("{tabs}<{element} xmlns:{prefix}=\"{CURRENT_CONFIG}\">{prefix}:{v}</{element}>"), id: Some(value.into()), set: is_set };
        }
        match by_type_id("platform", value) {
            Some(p) => TypeEntry { line: format!("{tabs}<v8:Type>{p}</v8:Type>"), id: Some(value.into()), set: false },
            None => TypeEntry { line: line.into(), id: None, set: false },
        }
    };
    let mut i = 0;
    while i < lines.len() {
        let Some((tabs, _, _)) = matched(&lines[i]) else {
            i += 1;
            continue;
        };
        let mut j = i;
        let mut entries = Vec::new();
        let mut has_id = false;
        while j < lines.len() {
            let Some((t2, tag, value)) = matched(&lines[j]) else { break };
            if t2 != tabs {
                break;
            }
            has_id = has_id || tag == "TypeId";
            entries.push(entry(&lines[j], &t2, &tag, &value));
            j += 1;
        }
        if own_types.is_some() && has_id && entries.iter().all(|e| e.id.is_some() || e.set) {
            entries.sort_by(|a, b| {
                if a.set || b.set {
                    return (a.set as u8).cmp(&(b.set as u8));
                }
                a.id.cmp(&b.id)
            });
        }
        for (k, e) in entries.into_iter().enumerate() {
            lines[i + k] = e.line;
        }
        i = j;
    }
}

/// An absolute font the schema stores without its scale: the export writes scale="100".
pub fn font_scale(s: &str, compatibility: Option<u32>) -> String {
    let omit_default = compatibility.is_some_and(|c| c > 0 && c < 80307);
    crate::re!(r#"(?s)<!--.*?-->|<!\[CDATA\[.*?\]\]>|<[\w:]+ xsi:type="v8ui:Font"[^<>]* kind="Absolute"[^<>]*>"#)
        .replace_all(s, |c: &regex::Captures| {
            let font = &c[0];
            if font.as_bytes().get(1) == Some(&b'!') {
                return font.to_string();
            }
            if omit_default {
                // ` scale="100"` followed by a space or the end of the tag
                if let Some(at) = font.find(" scale=\"100\"") {
                    let rest = &font[at + 12..];
                    if rest.starts_with(|c: char| c.is_whitespace()) || rest.starts_with('>') || rest.starts_with("/>") {
                        return format!("{}{}", &font[..at], rest);
                    }
                }
                return font.to_string();
            }
            if font.contains(" scale=\"") {
                return font.to_string();
            }
            let cut = if font.ends_with("/>") { font.len() - 2 } else { font.len() - 1 };
            format!("{} scale=\"100\"{}", &font[..cut], &font[cut..])
        })
        .into_owned()
}

fn legacy_settings_variant(body: &str, v85: bool, script_variant: Option<&str>) -> String {
    let re = crate::re!(r#"(?ms)^\t<defaultSettings((?: [\w:]+="[^"]*")*)(?:/>|>(.*?)^\t</defaultSettings>)"#);
    re.replacen(body, 1, |c: &regex::Captures| {
        let mut declarations = c[1].to_string();
        let contents = c.get(2).map(|m| m.as_str());
        let name = if script_variant == Some("English") { "Default" } else { "Основной" };
        if v85 && !declarations.contains(" xmlns:pal=") {
            declarations = format!(" xmlns:pal=\"{PALETTE}\"{declarations}");
        }
        let mut ns: Vec<&str> = crate::re!(r#" [\w:]+="[^"]*""#).find_iter(&declarations).map(|m| m.as_str()).collect();
        ns.sort();
        let mut settings = format!("\t\t<dcsset:settings{}", ns.concat());
        match contents.filter(|c| !c.trim().is_empty()) {
            Some(contents) => {
                let indented = indent_layout(contents);
                settings.push_str(&format!(">{indented}\t\t</dcsset:settings>"));
            }
            None => settings.push_str("/>"),
        }
        [
            "\t<settingsVariant>".to_string(),
            format!("\t\t<dcsset:name>{name}</dcsset:name>"),
            "\t\t<dcsset:presentation xsi:type=\"xs:string\">Основной</dcsset:presentation>".into(),
            settings,
            "\t</settingsVariant>".into(),
        ]
        .join(NL)
    })
    .into_owned()
}
/// The layout whitespace between tags (outside comments and CDATA) one tab deeper.
fn indent_layout(s: &str) -> String {
    let mut out = String::new();
    let b = s.as_bytes();
    let mut i = 0;
    let mut at_start = true;
    while i < s.len() {
        if s[i..].starts_with("<!--") {
            let end = s[i..].find("-->").map(|e| i + e + 3).unwrap_or(s.len());
            out.push_str(&s[i..end]);
            i = end;
            at_start = false;
            continue;
        }
        if s[i..].starts_with("<![CDATA[") {
            let end = s[i..].find("]]>").map(|e| i + e + 3).unwrap_or(s.len());
            out.push_str(&s[i..end]);
            i = end;
            at_start = false;
            continue;
        }
        let after_gt = b[i] == b'>';
        if after_gt || at_start {
            let ws_from = if after_gt { i + 1 } else { i };
            let mut j = ws_from;
            while j < b.len() && matches!(b[j], b'\t' | b'\r' | b'\n' | b' ') {
                j += 1;
            }
            if j > ws_from && j < b.len() && b[j] == b'<' {
                if after_gt {
                    out.push('>');
                }
                let ws = &s[ws_from..j];
                out.push_str(&crate::re!(r"\r?\n\t").replace_all(ws, |c: &regex::Captures| format!("{}\t", &c[0])));
                i = j;
                at_start = false;
                continue;
            }
        }
        at_start = false;
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn dcs_parameter_ru(n: &str) -> Option<&'static str> {
    Some(match n {
        "Details" => "Расшифровка",
        "ColorInChart" => "ЦветВДиаграмме",
        "ChartType" => "ТипДиаграммы",
        "ChartType.ShowDataTable" => "ОтображатьТаблицуДанных",
        "ChartType.AutoSeriesSeparation" => "АвтоРаздвижениеСерий",
        "ChartType.LabelType" => "ВидПодписей",
        "TotalsPlacement" => "РасположениеИтогов",
        "BackColor" => "ЦветФона",
        "TextColor" => "ЦветТекста",
        "BorderColor" => "ЦветГраницы",
        "Font" => "Шрифт",
        "Indent" => "Отступ",
        "AutoIndent" => "АвтоОтступ",
        "BorderStyle" => "СтильГраницы",
        "BorderStyle.Top" => "Сверху",
        "BorderStyle.Bottom" => "Снизу",
        "BorderStyle.Left" => "Слева",
        "BorderStyle.Right" => "Справа",
        "HorizontalAlign" => "ГоризонтальноеПоложение",
        "VerticalAlign" => "ВертикальноеПоложение",
        "Placement" => "Размещение",
        "TextOrientation" => "ОриентацияТекста",
        "Format" => "Формат",
        "MarkNegatives" => "ВыделятьОтрицательные",
        "MarkIncomplete" => "ОтметкаНезаполненного",
        "MinimumWidth" => "МинимальнаяШирина",
        "MaximumWidth" => "МаксимальнаяШирина",
        "MinimumHeight" => "МинимальнаяВысота",
        "MaximumHeight" => "МаксимальнаяВысота",
        "HorizontalStretch" => "РастягиватьПоГоризонтали",
        "HorizontalMerge" => "ОбъединятьПоГоризонтали",
        "VerticalMerge" => "ОбъединятьПоВертикали",
        "Text" => "Текст",
        "Title" => "Заголовок",
        "TitleOutput" => "ВыводитьЗаголовок",
        "DataParametersOutput" => "ВыводитьПараметрыДанных",
        "FilterOutput" => "ВыводитьОтбор",
        "ChoiceParameterLinks" => "СвязиПараметровВыбора",
        "AppearanceTemplate" => "МакетОформления",
        "GroupFieldsPlacement" => "РасположениеПолейГруппировки",
        "AttributePlacement" => "РасположениеРеквизитов",
        "ResourcePlacement" => "РасположениеРесурсов",
        "HorizontalOverallPlacement" => "ГоризонтальноеРасположениеОбщихИтогов",
        "VerticalOverallPlacement" => "ВертикальноеРасположениеОбщихИтогов",
        "GroupPlacement" => "РасположениеГруппировки",
        "FieldsTitleType" => "ТипЗаголовкаПолей",
        _ => return None,
    })
}
const APPEARANCE_TEMPLATE_RU: &[(&str, &str)] = &[
    ("GroupHeader", "ЗаголовокГруппировки"),
    ("GroupFooter", "ПодвалГруппировки"),
    ("HierarchicalGroupHeader", "ЗаголовокИерархическойГруппировки"),
    ("HierarchicalGroupFooter", "ПодвалИерархическойГруппировки"),
    ("ListGroupHeader", "ЗаголовокГруппировкиСписка"),
    ("ListGroupFooter", "ПодвалГруппировкиСписка"),
    ("ListHierarchicalGroupHeader", "ЗаголовокИерархическойГруппировкиСписка"),
    ("ListHierarchicalGroupFooter", "ПодвалИерархическойГруппировкиСписка"),
    ("ColumnGroupHeader", "ЗаголовокГруппировкиКолонки"),
    ("ColumnGroupFooter", "ПодвалГруппировкиКолонки"),
    ("ColumnHierarchicalGroupHeader", "ЗаголовокИерархическойГруппировкиКолонки"),
    ("ColumnHierarchicalGroupFooter", "ПодвалИерархическойГруппировкиКолонки"),
    ("Detail", "ДетальныеЗаписи"),
    ("ResourcesGroupHeader", "РесурсыЗаголовкаГруппировки"),
    ("ResourcesGroupFooter", "РесурсыПодвалаГруппировки"),
    ("ResourcesHierarchicalGroupHeader", "РесурсыЗаголовкаИерархическойГруппировки"),
    ("ResourcesHierarchicalGroupFooter", "РесурсыПодвалаИерархическойГруппировки"),
    ("ResourcesDetail", "РесурсыДетальныхЗаписей"),
    ("ResourcesTotalGroupHeader", "ИтогПоРесурсамЗаголовкаГруппировки"),
    ("ResourcesTotalGroupFooter", "ИтогПоРесурсамПодвалаГруппировки"),
    ("ResourcesTotalHierarchicalGroupHeader", "ИтогПоРесурсамЗаголовкаИерархическойГруппировки"),
    ("ResourcesTotalHierarchicalGroupFooter", "ИтогПоРесурсамПодвалаИерархическойГруппировки"),
    ("ResourcesTotalDetail", "ИтогПоРесурсамДетальныхЗаписей"),
    ("VerticalOverall", "ОбщиеИтогиПоВертикали"),
    ("ListVerticalOverall", "ОбщиеИтогиПоВертикалиСписка"),
    ("TableHeader", "ЗаголовокТаблицы"),
    ("Default", "ПоУмолчанию"),
    ("Information", "Информация"),
    ("BackColor", "ЦветФона"),
    ("TextColor", "ЦветТекста"),
    ("BorderColor", "ЦветГраницы"),
    ("BorderStyle", "СтильГраницы"),
    ("Font", "Шрифт"),
    ("Title", "Заголовок"),
    ("MaxHeight", "МаксимальнаяВысота"),
];

/// The parameters of an appearance template named in the configuration's language.
pub fn localize_appearance_template(xml: &str, variant: Option<&str>) -> String {
    let ru = match variant {
        Some("Russian") => true,
        Some("English") => false,
        _ => return xml.to_string(),
    };
    crate::re!(r"(?s)<!--.*?-->|<!\[CDATA\[.*?\]\]>|(<dcscor:parameter>)([^<]+)(</dcscor:parameter>)")
        .replace_all(xml, |c: &regex::Captures| {
            if c.get(1).is_none() {
                return c[0].to_string();
            }
            let value = &c[2];
            let name = if value == "MaximumHeight" { "MaxHeight" } else { value };
            let hit = APPEARANCE_TEMPLATE_RU.iter().filter(|p| !p.0.is_empty()).find(|p| if ru { p.0 == name } else { p.1 == name }).map(|p| if ru { p.1 } else { p.0 });
            format!("{}{}{}", &c[1], hit.unwrap_or(name), &c[3])
        })
        .into_owned()
}

/// The export writes the pairs of a stored Map in the reverse of their stored order.
fn reverse_map_pairs(lines: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let Some(mo) = crate::re!(r#"^(\t*)<v8:Value xsi:type="v8:Map">$"#).captures(&lines[i]) else {
            out.push(lines[i].clone());
            i += 1;
            continue;
        };
        let ind = mo[1].to_string();
        let close = format!("{ind}</v8:Value>");
        let mut end = i + 1;
        while end < lines.len() && lines[end] != close {
            end += 1;
        }
        if end >= lines.len() {
            out.push(lines[i].clone());
            i += 1;
            continue;
        }
        let inner = reverse_map_pairs(&lines[i + 1..end]);
        let open = format!("{ind}\t<v8:pair>");
        let shut = format!("{ind}\t</v8:pair>");
        let mut pairs: Vec<Vec<String>> = Vec::new();
        let mut cur: Option<Vec<String>> = None;
        let mut ok = true;
        for l in &inner {
            if *l == open {
                cur = Some(vec![l.clone()]);
                continue;
            }
            match cur.as_mut() {
                None => ok = false,
                Some(c) => {
                    c.push(l.clone());
                    if *l == shut {
                        pairs.push(cur.take().unwrap());
                    }
                }
            }
        }
        out.push(lines[i].clone());
        if ok && cur.is_none() {
            for p in pairs.into_iter().rev() {
                out.extend(p);
            }
        } else {
            out.extend(inner);
        }
        out.push(lines[end].clone());
        i = end + 1;
    }
    out
}

/// The prefix of a namespace declared on a node is d<level>p<number>, the level the node's depth;
/// descendants that use it are renamed with it.
fn renumber_prefixes(body: &str) -> String {
    struct A {
        depth: usize,
        old: String,
        nw: String,
    }
    let mut active: Vec<A> = Vec::new();
    body.split(NL)
        .map(|line| {
            let depth = line.len() - line.trim_start_matches('\t').len();
            let closing = line[depth..].starts_with("</");
            active.retain(|a| a.depth < depth);
            let lvl = depth + 1;
            let mut n = 0;
            let mut fresh: Vec<A> = Vec::new();
            let mut line = crate::re!(r#" xmlns:d\d+p\d+=""#)
                .replace_all(line, |c: &regex::Captures| {
                    n += 1;
                    let all = &c[0];
                    let np = format!("d{lvl}p{n}");
                    fresh.push(A { depth, old: all[7..all.len() - 2].to_string(), nw: np.clone() });
                    format!(" xmlns:{np}=\"")
                })
                .into_owned();
            for a in active.iter().chain(fresh.iter()) {
                for (p, q) in [("\"", "\""), (">", ">"), ("<", "<"), ("</", "</")] {
                    line = line.replace(&format!("{p}{}:", a.old), &format!("{q}{}:", a.nw));
                }
            }
            if !closing {
                active.extend(fresh);
            }
            line
        })
        .collect::<Vec<_>>()
        .join(NL)
}

pub fn normalize_system_font_kind(xml: &str) -> String {
    crate::re!(r"(?s)<!--.*?-->|<!\[CDATA\[.*?\]\]>|<[\w:]+(?:\s[^<>]*)?/>")
        .replace_all(xml, |c: &regex::Captures| {
            let tag = &c[0];
            if !crate::re!(r"^<[\w:]").is_match(tag) || !tag.contains(" xsi:type=\"v8ui:Font\"") || !crate::re!(r#" ref="sys:[^"]+""#).is_match(tag) || tag.contains(" kind=\"") {
                return tag.to_string();
            }
            format!("{} kind=\"WindowsFont\"/>", &tag[..tag.len() - 2])
        })
        .into_owned()
}

pub fn normalize_appearance_template(xml: &str, v85: bool, format: &str) -> String {
    let palette = v85 || format == "85" || format == "854";
    let old_prefix = crate::re!(r"\bxsd:").is_match(xml);
    let omit_unused_palette = format == "83" && !crate::re!(r"\bpal:").is_match(xml);
    let xml = crate::re!(r#"<AppearanceTemplate((?: xmlns(?::\w+)?="[^"]*")*)(/?)>"#)
        .replacen(xml, 1, |c: &regex::Captures| {
            let parts: Vec<String> = crate::re!(r#" xmlns(?::\w+)?="[^"]*""#).find_iter(&c[1]).map(|m| m.as_str().to_string()).collect();
            let default: Vec<String> = parts.iter().filter(|d| d.starts_with(" xmlns=")).cloned().collect();
            let mut named: Vec<String> = parts.iter().filter(|d| !d.starts_with(" xmlns=")).cloned().collect();
            if !old_prefix && !named.iter().any(|d| d.starts_with(" xmlns:xs=")) {
                named = named
                    .into_iter()
                    .map(|d| if d == " xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\"" { " xmlns:xs=\"http://www.w3.org/2001/XMLSchema\"".to_string() } else { d })
                    .collect();
            }
            let pd = format!(" xmlns:pal=\"{PALETTE}\"");
            if omit_unused_palette {
                named.retain(|d| *d != pd);
            } else if palette && !named.iter().any(|d| d.starts_with(" xmlns:pal=")) {
                named.push(pd);
            }
            named.sort();
            format!("<AppearanceTemplate{}{}{}>", default.concat(), named.concat(), &c[2])
        })
        .into_owned();
    font_scale(&normalize_system_font_kind(&xml), None)
}

fn line_filter(body: &str, keep: impl Fn(&str) -> bool) -> String {
    body.split(NL).filter(|l| keep(l)).collect::<Vec<_>>().join(NL)
}

/// The stored schema → the schema as the export writes it (after the XML declaration of the stream).
pub fn dcs_normalize(s: &str, opts: &DcsOpts) -> String {
    let v85 = opts.v85;
    let parts: Vec<String> = s.split("<?xml").filter(|p| p.contains('>')).map(|p| format!("<?xml{p}")).collect();
    let head = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>{NL}");
    let Some(first) = parts.first() else { return head };
    let legacy = parts.len() == 1
        && crate::re!(r"<DataCompositionSchema[\s>]").is_match(first)
        && crate::re!(r"(?m)^\t<defaultSettings[\s/>]").is_match(first)
        && !crate::re!(r"(?m)^\t<settingsVariant[\s>]").is_match(first);
    let mut body = dcs_rewrite(first, false, v85, legacy);
    if legacy {
        body = normalize_system_font_kind(&legacy_settings_variant(&body, v85, opts.script_variant.as_deref()));
    }
    let variants: Vec<String> = parts[1..].iter().filter(|p| p.contains("<Settings") && !p.contains("<SchemaFile")).map(|p| dcs_rewrite(p, true, v85, false)).collect();
    // the schema's templates are a document of their own after the settings: they go before the first variant
    for p in &parts[1..] {
        if !p.contains("<SchemaFile") || !crate::re!(r"<(template|groupTemplate|groupHeaderTemplate|fieldTemplate|totalFieldsTemplate)[ >]").is_match(p) {
            continue;
        }
        let mut looks: Vec<String> = Vec::new();
        let p = crate::re!(r#"\s*<appearance xmlns="http://v8\.1c\.ru/8\.1/data-composition-system/area-template"[^>]*?(?:/>|>((?s:.)*?)</appearance>)"#)
            .replace_all(p, |c: &regex::Captures| {
                looks.push(c.get(1).map(|m| m.as_str().to_string()).unwrap_or_default());
                String::new()
            })
            .into_owned();
        let p = crate::re!(r"(\t*)<dcsat:appIndex>(\d+)</dcsat:appIndex>")
            .replace_all(&p, |c: &regex::Captures| {
                let tabs = &c[1];
                let Some(look) = c[2].parse::<usize>().ok().and_then(|n| looks.get(n)) else { return c[0].to_string() };
                let lines: Vec<String> = crate::re!(r"\r?\n")
                    .split(look.trim_end())
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| format!("{tabs}{}", l.strip_prefix('\t').unwrap_or(l)))
                    .collect();
                if lines.is_empty() {
                    String::new()
                } else {
                    format!("{tabs}<dcsat:appearance>{NL}{}{NL}{tabs}</dcsat:appearance>", lines.join(NL))
                }
            })
            .into_owned();
        let rewritten = dcs_rewrite(&p, false, false, false);
        let opening = rewritten.find("<DataCompositionSchema");
        let start = opening.and_then(|o| rewritten[o..].find('>').map(|g| o + g + 1));
        let end = rewritten.rfind("</DataCompositionSchema>");
        let inner = match (start, end) {
            (Some(s0), Some(e)) if e > s0 => {
                let x = &rewritten[s0..e];
                let x = x.strip_prefix("\r\n").or_else(|| x.strip_prefix('\n')).unwrap_or(x);
                x.trim_end_matches(js_ws).to_string()
            }
            _ => String::new(),
        };
        let at = body.find(&format!("{NL}{TAB}<settingsVariant>")).or_else(|| body.rfind(&format!("{NL}</DataCompositionSchema>")));
        if let (false, Some(at)) = (inner.is_empty(), at) {
            body = format!("{}{NL}{inner}{}", &body[..at], &body[at..]);
        }
    }
    // every settingsVariant gets its settings after the presentation
    let close_variant = format!("{NL}{TAB}</settingsVariant>");
    let chunks: Vec<&str> = body.split(&close_variant).collect();
    let mut vi = 0;
    let n = chunks.len();
    body = chunks
        .iter()
        .enumerate()
        .map(|(k, chunk)| {
            if k < n - 1 {
                let v = variants.get(vi).map(|v| {
                    vi += 1;
                    format!("{NL}{v}")
                });
                format!("{chunk}{}{close_variant}", v.unwrap_or_default())
            } else {
                chunk.to_string()
            }
        })
        .collect();
    // empty collections the export does not write
    body = line_filter(&body, |l| !crate::re!(r"^\t*<(appearance|inputParameters|dcsset:outputParameters|dcsat:appearance|dcsset:dataParameters|dcsset:order)/>$").is_match(l));
    body = crate::re!(r"(?s)<calculatedField>.*?</calculatedField>")
        .replace_all(&body, |c: &regex::Captures| {
            crate::re!(r"(?s)<appearance>(.*?)</appearance>")
                .replace_all(&c[0], |a: &regex::Captures| {
                    let items = &a[1];
                    let format = crate::re!(r#"(?m)^([ \t]*<dcscor:item xsi:type="dcsset:SettingsParameterValue">\r?\n)[ \t]*<dcscor:use>(true|false)</dcscor:use>\r?\n([ \t]*<dcscor:parameter>(?:Format|Формат)</dcscor:parameter>\r?\n[ \t]*<dcscor:value xsi:type="xs:string")(/>|>[^<]*</dcscor:value>)(\r?\n[ \t]*</dcscor:item>\r?\n)"#);
                    let kept = format
                        .replace_all(items, |f: &regex::Captures| {
                            if &f[2] == "true" {
                                format!("{}{}{}{}", &f[1], &f[3], &f[4], &f[5])
                            } else if &f[4] == "/>" {
                                String::new()
                            } else {
                                f[0].to_string()
                            }
                        })
                        .into_owned();
                    if kept == items {
                        a[0].to_string()
                    } else if !kept.trim_matches(js_ws).is_empty() {
                        format!("<appearance>{kept}</appearance>")
                    } else {
                        "<appearance/>".into()
                    }
                })
                .into_owned()
        })
        .into_owned();
    // settings and a table cell left with nothing close themselves
    for tag in ["dcsset:settings", "settings", "dcsat:tableCell"] {
        let re = crate::from_bin::dyn_re(&format!(r"<({tag})((?: [^>]*[^/>])?)>(?:[ \t]*\r?\n)+[ \t]*</{tag}>")).unwrap();
        body = re.replace_all(&body, "<$1$2/>").into_owned();
    }
    body = crate::re!(r"(</dcsat:item>\r?\n)(?:[ \t]*\r?\n)+([ \t]*</dcsat:tableCell>)").replace_all(&body, "$1$2").into_owned();
    body = crate::re!(r#"<(dcsset:item xsi:type="dcsset:StructureItemTable")>[\t\r\n ]*</dcsset:item>"#).replace_all(&body, "<$1/>").into_owned();
    body = crate::re!(r#"<(dcscor:value xsi:type="v8:LocalStringType")>\s*<v8:item>\s*<v8:lang>[^<]+</v8:lang>\s*<v8:content/>\s*</v8:item>\s*</dcscor:value>"#)
        .replace_all(&body, "<$1/>")
        .into_owned();
    let empty = HashMap::new();
    let gn = opts.names.unwrap_or(&empty);
    let std_pictures = table("STD_PICTURE_UUID").as_object();
    // a colour of the style by its name
    body = crate::re!(r#"(xsi:type="v8ui:Color">)0:([0-9a-f-]{36})<"#)
        .replace_all(&body, |c: &regex::Captures| match gn.get(&c[2]).and_then(|n| n.strip_prefix("StyleItem.")) {
            Some(n) => format!("{}style:{n}<", &c[1]),
            None => c[0].to_string(),
        })
        .into_owned();
    // a colour of the style in an element of its own (a chart's or an appearance's colour): by its name too
    body = crate::re!(r#"(<[A-Za-z0-9]+:color>)0:([0-9a-f-]{36})<"#)
        .replace_all(&body, |c: &regex::Captures| match gn.get(&c[2]).and_then(|n| n.strip_prefix("StyleItem.")) {
            Some(n) => format!("{}style:{n}<", &c[1]),
            None => c[0].to_string(),
        })
        .into_owned();
    // a font of the style by its name
    body = crate::re!(r#"<[^<>]*\s+kind="StyleItem"[^<>]*>"#)
        .replace_all(&body, |c: &regex::Captures| {
            crate::re!(r#"\s+ref="0:([0-9a-f-]{36})""#)
                .replace_all(&c[0], |a: &regex::Captures| match gn.get(&a[1]).and_then(|n| n.strip_prefix("StyleItem.")) {
                    Some(n) => a[0].replace(&format!("0:{}", &a[1]), &format!("style:{n}")),
                    None => a[0].to_string(),
                })
                .into_owned()
        })
        .into_owned();
    // compact references in the 8.3 export name known common and standard pictures in the UI namespace
    body = crate::re!(r#"(xsi:type="v8ui:Picture"(?: t="(?:true|false)")? ref=")0:([0-9a-f-]{36})""#)
        .replace_all(&body, |c: &regex::Captures| {
            let id = &c[2];
            let mut name = gn.get(id).filter(|n| crate::re!(r"^CommonPicture\.[^.]+$").is_match(n)).map(|n| n[14..].to_string());
            if name.is_none() && !v85 && opts.names.is_some() {
                name = std_pictures.and_then(|m| m.get(id)).and_then(|v| v.as_str()).map(String::from);
            }
            match name {
                Some(n) => format!("{}v8ui:{n}\"", &c[1]),
                None => c[0].to_string(),
            }
        })
        .into_owned();
    body = crate::re!(r"\bv8ui:(StandardBeginningDate(?:Variant)?|variant|date)\b").replace_all(&body, "v8:$1").into_owned();
    {
        let all: Vec<&str> = body.split(NL).collect();
        let empty_ref = crate::re!(r#"^(\t*)<(value|dcsset:right|dcscor:value) xsi:type="dcscor:DesignTimeValue"/>$"#);
        let item = crate::re!(r#"<dcscor:item xsi:type="dcsset:SettingsParameterValue">$"#);
        let mut lines3: Vec<String> = Vec::new();
        for (k, line) in all.iter().enumerate() {
            let line = match empty_ref.captures(line) {
                Some(rx) => format!("{}<{} xsi:nil=\"true\"/>", &rx[1], &rx[2]),
                None => line.to_string(),
            };
            let pm = crate::re!(r"^(\t*)<dcscor:parameter>[^<]*</dcscor:parameter>$").captures(&line).map(|c| c[1].to_string());
            lines3.push(line);
            if let Some(tabs) = pm {
                let prev = if k > 0 { all[k - 1] } else { "" };
                let prev2 = if k > 1 { all[k - 2] } else { "" };
                if (item.is_match(prev) || prev.contains("<dcscor:use>") && item.is_match(prev2)) && !crate::re!(r"^\t*<dcscor:value").is_match(all.get(k + 1).copied().unwrap_or("")) {
                    lines3.push(format!("{tabs}<dcscor:value xsi:nil=\"true\"/>"));
                }
            }
        }
        body = lines3.join(NL);
    }
    // an empty scalar operand is omitted; in a list it is a member and stays
    body = crate::re!(r#"(?s)<!--.*?-->|<!\[CDATA\[.*?\]\]>|<dcsset:item xsi:type="dcsset:FilterItemComparison">.*?</dcsset:item>"#)
        .replace_all(&body, |c: &regex::Captures| {
            let item = &c[0];
            if item.as_bytes().get(1) == Some(&b'!') || !crate::re!(r"<dcsset:comparisonType>(?:Equal|NotEqual)</dcsset:comparisonType>").is_match(item) {
                return item.to_string();
            }
            crate::re!(r#"(?m)^[\t ]*<dcsset:right xsi:nil="true"/>\r?\n"#).replace_all(item, "").into_owned()
        })
        .into_owned();
    if !v85 {
        body = body.replace(&format!(" xmlns:pal=\"{PALETTE}\""), "");
    }
    let cc = r#"="http://v8\.1c\.ru/8\.1/data/enterprise/current-config">"#;
    if legacy {
        let re = crate::from_bin::dyn_re(&format!(r"^\t*<v8:TypeSet xmlns:(\w+){cc}(\w+):(?:ChartOfCharacteristicTypes|Catalog)Selection[^<]*</v8:TypeSet>$")).unwrap();
        body = line_filter(&body, |l| !re.captures(l).is_some_and(|c| c[1] == c[2]));
    }
    // a configuration's own type has no name without the configuration: the type is dropped, an empty list too
    let ref_re = crate::from_bin::dyn_re(&format!(r"^\t*<v8:Type xmlns:(d\dp1){cc}(d\dp1):(Catalog|Document|Enum|ChartOfCharacteristicTypes|ChartOfAccounts|ChartOfCalculationTypes|ExchangePlan|BusinessProcess|Task)Ref\.([^<.]+)</v8:Type>$")).unwrap();
    let own_re = crate::from_bin::dyn_re(&format!(r"^\t*<v8:(Type|TypeSet) xmlns:(d\dp1){cc}(d\dp1):[A-Za-z]+\.[^<]+</v8:(Type|TypeSet)>$")).unwrap();
    let lines2: Vec<&str> = body
        .split(NL)
        .filter(|l| {
            if opts.types.is_some() {
                let Some(rx) = opts.ref_exists else { return true };
                return match ref_re.captures(l).filter(|c| c[1] == c[2]) {
                    Some(c) => rx(&c[3], &c[4]),
                    None => true,
                };
            }
            if let Some(c) = crate::re!(r"^\t*<v8:TypeId>([0-9a-f-]{36})</v8:TypeId>$").captures(l) {
                return !opts.designer || by_type_id("platform", &c[1]).is_some() || by_type_id("sets", &c[1]).is_some();
            }
            !own_re.captures(l).is_some_and(|c| c[1] == c[4] && c[2] == c[3])
        })
        .collect();
    body = lines2
        .iter()
        .enumerate()
        .filter(|(k, l)| {
            let open = crate::re!(r"^\t*<valueType>$");
            let close = crate::re!(r"^\t*</valueType>$");
            !(open.is_match(l) && lines2.get(k + 1).is_some_and(|n| close.is_match(n))) && !(close.is_match(l) && *k > 0 && open.is_match(lines2[k - 1]))
        })
        .map(|(_, l)| *l)
        .collect::<Vec<_>>()
        .join(NL);
    if opts.types.is_none() && opts.designer {
        body = crate::re!(r#"(xsi:type="[A-Za-z0-9]*:?Color">)0:[0-9a-f-]{36}<"#).replace_all(&body, "${1}auto<").into_owned();
    }
    if opts.types.is_none() && !opts.designer {
        body = crate::re!(r#"(xsi:type="[A-Za-z0-9]*:?Color">)style:[^<]*[А-Яа-яЁё][^<]*<"#).replace_all(&body, "${1}auto<").into_owned();
    }
    if opts.types.is_none() && opts.designer {
        body = crate::re!(r#"(xsi:type="[A-Za-z0-9]*:?Font") ref="0:[0-9a-f-]{36}"[^>]*? kind="StyleItem"/>"#).replace_all(&body, "$1 kind=\"AutoFont\"/>").into_owned();
    }
    // a name of a platform type in <v8:Type> carries the v8 prefix
    body = crate::re!(r"<v8:Type>([^<:]+)</v8:Type>").replace_all(&body, "<v8:Type>v8:$1</v8:Type>").into_owned();
    {
        let mut lines: Vec<String> = body.split(NL).map(String::from).collect();
        dcs_type_lines(&mut lines, opts.types);
        body = lines.join(NL);
    }
    if let Some(any_ib) = opts.any_ib {
        let re = crate::from_bin::dyn_re(&format!(r"(<v8:TypeSet xmlns:(\w+){cc}(\w+):)Any(?:IB)?Ref</v8:TypeSet>")).unwrap();
        body = re
            .replace_all(&body, |c: &regex::Captures| {
                if c[2] != c[3] {
                    return c[0].to_string();
                }
                format!("{}{}</v8:TypeSet>", &c[1], if any_ib { "AnyIBRef" } else { "AnyRef" })
            })
            .into_owned();
    }
    // an area template declares no style namespace of its own: a colour in its appearance brings it along
    {
        let mut in_area = false;
        body = body
            .split(NL)
            .map(|line| {
                if line.contains("<dcsat:appearance>") || crate::re!(r"^\t*<appearance>$").is_match(line) {
                    in_area = true;
                } else if line.contains("</dcsat:appearance>") || crate::re!(r"^\t*</appearance>$").is_match(line) {
                    in_area = false;
                }
                let color = if legacy && in_area { line.replace(" xmlns:style=\"http://v8.1c.ru/8.1/data/ui/style\"", "") } else { line.to_string() };
                match crate::re!(r#"^(\t*)<dcscor:value xsi:type="v8ui:Color">style:([^<]+)</dcscor:value>$"#).captures(&color).filter(|_| in_area) {
                    Some(cm) => {
                        let dp = format!("d{}p1", cm[1].len() + 1);
                        format!("{}<dcscor:value xmlns:{dp}=\"http://v8.1c.ru/8.1/data/ui/style\" xsi:type=\"v8ui:Color\">{dp}:{}</dcscor:value>", &cm[1], &cm[2])
                    }
                    None => line.to_string(),
                }
            })
            .collect::<Vec<_>>()
            .join(NL);
    }
    if opts.types.is_none() && !opts.designer {
        body = crate::re!(r#"<dcscor:value xmlns:(d\dp\d)="http://v8\.1c\.ru/8\.1/data/ui/style" xsi:type="v8ui:Color">(d\dp\d):[^<]*[А-Яа-яЁё][^<]*<"#)
            .replace_all(&body, |c: &regex::Captures| if c[1] == c[2] { "<dcscor:value xsi:type=\"v8ui:Color\">auto<".to_string() } else { c[0].to_string() })
            .into_owned();
    }
    if body.contains("xsi:type=\"v8ui:Picture\"") {
        let convert = v85 && opts.names.is_some() && std_pictures.is_some();
        let common_names: HashSet<&str> = if convert { gn.values().map(String::as_str).collect() } else { HashSet::new() };
        let standard_names: HashSet<&str> = if convert { std_pictures.unwrap().values().filter_map(|v| v.as_str()).collect() } else { HashSet::new() };
        body = body
            .split(NL)
            .map(|line| {
                let Some(m) = crate::re!(r#"^(\t*)<(dcscor:value|dcsset:right|value|v8:Value) xsi:type="v8ui:Picture"(?: t="(true|false)")?(?: ref="(0|v8ui):([^"]+)")?/>$"#).captures(line) else {
                    return line.to_string();
                };
                let tabs = &m[1];
                let tag = &m[2];
                let dp = format!("d{}p1", tabs.len() + 1);
                let readable = format!("{tabs}<{tag} xmlns:{dp}=\"http://v8.1c.ru/8.3/xcf/readable\" xsi:type=\"{dp}:Picture\"");
                let Some(kind) = m.get(4) else {
                    return if v85 { format!("{readable}/>") } else { line.replace(" t=\"true\"", "") };
                };
                if !convert {
                    return line.to_string();
                }
                let key = &m[5];
                let r = if kind.as_str() == "0" {
                    match gn.get(key) {
                        Some(n) if n.starts_with("CommonPicture.") => Some(n.clone()),
                        _ => std_pictures.and_then(|s| s.get(key)).and_then(|v| v.as_str()).map(|s| format!("StdPicture.{s}")),
                    }
                } else if common_names.contains(format!("CommonPicture.{key}").as_str()) {
                    Some(format!("CommonPicture.{key}"))
                } else if standard_names.contains(key) {
                    Some(format!("StdPicture.{key}"))
                } else {
                    None
                };
                let Some(r) = r else { return line.to_string() };
                // 8.5.1 keeps a standard picture as a reference: only 8.5.4 writes the readable form
                if opts.format == "85" {
                    if let Some(std) = r.strip_prefix("StdPicture.") {
                        return format!("{tabs}<{tag} xsi:type=\"v8ui:Picture\" ref=\"v8ui:{std}\"/>");
                    }
                }
                [
                    format!("{readable}>"),
                    format!("{tabs}{TAB}<{dp}:Ref>{}</{dp}:Ref>", crate::from_bin::esc(&r)),
                    format!("{tabs}{TAB}<{dp}:LoadTransparent>{}</{dp}:LoadTransparent>", m.get(3).map_or("true", |x| x.as_str())),
                    format!("{tabs}</{tag}>"),
                ]
                .join(NL)
            })
            .collect::<Vec<_>>()
            .join(NL);
    }
    if !opts.designer {
        let lines: Vec<String> = body.split(NL).map(String::from).collect();
        body = reverse_map_pairs(&lines).join(NL);
    }
    body = renumber_prefixes(&body);
    if opts.html82 || opts.script_variant.as_deref() == Some("Russian") {
        body = crate::re!(r"(<dcscor:parameter>)([A-Za-z]+)(?:\.([A-Za-z]+))?(</dcscor:parameter>)")
            .replace_all(&body, |c: &regex::Captures| {
                let n = &c[2];
                let ru = dcs_parameter_ru(n);
                let rs = c.get(3).map(|s| dcs_parameter_ru(&format!("{n}.{}", s.as_str())));
                match (ru, rs) {
                    (Some(ru), None) => format!("{}{ru}{}", &c[1], &c[4]),
                    (Some(ru), Some(Some(rs))) => format!("{}{ru}.{rs}{}", &c[1], &c[4]),
                    _ => c[0].to_string(),
                }
            })
            .into_owned();
    }
    format!("{head}{body}")
}

/// Template.xml of a schema and the pictures 8.5 keeps beside it (templateContent).
pub fn schema_files(name: &str, bytes: &[u8], opts: &DcsOpts, notes: &mut Vec<String>) -> Vec<(String, Vec<u8>)> {
    let s = crate::from_bin::utf8(bytes);
    let Some(at) = s.find("<?xml") else {
        notes.push(format!("Макет {name}: нет XML"));
        return Vec::new();
    };
    let mut dcs = font_scale(&dcs_normalize(&s[at..], opts), opts.compatibility);
    let inline = crate::re!(r#"(?m)^(\t*)<([\w:]+) xsi:type="v8ui:Picture">([A-Za-z0-9+/=\s]+)</([\w:]+)>"#);
    let bom = crate::from_bin::BOM;
    if opts.format == "83" {
        dcs = inline
            .replace_all(&dcs, |c: &regex::Captures| {
                if c[2] != c[4] {
                    return c[0].to_string();
                }
                let data: String = c[3].chars().filter(|c| !c.is_whitespace()).collect();
                let wrapped = data.as_bytes().chunks(64).map(|ch| std::str::from_utf8(ch).unwrap()).collect::<Vec<_>>().join("\r\n");
                c[0].replacen(&c[3], &wrapped, 1)
            })
            .into_owned();
        return vec![("Template.xml".into(), format!("{bom}{dcs}").into_bytes())];
    }
    let mut pictures: Vec<(String, String)> = Vec::new();
    let mut by_name: Vec<(String, String, Vec<u8>)> = Vec::new();
    for c in inline.captures_iter(&dcs) {
        if c[2] != c[4] {
            continue;
        }
        let b64: String = c[3].chars().filter(|c| !c.is_whitespace()).collect();
        let data = crate::from_bin::b64(&b64);
        let n = format!("value.{}", crate::from_bin::form::element::picture_ext_pub(&data));
        pictures.push((n.clone(), b64.clone()));
        match by_name.iter_mut().find(|e| e.0 == n) {
            Some(e) => {
                e.1 = b64;
                e.2 = data;
            }
            None => by_name.push((n, b64, data)),
        }
    }
    let mut index = 0;
    dcs = inline
        .replace_all(&dcs, |c: &regex::Captures| {
            if c[2] != c[4] {
                return c[0].to_string();
            }
            let n = pictures[index].0.clone();
            index += 1;
            let tabs = &c[1];
            let tag = &c[2];
            let dp = format!("d{}p1", tabs.len() + 1);
            [
                format!("{tabs}<{tag} xmlns:{dp}=\"http://v8.1c.ru/8.3/xcf/readable\" xsi:type=\"{dp}:Picture\">"),
                format!("{tabs}\t<{dp}:Abs>{n}</{dp}:Abs>"),
                format!("{tabs}\t<{dp}:LoadTransparent>true</{dp}:LoadTransparent>"),
                format!("{tabs}</{tag}>"),
            ]
            .join("\r\n")
        })
        .into_owned();
    let mut out = vec![("Template.xml".to_string(), format!("{bom}{dcs}").into_bytes())];
    for (n, _, d) in by_name {
        out.push((format!("Template/{n}"), d));
    }
    out
}

