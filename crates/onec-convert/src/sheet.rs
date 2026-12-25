//! A spreadsheet document (табличный документ) for the eye: cells with text and look, column widths, merged
//! cells, named areas. Read from a template's XML (Template.xml of a dump) or from a template's own bytes
//! (a stream of a .cf, a standalone .mxl in the brace form), through `from_bin::mxl` to the same XML (ST-39d).
use crate::tree::parse::{parse_with_xmlns, Element};
use anyhow::{anyhow, Context, Result};
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    /// font size in points (0 = the default)
    pub size: f32,
    /// 0 left, 1 center, 2 right
    pub align: u8,
    pub border: bool,
    /// width of a column format (1C units, about a pixel at 100 %)
    pub width: f32,
    /// row height (points)
    pub height: f32,
    pub parameter: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cell {
    pub col: usize,
    pub text: String,
    /// The cell is filled from this parameter (`[Номер]`) or template (`<…>`).
    pub parameter: Option<String>,
    pub look: Look,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub index: usize,
    pub cells: Vec<Cell>,
    pub height: f32,
    /// the column set of the row (None = the main one)
    pub columns: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Merge {
    pub row: usize,
    pub col: usize,
    /// rows and columns the merged cell covers (at least 1)
    pub rows: usize,
    pub cols: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Area {
    pub name: String,
    pub rows: (usize, usize),
    pub cols: Option<(usize, usize)>,
}

#[derive(Clone, Debug, Default)]
pub struct Sheet {
    /// widths of columns by set (None = main), index → width
    pub widths: HashMap<Option<String>, HashMap<usize, f32>>,
    pub default_width: f32,
    pub rows: Vec<Row>,
    pub height: usize,
    /// columns of the main set as the document declares them
    pub size: usize,
    pub merges: Vec<Merge>,
    pub areas: Vec<Area>,
}

impl Sheet {
    pub fn width(&self, set: &Option<String>, col: usize) -> f32 {
        self.widths.get(set).and_then(|w| w.get(&col)).copied().unwrap_or(self.default_width)
    }
    /// Columns that have something: cells, merged cells, named areas, the declared size.
    pub fn columns(&self) -> usize {
        let cells = self.rows.iter().flat_map(|r| r.cells.iter().map(|c| c.col + 1)).max().unwrap_or(0);
        let merges = self.merges.iter().map(|m| m.col + m.cols).max().unwrap_or(0);
        let areas = self.areas.iter().filter_map(|a| a.cols.map(|c| c.1 + 1)).max().unwrap_or(0);
        cells.max(merges).max(areas).max(self.size)
    }
}

fn num<T: std::str::FromStr>(e: &Element, k: &str) -> Option<T> {
    e.kid_text(k).and_then(|t| t.trim().parse().ok())
}

/// Text of a `<tl>` (several languages): Russian first, else the first one.
fn ml(e: &Element) -> String {
    let items: Vec<(&str, &str)> = e
        .kids_named("item")
        .map(|i| (i.kid_text("lang").unwrap_or(""), i.kid_text("content").unwrap_or("")))
        .collect();
    items.iter().find(|(l, _)| *l == "ru").or(items.first()).map(|(_, c)| c.to_string()).unwrap_or_default()
}

/// Reads the XML of a spreadsheet document.
pub fn from_xml(text: &str) -> Result<Sheet> {
    let root = parse_with_xmlns(text.trim_start_matches('\u{feff}'))?;
    if root.local != "document" {
        return Err(anyhow!("это не табличный документ (корень <{}>)", root.local));
    }
    let fonts: Vec<&Element> = root.kids_named("font").collect();
    let formats: Vec<Look> = root
        .kids_named("format")
        .map(|f| {
            let mut l = Look::default();
            if let Some(font) = num::<usize>(f, "font").and_then(|i| fonts.get(i)) {
                l.bold = font.attr("bold") == Some("true");
                l.italic = font.attr("italic") == Some("true");
                l.underline = font.attr("underline") == Some("true");
                l.size = font.attr("height").and_then(|h| h.parse().ok()).unwrap_or(0.0);
            }
            l.align = match f.kid_text("horizontalAlignment") {
                Some("Center") => 1,
                Some("Right") => 2,
                _ => 0,
            };
            l.border = f.kid("border").is_some() || f.kid("leftBorder").is_some() || f.kid("topBorder").is_some();
            l.width = num(f, "width").unwrap_or(0.0);
            l.height = num(f, "height").unwrap_or(0.0);
            l.parameter = matches!(f.kid_text("fillType"), Some("Parameter") | Some("Template"));
            l
        })
        .collect();
    // formats are numbered from 1; 0 = none
    let fmt = |i: Option<usize>| i.filter(|&i| i > 0).and_then(|i| formats.get(i - 1)).cloned();
    let mut s = Sheet { default_width: 72.0, ..Default::default() };
    if let Some(d) = fmt(num(&root, "defaultFormatIndex")) {
        if d.width > 0.0 {
            s.default_width = d.width;
        }
    }
    for cols in root.kids_named("columns") {
        let id = cols.kid_text("id").map(str::to_string);
        if id.is_none() {
            s.size = num(cols, "size").unwrap_or(0);
        }
        let w = s.widths.entry(id).or_default();
        for it in cols.kids_named("columnsItem") {
            let (Some(i), Some(c)) = (num::<usize>(it, "index"), it.kid("column")) else { continue };
            if let Some(f) = fmt(num(c, "formatIndex")) {
                if f.width > 0.0 {
                    w.insert(i, f.width);
                }
            }
        }
    }
    for it in root.kids_named("rowsItem") {
        let Some(index) = num::<usize>(it, "index") else { continue };
        let Some(row) = it.kid("row") else { continue };
        if row.kid_text("empty") == Some("true") {
            continue;
        }
        let row_look = fmt(num(row, "formatIndex")).unwrap_or_default();
        let mut r = Row { index, height: row_look.height, columns: row.kid_text("columnsID").map(str::to_string), cells: Vec::new() };
        let mut col = 0usize;
        for c in row.kids_named("c") {
            if let Some(i) = num::<usize>(c, "i") {
                col = i;
            }
            if let Some(inner) = c.kid("c") {
                let mut look = fmt(num(inner, "f")).unwrap_or_else(|| row_look.clone());
                let text = inner.kid("tl").map(ml).unwrap_or_default();
                let parameter = inner.kid_text("parameter").map(str::to_string);
                if parameter.is_some() {
                    look.parameter = true;
                }
                if !text.is_empty() || parameter.is_some() || look.border {
                    r.cells.push(Cell { col, text, parameter, look });
                }
            }
            col += 1;
        }
        s.rows.push(r);
    }
    s.height = num(&root, "height").unwrap_or_else(|| s.rows.last().map_or(0, |r| r.index + 1));
    for m in root.kids_named("merge") {
        s.merges.push(Merge {
            row: num(m, "r").unwrap_or(0),
            col: num(m, "c").unwrap_or(0),
            rows: num::<usize>(m, "h").unwrap_or(0) + 1,
            cols: num::<usize>(m, "w").unwrap_or(0) + 1,
        });
    }
    for n in root.kids_named("namedItem") {
        let Some(a) = n.kid("area") else { continue };
        let name = n.kid_text("name").unwrap_or("").to_string();
        let rows = (num(a, "beginRow").unwrap_or(0), num(a, "endRow").unwrap_or(0));
        let cols = match a.kid_text("type") {
            Some("Rectangle") => Some((num(a, "beginColumn").unwrap_or(0), num(a, "endColumn").unwrap_or(0))),
            _ => None,
        };
        s.areas.push(Area { name, rows, cols });
    }
    Ok(s)
}

/// Reads a template: the XML form, or the template's own bytes (brace form, as in a .cf or a saved .mxl).
pub fn from_bytes(b: &[u8]) -> Result<Sheet> {
    let head = String::from_utf8_lossy(&b[..b.len().min(64)]);
    if head.trim_start_matches('\u{feff}').trim_start().starts_with('<') {
        return from_xml(&String::from_utf8_lossy(b));
    }
    let opts = crate::from_bin::mxl::MxlOpts { format: "83".into(), ..Default::default() };
    let (xml, _) = crate::from_bin::mxl::spreadsheet_xml(b, &opts).map_err(|e| anyhow!("табличный документ не прочитан: {e}"))?;
    from_xml(&xml)
}

pub fn from_file(path: &Path) -> Result<Sheet> {
    let b = std::fs::read(path).with_context(|| format!("не читается {}", path.display()))?;
    from_bytes(&b).with_context(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<document xmlns="http://v8.1c.ru/8.2/data/spreadsheet" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
<columns><size>3</size><columnsItem><index>1</index><column><formatIndex>1</formatIndex></column></columnsItem></columns>
<rowsItem><index>0</index><row><empty>true</empty></row></rowsItem>
<rowsItem><index>1</index><row><formatIndex>2</formatIndex>
 <c><i>1</i><c><f>0</f><tl><v8:item><v8:lang>en</v8:lang><v8:content>Issue</v8:content></v8:item><v8:item><v8:lang>ru</v8:lang><v8:content>Расход товара</v8:content></v8:item></tl></c></c>
 <c><c><f>3</f><parameter>Номер</parameter></c></c>
</row></rowsItem>
<height>2</height>
<merge><r>1</r><c>1</c><w>1</w></merge>
<namedItem xsi:type="NamedItemCells"><name>Шапка</name><area><type>Rows</type><beginRow>1</beginRow><endRow>1</endRow></area></namedItem>
<font faceName="Arial" height="16" bold="true" italic="false" underline="false" strikeout="false" kind="Absolute" scale="100"/>
<format><width>120</width></format>
<format><font>0</font><height>18</height></format>
<format><horizontalAlignment>Right</horizontalAlignment><fillType>Parameter</fillType></format>
</document>"#;

    #[test]
    fn reads_cells_formats_merges() {
        let s = from_xml(T).unwrap();
        assert_eq!(s.width(&None, 1), 120.0);
        assert_eq!(s.width(&None, 0), 72.0);
        assert_eq!(s.rows.len(), 1);
        let r = &s.rows[0];
        assert_eq!(r.index, 1);
        assert_eq!(r.cells[0].text, "Расход товара");
        assert!(r.cells[0].look.bold && r.cells[0].look.size == 16.0, "the row's format when the cell has none");
        assert_eq!((r.cells[1].col, r.cells[1].parameter.as_deref(), r.cells[1].look.align), (2, Some("Номер"), 2));
        assert_eq!(s.merges, vec![Merge { row: 1, col: 1, rows: 1, cols: 2 }]);
        assert_eq!(s.areas[0], Area { name: "Шапка".into(), rows: (1, 1), cols: None });
        assert_eq!(s.columns(), 3);
        assert!(from_xml("<a/>").is_err());
    }
}
