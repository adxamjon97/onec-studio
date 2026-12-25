//! A planner attribute's `<Settings xsi:type="pl:Planner">` → the value `{"#", 43dc7f37…, {8, …}}` of the
//! attribute's property bag `{0, 1, "Planner", value}` (port of web/v8-planner-xml.js plannerValue);
//! the reverse of [`crate::from_bin::planner::planner_xml`].

use crate::from_bin::planner::{
    default_border, empty_picture, fail, to85, BEHAVIOR, BORDER, BORDER_ID, BWA, DAY_RULE, EDIT_MODE, LINE_ID, LINE_STYLE, PLACEMENT, PLANNER,
    TEXT_TYPE, TIME_REPRESENTATION, UNIT,
};
use crate::to_bin::brace::B;
use crate::tree::parse::Element;

type R<T> = Result<T, String>;

/// The cells of a form of 8.3: a colour by its text, a font by its element (`<… kind="AutoFont"/>` where none).
pub struct Cells<'a> {
    pub color: &'a dyn Fn(&str) -> Option<B>,
    pub font: &'a dyn Fn(&Element) -> Option<B>,
    /// the form is of 8.5: colours and fonts in its cells
    pub v85: bool,
}

fn tk(v: impl Into<String>) -> B {
    B::T(v.into())
}
fn s(v: impl Into<String>) -> B {
    B::S(v.into())
}
fn kid<'a>(el: &'a Element, tag: &str) -> Option<&'a Element> {
    el.kid(tag)
}
fn need<'a>(el: &'a Element, tag: &str) -> R<&'a Element> {
    match el.kid(tag) {
        Some(k) => Ok(k),
        None => fail(format!("нет {tag}")),
    }
}
fn txt(el: &Element) -> String {
    el.text.trim().to_string()
}
fn attr<'a>(el: &'a Element, name: &str) -> Option<&'a str> {
    crate::to_bin::form::cells::attr(el, name)
}
fn flag(el: &Element, tag: &str, dflt: &str) -> B {
    tk(match kid(el, tag) {
        Some(k) => {
            if txt(k) == "true" {
                "1"
            } else {
                "0"
            }
        }
        None => dflt,
    })
}
fn num(el: &Element, tag: &str, dflt: &str) -> B {
    tk(kid(el, tag).map(txt).unwrap_or_else(|| dflt.to_string()))
}
fn stamp(v: &str) -> R<B> {
    let v = v.trim();
    let ok = v.len() >= 19
        && v.is_char_boundary(19)
        && v.as_bytes()[4] == b'-'
        && v.as_bytes()[7] == b'-'
        && v.as_bytes()[10] == b'T'
        && v.as_bytes()[13] == b':'
        && v.as_bytes()[16] == b':';
    let digits: String = v.chars().take(19).filter(|c| c.is_ascii_digit()).collect();
    if !ok || digits.len() != 14 {
        return fail(format!("дата {v}"));
    }
    Ok(tk(digits))
}
fn code_n(map: &[&str], v: &str, what: &str) -> R<B> {
    match map.iter().position(|x| *x == v) {
        Some(i) => Ok(tk(i.to_string())),
        None => fail(format!("неизвестное значение {what} {v}")),
    }
}
fn code_k(map: &[(&str, &str)], v: &str, what: &str) -> R<B> {
    match map.iter().find(|(_, x)| *x == v) {
        Some((c, _)) => Ok(tk(*c)),
        None => fail(format!("неизвестное значение {what} {v}")),
    }
}
fn local_cell(el: Option<&Element>) -> R<B> {
    let items: Vec<&Element> = el.map(|e| e.kids_named("item").collect()).unwrap_or_default();
    let mut out = vec![tk("1"), tk(items.len().to_string())];
    for it in items {
        out.push(B::L(vec![s(txt(need(it, "lang")?)), s(kid(it, "content").map(|c| c.text.clone()).unwrap_or_default())]));
    }
    Ok(B::L(out))
}
/// GX.xdtoFont: an absolute font of its own (no style reference) as 8.3 keeps it.
fn xdto_font(el: &Element) -> B {
    let a = |n: &str| attr(el, n);
    let mut flags = 0;
    for (n, f) in [("faceName", 1), ("height", 2), ("bold", 4), ("italic", 8), ("underline", 16), ("strikeout", 32), ("scale", 512)] {
        if a(n).is_some() {
            flags |= f;
        }
    }
    let w = |x: Option<&str>| tk(if x == Some("true") { "700" } else { "400" });
    let bb = |x: Option<&str>| tk(if x == Some("true") { "1" } else { "0" });
    let h: f64 = a("height").and_then(|h| h.trim().parse().ok()).unwrap_or(0.0);
    let mut v = vec![tk("7"), tk("0"), tk(flags.to_string()), tk(((h * 10.0).round() as i64).to_string()), tk("0"), tk("0"), tk("0")];
    v.extend([w(a("bold")), bb(a("italic")), bb(a("underline")), bb(a("strikeout"))]);
    v.extend(["0", "0", "0", "0", "0"].map(tk));
    v.push(s(a("faceName").unwrap_or("")));
    v.push(tk("1"));
    v.push(tk(a("scale").unwrap_or("100")));
    B::L(v)
}

