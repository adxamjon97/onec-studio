//! `Ext/Template.xml` of a spreadsheet template → the MOXCEL stream of a binary 1C file: the reverse of
//! from_bin/mxl.rs. The binary tables (formats, fonts, lines) follow the XML's own numbering, so the
//! export reads the same document back. Not built yet (an error, never guessed): charts, pivot tables,
//! controls in cells, Map values.

use crate::to_bin::brace::{self, B};
use crate::tree::parse::{self as xml, Element};

const ZERO: &str = "00000000-0000-0000-0000-000000000000";
const DETAIL_ROW: &str = "3031edd8-c3df-47b2-98ca-47f628d4ec18";
const STRUCTURE: &str = "4238019d-7e49-4fc9-91db-b6b951d5cf8e";
const ARRAY: &str = "51e7a0d2-530b-11d4-b98a-008048da3034";
const VALUE_LIST: &str = "4772b3b4-f4a3-49c0-a1a5-8cb5961511a3";
const CELL_LINE: &str = "f527dc88-1d39-40b3-bcbb-d98b690ead68";
const DRAWING_LINE: &str = "b7438842-27cc-42a3-846f-2250cd9c1bc3";
const WINDOWS_NS: &str = "http://v8.1c.ru/8.1/data/ui/colors/windows";
const WEB_NS: &str = "http://v8.1c.ru/8.1/data/ui/colors/web";
const CONFIG_NS: &str = "http://v8.1c.ru/8.1/data/enterprise/current-config";

/// What the build needs from the configuration.
#[derive(Default)]
pub struct MxlBuildOpts<'a> {
    /// "83" or "85"
    pub format: String,
    /// the compatibility mode as a number (80316), 0 when unknown
    pub compatibility: u32,
    /// the version of the export's XML (2.20, 2.22): kept for the charts, not built yet
    #[allow(dead_code)]
    pub version: String,
    /// a configuration object's id by its full name: "StyleItem.X", "CommonPicture.X", "PaletteColor.X"
    pub id_of: Option<crate::to_bin::dcs::Lookup<'a, String>>,
    /// a configuration type's id by its name: "CatalogRef.X"
    pub type_id: Option<crate::to_bin::dcs::Lookup<'a, String>>,
}

fn tk(v: impl Into<String>) -> B {
    B::T(v.into())
}
fn sv(v: impl Into<String>) -> B {
    B::S(v.into())
}
fn l(v: Vec<B>) -> B {
    B::L(v)
}
/// a leaf's text as written (strings keep their spaces)
fn raw_text(el: Option<&Element>) -> String {
    el.map(|e| e.text.clone()).unwrap_or_default()
}
fn txt(el: &Element, tag: &str) -> String {
    el.kid(tag).map(|k| k.text.trim().to_string()).unwrap_or_default()
}
fn has(el: &Element, tag: &str) -> bool {
    el.kid(tag).is_some()
}
fn num(el: &Element, tag: &str, dflt: &str) -> B {
    let v = txt(el, tag);
    tk(if v.is_empty() { dflt.to_string() } else { v })
}
/// the platform keeps line breaks as CR LF
fn crlf(s: &str) -> String {
    s.replace('\n', "\r\n")
}
fn xsi_type(el: &Element) -> String {
    el.attrs.iter().find(|a| a.local == "type" && a.name.contains(':')).map(|a| a.value.clone()).unwrap_or_default()
}
fn bool_of(v: &str) -> &'static str {
    if v == "true" {
        "1"
    } else {
        "0"
    }
}
fn pos(a: &[&str], v: &str) -> Option<usize> {
    a.iter().position(|x| *x == v)
}

const WEB: &str = "AliceBlue AntiqueWhite Aqua Aquamarine Azure Beige Bisque Black BlanchedAlmond Blue BlueViolet Brown BurlyWood CadetBlue Chartreuse Chocolate Coral CornFlowerBlue CornSilk Cream Crimson Cyan DarkBlue DarkCyan DarkGoldenRod DarkGray DarkGreen DarkKhaki DarkMagenta DarkOliveGreen DarkOrange DarkOrchid DarkRed DarkSalmon DarkSeaGreen DarkSlateBlue DarkSlateGray DarkTurquoise DarkViolet DeepPink DeepSkyBlue DimGray DodgerBlue FireBrick FloralWhite ForestGreen Fuchsia Gainsboro GhostWhite Gold Goldenrod Gray Green GreenYellow HoneyDew HotPink IndianRed Indigo Ivory Khaki Lavender LavenderBlush LawnGreen LemonChiffon LightBlue LightCoral LightCyan LightGoldenRod LightGoldenRodYellow LightGreen LightGray LightPink LightSalmon LightSeaGreen LightSkyBlue LightSlateBlue LightSlateGray LightSteelBlue LightYellow Lime LimeGreen Linen Magenta Maroon MediumAquaMarine MediumBlue MediumGray MediumGreen MediumOrchid MediumPurple MediumSeaGreen MediumSlateBlue MediumSpringGreen MediumTurquoise MediumVioletRed MidnightBlue MintCream MistyRose Moccasin NavajoWhite Navy OldLace Olive Olivedrab Orange OrangeRed Orchid PaleGoldenrod PaleGreen PaleTurquoise PaleVioletRed PapayaWhip PeachPuff Peru Pink Plum PowderBlue Purple Red RosyBrown RoyalBlue SaddleBrown Salmon SandyBrown Seagreen SeaShell Sienna Silver SkyBlue SlateBlue SlateGray Snow SpringGreen SteelBlue Tan Teal Thistle Tomato Turquoise Violet VioletRed Wheat White WhiteSmoke Yellow YellowGreen";
const WIN: &str = "ScrollBar Desktop ActiveTitleBar InactiveTitleBar MenuBar WindowBackground WindowFrame MenuItemText WindowText ActiveTitleBarText ActiveBorder InactiveBorder ApplicationWorkspace Highlight HighlightText ButtonFace ButtonShadow DisabledText ButtonText InactiveTitleBarText ButtonHighlight ButtonDarkShadow ButtonLightShadow ToolTipText ToolTip";
const STYLE_COLORS: &[(&str, &str)] = &[
    ("-1", "FormBackColor"),
    ("-3", "FormTextColor"),
    ("-7", "ButtonBackColor"),
    ("-21", "ButtonTextColor"),
    ("-10", "FieldBackColor"),
    ("-11", "FieldTextColor"),
    ("-14", "FieldSelectionBackColor"),
    ("-15", "FieldSelectedTextColor"),
    ("-13", "FieldAlternativeBackColor"),
    ("-23", "ToolTipBackColor"),
    ("-24", "ToolTipTextColor"),
    ("-16", "SpecialTextColor"),
    ("-17", "NegativeTextColor"),
    ("-22", "BorderColor"),
    ("-25", "ReportHeaderBackColor"),
    ("-26", "ReportGroup1BackColor"),
    ("-27", "ReportGroup2BackColor"),
    ("-28", "ReportLineColor"),
    ("-34", "ButtonBorderColor"),
    ("-35", "TableHeaderBackColor"),
    ("-36", "TableHeaderTextColor"),
    ("-37", "TableFooterBackColor"),
    ("-38", "TableFooterTextColor"),
    ("-44", "ActivityColor"),
    ("-46", "AccentColor"),
    ("-42", "NavigationColor"),
    ("-43", "AuxiliaryNavigationColor"),
    ("-47", "ImportantColor"),
    ("-2001", "LinkTextColor"),
];
const STYLE_FONTS: &[(&str, &str)] = &[
    ("-20", "TextFont"),
    ("-30", "SmallTextFont"),
    ("-31", "NormalTextFont"),
    ("-32", "LargeTextFont"),
    ("-33", "ExtraLargeTextFont"),
    ("-48", "TitleLevel1"),
    ("-59", "TitleLevel2"),
    ("-50", "TitleLevel3"),
    ("-51", "TitleLevel4"),
    ("-52", "TitleLevel5"),
    ("-53", "TextLevel1"),
    ("-54", "TextLevel2"),
    ("-55", "TextLevel3"),
    ("-56", "SubtitleLevel1"),
    ("-57", "SubtitleLevel2"),
];
const PALETTE: &[(&str, &str)] = &[("0", "FirstBrand"), ("1", "SecondBrand"), ("2", "Red"), ("3", "Orange"), ("4", "Yellow"), ("5", "Green"), ("6", "LightBlue"), ("7", "Blue"), ("8", "Violet"), ("9", "Purple"), ("10", "Pink"), ("15", "Gray")];
const SYS_FONTS: [&str; 5] = ["DefaultGUIFont", "OEMFixedFont", "ANSIFixedFont", "ANSIVariableFont", "SystemFont"];
const LINE_STYLES: [&str; 7] = ["None", "Solid", "Dotted", "Double", "ThinDashed", "ThickDashed", "LargeDashed"];
const DRAWING_LINE_STYLES: [&str; 7] = ["None", "Solid", "Dashed", "Dotted", "DashDotted", "DashDottedDotted", "Double"];
const PICTURE_SIZE: [&str; 8] = ["RealSize", "Stretch", "Proportionally", "Tile", "AutoSize", "RealSizeIgnoreScale", "AutoSizeIgnoreScale", "ByFontSize"];
const PLACEMENT: [&str; 4] = ["Auto", "Cut", "Block", "Wrap"];
const FILL: [&str; 3] = ["Text", "Parameter", "Template"];
const AREA: [&str; 4] = ["Table", "Rows", "Columns", "Rectangle"];
const BITS: [&str; 48] = [
    "font", "leftBorder", "topBorder", "rightBorder", "bottomBorder", "borderColor", "height", "width", "horizontalAlignment", "verticalAlignment",
    "textColor", "backColor", "pattern", "patternColor", "textPlacement", "fillType", "protection", "hidden", "textOrientation", "detailsUse",
    "bySelectedColumns", "markNegatives", "containsValue", "valueType", "format", "controlType", "hyperLink", "quickDrag", "autoMarkIncomplete", "markIncomplete",
    "indent", "autoIndent", "editFormat", "columnSizeChange", "mask", "picIndex", "picHorizontalAlignment", "picVerticalAlignment", "pictureSizeMode", "textPosition",
    "autoWidthCalculation", "widthWeightFactor", "leftMargin", "topMargin", "rightMargin", "bottomMargin", "highlightMode", "showEditMode",
];
/// A chart record of 8.3 (a stream of version 9): the platform ends its settings with one more, empty, item
/// (`…,{0,0,0,0},0,}}`); without it 8.5.4 loads the stream but cannot export the template (ST-37).
fn chart_v9(rec: B) -> B {
    match rec {
        B::L(mut v) => {
            if let Some(B::L(inner)) = v.last_mut() {
                inner.push(tk(""));
            }
            B::L(v)
        }
        r => r,
    }
}

