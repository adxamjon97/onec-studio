//! The configuration's own files of Ext/: the home page, the client application interface and the standalone
//! content (the reverse of from_bin/cf/root.rs home_page_xml, interface_xml, standalone_xml).
use super::ctx::Ctx;
use crate::to_bin::brace::{s, B};
use crate::to_bin::values::{attr, kid, kids, t, NIL};
use crate::tree::parse::{self as xml, Element};

fn tk(v: impl Into<String>) -> B {
    B::T(v.into())
}
fn bool_b(v: &str) -> B {
    B::L(vec![s("B"), tk(if v.trim() == "true" { "1" } else { "0" })])
}

/// Ext/HomePageWorkArea.xml → {1, template, n, items, m, items, 2}.
pub fn home_page(ctx: &mut Ctx, src: &str) -> Option<B> {
    let doc = xml::parse(src).ok()?;
    let code = match t(Some(&doc), "WorkingAreaTemplate").as_str() {
        "OneColumn" => "0",
        "TwoColumnsEqualWidth" => "1",
        "TwoColumnsVariableWidth" => "2",
        _ => return None,
    };
    let item = |ctx: &Ctx, it: &Element| -> Option<B> {
        let form = ctx.ids.get(&t(Some(it), "Form"))?.clone();
        let vis = kid(Some(it), "Visibility");
        let values = kids(vis, "Value");
        let mut v = vec![tk("0"), bool_b(&t(vis, "Common")), tk(values.len().to_string())];
        for x in values {
            v.push(tk(ctx.ids.get(attr(x, "name")?)?.as_str()));
            v.push(bool_b(&x.text));
        }
        Some(B::L(vec![tk("0"), B::L(vec![tk("0"), tk(form)]), tk(t(Some(it), "Height")), B::L(vec![tk("0"), B::L(v)])]))
    };
    let mut out = vec![tk("1"), tk(code)];
    let columns: &[&str] = if code == "0" { &["Column", ""] } else { &["LeftColumn", "RightColumn"] };
    for c in columns {
        let items = if c.is_empty() { vec![] } else { kids(kid(Some(&doc), c), "Item") };
        out.push(tk(items.len().to_string()));
        for it in items {
            out.push(item(ctx, it)?);
        }
    }
    out.push(tk("2"));
    Some(B::L(out))
}

const PANEL: &str = "8b252cb5-d895-4c40-8ccb-581ce795fb80";
const GROUP: &str = "f1d2a809-46ac-46ab-8b37-b2135ac5b323";
const SIDES: &[(&str, &str)] = &[("1", "top"), ("2", "bottom"), ("3", "left"), ("4", "right")];

/// Ext/ClientApplicationInterface.xml → {1, sides×4, (2, {id, 0})×n, 0}.
pub fn client_interface(src: &str) -> Option<B> {
    let doc = xml::parse(src).ok()?;
    fn panel(p: &Element) -> Option<B> {
        let h = t(Some(p), "height");
        Some(B::L(vec![tk("0"), tk(attr(p, "id")?), tk(t(Some(p), "uuid")), tk("2"), tk(if h.is_empty() { "0".into() } else { h })]))
    }
    let mut out = vec![tk("1")];
    for (key, tag) in SIDES {
        let mut l = vec![tk("0"), tk("0")];
        let mut n = 0;
        for side in doc.kids_named(tag) {
            for c in &side.children {
                match c.local.as_str() {
                    "panel" => {
                        l.push(tk(PANEL));
                        l.push(panel(c)?);
                    }
                    "group" => {
                        let mut g = vec![tk("0"), tk("0")];
                        let mut k = 0;
                        for inner in c.kids_named("group") {
                            g.push(tk(PANEL));
                            g.push(panel(inner.kid("panel")?)?);
                            k += 1;
                        }
                        g[1] = tk(k.to_string());
                        l.push(tk(GROUP));
                        l.push(B::L(vec![tk("0"), tk(attr(c, "id")?), tk("0"), B::L(g)]));
                    }
                    _ => return None,
                }
                n += 1;
            }
        }
        l[1] = tk(n.to_string());
        out.push(B::L(vec![tk("0"), tk(*key), B::L(l)]));
    }
    for d in doc.kids_named("panelDef") {
        let id = attr(d, "id")?;
        out.push(tk("2"));
        if t(Some(d), "spr") == "PictureOnLeftAndText" {
            out.push(B::L(vec![tk(id), tk("2"), tk("4")]));
        } else {
            out.push(B::L(vec![tk(id), tk("0")]));
        }
    }
    out.push(tk("0"));
    Some(B::L(out))
}

/// Ext/StandaloneConfigurationContent.bin → {2, n, ids, m, ids, k, (id, priority)×k, plan, change, period, count, 0, cleanup}.
pub fn standalone(ctx: &Ctx, src: &str) -> Option<B> {
    let doc = xml::parse(src).ok()?;
    let id = |n: &str| ctx.ids.get(n.trim()).cloned();
    let mut out = vec![tk("2")];
    for tag in ["UsedItem", "UnusedItem"] {
        let items: Vec<&Element> = doc.kids_named(tag).collect();
        out.push(tk(items.len().to_string()));
        for i in items {
            out.push(tk(id(&t(Some(i), "Metadata"))?));
        }
    }
    let pr: Vec<&Element> = doc.kids_named("PriorityItem").collect();
    out.push(tk(pr.len().to_string()));
    for p in pr {
        out.push(tk(id(&t(Some(p), "Metadata"))?));
        out.push(tk(match t(Some(p), "Priority").as_str() {
            "LocalServer" => "2",
            _ => return None,
        }));
    }
    let ds = doc.kid("DataExchangeSettings");
    let plan = t(ds, "ExchangePlanUUID");
    out.push(tk(if plan.is_empty() { NIL.to_string() } else { id(&plan)? }));
    out.push(tk(if t(ds, "ExchangeOnChangeData") == "true" { "1" } else { "0" }));
    out.push(tk(t(ds, "ExchangePeriod")));
    out.push(tk(t(ds, "TransactionCount")));
    out.push(tk("0"));
    out.push(tk(t(ds, "InactiveNodesCleanupTimeout")));
    Some(B::L(out))
}
