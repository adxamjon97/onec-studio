//! Ports of schedule.mjs, cmi.mjs, rights.mjs (xml2edt side).
use crate::common::fs::{read_file, strip_bom};
use crate::common::shape::lc;
use crate::tree::parse::{self, Element};
use crate::tree::write::{a, ch, el, serialize_edt, tx, N};
use anyhow::Result;
use std::path::Path;

fn doc(root: &Path, rel: &str) -> Result<Element> {
    parse::parse(&String::from_utf8_lossy(&read_file(root, rel)?))
}

// ---- schedule
const EDT_ATTRS: [&str; 12] = [
    "beginDate",
    "endDate",
    "daysRepeatPeriod",
    "beginTime",
    "endTime",
    "completionTime",
    "completionInterval",
    "repeatPeriodInDay",
    "repeatPause",
    "weeksPeriod",
    "dayInMonth",
    "weekDayInMonth",
];
const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn sched_attrs(x: &Element, daily: bool) -> Vec<(String, String)> {
    let m: Vec<(String, String)> = x
        .attrs
        .iter()
        .map(|a| (lc(&a.local), a.value.clone()))
        .collect();
    let get = |n: &str| m.iter().rev().find(|(k, _)| k == n).map(|(_, v)| v.clone());
    EDT_ATTRS
        .iter()
        .filter_map(|&n| {
            let v = get(n)?;
            if v == "0"
                || (daily && (n == "beginDate" || n == "endDate") && v == "0001-01-01")
                || (daily && n == "weeksPeriod" && v == "1")
            {
                return None;
            }
            Some(a(n, v))
        })
        .collect()
}
fn sched_lists(x: &Element) -> Vec<N> {
    let mut out = Vec::new();
    let pick = |tbl: &[&str], s: &str| -> String {
        s.parse::<usize>()
            .ok()
            .and_then(|i| tbl.get(i.wrapping_sub(1)))
            .map(|s| s.to_string())
            .unwrap_or_else(|| "undefined".into())
    };
    if let Some(d) = x
        .kid_text("WeekDays")
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        for t in d.split_whitespace() {
            out.push(tx("weekDays", pick(&DAYS, t)));
        }
    }
    if let Some(d) = x
        .kid_text("Months")
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        for t in d.split_whitespace() {
            out.push(tx("months", pick(&MONTHS, t)));
        }
    }
    out
}
pub fn schedule_to_edt(root: &Path, rel: &str) -> Result<Vec<u8>> {
    let d = doc(root, rel)?;
    let blank = Element::default();
    let s = d.kid("Schedule").unwrap_or(&blank);
    let mut children = sched_lists(s);
    children.extend(
        s.kids_named("DetailedDailySchedules")
            .map(|x| el("dailySchedules", sched_attrs(x, true), sched_lists(x), None)),
    );
    let mut attrs = vec![a("xmlns:schedule", "http://g5.1c.ru/v8/dt/schedule")];
    attrs.extend(sched_attrs(s, false));
    Ok(serialize_edt(&el(
        "schedule:Schedule",
        attrs,
        children,
        None,
    )))
}

