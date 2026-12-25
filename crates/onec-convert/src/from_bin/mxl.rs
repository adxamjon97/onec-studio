//! A spreadsheet template of a binary 1C file (the MOXCEL stream) → `Ext/Template.xml`
//! as the platform exports it. Port of v8-template-xml.js `spreadsheetXml`
//! (charts inside a sheet are not translated yet: such a template is left out with a note).

use crate::to_bin::brace::B;
use std::collections::{BTreeMap, HashMap, HashSet};

const ZERO: &str = "00000000-0000-0000-0000-000000000000";
const STRUCTURE: &str = "4238019d-7e49-4fc9-91db-b6b951d5cf8e";
const ARRAY: &str = "51e7a0d2-530b-11d4-b98a-008048da3034";
const MAP: &str = "3d48feae-a9c6-4c5a-a099-9eb6477630c6";
const VALUE_LIST: &str = "4772b3b4-f4a3-49c0-a1a5-8cb5961511a3";
const VALUE_LIST_ITEM: &str = "1e512aab-1b41-4ef6-9375-f0137be9dd91";
const DETAIL_ROW: &str = "3031edd8-c3df-47b2-98ca-47f628d4ec18";
const NS: &str = "xmlns=\"http://v8.1c.ru/8.2/data/spreadsheet\"";
const NS_TAIL: &str = " xmlns:style=\"http://v8.1c.ru/8.1/data/ui/style\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:v8ui=\"http://v8.1c.ru/8.1/data/ui\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"";
const PAL: &str = " xmlns:pal=\"http://v8.1c.ru/8.1/data/ui/colors/palette\"";
static EMPTY_T: B = B::T(String::new());
const CRLF: &str = "\r\n";

/// The options of the export: the configuration's names and types, its format and compatibility mode.
#[derive(Default, Clone)]
pub struct MxlOpts<'a> {
    /// "83" or "85"
    pub format: String,
    pub names: Option<&'a HashMap<String, String>>,
    pub parent_names: Option<&'a HashMap<String, String>>,
    pub types: Option<&'a HashMap<String, String>>,
    pub compatibility: u32,
    pub pivot_appearance: bool,
    /// the version of the export's XML (2.20, 2.21, 2.22)
    pub version: String,
}

// ------------------------------------------------------------------ brace text (the template's own reader)

/// A base64 value keeps whether its stored text ends with a line break: `"\n"` after the data.
fn parse(text: &str) -> Result<B, String> {
    let t: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    value(&t, &mut i)
}
fn ws(t: &[char], i: &mut usize) {
    while *i < t.len() && matches!(t[*i], ' ' | '\r' | '\n' | '\t') {
        *i += 1;
    }
}
fn starts(t: &[char], at: usize, p: &str) -> bool {
    p.chars().enumerate().all(|(k, c)| t.get(at + k) == Some(&c))
}
fn find(t: &[char], from: usize, c: char) -> Option<usize> {
    t.get(from..)?.iter().position(|x| *x == c).map(|p| p + from)
}
fn value(t: &[char], i: &mut usize) -> Result<B, String> {
    ws(t, i);
    let c = t.get(*i).copied();
    if c == Some('{') {
        if starts(t, *i + 1, "#base64:") {
            let close = find(t, *i, '}').ok_or("MXL: незакрытый base64")?;
            let stored: String = t[*i + 9..close].iter().collect();
            let raw: String = stored.chars().filter(|c| !c.is_whitespace()).collect();
            *i = close + 1;
            let tail = crate::re!(r"[\r\n]\s*$").is_match(&stored);
            return Ok(B::B64(if tail { raw + "\n" } else { raw }));
        }
        if starts(t, *i + 1, "#data:") {
            let shut = find(t, *i, '}').ok_or("MXL: незакрытые данные")?;
            let data: String = t[*i + 7..shut].iter().collect();
            *i = shut + 1;
            return Ok(B::B64(data82_base64(&data)));
        }
        *i += 1;
        let mut list = Vec::new();
        ws(t, i);
        if t.get(*i) == Some(&'}') {
            *i += 1;
            return Ok(B::L(list));
        }
        loop {
            list.push(value(t, i)?);
            ws(t, i);
            let c = t.get(*i).copied();
            *i += 1;
            match c {
                Some(',') => continue,
                Some('}') => return Ok(B::L(list)),
                _ => return Err(format!("MXL: ожидалась запятая или скобка в позиции {}", *i - 1)),
            }
        }
    }
    if c == Some('"') {
        let mut s = String::new();
        *i += 1;
        loop {
            let j = find(t, *i, '"').ok_or("MXL: незакрытая строка")?;
            s.extend(&t[*i..j]);
            *i = j + 1;
            if t.get(*i) == Some(&'"') {
                s.push('"');
                *i += 1;
                continue;
            }
            return Ok(B::S(s));
        }
    }
    if matches!(c, Some(',') | Some('}')) {
        return Ok(B::T(String::new()));
    }
    let k = *i;
    while *i < t.len() && !matches!(t[*i], ',' | '}' | '\r' | '\n') {
        *i += 1;
    }
    let s: String = t[k..*i].iter().collect();
    Ok(B::T(s.trim().to_string()))
}
const B64A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// Port of v8-export.js data82Base64: the 8.2 `#data:` text as standard base64.
fn data82_base64(text: &str) -> String {
    let s: Vec<u8> = text.bytes().filter(|c| c.is_ascii_alphanumeric() || *c == b'+' || *c == b'/').collect();
    let mut bytes = Vec::new();
    for q in s.chunks(4) {
        let mut v: u64 = 0;
        for (k, c) in q.iter().enumerate() {
            let d = B64A.iter().position(|x| x == c).unwrap_or(0) as u64;
            v += d << (6 * k);
        }
        for m in 0..(q.len() * 6 / 8) {
            bytes.push(((v >> (8 * m)) & 255) as u8);
        }
    }
    let mut out = String::new();
    for ch in bytes.chunks(3) {
        let (a, b, c) = (ch[0] as u32, ch.get(1).map(|&x| x as u32), ch.get(2).map(|&x| x as u32));
        let w = (a << 16) | (b.unwrap_or(0) << 8) | c.unwrap_or(0);
        out.push(B64A[(w >> 18 & 63) as usize] as char);
        out.push(B64A[(w >> 12 & 63) as usize] as char);
        out.push(if b.is_none() { '=' } else { B64A[(w >> 6 & 63) as usize] as char });
        out.push(if c.is_none() { '=' } else { B64A[(w & 63) as usize] as char });
    }
    out
}

// ------------------------------------------------------------------ JS value helpers

/// JS `String(v)` of a cell (an absent one empty).
fn st(v: Option<&B>) -> String {
    match v {
        None => String::new(),
        Some(B::T(t)) => t.clone(),
        Some(B::S(s)) => s.clone(),
        Some(B::L(l)) => l.iter().map(|x| st(Some(x))).collect::<Vec<_>>().join(","),
        Some(B::B64(_)) => "[object Object]".into(),
    }
}
/// JS `Number(v)`
fn n(v: Option<&B>) -> f64 {
    match v {
        Some(B::T(t)) => num_of(t),
        Some(B::L(l)) if l.is_empty() => 0.0,
        Some(B::L(l)) if l.len() == 1 => n(l.first()),
        _ => f64::NAN,
    }
}
fn num_of(t: &str) -> f64 {
    let t = t.trim();
    if t.is_empty() {
        return 0.0;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}
fn nz(f: f64) -> bool {
    f != 0.0 && !f.is_nan()
}
fn ni(v: Option<&B>) -> i64 {
    let f = n(v);
    if f.is_nan() {
        0
    } else {
        f as i64
    }
}
/// JS number → text
fn num_s(f: f64) -> String {
    if f.is_nan() {
        "NaN".into()
    } else if f.fract() == 0.0 && f.abs() < 1e21 {
        format!("{}", f as i64)
    } else {
        format!("{f}")
    }
}
fn tok(v: Option<&B>) -> Option<&str> {
    match v {
        Some(B::T(t)) => Some(t),
        _ => None,
    }
}
fn is(v: Option<&B>, s: &str) -> bool {
    tok(v) == Some(s)
}
/// JS truthiness of a cell
fn truthy(v: Option<&B>) -> bool {
    match v {
        None => false,
        Some(B::T(t)) => !t.is_empty(),
        _ => true,
    }
}
fn list(v: Option<&B>) -> Option<&Vec<B>> {
    match v {
        Some(B::L(l)) => Some(l),
        _ => None,
    }
}
fn at(v: Option<&B>, i: usize) -> Option<&B> {
    list(v).and_then(|l| l.get(i))
}
fn low_id(v: Option<&B>) -> String {
    match v {
        Some(B::T(t)) => t.to_lowercase(),
        _ => st(v),
    }
}
fn boolean(v: Option<&B>) -> &'static str {
    if st(v) == "1" {
        "true"
    } else {
        "false"
    }
}

// ------------------------------------------------------------------ xml text

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace("\r\n", "\n")
}
fn esc_attr(s: &str) -> String {
    esc(s).replace('"', "&quot;").replace('\n', "&#xA;").replace('\t', "&#x9;")
}
struct X {
    out: Vec<String>,
    d: usize,
    prefix: String,
    opened: usize,
}
impl X {
    fn new(prefix: &str) -> X {
        X { out: Vec::new(), d: 0, prefix: prefix.into(), opened: usize::MAX }
    }
    fn tag(&self, name: &str) -> String {
        if name.contains(':') {
            name.to_string()
        } else {
            format!("{}{name}", self.prefix)
        }
    }
    fn pad(&self) -> String {
        "\t".repeat(self.d.min(16))
    }
    fn open(&mut self, tag: &str, attrs: &str) -> &mut Self {
        let l = format!("{}<{}{attrs}>", self.pad(), self.tag(tag));
        self.out.push(l);
        self.d += 1;
        self.opened = self.out.len();
        self
    }
    fn close(&mut self, tag: &str) -> &mut Self {
        self.d -= 1;
        if self.opened == self.out.len() {
            let l = self.out.last_mut().unwrap();
            l.pop();
            l.push_str("/>");
        } else {
            let l = format!("{}</{}>", self.pad(), self.tag(tag));
            self.out.push(l);
        }
        self.opened = usize::MAX;
        self
    }
    fn leaf_a(&mut self, tag: &str, v: &str, attrs: &str) -> &mut Self {
        let tag = self.tag(tag);
        let l = if v.is_empty() {
            format!("{}<{tag}{attrs}/>", self.pad())
        } else {
            format!("{}<{tag}{attrs}>{}</{tag}>", self.pad(), esc(v))
        };
        self.out.push(l);
        self
    }
    fn leaf(&mut self, tag: &str, v: &str) -> &mut Self {
        self.leaf_a(tag, v, "")
    }
    fn raw(&mut self, line: &str) -> &mut Self {
        let l = format!("{}{line}", self.pad());
        self.out.push(l);
        self
    }
}

/// base64 in the XML: lines of 64 characters; a full last line also ends with a break
fn wrap64(b: &str, tail: bool) -> String {
    let chunks: Vec<&str> = b.as_bytes().chunks(64).map(|c| std::str::from_utf8(c).unwrap_or("")).collect();
    let mut s = chunks.join(CRLF);
    if !b.is_empty() && b.len().is_multiple_of(64) && tail {
        s.push_str(CRLF);
    }
    s
}
/// the data of a base64 cell and whether its text ends with a break
fn b64_of(v: &B) -> Option<(&str, bool)> {
    match v {
        B::B64(s) => Some(match s.strip_suffix('\n') {
            Some(r) => (r, true),
            None => (s.as_str(), false),
        }),
        _ => None,
    }
}

// ------------------------------------------------------------------ cells

/// {mask, format, [1, control], [value], [details], [detail parameter],
/// [picture parameter], [text], [note text, 1, note], [text flag]}
#[derive(Default)]
struct Parts<'a> {
    control: Option<&'a B>,
    v: Option<&'a B>,
    d: Option<&'a B>,
    dp: Option<&'a B>,
    pp: Option<&'a B>,
    text: Option<&'a B>,
    note: Option<(Option<&'a B>, Option<&'a B>)>,
    tfl: f64,
    tfl_text: Option<&'a B>,
}
fn cell_parts(a: &[B]) -> Parts<'_> {
    let mask = ni(a.first());
    let mut i = 2usize;
    let mut o = Parts::default();
    if mask & 1 != 0 {
        o.control = a.get(i + 1);
        i += 2;
    }
    if mask & 2 != 0 {
        o.v = a.get(i);
        i += 1;
    }
    if mask & 4 != 0 {
        o.d = a.get(i);
        i += 1;
    }
    if mask & 8 != 0 {
        o.dp = a.get(i);
        i += 1;
    }
    if mask & 64 != 0 {
        o.pp = a.get(i);
        i += 1;
    }
    if mask & 16 != 0 {
        o.text = a.get(i);
        i += 1;
    }
    if mask & 32 != 0 {
        o.note = Some((a.get(i), a.get(i + 2)));
        i += 3;
    }
    o.tfl = 0.0;
    if mask & 16 != 0 {
        o.tfl = n(a.get(i));
        i += 1;
    }
    if nz(o.tfl) {
        if let Some(B::L(l)) = a.get(i) {
            o.tfl_text = l.get(1);
        }
    }
    o
}