/// The record of an empty chart (or Gantt chart) drawing, as the platform writes it.
pub(crate) fn default_chart(gantt: bool) -> B {
    static RECS: std::sync::LazyLock<Vec<B>> = std::sync::LazyLock::new(|| {
        include_str!("../../data/mxl-chart-default.txt").lines().filter(|x| !x.starts_with('#') && !x.trim().is_empty()).map(|x| crate::to_bin::brace::parse(x).unwrap()).collect()
    });
    RECS[usize::from(gantt)].clone()
}
/// The platform's chart record of 8.5 (`{{11}, {75, …}}`): colours and fonts in their 8.5 cells and 14 more
/// cells at the end than record 73.
pub(crate) fn default_chart85() -> B {
    static REC: std::sync::LazyLock<B> = std::sync::LazyLock::new(|| {
        let line = include_str!("../../data/mxl-chart-default.txt").lines().filter(|x| !x.starts_with('#') && !x.trim().is_empty()).nth(2).expect("chart 8.5");
        crate::to_bin::brace::parse(line).unwrap()
    });
    REC.clone()
}
fn drawing_kind(t: &str) -> Option<&'static str> {
    Some(match t {
        "Line" => "1",
        "Rectangle" => "2",
        "Text" => "3",
        "Object" => "4",
        "Picture" => "5",
        "Comment" => "6",
        "Ellipse" => "7",
        "Group" => "8",
        _ => return None,
    })
}
/// [XML name, key in the body, value map]
type PrintRow = (&'static str, u32, &'static [(&'static str, &'static str)]);
const PRINT: [PrintRow; 23] = [
    ("pageOrientation", 1, &[("1", "Portrait"), ("2", "Landscape")]),
    ("scale", 2, &[]),
    ("collate", 3, &[("1", "true"), ("0", "false")]),
    ("copies", 4, &[]),
    ("perPage", 5, &[]),
    ("topMargin", 6, &[]),
    ("leftMargin", 7, &[]),
    ("bottomMargin", 8, &[]),
    ("rightMargin", 9, &[]),
    ("headerSize", 10, &[]),
    ("footerSize", 11, &[]),
    ("fitToPage", 12, &[("1", "true"), ("0", "false")]),
    ("blackAndWhite", 13, &[("1", "true"), ("0", "false")]),
    ("printerName", 14, &[]),
    ("paper", 0, &[]),
    ("paperSource", 15, &[]),
    ("pageSize", 0, &[]),
    ("pageWidth", 16, &[]),
    ("pageHeight", 17, &[]),
    ("printAccuracy", 18, &[("0", "Auto"), ("1", "Accurate")]),
    ("duplexType", 19, &[("1", "None"), ("2", "FlipPagesLeft"), ("3", "FlipPagesUp"), ("4", "UsePrinterSettings")]),
    ("pagePlacementAlternation", 20, &[("0", "Auto"), ("1", "DontUse"), ("2", "MirrorOnLeft"), ("3", "MirrorOnTop")]),
    ("firstPageNumber", 21, &[]),
];

/// The template's XML → the bytes of its stream (MOXCEL header, then the brace text).
pub fn spreadsheet_stream(xml_text: &str, opts: &MxlBuildOpts) -> Result<Vec<u8>, String> {
    let doc = xml::parse(xml_text).map_err(|e| e.to_string())?;
    if doc.local != "document" {
        return Err("MXL: нет элемента document".into());
    }
    let ver: u16 = if opts.format == "85" { 12 } else { 9 };
    let body = sheet(&doc, opts, ver, true)?;
    let mut out: Vec<u8> = b"MOXCEL\0".to_vec();
    for v in [8u16, 1, ver] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice("\u{feff}".as_bytes());
    out.extend_from_slice(brace::write(&body).as_bytes());
    Ok(out)
}

/// The record of a spreadsheet kept in a form attribute's settings (`<Settings xsi:type="mxl:SpreadsheetDocument">`):
/// the same `{8, 1, ver, ...}` as a template's stream, without its header.
pub fn spreadsheet_record(settings: &Element, opts: &MxlBuildOpts) -> Result<B, String> {
    let ver: u16 = if opts.format == "85" { 12 } else { 9 };
    sheet(settings, opts, ver, true)
}

struct C<'a, 'o> {
    o: &'a MxlBuildOpts<'o>,
    lang: String,
    formats: Vec<&'a Element>,
    lines: Vec<B>,
    fonts: Vec<B>,
    colors: Vec<B>,
    number_formats: Vec<B>,
    types: Vec<B>,
    controls: Vec<B>,
    masks: Vec<B>,
    extra_ids: Vec<String>,
    /// a format's index in the XML → its index in the binary table
    fmap: Vec<usize>,
    /// the stream's version: 9 (8.3) or 12 (8.5)
    ver: u16,
}

