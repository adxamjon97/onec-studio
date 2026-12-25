//! A chart's settings (`<object xsi:type="Chart|GanttChart">` of a spreadsheet drawing) → its record:
//! the reverse of from_bin/chart.rs. The record is written over a learned one (data/mxl-chart-default.txt):
//! every value the XML holds is set at its cell, the cells the export does not show keep the learned
//! value. A cell that already reads as the XML says is kept as it is (the same colour or font written
//! another way). Only the shape of the learned record is written: a chart with series, points or
//! values of its own is not built yet.
use crate::to_bin::brace::B;
use crate::tree::parse::Element;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

type R<T> = Result<T, String>;
pub type Enc<'a> = &'a dyn Fn(&Element) -> R<B>;

static SCHEMA: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("../../data/chart-schema.json")).expect("chart schema"));

const SERIES: &str = "color line marker text strIsChanged expand indicator id valInfo key colorPriority";

fn tk(v: impl Into<String>) -> B {
    B::T(v.into())
}
fn l(v: Vec<B>) -> B {
    B::L(v)
}
fn tok(b: Option<&B>) -> String {
    match b {
        Some(B::T(t)) => t.clone(),
        Some(B::S(s)) => s.clone(),
        _ => String::new(),
    }
}
fn list_mut(b: &mut B) -> R<&mut Vec<B>> {
    match b {
        B::L(v) => Ok(v),
        _ => Err("диаграмма: ожидался список".into()),
    }
}
fn kids(el: &Element) -> impl Iterator<Item = &Element> {
    el.children.iter()
}
fn text(el: &Element) -> String {
    el.text.trim().to_string()
}
fn kid<'a>(el: &'a Element, n: &str) -> Option<&'a Element> {
    el.children.iter().find(|c| c.local == n)
}
fn num_eq(a: &str, b: &str) -> bool {
    a == b || matches!((a.parse::<f64>(), b.parse::<f64>()), (Ok(x), Ok(y)) if x == y)
}
fn enum_code(ty: &str, name: &str) -> R<String> {
    SCHEMA["enums"][ty]
        .as_object()
        .and_then(|m| m.iter().find(|(_, v)| v.as_str() == Some(name)))
        .map(|(k, _)| k.clone())
        .ok_or_else(|| format!("диаграмма: {ty} {name}"))
}
/// A decimal text divided by 100, digit by digit (7 → 0.07, not 0.07000000000000001).
fn div100(t: &str) -> String {
    let (neg, t) = t.strip_prefix('-').map_or((false, t), |r| (true, r));
    let (int, frac) = t.split_once('.').unwrap_or((t, ""));
    let int = format!("{int:0>3}");
    let (a, b) = int.split_at(int.len() - 2);
    let a = a.trim_start_matches('0');
    let frac = format!("{b}{frac}");
    let frac = frac.trim_end_matches('0');
    let out = match (a.is_empty(), frac.is_empty()) {
        (true, true) => "0".to_string(),
        (true, false) => format!("0.{frac}"),
        (false, true) => a.to_string(),
        (false, false) => format!("{a}.{frac}"),
    };
    if neg && out != "0" { format!("-{out}") } else { out }
}
fn boolean(el: &Element) -> B {
    tk(if text(el) == "true" { "1" } else { "0" })
}

/// A colour as the export writes it (from_bin/chart.rs W.color_text).
fn color_text(x: &B) -> Option<String> {
    let c = crate::from_bin::mxl::color_text_with(x, &HashMap::new());
    if c.is_none() {
        let l = x.list()?;
        let first = l.get(2).and_then(|v| v.list()).and_then(|v| v.first());
        if tok(l.get(1)) == "4" && tok(l.get(3)) != "5" && tok(first) == "0" {
            return Some("auto".into());
        }
    }
    c
}

struct Cx<'a> {
    color: Enc<'a>,
    font: Enc<'a>,
    /// the record is of 8.5 (75): colours and fonts in their 8.5 cells
    v85: bool,
}

