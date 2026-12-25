//! EDT -> XML для малых форматов: права ролей, командный интерфейс, расписание.
//! Перенос tools/edt-xml/rights.mjs и misc-rev.mjs (v8conv, MIT).
use super::object::format_of_project;
use crate::common::fs::{read_file, strip_bom, BOM};
use crate::tree::parse::{parse, Element};
use crate::tree::write::{a, el, serialize_cfg, N};
use anyhow::Result;
use regex::Regex;
use std::path::Path;
use std::sync::OnceLock;

type Files = Vec<(String, Vec<u8>)>;

fn read_edt(src: &Path, rel: &str) -> Result<Element> {
    let b = read_file(src, rel)?;
    parse(&String::from_utf8_lossy(strip_bom(&b)))
}

fn txt(e: Option<&Element>) -> String {
    e.map(|e| e.text.clone()).unwrap_or_default()
}

/// Путь файла Ext рядом с ресурсом EDT: Configuration/ - это корень выгрузки.
fn ext_path(rel: &str, name: &str) -> String {
    let mut parts: Vec<&str> = rel.split('/').collect();
    parts.pop();
    if parts == ["Configuration"] {
        parts.clear();
    }
    parts.push("Ext");
    let file = format!("{name}.xml");
    parts.push(&file);
    parts.join("/")
}

fn out(rel: &str, name: &str, mut root: N) -> Files {
    vec![(ext_path(rel, name), serialize_cfg(&mut root))]
}

fn leaf(name: &str, text: &str, attrs: Vec<(String, String)>) -> N {
    el(name, attrs, vec![], Some(text.to_string()))
}

fn ver() -> (String, String) {
    a("version", "2.20")
}

// ---- права ролей ----

const XML_ROOT: &str = r#"<Rights xmlns="http://v8.1c.ru/8.2/roles" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:type="Rights" version="2.20">"#;

pub fn rights(src: &Path, rel: &str) -> Result<Files> {
    static ROOT: OnceLock<Regex> = OnceLock::new();
    static COND: OnceLock<Regex> = OnceLock::new();
    let b = read_file(src, rel)?;
    let t = String::from_utf8_lossy(&b);
    let t = t.strip_suffix("\r\n").unwrap_or(&t).to_string();
    // EDT хранит все концы строк как CRLF; Конфигуратор пишет LF внутри условия ограничения.
    let cond = COND.get_or_init(|| Regex::new(r"<condition>[^<]*</condition>").unwrap());
    let t = cond.replace_all(&t, |c: &regex::Captures| c[0].replace("\r\n", "\n"));
    let root = ROOT.get_or_init(|| Regex::new(r"<Rights [^>]*>").unwrap());
    let head = XML_ROOT.replace("2.20", &format_of_project(src, 8003027));
    let t = root.replacen(&t, 1, regex::NoExpand(&head));
    let mut data = BOM.to_vec();
    data.extend_from_slice(t.as_bytes());
    Ok(vec![(rel.trim_end_matches("Rights.rights").to_string() + "Ext/Rights.xml", data)])
}

// ---- командный интерфейс ----

fn visibility(v: Option<&Element>) -> N {
    let flag = |e: Option<&Element>| if txt(e) == "true" { "true" } else { "false" };
    let mut inner = vec![leaf("xr:Common", flag(v.and_then(|v| v.kid("common"))), vec![])];
    if let Some(v) = v {
        for r in v.kids_named("for") {
            inner.push(leaf(
                "xr:Value",
                flag(r.kid("value")),
                vec![a("name", &txt(r.kid("role")))],
            ));
        }
    }
    el("Visibility", vec![], inner, None)
}

