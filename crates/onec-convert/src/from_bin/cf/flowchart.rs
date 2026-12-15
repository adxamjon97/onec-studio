//! A business process map (the binary graphical scheme stream `<id>.7`) → Ext/Flowchart.xml
//! as the platform exports it. Port of v8-flowchart-xml.js `flowchartXml` and of
//! v8-cf-export.js `flowchartFiles`.
use super::ctx::Ctx;
use super::rec::list;
use crate::to_bin::brace::B;
use std::collections::HashMap;

const NS_HEAD: &str = "xmlns=\"http://v8.1c.ru/8.3/xcf/scheme\"";
const NS_PAL: &str = " xmlns:pal=\"http://v8.1c.ru/8.1/data/ui/colors/palette\"";
const NS: &str = " xmlns:sch=\"http://v8.1c.ru/8.2/data/graphscheme\" xmlns:style=\"http://v8.1c.ru/8.1/data/ui/style\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:v8ui=\"http://v8.1c.ru/8.1/data/ui\" xmlns:web=\"http://v8.1c.ru/8.1/data/ui/colors/web\" xmlns:win=\"http://v8.1c.ru/8.1/data/ui/colors/windows\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"";
const SYS: &str = " xmlns:sys=\"http://v8.1c.ru/8.1/data/ui/fonts/system\"";
const READABLE: &str = " xmlns=\"http://v8.1c.ru/8.3/xcf/readable\"";
const CRLF: &str = "\r\n";
const NIL: &str = "00000000-0000-0000-0000-000000000000";