impl Cx<'_> {
    fn from85(&self, c: &B) -> B {
        if self.v85 { crate::from_bin::planner::from85(c) } else { c.clone() }
    }
    fn to85(&self, c: B) -> B {
        if self.v85 { crate::from_bin::planner::to85(c) } else { c }
    }
    /// The value of `el` typed `ty`, written over the learned value `old`.
    fn typed(&self, ty: &str, el: &Element, old: Option<&B>) -> R<B> {
        let empty = HashMap::new();
        if SCHEMA["enums"].get(ty).is_some() {
            return Ok(tk(enum_code(ty, &text(el))?));
        }
        Ok(match ty {
            "EBoolean" => boolean(el),
            "EString" => B::S(el.text.clone()),
            "EInt" | "ELong" | "EFloat" | "EDouble" | "EBigDecimal" | "Uuid" => {
                let t = text(el);
                match old {
                    Some(o) if num_eq(&tok(Some(o)), &t) => o.clone(),
                    _ => tk(t),
                }
            }
            "Color" => {
                let t = text(el);
                if let Some(o) = old.filter(|o| color_text(&self.from85(o)).as_deref() == Some(t.as_str())) {
                    return Ok(o.clone());
                }
                self.to85((self.color)(el)?)
            }
            "Font" => {
                let mut want: Vec<(String, String)> = el.attrs.iter().filter(|a| !a.name.starts_with("xmlns")).map(|a| (a.name.clone(), a.value.clone())).collect();
                want.sort();
                if let Some(o) = old {
                    let have = crate::from_bin::mxl::font_text_with(&self.from85(o), &empty).unwrap_or_else(|| " kind=\"AutoFont\"".into());
                    let mut got: Vec<(String, String)> = crate::re!(r#"(\w+)="([^"]*)""#).captures_iter(&have).map(|m| (m[1].to_string(), m[2].to_string())).collect();
                    got.sort();
                    if got == want {
                        return Ok(o.clone());
                    }
                }
                self.to85((self.font)(el)?)
            }
            "LocalStringMapEntry" => {
                let items: Vec<&Element> = kids(el).filter(|c| c.local == "item").collect();
                let mut v = vec![tk("1"), tk(items.len().to_string())];
                for i in items {
                    v.push(l(vec![B::S(kid(i, "lang").map(text).unwrap_or_default()), B::S(kid(i, "content").map(|c| c.text.clone()).unwrap_or_default())]));
                }
                l(v)
            }
            "ChartLine" => {
                let style = kid(el, "style").map(text).unwrap_or_else(|| "None".into());
                let mut v = match old {
                    Some(B::L(o)) if o.len() == 8 => o.clone(),
                    _ => ["4", "0", "", "0", "1", "0", "e5cabe59-d992-4d31-8086-3116931aff81", "0"].iter().map(|x| tk(*x)).collect(),
                };
                v[2] = l(vec![tk("0")]);
                v[3] = tk(enum_code("ChartLineType", &style)?);
                v[4] = tk(el.attr("width").unwrap_or("1"));
                v[7] = tk(if el.attr("gap") == Some("true") { "1" } else { "0" });
                l(v)
            }
            "Border" => {
                let code = match kid(el, "style").map(text).unwrap_or_default().as_str() {
                    "WithoutBorder" => "0",
                    "Single" => "1",
                    "Embossed" => "2",
                    "Indented" => "3",
                    "Underline" => "4",
                    "Overline" => "7",
                    "Double" => "200",
                    s => return Err(format!("диаграмма: рамка {s}")),
                };
                let mut v = match old {
                    Some(B::L(o)) if o.len() >= 5 => o.clone(),
                    _ => ["3", "0", "", "0", "0", "0", "48312c09-257f-4b29-b280-284dd89efc1e"].iter().map(|x| tk(*x)).collect(),
                };
                v[2] = l(vec![tk("0")]);
                v[3] = tk(code);
                v[4] = tk(el.attr("width").unwrap_or("0"));
                l(v)
            }
            t => return Err(format!("диаграмма: тип {t}")),
        })
    }
}

/// The cells of a chart record by name (the reading order of from_bin/chart.rs, records 71 and later).
struct Layout {
    at: HashMap<String, usize>,
    ex: Option<usize>,
    ex_more: Option<usize>,
    rects: usize,
    modes: usize,
}

