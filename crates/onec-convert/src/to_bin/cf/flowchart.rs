//! A business process map: Ext/Flowchart.xml → the graphical scheme stream `<id>.7` (the reverse of
//! from_bin/cf/flowchart.rs). Cells the export does not show are written as the platform writes them
//! for a fresh item (the activity's `{3, 2, 0}`, the item count at the end); the polygons of the
//! shapes are computed from their bounds — the platform recomputes them when it draws.
use super::ctx::Ctx;
use crate::to_bin::brace::{s, B};
use crate::to_bin::form::ctx::{Ctx as FormCtx, Opts as FormOpts};
use crate::to_bin::form::props::{color_cell, font_cell};
use crate::to_bin::values::{attr, kid, kids, t};
use crate::tree::parse::{self as xml, Element};

type R<T> = Result<T, String>;

fn tk(v: impl Into<String>) -> B {
    B::T(v.into())
}
fn l(v: Vec<B>) -> B {
    B::L(v)
}
fn n(v: i64) -> B {
    tk(v.to_string())
}
fn code(map: &[(&str, &str)], v: &str, what: &str) -> R<B> {
    map.iter().find(|x| x.1 == v).map(|x| tk(x.0)).ok_or_else(|| format!("{what}: {v}"))
}
fn flag(v: &str) -> B {
    tk(if v == "true" { "1" } else { "0" })
}

const H_ALIGN: &[(&str, &str)] = &[("0", "Left"), ("1", "Center"), ("2", "Right")];
const V_ALIGN: &[(&str, &str)] = &[("0", "Top"), ("1", "Center"), ("2", "Bottom")];
const PIC_LOC: &[(&str, &str)] = &[("1", "Left"), ("2", "Top"), ("5", "Center")];
const PIC_SIZE: &[(&str, &str)] = &[("0", "RealSize"), ("2", "Proportionally"), ("4", "AutoSize")];
const LINE_STYLE: &[(&str, &str)] = &[("0", "None"), ("1", "Solid"), ("2", "Dashed"), ("3", "Dotted")];
const ARROW: &[(&str, &str)] = &[("0", "None"), ("1", "Filled"), ("2", "Blank")];
const GRID: &[(&str, &str)] = &[("0", "None"), ("3", "Lines")];
const FIT: &[(&str, &str)] = &[("0", "Auto")];
const PAGE_ORIENTATION: &[(&str, &str)] = &[("1", "Portrait"), ("2", "Landscape")];
const SHAPE: &[(&str, &str)] = &[("0", "None"), ("1", "File"), ("2", "Folder"), ("9", "VerticalBrackets"), ("10", "Document"), ("11", "Block"), ("12", "HorizontalBrackets"), ("13", "Ellipse")];
const PRINT: &[(&str, &str)] = &[
    ("0", "Paper"),
    ("1", "PageOrientation"),
    ("3", "Collate"),
    ("4", "Copies"),
    ("6", "TopMargin"),
    ("7", "LeftMargin"),
    ("8", "BottomMargin"),
    ("9", "RightMargin"),
    ("13", "BlackAndWhite"),
    ("15", "PaperSource"),
    ("16", "FitPageMode"),
];
/// Kind code; the item's own version cell (Activity 8, Start 2, …).
const KINDS: &[(&str, &str, i64)] = &[
    ("0", "Decoration", 2),
    ("1", "ConnectionLine", 3),
    ("2", "Start", 2),
    ("3", "Completion", 2),
    ("4", "Condition", 1),
    ("5", "Activity", 8),
    ("6", "Switch", 1),
    ("7", "Split", 1),
    ("8", "Join", 1),
    ("9", "Processing", 0),
    ("10", "SubBusinessProcess", 1),
];
fn events_of(k: &str) -> &'static [&'static str] {
    match k {
        "Start" => &["BeforeStart"],
        "Completion" => &["OnComplete"],
        "Processing" => &["Processing"],
        "Condition" => &["ConditionCheck"],
        "Switch" => &["SwitchProcessing"],
        "SubBusinessProcess" => &["BeforeCreateTasks", "OnCreateTask", "OnCreateSubBusinessProcesses", "OnExecute", "BeforeExecute", "BeforeCreateSubBusinessProcesses"],
        "Activity" => &["InteractiveActivationProcessing", "BeforeCreateTasks", "OnCreateTask", "OnExecute", "CheckExecutionProcessing", "BeforeExecute", "BeforeExecuteInteractively"],
        _ => &[],
    }
}
const LINE_KIND: &str = "e45c0cd8-a878-4bcb-8e1a-af934481e1cc";
const DESIGN_REF: &str = "5c14e26f-099b-4d37-84a6-b433d87400da";
const NIL: &str = "00000000-0000-0000-0000-000000000000";