fn sheet(doc: &Element, o: &MxlBuildOpts, ver: u16, top: bool) -> Result<B, String> {
    let mut c = C {
        ver,
        o,
        lang: String::new(),
        formats: doc.kids_named("format").collect(),
        lines: Vec::new(),
        fonts: Vec::new(),
        colors: Vec::new(),
        number_formats: Vec::new(),
        types: Vec::new(),
        controls: Vec::new(),
        masks: Vec::new(),
        extra_ids: Vec::new(),
        fmap: Vec::new(),
    };
    if doc.kid("embeddedTable").is_some() {
        return Err("MXL: встроенная таблица пока не собирается".into());
    }
    // languages
    let ls = doc.kid("languageSettings");
    let lang = match ls {
        Some(ls) => {
            let infos: Vec<&Element> = ls.kids_named("languageInfo").collect();
            let mut v = vec![sv(txt(ls, "currentLanguage")), sv(txt(ls, "defaultLanguage")), tk("1"), tk(infos.len().to_string())];
            for i in infos {
                v.extend([sv(txt(i, "id")), sv(raw_text(i.kid("code"))), sv(raw_text(i.kid("description")))]);
            }
            v.push(tk("0"));
            c.lang = txt(ls, "defaultLanguage");
            l(v)
        }
        None => l(vec![sv("#"), sv(""), tk("0"), tk("0"), tk("0")]),
    };
    // the formats used by drawings and notes
    let mut drawing_formats = std::collections::HashSet::new();
    fn walk_drawings(el: &Element, out: &mut std::collections::HashSet<usize>) {
        for ch in &el.children {
            if matches!(ch.local.as_str(), "drawing" | "nestedDrawing" | "note") {
                if let Ok(f) = txt(ch, "formatIndex").parse::<usize>() {
                    out.insert(f);
                }
            }
            walk_drawings(ch, out);
        }
    }
    for ch in &doc.children {
        if matches!(ch.local.as_str(), "drawing" | "rowsItem") {
            walk_drawings(ch, &mut drawing_formats);
            if ch.local == "drawing" {
                if let Ok(f) = txt(ch, "formatIndex").parse::<usize>() {
                    drawing_formats.insert(f);
                }
            }
        }
    }
    // the tables the formats refer to: lines and fonts in the XML's order
    for line in doc.kids_named("line") {
        c.lines.push(line_record(line));
    }
    for f in doc.kids_named("font") {
        c.fonts.push(c.font_record(f)?);
    }
    // the colors of the groups come first: the defaults are the form's colors
    let mut group_colors = Vec::new();
    for (j, tag) in ["groupsBackColor", "groupsColor", "headersBackColor", "headersColor"].iter().enumerate() {
        let k = match doc.kid(tag) {
            Some(e) => c.color(e)?,
            None => c.color_index(l(vec![tk("3"), tk("3"), l(vec![tk(if j % 2 == 0 { "-1" } else { "-3" })])])) as i64,
        };
        group_colors.push(tk(k.to_string()));
    }
    // column sets
    let col_sets: Vec<&Element> = doc.kids_named("columns").collect();
    for cs in col_sets.iter().skip(1) {
        c.extra_ids.push(txt(cs, "id").to_lowercase());
    }
    let mut format_records = Vec::new();
    for (k, f) in c.formats.clone().iter().enumerate() {
        format_records.push(c.format_record(f, drawing_formats.contains(&(k + 1)))?);
    }
    // the export takes for the default format the last equal one: the default goes after its equals
    c.fmap = (0..=format_records.len()).collect();
    if let Ok(d) = txt(doc, "defaultFormatIndex").parse::<usize>() {
        if d >= 1 && d <= format_records.len() && !drawing_formats.contains(&d) {
            let last = (d + 1..=format_records.len()).filter(|j| !drawing_formats.contains(j) && format_records[j - 1] == format_records[d - 1]).max();
            if let Some(j) = last {
                c.fmap.swap(d, j);
            }
        }
    }
    let mut v: Vec<B> = vec![tk("8"), tk("1"), tk(ver.to_string()), lang];
    // the default format
    v.push(match txt(doc, "defaultFormatIndex").parse::<usize>() {
        Ok(d) if d >= 1 && d <= format_records.len() => format_records[d - 1].clone(),
        _ => l(vec![tk("0")]),
    });
    let mut lines = vec![tk(c.lines.len().to_string())];
    for x in &c.lines {
        lines.extend([tk("1"), x.clone(), tk("0")]);
    }
    v.push(l(lines));
    v.push(tk("0"));
    for h in ["leftHeader", "leftFooter", "centerHeader", "centerFooter", "rightHeader", "rightFooter"] {
        v.push(match doc.kid(h) {
            Some(e) => c.cell(e)?,
            None => l(vec![tk("0"), tk("0")]),
        });
    }
    v.push(tk(if txt(doc, "templateMode") == "true" { "1" } else { "0" }));
    v.push(tk(match txt(doc, "stepDirection").as_str() {
        "" => "2".to_string(),
        "ByRows" => "1".into(),
        "WithoutMove" => "3".into(),
        o => o.to_string(),
    }));
    // rows
    let legacy_rows = o.compatibility > 0 && o.compatibility < 80314;
    let items: Vec<&Element> = doc.kids_named("rowsItem").collect();
    let mut rows: Vec<B> = Vec::new();
    let mut row_columns: Vec<(i64, usize)> = Vec::new();
    let last_index = items.iter().map(|it| txt(it, "indexTo").parse::<i64>().or_else(|_| txt(it, "index").parse::<i64>()).unwrap_or(0)).max().unwrap_or(-1);
    let mut nrows = 0usize;
    for it in &items {
        let from: i64 = txt(it, "index").parse().map_err(|_| "MXL: номер строки")?;
        let to: i64 = txt(it, "indexTo").parse().unwrap_or(from);
        let row = it.kid("row").ok_or("MXL: нет row")?;
        let fmt = c.fx(&txt(row, "formatIndex"));
        let set = match row.kid("columnsID") {
            Some(e) => Some(c.set_of(&e.text)?),
            None => None,
        };
        let cells: Vec<&Element> = row.kids_named("c").collect();
        for ri in from..=to {
            if let Some(s) = set {
                row_columns.push((ri, s));
            }
            if cells.is_empty() && fmt == tk("0") && !legacy_rows && ri != last_index {
                continue;
            }
            let mut r = vec![tk(ri.to_string()), fmt.clone(), tk(cells.len().to_string())];
            let mut col = 0i64;
            for cell in &cells {
                if let Ok(i) = txt(cell, "i").parse::<i64>() {
                    col = i;
                }
                let inner = cell.kid("c").ok_or("MXL: нет ячейки")?;
                r.push(tk(col.to_string()));
                r.push(c.cell(inner)?);
                col += 1;
            }
            rows.extend(r);
            nrows += 1;
        }
    }
    v.push(tk(nrows.to_string()));
    v.extend(rows);
    // columns
    let mut sets = Vec::new();
    for cs in &col_sets {
        let mut r = vec![num(cs, "size", "0"), c.fx(&txt(cs, "formatIndex")), tk(if has(cs, "id") { txt(cs, "id").to_lowercase() } else { ZERO.into() })];
        let its: Vec<&Element> = cs.kids_named("columnsItem").collect();
        r.push(tk(its.len().to_string()));
        for i in its {
            r.push(num(i, "index", "0"));
            r.push(i.kid("column").map(|cl| c.fx(&txt(cl, "formatIndex"))).unwrap_or(tk("0")));
        }
        sets.push(l(r));
    }
    if sets.is_empty() {
        sets.push(l(vec![tk("0"), tk("0"), tk(ZERO), tk("0")]));
    }
    v.push(sets[0].clone());
    v.push(num(doc, "height", "0"));
    v.push(tk((sets.len() - 1).to_string()));
    v.extend(sets[1..].iter().cloned());
    v.push(tk(row_columns.len().to_string()));
    for (r, s) in row_columns {
        v.push(tk(r.to_string()));
        v.push(tk(s.to_string()));
    }
    // drawings
    let drawings: Vec<&Element> = doc.kids_named("drawing").collect();
    let mut last_id = 0i64;
    let mut dr = Vec::new();
    for d in &drawings {
        last_id = last_id.max(txt(d, "id").parse().unwrap_or(0));
        dr.push(c.drawing(d, None)?);
    }
    v.push(tk(last_id.to_string()));
    v.push(tk(dr.len().to_string()));
    v.extend(dr);
    // groups
    let vg: Vec<&Element> = doc.kids_named("vg").collect();
    let mut levels: Vec<usize> = Vec::new();
    let bounds: Vec<(i64, i64)> = vg
        .iter()
        .map(|g| {
            let b: i64 = txt(g, "b").parse().unwrap_or(0);
            (b, txt(g, "e").parse().unwrap_or(b))
        })
        .collect();
    for (k, (b, e)) in bounds.iter().enumerate() {
        levels.push(bounds[..k].iter().filter(|(pb, pe)| pb <= b && e <= pe).count());
    }
    if let Ok(want) = txt(doc, "vgLevels").parse::<usize>() {
        let got = levels.iter().max().map_or(0, |m| m + 1);
        if want > got {
            if let Some(last) = levels.iter_mut().max() {
                *last += want - got;
            }
        }
    }
    v.push(tk(vg.len().to_string()));
    for (g, lv) in vg.iter().zip(&levels) {
        v.push(c.group(g, *lv)?);
        v.push(tk("-1"));
    }
    let hg: Vec<&Element> = doc.kids_named("hg").collect();
    v.push(tk(hg.len().to_string()));
    for g in hg {
        v.push(c.group(g, 0)?);
        let set = match g.kid("columnsID") {
            Some(e) => c.set_of(&e.text)? as i64,
            None => -1,
        };
        v.push(tk(set.to_string()));
    }
    for tag in ["verticalPageBreak", "horizontalPageBreak"] {
        let b: Vec<&Element> = doc.kids_named(tag).collect();
        v.push(tk(b.len().to_string()));
        for x in b {
            v.push(num(x, "position", "0"));
        }
    }
    // merges: the cells' ones sorted, then those of whole columns, then of whole rows
    let mut merges = Vec::new();
    let mut col_merges = Vec::new();
    let mut row_merges = Vec::new();
    let mm: Vec<&Element> = doc.kids_named("merge").collect();
    let mut split = mm.len();
    while split > 0 && txt(mm[split - 1], "c") == "-1" && txt(mm[split - 1], "r") != "-1" {
        split -= 1;
    }
    let row_from = split;
    while split > 0 && txt(mm[split - 1], "r") == "-1" {
        split -= 1;
    }
    for (k, m) in mm.iter().enumerate() {
        let rec = merge_record(m, "0", k >= row_from);
        if k >= row_from {
            row_merges.push(rec);
        } else if k >= split {
            col_merges.push(rec);
        } else {
            merges.push(rec);
        }
    }
    for (tag, kind) in [("verticalUnmerge", "2"), ("horizontalUnmerge", "1")] {
        for m in doc.kids_named(tag) {
            merges.push(merge_record(m, kind, false));
        }
    }
    v.push(B::counted(merges));
    v.push(B::counted(row_merges));
    v.push(B::counted(col_merges));
    // names
    let named: Vec<&Element> = doc.kids_named("namedItem").collect();
    let mut nm = vec![tk(named.len().to_string())];
    for n in named {
        nm.push(sv(txt(n, "name")));
        let ty = xsi_type(n);
        nm.push(if ty.ends_with("NamedItemDrawing") {
            l(vec![tk("2"), num(n, "drawingID", "0"), tk("0")])
        } else if ty.ends_with("NamedItemEmbeddedTable") {
            l(vec![tk("1"), area(n.kid("area")), tk("1"), num(n, "embeddedTableID", "0")])
        } else {
            l(vec![tk("1"), area(n.kid("area")), tk("0")])
        });
    }
    v.push(l(nm));
    v.push(sv(""));
    // print settings
    let mut props: Vec<(u32, B)> = Vec::new();
    match doc.kid("printSettings") {
        Some(ps) => {
            for (name, key, map) in PRINT {
                let Some(e) = ps.kid(name) else { continue };
                let t = e.text.clone();
                let val = map.iter().find(|(_, x)| *x == t.trim()).map(|(k, _)| k.to_string()).unwrap_or(t.clone());
                let kind = if matches!(name, "printerName" | "pageSize") { "S" } else { "N" };
                props.push((key, l(vec![sv(kind), if kind == "S" { sv(val) } else { tk(val.trim().to_string()) }])));
            }
        }
        None => {
            for key in 6..=11 {
                props.push((key, l(vec![sv("N"), tk("1000")])));
            }
        }
    }
    let mut p = vec![tk("0"), tk(props.len().to_string())];
    for (k, x) in props {
        p.push(tk(k.to_string()));
        p.push(x);
    }
    v.push(l(vec![l(p)]));
    v.push(match doc.kid("printArea") {
        Some(a) => area(Some(a)),
        None => l(vec![tk("0"), tk("-1"), tk("-1"), tk("-1"), tk("-1"), tk(ZERO)]),
    });
    let rr = doc.kid("repeatRows");
    let rc = doc.kid("repeatColumns");
    v.push(rr.map(|r| num(r, "beginRow", "0")).unwrap_or(tk("0")));
    v.push(rr.map(|r| num(r, "endRow", "0")).unwrap_or(tk("0")));
    v.push(rc.map(|r| num(r, "beginColumn", "0")).unwrap_or(tk("0")));
    v.push(rc.map(|r| num(r, "endColumn", "0")).unwrap_or(tk("0")));
    match rc.and_then(|r| r.kid("columnsID")) {
        Some(id) => {
            v.push(tk("1"));
            v.push(tk(id.text.trim().to_lowercase()));
        }
        None => v.push(tk("0")),
    }
    let sources: Vec<&Element> = doc.kids_named("drawingDataSource").collect();
    v.push(tk(sources.len().to_string()));
    for s in sources {
        v.push(num(s, "drawingID", "0"));
        v.push(area(s.kid("area")));
    }
    v.extend(group_colors);
    // the tables
    let mut table = vec![B::T(String::new()); format_records.len()];
    for (k, r) in format_records.into_iter().enumerate() {
        table[c.fmap[k + 1] - 1] = r;
    }
    v.push(tk(table.len().to_string()));
    v.extend(table);
    let pictures: Vec<&Element> = doc.kids_named("picture").collect();
    let mut pics = Vec::new();
    for p in pictures {
        let inner = p.kid("picture").ok_or("MXL: нет картинки")?;
        pics.push(c.picture(inner)?);
    }
    for t in [c.fonts.clone(), c.number_formats.clone(), c.types.clone(), c.controls.clone(), c.colors.clone(), pics] {
        v.push(tk(t.len().to_string()));
        v.extend(t);
    }
    // the view
    let save = txt(doc, "saveViewSettings") == "true";
    let ro = tk(if txt(doc, "readOnly") == "true" { "1" } else { "0" });
    let view = view_record(doc.kid("viewSettings"));
    v.push(tk(if save { "1" } else { "0" }));
    if save {
        v.push(ro.clone());
        v.push(view.clone());
    }
    v.push(tk("0"));
    v.push(sv(""));
    if !save {
        v.push(ro);
        v.push(view);
    }
    v.push(l(vec![tk("0")]));
    v.push(tk(c.masks.len().to_string()));
    v.extend(c.masks.clone());
    v.push(tk(if txt(doc, "fixedBackground") == "true" { "1" } else { "0" }));
    match doc.kid("baseSheet").filter(|_| top) {
        Some(base) => {
            v.push(tk("1"));
            v.push(sheet(base, o, ver, false)?);
            v.push(tk(match txt(doc, "extensionMethod").as_str() {
                "Replace" => "0",
                _ => "1",
            }));
        }
        None => v.push(tk("0")),
    }
    v.extend([tk("1"), tk("0")]);
    if ver >= 12 {
        v.extend([tk("0"), tk("0")]);
    }
    Ok(l(v))
}