fn kind_of(code: &str) -> Option<&'static str> {
    Some(match code {
        "0" => "Decoration",
        "1" => "ConnectionLine",
        "2" => "Start",
        "3" => "Completion",
        "4" => "Condition",
        "5" => "Activity",
        "6" => "Switch",
        "7" => "Split",
        "8" => "Join",
        "9" => "Processing",
        "10" => "SubBusinessProcess",
        _ => return None,
    })
}
fn with_uuid(k: &str) -> bool {
    !matches!(k, "Decoration" | "ConnectionLine")
}
fn events_of(k: &str) -> Option<&'static [&'static str]> {
    Some(match k {
        "Start" => &["BeforeStart"],
        "Completion" => &["OnComplete"],
        "Processing" => &["Processing"],
        "Condition" => &["ConditionCheck"],
        "Switch" => &["SwitchProcessing"],
        "SubBusinessProcess" => &["BeforeCreateTasks", "OnCreateTask", "OnCreateSubBusinessProcesses", "OnExecute", "BeforeExecute", "BeforeCreateSubBusinessProcesses"],
        "Activity" => &["InteractiveActivationProcessing", "BeforeCreateTasks", "OnCreateTask", "OnExecute", "CheckExecutionProcessing", "BeforeExecute", "BeforeExecuteInteractively"],
        _ => return None,
    })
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

type R<T> = Result<T, String>;

/// JS String(v) / S(v) of a leaf.
fn s(v: Option<&B>) -> String {
    match v {
        Some(B::T(t)) => t.clone(),
        Some(B::S(t)) => t.clone(),
        Some(B::L(l)) => l.iter().map(|x| s(Some(x))).collect::<Vec<_>>().join(","),
        _ => String::new(),
    }
}
fn at(v: Option<&B>, i: usize) -> Option<&B> {
    list(v).and_then(|l| l.get(i))
}
fn esc(v: &str) -> String {
    v.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace("\r\n", "\n")
}
fn boolean(v: Option<&B>) -> &'static str {
    if s(v) == "1" {
        "true"
    } else {
        "false"
    }
}
fn pick(map: &[(&str, &'static str)], v: Option<&B>, what: &str) -> R<&'static str> {
    let k = s(v);
    map.iter().find(|x| x.0 == k).map(|x| x.1).ok_or_else(|| format!("Flowchart: unknown {what} code {k}"))
}

struct Out {
    a: Vec<String>,
    d: usize,
}
impl Out {
    fn line(&mut self, x: &str) {
        self.a.push(format!("{}{x}", "\t".repeat(self.d)));
    }
    fn open(&mut self, x: &str) {
        self.line(x);
        self.d += 1;
    }
    fn close(&mut self, x: &str) {
        self.d -= 1;
        self.line(x);
    }
    fn leaf(&mut self, tag: &str, v: &str) {
        let name = tag.split(' ').next().unwrap_or(tag);
        if v.is_empty() {
            self.line(&format!("<{tag}/>"));
        } else {
            self.line(&format!("<{tag}>{}</{name}>", esc(v)));
        }
    }
}

struct Fc<'a> {
    ctx: &'a Ctx,
    order: HashMap<String, usize>,
    pictures: Vec<(String, Vec<u8>)>,
}
impl Fc<'_> {
    fn names(&self, id: &str) -> Option<String> {
        self.ctx.predefined.get(id).or_else(|| self.ctx.names.get(id)).cloned()
    }
    fn reference_owner(&self, id: &str) -> Option<String> {
        super::conv::ref_owner(self.ctx.types.get(id)).or_else(|| self.ctx.names.get(id).cloned())
    }
    fn color(&self, c: Option<&B>) -> String {
        c.and_then(|c| crate::from_bin::mxl::color_text_with(c, &self.ctx.names)).unwrap_or_else(|| "auto".into())
    }
}

fn ml(o: &mut Out, tag: &str, v: Option<&B>) {
    let n: usize = if list(v).is_some() { s(at(v, 1)).parse().unwrap_or(0) } else { 0 };
    if n == 0 {
        return o.line(&format!("<{tag}/>"));
    }
    o.open(&format!("<{tag}>"));
    for i in 0..n {
        let e = at(v, 2 + i);
        o.open("<v8:item>");
        o.leaf("v8:lang", &s(at(e, 0)));
        o.leaf("v8:content", &s(at(e, 1)));
        o.close("</v8:item>");
    }
    o.close(&format!("</{tag}>"));
}

fn font_line(o: &mut Out, f: Option<&B>, fc: &Fc) {
    let a = f.and_then(|f| crate::from_bin::mxl::font_text_with(f, &fc.ctx.names));
    match a {
        None => o.line("<Font kind=\"AutoFont\"/>"),
        Some(a) => o.line(&format!("<Font{}{a}/>", if a.contains("ref=\"sys:") { SYS } else { "" })),
    }
}

fn border_line(o: &mut Out, tag: &str, rec: Option<&B>) -> R<()> {
    o.open(&format!("<{tag} width=\"{}\" gap=\"{}\">", s(at(rec, 4)), boolean(at(rec, 5))));
    o.leaf("v8ui:style xsi:type=\"sch:ConnectorLineType\"", pick(LINE_STYLE, at(rec, 3), "line style")?);
    o.close(&format!("</{tag}>"));
    Ok(())
}

fn addressing(o: &mut Out, l: Option<&B>, fc: &Fc) -> R<()> {
    let mut rows: Vec<(String, Option<&B>)> = Vec::new();
    let mut have = std::collections::HashSet::new();
    let items = list(l).map(|x| x.as_slice()).unwrap_or(&[]);
    for e in items.iter().skip(1) {
        let id = s(at(Some(e), 0));
        let val = at(Some(e), 1);
        let nm = fc.names(&id);
        let v0_u = matches!(at(val, 0), Some(B::S(x)) if x == "U");
        let Some(nm) = nm else {
            if v0_u {
                continue;
            }
            return Err(format!("Flowchart: no name for {id}"));
        };
        have.insert(nm.clone());
        rows.push((nm, val));
    }
    let mut order: Vec<(&String, &usize)> = fc.order.iter().collect();
    order.sort_by_key(|x| *x.1);
    for (nm, _) in order {
        if !have.contains(nm) {
            rows.push((nm.clone(), None));
        }
    }
    if rows.is_empty() {
        o.line("<AddressingAttributes/>");
        return Ok(());
    }
    o.open("<AddressingAttributes>");
    let size = fc.order.len();
    let key = |n: &String| fc.order.get(n).copied().unwrap_or(size);
    rows.sort_by(|a, b| key(&a.0).cmp(&key(&b.0)).then_with(|| {
        let (x, y): (Vec<u16>, Vec<u16>) = (a.0.encode_utf16().collect(), b.0.encode_utf16().collect());
        x.cmp(&y)
    }));
    for (nm, val) in rows {
        o.open(&format!("<AddressingAttribute ref=\"{}\">", esc(&nm).replace('"', "&quot;")));
        let v0 = at(val, 0);
        if val.is_none() || matches!(v0, Some(B::S(x)) if x == "U") {
            o.line("<Value xsi:nil=\"true\"/>");
        } else if matches!(v0, Some(B::S(x)) if x == "#") && list(at(val, 2)).is_some() && s(at(at(val, 2), 0)) == "0" {
            let r = at(val, 2);
            let value_id = s(at(r, 2));
            let item = if value_id == NIL { fc.reference_owner(&s(at(r, 1))).map(|o| format!("{o}.EmptyRef")) } else { fc.names(&value_id) };
            let Some(item) = item else { return Err(format!("Flowchart: no name for {value_id}")) };
            o.line(&format!("<Value xmlns:d7p1=\"http://v8.1c.ru/8.3/xcf/readable\" xsi:type=\"d7p1:DesignTimeRef\">{}</Value>", esc(&item)));
        } else {
            return Err("Flowchart: unknown addressing value".into());
        }
        o.close("</AddressingAttribute>");
    }
    o.close("</AddressingAttributes>");
    Ok(())
}

fn events(o: &mut Out, k: &str, l: Option<&B>) {
    let names = events_of(k).unwrap_or(&[]);
    let mut handlers: HashMap<String, String> = HashMap::new();
    for e in list(l).map(|x| x.as_slice()).unwrap_or(&[]).iter().skip(1) {
        handlers.insert(s(at(Some(e), 0)), s(at(Some(e), 1)));
    }
    o.open("<Events>");
    for (i, n) in names.iter().enumerate() {
        match handlers.get(&i.to_string()).filter(|h| !h.is_empty()) {
            Some(h) => o.line(&format!("<Event name=\"{n}\">{}</Event>", esc(h))),
            None => o.line(&format!("<Event name=\"{n}\"/>")),
        }
    }
    o.close("</Events>");
}

#[derive(Default)]
struct Item<'t> {
    kind: &'static str,
    uuid: Option<String>,
    id: String,
    title: Option<&'t B>,
    nm: String,
    tab: String,
    fmt: Option<&'t B>,
    // ConnectionLine
    from: String,
    to: String,
    deco: bool,
    pts: Vec<(String, String)>,
    line_rec: Option<&'t B>,
    text_middle: bool,
    from_port: String,
    to_port: String,
    segs: Vec<[String; 5]>,
    begin: Option<&'t B>,
    end: Option<&'t B>,
    // the others
    loc: Vec<String>,
    size: Option<&'t B>,
    pic: Option<&'t B>,
    border: Option<&'t B>,
    shape: Option<&'t B>,
    flip: String,
    angle: String,
    explanation: Option<&'t B>,
    group: Option<&'t B>,
    events: Option<&'t B>,
    addr: Option<&'t B>,
    task: Option<&'t B>,
    true_port: String,
    false_port: String,
    process: String,
    cases: Vec<(Option<&'t B>, Option<&'t B>, Option<&'t B>)>,
}

fn num(v: Option<&B>) -> usize {
    s(v).parse().unwrap_or(0)
}
/// JS +x then String(): a number's text.
fn numtext(v: Option<&B>) -> String {
    let t = s(v);
    match t.trim().parse::<f64>() {
        Ok(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", f as i64),
        Ok(f) => format!("{f}"),
        Err(_) => if t.trim().is_empty() { "0".into() } else { "NaN".into() },
    }
}

fn read_item<'t>(kind: &'static str, it: &'t B) -> Item<'t> {
    let itv = Some(it);
    let mut r = Item { kind, ..Default::default() };
    let name = if with_uuid(kind) {
        let head = at(itv, 0);
        r.uuid = Some(s(at(head, 2)));
        at(head, 0)
    } else {
        at(itv, 0)
    };
    r.id = s(at(name, 1));
    r.title = at(name, 2);
    r.nm = s(at(name, 3));
    r.tab = s(at(name, 4));
    if kind == "ConnectionLine" {
        r.from = numtext(at(itv, 2));
        r.deco = s(at(itv, 5)) == "1";
        let b = at(at(itv, 6), 0);
        let n = num(at(b, 2));
        for i in 0..n {
            r.pts.push((s(at(b, 3 + 2 * i)), s(at(b, 4 + 2 * i))));
        }
        r.line_rec = at(b, 3 + 2 * n);
        let t0 = 4 + 2 * n;
        let t = |i: usize| at(b, t0 + i);
        r.text_middle = s(t(0)) == "1";
        r.from_port = s(t(1));
        r.to_port = s(t(2));
        let ns = num(t(3));
        for i in 0..ns {
            r.segs.push([s(t(4 + 5 * i)), s(t(5 + 5 * i)), s(t(6 + 5 * i)), s(t(7 + 5 * i)), s(t(8 + 5 * i))]);
        }
        r.begin = t(4 + 5 * ns);
        r.end = t(5 + 5 * ns);
        r.to = numtext(at(itv, 4));
        r.fmt = at(b, 0);
        return r;
    }
    if kind == "Decoration" {
        let b = at(at(itv, 2), 0);
        r.fmt = at(b, 0);
        r.loc = (2..6).map(|i| s(at(b, i))).collect();
        r.size = at(b, 6);
        r.pic = at(b, 7);
        r.shape = at(b, 9);
        r.flip = s(at(b, 10));
        r.angle = s(at(b, 11));
        return r;
    }
    let wrap = at(at(itv, 2), 0);
    let geo = at(wrap, 0);
    r.fmt = at(geo, 0);
    r.loc = (2..6).map(|i| s(at(geo, i))).collect();
    let np = num(at(geo, 6));
    r.size = at(geo, 7 + 2 * np);
    r.pic = at(geo, 8 + 2 * np);
    r.border = at(geo, 9 + 2 * np);
    match kind {
        "Activity" => {
            r.explanation = at(itv, 3);
            r.group = at(itv, 4);
            r.events = at(itv, 5);
            r.addr = at(itv, 6);
            r.task = at(itv, 7);
        }
        "Condition" => {
            r.true_port = s(at(wrap, 2));
            r.false_port = s(at(wrap, 3));
            r.events = at(itv, 3);
        }
        "SubBusinessProcess" => {
            r.events = at(itv, 3);
            r.process = s(at(itv, 4));
            r.task = at(itv, 5);
        }
        "Switch" => {
            let nc = num(at(itv, 3));
            for c in 0..nc {
                r.cases.push((at(itv, 4 + c), at(wrap, 3 + 2 * c), at(wrap, 4 + 2 * c)));
            }
            r.events = at(itv, 4 + nc);
        }
        _ => {
            if events_of(kind).is_some() {
                r.events = at(itv, 3);
            }
        }
    }
    r
}

fn picture(o: &mut Out, r: &Item, fc: &mut Fc) {
    let c = r.pic.and_then(super::extra::picture_content);
    let Some((xml, file)) = c else {
        o.line("<Picture/>");
        return;
    };
    o.open("<Picture>");
    for x in xml {
        let x = match crate::re!(r">0:([0-9a-f-]{36})<").captures(&x) {
            Some(m) => {
                let id = &m[1];
                let n = if id == "da0c4924-973c-4ef0-9dcf-f1fc3307e5e2" { Some("StdPicture.ChangeListItem".to_string()) } else { fc.names(id) };
                match n {
                    Some(n) => x.replacen(&m[0], &format!(">{}<", esc(&n)), 1),
                    None => x.clone(),
                }
            }
            None => x,
        };
        let x = crate::re!(r"<xr:(\w+)").replacen(&x, 1, format!("<${{1}}{READABLE}")).into_owned();
        o.line(&x.replacen("</xr:", "</", 1));
    }
    o.close("</Picture>");
    if let Some((name, data)) = file {
        fc.pictures.push((format!("Items/{}/{name}", r.nm), data));
    }
}

fn item(o: &mut Out, r: &Item, by_id: &HashMap<String, usize>, items: &[Item], fc: &mut Fc) -> R<()> {
    let f = r.fmt;
    let k = r.kind;
    o.open(&format!("<{k} id=\"{}\"{}>", r.id, r.uuid.as_ref().map(|u| format!(" uuid=\"{u}\"")).unwrap_or_default()));
    o.open("<Properties>");
    o.leaf("Name", &r.nm);
    ml(o, "Title", r.title);
    ml(o, "ToolTip", at(f, 5));
    o.leaf("TabOrder", &r.tab);
    o.leaf("BackColor", &fc.color(at(f, 1)));
    o.leaf("TextColor", &fc.color(at(f, 3)));
    o.leaf("LineColor", &fc.color(at(f, 2)));
    o.leaf("GroupNumber", &s(at(f, 12)));
    o.leaf("ZOrder", &s(at(f, 9)));
    o.leaf("Hyperlink", boolean(at(f, 10)));
    o.leaf("Transparent", boolean(at(f, 11)));
    font_line(o, at(f, 4), fc);
    o.leaf("HorizontalAlign", pick(H_ALIGN, at(f, 6), "horizontal alignment")?);
    o.leaf("VerticalAlign", pick(V_ALIGN, at(f, 7), "vertical alignment")?);
    o.leaf("PictureLocation", pick(PIC_LOC, at(f, 8), "picture location")?);
    if k == "ConnectionLine" {
        o.open("<PivotPoints>");
        for p in &r.pts {
            o.line(&format!("<Point x=\"{}\" y=\"{}\"/>", p.0, p.1));
        }
        o.close("</PivotPoints>");
        if !r.segs.is_empty() {
            o.open("<ManualyMovedSegments>");
            for x in &r.segs {
                o.open(&format!("<Segment index=\"{}\">", x[4]));
                o.line(&format!("<Start x=\"{}\" y=\"{}\"/>", x[0], x[1]));
                o.line(&format!("<End x=\"{}\" y=\"{}\"/>", x[2], x[3]));
                o.close("</Segment>");
            }
            o.close("</ManualyMovedSegments>");
        }
        let a = by_id.get(&r.from).map(|i| items[*i].nm.clone()).unwrap_or_default();
        let b = by_id.get(&r.to).map(|i| items[*i].nm.clone()).unwrap_or_default();
        o.open("<Connect>");
        o.open("<From>");
        o.leaf("Item", &a);
        o.leaf("PortIndex", &r.from_port);
        o.close("</From>");
        o.open("<To>");
        o.leaf("Item", &b);
        o.leaf("PortIndex", &r.to_port);
        o.close("</To>");
        o.close("</Connect>");
        border_line(o, "Line", r.line_rec)?;
        o.leaf("DecorativeLine", if r.deco { "true" } else { "false" });
        o.leaf("TextLocation", if r.text_middle { "Middle" } else { "FirstSegment" });
        o.leaf("BeginArrow", pick(ARROW, r.begin, "arrow")?);
        o.leaf("EndArrow", pick(ARROW, r.end, "arrow")?);
    } else {
        o.line(&format!("<Location top=\"{}\" left=\"{}\" bottom=\"{}\" right=\"{}\"/>", r.loc[1], r.loc[0], r.loc[3], r.loc[2]));
        if k != "Decoration" {
            border_line(o, "Border", r.border)?;
        }
        picture(o, r, fc);
        o.leaf("PictureSize", pick(PIC_SIZE, r.size, "picture size")?);
        match k {
            "Activity" => {
                o.leaf("TaskDescription", &s(r.task));
                o.leaf("Explanation", &s(r.explanation));
                o.leaf("Group", boolean(r.group));
                addressing(o, r.addr, fc)?;
            }
            "Condition" => {
                o.leaf("TruePortIndex", &r.true_port);
                o.leaf("FalsePortIndex", &r.false_port);
            }
            "SubBusinessProcess" => {
                let sp = if crate::re!(r"^0{8}-").is_match(&r.process) { String::new() } else { fc.names(&r.process).unwrap_or_default() };
                o.leaf("Subprocess", &sp);
                o.leaf("TaskDescription", &s(r.task));
            }
            "Switch" => {
                for c in &r.cases {
                    o.open("<Case>");
                    o.leaf("sch:name", &s(c.0));
                    ml(o, "sch:description", c.1);
                    o.leaf("sch:backColor", &fc.color(c.2));
                    o.close("</Case>");
                }
            }
            "Decoration" => {
                o.leaf("Shape", pick(SHAPE, r.shape, "shape")?);
                o.leaf("FlipMode", &r.flip);
                o.line(&format!("<Angle xsi:type=\"xs:decimal\">{}</Angle>", r.angle));
            }
            _ => {}
        }
    }
    o.close("</Properties>");
    if events_of(k).is_some() {
        events(o, k, r.events);
    }
    o.close(&format!("</{k}>"));
    Ok(())
}

fn flowchart_xml(t: &B, fc: &mut Fc) -> R<String> {
    let tv = Some(t);
    let h = at(at(tv, 1), 0);
    let v85 = fc.ctx.fmt == "85" || fc.ctx.fmt == "854";
    let mut o = Out { a: Vec::new(), d: 1 };
    o.line(&format!("<BackColor>{}</BackColor>", fc.color(at(h, 1))));
    o.leaf("GridEnabled", boolean(at(h, 2)));
    o.leaf("DrawGridMode", pick(GRID, at(h, 5), "grid mode")?);
    o.leaf("GridHorizontalStep", &s(at(h, 3)));
    o.leaf("GridVerticalStep", &s(at(h, 4)));
    let hl = list(h).map(|x| x.len()).unwrap_or(0);
    let has_print = hl > 8;
    if has_print {
        o.open("<PrintParameters>");
    } else {
        o.line("<PrintParameters/>");
    }
    let mut i = 7;
    while i + 1 < hl {
        let key = s(at(h, i));
        let nm = PRINT.iter().find(|x| x.0 == key).map(|x| x.1).ok_or_else(|| format!("Flowchart: unknown print parameter {key}"))?;
        let raw = at(at(h, i + 1), 1);
        let v = match nm {
            "BlackAndWhite" => boolean(raw).to_string(),
            "FitPageMode" => pick(FIT, raw, "fit mode")?.to_string(),
            "PageOrientation" => pick(PAGE_ORIENTATION, raw, "page orientation")?.to_string(),
            _ => s(raw),
        };
        if matches!(nm, "Paper" | "Collate" | "PaperSource") {
            o.line(&format!("<{nm} xsi:type=\"xs:decimal\">{}</{nm}>", esc(&v)));
        } else {
            o.leaf(nm, &v);
        }
        i += 2;
    }
    if has_print {
        o.close("</PrintParameters>");
    }
    let tl = list(tv).map(|x| x.as_slice()).unwrap_or(&[]);
    let mut items = Vec::new();
    let mut by_id = HashMap::new();
    let mut i = 3;
    while i + 1 < tl.len() {
        let code = s(tl.get(i));
        let kind = kind_of(&code).ok_or_else(|| format!("Flowchart: unknown item kind {code}"))?;
        let r = read_item(kind, &tl[i + 1]);
        by_id.insert(r.id.clone(), items.len());
        items.push(r);
        i += 2;
    }
    if items.is_empty() {
        o.line("<Items/>");
    } else {
        o.open("<Items>");
        for r in &items {
            item(&mut o, r, &by_id, &items, fc)?;
        }
        o.close("</Items>");
    }
    let version = super::unpack::ext_version(fc.ctx);
    Ok(format!(
        "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>{CRLF}<GraphicalSchema {NS_HEAD}{}{NS} version=\"{version}\">{CRLF}{}{CRLF}</GraphicalSchema>",
        if v85 { NS_PAL } else { "" },
        o.a.join(CRLF)
    ))
}

/// flowchartFiles: Ext/Flowchart.xml and the pictures of its items, by path under the object's folder.
pub fn flowchart_files(ctx: &Ctx, t: &B, desc: &str, base: &str, notes: &mut Vec<String>) -> Vec<(String, super::unpack::File)> {
    use super::unpack::File;
    let task = crate::re!(r"<Task>([^<]+)</Task>").captures(desc).map(|m| m[1].to_string());
    let order = task
        .and_then(|t| ctx.task_addressing.get(&t))
        .map(|v| {
            let mut m = HashMap::new();
            for (i, n) in v.iter().enumerate() {
                m.insert(n.clone(), i);
            }
            m
        })
        .unwrap_or_default();
    let mut fc = Fc { ctx, order, pictures: Vec::new() };
    match flowchart_xml(t, &mut fc) {
        Ok(x) => {
            let mut out = vec![(format!("{base}/Ext/Flowchart.xml"), File::Text(x))];
            for (p, d) in fc.pictures {
                out.push((format!("{base}/Ext/Flowchart/{p}"), File::Bin(d)));
            }
            out
        }
        Err(e) => {
            notes.push(format!("{base}: карта маршрута не разобрана ({e})"));
            Vec::new()
        }
    }
}