// ------------------------------------------------------------------ tables

const WEB: &str = "AliceBlue AntiqueWhite Aqua Aquamarine Azure Beige Bisque Black BlanchedAlmond Blue BlueViolet Brown BurlyWood CadetBlue Chartreuse Chocolate Coral CornFlowerBlue CornSilk Cream Crimson Cyan DarkBlue DarkCyan DarkGoldenRod DarkGray DarkGreen DarkKhaki DarkMagenta DarkOliveGreen DarkOrange DarkOrchid DarkRed DarkSalmon DarkSeaGreen DarkSlateBlue DarkSlateGray DarkTurquoise DarkViolet DeepPink DeepSkyBlue DimGray DodgerBlue FireBrick FloralWhite ForestGreen Fuchsia Gainsboro GhostWhite Gold Goldenrod Gray Green GreenYellow HoneyDew HotPink IndianRed Indigo Ivory Khaki Lavender LavenderBlush LawnGreen LemonChiffon LightBlue LightCoral LightCyan LightGoldenRod LightGoldenRodYellow LightGreen LightGray LightPink LightSalmon LightSeaGreen LightSkyBlue LightSlateBlue LightSlateGray LightSteelBlue LightYellow Lime LimeGreen Linen Magenta Maroon MediumAquaMarine MediumBlue MediumGray MediumGreen MediumOrchid MediumPurple MediumSeaGreen MediumSlateBlue MediumSpringGreen MediumTurquoise MediumVioletRed MidnightBlue MintCream MistyRose Moccasin NavajoWhite Navy OldLace Olive Olivedrab Orange OrangeRed Orchid PaleGoldenrod PaleGreen PaleTurquoise PaleVioletRed PapayaWhip PeachPuff Peru Pink Plum PowderBlue Purple Red RosyBrown RoyalBlue SaddleBrown Salmon SandyBrown Seagreen SeaShell Sienna Silver SkyBlue SlateBlue SlateGray Snow SpringGreen SteelBlue Tan Teal Thistle Tomato Turquoise Violet VioletRed Wheat White WhiteSmoke Yellow YellowGreen";
const WIN: &str = "ScrollBar Desktop ActiveTitleBar InactiveTitleBar MenuBar WindowBackground WindowFrame MenuItemText WindowText ActiveTitleBarText ActiveBorder InactiveBorder ApplicationWorkspace Highlight HighlightText ButtonFace ButtonShadow DisabledText ButtonText InactiveTitleBarText ButtonHighlight ButtonDarkShadow ButtonLightShadow ToolTipText ToolTip";
fn web(i: f64) -> Option<&'static str> {
    if i.is_nan() || i < 0.0 {
        return None;
    }
    WEB.split(' ').nth(i as usize)
}
fn win(i: f64) -> Option<&'static str> {
    if i.is_nan() || i < 0.0 {
        return None;
    }
    WIN.split(' ').nth(i as usize)
}
fn style_color(k: &str) -> Option<&'static str> {
    Some(match k {
        "-1" => "FormBackColor",
        "-3" => "FormTextColor",
        "-7" => "ButtonBackColor",
        "-21" => "ButtonTextColor",
        "-10" => "FieldBackColor",
        "-11" => "FieldTextColor",
        "-14" => "FieldSelectionBackColor",
        "-15" => "FieldSelectedTextColor",
        "-13" => "FieldAlternativeBackColor",
        "-23" => "ToolTipBackColor",
        "-24" => "ToolTipTextColor",
        "-16" => "SpecialTextColor",
        "-17" => "NegativeTextColor",
        "-22" => "BorderColor",
        "-25" => "ReportHeaderBackColor",
        "-26" => "ReportGroup1BackColor",
        "-27" => "ReportGroup2BackColor",
        "-28" => "ReportLineColor",
        "-34" => "ButtonBorderColor",
        "-35" => "TableHeaderBackColor",
        "-36" => "TableHeaderTextColor",
        "-37" => "TableFooterBackColor",
        "-38" => "TableFooterTextColor",
        "-44" => "ActivityColor",
        "-46" => "AccentColor",
        "-42" => "NavigationColor",
        "-43" => "AuxiliaryNavigationColor",
        "-47" => "ImportantColor",
        "-2001" => "LinkTextColor",
        _ => return None,
    })
}
fn style_font(k: &str) -> Option<&'static str> {
    Some(match k {
        "-20" => "TextFont",
        "-30" => "SmallTextFont",
        "-31" => "NormalTextFont",
        "-32" => "LargeTextFont",
        "-33" => "ExtraLargeTextFont",
        "-48" => "TitleLevel1",
        "-59" => "TitleLevel2",
        "-50" => "TitleLevel3",
        "-51" => "TitleLevel4",
        "-52" => "TitleLevel5",
        "-53" => "TextLevel1",
        "-54" => "TextLevel2",
        "-55" => "TextLevel3",
        "-56" => "SubtitleLevel1",
        "-57" => "SubtitleLevel2",
        _ => return None,
    })
}
const SYS_FONTS: [&str; 5] = ["DefaultGUIFont", "OEMFixedFont", "ANSIFixedFont", "ANSIVariableFont", "SystemFont"];
const LINE_STYLES: [&str; 7] = ["None", "Solid", "Dotted", "Double", "ThinDashed", "ThickDashed", "LargeDashed"];
const DRAWING_LINE_STYLES: [&str; 7] = ["None", "Solid", "Dashed", "Dotted", "DashDotted", "DashDottedDotted", "Double"];
const DRAWING_LINE: &str = "b7438842-27cc-42a3-846f-2250cd9c1bc3";
fn drawing_type(k: &str) -> Option<&'static str> {
    Some(match k {
        "1" => "Line",
        "2" => "Rectangle",
        "3" => "Text",
        "4" => "Object",
        "5" => "Picture",
        "6" => "Comment",
        "7" => "Ellipse",
        "8" => "Group",
        "10" => "Chart",
        _ => return None,
    })
}
const PICTURE_SIZE: [&str; 8] = ["RealSize", "Stretch", "Proportionally", "Tile", "AutoSize", "RealSizeIgnoreScale", "AutoSizeIgnoreScale", "ByFontSize"];
fn idx<'a>(a: &[&'a str], f: f64) -> Option<&'a str> {
    if f.is_nan() || f < 0.0 || f.fract() != 0.0 {
        return None;
    }
    a.get(f as usize).copied()
}
/// JS `ARRAY[v]` with v a token: only a canonical index
fn idx_t<'a>(a: &[&'a str], v: &str) -> Option<&'a str> {
    let k: usize = v.parse().ok()?;
    if k.to_string() != v {
        return None;
    }
    a.get(k).copied()
}
fn h_align(v: &str) -> Option<&'static str> {
    Some(match v {
        "0" => "Left",
        "2" => "Right",
        "6" => "Center",
        "4" => "Justify",
        "5" => "Auto",
        _ => return None,
    })
}
fn v_align(v: &str) -> Option<&'static str> {
    Some(match v {
        "0" => "Top",
        "8" => "Bottom",
        "16" => "Bottom",
        "24" => "Center",
        _ => return None,
    })
}
const PLACEMENT: [&str; 4] = ["Auto", "Cut", "Block", "Wrap"];
const FILL: [&str; 3] = ["Text", "Parameter", "Template"];
const AREA: [&str; 4] = ["Table", "Rows", "Columns", "Rectangle"];
enum PFmt {
    Map(&'static [(&'static str, &'static str)]),
    Bool,
    N,
    S,
    Plain,
}
/// [XML name, key in the body, value map] in the XML order
const PRINT_ORDER: [(&str, u32, PFmt); 23] = [
    ("pageOrientation", 1, PFmt::Map(&[("1", "Portrait"), ("2", "Landscape")])),
    ("scale", 2, PFmt::Plain),
    ("collate", 3, PFmt::Bool),
    ("copies", 4, PFmt::Plain),
    ("perPage", 5, PFmt::Plain),
    ("topMargin", 6, PFmt::Plain),
    ("leftMargin", 7, PFmt::Plain),
    ("bottomMargin", 8, PFmt::Plain),
    ("rightMargin", 9, PFmt::Plain),
    ("headerSize", 10, PFmt::Plain),
    ("footerSize", 11, PFmt::Plain),
    ("fitToPage", 12, PFmt::Bool),
    ("blackAndWhite", 13, PFmt::Bool),
    ("printerName", 14, PFmt::Plain),
    ("paper", 0, PFmt::N),
    ("paperSource", 15, PFmt::Plain),
    ("pageSize", 0, PFmt::S),
    ("pageWidth", 16, PFmt::Plain),
    ("pageHeight", 17, PFmt::Plain),
    ("printAccuracy", 18, PFmt::Map(&[("0", "Auto"), ("1", "Accurate")])),
    ("duplexType", 19, PFmt::Map(&[("1", "None"), ("2", "FlipPagesLeft"), ("3", "FlipPagesUp"), ("4", "UsePrinterSettings")])),
    ("pagePlacementAlternation", 20, PFmt::Map(&[("0", "Auto"), ("1", "DontUse"), ("2", "MirrorOnLeft"), ("3", "MirrorOnTop")])),
    ("firstPageNumber", 21, PFmt::Plain),
];
/// the XML order of a format's properties; bit → name
const BITS: [&str; 48] = [
    "font", "leftBorder", "topBorder", "rightBorder", "bottomBorder", "borderColor", "height", "width", "horizontalAlignment", "verticalAlignment",
    "textColor", "backColor", "pattern", "patternColor", "textPlacement", "fillType", "protection", "hidden", "textOrientation", "detailsUse",
    "bySelectedColumns", "markNegatives", "containsValue", "valueType", "format", "controlType", "hyperLink", "quickDrag", "autoMarkIncomplete", "markIncomplete",
    "indent", "autoIndent", "editFormat", "columnSizeChange", "mask", "picIndex", "picHorizontalAlignment", "picVerticalAlignment", "pictureSizeMode", "textPosition",
    "autoWidthCalculation", "widthWeightFactor", "leftMargin", "topMargin", "rightMargin", "bottomMargin", "highlightMode", "showEditMode",
];
const FORMAT_ORDER: &[&str] = &[
    "print", "drawingBorder", "drawingHaveLeftBorder", "drawingHaveTopBorder", "drawingHaveRightBorder", "drawingHaveBottomBorder",
    "font", "leftBorder", "topBorder", "rightBorder", "bottomBorder", "border", "height", "borderColor", "width", "autoWidthCalculation", "widthWeightFactor",
    "horizontalAlignment", "verticalAlignment", "textColor", "backColor", "patternColor", "pattern", "textPlacement", "fillType", "protection", "hidden",
    "textOrientation", "detailsUse", "bySelectedColumns", "markNegatives", "containsValue", "valueType", "format", "controlType", "hyperLink", "quickDrag",
    "autoMarkIncomplete", "markIncomplete", "indent", "autoIndent", "editFormat", "columnSizeChange", "mask", "picIndex", "pictureSizeMode",
    "picHorizontalAlignment", "picVerticalAlignment", "textPosition", "leftMargin", "topMargin", "rightMargin", "bottomMargin", "highlightMode", "showEditMode",
];
fn bits_of(flags: Option<&B>) -> Vec<usize> {
    let mut f: u64 = match tok(flags).and_then(|t| t.trim().parse::<u64>().ok()) {
        Some(v) => v,
        None => {
            let x = n(flags);
            if x.is_nan() || x <= 0.0 {
                0
            } else {
                x as u64
            }
        }
    };
    let mut out = Vec::new();
    let mut b = 0;
    while f > 0 && b < 64 {
        if f % 2 == 1 {
            out.push(b);
        }
        f /= 2;
        b += 1;
    }
    out
}

// ------------------------------------------------------------------ Map keys: the platform's hash order

fn map_hash32(hash: i32) -> u32 {
    let mut m = hash as i64 as u64;
    m = (m << 21).wrapping_sub(m).wrapping_sub(1);
    m = (m ^ (m >> 24)).wrapping_mul(265);
    m = (m ^ (m >> 14)).wrapping_mul(21);
    ((m ^ (m >> 28)).wrapping_mul(2147483649) & 0xffff_ffff) as u32
}
fn decimal_map_key(value: &str) -> Option<(String, i32)> {
    let p = crate::re!(r"^([+-]?)(\d*)(?:\.(\d*))?(?:[eE]([+-]?\d+))?$").captures(value)?;
    let int = p.get(2).map_or("", |m| m.as_str());
    let frac = p.get(3).map_or("", |m| m.as_str());
    if int.is_empty() && frac.is_empty() {
        return None;
    }
    let exponent: i64 = p.get(4).map_or(Some(0), |m| m.as_str().parse().ok())?;
    let digits = format!("{int}{frac}");
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        return Some(("0".into(), 0));
    }
    let coefficient = digits.trim_end_matches('0');
    let scale = exponent - frac.len() as i64 + digits.len() as i64 - coefficient.len() as i64;
    let sign = if p.get(1).map_or("", |m| m.as_str()) == "-" { "-" } else { "" };
    let cl = coefficient.len() as i64;
    let end = cl.min(cl + scale);
    let integer = if end > 0 { &coefficient[(end - 32).max(0) as usize..end as usize] } else { "0" };
    let zeros = scale.clamp(0, 32) as usize;
    let mut h: u32 = 0;
    for c in integer.bytes().chain(std::iter::repeat_n(b'0', zeros)) {
        h = h.wrapping_mul(10).wrapping_add((c - b'0') as u32);
    }
    if sign == "-" {
        h = h.wrapping_neg();
    }
    Some((format!("{sign}{coefficient}e{scale}"), h as i32))
}
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}
fn map_hashes(keys: &[&B]) -> Option<Vec<u32>> {
    let mut seen = HashSet::new();
    let mut hashes = Vec::new();
    for key in keys {
        let k = list(Some(key))?;
        let kind = st(k.first());
        let mut value = st(k.get(1));
        let raw: i32 = match kind.as_str() {
            "S" => {
                let mut h: i32 = 0;
                for c in value.encode_utf16() {
                    h = h.wrapping_mul(37).wrapping_add(c as i32);
                }
                h
            }
            "B" if value == "0" || value == "1" => 0x7fff_fffc_i32.wrapping_add(value.parse::<i32>().unwrap()),
            "L" => 0x7fff_fffe,
            "U" => 0x7fff_ffff,
            "D" if value.len() == 14 && value.bytes().all(|c| c.is_ascii_digit()) => {
                let g = |a: usize, b: usize| value[a..b].parse::<i64>().unwrap();
                let (mo, d, h, mi, s) = (g(4, 6), g(6, 8), g(8, 10), g(10, 12), g(12, 14));
                if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || s > 59 {
                    return None;
                }
                let secs = (days_from_civil(g(0, 4), mo, d) - days_from_civil(1, 1, 1)) * 86400 + h * 3600 + mi * 60 + s;
                secs as i32
            }
            "N" => {
                let (v, h) = decimal_map_key(&value)?;
                value = v;
                h
            }
            _ => return None,
        };
        if !seen.insert(format!("{kind}:{value}")) {
            return None;
        }
        hashes.push(map_hash32(raw));
    }
    Some(hashes)
}
/// New buckets and new keys in an existing bucket enter at the head of their lists.
fn map_xml_order(stack: &[usize], hashes: &[u32]) -> Vec<usize> {
    let mut capacity: u32 = 16;
    // buckets in insertion order
    let mut buckets: Vec<(u32, Vec<usize>)> = Vec::new();
    fn ordered(b: &[(u32, Vec<usize>)]) -> Vec<usize> {
        b.iter().rev().flat_map(|(_, g)| g.iter().rev().copied()).collect()
    }
    for (i, &index) in stack.iter().enumerate() {
        if i as u32 == capacity {
            let previous = ordered(&buckets);
            capacity *= 2;
            let mut g: Vec<(u32, Vec<usize>)> = Vec::new();
            for ix in previous {
                let b = hashes[ix] & (capacity - 1);
                match g.iter_mut().find(|(k, _)| *k == b) {
                    Some((_, v)) => v.push(ix),
                    None => g.push((b, vec![ix])),
                }
            }
            g.reverse();
            buckets = g;
        }
        let b = hashes[index] & (capacity - 1);
        match buckets.iter_mut().find(|(k, _)| *k == b) {
            Some((_, v)) => v.push(index),
            None => buckets.push((b, vec![index])),
        }
    }
    ordered(&buckets)
}
fn map_pairs<'a>(pairs: Vec<&'a B>, notes: &mut Vec<String>) -> Vec<&'a B> {
    if pairs.len() < 2 {
        return pairs;
    }
    let keys: Vec<&B> = pairs.iter().map(|p| at(Some(p), 0).unwrap_or(p)).collect();
    match map_hashes(&keys) {
        None => {
            let m = "порядок пар Map с повторяющимися или неподдерживаемыми ключами не воспроизводится".to_string();
            if !notes.contains(&m) {
                notes.push(m);
            }
            pairs.into_iter().rev().collect()
        }
        Some(h) => {
            let order: Vec<usize> = (0..pairs.len()).collect();
            map_xml_order(&order, &h).into_iter().map(|i| pairs[i]).collect()
        }
    }
}