fn layout(a: &[B]) -> R<Layout> {
    let bad = || "диаграмма: запись незнакомого вида".to_string();
    let v: u32 = tok(a.first()).parse().map_err(|_| bad())?;
    if v < 71 {
        return Err(bad());
    }
    let mut at = HashMap::new();
    let mut i = 1usize;
    let fields = |at: &mut HashMap<String, usize>, i: &mut usize, names: &str| {
        for k in names.split(' ') {
            at.insert(k.to_string(), *i);
            *i += 1;
        }
    };
    fields(&mut at, &mut i, "seriesCurId pointsCurId isSeriesDesign realSeriesCount");
    let n = |at: &HashMap<String, usize>, k: &str| tok(a.get(at[k])).parse::<usize>().unwrap_or(0);
    let s_d = tok(a.get(at["isSeriesDesign"])) == "1";
    let ns = n(&at, "realSeriesCount");
    let mut ex = None;
    if s_d {
        i += 11 * ns;
        ex = Some(i);
        i += 11;
    }
    fields(&mut at, &mut i, "isPointsDesign realPointCount");
    let p_d = tok(a.get(at["isPointsDesign"])) == "1";
    let np = if p_d { n(&at, "realPointCount") } else { 0 };
    i += 11 * np;
    fields(&mut at, &mut i, "curSeries curPoint chartType circleLabelType labelsDelimiter labelsLocation lbFormat lbpFormat labelsColor circleExpandMode chart3Dcrd");
    fields(&mut at, &mut i, "title isShowTitle isShowLegend ttlBorder ttlBorderColor lgBorder lgBorderColor chBorder chBorderColor transparent bkgColor isTrnspTtl ttlColor isTrnspLeg legColor isTrnspCh chColor ttlTxtColor legTxtColor chTxtColor ttlFont legFont chFont isShowScale");
    fields(&mut at, &mut i, "isShowScaleVL isShowSeriesScale isShowPointsScale isShowValuesScale vsFormat xLabelsSwitch");
    fields(&mut at, &mut i, "scaleLine scaleColor isAutoSeriesName isAutoPointName maxMode maxSeries maxSeriesPrc spaceMode baseVal isOutline realPiePoint realStockSeries isLight isGradient isTransposition hideBaseVal dataTable dtVerLines dtHorLines dtHAlign dtFormat dtKeys isTransposed autoTransposition legendScrollEnable");
    fields(&mut at, &mut i, "surfaceColor radarScaleType gaugeValuesPresentation gaugeQualityBands beginGaugeAngle endGaugeAngle gaugeThickness gaugeLabelsLocation gaugeLabelsArcDirection gaugeBushThickness gaugeBushColor autoMaxValue userMaxValue autoMinValue userMinValue elementsIsInit");
    i += 13;
    fields(&mut at, &mut i, "borderColor border dataSourceDescription isDataSourceMode");
    if tok(a.get(at["isDataSourceMode"])) != "1" {
        fields(&mut at, &mut i, "isRandomizedNewValues");
        i += 3 * ns * np;
    }
    fields(&mut at, &mut i, "paletteKind xLabelsOrientation labelsFont transparentLabelsBkg labelsBkgColor labelsBorder labelsBorderColor titleIsInit legendIsInit chartIsInit");
    fields(&mut at, &mut i, "splineMode multiStageLinkMode splineStrain funnelNeckHeightPercent funnelNeckWidthPercent funnelGapSumPercent multiStageLinkLine multiStageLinkColor translucenceMode opacity animation rebuildTime");
    i += 1;
    let nt: usize = tok(a.get(i)).parse().map_err(|_| bad())?;
    i += 1 + nt;
    let all = if s_d { ns + 1 } else { 0 };
    i += all;
    fields(&mut at, &mut i, "seriesOrderInLegend valuesAxis pointsAxis pointsAxisValuesSource pointsAxisSeries bubbleSizeValueSource bubbleSizeCommonSeries bubbleSizing defaultBubbleSize minBubbleSize maxBubbleSize bubbleChartNegativeValuesShowMode pointsConnection pointsScale valuesScale seriesScale barChartPointsOrder gradientPaletteMaxColors gradientPaletteStartColor gradientPaletteEndColor");
    let nc: usize = tok(a.get(i)).parse().map_err(|_| bad())?;
    i += 1 + nc + np;
    let ex_more = s_d.then_some(i + ns);
    i += all + 12;
    fields(&mut at, &mut i, "plotAreaPlacement legendPlacement titleAreaPlacement");
    let rects = i;
    i += 12;
    fields(&mut at, &mut i, "valuesReferenceLines valuesReferenceBands pointsReferenceLines pointsReferenceBands palette bandsPalette");
    i += 2;
    let modes = i;
    i += 2;
    fields(&mut at, &mut i, "selectionMode");
    if i > a.len() {
        return Err(bad());
    }
    Ok(Layout { at, ex, ex_more, rects, modes })
}

