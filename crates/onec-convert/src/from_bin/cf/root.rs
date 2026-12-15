//! The configuration's own Ext files besides help and command interfaces: the home page, the client
//! application's interface, the standalone content (port of v8-cf-export.js homePageXml, interfaceXml,
//! standaloneXml).
use super::conv::esc;
use super::ctx::Ctx;
use super::rec::{is_uuid, list, st, tok};
use super::unpack::{document_of, ext_version};
use crate::to_bin::brace::B;

const NIL: &str = "00000000-0000-0000-0000-000000000000";
const EXT_NS: &str = r#"xmlns="http://v8.1c.ru/8.3/xcf/extrnprops" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance""#;

fn t_str(v: Option<&B>) -> String {
    match v {
        Some(B::T(t)) => t.clone(),
        Some(B::S(s)) => s.clone(),
        _ => String::new(),
    }
}
fn bool_of(b: Option<&B>) -> &'static str {
    if list(b).is_some_and(|b| tok(b.get(1)) == Some("1")) { "true" } else { "false" }
}

/// homePageXml: Ext/HomePageWorkArea.xml
pub fn home_page_xml(ctx: &Ctx, t: &B, notes: &mut Vec<String>) -> Option<String> {
    let t = t.list()?;
    let mut i = 2;
    let mut column = |i: &mut usize| -> Vec<B> {
        let n: usize = tok(t.get(*i)).and_then(|x| x.parse().ok()).unwrap_or(0);
        *i += 1;
        let l: Vec<B> = t.iter().skip(*i).take(n).cloned().collect();
        *i += n;
        l
    };
    let mut cols = vec![column(&mut i), column(&mut i)];
    if cols[0].is_empty() && cols[1].is_empty() {
        return None;
    }
    let code = t_str(t.get(1));
    let tpl = match code.as_str() {
        "0" => "OneColumn".to_string(),
        "1" => "TwoColumnsEqualWidth".to_string(),
        "2" => "TwoColumnsVariableWidth".to_string(),
        c => {
            notes.push(format!("Начальная страница: неизвестный вид рабочей области {c}"));
            format!("?{c}")
        }
    };
    let mut out = vec![format!("<HomePageWorkArea {EXT_NS} version=\"{}\">", ext_version(ctx)), format!("\t<WorkingAreaTemplate>{tpl}</WorkingAreaTemplate>")];
    let mut columns = vec!["LeftColumn", "RightColumn"];
    if code == "0" {
        let all: Vec<B> = cols[0].iter().chain(cols[1].iter()).cloned().collect();
        cols = vec![all];
        columns = vec!["Column"];
    }
    let name = |id: &str| esc(&ctx.names.get(id).cloned().unwrap_or_else(|| id.to_string()));
    for (c, tag) in columns.iter().enumerate() {
        if cols[c].is_empty() {
            out.push(format!("\t<{tag}/>"));
            continue;
        }
        out.push(format!("\t<{tag}>"));
        for it in &cols[c] {
            let it = it.list().map(Vec::as_slice).unwrap_or(&[]);
            let v = list(it.get(3)).and_then(|x| list(x.get(1)));
            let k: usize = v.and_then(|v| tok(v.get(2))).and_then(|x| x.parse().ok()).unwrap_or(0);
            let form = list(it.get(1)).map(|l| t_str(l.get(1))).unwrap_or_default();
            out.push("\t\t<Item>".into());
            out.push(format!("\t\t\t<Form>{}</Form>", name(&form)));
            out.push(format!("\t\t\t<Height>{}</Height>", t_str(it.get(2))));
            out.push("\t\t\t<Visibility>".into());
            out.push(format!("\t\t\t\t<xr:Common>{}</xr:Common>", bool_of(v.and_then(|v| v.get(1)))));
            for q in 0..k {
                let v = v.unwrap();
                out.push(format!("\t\t\t\t<xr:Value name=\"{}\">{}</xr:Value>", name(&t_str(v.get(3 + 2 * q))), bool_of(v.get(4 + 2 * q))));
            }
            out.push("\t\t\t</Visibility>".into());
            out.push("\t\t</Item>".into());
        }
        out.push(format!("\t</{tag}>"));
    }
    out.push("</HomePageWorkArea>".into());
    Some(document_of(&out))
}