// ------------------------------------------------------------------ decoder

struct Group {
    rec: B,
    set: i64,
}
struct Row {
    index: i64,
    format: i64,
    cells: Vec<(i64, B)>,
}
#[derive(Default)]
struct Doc {
    lang: B,
    default_format: Option<B>,
    lines: Vec<Option<B>>,
    headers: HashMap<&'static str, B>,
    template_mode: Option<B>,
    step_direction: String,
    rows: Vec<Row>,
    columns: B,
    height: f64,
    extra_columns: Vec<B>,
    row_columns: BTreeMap<i64, i64>,
    drawings: Vec<B>,
    vg: Vec<Group>,
    hg: Vec<Group>,
    vertical_breaks: Vec<B>,
    horizontal_breaks: Vec<B>,
    merges: B,
    row_merges: B,
    column_merges: B,
    names: B,
    properties: B,
    print_area: Option<B>,
    repeat: [f64; 4],
    repeat_columns_id: Option<B>,
    sources: Vec<(B, B)>,
    group_colors: Vec<Option<B>>,
    formats: Vec<B>,
    fonts: Vec<B>,
    number_formats: Vec<B>,
    types: Vec<B>,
    controls: Vec<B>,
    colors: Vec<B>,
    pictures: Vec<B>,
    save_view: bool,
    read_only: String,
    view: Option<B>,
    embedded_tables: Vec<(usize, B)>,
    color_styles: HashMap<String, B>,
    masks: Vec<B>,
    fixed_background: String,
    base: Option<Box<Doc>>,
    tail: Vec<B>,
}
fn read_doc(r: &B) -> Result<Doc, String> {
    let r = match r {
        B::L(l) if is(l.first(), "8") && is(l.get(1), "1") => l,
        _ => return Err("MXL: неизвестный заголовок".into()),
    };
    let ver = n(r.get(2));
    let mut p = 3usize;
    let next = |p: &mut usize| -> Result<B, String> {
        let v = r.get(*p).cloned().ok_or("MXL: тело короче ожидаемого")?;
        *p += 1;
        Ok(v)
    };
    let num = |p: &mut usize| -> Result<f64, String> { Ok(n(Some(&next(p)?))) };
    let mut doc = Doc { lang: next(&mut p)?, default_format: Some(next(&mut p)?), ..Default::default() };
    let line_rec = next(&mut p)?;
    if let B::L(l) = &line_rec {
        let mut k = 1;
        while k < l.len() {
            doc.lines.push(l.get(k + 1).cloned());
            k += 3;
        }
    }
    if num(&mut p)? == 1.0 {
        next(&mut p)?;
    }
    for h in ["leftHeader", "leftFooter", "centerHeader", "centerFooter", "rightHeader", "rightFooter"] {
        doc.headers.insert(h, next(&mut p)?);
    }
    doc.template_mode = Some(next(&mut p)?);
    doc.step_direction = st(Some(&next(&mut p)?));
    let nrows = num(&mut p)? as i64;
    for _ in 0..nrows.max(0) {
        let index = num(&mut p)? as i64;
        let format = num(&mut p)? as i64;
        let nc = num(&mut p)? as i64;
        let mut cells = Vec::new();
        for _ in 0..nc.max(0) {
            let col = num(&mut p)? as i64;
            cells.push((col, next(&mut p)?));
        }
        doc.rows.push(Row { index, format, cells });
    }
    doc.columns = next(&mut p)?;
    doc.height = num(&mut p)?;
    let nextra = num(&mut p)? as i64;
    for _ in 0..nextra.max(0) {
        doc.extra_columns.push(next(&mut p)?);
    }
    let nrg = num(&mut p)? as i64;
    for _ in 0..nrg.max(0) {
        let rr = num(&mut p)? as i64;
        let v = num(&mut p)? as i64;
        doc.row_columns.insert(rr, v);
    }
    num(&mut p)?; // the last drawing's id
    let nd = num(&mut p)? as i64;
    for _ in 0..nd.max(0) {
        doc.drawings.push(next(&mut p)?);
    }
    let groups = |p: &mut usize| -> Result<Vec<Group>, String> {
        let n = num(p)? as i64;
        let mut out = Vec::new();
        for _ in 0..n.max(0) {
            let rec = next(p)?;
            let set = num(p)? as i64;
            out.push(Group { rec, set });
        }
        Ok(out)
    };
    doc.vg = groups(&mut p)?;
    doc.hg = groups(&mut p)?;
    let table = |p: &mut usize| -> Result<Vec<B>, String> {
        let n = num(p)? as i64;
        let mut out = Vec::new();
        for _ in 0..n.max(0) {
            out.push(next(p)?);
        }
        Ok(out)
    };
    doc.vertical_breaks = table(&mut p)?;
    doc.horizontal_breaks = table(&mut p)?;
    doc.merges = next(&mut p)?;
    doc.row_merges = next(&mut p)?;
    doc.column_merges = next(&mut p)?;
    doc.names = next(&mut p)?;
    next(&mut p)?; // the print settings' name
    doc.properties = next(&mut p)?;
    doc.print_area = Some(next(&mut p)?);
    doc.repeat = [num(&mut p)?, num(&mut p)?, num(&mut p)?, num(&mut p)?];
    if num(&mut p)? == 1.0 {
        doc.repeat_columns_id = Some(next(&mut p)?);
    }
    let ns = num(&mut p)? as i64;
    for _ in 0..ns.max(0) {
        let a = next(&mut p)?;
        let b = next(&mut p)?;
        doc.sources.push((a, b));
    }
    for _ in 0..4 {
        doc.group_colors.push(Some(next(&mut p)?));
    }
    doc.formats = table(&mut p)?;
    doc.fonts = table(&mut p)?;
    doc.number_formats = table(&mut p)?;
    doc.types = table(&mut p)?;
    doc.controls = table(&mut p)?;
    doc.colors = table(&mut p)?;
    doc.pictures = table(&mut p)?;
    // a sheet of versions 0 and 1 ends after its pictures: the view not saved, not read only
    if ver < 2.0 {
        doc.save_view = num(&mut p)? == 1.0;
        doc.read_only = if p < r.len() { st(Some(&next(&mut p)?)) } else { "0".into() };
        doc.fixed_background = "0".into();
        doc.tail = r[p.min(r.len())..].to_vec();
        return Ok(doc);
    }
    doc.save_view = num(&mut p)? == 1.0;
    if doc.save_view {
        doc.read_only = st(Some(&next(&mut p)?));
        doc.view = Some(next(&mut p)?);
    }
    let embedded = num(&mut p)?;
    if embedded.is_nan() || embedded < 0.0 || embedded.fract() != 0.0 || embedded as usize > r.len() - p {
        return Err("MXL: число встроенных таблиц".into());
    }
    for k in 0..embedded as usize {
        let has = next(&mut p)?;
        if is(Some(&has), "1") {
            doc.embedded_tables.push((k, next(&mut p)?));
        } else if !is(Some(&has), "0") {
            return Err("MXL: неизвестная запись встроенной таблицы".into());
        }
    }
    next(&mut p)?; // the saved view's name
    if !doc.save_view {
        doc.read_only = st(Some(&next(&mut p)?));
        doc.view = Some(next(&mut p)?);
    }
    let ov = next(&mut p)?;
    if let B::L(l) = &ov {
        let mut k = 1;
        while k + 1 < l.len() {
            doc.color_styles.insert(st(l.get(k)), l[k + 1].clone());
            k += 2;
        }
    }
    doc.masks = if p < r.len() { table(&mut p)? } else { Vec::new() };
    doc.fixed_background = if p < r.len() { st(Some(&next(&mut p)?)) } else { "0".into() };
    if p < r.len() && num(&mut p)? == 1.0 {
        doc.base = Some(Box::new(read_doc(&next(&mut p)?)?));
    }
    doc.tail = r[p.min(r.len())..].to_vec();
    Ok(doc)
}

// ------------------------------------------------------------------ the sheet

#[derive(Clone)]
struct FmtEntry {
    rec: Option<B>,
    kind: Option<&'static str>,
    bin: Option<i64>,
}
enum Color {
    Text(String),
    Ns(&'static str, String),
}
enum PVal {
    Text(String, String),
    Table(&'static str, usize),
}

struct Sheet<'a, 'o> {
    x: &'a mut X,
    doc: &'a Doc,
    opts: &'a MxlOpts<'o>,
    notes: &'a mut Vec<String>,
    fmt_map: HashMap<String, usize>,
    fmt_list: Vec<FmtEntry>,
    legacy_layout: bool,
    by_index: HashMap<i64, usize>,
    chart: bool,
}

fn names_get<'o>(opts: &MxlOpts<'o>, id: &str) -> Option<&'o String> {
    opts.names.and_then(|m| m.get(id))
}