/// `<chart>` of the settings over the learned chart record `base`.
fn chart(cx: &Cx, el: &Element, base: &B) -> R<B> {
    let mut rec = base.clone();
    let a = list_mut(&mut rec)?;
    let lay = layout(a)?;
    let count = |k: &str| kid(el, k).map(text).unwrap_or_default();
    for k in ["realSeriesCount", "realPointCount"] {
        if !num_eq(&count(k), &tok(a.get(lay.at[k]))) {
            return Err("диаграмма с сериями и точками пока не собирается".into());
        }
    }
    if kids(el).any(|c| matches!(c.local.as_str(), "realSeriesData" | "realPointData" | "realDataItems")) {
        return Err("диаграмма с сериями и точками пока не собирается".into());
    }
    let mut modes_seen = Vec::new();
    for c in kids(el) {
        let k = c.local.as_str();
        match k {
            "realExSeriesData" => {
                let start = lay.ex.ok_or("диаграмма: нет сводной серии")?;
                let names: Vec<&str> = SERIES.split(' ').collect();
                for f in kids(c) {
                    let field = match f.local.as_str() {
                        "isExpand" => "expand",
                        "isIndicator" => "indicator",
                        x => x,
                    };
                    let j = names.iter().position(|n| *n == field).ok_or_else(|| format!("диаграмма: поле серии {field}"))?;
                    let ty = SCHEMA["types"][field].as_str().unwrap_or("");
                    let ty = if field == "id" { "ELong" } else { ty };
                    let more_at = match (lay.ex_more, field) {
                        (Some(m), "color") => Some((m, 0)),
                        (Some(m), "marker") => Some((m, 1)),
                        _ => None,
                    };
                    // the export shows the colour and marker of the later cell; record 75 of the platform keeps
                    // its own in the series cells (they are not exported), so only the later cell is written
                    let shown = more_at.and_then(|(m, at)| a.get(m).and_then(|x| x.list()).filter(|x| x.len() > at).map(|x| x[at].clone()));
                    if cx.v85 && shown.is_some() {
                        let val = cx.typed(ty, f, shown.as_ref())?;
                        let (m, at) = more_at.unwrap_or_default();
                        list_mut(&mut a[m])?[at] = val;
                        continue;
                    }
                    a[start + j] = cx.typed(ty, f, a.get(start + j))?;
                    if let Some((m, at)) = more_at {
                        let val = a[start + j].clone();
                        let more = list_mut(&mut a[m])?;
                        if more.len() > at {
                            more[at] = val;
                        }
                    }
                }
            }
            "elementsChart" | "elementsLegend" | "elementsTitle" => {
                let from = lay.rects + if k == "elementsChart" { 0 } else if k == "elementsLegend" { 4 } else { 8 };
                for (side, j) in [("left", 0), ("top", 1), ("right", 2), ("bottom", 3)] {
                    let t = kid(c, side).map(text).unwrap_or_default();
                    if !num_eq(&tok(a.get(from + j)), &t) {
                        a[from + j] = tk(t);
                    }
                }
            }
            "translucencePercent" => {
                let i = lay.at["opacity"];
                let t = text(c);
                let old: f64 = tok(a.get(i)).parse().unwrap_or(0.0);
                let reads = if old > 100.0 { ((255.0 - old) * 100.0 / 255.0).round() } else { old };
                if !num_eq(&reads.to_string(), &t) {
                    a[i] = tk(t);
                }
            }
            "funnelNeckHeightPercent" | "funnelNeckWidthPercent" | "funnelGapSumPercent" => {
                let i = lay.at[k];
                let want: f64 = text(c).parse().map_err(|_| format!("диаграмма: {k}"))?;
                let old: f64 = tok(a.get(i)).parse().unwrap_or(f64::NAN);
                if (old * 100.0 - want).abs() > 1e-9 {
                    a[i] = tk(div100(&text(c)));
                }
            }
            "gaugeQualityBands" => {
                if kids(c).next().is_some() {
                    return Err("диаграмма: полосы шкалы пока не собираются".into());
                }
                let b = list_mut(&mut a[lay.at[k]])?;
                if b.len() != 4 {
                    return Err("диаграмма: полосы шкалы".into());
                }
                b[2] = tk(if c.attr("useTextStr") == Some("true") { "1" } else { "0" });
                b[3] = tk(if c.attr("useTooltipStr") == Some("true") { "1" } else { "0" });
            }
            "valuesAxis" | "pointsAxis" => {
                if kids(c).next().is_some() {
                    return Err(format!("диаграмма: ось {k} пока не собирается"));
                }
            }
            "pointsConnection" => {
                a[lay.at[k]] = tk(if text(c) == "Connect" { "1" } else { "2" });
            }
            "splineMode" | "selectionMode" => {
                let opts: &[&str] = if k == "splineMode" { &["None", "SmoothCurve"] } else { &["Auto", "ValuesSelection", "PointsSelection", "None"] };
                let p = opts.iter().position(|o| *o == text(c)).ok_or_else(|| format!("диаграмма: {k}"))?;
                a[lay.at[k]] = tk(p.to_string());
            }
            "valuesToolTipShowMode" | "pointsDropLinesShowMode" | "valuesDropLinesShowMode" => {
                let opts: &[&str] = if k == "valuesToolTipShowMode" { &["Auto", "ShowForNearestValue", "ShowOnHover", "DontShow"] } else { &["Auto", "Show", "DontShow"] };
                let p = opts.iter().position(|o| *o == text(c)).ok_or_else(|| format!("диаграмма: {k}"))?;
                modes_seen.push((k.to_string(), p));
            }
            "pointsScale" | "valuesScale" | "seriesScale" | "colorPaletteDescription" | "referenceBandsColorPaletteDescription" | "valuesReferenceLines" | "pointsReferenceLines"
            | "valuesReferenceBands" | "pointsReferenceBands" | "trendline" | "minBubbleSize" | "maxBubbleSize" | "innerRadiusDonutChart" => {
                return Err(format!("диаграмма: {k} пока не собирается"));
            }
            "isRandomizedNewValues" => {
                let i = *lay.at.get(k).ok_or("диаграмма: isRandomizedNewValues")?;
                a[i] = boolean(c);
            }
            _ => {
                let ty = SCHEMA["types"][k].as_str().ok_or_else(|| format!("диаграмма: свойство {k}"))?;
                let i = *lay.at.get(k).ok_or_else(|| format!("диаграмма: свойство {k}"))?;
                a[i] = cx.typed(ty, c, a.get(i))?;
            }
        }
    }
    // the placements the export leaves out are Auto (0), not the learned record's
    for k in ["plotAreaPlacement", "legendPlacement", "titleAreaPlacement"] {
        if kid(el, k).is_none() {
            if let Some(&i) = lay.at.get(k) {
                a[i] = tk("0");
            }
        }
    }
    // the modes the export leaves out are Auto
    let dm = list_mut(&mut a[lay.modes])?;
    if dm.len() == 5 {
        for (k, j) in [("valuesToolTipShowMode", 1), ("pointsDropLinesShowMode", 3), ("valuesDropLinesShowMode", 4)] {
            let p = modes_seen.iter().find(|m| m.0 == k).map(|m| m.1).unwrap_or(0);
            dm[j] = tk(p.to_string());
        }
    }
    Ok(rec)
}

