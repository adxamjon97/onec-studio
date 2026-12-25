//! The settings of a planner attribute of a form (`<Settings xsi:type="pl:Planner">`) from the value
//! `{"#", 43dc7f37…, {8, …}}` the form keeps in the attribute's property bag `{0, 1, "Planner", value}`
//! (port of web/v8-planner-xml.js plannerXml). Items (with their replacements), dimensions (with nested
//! items), periods and background intervals translate; an item's schedule, actions or picture and an
//! interval's labels are refused: the platform's builds of synthetic forms made none of them.

use crate::to_bin::brace::B;
use std::collections::HashMap;

pub const PLANNER: &str = "43dc7f37-5b1d-42a7-8f28-f545080d0255";
pub const CHART_NS: &str = "http://v8.1c.ru/8.2/data/chart";
pub const BORDER_ID: &str = "48312c09-257f-4b29-b280-284dd89efc1e";
pub const LINE_ID: &str = "e5cabe59-d992-4d31-8086-3116931aff81";
pub const UNIT: &[(&str, &str)] =
    &[("5", "Second"), ("10", "Minute"), ("20", "Hour"), ("30", "Day"), ("40", "Week"), ("50", "Month"), ("60", "Quarter"), ("70", "Year")];
pub const PLACEMENT: &[&str] = &["Top", "Bottom", "Left", "Right"];
pub const DAY_RULE: &[(&str, &str)] = &[("1", "MonthDay"), ("2", "WeekDay"), ("3", "MonthDayWeekDay"), ("4", "WeekDayMonthDay")];
pub const TIME_REPRESENTATION: &[&str] = &["DontDisplay", "BeginTime", "BeginAndEndTime"];
pub const BEHAVIOR: &[&str] = &["CollapseItems", "ShowAllItems"];
pub const BWA: &[&str] = &["false", "true", "auto"];
pub const TEXT_TYPE: &[&str] = &["String", "FormattedString"];
pub const LINE_STYLE: &[&str] = &["None", "Solid", "Dotted", "Dashed", "DashDotted", "DashDottedDotted"];
pub const EDIT_MODE: &[&str] = &["DisableEdit", "DisableDragAndStretch", "DisableStretch", "EnableEdit"];
pub const BORDER: &[(&str, &str)] = &[
    ("0", "WithoutBorder"),
    ("1", "Single"),
    ("2", "Embossed"),
    ("3", "Indented"),
    ("4", "Underline"),
    ("5", "DoubleUnderline"),
    ("6", "Rounded"),
    ("7", "Overline"),
    ("200", "Double"),
];
pub const EMPTY_PICTURE: &str = r#"{4,0,{0},"",-1,-1,1,0,""}"#;

type R<T> = Result<T, String>;