struct Fb<'c, 'f> {
    ctx: &'c Ctx<'f>,
    form: FormCtx<'c>,
}

impl Fb<'_, '_> {
    fn color(&self, v: &str) -> R<B> {
        let v = if v.is_empty() { "auto" } else { v };
        color_cell(v, &self.form).ok_or_else(|| format!("цвет {v}"))
    }
    fn ml(&self, el: Option<&Element>) -> B {
        let items = kids(el, "item");
        let mut out = vec![tk("1"), n(items.len() as i64)];
        for i in items {
            out.push(l(vec![s(t(Some(i), "lang")), s(kid(Some(i), "content").map(|c| c.text.clone()).unwrap_or_default())]));
        }
        l(out)
    }
    fn fmt(&self, p: Option<&Element>) -> R<B> {
        let font = match kid(p, "Font") {
            Some(f) => l(font_cell(f, &self.form).ok_or("шрифт")?),
            None => l(vec![tk("7"), tk("3"), tk("0"), tk("1"), tk("100")]),
        };
        Ok(l(vec![
            tk("7"),
            self.color(&t(p, "BackColor"))?,
            self.color(&t(p, "LineColor"))?,
            self.color(&t(p, "TextColor"))?,
            font,
            self.ml(kid(p, "ToolTip")),
            code(H_ALIGN, &t(p, "HorizontalAlign"), "выравнивание")?,
            code(V_ALIGN, &t(p, "VerticalAlign"), "выравнивание")?,
            code(PIC_LOC, &t(p, "PictureLocation"), "положение картинки")?,
            tk(t(p, "ZOrder")),
            flag(&t(p, "Hyperlink")),
            flag(&t(p, "Transparent")),
            tk(t(p, "GroupNumber")),
            tk("0"),
        ]))
    }
    fn border(&self, b: Option<&Element>) -> R<B> {
        let style = b.and_then(|b| b.children.iter().find(|c| c.local == "style")).map(|c| c.text.trim().to_string()).unwrap_or_else(|| "Solid".into());
        let a = |k: &str| b.and_then(|b| attr(b, k)).unwrap_or("").to_string();
        Ok(l(vec![
            tk("4"),
            tk("0"),
            l(vec![tk("0")]),
            code(LINE_STYLE, &style, "линия")?,
            tk(if a("width").is_empty() { "1".into() } else { a("width") }),
            flag(&a("gap")),
            tk(LINE_KIND),
            tk("0"),
        ]))
    }
    fn picture(&mut self, p: Option<&Element>, where_: &str, notes: &mut Vec<String>) -> B {
        if kid(p, "Picture").is_some_and(|x| !x.children.is_empty()) {
            notes.push(format!("{where_}: картинка элемента карты маршрута пока не собирается"));
        }
        l(vec![tk("4"), tk("0"), l(vec![tk("0")]), s(""), tk("-1"), tk("-1"), tk("1"), tk("0"), s("")])
    }
}