fn gantt_unit(x: &str) -> R<&'static str> {
    Ok(match x {
        "Minute" => "10",
        "Hour" => "20",
        "Day" => "30",
        "Week" => "40",
        "Month" => "50",
        "Year" => "70",
        _ => return Err(format!("диаграмма Ганта: единица {x}")),
    })
}
fn gantt_enum(name: &str, x: &str) -> R<&'static str> {
    Ok(match (name, x) {
        ("placement", "Top") => "0",
        ("dayFormatRule", "MonthDay") => "1",
        ("dayFormatRule", "WeekDay") => "2",
        ("dayFormatRule", "MonthDayWeekDay") => "3",
        ("keepScaleVariant", "Period") => "1",
        ("keepScaleVariant", "AllData") => "2",
        ("keepScaleVariant", "Auto") => "3",
        ("intervalDrawType", "Flat") => "0",
        ("intervalDrawType", "Gradient") => "3",
        ("verticalStretch", "None") => "0",
        ("verticalStretch", "StretchRowsAndData") => "2",
        ("showValueText", "None") => "0",
        ("showValueText", "Right") => "1",
        ("showPointsText", "Auto") => "0",
        ("showPointsText", "Show") => "1",
        ("showData", "Auto") => "0",
        ("textPlacement", "Auto") => "0",
        ("textPlacement", "Cut") => "1",
        ("intervalTextRepresentation", "Auto") => "0",
        _ => return Err(format!("диаграмма Ганта: {name} {x}")),
    })
}
fn date14(x: &str) -> R<String> {
    let m = crate::re!(r"^(\d{4})-(\d\d)-(\d\d)T(\d\d):(\d\d):(\d\d)$").captures(x).ok_or_else(|| format!("диаграмма Ганта: дата {x}"))?;
    Ok((1..=6).map(|i| m[i].to_string()).collect())
}