struct Cx<'a, 'c> {
    c: &'a Cells<'c>,
    auto_font: Element,
}
impl Cx<'_, '_> {
    fn to85(&self, c: B) -> B {
        if self.c.v85 { to85(c) } else { c }
    }
    fn color(&self, el: Option<&Element>) -> R<B> {
        let v = el.map(txt).unwrap_or_else(|| "auto".into());
        match (self.c.color)(&v) {
            Some(c) => Ok(self.to85(c)),
            None => fail(format!("цвет {v}")),
        }
    }
    fn font(&self, el: Option<&Element>) -> R<B> {
        let el = el.unwrap_or(&self.auto_font);
        let c = if attr(el, "kind") == Some("Absolute") && attr(el, "ref").is_none() { Some(xdto_font(el)) } else { (self.c.font)(el) };
        match c {
            Some(c) => Ok(self.to85(c)),
            None => fail(format!("шрифт {:?}", el.attrs.iter().map(|a| format!("{}={}", a.name, a.value)).collect::<Vec<_>>())),
        }
    }
    fn border(&self, el: Option<&Element>) -> R<B> {
        let Some(el) = el else { return Ok(default_border()) };
        let name = kid(el, "style").map(txt).unwrap_or_else(|| "WithoutBorder".into());
        Ok(B::L(vec![tk("3"), tk("0"), B::L(vec![tk("0")]), code_k(BORDER, &name, "рамки")?, tk(attr(el, "width").unwrap_or("1")), tk("0"), tk(BORDER_ID)]))
    }
    fn line_cell(&self, el: Option<&Element>) -> R<B> {
        let Some(el) = el else { return fail("нет line") };
        // indexOf: an unknown style is -1, as the JS writes it
        let st = kid(el, "style").map(|k| LINE_STYLE.iter().position(|x| *x == txt(k)).map(|i| i as i64).unwrap_or(-1)).unwrap_or(0);
        Ok(B::L(vec![
            tk("4"),
            tk("0"),
            B::L(vec![tk("0")]),
            tk(st.to_string()),
            tk(attr(el, "width").unwrap_or("1")),
            tk("0"),
            tk(LINE_ID),
            tk(if attr(el, "gap") == Some("true") { "1" } else { "0" }),
        ]))
    }
    fn value(&self, el: Option<&Element>) -> R<B> {
        let Some(el) = el.filter(|e| attr(e, "xsi:nil") != Some("true")) else { return Ok(B::L(vec![s("U")])) };
        let x = el.text.clone();
        Ok(B::L(match attr(el, "xsi:type") {
            Some("xs:string") => vec![s("S"), s(x)],
            Some("xs:decimal") => vec![s("N"), tk(x.trim())],
            Some("xs:boolean") => vec![s("B"), tk(if x.trim() == "true" { "1" } else { "0" })],
            Some("xs:dateTime") => vec![s("D"), stamp(&x)?],
            t => return fail(format!("значение типа {}", t.unwrap_or("undefined"))),
        }))
    }
    fn str_(&self, el: Option<&Element>) -> String {
        el.map(|e| e.text.clone()).unwrap_or_default()
    }
    fn pairs(&self, el: Option<&Element>) -> R<B> {
        let ps: Vec<&Element> = el.map(|e| e.kids_named("pair").collect()).unwrap_or_default();
        let mut out = vec![tk(ps.len().to_string())];
        for p in ps {
            out.push(B::L(vec![self.value(kid(p, "Key"))?, self.value(kid(p, "Value"))?]));
        }
        Ok(B::L(out))
    }
    fn text_tail(&self, el: &Element, text: &str) -> B {
        let t = if text.is_empty() { B::L(vec![tk("1"), tk("0")]) } else { B::L(vec![tk("1"), tk("1"), B::L(vec![s("#"), s(text)])]) };
        B::L(vec![tk("1"), t, flag(el, "textFormatted", "0")])
    }
    fn colors(&self, el: &Element) -> R<Vec<B>> {
        Ok(vec![self.color(kid(el, "borderColor"))?, self.color(kid(el, "textColor"))?, self.color(kid(el, "backColor"))?, self.font(kid(el, "font"))?])
    }
    fn item(&self, el: &Element) -> R<B> {
        if kid(el, "schedule").is_some() {
            return fail("расписание элемента");
        }
        if kid(el, "action").is_some() {
            return fail("действия элемента");
        }
        if kid(el, "picture").is_some_and(|p| !p.children.is_empty()) {
            return fail("картинка элемента");
        }
        let repl = el.kids_named("replacementItem").map(|k| self.item(k)).collect::<R<Vec<B>>>()?;
        let rd = kid(el, "replacementDate");
        let del = kid(el, "deleted");
        let mut v = vec![
            tk("3"),
            self.value(kid(el, "value"))?,
            empty_picture(),
            stamp(&txt(need(el, "begin")?))?,
            stamp(&txt(need(el, "end")?))?,
            s(self.str_(kid(el, "text"))),
        ];
        v.extend(self.colors(el)?);
        v.push(tk(if del.is_some_and(|d| txt(d) == "true") { "1" } else { "0" }));
        v.push(match rd {
            Some(rd) if attr(rd, "xsi:nil") != Some("true") => stamp(&txt(rd))?,
            _ => tk("00010101000000"),
        });
        v.push(self.pairs(kid(el, "dimensionValues"))?);
        v.push(tk("0"));
        v.push(tk(repl.len().to_string()));
        v.extend(repl);
        v.push(s(self.str_(kid(el, "tooltip"))));
        v.push(tk(txt(need(el, "id")?)));
        v.push(self.border(kid(el, "border"))?);
        v.push(tk("0"));
        v.push(flag(el, "textFormatted", "0"));
        v.push(match kid(el, "editMode") {
            Some(em) => tk(EDIT_MODE.iter().position(|x| *x == txt(em)).map(|i| i as i64).unwrap_or(-1).to_string()),
            None => tk("3"),
        });
        Ok(B::L(v))
    }
    fn dimension(&self, el: &Element, top: bool) -> R<B> {
        let subs = el.kids_named("item").map(|k| self.dimension(k, false)).collect::<R<Vec<B>>>()?;
        let text = self.str_(kid(el, "text"));
        let mut out = vec![tk(if top { "1" } else { "3" }), self.value(kid(el, "value"))?, s(text.clone())];
        out.extend(self.colors(el)?);
        out.push(tk(subs.len().to_string()));
        out.extend(subs);
        if !top {
            out.push(flag(el, "showOnlySubordinatesAreas", "0"));
        }
        out.push(self.text_tail(el, &text));
        Ok(B::L(out))
    }
    fn interval(&self, el: &Element) -> R<B> {
        if kid(el, "label").is_some() {
            return fail("метки интервала фона");
        }
        Ok(B::L(vec![
            tk("3"),
            stamp(&txt(need(el, "begin")?))?,
            stamp(&txt(need(el, "end")?))?,
            self.color(kid(el, "color"))?,
            tk("1"),
            self.pairs(kid(el, "dimensionValues"))?,
            tk("0"),
            self.border(kid(el, "border"))?,
            self.color(kid(el, "borderColor"))?,
        ]))
    }
}