impl<'a, 'o> Sheet<'a, 'o> {
    fn fmt(&mut self, i: Option<&B>, kind: Option<&'static str>) -> usize {
        let f = n(i);
        if !nz(f) {
            return 0;
        }
        let i = f as i64;
        let key = format!("{i}:{}", kind.unwrap_or(""));
        if let Some(&k) = self.fmt_map.get(&key) {
            return k;
        }
        let k = self.fmt_list.len() + 1;
        self.fmt_map.insert(key, k);
        let rec = if i >= 1 { self.doc.formats.get((i - 1) as usize).cloned() } else { None };
        self.fmt_list.push(FmtEntry { rec, kind, bin: Some(i) });
        k
    }
    fn localized(&mut self, tag: &str, v: Option<&B>) {
        let v = list(v).map(|l| l.as_slice()).unwrap_or(&[]);
        let cnt = n(v.get(1));
        let mut items: Vec<&B> = Vec::new();
        let mut j = 0usize;
        while (j as f64) < cnt {
            if let Some(it) = v.get(2 + j) {
                if tag != "tl" || !st(at(Some(it), 1)).is_empty() {
                    items.push(it);
                }
            } else if tag != "tl" {
                items.push(&EMPTY_T);
            }
            j += 1;
        }
        if items.is_empty() && nz(cnt) {
            self.x.leaf(tag, "");
            return;
        }
        self.x.open(tag, "");
        for it in items {
            self.x.open("v8:item", "").leaf("v8:lang", &st(at(Some(it), 0))).leaf("v8:content", &st(at(Some(it), 1))).close("v8:item");
        }
        self.x.close(tag);
    }
    fn value(&mut self, tag: &str, v: Option<&B>) {
        let t = st(at(v, 0));
        let v1 = at(v, 1);
        match t.as_str() {
            "S" => {
                self.x.leaf_a(tag, &st(v1), " xsi:type=\"xs:string\"");
            }
            "N" => {
                self.x.leaf_a(tag, &st(v1), " xsi:type=\"xs:decimal\"");
            }
            "B" => {
                self.x.leaf_a(tag, if is(v1, "1") { "true" } else { "false" }, " xsi:type=\"xs:boolean\"");
            }
            "D" => {
                let d: Vec<char> = st(v1).chars().collect();
                let s = |a: usize, b: usize| d.get(a.min(d.len())..b.min(d.len())).map(|x| x.iter().collect::<String>()).unwrap_or_default();
                let text = format!("{}-{}-{}T{}:{}:{}", s(0, 4), s(4, 6), s(6, 8), s(8, 10), s(10, 12), s(12, 14));
                self.x.leaf_a(tag, &text, " xsi:type=\"xs:dateTime\"");
            }
            "U" => {
                self.x.leaf_a(tag, "", " xsi:nil=\"true\"");
            }
            "L" => {
                self.x.leaf_a(tag, "", " xsi:type=\"v8:Null\"");
            }
            "#" if is(v1, MAP) && list(at(v, 2)).is_some() => {
                self.x.open(tag, " xsi:type=\"v8:Map\"");
                let pairs: Vec<&B> = list(at(v, 2)).unwrap().iter().skip(1).collect();
                let pairs = map_pairs(pairs, self.notes);
                for pair in pairs {
                    self.x.open("v8:pair", "");
                    self.value("v8:Key", at(Some(pair), 0));
                    self.value("v8:Value", at(Some(pair), 1));
                    self.x.close("v8:pair");
                }
                self.x.close(tag);
            }
            "#" if is(v1, VALUE_LIST) && self.value_list(tag, at(v, 2)) => {}
            "#" if (is(v1, STRUCTURE) || is(v1, ARRAY)) && list(at(v, 2)).is_some() => {
                let structure = is(v1, STRUCTURE);
                self.x.open(tag, &format!(" xsi:type=\"v8:{}\"", if structure { "Structure" } else { "Array" }));
                for entry in list(at(v, 2)).unwrap().iter().skip(1) {
                    if structure {
                        let name = st(at(at(Some(entry), 0), 1));
                        self.x.open("v8:Property", &format!(" name=\"{}\"", esc_attr(&name)));
                        self.value("v8:Value", at(Some(entry), 1));
                        self.x.close("v8:Property");
                    } else {
                        self.value("v8:Value", Some(entry));
                    }
                }
                self.x.close(tag);
            }
            _ => {
                self.notes.push(format!("значение {t}"));
                self.x.leaf_a(tag, "", " xsi:nil=\"true\"");
            }
        }
    }
    fn value_list(&mut self, tag: &str, l: Option<&B>) -> bool {
        let Some(l) = list(l) else { return false };
        if !is(l.first(), "6") || !is(l.get(1), VALUE_LIST_ITEM) || list(l.get(4)).is_none() || list(l.get(5)).is_none() {
            return false;
        }
        let entries: Vec<&B> = list(l.get(4)).unwrap().iter().skip(1).collect();
        if entries.iter().any(|row| !is(at(Some(row), 0), VALUE_LIST_ITEM) || list(at(Some(row), 1)).is_none()) {
            return false;
        }
        self.x.open(tag, " xsi:type=\"v8:ValueListType\"");
        self.type_xml("v8:valueType", l.get(5));
        self.x.leaf_a("v8:lastId", &st(l.get(7)), " xsi:type=\"xs:decimal\"");
        for row in entries {
            let item = at(Some(row), 1);
            if !is(at(item, 1), "0") || list(at(item, 3)).is_none() || !is(at(at(item, 3), 1), "0") {
                self.notes.push("пометка или картинка элемента списка значений".into());
            }
            self.x.open("v8:item", "");
            self.value("v8:value", at(item, 2));
            self.x.leaf("v8:presentation", &st(at(item, 0)));
            self.x.leaf_a("v8:id", &st(at(item, 4)), " xsi:type=\"xs:decimal\"");
            self.x.close("v8:item");
        }
        self.x.close(tag);
        true
    }
    /// the fill type a binary format sets (0 text, 1 parameter, 2 template)
    fn fill_of(&self, i: Option<&B>) -> Option<f64> {
        let f = n(i);
        if !nz(f) || f < 1.0 {
            return None;
        }
        let a = list(self.doc.formats.get(f as usize - 1))?;
        let fill = BITS.iter().position(|b| *b == "fillType")?;
        let at = bits_of(a.first()).iter().position(|b| *b == fill)?;
        Some(n(a.get(1 + at)))
    }
    fn cell(&mut self, a: &B) {
        let a = list(Some(a)).map(|l| l.as_slice()).unwrap_or(&[]);
        let f = self.fmt(a.get(1), None);
        self.x.leaf("f", &f.to_string());
        let o = cell_parts(a);
        if truthy(o.text) {
            if nz(o.tfl) {
                self.localized("tfl", o.tfl_text.filter(|t| truthy(Some(t))).or(o.text));
            } else if self.fill_of(a.get(1)) == Some(1.0) {
                let t = list(o.text).map(|l| l.as_slice()).unwrap_or(&[]);
                let cnt = ni(t.get(1)).max(0) as usize;
                let parameter = t.iter().skip(2).take(cnt).find(|it| st(at(Some(it), 0)).is_empty());
                self.x.leaf("parameter", &parameter.map(|p| st(at(Some(p), 1))).unwrap_or_default());
            } else {
                self.localized("tl", o.text);
            }
        }
        if truthy(o.v) {
            self.value("v", o.v);
        }
        if !st(o.dp).is_empty() {
            self.x.leaf("detailParameter", &st(o.dp));
        }
        if truthy(o.pp) {
            self.x.leaf("pictureParameter", &st(o.pp));
        }
        if truthy(o.d) && !is(at(o.d, 1), DETAIL_ROW) {
            self.value("d", o.d);
        }
        if let Some((nt, nd)) = o.note {
            if nz(n(at(nt, 1))) {
                if let Some(nd) = nd {
                    self.drawing(nd, "note", nt, None);
                }
            }
        }
        if let Some(c) = o.control {
            let b = b64_of(c).map(|(s, _)| s).unwrap_or("");
            let t = self.x.tag("control");
            let line = format!("<{t} xsi:type=\"xs:base64Binary\">{}</{t}>", wrap64(b, true));
            self.x.raw(&line);
        }
        if truthy(o.d) && is(at(o.d, 1), DETAIL_ROW) {
            self.x.leaf("r", &st(at(at(o.d, 2), 0)));
        }
    }
    fn drawing(&mut self, a: &B, tag: &str, note_text: Option<&B>, z_order: Option<usize>) {
        let al = list(Some(a)).map(|l| l.as_slice()).unwrap_or(&[]);
        let kind = st(al.get(1));
        let mut ty = drawing_type(&kind).map(String::from).unwrap_or_else(|| format!("Unknown{kind}"));
        if kind == "10" && st(al.get(11)) == "e5fdc112-5c84-4a16-9728-72b85692b6e2" {
            ty = "GanttChart".into();
        } else if kind == "10" && st(al.get(11)) == "984981b1-622d-4ebc-94f7-885f0cdfb59a" {
            ty = "Dendrogram".into();
        }
        if self.legacy_layout && tag == "note" && ty == "Comment" {
            ty = "Text".into();
        }
        self.x.open(tag, "");
        self.x.leaf("drawingType", &ty);
        self.x.leaf("id", &st(al.get(10)));
        let f = self.fmt(at(al.first(), 1), Some("drawing"));
        self.x.leaf("formatIndex", &f.to_string());
        let c0 = list(al.first()).map(|l| l.as_slice()).unwrap_or(&[]);
        let o = cell_parts(c0);
        if let Some(nt) = note_text {
            self.localized("text", Some(nt));
        } else if truthy(o.text) {
            let t = list(o.text).map(|l| l.as_slice()).unwrap_or(&[]);
            if n(al.get(1)) != 10.0 && n(t.get(1)) == 1.0 && st(at(t.get(2), 0)).is_empty() && !nz(o.tfl) {
                self.x.leaf("parameter", &st(at(t.get(2), 1)));
            } else {
                self.localized(if nz(o.tfl) { "tfl" } else { "text" }, o.text);
            }
        }
        if truthy(o.v) {
            self.value("value", o.v);
        }
        if !st(o.dp).is_empty() {
            self.x.leaf("detailParameter", &st(o.dp));
        }
        if truthy(o.d) && !is(at(o.d, 1), DETAIL_ROW) {
            self.value("detailValue", o.d);
        }
        for (t, i) in [("beginRow", 3), ("beginRowOffset", 5), ("endRow", 7), ("endRowOffset", 9), ("beginColumn", 2), ("beginColumnOffset", 4), ("endColumn", 6), ("endColumnOffset", 8)] {
            self.x.leaf(t, &st(al.get(i)));
        }
        self.x.leaf("autoSize", boolean(al.last()));
        let ps = if n(al.get(1)) == 5.0 { idx(&PICTURE_SIZE, n(al.get(12))).unwrap_or("") } else { "Stretch" };
        self.x.leaf("pictureSize", ps);
        if self.legacy_layout || tag == "drawing" {
            let z = if self.legacy_layout { "0".to_string() } else { z_order.map(|z| z.to_string()).unwrap_or_default() };
            self.x.leaf("zOrder", &z);
        }
        if n(al.get(1)) == 5.0 {
            self.x.leaf("pictureIndex", &st(al.get(11)));
        }
        if ty == "Group" {
            let cnt = ni(al.get(11)).max(0) as usize;
            let kids: Vec<B> = al.iter().skip(12).take(cnt).cloned().collect();
            for child in &kids {
                self.drawing(child, "nestedDrawing", None, None);
            }
        }
        // a chart, a Gantt chart or a dendrogram: the chart's settings
        if n(al.get(1)) == 10.0 && list(al.get(12)).is_some() {
            let a11 = st(al.get(11));
            let gantt = (a11 == "e5fdc112-5c84-4a16-9728-72b85692b6e2").then(|| at(al.get(12), 0)).flatten();
            let dendrogram = (a11 == "984981b1-622d-4ebc-94f7-885f0cdfb59a").then(|| at(al.get(12), 0)).flatten();
            let wrapped = gantt.or(dendrogram);
            let chart = match wrapped {
                Some(w) if list(at(Some(w), 1)).is_some() => at(at(Some(w), 1), 2),
                _ => at(al.get(12), 1),
            };
            let empty = HashMap::new();
            let lang = list(Some(&self.doc.lang));
            let copts = crate::from_bin::chart::ChartOpts {
                names: Some(self.opts.names.unwrap_or(&empty)),
                compatibility: self.opts.compatibility,
                spreadsheet_compatibility: self.opts.compatibility,
                format: self.opts.format.clone(),
                version: self.opts.version.clone(),
                tag: self.x.tag("object"),
                prefix: format!("d{}p1", self.x.d + 1),
                default_language: st(lang.and_then(|l| l.get(1))),
                linked_spreadsheet_source: self.doc.sources.iter().any(|(k, _)| st(Some(k)) == st(al.get(10))),
                native_spreadsheet_chart: false,
            };
            match chart.map(|c| crate::from_bin::chart::chart_settings_xml(c, self.x.d, gantt, dendrogram, &copts)) {
                Some(Ok(Some(lines))) => self.x.out.extend(lines),
                Some(Err(e)) => {
                    self.notes.push(e);
                    self.chart = true;
                }
                _ => self.notes.push("диаграмма в табличном документе не записана".into()),
            }
        }
        self.x.close(tag);
    }
    fn area(&mut self, tag: &str, a: Option<&B>) {
        let ty = idx(&AREA, n(at(a, 0))).unwrap_or("");
        self.x.open(tag, "").leaf("type", ty).leaf("beginRow", &st(at(a, 2))).leaf("endRow", &st(at(a, 4))).leaf("beginColumn", &st(at(a, 1))).leaf("endColumn", &st(at(a, 3)));
        let c = at(a, 5);
        if truthy(c) && !is(c, ZERO) {
            self.x.leaf("columnsID", &low_id(c));
        }
        self.x.close(tag);
    }
    fn color(&self, i: Option<&B>) -> Color {
        let key = num_s(n(i));
        let Some(c) = self.doc.color_styles.get(&key).or_else(|| {
            let f = n(i);
            if f.is_nan() || f < 0.0 {
                None
            } else {
                self.doc.colors.get(f as usize)
            }
        }) else {
            return Color::Text(String::new());
        };
        let kind = n(at(Some(c), 1));
        let v = list(at(Some(c), 2)).map(|l| l.as_slice()).unwrap_or(&[]);
        if kind == 0.0 {
            let bgr = n(v.first());
            let bgr = if bgr.is_nan() { 0 } else { bgr as i64 as i32 };
            return Color::Text(format!("#{:02X}{:02X}{:02X}", bgr & 255, (bgr >> 8) & 255, (bgr >> 16) & 255));
        }
        if kind == 1.0 {
            return Color::Ns("http://v8.1c.ru/8.1/data/ui/colors/windows", win(n(v.first())).unwrap_or("undefined").into());
        }
        if kind == 2.0 {
            return Color::Ns("http://v8.1c.ru/8.1/data/ui/colors/web", web(n(v.first()) - 1.0).unwrap_or("undefined").into());
        }
        if kind == 3.0 {
            if v.len() > 1 {
                let id = st(v.get(1));
                return Color::Text(match names_get(self.opts, &id) {
                    Some(nm) => format!("style:{}", strip_prefix_any(nm, "StyleItem")),
                    None => format!("0:{id}"),
                });
            }
            let k = st(v.first());
            return Color::Text(format!("style:{}", style_color(&k).map(String::from).unwrap_or(k)));
        }
        if kind == 4.0 {
            if self.opts.format == "83" {
                return Color::Text("auto".into());
            }
            if self.opts.format == "85" && v.len() == 1 && (is(at(Some(c), 0), "3") || is(at(Some(c), 0), "4") && is(at(Some(c), 3), "4")) {
                return Color::Text("auto".into());
            }
            return Color::Text(color_text(c, self.opts).unwrap_or_else(|| "auto".into()));
        }
        Color::Text(String::new())
    }
    fn type_xml(&mut self, tag: &str, t: Option<&B>) {
        self.x.open(tag, "");
        let t = list(t).map(|l| l.as_slice()).unwrap_or(&[]);
        let (mut qs, mut qn, mut qd) = (None, None, None);
        for e in t.iter().skip(1) {
            let c = st(at(Some(e), 0));
            match c.as_str() {
                "S" => {
                    self.x.leaf("v8:Type", "xs:string");
                    qs = Some(e);
                }
                "N" => {
                    self.x.leaf("v8:Type", "xs:decimal");
                    qn = Some(e);
                }
                "D" => {
                    self.x.leaf("v8:Type", "xs:dateTime");
                    qd = Some(e);
                }
                "B" => {
                    self.x.leaf("v8:Type", "xs:boolean");
                }
                "L" => {
                    self.x.leaf("v8:Type", "v8:Null");
                }
                "T" => {
                    self.x.leaf("v8:Type", "v8:Type");
                }
                "#" => {
                    let id = st(at(Some(e), 1));
                    let tn = self.opts.types.and_then(|m| m.get(&id)).filter(|n| !n.starts_with("DefinedType."));
                    if tn.is_none() && id == VALUE_LIST {
                        self.x.leaf("v8:Type", "v8:ValueListType");
                    } else if let Some(tn) = tn {
                        let px = format!("d{}p1", self.x.d + 1);
                        self.x.leaf_a("v8:Type", &format!("{px}:{tn}"), &format!(" xmlns:{px}=\"http://v8.1c.ru/8.1/data/enterprise/current-config\""));
                    } else {
                        self.x.leaf("v8:TypeId", &id);
                    }
                }
                _ => self.notes.push(format!("тип {c}")),
            }
        }
        let or0 = |v: Option<&B>| if truthy(v) { st(v) } else { "0".into() };
        if let Some(q) = qn {
            let sign = if is(at(Some(q), 3), "1") { "Nonnegative" } else { "Any" };
            self.x.open("v8:NumberQualifiers", "").leaf("v8:Digits", &or0(at(Some(q), 1))).leaf("v8:FractionDigits", &or0(at(Some(q), 2))).leaf("v8:AllowedSign", sign).close("v8:NumberQualifiers");
        }
        if let Some(q) = qs {
            let ql = list(Some(q)).map_or(0, |l| l.len());
            let al = if ql > 2 && is(at(Some(q), 2), "0") { "Fixed" } else { "Variable" };
            self.x.open("v8:StringQualifiers", "").leaf("v8:Length", &or0(at(Some(q), 1))).leaf("v8:AllowedLength", al).close("v8:StringQualifiers");
        }
        if let Some(q) = qd {
            let f = match st(at(Some(q), 1)).as_str() {
                "D" => "Date",
                "T" => "Time",
                _ => "DateTime",
            };
            self.x.open("v8:DateQualifiers", "").leaf("v8:DateFractions", f).close("v8:DateQualifiers");
        }
        self.x.close(tag);
    }
    fn pictures(&mut self) {
        let pics = self.doc.pictures.clone();
        for (i, pic) in pics.iter().enumerate() {
            self.x.open("picture", "").leaf("index", &i.to_string());
            let t = self.x.tag("picture");
            let line = picture_xml(&t, pic, self.opts);
            self.x.raw(&line);
            self.x.close("picture");
        }
    }
}