/// `<points>`/`<series>` of a Gantt chart over the learned item.
fn gantt_item(cx: &Cx, el: &Element, old: &mut B, points: bool) -> R<()> {
    let x = list_mut(old)?.get_mut(1).ok_or("диаграмма Ганта: элемент")?;
    let x = list_mut(x)?;
    if x.len() < 8 {
        return Err("диаграмма Ганта: элемент".into());
    }
    let need = |n: &str| kid(el, n).ok_or_else(|| format!("диаграмма Ганта: нет {n}"));
    if text(need("testMode")?) != "false" {
        return Err("диаграмма Ганта: testMode".into());
    }
    let value = need("value")?;
    {
        let val = list_mut(&mut x[4])?;
        let rec = list_mut(val.get_mut(1).ok_or("диаграмма Ганта: значение")?)?;
        for (j, k) in ["itemKey", "key", "parentKey", "leftKey", "rightKey"].iter().enumerate() {
            rec[1 + j] = tk(kid(value, k).map(text).unwrap_or_else(|| "0".into()));
        }
        if let Some(t) = kid(value, "title") {
            rec[7] = cx.typed("LocalStringMapEntry", t, None)?;
        }
        rec[9] = tk(kid(value, "cacheKey").map(text).unwrap_or_else(|| "0".into()));
        rec[10] = tk(kid(value, "baseData").map(text).unwrap_or_else(|| "0".into()));
        if points {
            if let Some(f) = kid(value, "font") {
                let old = val.get(3).cloned();
                val[3] = cx.typed("Font", f, old.as_ref())?;
            }
            if kid(value, "picture").is_some_and(|p| !p.children.is_empty()) {
                return Err("диаграмма Ганта: картинка точки пока не собирается".into());
            }
        }
    }
    let cc = need("contentCacheItem")?;
    {
        let c = list_mut(&mut x[5])?;
        let c = list_mut(c.get_mut(2).ok_or("диаграмма Ганта: цвета")?)?;
        let set = |b: &mut B, tag: &str| -> R<()> {
            if let Some(e) = kid(cc, tag) {
                *b = cx.typed("Color", e, Some(&b.clone()))?;
            }
            Ok(())
        };
        {
            let mc = list_mut(&mut c[1])?;
            let (m1, m2) = mc.split_at_mut(2);
            set(&mut m1[1], "mainColor")?;
            set(&mut m2[0], "secondColor")?;
        }
        if points {
            let (c1, c2) = c.split_at_mut(3);
            set(&mut c1[2], "backColor")?;
            set(&mut c2[0], "textColor")?;
        } else {
            set(&mut c[2], "hatchBetweenIntervalsColor")?;
        }
    }
    x[6] = boolean(need("autoText")?);
    x[7] = boolean(need("useValuesReverseBehavior")?);
    Ok(())
}

