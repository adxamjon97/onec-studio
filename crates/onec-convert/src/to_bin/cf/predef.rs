//! Ext/Predefined.xml of catalogs and charts of characteristic types (the reverse of from_bin/cf/predef.rs):
//! {h, {1, {n, columns}, {2, n, (value, column)×n, {1, k, rows}, -1, last row}}}.
use super::ctx::Ctx;
use crate::to_bin::brace::{s, B};
use crate::to_bin::values::{attr, kid, kids, pattern, t, NIL};
use crate::tree::parse::{self as xml, Element};

const REF: &str = "ae135932-4f94-44df-92c1-c91f15a92848";
const TYPE_DESCRIPTION: &str = "f5c65050-3bbb-11d5-b988-0050bae0a95d";

fn tk(v: impl Into<String>) -> B {
    B::T(v.into())
}
fn sv(v: &str) -> B {
    B::L(vec![s("S"), s(v)])
}
fn rf(id: &str) -> B {
    B::L(vec![s("#"), tk(REF), B::L(vec![tk("1"), tk(id)])])
}
fn column(i: usize, p: B) -> B {
    B::L(vec![tk(i.to_string()), s(""), B::L(vec![s("Pattern"), p]), s(""), tk("0")])
}
fn str_pattern(len: &str) -> B {
    match len.parse::<u64>() {
        Ok(n) if n > 0 => B::L(vec![s("S"), tk(n.to_string()), tk("1")]),
        _ => B::L(vec![s("S")]),
    }
}

/// The stream of an object's predefined items, or None when not built.
pub fn predefined(ctx: &mut Ctx, kind: &str, props: Option<&Element>, src: &str) -> Option<B> {
    let doc = xml::parse(src).ok()?;
    let catalog = kind == "Catalog";
    if !catalog && kind != "ChartOfCharacteristicTypes" {
        return None;
    }
    let state = catalog && ctx.fmt == "85";
    let num_code = t(props, "CodeType") == "Number";
    let code_p = if num_code { B::L(vec![s("N"), tk(t(props, "CodeLength")), tk("0"), tk("1")]) } else { str_pattern(&t(props, "CodeLength")) };
    let mut cols: Vec<B> = Vec::new();
    let first = if catalog { 0 } else { 1 };
    let mut add = |p: B| {
        let i = first + cols.len();
        cols.push(column(i, p));
    };
    add(B::L(vec![s("#"), tk(REF)]));
    add(B::L(vec![s("B")]));
    if catalog {
        add(B::L(vec![s("#"), tk(REF)]));
    }
    add(B::L(vec![s("S")]));
    add(code_p);
    add(str_pattern(&t(props, "DescriptionLength")));
    if catalog {
        if state {
            add(B::L(vec![s("N")]));
        }
    } else {
        add(B::L(vec![s("#"), tk(TYPE_DESCRIPTION)]));
    }
    let n = cols.len();
    let mut next = 0usize;
    struct W<'a, 'b> {
        ctx: &'a Ctx<'b>,
        catalog: bool,
        state: bool,
        next: &'a mut usize,
    }
    fn row(w: &mut W, it: &Element, root: bool) -> Option<B> {
        let id = if root { 0 } else {
            *w.next += 1;
            *w.next
        };
        let mut v: Vec<B> = Vec::new();
        v.push(rf(if root { NIL } else { attr(it, "id")? }));
        v.push(B::L(vec![s("B"), tk(if root || t(Some(it), "IsFolder") == "true" { "1" } else { "0" })]));
        if w.catalog {
            v.push(rf(NIL));
        }
        let text = |tag: &str| t(Some(it), tag);
        if root {
            v.push(sv(if w.catalog { "Элементы" } else { "Характеристики" }));
            v.push(sv(""));
            v.push(sv(""));
            if !w.catalog {
                v.push(B::L(vec![s("#"), tk(TYPE_DESCRIPTION), B::L(vec![s("Pattern")])]));
            }
        } else {
            v.push(sv(&text("Name")));
            let code = kid(Some(it), "Code");
            v.push(match code {
                Some(c) if attr(c, "xsi:type") == Some("xs:decimal") => B::L(vec![s("N"), tk(c.text.trim())]),
                _ => sv(&text("Code")),
            });
            v.push(sv(&text("Description")));
            if w.catalog {
                if w.state {
                    v.push(B::L(vec![s("N"), tk("0")]));
                }
            } else {
                v.push(B::L(vec![s("#"), tk(TYPE_DESCRIPTION), pattern(kid(Some(it), "Type"), &w.ctx.own_types, &mut |_| {})]));
            }
        }
        let mut out = vec![tk("2"), tk(id.to_string()), tk(v.len().to_string())];
        out.extend(v);
        let children: Vec<&Element> = if root { kids(Some(it), "Item") } else { kids(kid(Some(it), "ChildItems"), "Item") };
        if children.is_empty() {
            out.push(tk("0"));
        } else {
            out.push(tk("1"));
            let mut block = vec![tk("1"), tk(children.len().to_string())];
            for c in children {
                block.push(row(w, c, false)?);
            }
            out.push(B::L(block));
        }
        Some(B::L(out))
    }
    let mut w = W { ctx, catalog, state, next: &mut next };
    let root = row(&mut w, &doc, true)?;
    let mut data = vec![tk("2"), tk(n.to_string())];
    for i in 0..n {
        data.push(tk(i.to_string()));
        data.push(tk((first + i).to_string()));
    }
    data.push(B::L(vec![tk("1"), tk("1"), root]));
    data.push(tk("-1"));
    data.push(tk(next.to_string()));
    let mut c = vec![tk(n.to_string())];
    c.extend(cols);
    Some(B::L(vec![tk(if catalog { "0" } else { "1" }), B::L(vec![tk("1"), B::L(c), B::L(data)])]))
}