pub fn fail<T>(m: impl AsRef<str>) -> R<T> {
    Err(format!("Планировщик: {}", m.as_ref()))
}
fn brace(text: &str) -> B {
    crate::to_bin::brace::parse(text).expect("planner constant")
}
pub fn empty_picture() -> B {
    brace(EMPTY_PICTURE)
}
pub fn default_border() -> B {
    brace(&format!("{{3,0,{{0}},1,1,0,{BORDER_ID}}}"))
}
/// The token's text (`String(v)` of the JS); a string's own text.
fn t(v: Option<&B>) -> String {
    match v {
        Some(B::T(s)) | Some(B::S(s)) => s.clone(),
        _ => String::new(),
    }
}
fn is_t(v: Option<&B>, want: &str) -> bool {
    matches!(v, Some(B::T(s)) if s == want)
}
fn l(v: Option<&B>) -> Option<&Vec<B>> {
    match v {
        Some(B::L(x)) => Some(x),
        _ => None,
    }
}
fn pick_n<'a>(map: &[&'a str], v: Option<&B>, what: &str) -> R<&'a str> {
    let s = t(v);
    match s.parse::<usize>().ok().and_then(|i| map.get(i)) {
        Some(x) => Ok(x),
        None => fail(format!("неизвестный код {what} {s}")),
    }
}
fn pick_k<'a>(map: &[(&str, &'a str)], v: Option<&B>, what: &str) -> R<&'a str> {
    let s = t(v);
    let k = s.parse::<i64>().map(|n| n.to_string()).unwrap_or(s.clone());
    match map.iter().find(|(c, _)| *c == k) {
        Some((_, x)) => Ok(x),
        None => fail(format!("неизвестный код {what} {s}")),
    }
}
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
fn b(v: Option<&B>) -> &'static str {
    if t(v) == "1" { "true" } else { "false" }
}
fn date(v: Option<&B>) -> String {
    let s = t(v);
    if s.len() < 14 || !s.is_char_boundary(14) {
        return s;
    }
    format!("{}-{}-{}T{}:{}:{}", &s[0..4], &s[4..6], &s[6..8], &s[8..10], &s[10..12], &s[12..14])
}
/// GX.cellFrom85: a colour `{4, kind, {value}, kind}` or a font `{8, …}` of 8.5 as 8.3 keeps it.
pub fn from85(c: &B) -> B {
    let Some(v) = l(Some(c)) else { return c.clone() };
    if is_t(v.first(), "4") && v.len() == 4 && l(v.get(2)).is_some() && v.get(3) == v.get(1) {
        return B::L(vec![B::T("3".into()), v[1].clone(), v[2].clone()]);
    }
    if is_t(v.first(), "8") {
        let mut f = vec![B::T("7".into())];
        f.extend(v[1..].iter().cloned());
        if is_t(f.get(1), "0") {
            f.pop();
        }
        return B::L(f);
    }
    c.clone()
}
/// GX.cellTo85: the reverse of [`from85`].
pub fn to85(c: B) -> B {
    let B::L(v) = &c else { return c };
    if is_t(v.first(), "3") && v.len() == 3 && l(v.get(2)).is_some() {
        return B::L(vec![B::T("4".into()), v[1].clone(), v[2].clone(), v[1].clone()]);
    }
    if is_t(v.first(), "7") {
        let mut f = vec![B::T("8".into())];
        f.extend(v[1..].iter().cloned());
        if is_t(f.get(1), "0") {
            f.push(B::T("0".into()));
        }
        return B::L(f);
    }
    c
}