// ---- cmi
fn visibility(x: &Element, item: &str, feature: &str, root: &str) -> N {
    let frags = x
        .kids_named(item)
        .map(|c| {
            let blank = Element::default();
            let v = c.kid("Visibility").unwrap_or(&blank);
            let mut inner = Vec::new();
            if v.kid_text("Common") == Some("true") {
                inner.push(tx("common", "true"));
            }
            for r in v.kids_named("Value") {
                let mut f = Vec::new();
                if r.text == "true" {
                    f.push(tx("value", "true"));
                }
                f.push(tx("role", r.attr("name").unwrap_or("undefined")));
                inner.push(ch("for", f));
            }
            ch(
                "visibilityFragments",
                vec![
                    tx(feature, c.attr("name").unwrap_or("undefined")),
                    ch("visible", inner),
                ],
            )
        })
        .collect();
    ch(root, frags)
}
fn runs<'a>(
    cmds: Vec<&'a Element>,
    key: impl Fn(&Element) -> Option<String>,
) -> Vec<(Option<String>, Vec<&'a Element>)> {
    let mut out: Vec<(Option<String>, Vec<&Element>)> = Vec::new();
    for c in cmds {
        let k = key(c);
        match out.last_mut() {
            Some((lk, items)) if *lk == k => items.push(c),
            _ => out.push((k, vec![c])),
        }
    }
    out
}
pub fn cmi_to_edt(root: &Path, rel: &str) -> Result<Vec<u8>> {
    let d = doc(root, rel)?;
    let mut out = Vec::new();
    let cmd_name = |c: &Element| tx("commands", c.attr("name").unwrap_or("undefined"));
    for s in &d.children {
        match s.local.as_str() {
            "CommandsVisibility" => {
                out.push(visibility(s, "Command", "command", "commandsVisibility"))
            }
            "CommandsPlacement" => {
                let g = runs(s.kids_named("Command").collect(), |c| {
                    Some(format!(
                        "{}|{}",
                        c.kid_text("CommandGroup").unwrap_or("undefined"),
                        c.kid_text("Placement").unwrap_or("undefined")
                    ))
                });
                out.push(ch(
                    "commandsPlacement",
                    g.into_iter()
                        .map(|(_, items)| {
                            let mut v =
                                vec![tx("group", items[0].kid_text("CommandGroup").unwrap_or(""))];
                            v.extend(items.iter().map(|c| cmd_name(c)));
                            ch("placementFragments", v)
                        })
                        .collect(),
                ));
            }
            "CommandsOrder" => {
                let g = runs(s.kids_named("Command").collect(), |c| {
                    c.kid_text("CommandGroup").map(String::from)
                });
                out.push(ch(
                    "commandsOrder",
                    g.into_iter()
                        .map(|(k, items)| {
                            let mut v = vec![tx("group", k.unwrap_or_default())];
                            v.extend(items.iter().map(|c| cmd_name(c)));
                            ch("orderFragments", v)
                        })
                        .collect(),
                ));
            }
            "SubsystemsVisibility" => out.push(visibility(
                s,
                "Subsystem",
                "subsystem",
                "subsystemsVisibility",
            )),
            "SubsystemsOrder" => out.push(ch(
                "subsystemsOrder",
                s.children
                    .iter()
                    .filter(|i| !i.text.is_empty())
                    .map(|i| tx("subsystems", i.text.clone()))
                    .collect(),
            )),
            _ => {}
        }
    }
    Ok(serialize_edt(&el(
        "cmi:CommandInterface",
        vec![a("xmlns:cmi", "http://g5.1c.ru/v8/dt/cmi")],
        out,
        None,
    )))
}

// ---- rights
const EDT_ROOT: &str = r#"<Rights xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns="http://v8.1c.ru/8.2/roles" xsi:type="Rights">"#;
pub fn rights_to_edt(root: &Path, rel: &str) -> Result<Vec<u8>> {
    let raw = read_file(root, rel)?;
    let t = String::from_utf8_lossy(strip_bom(&raw))
        .replace("\r\n", "\n")
        .replace('\n', "\r\n");
    let re = crate::re!(r"<Rights [^>]*>");
    let mut t = re.replacen(&t, 1, regex::NoExpand(EDT_ROOT)).into_owned();
    if !t.ends_with("\r\n") {
        t.push_str("\r\n");
    }
    Ok(t.into_bytes())
}

// ---- Flowchart.scheme, Template.htmldoc, HomePageWorkArea.hpwa, ClientApplicationInterface.cai,
// Configuration.distr (learned from an EDT project of УТ 11)