/// The Gantt chart part after `<chart>`, over the learned record `g`.
fn gantt(cx: &Cx, obj: &Element, g: &mut Vec<B>) -> R<()> {
    let g0 = tok(g.first());
    let short = g0 == "17" && g.len() == 27;
    if !short && !((g0 == "19" && g.len() == 33) || (g0 == "18" && g.len() == 31)) {
        return Err("диаграмма Ганта: запись незнакомого вида".into());
    }
    let e = |n: &str| kid(obj, n).ok_or_else(|| format!("диаграмма Ганта: нет {n}"));
    let t = |n: &str| kid(obj, n).map(text).unwrap_or_default();
    gantt_item(cx, e("points")?, &mut g[2], true)?;
    gantt_item(cx, e("series")?, &mut g[3], false)?;
    g[6] = boolean(e("drawEmpty")?);
    // the time scale: its levels made after the learned first one
    let ts = e("timeScale")?;
    {
        let tsl = list_mut(&mut g[7])?;
        let n: usize = tok(tsl.get(2)).parse().map_err(|_| "диаграмма Ганта: шкала")?;
        let level0 = tsl.get(3).cloned().filter(|_| n > 0).ok_or("диаграмма Ганта: шкала без уровней")?;
        let tail: Vec<B> = tsl[3 + n..].to_vec();
        let mut out = vec![tk("3"), tk(gantt_enum("placement", &kid(ts, "placement").map(text).unwrap_or_default())?)];
        let levels: Vec<&Element> = kids(ts).filter(|c| c.local == "level").collect();
        out.push(tk(levels.len().to_string()));
        for (j, lv) in levels.iter().enumerate() {
            let mut rec = if j < n { tsl[3 + j].clone() } else { level0.clone() };
            let r = list_mut(&mut rec)?;
            let lt = |n: &str| kid(lv, n).map(text).unwrap_or_default();
            r[1] = tk(gantt_unit(&lt("measure"))?);
            r[2] = tk(lt("interval"));
            r[3] = tk(if lt("show") == "true" { "1" } else { "0" });
            if let Some(x) = kid(lv, "line") {
                r[4] = cx.typed("ChartLine", x, Some(&r[4].clone()))?;
            }
            if let Some(x) = kid(lv, "scaleColor") {
                r[5] = cx.typed("Color", x, Some(&r[5].clone()))?;
            }
            r[6] = tk(gantt_enum("dayFormatRule", &lt("dayFormatRule"))?);
            if let Some(x) = kid(lv, "format") {
                r[7] = cx.typed("LocalStringMapEntry", x, None)?;
            }
            for (j, k) in [(9, "backColor"), (10, "textColor")] {
                if let Some(x) = kid(lv, k) {
                    r[j] = cx.typed("Color", x, Some(&r[j].clone()))?;
                }
            }
            r[11] = tk(if lt("showPereodicalLabels") == "true" { "1" } else { "0" });
            out.push(rec);
        }
        let mut tail = tail;
        if tail.len() != 4 {
            return Err("диаграмма Ганта: шкала".into());
        }
        tail[0] = tk(if kid(ts, "transparent").map(text).as_deref() == Some("true") { "1" } else { "0" });
        for (j, k) in [(1, "backColor"), (2, "textColor")] {
            if let Some(x) = kids(ts).find(|c| c.local == k) {
                tail[j] = cx.typed("Color", x, Some(&tail[j].clone()))?;
            }
        }
        tail[3] = tk(kid(ts, "currentLevel").map(text).unwrap_or_else(|| "0".into()));
        out.extend(tail);
        *tsl = out;
    }
    g[8] = tk(gantt_enum("keepScaleVariant", &t("keepScaleVariant"))?);
    g[9] = tk(gantt_unit(&t("fixedVariantMeasure"))?);
    g[10] = tk(t("fixedVariantInterval"));
    g[11] = boolean(e("autoFullInterval")?);
    g[12] = tk(date14(&t("fullIntervalBegin"))?);
    g[13] = tk(date14(&t("fullIntervalEnd"))?);
    g[14] = tk(date14(&t("visualBegin"))?);
    g[15] = tk(gantt_enum("intervalDrawType", &t("intervalDrawType"))?);
    g[16] = tk(t("noneVariantChars"));
    g[17] = tk(gantt_unit(&t("noneVariantMeasure"))?);
    g[18] = tk(gantt_enum("verticalStretch", &t("verticalStretch"))?);
    g[19] = boolean(e("verticalScrollEnable")?);
    g[20] = tk(gantt_enum("showValueText", &t("showValueText"))?);
    g[21] = cx.typed("LocalStringMapEntry", e("extTitle")?, None)?;
    g[22] = cx.typed("Color", e("outboundColor")?, Some(&g[22].clone()))?;
    if let Some(bi) = kid(obj, "backIntervals") {
        let ticks = kid(bi, "ticks").map(text).unwrap_or_else(|| "0".into());
        let b = list_mut(&mut g[23])?;
        let inner = list_mut(b.get_mut(1).ok_or("диаграмма Ганта: интервалы")?)?;
        if inner.len() == 3 {
            inner[2] = tk(ticks);
        }
    }
    g[25] = cx.typed("Color", e("linksColor")?, Some(&g[25].clone()))?;
    g[26] = cx.typed("ChartLine", e("linksLine")?, Some(&g[26].clone()))?;
    let later = [(28, "showPointsText"), (29, "showData"), (31, "textPlacement"), (32, "intervalTextRepresentation")];
    for (j, k) in later {
        let code = gantt_enum(k, &t(k))?;
        if short {
            if code != "0" {
                return Err(format!("диаграмма Ганта: {k} в записи 17"));
            }
        } else if j < g.len() {
            g[j] = tk(code);
        }
    }
    if kid(obj, "intervalEditStep").is_some_and(|x| text(x) != "Auto") || kid(obj, "intervalEditBeginBorder").is_some() || kid(obj, "intervalEditEndBorder").is_some() {
        return Err("диаграмма Ганта: границы редактирования интервалов пока не собираются".into());
    }
    Ok(())
}