fn area(a: Option<&Element>) -> B {
    let Some(a) = a else { return l(vec![tk("0"), tk("-1"), tk("-1"), tk("-1"), tk("-1"), tk(ZERO)]) };
    let ty = pos(&AREA, &txt(a, "type")).unwrap_or(0);
    let id = if has(a, "columnsID") { txt(a, "columnsID").to_lowercase() } else { ZERO.into() };
    l(vec![tk(ty.to_string()), num(a, "beginColumn", "0"), num(a, "beginRow", "0"), num(a, "endColumn", "0"), num(a, "endRow", "0"), tk(id)])
}

fn merge_record(m: &Element, kind: &str, row: bool) -> B {
    let r: i64 = txt(m, "r").parse().unwrap_or(0);
    let c: i64 = txt(m, "c").parse().unwrap_or(0);
    let h: i64 = txt(m, "h").parse().unwrap_or(0);
    let w: i64 = txt(m, "w").parse().unwrap_or(0);
    let mut v = vec![tk(c.to_string()), tk(r.to_string()), tk((c + w).to_string()), tk((r + h).to_string()), tk(kind)];
    if has(m, "columnsID") {
        v.push(tk(txt(m, "columnsID").to_lowercase()));
    } else if !row && r == -1 {
        v.push(tk(ZERO));
    }
    l(v)
}

fn line_record(line: &Element) -> B {
    let width = line.attr("width").unwrap_or("1").to_string();
    let gap = if line.attr("gap") == Some("true") { "1" } else { "0" };
    let (style, ty) = match line.kid("style") {
        None => ("0".to_string(), ZERO),
        Some(s) => {
            let drawing = xsi_type(s).ends_with("SpreadsheetDocumentDrawingLineType");
            let styles: &[&str] = if drawing { &DRAWING_LINE_STYLES } else { &LINE_STYLES };
            let k = pos(styles, s.text.trim()).map(|k| k.to_string()).unwrap_or_else(|| "99".into());
            (k, if drawing { DRAWING_LINE } else { CELL_LINE })
        }
    };
    l(vec![tk("4"), tk("0"), l(vec![tk("0")]), tk(style), tk(width), tk("0"), tk(ty), tk(gap)])
}

fn view_record(vs: Option<&Element>) -> B {
    let Some(vs) = vs else {
        let d = ["3", "0", "0", "100", "1", "1", "0", "1", "1", "0", "0", "0", "0", "0", "0", "0", "0", "0", "0", "0", "0", "", "0", "0", "0", "0", "0", "0", "0"];
        return l(d.iter().enumerate().map(|(i, x)| if i == 21 { sv(*x) } else { tk(*x) }).collect());
    };
    let mut v = vec![tk("3"), num(vs, "currentColumn", "0"), num(vs, "currentRow", "0"), num(vs, "scale", "100")];
    for t in ["showGrid", "showHeaders", "showNames", "showGroups", "showGroupsText", "showPageBreaks", "blackAndWhite"] {
        v.push(tk(bool_of(&txt(vs, t))));
    }
    v.push(num(vs, "fixedColumn", "0"));
    v.push(num(vs, "fixedRow", "0"));
    for t in ["fixationPointColumn", "fixationPointRow", "topFixationPointColumn", "topFixationPointRow", "screenBeginPointColumn", "screenBeginPointRow"] {
        v.push(num(vs, t, "0"));
    }
    v.push(tk(bool_of(&txt(vs, "showNamedRowsAndColumns"))));
    v.push(tk(bool_of(&txt(vs, "showNamedRowsAndColumnsText"))));
    v.push(sv(txt(vs, "currentLanguage")));
    v.push(tk(bool_of(&txt(vs, "showComments"))));
    let sel: Vec<&Element> = vs.kids_named("selection").collect();
    v.push(tk(sel.len().to_string()));
    for s in sel {
        v.push(area(Some(s)));
    }
    v.extend((0..5).map(|_| tk("0")));
    l(v)
}