struct Out<'a> {
    lines: Vec<String>,
    d0: usize,
    names: &'a HashMap<String, String>,
}
impl Out<'_> {
    fn line(&mut self, d: usize, s: &str) {
        self.lines.push(format!("{}{s}", "\t".repeat(self.d0 + d)));
    }
    fn leaf(&mut self, d: usize, tag: &str, v: &str, attrs: &str) {
        self.line(d, &format!("<{tag}{attrs}>{v}</{tag}>"));
    }
    fn color(&self, c: Option<&B>) -> String {
        c.and_then(|c| crate::from_bin::mxl::color_text_with(&from85(c), self.names)).unwrap_or_else(|| "auto".into())
    }
    fn font(&mut self, d: usize, tag: &str, c: Option<&B>) {
        let a = c.and_then(|c| crate::from_bin::mxl::font_text_with(&from85(c), self.names));
        self.line(d, &format!("<{tag}{}/>", a.as_deref().unwrap_or(" kind=\"AutoFont\"")));
    }
    fn local(&mut self, d: usize, tag: &str, c: Option<&B>) -> R<()> {
        let c = l(c).ok_or("Планировщик: строка")?;
        let n: usize = t(c.get(1)).parse().unwrap_or(0);
        if n == 0 {
            self.line(d, &format!("<{tag}/>"));
            return Ok(());
        }
        self.line(d, &format!("<{tag}>"));
        for i in 0..n {
            let p = l(c.get(2 + i)).ok_or("Планировщик: строка")?;
            self.line(d + 1, "<v8:item>");
            self.leaf(d + 2, "v8:lang", &esc(&t(p.first())), "");
            self.leaf(d + 2, "v8:content", &esc(&t(p.get(1))), "");
            self.line(d + 1, "</v8:item>");
        }
        self.line(d, &format!("</{tag}>"));
        Ok(())
    }
    fn line_el(&mut self, d: usize, tag: &str, c: Option<&B>) -> R<()> {
        let Some(c) = l(c).filter(|c| is_t(c.first(), "4") && t(c.get(6)) == LINE_ID) else { return fail("линия") };
        let a = format!(" width=\"{}\" gap=\"{}\"", t(c.get(4)), b(c.get(7)));
        self.line(d, &format!("<{tag}{a}>"));
        let st = pick_n(LINE_STYLE, c.get(3), "линии")?;
        self.leaf(d + 1, "v8ui:style", st, " xsi:type=\"v8ui:ChartLineType\"");
        self.line(d, &format!("</{tag}>"));
        Ok(())
    }
    fn str_(&mut self, d: usize, tag: &str, v: Option<&B>) {
        let s = match v {
            Some(B::S(s)) => s.clone(),
            _ => String::new(),
        };
        if s.is_empty() {
            self.line(d, &format!("<{tag}/>"));
        } else {
            self.leaf(d, tag, &esc(&s), "");
        }
    }
    /// a value of anyType: undefined, string, number, boolean, date
    fn any_value(&mut self, d: usize, tag: &str, v: Option<&B>) -> R<()> {
        let v = l(v);
        let k = v.and_then(|v| match v.first() {
            Some(B::S(s)) => Some(s.as_str()),
            _ => None,
        });
        let v1 = v.and_then(|v| v.get(1));
        let len = v.map_or(0, |v| v.len());
        match (k, len) {
            (Some("U"), 1) => self.line(d, &format!("<{tag} xsi:nil=\"true\"/>")),
            (Some("S"), 2) => {
                let s = match v1 {
                    Some(B::S(s)) => s.clone(),
                    _ => return fail("значение"),
                };
                if s.is_empty() {
                    self.line(d, &format!("<{tag} xsi:type=\"xs:string\"/>"));
                } else {
                    self.leaf(d, tag, &esc(&s), " xsi:type=\"xs:string\"");
                }
            }
            (Some("N"), 2) => self.leaf(d, tag, &t(v1), " xsi:type=\"xs:decimal\""),
            (Some("B"), 2) => self.leaf(d, tag, b(v1), " xsi:type=\"xs:boolean\""),
            (Some("D"), 2) => self.leaf(d, tag, &date(v1), " xsi:type=\"xs:dateTime\""),
            _ => return fail(format!("значение {}", v.map(|v| crate::to_bin::brace::write_compact(&B::L(v.clone()))).unwrap_or_default())),
        }
        Ok(())
    }
    fn pairs(&mut self, d: usize, tag: &str, c: Option<&B>) -> R<()> {
        let Some(c) = l(c).filter(|c| t(c.first()).parse::<usize>().ok() == Some(c.len() - 1)) else {
            return fail("значения измерений");
        };
        if c.len() == 1 {
            self.line(d, &format!("<{tag}/>"));
            return Ok(());
        }
        self.line(d, &format!("<{tag}>"));
        for p in &c[1..] {
            let p = l(Some(p)).ok_or("Планировщик: значения измерений")?;
            self.line(d + 1, "<v8:pair>");
            self.any_value(d + 2, "v8:Key", p.first())?;
            self.any_value(d + 2, "v8:Value", p.get(1))?;
            self.line(d + 1, "</v8:pair>");
        }
        self.line(d, &format!("</{tag}>"));
        Ok(())
    }
    fn border_el(&mut self, d: usize, br: &B) -> R<()> {
        let Some(br) = l(Some(br)).filter(|br| {
            is_t(br.first(), "3") && (t(br.get(6)) == BORDER_ID || t(br.get(6)) == "00000000-0000-0000-0000-000000000000")
        }) else {
            return fail("рамка");
        };
        self.line(d, &format!("<pl:border width=\"{}\">", t(br.get(4))));
        let st = pick_k(BORDER, br.get(3), "рамки")?;
        self.leaf(d + 1, "v8ui:style", st, " xsi:type=\"v8ui:ControlBorderType\"");
        self.line(d, "</pl:border>");
        Ok(())
    }
    /// {1, {1, 1, {"#", text}}, formatted}: the text again as a local string and the formatted flag
    fn text_tail(&mut self, d: usize, c: Option<&B>, text: Option<&B>) -> R<()> {
        let tx = match text {
            Some(B::S(s)) => s.clone(),
            _ => String::new(),
        };
        let want = if tx.is_empty() { brace("{1,0}") } else { B::L(vec![B::T("1".into()), B::T("1".into()), B::L(vec![B::S("#".into()), B::S(tx)])]) };
        let Some(c) = l(c).filter(|c| is_t(c.first(), "1") && c.get(1) == Some(&want) && c.len() == 3) else {
            return fail(format!("текст {}", c.map(crate::to_bin::brace::write_compact).unwrap_or_default()));
        };
        self.leaf(d, "pl:textFormatted", b(c.get(2)), "");
        Ok(())
    }
    fn colors(&mut self, d: usize, c: &[B], at: usize) {
        let (bc, kc, tc) = (self.color(c.get(at)), self.color(c.get(at + 2)), self.color(c.get(at + 1)));
        self.leaf(d, "pl:borderColor", &bc, "");
        self.leaf(d, "pl:backColor", &kc, "");
        self.leaf(d, "pl:textColor", &tc, "");
        self.font(d, "pl:font", c.get(at + 3));
    }
    /// an item {3, value, picture, begin, end, text, 3 colours, font, deleted, replaced at, dimension values,
    /// schedule, n, replacement…, tooltip, id, border, actions, formatted, edit mode}
    fn item(&mut self, d: usize, tag: &str, c: &B) -> R<()> {
        let Some(c) = l(Some(c)).filter(|c| is_t(c.first(), "2") || is_t(c.first(), "3")) else { return fail("элемент") };
        let legacy = is_t(c.first(), "2");
        if c.get(2) != Some(&empty_picture()) {
            return fail("картинка элемента");
        }
        if !is_t(c.get(13), "0") {
            return fail("расписание элемента");
        }
        let n: usize = t(c.get(14)).parse().unwrap_or(0);
        let at = 15 + n;
        if c.len() != at + if legacy { 2 } else { 6 } {
            return fail("поля элемента");
        }
        if !legacy && !is_t(c.get(at + 3), "0") {
            return fail("действия элемента");
        }
        self.line(d, &format!("<{tag}>"));
        self.any_value(d + 1, "pl:value", c.get(1))?;
        self.str_(d + 1, "pl:text", c.get(5));
        self.str_(d + 1, "pl:tooltip", c.get(at));
        self.leaf(d + 1, "pl:begin", &date(c.get(3)), "");
        self.leaf(d + 1, "pl:end", &date(c.get(4)), "");
        self.colors(d + 1, c, 6);
        self.pairs(d + 1, "pl:dimensionValues", c.get(12))?;
        self.leaf(d + 1, "pl:replacementDate", &date(c.get(11)), "");
        self.leaf(d + 1, "pl:deleted", b(c.get(10)), "");
        for i in 0..n {
            self.item(d + 1, "pl:replacementItem", &c[15 + i])?;
        }
        self.leaf(d + 1, "pl:id", &t(c.get(at + 1)), "");
        self.leaf(d + 1, "pl:textFormatted", if legacy { "false" } else { b(c.get(at + 4)) }, "");
        let br = if legacy { default_border() } else { c[at + 2].clone() };
        self.border_el(d + 1, &br)?;
        let em = if legacy { "EnableEdit" } else { pick_n(EDIT_MODE, c.get(at + 5), "редактирования")? };
        self.leaf(d + 1, "pl:editMode", em, "");
        self.line(d, &format!("</{tag}>"));
        Ok(())
    }
    /// a dimension {1, value, text, 3 colours, font, n, item…, text tail}; its item {3, …, n, item…, only subordinates, text tail}
    fn dimension(&mut self, d: usize, tag: &str, c: &B, top: bool) -> R<()> {
        let Some(c) = l(Some(c)).filter(|c| is_t(c.first(), if top { "1" } else { "3" })) else { return fail("измерение") };
        let n: usize = t(c.get(7)).parse().unwrap_or(0);
        let at = 8 + n;
        if c.len() != at + if top { 1 } else { 2 } {
            return fail("поля измерения");
        }
        self.line(d, &format!("<{tag}>"));
        self.any_value(d + 1, "pl:value", c.get(1))?;
        self.str_(d + 1, "pl:text", c.get(2));
        self.colors(d + 1, c, 3);
        if !top {
            self.leaf(d + 1, "pl:showOnlySubordinatesAreas", b(c.get(at)), "");
        }
        for i in 0..n {
            self.dimension(d + 1, "pl:item", &c[8 + i], false)?;
        }
        self.text_tail(d + 1, c.get(if top { at } else { at + 1 }), c.get(2))?;
        self.line(d, &format!("</{tag}>"));
        Ok(())
    }
}