const PANEL: &str = "8b252cb5-d895-4c40-8ccb-581ce795fb80";
const GROUP: &str = "f1d2a809-46ac-46ab-8b37-b2135ac5b323";
const SPECIAL_PANEL: &str = "8e10648b-f52d-4ec2-b4dd-87de33778d95";
const DEFAULT_PANELS: &[&str] = &["b553047f-c9aa-4157-978d-448ecad24248", "13322b22-3960-4d68-93a6-fe2dd7f28ca3", "c933ac92-92cd-459d-81cc-e0c8a83ced99", "cbab57f2-a0f3-4f0a-89ea-4cb19570ab75", "b2735bd3-d822-4430-ba59-c9e869693b24"];
const SIDES: &[(&str, &str)] = &[("1", "top"), ("3", "left"), ("4", "right"), ("2", "bottom")];

fn valid_list(l: Option<&B>) -> bool {
    list(l).is_some_and(|l| tok(l.first()) == Some("0") && tok(l.get(1)).and_then(|n| n.parse::<usize>().ok()).is_some_and(|n| l.len() == 2 + 2 * n))
}
fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// interfaceXml: Ext/ClientApplicationInterface.xml
pub fn interface_xml(t: &B, notes: &mut Vec<String>) -> Option<String> {
    let t = t.list()?;
    let head = tok(t.first())?;
    if head != "1" && head != "0" {
        return None;
    }
    let mut out = vec![r#"<ClientApplicationInterface xmlns="http://v8.1c.ru/8.2/managed-application/core" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:type="InterfaceLayouter">"#.to_string()];
    let mut ok = true;
    fn panel(p: Option<&B>, pad: &str, out: &mut Vec<String>, ok: &mut bool) {
        let Some(p) = list(p).filter(|p| p.len() == 5 && tok(p.first()) == Some("0") && tok(p.get(1)).is_some_and(is_uuid) && tok(p.get(2)).is_some_and(is_uuid) && tok(p.get(3)) == Some("2") && tok(p.get(4)).is_some_and(digits)) else {
            *ok = false;
            return;
        };
        out.push(format!("{pad}<panel id=\"{}\">", t_str(p.get(1))));
        out.push(format!("{pad}\t<uuid>{}</uuid>", t_str(p.get(2))));
        if tok(p.get(4)) != Some("0") {
            out.push(format!("{pad}\t<height>{}</height>", t_str(p.get(4))));
        }
        out.push(format!("{pad}</panel>"));
    }
    fn group(g: Option<&B>, pad: &str, out: &mut Vec<String>, ok: &mut bool) {
        let Some(g) = list(g).filter(|g| tok(g.first()) == Some("0") && tok(g.get(1)).is_some_and(is_uuid) && tok(g.get(2)) == Some("0") && valid_list(g.get(3))) else {
            *ok = false;
            return;
        };
        let entries = list(g.get(3)).unwrap();
        out.push(format!("{pad}<group id=\"{}\">", t_str(g.get(1))));
        let mut i = 2;
        while i < entries.len() {
            if tok(entries.get(i)) != Some(PANEL) {
                *ok = false;
                break;
            }
            out.push(format!("{pad}\t<group>"));
            panel(entries.get(i + 1), &format!("{pad}\t\t"), out, ok);
            out.push(format!("{pad}\t</group>"));
            i += 2;
        }
        out.push(format!("{pad}</group>"));
    }
    let mut sides: Vec<(String, Vec<B>)> = Vec::new();
    let mut i = 1;
    while let Some(side) = list(t.get(i)) {
        let key = t_str(side.get(1));
        if tok(side.first()) != Some("0") || !valid_list(side.get(2)) || !SIDES.iter().any(|(k, _)| *k == key) || sides.iter().any(|(k, _)| *k == key) {
            ok = false;
            break;
        }
        sides.push((key, list(side.get(2)).unwrap().clone()));
        i += 1;
    }
    for (k, tag) in SIDES {
        let Some((_, l)) = sides.iter().find(|(x, _)| x == k) else { continue };
        let mut q = 2;
        while q < l.len() {
            out.push(format!("\t<{tag}>"));
            match tok(l.get(q)) {
                Some(PANEL) => panel(l.get(q + 1), "\t\t", &mut out, &mut ok),
                Some(GROUP) => group(l.get(q + 1), "\t\t", &mut out, &mut ok),
                _ => ok = false,
            }
            out.push(format!("\t</{tag}>"));
            q += 2;
        }
    }
    while head == "1" && i + 1 < t.len() && ok {
        let Some(def) = list(t.get(i + 1)).filter(|d| tok(d.first()).is_some_and(is_uuid)) else {
            ok = false;
            break;
        };
        let id = t_str(def.first());
        let kind = tok(t.get(i));
        if kind == Some("2") && tok(def.get(1)) == Some("2") && tok(def.get(2)) == Some("4") {
            out.push(format!("\t<panelDef id=\"{id}\">"));
            out.push("\t\t<spr>PictureOnLeftAndText</spr>".into());
            out.push("\t</panelDef>".into());
        } else if kind == Some("2") && def.len() == 2 && tok(def.get(1)) == Some("0") || kind == Some("1") && tok(def.get(1)) == Some("1") && st(def.get(2)) == Some("") {
            if kind == Some("1") || id != SPECIAL_PANEL {
                out.push(format!("\t<panelDef id=\"{id}\"/>"));
            }
        } else {
            ok = false;
        }
        i += 2;
    }
    if head == "0" {
        ok = ok && i == t.len();
        for id in DEFAULT_PANELS {
            out.push(format!("\t<panelDef id=\"{id}\"/>"));
        }
    } else {
        ok = ok && i + 1 == t.len() && tok(t.get(i)) == Some("0");
    }
    if !ok {
        notes.push("Интерфейс клиентского приложения: неизвестный формат панели".into());
        return None;
    }
    out.push("</ClientApplicationInterface>".into());
    Some(document_of(&out))
}

/// standaloneXml: Ext/StandaloneConfigurationContent.bin
pub fn standalone_xml(ctx: &Ctx, t: &B, notes: &mut Vec<String>) -> Option<String> {
    let t = t.list()?;
    let mut i = 1;
    let mut bad = 0;
    let mut name = |id: &str, bad: &mut usize| match ctx.names.get(id) {
        Some(n) => esc(n),
        None => {
            *bad += 1;
            esc(&format!("?{id}"))
        }
    };
    let num = |v: Option<&B>| tok(v).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
    let mut out = vec![format!("<StandaloneContent xmlns=\"http://v8.1c.ru/8.3/xcf/extrnprops\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"{}\">", ext_version(ctx))];
    for tag in ["UsedItem", "UnusedItem"] {
        let n = num(t.get(i));
        i += 1;
        let mut ids: Vec<String> = t.iter().skip(i).take(n).map(|x| t_str(Some(x))).collect();
        ids.sort();
        for id in ids {
            out.push(format!("\t<{tag}>"));
            out.push(format!("\t\t<Metadata>{}</Metadata>", name(&id, &mut bad)));
            out.push(format!("\t</{tag}>"));
        }
        i += n;
    }
    let k = num(t.get(i));
    i += 1;
    let mut pr: Vec<(String, String)> = Vec::new();
    for _ in 0..k {
        pr.push((t_str(t.get(i)), t_str(t.get(i + 1))));
        i += 2;
    }
    pr.sort();
    for (id, p) in pr {
        let label = if p == "2" { "LocalServer".to_string() } else {
            notes.push(format!("Автономная работа: неизвестный приоритет {p}"));
            format!("?{p}")
        };
        out.push("\t<PriorityItem>".into());
        out.push(format!("\t\t<Metadata>{}</Metadata>", name(&id, &mut bad)));
        out.push(format!("\t\t<Priority>{label}</Priority>"));
        out.push("\t</PriorityItem>".into());
    }
    let plan_id = t_str(t.get(i));
    i += 1;
    out.push("\t<DataExchangeSettings>".into());
    if plan_id != NIL {
        match ctx.names.get(&plan_id).filter(|p| crate::re!(r"^ExchangePlan\.[^.]+$").is_match(p)) {
            Some(p) => out.push(format!("\t\t<ExchangePlanUUID>{}</ExchangePlanUUID>", esc(p))),
            None => notes.push(format!("Автономный обмен: неизвестный план обмена {plan_id}")),
        }
    }
    out.push(format!("\t\t<ExchangeOnChangeData>{}</ExchangeOnChangeData>", if tok(t.get(i)) == Some("1") { "true" } else { "false" }));
    out.push(format!("\t\t<ExchangePeriod>{}</ExchangePeriod>", t_str(t.get(i + 1))));
    out.push(format!("\t\t<TransactionCount>{}</TransactionCount>", t_str(t.get(i + 2))));
    out.push(format!("\t\t<InactiveNodesCleanupTimeout>{}</InactiveNodesCleanupTimeout>", t_str(t.get(i + 4))));
    out.push("\t</DataExchangeSettings>".into());
    out.push("</StandaloneContent>".into());
    if bad > 0 {
        notes.push(format!("Автономная работа: не опознано объектов: {bad}"));
    }
    Some(document_of(&out))
}