impl<'a, 'o> C<'a, 'o> {
    /// a format index of the XML as the binary numbers it
    fn fx(&self, xml_index: &str) -> B {
        match xml_index.parse::<usize>() {
            Ok(k) if k >= 1 && k < self.fmap.len() => tk(self.fmap[k].to_string()),
            _ => tk(if xml_index.is_empty() { "0" } else { xml_index }),
        }
    }
    fn id_of(&self, name: &str) -> Option<String> {
        self.o.id_of.and_then(|f| f(name))
    }
    fn set_of(&self, id: &str) -> Result<usize, String> {
        let id = id.trim().to_lowercase();
        self.extra_ids.iter().position(|x| *x == id).ok_or_else(|| format!("MXL: неизвестный набор колонок {id}"))
    }
    fn color_index(&mut self, rec: B) -> usize {
        match self.colors.iter().position(|c| *c == rec) {
            Some(k) => k,
            None => {
                self.colors.push(rec);
                self.colors.len() - 1
            }
        }
    }
    /// a colour property → its index in the colour table (-1 for an empty one)
    fn color(&mut self, e: &Element) -> Result<i64, String> {
        let t = e.text.trim().to_string();
        if t.is_empty() {
            return Ok(-1);
        }
        let rec = self.color_record(e, &t)?;
        Ok(self.color_index(rec) as i64)
    }
    fn color_record(&self, e: &Element, t: &str) -> Result<B, String> {
        let c3 = |kind: &str, v: Vec<B>| l(vec![tk("3"), tk(kind), l(v)]);
        if let Some(h) = t.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit())) {
            let x = |a: usize| i64::from_str_radix(&h[a..a + 2], 16).unwrap_or(0);
            return Ok(c3("0", vec![tk((x(0) + (x(2) << 8) + (x(4) << 16)).to_string())]));
        }
        if t == "auto" {
            return Ok(c3("4", vec![tk("0")]));
        }
        if let Some(name) = t.strip_prefix("style:") {
            if let Some((k, _)) = STYLE_COLORS.iter().find(|(_, n)| *n == name) {
                return Ok(c3("3", vec![tk(*k)]));
            }
            if let Some(id) = self.id_of(&format!("StyleItem.{name}")) {
                return Ok(c3("3", vec![tk("0"), tk(id)]));
            }
            return Ok(c3("3", vec![tk(name)]));
        }
        if let Some(id) = t.strip_prefix("0:") {
            return Ok(c3("3", vec![tk("0"), tk(id)]));
        }
        if let Some(name) = t.strip_prefix("pal:") {
            let v = match PALETTE.iter().find(|(_, n)| *n == name) {
                Some((k, _)) => vec![tk(*k)],
                None => vec![tk("0"), tk(self.id_of(&format!("PaletteColor.{name}")).ok_or_else(|| format!("MXL: цвет палитры {name}"))?)],
            };
            return Ok(l(vec![tk("4"), tk("4"), l(v), tk("5")]));
        }
        if let Some(id) = t.strip_prefix("#@0:") {
            return Ok(l(vec![tk("4"), tk("4"), l(vec![tk("0"), tk(id)]), tk("5")]));
        }
        let (ns, local) = e.qname(t);
        if ns == WEB_NS {
            if let Some(k) = WEB.split(' ').position(|x| x == local) {
                return Ok(c3("2", vec![tk((k + 1).to_string())]));
            }
        }
        if ns == WINDOWS_NS {
            if let Some(k) = WIN.split(' ').position(|x| x == local) {
                return Ok(c3("1", vec![tk(k.to_string())]));
            }
        }
        Err(format!("MXL: цвет {t}"))
    }
    fn font_record(&self, f: &Element) -> Result<B, String> {
        let a = |n: &str| f.attr(n).map(String::from);
        let tenth = |v: &str| -> String {
            match v.parse::<f64>() {
                Ok(x) => {
                    let t = (x * 10.0).round();
                    format!("{}", t as i64)
                }
                Err(_) => v.to_string(),
            }
        };
        let kind = a("kind").unwrap_or_else(|| "Absolute".into());
        let b = |n: &str| bool_of(&a(n).unwrap_or_default()).to_string();
        if kind == "Absolute" {
            let weight = if a("bold").as_deref() == Some("true") { "700" } else { "400" };
            let mut v = vec![tk("7"), tk("0"), tk("0"), tk(tenth(&a("height").unwrap_or_else(|| "10".into()))), tk("0"), tk("0"), tk("0"), tk(weight), tk(b("italic")), tk(b("underline")), tk(b("strikeout"))];
            v.extend((0..5).map(|_| tk("0")));
            v.push(sv(a("faceName").unwrap_or_default()));
            v.push(tk("1"));
            v.push(tk(a("scale").unwrap_or_else(|| "100".into())));
            return Ok(l(v));
        }
        let code = match kind.as_str() {
            "WindowsFont" => "1",
            "StyleItem" => "2",
            "AutoFont" => "3",
            k => return Err(format!("MXL: вид шрифта {k}")),
        };
        let mut flags = 0u32;
        let mut fields = Vec::new();
        if let Some(h) = a("height") {
            flags |= 2;
            fields.push(tk(tenth(&h)));
        }
        if let Some(x) = a("bold") {
            flags |= 4;
            fields.push(tk(if x == "true" { "700" } else { "400" }));
        }
        for (n, bit) in [("italic", 8), ("underline", 16), ("strikeout", 32)] {
            if a(n).is_some() {
                flags |= bit;
                fields.push(tk(b(n)));
            }
        }
        if let Some(face) = a("faceName") {
            flags |= 1;
            fields.push(sv(face));
        }
        let scale = a("scale");
        if scale.is_some() {
            flags |= 512;
        }
        let mut v = vec![tk("7"), tk(code), tk(flags.to_string())];
        if code != "3" {
            let r = a("ref").unwrap_or_default();
            let refv = if code == "1" {
                let n = r.strip_prefix("sys:").unwrap_or(&r);
                l(vec![tk(pos(&SYS_FONTS, n).map(|k| k.to_string()).unwrap_or_else(|| n.to_string()))])
            } else if let Some(n) = r.strip_prefix("style:") {
                match STYLE_FONTS.iter().find(|(_, x)| *x == n) {
                    Some((k, _)) => l(vec![tk(*k)]),
                    None => l(vec![tk("0"), tk(self.id_of(&format!("StyleItem.{n}")).unwrap_or_else(|| n.to_string()))]),
                }
            } else {
                l(vec![tk(r)])
            };
            v.push(refv);
        }
        v.extend(fields);
        v.push(tk("1"));
        v.push(tk(scale.unwrap_or_else(|| "100".into())));
        Ok(l(v))
    }
    fn format_record(&mut self, f: &Element, drawing: bool) -> Result<B, String> {
        let mut bits: Vec<(usize, B)> = Vec::new();
        let set = |bits: &mut Vec<(usize, B)>, b: usize, v: B| match bits.iter_mut().find(|(k, _)| *k == b) {
            Some(e) => e.1 = v,
            None => bits.push((b, v)),
        };
        let mut sides = 0u32;
        let mut have_sides = false;
        for p in &f.children {
            let name = p.local.as_str();
            let t = p.text.trim().to_string();
            let bit = BITS.iter().position(|b| *b == name);
            match name {
                "font" | "leftBorder" | "topBorder" | "rightBorder" | "bottomBorder" => set(&mut bits, bit.unwrap(), tk(t)),
                "border" => {
                    for b in 1..=4 {
                        set(&mut bits, b, tk(t.clone()));
                    }
                }
                "drawingBorder" => set(&mut bits, 1, tk(t)),
                "drawingHaveLeftBorder" | "drawingHaveTopBorder" | "drawingHaveRightBorder" | "drawingHaveBottomBorder" => {
                    have_sides = true;
                    let j = ["drawingHaveLeftBorder", "drawingHaveTopBorder", "drawingHaveRightBorder", "drawingHaveBottomBorder"].iter().position(|x| *x == name).unwrap();
                    if t == "true" {
                        sides |= 1 << j;
                    }
                }
                "print" => set(&mut bits, 4, tk(if t == "true" { "0" } else { "1" })),
                "borderColor" | "textColor" | "backColor" | "patternColor" => {
                    let k = self.color(p)?;
                    set(&mut bits, bit.unwrap(), tk(k.to_string()));
                }
                "format" | "editFormat" | "mask" => {
                    let rec = self.localized(Some(p), false);
                    let table = if name == "mask" { &mut self.masks } else { &mut self.number_formats };
                    let k = table.iter().position(|x| *x == rec).unwrap_or_else(|| {
                        table.push(rec);
                        table.len() - 1
                    });
                    set(&mut bits, bit.unwrap(), tk(k.to_string()));
                }
                "valueType" => {
                    let rec = self.type_pattern(p)?;
                    let k = self.types.iter().position(|x| *x == rec).unwrap_or_else(|| {
                        self.types.push(rec);
                        self.types.len() - 1
                    });
                    set(&mut bits, bit.unwrap(), tk(k.to_string()));
                }
                "controlType" => {
                    let rec = tk(t);
                    let k = self.controls.iter().position(|x| *x == rec).unwrap_or_else(|| {
                        self.controls.push(rec);
                        self.controls.len() - 1
                    });
                    set(&mut bits, bit.unwrap(), tk(k.to_string()));
                }
                _ => {
                    let Some(b) = bit.or_else(|| name.strip_prefix("bit").and_then(|x| x.parse().ok())) else {
                        return Err(format!("MXL: свойство формата {name}"));
                    };
                    let v = match name {
                        "horizontalAlignment" | "picHorizontalAlignment" => match t.as_str() {
                            "Left" => "0".into(),
                            "Right" => "2".into(),
                            "Center" => "6".into(),
                            "Justify" => "4".into(),
                            "Auto" => "5".into(),
                            _ => t,
                        },
                        "verticalAlignment" | "picVerticalAlignment" => match t.as_str() {
                            "Top" => "0".into(),
                            "Bottom" => "8".into(),
                            "Center" => "24".into(),
                            _ => t,
                        },
                        "textPlacement" => pos(&PLACEMENT, &t).map(|k| k.to_string()).unwrap_or(t),
                        "fillType" => pos(&FILL, &t).map(|k| k.to_string()).unwrap_or(t),
                        "protection" => if t == "true" { "0" } else { "1" }.into(),
                        "hidden" | "containsValue" | "hyperLink" | "bySelectedColumns" | "markNegatives" | "quickDrag" | "autoMarkIncomplete" | "markIncomplete" | "autoWidthCalculation" => bool_of(&t).into(),
                        "detailsUse" => pos(&["Cell", "Row", "WithoutProcessing"], &t).map(|k| k.to_string()).unwrap_or(t),
                        "columnSizeChange" => pos(&["Normal", "QuickChange"], &t).map(|k| k.to_string()).unwrap_or(t),
                        "pictureSizeMode" => pos(&PICTURE_SIZE, &t).map(|k| k.to_string()).unwrap_or(t),
                        "textPosition" => pos(&["Left", "Right", "Top", "Bottom", "OnTop", "Auto"], &t).map(|k| k.to_string()).unwrap_or(t),
                        "showEditMode" => pos(&["Auto", "AsInputField", "Regular"], &t).map(|k| k.to_string()).unwrap_or(t),
                        "highlightMode" => pos(&["Auto", "Cell", "Row", "DontHighlight"], &t).map(|k| k.to_string()).unwrap_or(t),
                        "pattern" => match t.as_str() {
                            "Solid" => "0".into(),
                            "WithoutPattern" => "-1".into(),
                            _ => t.strip_prefix("Pattern").map(String::from).unwrap_or(t),
                        },
                        _ => t,
                    };
                    set(&mut bits, b, tk(v));
                }
            }
        }
        if drawing && have_sides {
            set(&mut bits, 3, tk(sides.to_string()));
        }
        bits.sort_by_key(|(b, _)| *b);
        let mask: u64 = bits.iter().map(|(b, _)| 1u64 << b).sum();
        let mut v = vec![tk(mask.to_string())];
        v.extend(bits.into_iter().map(|(_, x)| x));
        Ok(l(v))
    }
    /// `<tag><v8:item><v8:lang/><v8:content/></v8:item>…</tag>` → {1, n, {lang, content}…}
    fn localized(&self, e: Option<&Element>, _tl: bool) -> B {
        let items: Vec<&Element> = e.map(|e| e.kids_named("item").collect()).unwrap_or_default();
        let mut v = vec![tk("1"), tk(items.len().to_string())];
        for it in items {
            v.push(l(vec![sv(txt(it, "lang")), sv(crlf(&raw_text(it.kid("content"))))]));
        }
        l(v)
    }
    fn type_pattern(&self, e: &Element) -> Result<B, String> {
        let mut v = vec![sv("Pattern")];
        let nq = e.kid("NumberQualifiers");
        let sq = e.kid("StringQualifiers");
        let dq = e.kid("DateQualifiers");
        for t in &e.children {
            match t.local.as_str() {
                "Type" => {
                    let text = t.text.trim();
                    let (ns, local) = t.qname(text);
                    v.push(match (ns.as_str(), local.as_str()) {
                        ("http://www.w3.org/2001/XMLSchema", "string") => {
                            let len = sq.map(|q| txt(q, "Length")).unwrap_or_default();
                            let fixed = sq.map(|q| txt(q, "AllowedLength")).as_deref() == Some("Fixed");
                            if (len.is_empty() || len == "0") && !fixed {
                                l(vec![sv("S")])
                            } else {
                                l(vec![sv("S"), tk(if len.is_empty() { "0".into() } else { len }), tk(if fixed { "0" } else { "1" })])
                            }
                        }
                        ("http://www.w3.org/2001/XMLSchema", "decimal") => {
                            let q = nq;
                            let g = |n: &str| q.map(|q| txt(q, n)).filter(|x| !x.is_empty()).unwrap_or_else(|| "0".into());
                            let sign = if q.map(|q| txt(q, "AllowedSign")).as_deref() == Some("Nonnegative") { "1" } else { "0" };
                            l(vec![sv("N"), tk(g("Digits")), tk(g("FractionDigits")), tk(sign)])
                        }
                        ("http://www.w3.org/2001/XMLSchema", "dateTime") => match dq.map(|q| txt(q, "DateFractions")).as_deref() {
                            Some("Date") => l(vec![sv("D"), sv("D")]),
                            Some("Time") => l(vec![sv("D"), sv("T")]),
                            _ => l(vec![sv("D")]),
                        },
                        ("http://www.w3.org/2001/XMLSchema", "boolean") => l(vec![sv("B")]),
                        (_, "Null") => l(vec![sv("L")]),
                        (_, "Type") => l(vec![sv("T")]),
                        (_, "ValueListType") => l(vec![sv("#"), tk(VALUE_LIST)]),
                        (ns, name) if ns == CONFIG_NS => {
                            let id = self.o.type_id.and_then(|f| f(name)).ok_or_else(|| format!("MXL: тип {name}"))?;
                            l(vec![sv("#"), tk(id)])
                        }
                        _ => return Err(format!("MXL: тип {text}")),
                    });
                }
                "TypeId" => v.push(l(vec![sv("#"), tk(t.text.trim())])),
                _ => {}
            }
        }
        Ok(l(v))
    }
    fn value(&self, e: &Element) -> Result<B, String> {
        if e.attrs.iter().any(|a| a.local == "nil" && a.value == "true") {
            return Ok(l(vec![sv("U")]));
        }
        let ty = xsi_type(e);
        let text = e.text.clone();
        Ok(match ty.as_str() {
            "xs:string" => l(vec![sv("S"), sv(crlf(&text))]),
            "xs:decimal" => l(vec![sv("N"), tk(text.trim())]),
            "xs:boolean" => l(vec![sv("B"), tk(bool_of(text.trim()))]),
            "xs:dateTime" => l(vec![sv("D"), tk(text.trim().replace(['-', 'T', ':'], ""))]),
            "v8:Null" => l(vec![sv("L")]),
            "v8:Structure" | "v8:Array" => {
                let structure = ty == "v8:Structure";
                let mut items = Vec::new();
                for ch in &e.children {
                    if structure && ch.local == "Property" {
                        let name = ch.attr("name").unwrap_or("").to_string();
                        let val = ch.kid("Value").map(|x| self.value(x)).transpose()?.unwrap_or(l(vec![sv("U")]));
                        items.push(l(vec![l(vec![sv("S"), sv(name)]), val]));
                    } else if !structure && ch.local == "Value" {
                        items.push(self.value(ch)?);
                    }
                }
                l(vec![sv("#"), tk(if structure { STRUCTURE } else { ARRAY }), B::counted(items)])
            }
            t => return Err(format!("MXL: значение {t}")),
        })
    }
    /// The fill type of a format (1 a parameter).
    fn fill_of(&self, f: usize) -> String {
        f.checked_sub(1).and_then(|k| self.formats.get(k)).map(|e| txt(e, "fillType")).unwrap_or_default()
    }
    fn cell(&mut self, e: &Element) -> Result<B, String> {
        let f: usize = txt(e, "f").parse().unwrap_or(0);
        let mut mask = 0u32;
        let mut parts: Vec<B> = Vec::new();
        let mut tail: Vec<B> = Vec::new();
        if has(e, "control") {
            return Err("MXL: элемент управления в ячейке пока не собирается".into());
        }
        if let Some(v) = e.kid("v") {
            mask |= 2;
            parts.push(self.value(v)?);
        }
        if let Some(r) = e.kid("r") {
            mask |= 4;
            parts.push(l(vec![sv("#"), tk(DETAIL_ROW), l(vec![tk(r.text.trim())])]));
        } else if let Some(d) = e.kid("d") {
            mask |= 4;
            parts.push(self.value(d)?);
        }
        if let Some(d) = e.kid("detailParameter") {
            mask |= 8;
            parts.push(sv(raw_text(Some(d))));
        }
        if let Some(d) = e.kid("pictureParameter") {
            mask |= 64;
            parts.push(sv(raw_text(Some(d))));
        }
        let text = if let Some(t) = e.kid("tfl") {
            Some((self.localized(Some(t), true), true))
        } else if let Some(p) = e.kid("parameter") {
            Some((l(vec![tk("1"), tk("1"), l(vec![sv(""), sv(raw_text(Some(p)))])]), false))
        } else {
            e.kid("tl").map(|t| (self.localized(Some(t), true), false))
        };
        let _ = self.fill_of(f);
        if let Some((t, _)) = &text {
            mask |= 16;
            parts.push(t.clone());
        }
        if let Some(n) = e.kid("note") {
            mask |= 32;
            let nt = self.localized(n.kid("text"), false);
            parts.push(nt);
            parts.push(tk("1"));
            parts.push(self.drawing(n, Some(true))?);
        }
        if let Some((t, tfl)) = text {
            if tfl {
                tail.push(tk("1"));
                tail.push(l(vec![tk("0"), t]));
            } else if self.ver >= 12 {
                // 8.3 (version 9) ends a text cell with its text: a trailing 0 there makes 8.5.4 refuse to export
                // the template («Ошибка формата потока», ST-37)
                tail.push(tk("0"));
            }
        }
        let mut v = vec![tk(mask.to_string()), self.fx(&f.to_string())];
        v.extend(parts);
        v.extend(tail);
        Ok(l(v))
    }
    fn drawing(&mut self, d: &Element, note: Option<bool>) -> Result<B, String> {
        let ty = txt(d, "drawingType");
        let legacy_layout = self.o.compatibility > 0 && self.o.compatibility <= 80308;
        // a chart without its settings in the XML: an empty chart of the platform
        let chart = match ty.as_str() {
            "Chart" | "GanttChart" => Some(ty == "GanttChart"),
            _ => None,
        };
        let kind = if chart.is_some() {
            "10"
        } else if note.is_some() && ty == "Text" && legacy_layout {
            "6"
        } else {
            drawing_kind(&ty).ok_or_else(|| format!("MXL: рисунок {ty} пока не собирается"))?
        };
        // the drawing's own cell
        let f: usize = txt(d, "formatIndex").parse().unwrap_or(0);
        let mut mask = 0u32;
        let mut parts = Vec::new();
        if let Some(v) = d.kid("value") {
            mask |= 2;
            parts.push(self.value(v)?);
        }
        if let Some(x) = d.kid("detailValue") {
            mask |= 4;
            parts.push(self.value(x)?);
        }
        if let Some(x) = d.kid("detailParameter") {
            mask |= 8;
            parts.push(sv(raw_text(Some(x))));
        }
        let text = if let Some(t) = d.kid("tfl") {
            Some((self.localized(Some(t), false), true))
        } else if let Some(p) = d.kid("parameter") {
            Some((l(vec![tk("1"), tk("1"), l(vec![sv(""), sv(raw_text(Some(p)))])]), false))
        } else {
            d.kid("text").map(|t| (self.localized(Some(t), false), false))
        };
        let mut tail = Vec::new();
        if let Some((t, tfl)) = text {
            mask |= 16;
            parts.push(t.clone());
            if tfl {
                tail.push(tk("1"));
                tail.push(l(vec![tk("0"), t]));
            } else if self.ver >= 12 {
                // as in a cell: 8.3 (version 9) ends the text of a drawing with the text itself (ST-37)
                tail.push(tk("0"));
            }
        }
        let mut cell = vec![tk(mask.to_string()), self.fx(&f.to_string())];
        cell.extend(parts);
        cell.extend(tail);
        let mut v = vec![l(cell), tk(kind)];
        for t in ["beginColumn", "beginRow", "beginColumnOffset", "beginRowOffset", "endColumn", "endRow", "endColumnOffset", "endRowOffset", "id"] {
            v.push(num(d, t, "0"));
        }
        match kind {
            "5" => {
                v.push(num(d, "pictureIndex", "0"));
                v.push(tk(pos(&PICTURE_SIZE, &txt(d, "pictureSize")).unwrap_or(0).to_string()));
            }
            "8" => {
                let kids: Vec<&Element> = d.kids_named("nestedDrawing").collect();
                v.push(tk(kids.len().to_string()));
                for k in kids {
                    v.push(self.drawing(k, None)?);
                }
            }
            "10" => {
                let gantt = chart == Some(true);
                v.push(tk(if gantt { "e5fdc112-5c84-4a16-9728-72b85692b6e2" } else { "a8b97779-1a4b-4059-b09c-807f86d2a461" }));
                match d.kid("object") {
                    None if !gantt && self.ver < 12 => v.push(chart_v9(default_chart(false))),
                    None => v.push(default_chart(gantt)),
                    Some(obj) => {
                        // the learned Gantt chart's own chart record serves a plain chart too
                        let base = if gantt {
                            default_chart(true)
                        } else if self.ver >= 12 {
                            default_chart85()
                        } else {
                            let g = default_chart(true);
                            let inner = g.list().and_then(|g| g.first()).and_then(|g| g.list()).and_then(|g| g.get(1)).and_then(|w| w.list()).and_then(|w| w.get(2)).cloned().ok_or("MXL: диаграмма")?;
                            l(vec![l(vec![tk("11")]), inner])
                        };
                        let color = |e: &Element| self.color_record(e, e.text.trim());
                        let font = |e: &Element| self.font_record(e);
                        v.push(crate::to_bin::chart::chart_record(obj, &base, gantt, &color, &font).map_err(|e| format!("MXL: {e}"))?);
                    }
                }
            }
            _ => {}
        }
        v.push(tk(bool_of(&txt(d, "autoSize"))));
        Ok(l(v))
    }
    fn group(&self, g: &Element, level: usize) -> Result<B, String> {
        let b = num(g, "b", "0");
        let e = if has(g, "e") { num(g, "e", "0") } else { b.clone() };
        let title = match g.kid("t") {
            Some(t) => self.localized(Some(t), false),
            None => l(vec![tk("1"), tk("0")]),
        };
        let o = if txt(g, "o") == "false" { "1" } else { "0" };
        let gv = pos(&["Auto", "Begin", "End"], &txt(g, "g")).unwrap_or(0);
        Ok(l(vec![b, e, tk(level.to_string()), title, tk(o), tk(gv.to_string())]))
    }
    fn picture(&self, p: &Element) -> Result<B, String> {
        let r = self.picture_record(p)?;
        // 8.5 has no cell before the last one ("Ошибка формата потока" with it, ED-8c); 8.3 has it only after the
        // data of a picture of its own (`{4,3,…,{data},0,""}`): a reference or an empty picture has 9 cells there too,
        // with 10 the platform 8.5 loads the stream but cannot export it (ST-37)
        let own_data = matches!(&r, B::L(v) if v.get(1).is_some_and(|t| matches!(t, B::T(x) if x == "3")));
        Ok(match r {
            B::L(mut v) if v.len() == 10 && (self.o.format == "85" || !own_data) => {
                v.remove(8);
                B::L(v)
            }
            r => r,
        })
    }
    fn picture_record(&self, p: &Element) -> Result<B, String> {
        let t = p.attr("t");
        let tx = p.attr("tx");
        let ty = p.attr("ty");
        let (x, y) = match (tx, ty) {
            (Some(x), Some(y)) => (tk(x), tk(y)),
            _ => (tk("-1"), tk("-1")),
        };
        let transparent = if t == Some("false") { "0" } else { "1" };
        if let Some(r) = p.attr("ref") {
            let name = r.strip_prefix("v8ui:").unwrap_or(r);
            let refv: Vec<B> = if let Some(id) = r.strip_prefix("0:") {
                vec![tk("0"), tk(id)]
            } else if let Some(s) = crate::to_bin::form::props::STD_PIC.get(name) {
                s.iter().map(|x| tk(x.as_str())).collect()
            } else if name == "Chart" {
                vec![tk("0"), tk("f3c1376a-d2ee-46c4-9e44-aa2f7dae31c4")]
            } else if let Some(id) = self.id_of(&format!("CommonPicture.{name}")) {
                vec![tk("0"), tk(id)]
            } else if name.len() == 36 && name.chars().filter(|c| *c == '-').count() == 4 {
                vec![tk("0"), tk(name)]
            } else {
                return Err(format!("MXL: картинка {r}"));
            };
            return Ok(l(vec![tk("4"), tk("1"), l(refv), sv(""), x, y, tk(transparent), tk("0"), tk("0"), sv("")]));
        }
        if let Some(u) = p.attr("url") {
            return Ok(l(vec![tk("4"), tk("2"), l(vec![tk("0")]), sv(u), x, y, tk(transparent), tk("0"), tk("0"), sv("")]));
        }
        let data: String = p.text.chars().filter(|c| !c.is_whitespace()).collect();
        if data.is_empty() {
            return Ok(l(vec![tk("4"), tk("0"), l(vec![tk("0")]), sv(""), tk("-1"), tk("-1"), tk("1"), tk("0"), tk("0"), sv("")]));
        }
        let tail = p.text.trim_start().ends_with('\n') || p.text.ends_with('\r');
        let blob = if tail { format!("{data}\r\n") } else { data };
        Ok(l(vec![tk("4"), tk("3"), l(vec![tk("0")]), sv(""), x, y, tk(transparent), l(vec![B::B64(blob)]), tk("0"), sv("")]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    /// The corpus of Template.xml with their raw streams: build each, read it back, compare.
    /// `MXL_LIST=…/list.tsv cargo test -p onec-convert --release mxl_corpus -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn mxl_corpus() {
        let Ok(list) = std::env::var("MXL_LIST") else { return };
        let base = std::path::Path::new(&list).parent().unwrap().parent().unwrap().to_path_buf();
        let out_dir = std::path::Path::new(&list).parent().unwrap().join("out");
        let _ = std::fs::create_dir_all(&out_dir);
        let text = std::fs::read_to_string(&list).unwrap();
        let mut stats: HashMap<String, (usize, usize)> = HashMap::new();
        let mut errors: HashMap<String, usize> = HashMap::new();
        let only = std::env::var("MXL_ONLY").ok();
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            let (corp, xml_path) = (f[0], f[1]);
            if only.as_deref().is_some_and(|o| !xml_path.contains(o)) {
                continue;
            }
            let src = std::fs::read_to_string(base.join(xml_path)).unwrap();
            let (format, compat) = if corp == "demo" { ("85", 80501) } else { ("83", 80316) };
            let names: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
            let types: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
            let fake = |m: &RefCell<HashMap<String, String>>, n: &str| -> Option<String> {
                let mut m = m.borrow_mut();
                if let Some((id, _)) = m.iter().find(|(_, v)| *v == n) {
                    return Some(id.clone());
                }
                let id = format!("{:08x}-0000-4000-8000-{:012x}", m.len() + 1, n.len());
                m.insert(id.clone(), n.to_string());
                Some(id)
            };
            let id_of = |n: &str| fake(&names, n);
            let type_id = |n: &str| fake(&types, n);
            let opts = MxlBuildOpts { format: format.into(), compatibility: compat, version: String::new(), id_of: Some(&id_of), type_id: Some(&type_id) };
            let e = stats.entry(corp.to_string()).or_default();
            e.0 += 1;
            let built = match spreadsheet_stream(&src, &opts) {
                Ok(b) => b,
                Err(err) => {
                    *errors.entry(err.chars().take(60).collect()).or_default() += 1;
                    continue;
                }
            };
            let names = names.into_inner();
            let types = types.into_inner();
            let ropts = crate::from_bin::mxl::MxlOpts { format: format.into(), names: Some(&names), parent_names: None, types: Some(&types), compatibility: compat, pivot_appearance: false, version: String::new() };
            match crate::from_bin::mxl::spreadsheet_xml(&built, &ropts) {
                Ok((back, _)) if back == src => e.1 += 1,
                Ok((back, _)) => {
                    let a: Vec<&str> = src.lines().collect();
                    let b: Vec<&str> = back.lines().collect();
                    let k = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
                    let key = format!("diff: {}", a.get(k).map(|s| s.trim()).unwrap_or("<end>").chars().take(50).collect::<String>());
                    *errors.entry(key).or_default() += 1;
                    let name = xml_path.replace('/', "_");
                    let _ = std::fs::write(out_dir.join(format!("{name}.back.xml")), &back);
                    let _ = std::fs::write(out_dir.join(format!("{name}.bin")), &built);
                }
                Err(err) => *errors.entry(format!("read: {err}")).or_default() += 1,
            }
        }
        for (k, (n, ok)) in &stats {
            println!("{k}: {ok}/{n}");
        }
        let mut ev: Vec<_> = errors.into_iter().collect();
        ev.sort_by_key(|e| std::cmp::Reverse(e.1));
        for (k, n) in ev.iter().take(40) {
            println!("{n:5} {k}");
        }
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;
    /// ED-8c, ST-37: a picture of a template has 9 cells in 8.5 and in 8.3 (as the platform 8.3 writes it); with 10
    /// the platform 8.5 loads the configuration but cannot export it: «Ошибка формата потока».
    #[test]
    fn empty_picture_by_format() {
        let p = crate::tree::parse::parse("<picture/>").unwrap();
        let p = &p;
        let cells = |format: &str| {
            let o = MxlBuildOpts { format: format.into(), compatibility: 0, version: String::new(), id_of: None, type_id: None };
            let c = C { o: &o, lang: String::new(), formats: vec![], lines: vec![], fonts: vec![], colors: vec![], number_formats: vec![], types: vec![], controls: vec![], masks: vec![], extra_ids: vec![], fmap: vec![], ver: 12 };
            crate::to_bin::brace::write_compact(&c.picture(p).unwrap())
        };
        assert_eq!(cells("85"), r#"{4,0,{0},"",-1,-1,1,0,""}"#);
        assert_eq!(cells("83"), r#"{4,0,{0},"",-1,-1,1,0,""}"#);
        // a picture of its own keeps the cell after its data in 8.3 (the platform 8.3 writes it so)
        let own = crate::tree::parse::parse(r#"<picture t="false">iVBORw0KGgo=</picture>"#).unwrap();
        let o = MxlBuildOpts { format: "83".into(), compatibility: 0, version: String::new(), id_of: None, type_id: None };
        let c = C { o: &o, lang: String::new(), formats: vec![], lines: vec![], fonts: vec![], colors: vec![], number_formats: vec![], types: vec![], controls: vec![], masks: vec![], extra_ids: vec![], fmap: vec![], ver: 9 };
        let w = crate::to_bin::brace::write_compact(&c.picture(&own).unwrap());
        assert!(w.starts_with("{4,3,{0},\"\",-1,-1,0,{") && w.ends_with("},0,\"\"}"), "{w}");
    }
}

#[cfg(test)]
mod chart_tests {
    #[test]
    fn default_charts_parse() {
        let c = super::default_chart(false);
        let g = super::default_chart(true);
        let (c, g) = (crate::to_bin::brace::write(&c), crate::to_bin::brace::write(&g));
        assert!(c.contains("{11}") && c.contains("{70,"), "{}", &c[..40]);
        assert!(g.contains("{17,") && g.contains("{73,"), "{}", &g[..40]);
    }
}

#[cfg(test)]
mod text_cell_tests {
    /// ST-37: 8.3 (version 9) ends a text cell with its text; 8.5 (version 12) adds a 0.
    #[test]
    fn empty_chart_of_8_3_ends_with_an_empty_item() {
        let w = crate::to_bin::brace::write_compact(&super::chart_v9(super::default_chart(false)));
        assert!(w.starts_with("{{11},{70,") && w.ends_with("{0,0,0,0},0,}}"), "{}", &w[w.len() - 40..]);
        let w = crate::to_bin::brace::write_compact(&super::default_chart(false));
        assert!(w.ends_with("{0,0,0,0},0}}"), "{}", &w[w.len() - 40..]);
    }
    #[test]
    fn text_cell_tail_follows_version() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<document xmlns="http://v8.1c.ru/8.2/data/spreadsheet" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
	<languageSettings><currentLanguage>ru</currentLanguage><defaultLanguage>ru</defaultLanguage>
		<languageInfo><id>ru</id><code>Русский</code><description>Русский</description></languageInfo></languageSettings>
	<columns><size>1</size></columns>
	<rowsItem><index>0</index><row><c><c><f>0</f><tl><v8:item><v8:lang>ru</v8:lang><v8:content>Текст</v8:content></v8:item></tl>
		<note><drawingType>Comment</drawingType><id>0</id><formatIndex>0</formatIndex>
			<text><v8:item><v8:lang>ru</v8:lang><v8:content>Примечание</v8:content></v8:item></text>
			<beginRow>0</beginRow><beginRowOffset>0</beginRowOffset><endRow>0</endRow><endRowOffset>0</endRowOffset>
			<beginColumn>0</beginColumn><beginColumnOffset>0</beginColumnOffset><endColumn>0</endColumn><endColumnOffset>0</endColumnOffset>
			<autoSize>false</autoSize><pictureSize>Stretch</pictureSize></note></c></c></row></rowsItem>
	<templateMode>true</templateMode>
	<defaultFormatIndex>1</defaultFormatIndex>
	<height>1</height>
	<vgRows>1</vgRows>
	<format><width>72</width></format>
</document>"#;
        let build = |format: &str| {
            let o = super::MxlBuildOpts { format: format.into(), compatibility: 0, version: "2.20".into(), id_of: None, type_id: None };
            let b = super::spreadsheet_stream(xml, &o).unwrap();
            String::from_utf8_lossy(&b[13..]).replace(['\r', '\n'], "")
        };
        let (v9, v12) = (build("83"), build("85"));
        assert!(v9.starts_with("\u{feff}{8,1,9,") && v9.contains(r#"{"ru","Текст"}}"#) && !v9.contains(r#"{"ru","Текст"}},0}"#), "{v9}");
        assert!(v12.starts_with("\u{feff}{8,1,12,") && v12.contains(r#"1,{{16,0,{1,1,{"ru","Примечание"}},0},6,"#), "{v12}");
        // the text of a drawing (here a comment) follows the same rule
        assert!(v9.contains(r#"{"ru","Примечание"}}}"#) && !v9.contains(r#"{"ru","Примечание"}},0}"#), "{v9}");
        assert!(v12.contains(r#"{"ru","Примечание"}},0}"#), "{v12}");
    }
}