/// The lines of `<Settings>` at `depth` tabs; `value` is `{"#", 43dc7f37…, record}`; `names`: id → the full
/// name of a configuration object (style items of colours and fonts).
pub fn planner_xml(value: &B, depth: usize, names: &HashMap<String, String>) -> R<Vec<String>> {
    let Some(v) = l(Some(value)).filter(|v| t(v.get(1)) == PLANNER && l(v.get(2)).is_some()) else {
        return fail("неизвестная запись");
    };
    let r0 = l(v.get(2)).unwrap();
    let early = is_t(r0.first(), "2");
    let legacy = is_t(r0.first(), "6");
    if !early && !legacy && !is_t(r0.first(), "8") {
        return fail(format!("версия {}", t(r0.first())));
    }
    let num = |x: Option<&B>| -> R<usize> { t(x).parse::<usize>().or_else(|_| fail("число")) };
    // the record: {8, n, item…, n, dimension…, 16 fields, time scale, n, period…, n, interval…, 11 fields}
    let ni = num(r0.get(1))?;
    let pos = 2 + ni;
    let nd = num(r0.get(pos))?;
    if r0.len() < pos + 1 + nd {
        return fail("лишние поля записи");
    }
    let items = &r0[2..pos];
    let dims = &r0[pos + 1..pos + 1 + nd];
    let mut r: Vec<B> = ["8", "0", "0"].iter().map(|x| B::T(x.to_string())).collect();
    r.extend(r0[pos + 1 + nd..].iter().cloned());
    let np = num(r.get(19))?;
    if r.len() < 21 + np {
        return fail("лишние поля записи");
    }
    let periods: Vec<B> = r[20..20 + np].to_vec();
    let nb = num(r.get(20 + np))?;
    if r.len() < 21 + np + nb {
        return fail("лишние поля записи");
    }
    let backs: Vec<B> = r[21 + np..21 + np + nb].to_vec();
    let mut rr: Vec<B> = r[..19].to_vec();
    rr.push(B::T("0".into()));
    rr.push(B::T("0".into()));
    rr.extend(r[21 + np + nb..].iter().cloned());
    let mut r = rr;
    if early {
        if r.len() != 23 {
            return fail("лишние поля записи");
        }
        // This version ends at the time representation; the platform supplies the remaining defaults.
        for x in ["0", "1", "1", "0", "0", "2", "2"] {
            r.push(B::T(x.into()));
        }
        r.push(default_border());
        r.push(B::T("0".into()));
    }
    let mut o = Out { lines: Vec::new(), d0: depth, names };
    o.line(0, "<Settings xmlns:pl=\"http://v8.1c.ru/8.3/data/planner\" xsi:type=\"pl:Planner\">");
    for c in items {
        o.item(1, "pl:item", c)?;
    }
    for c in dims {
        o.dimension(1, "pl:dimension", c, true)?;
    }
    let (c3, c5, c4, c6) = (o.color(r.get(3)), o.color(r.get(5)), o.color(r.get(4)), o.color(r.get(6)));
    o.leaf(1, "pl:borderColor", &c3, "");
    o.leaf(1, "pl:backColor", &c5, "");
    o.leaf(1, "pl:textColor", &c4, "");
    o.leaf(1, "pl:lineColor", &c6, "");
    o.font(1, "pl:font", r.get(7));
    o.leaf(1, "pl:beginOfRepresentationPeriod", &date(r.get(8)), "");
    o.leaf(1, "pl:endOfRepresentationPeriod", &date(r.get(9)), "");
    o.leaf(1, "pl:alignElementsOfTimeScale", b(r.get(10)), "");
    o.leaf(1, "pl:displayTimeScaleWrapHeaders", b(r.get(11)), "");
    o.leaf(1, "pl:displayWrapHeaders", b(r.get(12)), "");
    o.local(1, "pl:timeScaleWrapHeadersFormat", r.get(13))?;
    o.leaf(1, "pl:periodicVariantUnit", pick_k(UNIT, r.get(14), "единицы")?, "");
    o.leaf(1, "pl:periodicVariantRepetition", &t(r.get(15)), "");
    o.leaf(1, "pl:timeScaleWrapBeginIndent", &t(r.get(16)), "");
    o.leaf(1, "pl:timeScaleWrapEndIndent", &t(r.get(17)), "");
    // the time scale {3, placement, n, level…, transparent, back colour, text colour, current level}
    let ns = format!(" xmlns=\"{CHART_NS}\"");
    let Some(ts) = l(r.get(18)).filter(|ts| is_t(ts.first(), "3")) else { return fail("шкала времени") };
    let nl = num(ts.get(2))?;
    if ts.len() < 7 + nl {
        return fail("шкала времени");
    }
    o.line(1, "<pl:timeScale>");
    o.leaf(2, "placement", pick_n(PLACEMENT, ts.get(1), "размещения шкалы")?, &ns);
    let no_labels = brace("{0,{1,0,0}}");
    for i in 0..nl {
        let Some(lv) = l(ts.get(3 + i)).filter(|lv| is_t(lv.first(), "8")) else { return fail("уровень шкалы") };
        if lv.get(8) != Some(&no_labels) {
            return fail("метки уровня шкалы");
        }
        o.line(2, &format!("<level{ns}>"));
        o.leaf(3, "measure", pick_k(UNIT, lv.get(1), "единицы")?, "");
        o.leaf(3, "interval", &t(lv.get(2)), "");
        o.leaf(3, "show", b(lv.get(3)), "");
        o.line_el(3, "line", lv.get(4))?;
        let sc = o.color(lv.get(5));
        o.leaf(3, "scaleColor", &sc, "");
        o.leaf(3, "dayFormatRule", pick_k(DAY_RULE, lv.get(6), "правила дней")?, "");
        o.local(3, "format", lv.get(7))?;
        o.line(3, "<labels>");
        o.leaf(4, "ticks", "0", "");
        o.line(3, "</labels>");
        let (bk, tx) = (o.color(lv.get(9)), o.color(lv.get(10)));
        o.leaf(3, "backColor", &bk, "");
        o.leaf(3, "textColor", &tx, "");
        o.leaf(3, "showPereodicalLabels", b(lv.get(11)), "");
        o.line(2, "</level>");
    }
    let at = 3 + nl;
    o.leaf(2, "transparent", b(ts.get(at)), &ns);
    let (bk, tx) = (o.color(ts.get(at + 1)), o.color(ts.get(at + 2)));
    o.leaf(2, "backColor", &bk, &ns);
    o.leaf(2, "textColor", &tx, &ns);
    o.leaf(2, "currentLevel", &t(ts.get(at + 3)), &ns);
    o.line(1, "</pl:timeScale>");
    for c in &periods {
        let Some(c) = l(Some(c)).filter(|c| is_t(c.first(), "1") && is_t(c.get(3), "0") && c.len() == 4) else {
            // the current day (the platform writes the day of the export in place of the stored one) is not kept
            return fail("период");
        };
        o.line(1, "<pl:period>");
        o.leaf(2, "pl:begin", &date(c.get(1)), "");
        o.leaf(2, "pl:end", &date(c.get(2)), "");
        o.line(1, "</pl:period>");
    }
    // an interval {3, begin, end, colour, 1, dimension values, labels, border, border colour}
    for c in &backs {
        let Some(c) = l(Some(c)).filter(|c| is_t(c.first(), "3") && is_t(c.get(4), "1") && c.len() == 9) else {
            return fail("интервал фона");
        };
        if !is_t(c.get(6), "0") {
            return fail("метки интервала фона");
        }
        o.line(1, "<pl:backInterval>");
        o.leaf(2, "pl:begin", &date(c.get(1)), "");
        o.leaf(2, "pl:end", &date(c.get(2)), "");
        let cc = o.color(c.get(3));
        o.leaf(2, "pl:color", &cc, "");
        o.pairs(2, "pl:dimensionValues", c.get(5))?;
        let bc = o.color(c.get(8));
        o.leaf(2, "pl:borderColor", &bc, "");
        o.border_el(2, &c[7])?;
        o.line(1, "</pl:backInterval>");
    }
    if r.len() != if legacy { 30 } else { 32 } {
        return fail("лишние поля записи");
    }
    o.leaf(1, "pl:displayCurrentDate", b(r.get(21)), "");
    o.leaf(1, "pl:itemsTimeRepresentation", pick_n(TIME_REPRESENTATION, r.get(22), "вывода времени")?, "");
    o.leaf(1, "pl:itemsBehaviorWhenSpaceInsufficient", pick_n(BEHAVIOR, r.get(23), "поведения")?, "");
    o.leaf(1, "pl:autoMinColumnWidth", b(r.get(24)), "");
    o.leaf(1, "pl:autoMinRowHeight", b(r.get(25)), "");
    o.leaf(1, "pl:minColumnWidth", &t(r.get(26)), "");
    o.leaf(1, "pl:minRowHeight", &t(r.get(27)), "");
    o.leaf(1, "pl:fixDimensionsHeader", pick_n(BWA, r.get(28), "фиксации")?, "");
    o.leaf(1, "pl:fixTimeScaleHeader", pick_n(BWA, r.get(29), "фиксации")?, "");
    let br = if legacy { default_border() } else { r[30].clone() };
    o.border_el(1, &br)?;
    o.leaf(1, "pl:newItemsTextType", if legacy { "String" } else { pick_n(TEXT_TYPE, r.get(31), "вида текста")? }, "");
    o.line(0, "</Settings>");
    Ok(o.lines)
}