/// The record of a drawing's chart (`al[12]`) from its `<object>`, over the learned record `base`.
pub fn chart_record(obj: &Element, base: &B, gantt_chart: bool, color: Enc, font: Enc) -> R<B> {
    // a Gantt chart keeps its chart in <chart>, a plain chart's settings are the object's own
    let ch = if gantt_chart { kid(obj, "chart").ok_or("диаграмма: нет chart")? } else { obj };
    // {{11}, {75, …}}: the platform's record of 8.5
    let v85 = !gantt_chart && base.list().and_then(|t| t.get(1)).and_then(|c| c.list()).and_then(|c| c.first()).is_some_and(|v| tok(Some(v)) == "75");
    let cx = Cx { color, font, v85 };
    let mut rec = base.clone();
    let top = list_mut(&mut rec)?;
    if gantt_chart {
        // {{17, {0, {11}, chart}, points, series, …}}
        let g = list_mut(top.get_mut(0).ok_or("диаграмма Ганта: запись")?)?;
        let wrap = list_mut(g.get_mut(1).ok_or("диаграмма Ганта: запись")?)?;
        let c = wrap.get(2).ok_or("диаграмма Ганта: запись")?.clone();
        wrap[2] = chart(&cx, ch, &c)?;
        gantt(&cx, obj, g)?;
    } else {
        // {{11}, chart}
        let c = top.get(1).ok_or("диаграмма: запись")?.clone();
        top[1] = chart(&cx, ch, &c)?;
    }
    Ok(rec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::from_bin::chart::{chart_settings_xml, ChartOpts};

    fn hex(e: &Element) -> R<B> {
        let t = e.text.trim();
        let h = t.strip_prefix('#').ok_or_else(|| format!("цвет {t}"))?;
        let x = |a: usize| i64::from_str_radix(&h[a..a + 2], 16).unwrap();
        Ok(l(vec![tk("3"), tk("0"), l(vec![tk((x(0) + (x(2) << 8) + (x(4) << 16)).to_string())])]))
    }
    fn no_font(_: &Element) -> R<B> {
        Err("шрифт".into())
    }
    /// The fixture's settings, changed by `edits`, written and read back.
    fn round(edits: &[(&str, &str)]) -> (Vec<String>, Vec<String>) {
        let mut src = include_str!("../../tests/fixtures/chart/gantt-object.xml").to_string();
        for (a, b) in edits {
            assert!(src.contains(a), "{a}");
            src = src.replacen(a, b, 1);
        }
        let doc = crate::tree::parse::parse(&src).unwrap();
        let obj = doc.kid("object").unwrap();
        let base = crate::to_bin::mxl::default_chart(true);
        let rec = chart_record(obj, &base, true, &hex, &no_font).unwrap();
        let g = rec.list().unwrap()[0].clone();
        let chart = g.list().unwrap()[1].list().unwrap()[2].clone();
        let opts = ChartOpts {
            names: None,
            compatibility: 0,
            spreadsheet_compatibility: 0,
            format: "83".into(),
            version: "2.17".into(),
            tag: "object".into(),
            prefix: "d3p1".into(),
            default_language: "ru".into(),
            linked_spreadsheet_source: false,
            native_spreadsheet_chart: false,
        };
        let got = chart_settings_xml(&chart, 2, Some(&g), None, &opts).unwrap().unwrap();
        let want: Vec<String> = src.lines().skip(1).take_while(|x| !x.starts_with("</document")).map(|x| x.trim().to_string()).collect();
        (got.iter().map(|x| x.trim().to_string()).collect(), want)
    }

    #[test]
    fn percents_divide_exactly() {
        assert_eq!(div100("7"), "0.07");
        assert_eq!(div100("10"), "0.1");
        assert_eq!(div100("150.5"), "1.505");
        assert_eq!(div100("0"), "0");
        assert_eq!(div100("-3"), "-0.03");
    }

    #[test]
    fn gantt_settings_read_back_as_written() {
        let (got, want) = round(&[]);
        assert_eq!(got, want);
    }

    #[test]
    fn gantt_settings_follow_the_xml() {
        let (got, want) = round(&[
            ("<d3p1:chartType>Column3D</d3p1:chartType>", "<d3p1:chartType>Line</d3p1:chartType>"),
            ("<d3p1:isShowLegend>true</d3p1:isShowLegend>", "<d3p1:isShowLegend>false</d3p1:isShowLegend>"),
            ("<d3p1:chColor>#FFFFFF</d3p1:chColor>", "<d3p1:chColor>#123456</d3p1:chColor>"),
            ("<d3p1:measure>Hour</d3p1:measure>", "<d3p1:measure>Day</d3p1:measure>"),
            ("<d3p1:linksColor>#000080</d3p1:linksColor>", "<d3p1:linksColor>#FF0000</d3p1:linksColor>"),
            ("<d3p1:fullIntervalBegin>2016-07-01T00:00:00</d3p1:fullIntervalBegin>", "<d3p1:fullIntervalBegin>2020-01-02T03:04:05</d3p1:fullIntervalBegin>"),
            ("<d3p1:right>0.1675</d3p1:right>", "<d3p1:right>0.25</d3p1:right>"),
            ("<d3p1:funnelGapSumPercent>3</d3p1:funnelGapSumPercent>", "<d3p1:funnelGapSumPercent>7</d3p1:funnelGapSumPercent>"),
        ]);
        assert_eq!(got, want);
    }
}