/// The shape's outline points from its bounds (left, top, right, bottom).
fn outline(kind: &str, x1: i64, y1: i64, x2: i64, y2: i64) -> Vec<(i64, i64)> {
    let (w, h) = (x2 - x1, y2 - y1);
    let (r, b, mx, my) = (x2 - 1, y2 - 1, x1 + w / 2, y1 + h / 2);
    match kind {
        "Start" => {
            let c = b - ((w as f64) * 0.28).round() as i64;
            vec![(x1, y1), (r, y1), (r, c), (mx, b), (x1, c)]
        }
        "Completion" => {
            let c = y1 + ((w as f64) * 0.28).round() as i64;
            vec![(mx, y1), (r, c), (r, b), (x1, b), (x1, c)]
        }
        "Condition" | "Switch" => {
            let a = ((h as f64) * 0.28).round() as i64;
            vec![(x1, my), (x1 + a, y1), (r - a, y1), (r, my), (r - a, b), (x1 + a, b)]
        }
        "Split" => vec![(x1, y1), (x2 - 2, y1), (mx - 1, b)],
        "Join" => vec![(x1, b), (x2 - 2, b), (mx - 1, y1)],
        _ => vec![(x1, y1), (r, y1), (r, b), (x1, b)],
    }
}

fn int(v: &str) -> i64 {
    v.trim().parse().unwrap_or(0)
}

fn events(el: &Element, k: &str) -> B {
    let names = events_of(k);
    let mut out = vec![tk("0")];
    for e in kids(kid(Some(el), "Events"), "Event") {
        let h = e.text.trim();
        if h.is_empty() {
            continue;
        }
        if let Some(i) = names.iter().position(|x| Some(*x) == attr(e, "name")) {
            out.push(l(vec![n(i as i64), s(h)]));
        }
    }
    out[0] = n(out.len() as i64 - 1);
    l(out)
}