fn strip_prefix_any(name: &str, word: &str) -> String {
    // JS: replace(/^StyleItem./, '') (any character after the word)
    if let Some(rest) = name.strip_prefix(word) {
        let mut c = rest.chars();
        if c.next().is_some() {
            return c.as_str().to_string();
        }
    }
    name.to_string()
}

fn palette_color(i: f64) -> Option<&'static str> {
    (i.fract() == 0.0).then_some(match i as i64 {
        0 => "FirstBrand",
        1 => "SecondBrand",
        2 => "Red",
        3 => "Orange",
        4 => "Yellow",
        5 => "Green",
        6 => "LightBlue",
        7 => "Blue",
        8 => "Violet",
        9 => "Purple",
        10 => "Pink",
        15 => "Gray",
        _ => return None,
    })
}
/// A colour cell as a form writes it: #RRGGBB, web:Name, win:Name, style:Name; None for an automatic one.
fn color_text(c: &B, opts: &MxlOpts) -> Option<String> {
    let cl = list(Some(c))?;
    if cl.len() < 3 {
        return None;
    }
    let v = list(cl.get(2))?;
    let kind = n(cl.get(1));
    if kind == 0.0 {
        let bgr = n(v.first());
        let bgr = if bgr.is_nan() { 0 } else { bgr as i64 as i32 };
        return Some(format!("#{:02X}{:02X}{:02X}", bgr & 255, (bgr >> 8) & 255, (bgr >> 16) & 255));
    }
    if kind == 1.0 {
        return win(n(v.first())).map(|w| format!("win:{w}"));
    }
    if kind == 2.0 {
        return web(n(v.first()) - 1.0).map(|w| format!("web:{w}"));
    }
    if kind == 3.0 {
        if v.len() > 1 {
            let id = st(v.get(1));
            return Some(match names_get(opts, &id) {
                Some(nm) => format!("style:{}", strip_prefix_any(nm, "StyleItem")),
                None => format!("0:{id}"),
            });
        }
        let k = st(v.first());
        if let Some(s) = style_color(&k) {
            return Some(format!("style:{s}"));
        }
        return Some(if crate::re!(r"^-?\d+$").is_match(&k) { k } else { format!("style:{k}") });
    }
    if kind == 4.0 {
        if v.len() > 1 {
            let id = st(v.get(1));
            let pn = names_get(opts, &id);
            if let Some(p) = pn.filter(|p| p.starts_with("PaletteColor.")) {
                return Some(format!("pal:{}", &p[13..]));
            }
            return crate::re!(r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$").is_match(&id).then(|| format!("#@0:{id}"));
        }
        let i = n(v.first());
        if i > 0.0 || is(cl.get(3), "5") {
            return palette_color(i).map(|p| format!("pal:{p}"));
        }
    }
    None
}

const MORE_PICTURES: [(&str, &str); 1] = [("f3c1376a-d2ee-46c4-9e44-aa2f7dae31c4", "Chart")];
/// a picture {4, kind, ref, url, tx, ty, transparent, [data], 0, ""}: kind 1 a library picture, 2 a url, 3 data
fn picture_xml(tag: &str, pic: &B, opts: &MxlOpts) -> String {
    let p = list(Some(pic)).map(|l| l.as_slice()).unwrap_or(&[]);
    let kind = n(p.get(1));
    let mut attrs = String::new();
    if n(p.get(4)) == -1.0 && is(p.get(6), "0") && kind != 0.0 {
        attrs.push_str(" t=\"false\"");
    }
    if kind == 1.0 {
        let id = list(p.get(2)).and_then(|r| r.last()).map(|x| st(Some(x))).unwrap_or_default();
        let pv = crate::from_bin::form::element::picture_value(Some(pic), "Picture", false);
        let pref = pv.as_ref().and_then(|v| v.r#ref.clone());
        let name = match pref.as_deref().and_then(|r| r.strip_prefix("StdPicture.")) {
            Some(n) => Some(n.to_string()),
            None => MORE_PICTURES.iter().find(|(k, _)| *k == id).map(|(_, v)| v.to_string()).or_else(|| {
                if opts.parent_names.is_some_and(|m| m.contains_key(&id)) {
                    return None;
                }
                names_get(opts, &id).filter(|n| !n.is_empty()).map(|n| n.strip_prefix("CommonPicture.").unwrap_or(n).to_string())
            }),
        };
        let r = match name {
            Some(n) => format!("v8ui:{n}"),
            None => match pref.filter(|r| r.starts_with("0:")) {
                Some(r) => r,
                None => format!("v8ui:{id}"),
            },
        };
        attrs.push_str(&format!(" ref=\"{}\"", esc_attr(&r)));
    }
    if kind == 2.0 {
        attrs.push_str(&format!(" url=\"{}\"", esc_attr(&st(p.get(3)))));
    }
    if n(p.get(4)) != -1.0 {
        attrs.push_str(&format!(" tx=\"{}\" ty=\"{}\"", st(p.get(4)), st(p.get(5))));
    }
    fn find(v: &B) -> Option<(&str, bool)> {
        match v {
            B::B64(_) => b64_of(v),
            B::L(l) => l.iter().find_map(find),
            _ => None,
        }
    }
    let b = if kind == 3.0 { p.get(7).and_then(find) } else { None };
    match b {
        Some((data, tail)) => format!("<{tag}{attrs}>{}</{tag}>", wrap64(data, tail)),
        None => format!("<{tag}{attrs}/>"),
    }
}

fn font_attrs(f: &B, opts: &MxlOpts, legacy: bool, compatibility: u32) -> String {
    let fl = list(Some(f)).map(|l| l.as_slice()).unwrap_or(&[]);
    let kind = n(fl.get(1));
    let half = |v: Option<&B>| num_s(n(v) / 10.0);
    if kind == 0.0 {
        let mut face = String::new();
        let mut at_ = 0usize;
        for (k, x) in fl.iter().enumerate().skip(3) {
            if let B::S(s) = x {
                face = s.clone();
                at_ = k;
                break;
            }
        }
        let scale = fl.get(at_ + 2).map(|v| st(Some(v))).unwrap_or_else(|| "100".into());
        let bold = if n(fl.get(7)) >= 600.0 { "true" } else { "false" };
        return format!(
            " faceName=\"{}\" height=\"{}\" bold=\"{bold}\" italic=\"{}\" underline=\"{}\" strikeout=\"{}\" kind=\"Absolute\"{}",
            esc_attr(&face),
            half(fl.get(3)),
            boolean(fl.get(8)),
            boolean(fl.get(9)),
            boolean(fl.get(10)),
            if legacy && scale == "100" { String::new() } else { format!(" scale=\"{scale}\"") }
        );
    }
    let flags = ni(fl.get(2));
    let mut at2 = 3usize;
    let mut out = String::new();
    let mut ns = "";
    if kind == 1.0 || kind == 2.0 {
        let r = list(fl.get(at2)).map(|l| l.as_slice()).unwrap_or(&[]);
        at2 += 1;
        let id = r.last().map(|x| st(Some(x))).unwrap_or_default();
        if kind == 1.0 {
            ns = " xmlns:sys=\"http://v8.1c.ru/8.1/data/ui/fonts/system\"";
            let name = idx_t(&SYS_FONTS, &id).map(String::from).unwrap_or_else(|| id.clone());
            out.push_str(&format!(" ref=\"sys:{name}\""));
        } else if r.len() == 1 && style_font(&id).is_none() {
            out.push_str(&format!(" ref=\"{}\"", esc_attr(&id)));
        } else {
            let name = if r.len() > 1 {
                names_get(opts, &id).map(|n| strip_prefix_any(n, "StyleItem")).unwrap_or_else(|| id.clone())
            } else {
                style_font(&id).unwrap_or("").to_string()
            };
            out.push_str(&format!(" ref=\"style:{}\"", esc_attr(&name)));
        }
    }
    let mut fields: HashMap<&str, Option<B>> = HashMap::new();
    for (name, bit) in [("height", 2), ("bold", 4), ("italic", 8), ("underline", 16), ("strikeout", 32)] {
        if flags & bit != 0 {
            fields.insert(name, fl.get(at2).cloned());
            at2 += 1;
        }
    }
    if is(fl.first(), "6") && flags & 64 != 0 {
        at2 += 1;
    }
    if flags & 1 != 0 {
        fields.insert("faceName", fl.get(at2).cloned());
        at2 += 1;
    }
    let has = |k: &str| fields.get(k).is_some_and(|v| v.is_some());
    if has("faceName") {
        out.push_str(&format!(" faceName=\"{}\"", esc_attr(&st(fields["faceName"].as_ref()))));
    }
    if has("height") {
        out.push_str(&format!(" height=\"{}\"", half(fields["height"].as_ref())));
    }
    if has("bold") {
        out.push_str(&format!(" bold=\"{}\"", if n(fields["bold"].as_ref()) >= 600.0 { "true" } else { "false" }));
    }
    for k in ["italic", "underline", "strikeout"] {
        if has(k) {
            out.push_str(&format!(" {k}=\"{}\"", boolean(fields[k].as_ref())));
        }
    }
    let kn = idx(&["Absolute", "WindowsFont", "StyleItem", "AutoFont"], kind).map(String::from).unwrap_or_else(|| num_s(kind));
    out.push_str(&format!(" kind=\"{kn}\""));
    let so = fl.get(at2 + 1);
    let omit = is(so, "100") && compatibility > 0 && compatibility < 80307;
    if flags & 512 != 0 && !omit {
        out.push_str(&format!(" scale=\"{}\"", st(so)));
    }
    format!("{ns}{out}")
}

fn emit_sheet(x: &mut X, doc: &Doc, opts: &MxlOpts, notes: &mut Vec<String>) -> Result<(), String> {
    let compat = opts.compatibility;
    let legacy = compat > 0 && compat < 80300;
    let legacy_layout = compat > 0 && compat <= 80308;
    let legacy_rows = compat > 0 && compat < 80314;
    let mut by_index = HashMap::new();
    let mut last_row: i64 = -1;
    for (k, row) in doc.rows.iter().enumerate() {
        by_index.insert(row.index, k);
        last_row = last_row.max(row.index);
    }
    let mut s = Sheet { x, doc, opts, notes, fmt_map: HashMap::new(), fmt_list: Vec::new(), legacy_layout, by_index, chart: false };
    // languages
    let l = list(Some(&doc.lang)).map(|l| l.as_slice()).unwrap_or(&[]);
    let default_language = st(l.first()) == "#" && st(l.get(1)).is_empty() && (n(l.get(3)) == 0.0 || n(l.get(3)) == 1.0 && st(l.get(4)) == "#");
    let show_default = s.x.prefix.is_empty() && !opts.pivot_appearance && !is(l.get(2), "0");
    if !default_language || show_default {
        s.x.open("languageSettings", "");
        s.x.leaf("currentLanguage", &st(l.first()));
        s.x.leaf("defaultLanguage", &st(l.get(1)));
        let cnt = ni(l.get(3)).max(0) as usize;
        for k in 0..cnt {
            s.x.open("languageInfo", "").leaf("id", &st(l.get(4 + 3 * k))).leaf("code", &st(l.get(5 + 3 * k))).leaf("description", &st(l.get(6 + 3 * k))).close("languageInfo");
        }
        s.x.close("languageSettings");
    }
    // column sets
    let mut column_sets: Vec<&B> = vec![&doc.columns];
    column_sets.extend(doc.extra_columns.iter());
    for c in column_sets {
        let cl = list(Some(c)).map(|l| l.as_slice()).unwrap_or(&[]);
        s.x.open("columns", "");
        if !is(cl.get(2), ZERO) {
            s.x.leaf("id", &low_id(cl.get(2)));
        }
        if nz(n(cl.get(1))) {
            let f = s.fmt(cl.get(1), None);
            s.x.leaf("formatIndex", &f.to_string());
        }
        s.x.leaf("size", &st(cl.first()));
        let cnt = ni(cl.get(3)).max(0) as usize;
        for j in 0..cnt {
            let f = s.fmt(cl.get(5 + 2 * j), None);
            s.x.open("columnsItem", "").leaf("index", &st(cl.get(4 + 2 * j))).open("column", "").leaf("formatIndex", &f.to_string()).close("column").close("columnsItem");
        }
        s.x.close("columns");
    }
    // rows: a run of equal rows without cells is one item index..indexTo
    let key_of = |by: &HashMap<i64, usize>, i: i64| -> Option<String> {
        let row = by.get(&i).map(|&k| &doc.rows[k]);
        if row.is_some_and(|r| !r.cells.is_empty()) {
            return None;
        }
        Some(format!("{}|{}", row.map_or(0, |r| r.format), doc.row_columns.get(&i).map(|v| v.to_string()).unwrap_or_default()))
    };
    for &r2 in doc.row_columns.keys() {
        last_row = last_row.max(r2);
    }
    if last_row < 0 && !legacy_rows {
        last_row = 0;
    }
    let mut previous_empty_formatted = false;
    let mut ri: i64 = 0;
    while ri <= last_row {
        let row = s.by_index.get(&ri).map(|&k| &doc.rows[k]);
        if legacy_rows && row.is_none() && !doc.row_columns.contains_key(&ri) {
            ri += 1;
            continue;
        }
        if let Some(r) = row {
            if r.cells.is_empty() {
                previous_empty_formatted = r.format != 0;
            }
        }
        let key = key_of(&s.by_index, ri);
        let mut to = ri;
        if key.is_some() && (!legacy_rows || row.is_some() || !previous_empty_formatted) {
            while to < last_row && key_of(&s.by_index, to + 1) == key {
                to += 1;
            }
        }
        let empty = Row { index: ri, format: 0, cells: Vec::new() };
        let r = row.unwrap_or(&empty);
        // row
        s.x.open("rowsItem", "").leaf("index", &r.index.to_string());
        if to != r.index {
            s.x.leaf("indexTo", &to.to_string());
        }
        s.x.open("row", "");
        if let Some(&set) = doc.row_columns.get(&r.index) {
            let id = doc.extra_columns.get(set.max(0) as usize).and_then(|c| at(Some(c), 2));
            s.x.leaf("columnsID", &low_id(id));
        }
        if r.format != 0 {
            let f = s.fmt(Some(&B::T(r.format.to_string())), None);
            s.x.leaf("formatIndex", &f.to_string());
        }
        if r.cells.is_empty() {
            s.x.leaf("empty", "true");
        }
        let mut col = 0i64;
        for (c, cell) in &r.cells {
            s.x.open("c", "");
            if *c != col {
                s.x.leaf("i", &c.to_string());
            }
            col = c + 1;
            s.x.open("c", "");
            s.cell(cell);
            s.x.close("c");
            s.x.close("c");
        }
        s.x.close("row").close("rowsItem");
        ri = to + 1;
    }
    // drawings
    for (index, a) in doc.drawings.iter().enumerate() {
        s.drawing(a, "drawing", None, Some(index + 1));
    }
    if legacy {
        s.pictures();
    }
    // the default format: a new one goes before the formats of the headers and footers
    let mut def_found = 0usize;
    if let Some(def) = doc.default_format.as_ref().filter(|d| truthy(Some(d))) {
        let mut bin = 0i64;
        for (k, f) in s.fmt_list.iter().enumerate() {
            if f.kind.is_none() && f.bin.is_some_and(|b| b > bin) && f.rec.as_ref() == Some(def) {
                def_found = k + 1;
                bin = f.bin.unwrap();
            }
        }
        if def_found == 0 && nz(n(at(Some(def), 0))) {
            s.fmt_list.push(FmtEntry { rec: Some(def.clone()), kind: None, bin: None });
            def_found = s.fmt_list.len();
        }
    }
    for h in ["leftHeader", "centerHeader", "rightHeader", "leftFooter", "centerFooter", "rightFooter"] {
        let Some(c) = doc.headers.get(h) else { continue };
        if !truthy(Some(c)) || (is(at(Some(c), 0), "0") && is(at(Some(c), 1), "0")) {
            continue;
        }
        s.x.open(h, "");
        s.cell(c);
        s.x.close(h);
    }
    if doc.fixed_background == "1" {
        s.x.leaf("fixedBackground", "true");
    }
    if nz(n(doc.template_mode.as_ref())) {
        s.x.leaf("templateMode", "true");
    }
    if doc.step_direction != "2" {
        let v = match doc.step_direction.as_str() {
            "1" => "ByRows".to_string(),
            "3" => "WithoutMove".to_string(),
            o => o.to_string(),
        };
        s.x.leaf("stepDirection", &v);
    }
    if def_found != 0 {
        s.x.leaf("defaultFormatIndex", &def_found.to_string());
    }
    if nz(doc.height) {
        s.x.leaf("height", &num_s(doc.height));
    }
    // consecutive groups with the same bounds, level and title keep the first record's state
    let vertical: Vec<&Group> = doc
        .vg
        .iter()
        .enumerate()
        .filter(|(i, g)| {
            if *i == 0 {
                return true;
            }
            let (a, b) = (list(Some(&g.rec)), list(Some(&doc.vg[i - 1].rec)));
            let (a, b) = (a.map(|l| l.as_slice()).unwrap_or(&[]), b.map(|l| l.as_slice()).unwrap_or(&[]));
            a.first() != b.first() || a.get(1) != b.get(1) || a.get(2) != b.get(2) || a.get(5) != b.get(5) || a.get(3) != b.get(3)
        })
        .map(|(_, g)| g)
        .collect();
    if !vertical.is_empty() {
        let m = vertical.iter().map(|g| n(at(Some(&g.rec), 2))).fold(f64::NEG_INFINITY, f64::max);
        s.x.leaf("vgLevels", &num_s(1.0 + m));
    }
    s.x.leaf("vgRows", &num_s(doc.height));
    for b in &doc.vertical_breaks {
        s.x.open("verticalPageBreak", "").leaf("position", &st(Some(b))).close("verticalPageBreak");
    }
    for b in &doc.horizontal_breaks {
        s.x.open("horizontalPageBreak", "").leaf("position", &st(Some(b))).close("horizontalPageBreak");
    }
    let group_xml = |s: &mut Sheet, tag: &str, g: &Group| {
        let a = Some(&g.rec);
        s.x.open(tag, "");
        if tag == "hg" {
            if let Some(c) = doc.extra_columns.get(g.set.max(0) as usize).filter(|_| g.set >= 0) {
                s.x.leaf("columnsID", &low_id(at(Some(c), 2)));
            }
        }
        s.x.leaf("b", &st(at(a, 0)));
        if at(a, 1) != at(a, 0) {
            s.x.leaf("e", &st(at(a, 1)));
        }
        if nz(n(at(at(a, 3), 1))) {
            s.localized("t", at(a, 3));
        }
        if is(at(a, 4), "1") {
            s.x.leaf("o", "false");
        }
        if nz(n(at(a, 5))) {
            s.x.leaf("g", idx(&["Auto", "Begin", "End"], n(at(a, 5))).unwrap_or(""));
        }
        s.x.close(tag);
    };
    for g in &vertical {
        group_xml(&mut s, "vg", g);
    }
    for g in &doc.hg {
        group_xml(&mut s, "hg", g);
    }
    // merges
    let merge_xml = |s: &mut Sheet, tag: &str, m: &[B]| {
        s.x.open(tag, "").leaf("r", &st(m.get(1))).leaf("c", &st(m.first()));
        let h = n(m.get(3)) - n(m.get(1));
        let w = n(m.get(2)) - n(m.first());
        if nz(h) {
            s.x.leaf("h", &num_s(h));
        }
        if nz(w) {
            s.x.leaf("w", &num_s(w));
        }
        if truthy(m.get(5)) && !is(m.get(5), ZERO) {
            s.x.leaf("columnsID", &low_id(m.get(5)));
        }
        s.x.close(tag);
    };
    let items = |v: &B| -> Vec<Vec<B>> { list(Some(v)).map(|l| l.iter().skip(1).map(|m| list(Some(m)).cloned().unwrap_or_default()).collect()).unwrap_or_default() };
    let merges = items(&doc.merges);
    let mut merged: Vec<((String, String, String), Vec<B>)> = Vec::new();
    for m in &merges {
        if !is(m.get(4), "0") {
            continue;
        }
        let key = (st(m.first()), st(m.get(1)), if truthy(m.get(5)) { st(m.get(5)) } else { ZERO.into() });
        match merged.iter_mut().find(|(k, _)| *k == key) {
            None => merged.push((key, m.clone())),
            Some((_, b)) => {
                if n(m.get(2)) > n(b.get(2)) {
                    b[2] = m[2].clone();
                }
                if n(m.get(3)) > n(b.get(3)) {
                    b[3] = m[3].clone();
                }
            }
        }
    }
    let mut merged: Vec<Vec<B>> = merged.into_iter().map(|(_, m)| m).collect();
    merged.sort_by(|a, b| {
        let d = n(a.get(1)) - n(b.get(1));
        let d = if d != 0.0 && !d.is_nan() { d } else { n(a.first()) - n(b.first()) };
        d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
    });
    for m in &merged {
        merge_xml(&mut s, "merge", m);
    }
    for m in items(&doc.column_merges) {
        merge_xml(&mut s, "merge", &m);
    }
    for m in items(&doc.row_merges) {
        merge_xml(&mut s, "merge", &m);
    }
    for (kind, tag) in [("2", "verticalUnmerge"), ("1", "horizontalUnmerge")] {
        let mut seen: Vec<Vec<B>> = Vec::new();
        let mut ms: Vec<(usize, &Vec<B>)> = merges.iter().filter(|m| is(m.get(4), kind)).enumerate().collect();
        ms.sort_by(|(i, p), (j, q)| {
            let d = n(p.get(1)) - n(q.get(1));
            let d = if d != 0.0 && !d.is_nan() { d } else { n(p.first()) - n(q.first()) };
            let d = if d != 0.0 && !d.is_nan() { d } else { *i as f64 - *j as f64 };
            d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
        });
        for (_, m) in ms {
            if seen.contains(m) {
                continue;
            }
            seen.push(m.clone());
            merge_xml(&mut s, tag, m);
        }
    }
    // names
    let nm = list(Some(&doc.names)).map(|l| l.as_slice()).unwrap_or(&[]);
    let cnt = ni(nm.first()).max(0) as usize;
    for k in 0..cnt {
        let name = st(nm.get(1 + 2 * k));
        let rec = nm.get(2 + 2 * k);
        if n(at(rec, 0)) == 1.0 {
            let embedded = is(at(rec, 2), "1") && at(rec, 3).is_some();
            let ty = s.x.tag(if embedded { "NamedItemEmbeddedTable" } else { "NamedItemCells" });
            s.x.open("namedItem", &format!(" xsi:type=\"{ty}\"")).leaf("name", &name);
            s.area("area", at(rec, 1));
            if embedded {
                s.x.leaf("embeddedTableID", &st(at(rec, 3)));
            }
            s.x.close("namedItem");
        } else {
            let ty = s.x.tag("NamedItemDrawing");
            s.x.open("namedItem", &format!(" xsi:type=\"{ty}\"")).leaf("name", &name).leaf("drawingID", &st(at(rec, 1))).close("namedItem");
        }
    }
    // print settings: written unless they are the six default margins
    let props = at(Some(&doc.properties), 0);
    let pcount = if props.is_some() { n(at(props, 1)) } else { 0.0 };
    let mut pmap: HashMap<String, &B> = HashMap::new();
    let mut k = 0usize;
    while (k as f64) < pcount {
        if let (Some(key), Some(v)) = (at(props, 2 + 2 * k), at(props, 3 + 2 * k)) {
            pmap.insert(st(Some(key)), v);
        }
        k += 1;
    }
    let is_default = pcount == 6.0 && (6..=11).all(|key| pmap.get(&key.to_string()).is_some_and(|v| st(at(Some(v), 1)) == "1000"));
    if nz(pcount) && !is_default {
        s.x.open("printSettings", "");
        for (name, key, f) in PRINT_ORDER.iter() {
            let Some(v) = pmap.get(&key.to_string()) else { continue };
            let t = st(at(Some(v), 0));
            if matches!(f, PFmt::N) && t != "N" || matches!(f, PFmt::S) && t != "S" {
                continue;
            }
            let Some(v1) = at(Some(v), 1) else { continue };
            if *name == "firstPageNumber" && st(Some(v1)) == "1" {
                continue;
            }
            let mut val = st(Some(v1));
            match f {
                PFmt::Bool => val = if val == "1" { "true".into() } else { "false".into() },
                PFmt::Map(m) => {
                    if let Some((_, x)) = m.iter().find(|(k, _)| *k == val) {
                        val = x.to_string();
                    }
                }
                _ => {}
            }
            s.x.leaf(name, &val);
        }
        s.x.close("printSettings");
    }
    if let Some(pa) = doc.print_area.as_ref().filter(|p| truthy(Some(p))) {
        let pl = list(Some(pa)).map(|l| l.as_slice()).unwrap_or(&[]);
        if !is(pl.first(), "0") || (1..=4).any(|j| !is(pl.get(j), "-1")) {
            s.area("printArea", Some(pa));
        }
    }
    let rp = doc.repeat;
    if nz(rp[0]) || nz(rp[1]) {
        s.x.open("repeatRows", "").leaf("type", "Rows").leaf("beginRow", &num_s(rp[0])).leaf("endRow", &num_s(rp[1])).leaf("beginColumn", "0").leaf("endColumn", "0").close("repeatRows");
    }
    if nz(rp[2]) || nz(rp[3]) {
        s.x.open("repeatColumns", "").leaf("type", "Columns").leaf("beginRow", "0").leaf("endRow", "0").leaf("beginColumn", &num_s(rp[2])).leaf("endColumn", &num_s(rp[3]));
        if let Some(id) = doc.repeat_columns_id.as_ref().filter(|i| truthy(Some(i)) && !is(Some(i), ZERO)) {
            s.x.leaf("columnsID", &low_id(Some(id)));
        }
        s.x.close("repeatColumns");
    }
    for (id, area) in &doc.sources {
        s.x.open("drawingDataSource", "").leaf("drawingID", &st(Some(id)));
        s.area("area", Some(area));
        s.x.close("drawingDataSource");
    }
    for (j, tag) in ["groupsBackColor", "groupsColor", "headersBackColor", "headersColor"].iter().enumerate() {
        let Some(gi) = doc.group_colors.get(j).and_then(|g| g.as_ref()) else { continue };
        match s.color(Some(gi)) {
            Color::Text(c) => {
                if c.is_empty() || c == if j % 2 == 0 { "style:FormBackColor" } else { "style:FormTextColor" } {
                    continue;
                }
                s.x.leaf(tag, &c);
            }
            Color::Ns(ns, name) => {
                s.x.leaf_a(tag, &format!("d2p1:{name}"), &format!(" xmlns:d2p1=\"{ns}\""));
            }
        }
    }
    if doc.save_view {
        s.x.leaf("saveViewSettings", "true");
    }
    const DEFAULT_VIEW: [&str; 29] = ["3", "0", "0", "100", "1", "1", "0", "1", "1", "0", "0", "0", "0", "0", "0", "0", "0", "0", "0", "0", "0", "", "0", "0", "0", "0", "0", "0", "0"];
    let vw = doc.view.as_ref();
    let has_view = if is(at(vw, 0), "3") {
        list(vw).unwrap().iter().enumerate().any(|(i, v)| DEFAULT_VIEW.get(i).is_none_or(|d| st(Some(v)) != *d))
    } else {
        doc.save_view
    };
    if has_view {
        if let Some(B::L(v)) = vw {
            s.x.open("viewSettings", "").leaf("currentColumn", &st(v.get(1))).leaf("currentRow", &st(v.get(2))).leaf("scale", &st(v.get(3)));
            for (j, nm2) in ["showGrid", "showHeaders", "showNames", "showGroups", "showGroupsText", "showPageBreaks", "blackAndWhite"].iter().enumerate() {
                s.x.leaf(nm2, boolean(v.get(4 + j)));
            }
            if nz(n(v.get(11))) {
                s.x.leaf("fixedColumn", &st(v.get(11)));
            }
            if nz(n(v.get(12))) {
                s.x.leaf("fixedRow", &st(v.get(12)));
            }
            for (j, nm2) in ["fixationPointColumn", "fixationPointRow", "topFixationPointColumn", "topFixationPointRow", "screenBeginPointColumn", "screenBeginPointRow"].iter().enumerate() {
                s.x.leaf(nm2, &st(v.get(13 + j)));
            }
            s.x.leaf("showNamedRowsAndColumns", boolean(v.get(19))).leaf("showNamedRowsAndColumnsText", boolean(v.get(20))).leaf("currentLanguage", &st(v.get(21))).leaf("showComments", boolean(v.get(22)));
            let sc = ni(v.get(23)).max(0) as usize;
            for si in 0..sc {
                s.area("selection", v.get(24 + si));
            }
            s.x.close("viewSettings");
        }
    }
    for (id, value) in &doc.embedded_tables {
        emit_pivot_table(&mut s, *id, value)?;
    }
    // formats, then the lines and fonts they use
    let mut line_map: HashMap<i64, usize> = HashMap::new();
    let mut line_list: Vec<Option<B>> = Vec::new();
    let mut font_map: HashMap<i64, usize> = HashMap::new();
    let mut font_list: Vec<Option<B>> = Vec::new();
    let mut fx: Vec<Vec<(String, PVal)>> = Vec::new();
    let fmt_list = s.fmt_list.clone();
    for f in &fmt_list {
        let a = f.rec.as_ref().and_then(|r| list(Some(r))).map(|l| l.as_slice()).unwrap_or(&[]);
        let bits = bits_of(a.first());
        let mut vals: Vec<(String, B)> = Vec::new();
        for (j, b) in bits.iter().enumerate() {
            let name = BITS.get(*b).map(|x| x.to_string()).unwrap_or_else(|| format!("bit{b}"));
            let v = a.get(1 + j).cloned().unwrap_or(B::T(String::new()));
            match vals.iter_mut().find(|(k, _)| *k == name) {
                Some(e) => e.1 = v,
                None => vals.push((name, v)),
            }
        }
        let get = |vals: &Vec<(String, B)>, k: &str| vals.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        let del = |vals: &mut Vec<(String, B)>, k: &str| vals.retain(|(n, _)| n != k);
        let mut props: Vec<(String, PVal)> = Vec::new();
        let mut line_ref = |i: &B| -> String {
            let k = n(Some(i));
            let k = if k.is_nan() { -1 } else { k as i64 };
            let at = *line_map.entry(k).or_insert_with(|| {
                line_list.push(if k >= 0 { doc.lines.get(k as usize).cloned().flatten() } else { None });
                line_list.len() - 1
            });
            at.to_string()
        };
        let put = |props: &mut Vec<(String, PVal)>, name: &str, v: String, attrs: String| props.push((name.to_string(), PVal::Text(v, attrs)));
        if f.kind == Some("drawing") {
            if let Some(lb) = get(&vals, "leftBorder") {
                let r = line_ref(&lb);
                put(&mut props, "drawingBorder", r, String::new());
                del(&mut vals, "leftBorder");
            }
            if let Some(rb) = get(&vals, "rightBorder") {
                let m = n(Some(&rb));
                for (j, side) in ["Left", "Top", "Right", "Bottom"].iter().enumerate() {
                    let bit = (m / 2f64.powi(j as i32)).floor() % 2.0;
                    put(&mut props, &format!("drawingHave{side}Border"), if nz(bit) { "true".into() } else { "false".into() }, String::new());
                }
                del(&mut vals, "rightBorder");
            }
            if let Some(bb) = get(&vals, "bottomBorder") {
                put(&mut props, "print", if is(Some(&bb), "0") { "true".into() } else { "false".into() }, String::new());
                del(&mut vals, "bottomBorder");
            }
            del(&mut vals, "topBorder");
        }
        if let Some(fv) = get(&vals, "font") {
            let k = n(Some(&fv));
            let k = if k.is_nan() { -1 } else { k as i64 };
            let r = *font_map.entry(k).or_insert_with(|| {
                font_list.push(if k >= 0 { doc.fonts.get(k as usize).cloned() } else { None });
                font_list.len() - 1
            });
            put(&mut props, "font", r.to_string(), String::new());
        }
        let sides = ["leftBorder", "topBorder", "rightBorder", "bottomBorder"];
        let lb = get(&vals, "leftBorder");
        if let Some(l) = lb.as_ref().filter(|_| sides.iter().all(|sd| get(&vals, sd) == lb)) {
            let r = line_ref(l);
            put(&mut props, "border", r, String::new());
        } else {
            for sd in sides {
                if let Some(v) = get(&vals, sd) {
                    let r = line_ref(&v);
                    put(&mut props, sd, r, String::new());
                }
            }
        }
        for (name, v) in vals.iter() {
            if name == "font" || sides.contains(&name.as_str()) {
                continue;
            }
            let vs = st(Some(v));
            let nv = n(Some(v));
            if name.ends_with("Color") {
                match s.color(Some(v)) {
                    Color::Ns(ns, nm) => put(&mut props, name, format!("d3p1:{nm}"), format!(" xmlns:d3p1=\"{ns}\"")),
                    Color::Text(c) => put(&mut props, name, c, String::new()),
                }
                continue;
            }
            let out: String = match name.as_str() {
                "horizontalAlignment" | "picHorizontalAlignment" => h_align(&vs).map(String::from).unwrap_or(vs),
                "verticalAlignment" | "picVerticalAlignment" => v_align(&vs).map(String::from).unwrap_or(vs),
                "textPlacement" => idx_t(&PLACEMENT, &vs).map(String::from).unwrap_or_else(|| if nv == 255.0 { "Auto".into() } else { vs }),
                "fillType" => idx_t(&FILL, &vs).map(String::from).unwrap_or_else(|| if nv == 4.0 || nv == 255.0 { "Text".into() } else { vs }),
                "protection" => if vs == "0" { "true" } else { "false" }.into(),
                "hidden" | "containsValue" | "hyperLink" | "bySelectedColumns" | "markNegatives" | "quickDrag" | "autoMarkIncomplete" | "markIncomplete" | "autoWidthCalculation" => boolean(Some(v)).into(),
                "detailsUse" => idx(&["Cell", "Row", "WithoutProcessing"], nv).unwrap_or("").into(),
                "columnSizeChange" => idx(&["Normal", "QuickChange"], nv).map(String::from).unwrap_or(vs),
                "pictureSizeMode" => idx(&PICTURE_SIZE, nv).unwrap_or("").into(),
                "textPosition" => idx(&["Left", "Right", "Top", "Bottom", "OnTop", "Auto"], nv).map(String::from).unwrap_or(vs),
                "showEditMode" => idx(&["Auto", "AsInputField", "Regular"], nv).map(String::from).unwrap_or(vs),
                "highlightMode" => idx(&["Auto", "Cell", "Row", "DontHighlight"], nv).map(String::from).unwrap_or(vs),
                "pattern" => {
                    if nv == 0.0 {
                        "Solid".into()
                    } else if nv < 0.0 || nv == 255.0 {
                        "WithoutPattern".into()
                    } else {
                        format!("Pattern{vs}")
                    }
                }
                "format" | "editFormat" | "mask" | "valueType" | "controlType" => {
                    let t: &'static str = match name.as_str() {
                        "format" => "format",
                        "editFormat" => "editFormat",
                        "mask" => "mask",
                        "valueType" => "valueType",
                        _ => "controlType",
                    };
                    props.push((name.clone(), PVal::Table(t, if nv.is_nan() || nv < 0.0 { usize::MAX } else { nv as usize })));
                    continue;
                }
                _ => vs,
            };
            put(&mut props, name, out, String::new());
        }
        let pos = |n: &str| FORMAT_ORDER.iter().position(|x| *x == n).map_or(-1, |p| p as i64);
        props.sort_by_key(|(n, _)| pos(n));
        fx.push(props);
    }
    for l in &line_list {
        let lb = l.as_ref();
        let drawing_line = is(at(lb, 6), DRAWING_LINE);
        let width = if lb.is_some() { st(at(lb, 4)) } else { "1".into() };
        let gap = if is(at(lb, 7), "1") { "true" } else { "false" };
        s.x.open("line", &format!(" width=\"{width}\" gap=\"{gap}\""));
        if lb.is_none() || !is(at(lb, 6), ZERO) {
            let styles: &[&str] = if drawing_line { &DRAWING_LINE_STYLES } else { &LINE_STYLES };
            let sv = idx(styles, n(at(lb, 3))).unwrap_or("");
            let ty = if drawing_line { "SpreadsheetDocumentDrawingLineType" } else { "SpreadsheetDocumentCellLineType" };
            s.x.leaf_a("v8ui:style", sv, &format!(" xsi:type=\"v8ui:{ty}\""));
        }
        s.x.close("line");
    }
    for f in &font_list {
        let attrs = font_attrs(f.as_ref().unwrap_or(&B::L(Vec::new())), opts, legacy, compat);
        let t = s.x.tag("font");
        s.x.raw(&format!("<{t}{attrs}/>"));
    }
    for props in fx {
        s.x.open("format", "");
        for (name, v) in props {
            match v {
                PVal::Table(t, i) => {
                    if t == "format" || t == "editFormat" || t == "mask" {
                        let src = if t == "mask" { &doc.masks } else { &doc.number_formats };
                        let dflt = B::L(vec![B::T("1".into()), B::T("0".into())]);
                        let v = src.get(i).cloned().unwrap_or(dflt);
                        s.localized(&name, Some(&v));
                    } else if t == "controlType" {
                        s.x.leaf(&name, &st(doc.controls.get(i)).to_lowercase());
                    } else {
                        let dflt = B::L(vec![B::S("Pattern".into())]);
                        let v = doc.types.get(i).cloned().unwrap_or(dflt);
                        s.type_xml(&name, Some(&v));
                    }
                }
                PVal::Text(v, attrs) => {
                    s.x.leaf_a(&name, &v, &attrs);
                }
            }
        }
        s.x.close("format");
    }
    if !legacy {
        s.pictures();
    }
    if doc.read_only == "1" {
        s.x.leaf("readOnly", "true");
    }
    if s.chart {
        return Err("диаграмма в табличном документе пока не переводится".into());
    }
    Ok(())
}
const PIVOT_ID: &str = "becedbec-8c60-4ebe-a946-2773c7749c9c";
const PIVOT_APPEARANCE_ID: &str = "cbaf4b14-094d-4ead-9527-3b6de93e98ea";
const PIVOT_APPEARANCES: [&str; 22] = ["None", "Stone", "Classic", "Classic2", "Classic3", "Spring", "Summer", "Autumn", "Winter", "Asphalt", "Copper", "Bronze", "Platinum", "Silver", "Turquoise", "Sand", "Grass", "Ice", "Orange", "Textile", "Wood", "Interface"];
const PIVOT_SHOW_LINES: [&str; 2] = ["Auto", "Always"];
enum PF {
    Raw,
    Boolean,
    Flag,
    Of(&'static [&'static str]),
}
const PIVOT_FIELDS: [(&str, PF); 23] = [
    ("showFields", PF::Boolean),
    ("measuresAxis", PF::Raw),
    ("horizontalRows", PF::Raw),
    ("verticalRows", PF::Raw),
    ("horizontalColumns", PF::Raw),
    ("verticalColumns", PF::Raw),
    ("horizontalOveralls", PF::Raw),
    ("verticalOveralls", PF::Raw),
    ("horizontalFullSize", PF::Raw),
    ("verticalFullSize", PF::Raw),
    ("horizontalFieldsArea", PF::Raw),
    ("verticalFieldsArea", PF::Raw),
    ("horizontalEmptyArea", PF::Raw),
    ("verticalEmptyArea", PF::Raw),
    ("autoFixation", PF::Boolean),
    ("rowsGroupping", PF::Flag),
    ("columnsGroupping", PF::Flag),
    ("totalRowsOnTop", PF::Boolean),
    ("totalColumnsOnLeft", PF::Boolean),
    ("dimensionAttributePlacementInRows", PF::Of(&["WithDimensions", "Separately", "Together"])),
    ("dimensionAttributePlacementInColumns", PF::Of(&["WithDimensions", "Separately", "Together"])),
    ("dimensionsPlacementOnRows", PF::Of(&["Together", "Separately", "SeparatelyAndInTotalsOnly"])),
    ("dimensionsPlacementOnColumns", PF::Of(&["Together", "Separately", "SeparatelyAndInTotalsOnly"])),
];
fn emit_pivot_table(s: &mut Sheet, id: usize, value: &B) -> Result<(), String> {
    let pivot = if is(at(Some(value), 2), PIVOT_ID) && list(at(Some(value), 3)).is_some() { at(at(Some(value), 3), 0) } else { None };
    let pl = list(pivot).map(|l| l.as_slice());
    let custom = pl.is_some_and(|p| is(p.get(24), "0"));
    let end = if custom { 28 } else { 26 };
    let ok = pl.is_some_and(|p| {
        is(p.first(), "5")
            && p.len() == end + 3
            && (if custom {
                is(p.get(25), "1") && is(p.get(26), PIVOT_APPEARANCE_ID) && list(at(p.get(27), 0)).is_some()
            } else {
                is(p.get(24), "1") && idx_t(&PIVOT_APPEARANCES, &st(p.get(25))).is_some()
            })
            && idx_t(&PIVOT_SHOW_LINES, &st(p.get(end + 2))).is_some()
    });
    if !ok {
        s.notes.push(format!("не поддерживается запись встроенной таблицы {id}"));
        return Ok(());
    }
    let p = pl.unwrap();
    let mut values = Vec::new();
    for (i, (_, ty)) in PIVOT_FIELDS.iter().enumerate() {
        let raw = p.get(i + 1);
        values.push(match ty {
            PF::Boolean => Some(boolean(raw).to_string()),
            PF::Of(a) => idx_t(a, &st(raw)).map(String::from),
            _ => raw.map(|r| st(Some(r))),
        });
    }
    if values.iter().any(|v| v.is_none()) {
        s.notes.push(format!("не поддерживается свойство встроенной таблицы {id}"));
        return Ok(());
    }
    let ty = s.x.tag("PivotTable");
    s.x.open("embeddedTable", "").leaf("id", &id.to_string()).open("table", &format!(" xsi:type=\"{ty}\""));
    for ((name, _), v) in PIVOT_FIELDS.iter().zip(values) {
        s.x.leaf(name, &v.unwrap());
    }
    s.x.leaf("standardAppearance", if custom { "None" } else { idx_t(&PIVOT_APPEARANCES, &st(p.get(25))).unwrap() });
    if custom {
        let ty = s.x.tag("SpreadsheetDocument");
        s.x.open("notStandardAppearance", &format!(" xsi:type=\"{ty}\""));
        let nested = read_doc(at(p.get(27), 0).unwrap())?;
        let mut o = s.opts.clone();
        o.pivot_appearance = true;
        emit_sheet(s.x, &nested, &o, s.notes)?;
        s.x.close("notStandardAppearance");
    }
    s.x.leaf("horizontalAdditionalSize", &st(p.get(end))).leaf("verticalAdditionalSize", &st(p.get(end + 1)));
    s.x.leaf("showLines", idx_t(&PIVOT_SHOW_LINES, &st(p.get(end + 2))).unwrap());
    s.x.close("table").close("embeddedTable");
    Ok(())
}