pub fn cmi(src: &Path, rel: &str) -> Result<Files> {
    let doc = read_edt(src, rel)?;
    // Ручное размещение хранит только файл основного раздела.
    let main = rel.ends_with("/MainSectionCommandInterface.cmi");
    let placement = if main { "Manual" } else { "Auto" };
    let cmd = |name: &str, children: Vec<N>| el("Command", vec![a("name", name)], children, None);
    let mut sections = Vec::new();
    let mut groups: Vec<String> = Vec::new();
    for s in &doc.children {
        match s.local.as_str() {
            "commandsVisibility" => sections.push(el(
                "CommandsVisibility",
                vec![],
                s.kids_named("visibilityFragments")
                    .map(|f| cmd(&txt(f.kid("command")), vec![visibility(f.kid("visible"))]))
                    .collect(),
                None,
            )),
            "commandsPlacement" => sections.push(el(
                "CommandsPlacement",
                vec![],
                s.kids_named("placementFragments")
                    .flat_map(|f| {
                        let g = txt(f.kid("group"));
                        f.kids_named("commands")
                            .map(|c| {
                                cmd(&c.text, vec![leaf("CommandGroup", &g, vec![]), leaf("Placement", placement, vec![])])
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect(),
                None,
            )),
            "commandsOrder" => {
                let mut list = Vec::new();
                for f in s.kids_named("orderFragments") {
                    let g = txt(f.kid("group"));
                    if !groups.contains(&g) {
                        groups.push(g.clone());
                    }
                    for c in f.kids_named("commands") {
                        list.push(cmd(&c.text, vec![leaf("CommandGroup", &g, vec![])]));
                    }
                }
                sections.push(el("CommandsOrder", vec![], list, None));
            }
            "subsystemsVisibility" => sections.push(el(
                "SubsystemsVisibility",
                vec![],
                s.kids_named("visibilityFragments")
                    .map(|f| {
                        el(
                            "Subsystem",
                            vec![a("name", &txt(f.kid("subsystem")))],
                            vec![visibility(f.kid("visible"))],
                            None,
                        )
                    })
                    .collect(),
                None,
            )),
            "subsystemsOrder" => sections.push(el(
                "SubsystemsOrder",
                vec![],
                s.kids_named("subsystems").map(|i| leaf("Subsystem", &i.text, vec![])).collect(),
                None,
            )),
            _ => {}
        }
    }
    // GroupsOrder - группы CommandsOrder в порядке появления, после остальных разделов.
    if sections.iter().any(|s| s.name == "CommandsOrder") {
        sections.push(el(
            "GroupsOrder",
            vec![],
            groups.iter().map(|g| leaf("Group", g, vec![])).collect(),
            None,
        ));
    }
    let name = if main { "MainSectionCommandInterface" } else { "CommandInterface" };
    let ns = vec![
        a("xmlns", "http://v8.1c.ru/8.3/xcf/extrnprops"),
        a("xmlns:xr", "http://v8.1c.ru/8.3/xcf/readable"),
        a("xmlns:xs", "http://www.w3.org/2001/XMLSchema"),
        a("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
        ver(),
    ];
    Ok(out(rel, name, el("CommandInterface", ns, sections, None)))
}

// ---- расписание ----

const XML_ATTRS: &[&str] = &[
    "BeginDate", "EndDate", "BeginTime", "EndTime", "CompletionTime", "CompletionInterval",
    "RepeatPeriodInDay", "RepeatPause", "WeekDayInMonth", "DayInMonth", "WeeksPeriod", "DaysRepeatPeriod",
];
const DAYS: &[&str] = &["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS: &[&str] = &["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Все атрибуты в порядке Конфигуратора; нулевые значения, которые EDT опускает, возвращаются.
fn schedule_attrs(x: &Element, daily: bool) -> Vec<(String, String)> {
    XML_ATTRS
        .iter()
        .map(|n| {
            let e = n[..1].to_lowercase() + &n[1..];
            let v = x.attrs.iter().find(|a| a.local == e).map(|a| a.value.clone()).unwrap_or_else(|| {
                if n.ends_with("Date") {
                    if daily { "0001-01-01" } else { "0" }.into()
                } else if n.ends_with("Time") {
                    "00:00:00".into()
                } else if *n == "WeeksPeriod" && daily {
                    "1".into()
                } else {
                    "0".into()
                }
            });
            (n.to_string(), v)
        })
        .collect()
}

fn schedule_list(x: &Element, names: &[&str], list: &str) -> String {
    x.kids_named(list)
        .map(|n| (names.iter().position(|m| *m == n.text).map_or(0, |i| i + 1)).to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

fn ent_list(name: &str, v: String) -> N {
    el(format!("ent:{name}"), vec![], vec![], if v.is_empty() { None } else { Some(v) })
}

/// HomePageWorkArea.hpwa → Ext/HomePageWorkArea.xml: the template and the forms of each column.
pub fn hpwa(src: &Path, rel: &str) -> Result<Files> {
    let d = read_edt(src, rel)?;
    let template = d.kid_text("workingAreaTemplate").unwrap_or("").to_string();
    let mut kids = Vec::new();
    if !template.is_empty() {
        kids.push(leaf("WorkingAreaTemplate", &template, vec![]));
    }
    let names: &[&str] = if template == "OneColumn" { &["Column"] } else { &["LeftColumn", "RightColumn"] };
    for (col, name) in d.kids_named("columns").zip(names.iter()) {
        let items = col
            .kids_named("items")
            .map(|i| {
                let mut f = Vec::new();
                if let Some(x) = i.kid_text("form") {
                    f.push(leaf("Form", x, vec![]));
                }
                if let Some(x) = i.kid_text("height") {
                    f.push(leaf("Height", x, vec![]));
                }
                let mut vis = Vec::new();
                let v = i.kid("visibility");
                vis.push(leaf("xr:Common", if v.and_then(|v| v.kid_text("common")) == Some("true") { "true" } else { "false" }, vec![]));
                for r in v.into_iter().flat_map(|v| v.kids_named("for")) {
                    let value = if r.kid_text("value") == Some("true") { "true" } else { "false" };
                    vis.push(leaf("xr:Value", value, vec![a("name", r.kid_text("role").unwrap_or(""))]));
                }
                f.push(el("Visibility", vec![], vis, None));
                el("Item", vec![], f, None)
            })
            .collect();
        kids.push(el(*name, vec![], items, None));
    }
    let ns = vec![
        a("xmlns", "http://v8.1c.ru/8.3/xcf/extrnprops"),
        a("xmlns:xr", "http://v8.1c.ru/8.3/xcf/readable"),
        a("xmlns:xs", "http://www.w3.org/2001/XMLSchema"),
        a("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
        ver(),
    ];
    Ok(out(rel, "HomePageWorkArea", el("HomePageWorkArea", ns, kids, None)))
}

/// The panels of the client application interface by name, in the order the export lists their definitions.
const CAI_PANELS: [(&str, &str); 5] = [
    ("SectionPanel", "b553047f-c9aa-4157-978d-448ecad24248"),
    ("FavoritePanel", "13322b22-3960-4d68-93a6-fe2dd7f28ca3"),
    ("HistoryPanel", "c933ac92-92cd-459d-81cc-e0c8a83ced99"),
    ("OpenedPanel", "cbab57f2-a0f3-4f0a-89ea-4cb19570ab75"),
    ("FunctionsPanel", "b2735bd3-d822-4430-ba59-c9e869693b24"),
];

/// ClientApplicationInterface.cai → Ext/ClientApplicationInterface.xml.
pub fn cai(src: &Path, rel: &str) -> Result<Files> {
    let d = read_edt(src, rel)?;
    let mut kids = Vec::new();
    // EDT lists the sides top, bottom, left, right; the export top, left, bottom, right
    let mut sides: Vec<&Element> = d.children.iter().filter(|x| matches!(x.local.as_str(), "top" | "bottom" | "left" | "right")).collect();
    sides.sort_by_key(|x| ["top", "left", "bottom", "right"].iter().position(|s| *s == x.local).unwrap_or(4));
    for x in sides {
        let id = x.attr("id").unwrap_or("");
        let inner = if x.attr("type") == Some("cai:CaiGroup") {
            el("group", vec![a("id", id)], vec![], None)
        } else {
            let name = x.attr("name").unwrap_or("");
            let def = CAI_PANELS.iter().find(|(n, _)| *n == name).map(|(_, u)| *u).ok_or_else(|| anyhow::anyhow!("неизвестная панель {name}"))?;
            el("panel", vec![a("id", id)], vec![leaf("uuid", def, vec![])], None)
        };
        kids.push(el(x.local.as_str(), vec![], vec![inner], None));
    }
    for (_, u) in CAI_PANELS {
        kids.push(el("panelDef", vec![a("id", u)], vec![], None));
    }
    let ns = vec![
        a("xmlns", "http://v8.1c.ru/8.2/managed-application/core"),
        a("xmlns:xs", "http://www.w3.org/2001/XMLSchema"),
        a("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
        a("xsi:type", "InterfaceLayouter"),
    ];
    let mut files = out(rel, "ClientApplicationInterface", el("ClientApplicationInterface", ns, kids, None));
    // the platform writes an empty group open and closed, on two lines
    for (_, b) in files.iter_mut() {
        let t = String::from_utf8_lossy(b);
        let t = crate::re!(r#"(\r?\n)(\t+)(<group id="[^"]*")/>"#).replace_all(&t, "$1$2$3>$1$2</group>").into_owned();
        *b = t.into_bytes();
    }
    Ok(files)
}

/// Flowchart.scheme → Ext/Flowchart.xml: the reverse of to_edt flowchart_to_edt (the same XML without the format
/// version): the version back (in_format sets the project's), CRLF and the BOM of the dump.
pub fn flowchart(src: &Path, rel: &str) -> Result<Files> {
    let raw = read_file(src, rel)?;
    let t = String::from_utf8_lossy(strip_bom(&raw)).replace("\r\n", "\n");
    let t = crate::re!(r"(<GraphicalSchema\b[^>]*?)(/?>)").replacen(&t, 1, "$1 version=\"2.20\"$2").into_owned();
    let mut out = BOM.to_vec();
    out.extend_from_slice(crate::common::fs::crlf(&t).as_bytes());
    Ok(vec![(ext_path(rel, "Flowchart"), out)])
}

/// Configuration.distr → Ext/ParentConfigurations.bin: the form without parents only (the reverse of to_edt
/// distr_to_edt); a configuration on support keeps its parents in ParentConfigurations/*.cf.
pub fn distr(src: &Path, rel: &str) -> Result<Option<Files>> {
    let d = read_edt(src, rel)?;
    let v = d.attr("version").unwrap_or("");
    if !d.children.is_empty() || d.attr("updateAvailable") != Some("true") || v.is_empty() || !v.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(None);
    }
    let mut out = BOM.to_vec();
    out.extend_from_slice(format!("{{{v},0,0,0,1,0}}").as_bytes());
    Ok(Some(vec![("Ext/ParentConfigurations.bin".to_string(), out)]))
}

/// Template.htmldoc → Ext/Template.xml: the languages of the HTML document's pages.
pub fn htmldoc(src: &Path, rel: &str) -> Result<Files> {
    let d = read_edt(src, rel)?;
    let pages = d.kids_named("pages").map(|p| leaf("Page", p.attr("lang").unwrap_or(""), vec![])).collect();
    let ns = vec![
        a("xmlns", "http://v8.1c.ru/8.3/xcf/extrnprops"),
        a("xmlns:xs", "http://www.w3.org/2001/XMLSchema"),
        a("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
        ver(),
    ];
    Ok(out(rel, "Template", el("Help", ns, pages, None)))
}

pub fn schedule(src: &Path, rel: &str) -> Result<Files> {
    let s = read_edt(src, rel)?;
    let body = |x: &Element| {
        vec![
            ent_list("WeekDays", schedule_list(x, DAYS, "weekDays")),
            ent_list("Months", schedule_list(x, MONTHS, "months")),
        ]
    };
    let mut children = body(&s);
    for d in s.kids_named("dailySchedules") {
        children.push(el("ent:DetailedDailySchedules", schedule_attrs(d, true), body(d), None));
    }
    let ns = vec![
        a("xmlns", "http://v8.1c.ru/8.3/xcf/extrnprops"),
        a("xmlns:ent", "http://v8.1c.ru/8.1/data/enterprise"),
        a("xmlns:xs", "http://www.w3.org/2001/XMLSchema"),
        a("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
        ver(),
    ];
    Ok(out(
        rel,
        "Schedule",
        el("JobSchedule", ns, vec![el("Schedule", schedule_attrs(&s, false), children, None)], None),
    ))
}


#[cfg(test)]
mod tests {
    /// ST-25 (wb_test): empty groups come back as groups, the sides in the export's order.
    #[test]
    fn cai_groups_and_side_order() {
        let dir = std::env::temp_dir().join(format!("onec-cai-test-{}", std::process::id()));
        let rel = "Configuration/ClientApplicationInterface.cai";
        std::fs::create_dir_all(dir.join("Configuration")).unwrap();
        std::fs::write(
            dir.join(rel),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<cai:ClientApplicationInterface xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:cai="http://g5.1c.ru/v8/dt/cai">
  <top xsi:type="cai:CaiPanel" id="p1" name="SectionPanel" displayType="PictureAndText"/>
  <bottom xsi:type="cai:CaiPanel" id="p2" name="OpenedPanel"/>
  <left xsi:type="cai:CaiGroup" id="g1"/>
</cai:ClientApplicationInterface>"#,
        )
        .unwrap();
        let files = super::cai(&dir, rel).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let x = String::from_utf8_lossy(&files[0].1).to_string();
        let (t, l, b) = (x.find("<top>").unwrap(), x.find("<left>").unwrap(), x.find("<bottom>").unwrap());
        assert!(t < l && l < b, "{x}");
        assert!(x.contains(r#"<group id="g1""#), "{x}");
        // ST-30: an empty group is written open and closed, as the platform does
        assert!(x.contains("<group id=\"g1\">\r\n\t\t</group>"), "{x}");
    }

    /// ST-30: the business process's route map and the parents of a configuration come back from EDT
    /// (they waited as "not converted" before): the dump's bytes, BOM and CRLF.
    #[test]
    fn flowchart_and_parent_configurations_come_back() {
        let dir = std::env::temp_dir().join(format!("onec-st30-misc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let xml = "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<GraphicalSchema xmlns=\"http://v8.1c.ru/8.3/xcf/scheme\" version=\"2.20\">\r\n\t<BackColor>style:FieldBackColor</BackColor>\r\n</GraphicalSchema>";
        crate::common::fs::write_file(&dir.join("x"), "BusinessProcesses/Б/Ext/Flowchart.xml", xml.as_bytes()).unwrap();
        let edt = crate::to_edt::misc::flowchart_to_edt(&dir.join("x"), "BusinessProcesses/Б/Ext/Flowchart.xml").unwrap();
        crate::common::fs::write_file(&dir.join("e"), "BusinessProcesses/Б/Flowchart.scheme", &edt).unwrap();
        let back = super::flowchart(&dir.join("e"), "BusinessProcesses/Б/Flowchart.scheme").unwrap();
        assert_eq!(back[0].0, "BusinessProcesses/Б/Ext/Flowchart.xml");
        assert_eq!(String::from_utf8_lossy(&back[0].1), xml);

        let bin = "\u{feff}{6,0,0,0,1,0}";
        crate::common::fs::write_file(&dir.join("x"), "Ext/ParentConfigurations.bin", bin.as_bytes()).unwrap();
        let edt = crate::to_edt::misc::distr_to_edt(&dir.join("x"), "Ext/ParentConfigurations.bin").unwrap().unwrap();
        crate::common::fs::write_file(&dir.join("e"), "Configuration/Configuration.distr", &edt).unwrap();
        let back = super::distr(&dir.join("e"), "Configuration/Configuration.distr").unwrap().unwrap();
        assert_eq!((back[0].0.as_str(), String::from_utf8_lossy(&back[0].1).as_ref()), ("Ext/ParentConfigurations.bin", bin));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