fn addressing(fb: &Fb, p: Option<&Element>) -> R<B> {
    let mut rows = Vec::new();
    for a in kids(kid(p, "AddressingAttributes"), "AddressingAttribute") {
        let name = attr(a, "ref").unwrap_or("");
        let id = fb.ctx.ids.get(name).cloned().ok_or_else(|| format!("нет реквизита адресации {name}"))?;
        let v = kid(Some(a), "Value");
        let nil = v.is_none_or(|v| attr(v, "xsi:nil") == Some("true") || v.text.trim().is_empty());
        let val = if nil {
            l(vec![s("U")])
        } else {
            let item = v.unwrap().text.trim().to_string();
            let (ty, vid) = design_ref(fb.ctx, &item).ok_or_else(|| format!("нет значения {item}"))?;
            l(vec![s("#"), tk(DESIGN_REF), l(vec![tk("0"), tk(ty), tk(vid)])])
        };
        rows.push((id, val));
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = vec![n(rows.len() as i64)];
    out.extend(rows.into_iter().map(|(id, v)| l(vec![tk(id), v])));
    Ok(l(out))
}

/// `Catalog.X.Predefined` / `Enum.X.EnumValue.Y` / `Catalog.X.EmptyRef` → (the reference type, the value id).
fn design_ref(ctx: &Ctx, item: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = item.split('.').collect();
    if parts.len() < 3 {
        return None;
    }
    let ty = ctx.own_types.get(&format!("cfg:{}Ref.{}", parts[0], parts[1]))?.clone();
    if parts.len() == 3 && parts[2] == "EmptyRef" {
        return Some((ty, NIL.into()));
    }
    let id = ctx.predefined_ids.get(item).or_else(|| ctx.ids.get(item))?.clone();
    Some((ty, id))
}

fn head(p: Option<&Element>, fb: &Fb, id: &str) -> B {
    l(vec![tk("4"), tk(id), fb.ml(kid(p, "Title")), s(t(p, "Name")), tk(t(p, "TabOrder"))])
}

fn item(fb: &mut Fb, el: &Element, by_name: &std::collections::HashMap<String, String>, notes: &mut Vec<String>) -> R<(B, B)> {
    let k = el.local.as_str();
    let &(code_, _, version) = KINDS.iter().find(|x| x.1 == k).ok_or_else(|| format!("вид элемента {k}"))?;
    let p = kid(Some(el), "Properties");
    let id = attr(el, "id").unwrap_or("0").to_string();
    let where_ = format!("элемент {}", t(p, "Name"));
    let fmt = fb.fmt(p)?;
    let h = head(p, fb, &id);
    if k == "ConnectionLine" {
        let pts: Vec<&Element> = kids(kid(p, "PivotPoints"), "Point");
        let mut b = vec![fmt, tk("6"), n(pts.len() as i64)];
        for pt in &pts {
            b.push(tk(attr(pt, "x").unwrap_or("0")));
            b.push(tk(attr(pt, "y").unwrap_or("0")));
        }
        b.push(fb.border(kid(p, "Line"))?);
        let c = kid(p, "Connect");
        let end = |side: &str| (t(kid(c, side), "Item"), t(kid(c, side), "PortIndex"));
        let (from, from_port) = end("From");
        let (to, to_port) = end("To");
        b.push(tk(if t(p, "TextLocation") == "Middle" { "1" } else { "0" }));
        b.push(tk(from_port));
        b.push(tk(to_port));
        let segs = kids(kid(p, "ManualyMovedSegments"), "Segment");
        b.push(n(segs.len() as i64));
        for sg in segs {
            let pa = |tag: &str, a: &str| tk(kid(Some(sg), tag).and_then(|x| attr(x, a)).unwrap_or("0"));
            b.extend([pa("Start", "x"), pa("Start", "y"), pa("End", "x"), pa("End", "y"), tk(attr(sg, "index").unwrap_or("0"))]);
        }
        b.push(code(ARROW, &t(p, "BeginArrow"), "стрелка")?);
        b.push(code(ARROW, &t(p, "EndArrow"), "стрелка")?);
        let idof = |nm: &str| by_name.get(nm).cloned().unwrap_or_else(|| "-1".into());
        let v = l(vec![h, n(version), tk(idof(&from)), tk("0"), tk(idof(&to)), flag(&t(p, "DecorativeLine")), l(vec![l(b)])]);
        return Ok((tk(code_), v));
    }
    let loc = kid(p, "Location");
    let la = |a: &str| int(loc.and_then(|x| attr(x, a)).unwrap_or("0"));
    let (x1, y1, x2, y2) = (la("left"), la("top"), la("right"), la("bottom"));
    let size = code(PIC_SIZE, &t(p, "PictureSize"), "размер картинки")?;
    let pic = fb.picture(p, &where_, notes);
    if k == "Decoration" {
        let b = vec![
            fmt,
            tk("6"),
            n(x1),
            n(y1),
            n(x2),
            n(y2),
            size,
            pic,
            tk("1"),
            code(SHAPE, &t(p, "Shape"), "фигура")?,
            tk(t(p, "FlipMode")),
            tk(t(p, "Angle")),
        ];
        return Ok((tk(code_), l(vec![h, n(version), l(vec![l(b)])])));
    }
    let pts = outline(k, x1, y1, x2, y2);
    let mut geo = vec![fmt, tk("5"), n(x1), n(y1), n(x2), n(y2), n(pts.len() as i64)];
    for (x, y) in pts {
        geo.push(n(x));
        geo.push(n(y));
    }
    geo.push(size);
    geo.push(pic);
    geo.push(fb.border(kid(p, "Border"))?);
    let mut wrap = vec![l(geo)];
    let head = l(vec![h, tk("4"), tk(attr(el, "uuid").unwrap_or(NIL)), tk("0")]);
    let mut v = vec![head, n(version)];
    match k {
        "Activity" => {
            wrap.extend([tk("3"), tk("2"), tk("0")]);
            v.push(l(vec![l(wrap)]));
            v.push(s(t(p, "Explanation")));
            v.push(flag(&t(p, "Group")));
            v.push(events(el, k));
            v.push(addressing(fb, p)?);
            v.push(s(t(p, "TaskDescription")));
        }
        "Condition" => {
            wrap.extend([tk("3"), tk(t(p, "TruePortIndex")), tk(t(p, "FalsePortIndex"))]);
            v.push(l(vec![l(wrap)]));
            v.push(events(el, k));
        }
        "Switch" => {
            let cases = kids(p, "Case");
            wrap.push(tk("3"));
            for c in &cases {
                wrap.push(fb.ml(kid(Some(c), "description")));
                wrap.push(fb.color(&t(Some(c), "backColor"))?);
            }
            v.push(l(vec![l(wrap)]));
            v.push(n(cases.len() as i64));
            for c in &cases {
                v.push(s(t(Some(c), "name")));
            }
            v.push(events(el, k));
        }
        "SubBusinessProcess" => {
            wrap.push(tk("1"));
            v.push(l(vec![l(wrap)]));
            v.push(events(el, k));
            let sp = t(p, "Subprocess");
            v.push(tk(if sp.is_empty() { NIL.to_string() } else { fb.ctx.ids.get(&sp).cloned().unwrap_or_else(|| NIL.into()) }));
            v.push(s(t(p, "TaskDescription")));
        }
        "Split" | "Join" => {
            wrap.push(tk("1"));
            v.push(l(vec![l(wrap)]));
        }
        _ => {
            wrap.push(tk("1"));
            v.push(l(vec![l(wrap)]));
            v.push(events(el, k));
        }
    }
    Ok((tk(code_), l(v)))
}

/// Ext/Flowchart.xml → the `.7` stream's brace value.
pub fn flowchart(ctx: &Ctx, src: &str, notes: &mut Vec<String>) -> R<B> {
    let doc = xml::parse(src).map_err(|e| e.to_string())?;
    let mut fo = FormOpts { format: ctx.fmt.clone(), ..Default::default() };
    let ids = &ctx.ids;
    let ext = ctx.ext;
    fo.style_id = Some(Box::new(move |n: &str| ids.get(&format!("StyleItem.{n}")).cloned().or_else(|| if ext { super::build::base_style(n) } else { None })));
    fo.palette_id = Some(Box::new(move |n: &str| ids.get(&format!("PaletteColor.{n}")).cloned()));
    let mut fb = Fb { ctx, form: FormCtx::new(fo) };
    let d = Some(&doc);
    // header: background, grid, print parameters
    let pp = kid(d, "PrintParameters");
    let mut print = Vec::new();
    for (code_, name) in PRINT {
        let Some(e) = kid(pp, name) else { continue };
        let v = e.text.trim();
        let v = match *name {
            "BlackAndWhite" => if v == "true" { "1".to_string() } else { "0".to_string() },
            "FitPageMode" => tok(code(FIT, v, "печать")?),
            "PageOrientation" => tok(code(PAGE_ORIENTATION, v, "печать")?),
            _ => v.to_string(),
        };
        print.push(tk(*code_));
        print.push(l(vec![s("N"), tk(v)]));
    }
    let mut h = vec![
        tk("1"),
        fb.color(&t(d, "BackColor"))?,
        flag(&t(d, "GridEnabled")),
        tk(t(d, "GridHorizontalStep")),
        tk(t(d, "GridVerticalStep")),
        code(GRID, &t(d, "DrawGridMode"), "сетка")?,
        n(print.len() as i64 / 2),
    ];
    h.extend(print);
    let items: Vec<&Element> = kid(d, "Items").map(|i| i.children.iter().collect()).unwrap_or_default();
    let mut by_name = std::collections::HashMap::new();
    for it in &items {
        by_name.insert(t(kid(Some(it), "Properties"), "Name"), attr(it, "id").unwrap_or("0").to_string());
    }
    let mut top = vec![tk("5"), l(vec![l(h)]), n(items.len() as i64)];
    for it in &items {
        let (c, v) = item(&mut fb, it, &by_name, notes)?;
        top.push(c);
        top.push(v);
    }
    top.push(n(items.len() as i64));
    Ok(l(top))
}

fn tok(b: B) -> String {
    match b {
        B::T(t) => t,
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::outline;
    #[test]
    fn shapes_follow_their_bounds() {
        assert_eq!(outline("Activity", 340, 100, 460, 160), vec![(340, 100), (459, 100), (459, 159), (340, 159)]);
        assert_eq!(outline("Split", 380, 200, 420, 220), vec![(380, 200), (418, 200), (399, 219)]);
        assert_eq!(outline("Join", 380, 200, 420, 220), vec![(380, 219), (418, 219), (399, 200)]);
        assert_eq!(outline("Condition", 0, 0, 120, 60), vec![(0, 30), (17, 0), (102, 0), (119, 30), (102, 59), (17, 59)]);
    }
}