/// The template's bytes → the text of Template.xml and its notes; an error when it is not translated.
pub fn spreadsheet_xml(body: &[u8], opts: &MxlOpts) -> Result<(String, Vec<String>), String> {
    let text = String::from_utf8_lossy(body);
    let at = text.find('{').ok_or("MXL: нет тела табличного документа")?;
    let v = parse(&text[at..])?;
    let doc = read_doc(&v)?;
    let mut notes = Vec::new();
    let mut x = X::new("");
    let head = format!("<document {NS}{}{NS_TAIL}>", if opts.format == "85" { PAL } else { "" });
    x.raw(&head);
    x.d = 1;
    emit_sheet(&mut x, &doc, opts, &mut notes)?;
    if let Some(base) = &doc.base {
        x.open("baseSheet", "");
        emit_sheet(&mut x, base, opts, &mut notes)?;
        x.close("baseSheet");
        match doc.tail.first().map(|v| st(Some(v))) {
            Some(m) if m == "0" => {
                x.leaf("extensionMethod", "Replace");
            }
            Some(m) if m == "1" => {
                x.leaf("extensionMethod", "Merge");
            }
            None => {
                x.leaf("extensionMethod", "Merge");
            }
            Some(m) => notes.push(format!("MXL: неизвестный способ расширения табличного документа {m}")),
        }
    }
    x.d = 0;
    x.raw("</document>");
    Ok((format!("\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>{CRLF}{}", x.out.join(CRLF)), notes))
}