/// Flowchart.xml → Flowchart.scheme: the same graphical schema without the format version.
pub fn flowchart_to_edt(root: &Path, rel: &str) -> Result<Vec<u8>> {
    let raw = read_file(root, rel)?;
    let t = String::from_utf8_lossy(strip_bom(&raw)).into_owned();
    let t = crate::re!(r#"(<GraphicalSchema\b[^>]*?) version="[^"]*""#).replacen(&t, 1, "$1").into_owned();
    Ok(crate::common::fs::crlf(&t.replace("\r\n", "\n")).into_bytes())
}

/// Template.xml of an HTML document (<Help><Page>ru</Page></Help>) → Template.htmldoc.
pub fn htmldoc_to_edt(root: &Path, rel: &str) -> Result<Vec<u8>> {
    let d = doc(root, rel)?;
    let pages = d.kids_named("Page").map(|p| el("pages", vec![a("lang", p.text.trim())], vec![], None)).collect();
    Ok(serialize_edt(&el("htmldoc:HtmlDocument", vec![a("xmlns:htmldoc", "http://g5.1c.ru/v8/dt/html-document")], pages, None)))
}

fn work_area_visibility(v: Option<&Element>) -> N {
    let mut inner = Vec::new();
    if let Some(v) = v {
        if v.kid_text("Common") == Some("true") {
            inner.push(tx("common", "true"));
        }
        for r in v.kids_named("Value") {
            let mut f = Vec::new();
            if r.text == "true" {
                f.push(tx("value", "true"));
            }
            f.push(tx("role", r.attr("name").unwrap_or("undefined")));
            inner.push(ch("for", f));
        }
    }
    el("visibility", vec![], inner, None)
}

/// HomePageWorkArea.xml → HomePageWorkArea.hpwa: the template and the forms of each column.
pub fn hpwa_to_edt(root: &Path, rel: &str) -> Result<Vec<u8>> {
    let d = doc(root, rel)?;
    let mut kids = Vec::new();
    if let Some(t) = d.kid_text("WorkingAreaTemplate") {
        kids.push(tx("workingAreaTemplate", t));
    }
    for col in ["Column", "LeftColumn", "RightColumn"] {
        let Some(c) = d.kid(col) else { continue };
        let items: Vec<N> = c
            .kids_named("Item")
            .map(|i| {
                let mut f = Vec::new();
                if let Some(x) = i.kid_text("Form") {
                    f.push(tx("form", x));
                }
                if let Some(x) = i.kid_text("Height") {
                    f.push(tx("height", x));
                }
                f.push(work_area_visibility(i.kid("Visibility")));
                ch("items", f)
            })
            .collect();
        kids.push(ch("columns", items));
    }
    Ok(serialize_edt(&el("hpwa:HomePageWorkArea", vec![a("xmlns:hpwa", "http://g5.1c.ru/v8/dt/hpwa")], kids, None)))
}

/// The standard panels of the client application interface by their definition ids.
const CAI_PANELS: [(&str, &str); 5] = [
    ("b553047f-c9aa-4157-978d-448ecad24248", "SectionPanel"),
    ("cbab57f2-a0f3-4f0a-89ea-4cb19570ab75", "OpenedPanel"),
    ("13322b22-3960-4d68-93a6-fe2dd7f28ca3", "FavoritePanel"),
    ("c933ac92-92cd-459d-81cc-e0c8a83ced99", "HistoryPanel"),
    ("b2735bd3-d822-4430-ba59-c9e869693b24", "FunctionsPanel"),
];

/// ClientApplicationInterface.xml → ClientApplicationInterface.cai; None for a layout this converter
/// has not learned (a nested group, an unknown panel, a side other than the four).
pub fn cai_to_edt(root: &Path, rel: &str) -> Option<Result<Vec<u8>>> {
    let d = match doc(root, rel) {
        Ok(d) => d,
        Err(e) => return Some(Err(e)),
    };
    let panel_name = |id: &str| CAI_PANELS.iter().find(|(u, _)| *u == id).map(|(_, n)| *n);
    let mut used = Vec::new();
    let mut kids = Vec::new();
    for side in ["top", "bottom", "left", "right"] {
        for s in d.kids_named(side) {
            for x in &s.children {
                match x.local.as_str() {
                    "panel" => {
                        let def = x.kid_text("uuid").unwrap_or("");
                        let name = panel_name(def)?;
                        used.push(def.to_string());
                        let mut attrs = vec![a("xsi:type", "cai:CaiPanel"), a("id", x.attr("id").unwrap_or(""))];
                        attrs.push(a("name", name));
                        if name == "SectionPanel" {
                            attrs.push(a("displayType", "PictureAndText"));
                        }
                        kids.push(el(side, attrs, vec![], None));
                    }
                    "group" if x.children.is_empty() => {
                        kids.push(el(side, vec![a("xsi:type", "cai:CaiGroup"), a("id", x.attr("id").unwrap_or(""))], vec![], None));
                    }
                    _ => return None,
                }
            }
        }
    }
    for p in d.kids_named("panelDef") {
        let id = p.attr("id").unwrap_or("");
        if used.iter().any(|u| u == id) {
            continue;
        }
        kids.push(el("unset", vec![a("id", id), a("name", panel_name(id)?)], vec![], None));
    }
    let attrs = vec![a("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"), a("xmlns:cai", "http://g5.1c.ru/v8/dt/cai")];
    Some(Ok(serialize_edt(&el("cai:ClientApplicationInterface", attrs, kids, None))))
}

/// ParentConfigurations.bin → Configuration.distr; None unless it is the learned form without parents.
pub fn distr_to_edt(root: &Path, rel: &str) -> Option<Result<Vec<u8>>> {
    let raw = match read_file(root, rel) {
        Ok(r) => r,
        Err(e) => return Some(Err(e)),
    };
    let t = String::from_utf8_lossy(strip_bom(&raw)).trim().to_string();
    let c = crate::re!(r"^\{(\d+),0,0,0,1,0\}$").captures(&t)?;
    let attrs = vec![a("xmlns:distributionSupport", "http://g5.1c.ru/v8/dt/distribution/model"), a("version", &c[1]), a("updateAvailable", "true")];
    Some(Ok(serialize_edt(&el("distributionSupport:DistributionSupport", attrs, vec![], None))))
}