/// `settings`: the attribute's `<Settings>`; the value `{"#", 43dc7f37…, record}`.
pub fn planner_value(settings: &Element, cells: &Cells) -> R<B> {
    let auto_font = {
        let mut e = settings.clone();
        e.children.clear();
        e.text.clear();
        e.attrs = vec![crate::tree::parse::Attr { name: "kind".into(), local: "kind".into(), ns: String::new(), value: "AutoFont".into() }];
        e
    };
    let x = Cx { c: cells, auto_font };
    let st = settings;
    let ts = need(st, "timeScale")?;
    let levels: Vec<&Element> = ts.kids_named("level").collect();
    let mut ts_cell = vec![tk("3"), code_n(PLACEMENT, &txt(need(ts, "placement")?), "размещения шкалы")?, tk(levels.len().to_string())];
    for lv in levels {
        let ticks = kid(lv, "labels").and_then(|l| kid(l, "ticks"));
        if ticks.is_some_and(|t| txt(t) != "0") {
            return fail("метки уровня шкалы");
        }
        ts_cell.push(B::L(vec![
            tk("8"),
            code_k(UNIT, &txt(need(lv, "measure")?), "единицы")?,
            num(lv, "interval", "1"),
            flag(lv, "show", "1"),
            x.line_cell(kid(lv, "line"))?,
            x.color(kid(lv, "scaleColor"))?,
            code_k(DAY_RULE, &txt(need(lv, "dayFormatRule")?), "правила дней")?,
            local_cell(kid(lv, "format"))?,
            B::L(vec![tk("0"), B::L(vec![tk("1"), tk("0"), tk("0")])]),
            x.color(kid(lv, "backColor"))?,
            x.color(kid(lv, "textColor"))?,
            flag(lv, "showPereodicalLabels", "1"),
        ]));
    }
    ts_cell.extend([flag(ts, "transparent", "0"), x.color(kid(ts, "backColor"))?, x.color(kid(ts, "textColor"))?, num(ts, "currentLevel", "0")]);
    let items = st.kids_named("item").map(|k| x.item(k)).collect::<R<Vec<B>>>()?;
    let dims = st.kids_named("dimension").map(|k| x.dimension(k, true)).collect::<R<Vec<B>>>()?;
    let periods = st
        .kids_named("period")
        .map(|p| Ok(B::L(vec![tk("1"), stamp(&txt(need(p, "begin")?))?, stamp(&txt(need(p, "end")?))?, tk("0")])))
        .collect::<R<Vec<B>>>()?;
    let backs = st.kids_named("backInterval").map(|k| x.interval(k)).collect::<R<Vec<B>>>()?;
    let bwa = |tag: &str| code_n(BWA, &kid(st, tag).map(txt).unwrap_or_else(|| "auto".into()), "фиксации");
    let mut r = vec![tk("8"), tk(items.len().to_string())];
    r.extend(items);
    r.push(tk(dims.len().to_string()));
    r.extend(dims);
    r.extend([
        x.color(kid(st, "borderColor"))?,
        x.color(kid(st, "textColor"))?,
        x.color(kid(st, "backColor"))?,
        x.color(kid(st, "lineColor"))?,
        x.font(kid(st, "font"))?,
        stamp(&txt(need(st, "beginOfRepresentationPeriod")?))?,
        stamp(&txt(need(st, "endOfRepresentationPeriod")?))?,
        flag(st, "alignElementsOfTimeScale", "0"),
        flag(st, "displayTimeScaleWrapHeaders", "1"),
        flag(st, "displayWrapHeaders", "1"),
        local_cell(kid(st, "timeScaleWrapHeadersFormat"))?,
        code_k(UNIT, &txt(need(st, "periodicVariantUnit")?), "единицы")?,
        num(st, "periodicVariantRepetition", "1"),
        num(st, "timeScaleWrapBeginIndent", "0"),
        num(st, "timeScaleWrapEndIndent", "0"),
        B::L(ts_cell),
    ]);
    r.push(tk(periods.len().to_string()));
    r.extend(periods);
    r.push(tk(backs.len().to_string()));
    r.extend(backs);
    r.extend([
        flag(st, "displayCurrentDate", "1"),
        code_n(TIME_REPRESENTATION, &txt(need(st, "itemsTimeRepresentation")?), "вывода времени")?,
        code_n(BEHAVIOR, &txt(need(st, "itemsBehaviorWhenSpaceInsufficient")?), "поведения")?,
        flag(st, "autoMinColumnWidth", "1"),
        flag(st, "autoMinRowHeight", "1"),
        num(st, "minColumnWidth", "0"),
        num(st, "minRowHeight", "0"),
        bwa("fixDimensionsHeader")?,
        bwa("fixTimeScaleHeader")?,
        x.border(kid(st, "border"))?,
        code_n(TEXT_TYPE, &txt(need(st, "newItemsTextType")?), "вида текста")?,
    ]);
    Ok(B::L(vec![s("#"), tk(PLANNER), B::L(r)]))
}