/// JS colorText for other decoders (a business process map): names are the configuration's.
pub fn color_text_with(c: &B, names: &HashMap<String, String>) -> Option<String> {
    let opts = MxlOpts { names: Some(names), ..Default::default() };
    color_text(c, &opts)
}
/// JS fontText: the attributes of a `<Font …/>` without the system fonts' namespace; None for the automatic font.
pub fn font_text_with(f: &B, names: &HashMap<String, String>) -> Option<String> {
    let fl = list(Some(f))?;
    if fl.len() < 3 || (n(fl.get(1)) == 3.0 && !nz(n(fl.get(2)))) || n(fl.get(1)) == 4.0 {
        return None;
    }
    let opts = MxlOpts { names: Some(names), ..Default::default() };
    let a = font_attrs(f, &opts, false, 0);
    Some(a.strip_prefix(" xmlns:sys=\"http://v8.1c.ru/8.1/data/ui/fonts/system\"").map(String::from).unwrap_or(a))
}

/// JS spreadsheetSettings: a sheet kept in a form's attribute (its record in the brace tree) → the lines
/// of its `<Settings>` at `depth` tabs, in the `mxl:` prefix; with the notes of what is left out.
pub fn spreadsheet_settings(record: &B, opts: &MxlOpts, depth: usize) -> Result<(Vec<String>, Vec<String>), String> {
    let doc = read_doc(record)?;
    let mut x = X::new("mxl:");
    x.d = depth;
    let mut notes = Vec::new();
    emit_sheet(&mut x, &doc, opts, &mut notes)?;
    Ok((x.out, notes))
}
