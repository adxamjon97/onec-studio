//! A chart's stream (a chart, a Gantt chart's chart) → its XML settings, as the platform exports it.
//! Port of v8-form-export.js `readChartStream`, `chartSettingsXml` and `ganttXml`.
//! A chart whose stream needs the sheet's own cells (a linked data source) is not written: None.
use crate::to_bin::brace::B;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

static SCHEMA: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("../../data/chart-schema.json")).expect("chart schema"));

const CHART_ORDER: &str = "seriesCurId pointsCurId isSeriesDesign realSeriesCount realExSeriesData isPointsDesign realPointCount curSeries curPoint chartType circleLabelType labelsDelimiter labelsLocation lbFormat lbpFormat labelsColor labelsFont transparentLabelsBkg labelsBkgColor labelsBorder labelsBorderColor circleExpandMode chart3Dcrd title isShowTitle isShowLegend ttlBorder ttlBorderColor lgBorder lgBorderColor chBorder chBorderColor transparent bkgColor isTrnspTtl ttlColor isTrnspLeg legColor isTrnspCh chColor ttlTxtColor legTxtColor chTxtColor ttlFont legFont chFont isShowScale isShowScaleVL isShowSeriesScale isShowPointsScale isShowValuesScale vsFormat xLabelsOrientation scaleLine scaleColor isAutoSeriesName isAutoPointName maxMode maxSeries maxSeriesPrc spaceMode baseVal isOutline realPiePoint realStockSeries isLight isGradient isTransposition hideBaseVal dataTable dtVerLines dtHorLines dtHAlign dtFormat dtKeys paletteKind animation rebuildTime isTransposed autoTransposition legendScrollEnable surfaceColor radarScaleType gaugeValuesPresentation gaugeQualityBands beginGaugeAngle endGaugeAngle gaugeThickness gaugeLabelsLocation gaugeLabelsArcDirection gaugeBushThickness gaugeBushColor autoMaxValue userMaxValue autoMinValue userMinValue elementsIsInit titleIsInit legendIsInit chartIsInit elementsChart elementsLegend elementsTitle borderColor border dataSourceDescription isDataSourceMode isRandomizedNewValues splineMode splineStrain translucencePercent funnelNeckHeightPercent funnelNeckWidthPercent funnelGapSumPercent multiStageLinkLine multiStageLinkColor valuesAxis pointsAxis pointsConnection pointsScale valuesScale seriesScale legendPlacement plotAreaPlacement titleAreaPlacement colorPaletteDescription valuesToolTipShowMode pointsDropLinesShowMode valuesDropLinesShowMode";
const REFERENCE_PARTS: [&str; 4] = ["valuesReferenceLines", "valuesReferenceBands", "pointsReferenceLines", "pointsReferenceBands"];
const SERIES: &str = "color line marker text strIsChanged expand indicator id valInfo key colorPriority";
const POINT: &str = "text strIsChanged id color line marker expand indicator valInfo key colorPriority";
const VERSIONS: [&str; 12] = ["75", "74", "73", "71", "65", "64", "54", "47", "40", "38", "24", "22"];

/// Is a chart stream of a version the export writes?
pub fn known_version(stream: Option<&B>) -> bool {
    matches!(stream, Some(B::L(l)) if l.first().and_then(tok).is_some_and(|v| VERSIONS.contains(&v)))
}

// ------------------------------------------------------------------ values

fn tok(v: &B) -> Option<&str> {
    match v {
        B::T(t) => Some(t),
        _ => None,
    }
}
/// JS String(x) of a cell.
fn st(v: Option<&B>) -> String {
    match v {
        Some(B::T(t)) => t.clone(),
        Some(B::S(s)) => s.clone(),
        Some(B::L(l)) => l.iter().map(|x| st(Some(x))).collect::<Vec<_>>().join(","),
        _ => String::new(),
    }
}
fn is(v: Option<&B>, s: &str) -> bool {
    matches!(v, Some(B::T(t)) if t == s)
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
fn is_str(v: Option<&B>) -> Option<&str> {
    match v {
        Some(B::S(s)) => Some(s),
        _ => None,
    }
}
/// JSON.stringify of a cell, to compare with the JS literals.
fn js(v: Option<&B>) -> String {
    match v {
        None => "undefined".into(),
        Some(B::T(t)) => serde_json::to_string(t).unwrap(),
        Some(B::S(s)) => format!("{{\"s\":{}}}", serde_json::to_string(s).unwrap()),
        Some(B::B64(_)) => "{}".into(),
        Some(B::L(l)) => format!("[{}]", l.iter().map(|x| js(Some(x))).collect::<Vec<_>>().join(",")),
    }
}
/// A JS literal (strings, arrays, {"s"}) as a cell.
fn lit(json: &str) -> B {
    fn of(v: &Value) -> B {
        match v {
            Value::String(s) => B::T(s.clone()),
            Value::Array(a) => B::L(a.iter().map(of).collect()),
            Value::Object(o) => B::S(o.get("s").and_then(Value::as_str).unwrap_or("").to_string()),
            other => B::T(other.to_string()),
        }
    }
    of(&serde_json::from_str(json).expect("chart literal"))
}
/// JS Number(x)
fn num_of(v: Option<&B>) -> f64 {
    match v {
        Some(B::T(t)) => {
            let t = t.trim();
            if t.is_empty() {
                0.0
            } else {
                t.parse().unwrap_or(f64::NAN)
            }
        }
        Some(B::L(l)) if l.is_empty() => 0.0,
        Some(B::L(l)) if l.len() == 1 => num_of(l.first()),
        None => f64::NAN,
        _ => f64::NAN,
    }
}
/// JS String(number)
pub fn js_num(f: f64) -> String {
    if f.is_nan() {
        return "NaN".into();
    }
    if f.is_infinite() {
        return if f > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if f == 0.0 {
        return "0".into();
    }
    let e = format!("{f:e}");
    let (mant, exp) = e.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let neg = mant.starts_with('-');
    let digits: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
    let k = digits.len() as i32;
    let n = exp + 1;
    let body = if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let sign = if n - 1 < 0 { "-" } else { "+" };
        let rest = if k == 1 { String::new() } else { format!(".{}", &digits[1..]) };
        format!("{}{rest}e{sign}{}", &digits[..1], (n - 1).abs())
    };
    if neg {
        format!("-{body}")
    } else {
        body
    }
}
fn num(v: Option<&B>) -> String {
    let n = num_of(v);
    if n.is_finite() {
        js_num(n)
    } else {
        st(v)
    }
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
fn safe_count(n: f64, len: usize) -> bool {
    n.fract() == 0.0 && n >= 0.0 && n <= len as f64 && n < 9007199254740992.0
}

// ------------------------------------------------------------------ the stream

type Item = HashMap<String, B>;

#[derive(Default)]
struct V {
    f: HashMap<String, B>,
    series: Vec<Item>,
    ex: Option<Item>,
    points: Vec<Item>,
    data: Vec<Item>,
    rects: Vec<B>,
    trend: HashMap<usize, Vec<B>>,
}
impl V {
    fn get(&self, k: &str) -> Option<&B> {
        self.f.get(k)
    }
    fn s(&self, k: &str) -> String {
        st(self.f.get(k))
    }
    fn set(&mut self, k: &str, v: B) {
        self.f.insert(k.into(), v);
    }
}

struct Rd<'a> {
    a: &'a [B],
    i: usize,
}
impl<'a> Rd<'a> {
    fn take(&mut self) -> Option<B> {
        let v = self.a.get(self.i).cloned();
        self.i += 1;
        v
    }
    fn fields(&mut self, o: &mut HashMap<String, B>, names: &str) {
        for k in names.split(' ') {
            if let Some(v) = self.take() {
                o.insert(k.into(), v);
            } else {
                o.remove(k);
            }
        }
    }
}

fn read_chart_stream(a: &[B], compatibility: u32, preserve_spreadsheet_defaults: bool) -> Option<V> {
    let mut r = Rd { a, i: 1 };
    let mut v = V::default();
    let version: f64 = num_of(a.first());
    let early = version == 22.0 || version == 24.0;
    let len = a.len();
    let mut f = std::mem::take(&mut v.f);
    r.fields(&mut f, "seriesCurId pointsCurId isSeriesDesign realSeriesCount");
    let s_d = is(f.get("isSeriesDesign"), "1");
    let ns = num_of(f.get("realSeriesCount"));
    if !safe_count(ns, len) {
        return None;
    }
    let ns = ns as usize;
    if s_d {
        for _ in 0..ns {
            let mut it = Item::new();
            r.fields(&mut it, SERIES);
            v.series.push(it);
        }
        let mut it = Item::new();
        r.fields(&mut it, SERIES);
        v.ex = Some(it);
    }
    r.fields(&mut f, "isPointsDesign realPointCount");
    let p_d = is(f.get("isPointsDesign"), "1");
    let np = num_of(f.get("realPointCount"));
    if !safe_count(np, len) {
        return None;
    }
    let np = np as usize;
    if p_d {
        for _ in 0..np {
            let mut it = Item::new();
            r.fields(&mut it, POINT);
            v.points.push(it);
        }
    }
    r.fields(&mut f, "curSeries curPoint chartType circleLabelType");
    if early {
        f.insert("labelsDelimiter".into(), B::S(", ".into()));
        f.insert("labelsLocation".into(), lit("\"0\""));
        f.insert("lbFormat".into(), lit(r#"["1","0"]"#));
        f.insert("lbpFormat".into(), lit(r#"["1","0"]"#));
        f.insert("labelsColor".into(), lit(r#"["3","3",["-3"]]"#));
        r.fields(&mut f, "circleExpandMode chart3Dcrd");
    } else {
        r.fields(&mut f, "labelsDelimiter labelsLocation lbFormat lbpFormat labelsColor circleExpandMode chart3Dcrd");
    }
    r.fields(&mut f, "title isShowTitle isShowLegend ttlBorder ttlBorderColor lgBorder lgBorderColor chBorder chBorderColor transparent bkgColor isTrnspTtl ttlColor isTrnspLeg legColor isTrnspCh chColor ttlTxtColor legTxtColor chTxtColor ttlFont legFont chFont isShowScale");
    if early {
        for k in ["isShowScaleVL", "isShowSeriesScale", "isShowPointsScale", "isShowValuesScale"] {
            f.insert(k.into(), lit("\"1\""));
        }
        f.insert("vsFormat".into(), lit(r#"["1","0"]"#));
        r.fields(&mut f, "xLabelsSwitch");
    } else {
        r.fields(&mut f, "isShowScaleVL isShowSeriesScale isShowPointsScale isShowValuesScale vsFormat xLabelsSwitch");
    }
    r.fields(&mut f, "scaleLine scaleColor isAutoSeriesName isAutoPointName maxMode maxSeries maxSeriesPrc spaceMode baseVal isOutline realPiePoint realStockSeries isLight isGradient isTransposition hideBaseVal dataTable dtVerLines dtHorLines dtHAlign dtFormat dtKeys isTransposed autoTransposition legendScrollEnable");
    if early {
        for (k, j) in [
            ("surfaceColor", r#"["3","0",["169"]]"#),
            ("radarScaleType", "\"0\""),
            ("gaugeValuesPresentation", "\"0\""),
            ("gaugeQualityBands", r#"["0","0","0","0"]"#),
            ("beginGaugeAngle", "\"0\""),
            ("endGaugeAngle", "\"180\""),
            ("gaugeThickness", "\"5\""),
            ("gaugeLabelsLocation", "\"1\""),
            ("gaugeLabelsArcDirection", "\"0\""),
            ("gaugeBushThickness", "\"4\""),
            ("gaugeBushColor", r#"["3","0",["11119017"]]"#),
            ("autoMaxValue", "\"1\""),
            ("userMaxValue", "\"0\""),
            ("autoMinValue", "\"1\""),
            ("userMinValue", "\"0\""),
        ] {
            f.insert(k.into(), lit(j));
        }
    } else {
        r.fields(&mut f, "surfaceColor radarScaleType gaugeValuesPresentation gaugeQualityBands");
        r.fields(&mut f, "beginGaugeAngle endGaugeAngle gaugeThickness gaugeLabelsLocation gaugeLabelsArcDirection gaugeBushThickness gaugeBushColor autoMaxValue userMaxValue autoMinValue userMinValue");
    }
    if version <= 38.0 {
        f.insert("elementsIsInit".into(), lit("\"1\""));
    } else {
        r.fields(&mut f, "elementsIsInit");
    }
    let old_rects: Vec<B> = a.iter().skip(r.i).take(12).cloned().collect();
    r.i += if version <= 38.0 { 12 } else { 13 };
    if (version == 47.0 || version == 54.0 || version <= 40.0) && js(r.take().as_ref()) != r#"["0"]"# {
        return None;
    }
    if version <= 38.0 {
        f.insert("borderColor".into(), lit(r#"["3","3",["-22"]]"#));
        f.insert("border".into(), lit(r#"["3","0",["0"],"0","0","0","00000000-0000-0000-0000-000000000000"]"#));
    } else {
        r.fields(&mut f, "borderColor border");
    }
    r.fields(&mut f, "dataSourceDescription isDataSourceMode");
    if !is(f.get("isDataSourceMode"), "1") {
        r.fields(&mut f, "isRandomizedNewValues");
        if (ns * np * 3) as i64 > len as i64 - r.i as i64 {
            return None;
        }
        for _ in 0..ns * np {
            let mut it = Item::new();
            r.fields(&mut it, "value info tooltip");
            v.data.push(it);
        }
    }
    let auto = || lit(r#"["3","4",["0"]]"#);
    let placements = |f: &mut HashMap<String, B>| {
        let leg = if is(f.get("isShowLegend"), "1") { "5" } else { "6" };
        let ttl = if is(f.get("isShowTitle"), "1") { "1" } else { "8" };
        f.insert("legendPlacement".into(), B::T(leg.into()));
        f.insert("plotAreaPlacement".into(), B::T("1".into()));
        f.insert("titleAreaPlacement".into(), B::T(ttl.into()));
    };
    let old_defaults = |f: &mut HashMap<String, B>| {
        for (k, j) in [
            ("splineStrain", "\"95\""),
            ("funnelNeckHeightPercent", "\"1e-1\""),
            ("funnelNeckWidthPercent", "\"1e-1\""),
            ("funnelGapSumPercent", "\"3e-2\""),
            ("multiStageLinkLine", r#"["4","0",["0"],"1","1","0","","0"]"#),
            ("multiStageLinkColor", r#"["3","0",["0"]]"#),
            ("opacity", "\"0\""),
            ("animation", "\"0\""),
            ("rebuildTime", "\"0\""),
        ] {
            f.insert(k.into(), lit(j));
        }
    };
    let palette = |f: &HashMap<String, B>| B::L(vec![B::T("0".into()), f.get("paletteKind").cloned().unwrap_or(B::T(String::new())), auto(), auto(), B::T("0".into()), B::T("0".into())]);
    if version <= 40.0 {
        if r.i != len {
            return None;
        }
        v.rects = old_rects;
        if let Some(B::L(b)) = f.get_mut("gaugeQualityBands") {
            if b.len() as f64 == num_of(b.get(1)) + 2.0 {
                b.push(B::T("0".into()));
                b.push(B::T("0".into()));
            }
        }
        let markers = SCHEMA["enums"]["MarkerType"].as_object().unwrap();
        for p in v.points.iter_mut() {
            if markers.get(&st(p.get("marker"))).is_none() {
                p.insert("marker".into(), B::T("1".into()));
            }
        }
        let legacy = compatibility > 0 && compatibility < 80300;
        if version == 40.0 && !legacy && js(f.get("scaleColor")) == r#"["3","0",["11119017"]]"# {
            f.insert("scaleColor".into(), auto());
        }
        if !is(f.get("xLabelsSwitch"), "0") {
            return None;
        }
        f.insert("paletteKind".into(), B::T("0".into()));
        f.insert("xLabelsOrientation".into(), B::T("0".into()));
        f.remove("labelsFont");
        f.insert("transparentLabelsBkg".into(), B::T("1".into()));
        f.insert("labelsBkgColor".into(), auto());
        f.insert("labelsBorder".into(), lit(r#"["0","0","0","1","1"]"#));
        f.insert("labelsBorderColor".into(), auto());
        let init = if version == 40.0 && !legacy { "1" } else { "0" };
        for k in ["titleIsInit", "legendIsInit", "chartIsInit"] {
            f.insert(k.into(), B::T(init.into()));
        }
        old_defaults(&mut f);
        placements(&mut f);
        let p = palette(&f);
        f.insert("palette".into(), p);
        v.f = f;
        return Some(v);
    }
    r.fields(&mut f, "paletteKind xLabelsOrientation labelsFont transparentLabelsBkg labelsBkgColor labelsBorder labelsBorderColor titleIsInit legendIsInit chartIsInit");
    if version == 47.0 {
        if r.i != len {
            return None;
        }
        v.rects = old_rects;
        if js(f.get("scaleColor")) == r#"["3","0",["11119017"]]"# {
            f.insert("scaleColor".into(), auto());
        }
        let p = palette(&f);
        f.insert("palette".into(), p);
        placements(&mut f);
        old_defaults(&mut f);
        v.f = f;
        return Some(v);
    }
    r.fields(&mut f, "splineMode multiStageLinkMode splineStrain funnelNeckHeightPercent funnelNeckWidthPercent funnelGapSumPercent multiStageLinkLine multiStageLinkColor translucenceMode opacity animation rebuildTime");
    r.take();
    if version == 54.0 {
        if r.i != len {
            return None;
        }
        v.rects = old_rects;
        placements(&mut f);
        if !preserve_spreadsheet_defaults {
            f.insert("paletteKind".into(), B::T("14".into()));
            if js(f.get("scaleColor")) == r#"["3","0",["11119017"]]"# {
                f.insert("scaleColor".into(), auto());
            }
        }
        let rt = num_of(f.get("rebuildTime")) % 10000000.0;
        f.insert("rebuildTime".into(), B::T(js_num(rt)));
        let g = |k: &str| f.get(k).cloned().unwrap_or(B::T(String::new()));
        let axis = B::L(vec![
            B::T("0".into()),
            g("baseVal"),
            B::L(vec![B::T("0".into()), B::T("1".into()), g("userMinValue"), B::T("1".into()), g("userMaxValue")]),
            B::T(if is(f.get("autoMaxValue"), "1") { "0" } else { "2" }.into()),
            B::T(if is(f.get("autoMinValue"), "1") { "0" } else { "2" }.into()),
        ]);
        f.insert("valuesAxis".into(), axis);
        v.f = f;
        return Some(v);
    }
    // trend lines by the id of their series, the extra series too
    let all = if s_d { ns + 1 } else { 0 };
    let series_id = |v: &V, k: usize| -> Option<B> {
        if k < v.series.len() {
            v.series[k].get("id").cloned()
        } else {
            v.ex.as_ref().and_then(|e| e.get("id").cloned())
        }
    };
    let nt = num_of(r.take().as_ref());
    if !safe_count(nt, len) {
        return None;
    }
    for _ in 0..nt as usize {
        let group = r.take();
        let gl = list(group.as_ref())?;
        let c = num_of(gl.get(2));
        if !is(gl.first(), "0") || !safe_count(c, len) || c as usize + 3 != gl.len() {
            return None;
        }
        if gl.len() == 3 {
            continue;
        }
        let k = (0..all).find(|k| series_id(&v, *k).as_ref().map(|x| js(Some(x))) == Some(js(gl.get(1))))?;
        if v.trend.contains_key(&k) {
            return None;
        }
        v.trend.insert(k, gl[3..].to_vec());
    }
    for _ in 0..all {
        let vis = r.take();
        let l = list(vis.as_ref())?;
        if !is(l.first(), "0") || !is(l.get(1), "0") {
            return None;
        }
    }
    r.fields(&mut f, "seriesOrderInLegend valuesAxis pointsAxis pointsAxisValuesSource pointsAxisSeries bubbleSizeValueSource bubbleSizeCommonSeries bubbleSizing defaultBubbleSize minBubbleSize maxBubbleSize bubbleChartNegativeValuesShowMode pointsConnection pointsScale valuesScale seriesScale barChartPointsOrder gradientPaletteMaxColors gradientPaletteStartColor gradientPaletteEndColor");
    let nc = num_of(r.take().as_ref());
    if !safe_count(nc, len) {
        return None;
    }
    r.i += nc as usize;
    let point_colors = version > 64.0 || version == 64.0 && !v.points.is_empty() && len as i64 - r.i as i64 == (v.points.len() + all) as i64;
    if point_colors {
        for k in 0..v.points.len() {
            let pc = r.take();
            let l = list(pc.as_ref())?;
            if l.len() != 1 {
                return None;
            }
            v.points[k].insert("color".into(), l[0].clone());
        }
    }
    for k in 0..all {
        let more = r.take();
        let l = list(more.as_ref())?.clone();
        let item = if k < v.series.len() { &mut v.series[k] } else { v.ex.as_mut().unwrap() };
        match l.first() {
            Some(c) => item.insert("color".into(), c.clone()),
            None => item.remove("color"),
        };
        match l.get(1) {
            Some(c) => item.insert("marker".into(), c.clone()),
            None => item.remove("marker"),
        };
    }
    if version == 64.0 || version == 65.0 {
        v.rects = if version == 65.0 { a.iter().skip(r.i).take(12).cloned().collect() } else { old_rects };
        if version == 65.0 {
            r.i += 12;
        }
        if r.i != len {
            return None;
        }
        placements(&mut f);
        let p = palette(&f);
        f.insert("palette".into(), p);
        v.f = f;
        return Some(v);
    }
    r.i += 12;
    r.fields(&mut f, "plotAreaPlacement legendPlacement titleAreaPlacement");
    v.rects = a.iter().skip(r.i).take(12).cloned().collect();
    r.i += 12;
    if r.i > len {
        return None;
    }
    for name in REFERENCE_PARTS {
        r.fields(&mut f, name);
    }
    r.fields(&mut f, "palette bandsPalette");
    r.i += 2;
    let dm = r.take();
    let dml = list(dm.as_ref())?;
    if !is(dml.first(), "0") || dml.len() != 5 {
        return None;
    }
    f.insert("valuesToolTipShowMode".into(), dml[1].clone());
    f.insert("pointsDropLinesShowMode".into(), dml[3].clone());
    f.insert("valuesDropLinesShowMode".into(), dml[4].clone());
    r.i += 1;
    r.fields(&mut f, "selectionMode");
    for _ in 0..v.data.len() {
        let e = r.take();
        let el = list(e.as_ref())?;
        if !is(el.get(1), "0") || !is(at(el.first(), 2), "0") {
            return None;
        }
    }
    if let Some(B::T(t)) = a.get(r.i + 1) {
        if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) {
            f.insert("innerRadiusDonutChart".into(), B::T(t.clone()));
        }
    }
    v.f = f;
    Some(v)
}

fn advance_chart_ids(v: &mut V) -> bool {
    let series = num_of(v.get("seriesCurId"));
    let points = num_of(v.get("pointsCurId"));
    let ok = |x: f64| x.is_finite() && x.fract() == 0.0 && x.abs() < 9007199254740992.0;
    if ![series, points, series + v.series.len() as f64, points + v.points.len() as f64].iter().all(|x| ok(*x)) {
        return false;
    }
    for (i, it) in v.series.iter_mut().enumerate() {
        it.insert("id".into(), B::T(js_num(series + i as f64 + 1.0)));
    }
    for (i, it) in v.points.iter_mut().enumerate() {
        it.insert("id".into(), B::T(js_num(points + i as f64 + 1.0)));
    }
    let (ns, np) = (v.series.len(), v.points.len());
    v.set("seriesCurId", B::T(js_num(series + ns as f64)));
    v.set("pointsCurId", B::T(js_num(points + np as f64)));
    true
}

// ------------------------------------------------------------------ the writer

pub struct ChartOpts<'a> {
    pub names: Option<&'a HashMap<String, String>>,
    pub compatibility: u32,
    pub spreadsheet_compatibility: u32,
    pub format: String,
    pub version: String,
    /// the element of the settings (`object` in a sheet, `Settings` in a form)
    pub tag: String,
    /// the chart namespace's prefix (d4p1…)
    pub prefix: String,
    pub default_language: String,
    pub linked_spreadsheet_source: bool,
    pub native_spreadsheet_chart: bool,
}

struct W<'o> {
    lines: Vec<String>,
    d: usize,
    ok: bool,
    p: String,
    o: &'o ChartOpts<'o>,
    local_windows_colors: bool,
    stream0: String,
}
impl W<'_> {
    fn tabs(&self) -> String {
        "\t".repeat(self.d)
    }
    fn open(&mut self, tag: &str, attrs: &str) {
        let l = format!("{}<{tag}{attrs}>", self.tabs());
        self.lines.push(l);
        self.d += 1;
    }
    fn close(&mut self, tag: &str) {
        self.d -= 1;
        let l = format!("{}</{tag}>", self.tabs());
        self.lines.push(l);
    }
    fn empty(&mut self, tag: &str, attrs: &str) {
        let l = format!("{}<{tag}{attrs}/>", self.tabs());
        self.lines.push(l);
    }
    /// W.leaf: the text escaped
    fn wleaf(&mut self, tag: &str, text: &str, attrs: &str) {
        if text.is_empty() {
            return self.empty(tag, attrs);
        }
        let l = format!("{}<{tag}{attrs}>{}</{tag}>", self.tabs(), esc(text).replace("\r\n", "\n"));
        self.lines.push(l);
    }
    fn tag(&self, k: &str) -> String {
        if k.contains(':') {
            k.to_string()
        } else {
            format!("{}:{k}", self.p)
        }
    }
    /// leaf of chartSettingsXml: the text as it is
    fn leaf(&mut self, k: &str, t: &str) {
        let tg = self.tag(k);
        if t.is_empty() {
            self.empty(&tg, "");
        } else {
            let l = format!("{}<{tg}>{t}</{tg}>", self.tabs());
            self.lines.push(l);
        }
    }
    fn color_text(&self, x: Option<&B>) -> Option<String> {
        let x = x?;
        let empty = HashMap::new();
        let c = crate::from_bin::mxl::color_text_with(x, self.o.names.unwrap_or(&empty));
        if c.is_none() {
            let l = list(Some(x))?;
            if is(l.get(1), "4") && !is(l.get(3), "5") && is(at(l.get(2), 0), "0") {
                return Some("auto".into());
            }
        }
        c
    }
    fn typed(&mut self, k: &str, ty: &str, x: Option<&B>, language: &str, keep_none_line: bool) {
        if let Some(e) = SCHEMA["enums"].get(ty) {
            let n = e.get(st(x)).and_then(Value::as_str);
            if n.is_none() {
                self.ok = false;
            }
            return self.leaf(k, n.unwrap_or(""));
        }
        match ty {
            "EBoolean" => self.leaf(k, if is(x, "1") { "true" } else { "false" }),
            "EString" => {
                let t = is_str(x).map(esc).unwrap_or_default();
                self.leaf(k, &t)
            }
            "EInt" | "ELong" | "EFloat" | "EDouble" | "EBigDecimal" => {
                let t = num(x);
                self.leaf(k, &t)
            }
            "Color" => {
                let ct = self.color_text(x);
                if ct.is_none() {
                    self.ok = false;
                }
                match ct {
                    Some(c) if self.local_windows_colors && c.starts_with("win:") => {
                        let tg = self.tag(k);
                        self.wleaf(&tg, &format!("d4p1:{}", &c[4..]), " xmlns:d4p1=\"http://v8.1c.ru/8.1/data/ui/colors/windows\"");
                    }
                    c => self.leaf(k, &c.unwrap_or_default()),
                }
            }
            "Font" => {
                let empty = HashMap::new();
                let a = x.and_then(|f| crate::from_bin::mxl::font_text_with(f, self.o.names.unwrap_or(&empty))).unwrap_or_else(|| " kind=\"AutoFont\"".into());
                let tg = self.tag(k);
                self.empty(&tg, &a);
            }
            "LocalStringMapEntry" => {
                let tg = self.tag(k);
                let Some(l) = list(x).filter(|l| !is(l.get(1), "0")) else { return self.empty(&tg, "") };
                self.open(&tg, "");
                let n = num_of(l.get(1)) as usize;
                for j in 0..n {
                    let it = l.get(2 + j);
                    let mut lang = st(at(it, 0));
                    if lang == "#" && !language.is_empty() {
                        lang = language.to_string();
                    }
                    self.open("v8:item", "");
                    self.wleaf("v8:lang", &lang, "");
                    self.wleaf("v8:content", &st(at(it, 1)), "");
                    self.close("v8:item");
                }
                self.close(&tg);
            }
            "ChartLine" => {
                let tg = self.tag(k);
                let attrs = format!(" width=\"{}\" gap=\"{}\"", st(at(x, 4)), is(at(x, 7), "1"));
                if st(at(x, 3)) == "0" && k != "scaleLine" && !keep_none_line {
                    return self.empty(&tg, &attrs);
                }
                self.open(&tg, &attrs);
                let style = SCHEMA["enums"]["ChartLineType"].get(st(at(x, 3))).and_then(Value::as_str).unwrap_or("").to_string();
                self.wleaf("v8ui:style", &style, " xsi:type=\"v8ui:ChartLineType\"");
                self.close(&tg);
            }
            "Border" => {
                let border = match st(at(x, 3)).as_str() {
                    "0" => "WithoutBorder",
                    "1" => "Single",
                    "2" => "Embossed",
                    "3" => "Indented",
                    "4" => "Underline",
                    "7" => "Overline",
                    "200" => "Double",
                    _ => {
                        self.ok = false;
                        return;
                    }
                };
                let tg = self.tag(k);
                self.open(&tg, &format!(" width=\"{}\"", st(at(x, 4))));
                self.wleaf("v8ui:style", border, " xsi:type=\"v8ui:ControlBorderType\"");
                self.close(&tg);
            }
            _ => self.ok = false,
        }
    }
    fn t(&mut self, k: &str, ty: &str, x: Option<&B>) {
        self.typed(k, ty, x, "", false)
    }
    /// old records store the rectangle as doubles
    fn frac(&self, x: Option<&B>) -> String {
        let s = st(x);
        let number = num_of(x);
        let v: f64 = self.stream0.parse().unwrap_or(0.0);
        if v <= 40.0 && number.is_finite() && number != 0.0 {
            let magnitude = number.abs();
            let mut value = magnitude;
            if let Some(m) = crate::re!(r"(?i)^[+-]?(\d+)(?:\.(\d*))?(?:e([+-]?\d+))?$").captures(&s) {
                let fraction = m.get(2).map_or("", |x| x.as_str());
                let e: i32 = m.get(3).map_or(0, |x| x.as_str().parse().unwrap_or(0));
                let parsed = format!("{}{}", &m[1], fraction).parse::<f64>().unwrap_or(f64::NAN) * 10f64.powi(e - fraction.len() as i32);
                if parsed.is_finite() && parsed > 0.0 {
                    value = parsed;
                }
            }
            let exponent: i32 = format!("{magnitude:e}").split('e').nth(1).unwrap().parse().unwrap();
            let scale = 10f64.powi(14 - exponent);
            let rounded = if magnitude * (scale * 10.0) >= 2f64.powi(52) && scale.is_finite() {
                (magnitude * scale).floor() / scale
            } else {
                to_precision15(value)
            };
            return js_num(if number < 0.0 { -rounded } else { rounded });
        }
        if self.stream0 == "65" && crate::re!(r"^-?\d+(?:\.\d+)?$").is_match(&s) {
            return s;
        }
        if v < 73.0 {
            js_num(to_precision15(number))
        } else {
            s
        }
    }
    fn rect(&mut self, k: &str, r: &[B]) {
        let tg = self.tag(k);
        self.open(&tg, "");
        let g = |i: usize| r.get(i);
        let (l, rt, tp, b) = (self.frac(g(0)), self.frac(g(2)), self.frac(g(1)), self.frac(g(3)));
        self.leaf("left", &l);
        self.leaf("right", &rt);
        self.leaf("top", &tp);
        self.leaf("bottom", &b);
        self.close(&tg);
    }
}
/// Number(x.toPrecision(15))
fn to_precision15(x: f64) -> f64 {
    format!("{x:.14e}").parse().unwrap_or(x)
}

const SCALE_ENUMS: &[(&str, &[&str])] = &[
    ("showTitle", &["Auto", "DontShow", "Show"]),
    ("titleTextSource", &["Auto", "UseText", "AutoText"]),
    ("titlePlacement", &["WithAxis", "PlotArea", "SpecialArea"]),
    ("gridLinesShowMode", &["Show", "DontShow", "Auto"]),
    ("scaleLabelLocation", &["Auto", "None", "Inside", "Outside"]),
    ("scaleLocation", &["Auto", "BaseValue", "Edge"]),
    ("scaleMarkLocation", &["Auto", "Outside", "Inside", "Center", "None"]),
    ("showInChart", &["Auto", "Show", "DontShow"]),
];
fn pick<'a>(names: &[&'a str], v: &str) -> Option<&'a str> {
    let k: usize = v.parse().ok()?;
    (k.to_string() == v).then(|| names.get(k).copied()).flatten()
}

struct Cx<'v> {
    v: &'v V,
    auto_font: String,
    auto_color: String,
    keep_source_range: bool,
    early_drawing: bool,
}

fn label_area(w: &mut W, a: &[B], name: &str) {
    let tg = w.tag(name);
    w.open(&tg, "");
    if !is(a.get(1), "4") {
        w.t("location", "ChartLabelLocation", a.get(1));
    }
    if name == "labelArea" {
        if num_of(a.get(2)) != 0.5 {
            w.t("left", "EDouble", a.get(2));
        }
        if num_of(a.get(3)) != 0.5 {
            w.t("top", "EDouble", a.get(3));
        }
    }
    w.t("font", "Font", a.get(4));
    w.t("textColor", "Color", a.get(5));
    w.t("backColor", "Color", a.get(6));
    if name == "labelArea" && !is(a.get(7), "1") {
        w.t("transparent", "EBoolean", a.get(7));
    }
    w.t("border", "Border", a.get(8));
    w.t("borderColor", "Color", a.get(9));
    if name == "labelArea" {
        if !is(a.get(10), "4") {
            w.t("marker", "MarkerType", a.get(10));
        }
        if a.get(11).is_some() && !is(a.get(11), "2") {
            w.t("orientation", "LabelsOrientation", a.get(11));
        }
        if a.get(12).is_some() && !is(a.get(12), "0") {
            w.t("angle", "EDouble", a.get(12));
        }
    }
    w.close(&tg);
}

fn scale(w: &mut W, c: &Cx, k: &str) {
    let v = c.v;
    let stream_v: f64 = w.stream0.parse().unwrap_or(0.0);
    let Some(s) = v.get(k) else {
        let default_title = |c: &Cx| {
            let ac = lit(&c.auto_color);
            vec![B::T("\u{0}".into()), B::T("4".into()), B::T("\u{0}".into()), B::T("\u{0}".into()), lit(&c.auto_font), ac.clone(), ac.clone(), B::T("\u{0}".into()), lit(r#"["3","0",["0"],"0","1"]"#), ac]
        };
        if stream_v <= 47.0 && k == "pointsScale" && !is(v.get("xLabelsOrientation"), "2") {
            let tg = w.tag(k);
            w.open(&tg, "");
            label_area(w, &default_title(c), "titleArea");
            w.t("labelOrientation", "LabelsOrientation", v.get("xLabelsOrientation"));
            w.close(&tg);
            return;
        }
        if w.stream0 == "54" && k == "valuesScale" && !is(at(v.get("vsFormat"), 1), "0") {
            let tg = w.tag(k);
            w.open(&tg, "");
            label_area(w, &default_title(c), "titleArea");
            w.t("labelFormat", "LocalStringMapEntry", v.get("vsFormat"));
            w.close(&tg);
        }
        return;
    };
    let sl = list(Some(s));
    let a = sl.and_then(|l| list(l.get(5)));
    let s0 = st(sl.and_then(|l| l.first()));
    let has_options = s0 == "1" || s0 == "2";
    let legacy_title = w.stream0 == "65" && a.is_some_and(|a| is(a.first(), "0") && a.len() == 11 && is(a.get(10), "4"));
    let bad = match (sl, a) {
        (Some(sl), Some(a)) => {
            (s0 != "0" && !has_options)
                || list(sl.get(4)).is_none()
                || st(a.get(2)) != "0.5"
                || st(a.get(3)) != "0.5"
                || !is(a.get(7), "1")
                || if has_options && !legacy_title { js(Some(&B::L(a.iter().skip(10).cloned().collect()))) != r#"["4","2","0"]"# } else { a.len() != 11 || !is(a.get(10), "4") }
        }
        _ => true,
    };
    if bad {
        w.ok = false;
        return;
    }
    let (sl, a) = (sl.unwrap(), a.unwrap());
    let mut props: Vec<(String, String, Option<B>)> = Vec::new();
    let mut cursor = 6usize;
    let put = |props: &mut Vec<(String, String, Option<B>)>, name: &str, ty: &str, value: Option<&B>, def: &str| {
        if js(value) != def {
            props.push((name.into(), ty.into(), value.cloned()));
        }
    };
    put(&mut props, "showTitle", "", sl.get(1), "\"0\"");
    put(&mut props, "titleTextSource", "", sl.get(2), "\"0\"");
    put(&mut props, "titleText", "LocalStringMapEntry", sl.get(4), r#"["1","0"]"#);
    let title_props = props.len();
    put(&mut props, "titlePlacement", "", sl.get(3), "\"2\"");
    if has_options {
        let mut take = |c: &mut usize| {
            let v = sl.get(*c);
            *c += 1;
            v
        };
        let x = take(&mut cursor);
        put(&mut props, "gridLinesShowMode", "", x, "\"2\"");
        let x = take(&mut cursor);
        put(&mut props, "scaleLabelLocation", "", x, "\"0\"");
        let mut line = |props: &mut Vec<(String, String, Option<B>)>, c: &mut usize, name: &str, ok: &mut bool| {
            let flag = sl.get(*c);
            *c += 1;
            if is(flag, "0") {
                return;
            }
            let ln = sl.get(*c);
            *c += 1;
            if !is(flag, "1") || !list(ln).is_some_and(|l| l.len() >= 8) {
                *ok = false;
                return;
            }
            props.push((name.into(), "ChartLine".into(), ln.cloned()));
        };
        let mut ok = true;
        line(&mut props, &mut cursor, "gridLine", &mut ok);
        let ac = format!("{}", c.auto_color);
        let af = c.auto_font.clone();
        for (name, ty, def) in [("gridLineColor", "Color", ac.as_str()), ("labelFont", "Font", af.as_str()), ("labelColor", "Color", ac.as_str()), ("labelOrientation", "LabelsOrientation", "\"2\"")] {
            let x = sl.get(cursor);
            cursor += 1;
            put(&mut props, name, ty, x, def);
        }
        if list(sl.get(cursor)).is_none() {
            w.ok = false;
            return;
        }
        let x = sl.get(cursor);
        cursor += 1;
        put(&mut props, "labelFormat", "LocalStringMapEntry", x, r#"["1","0"]"#);
        line(&mut props, &mut cursor, "scaleLine", &mut ok);
        let x = sl.get(cursor);
        cursor += 1;
        put(&mut props, "scaleLineColor", "Color", x, &ac);
        let (step, angle, location) = (sl.get(cursor), sl.get(cursor + 1), sl.get(cursor + 2));
        cursor += 3;
        let x = sl.get(cursor);
        cursor += 1;
        put(&mut props, "maxLabelRows", "EInt", x, "\"0\"");
        put(&mut props, "labelAngle", "EInt", angle, "\"0\"");
        put(&mut props, "scaleLocation", "", location, "\"0\"");
        put(&mut props, "scaleStep", "EInt", step, "\"0\"");
        let x = sl.get(cursor);
        cursor += 1;
        put(&mut props, "scaleMarkLocation", "", x, "\"0\"");
        if s0 == "2" {
            let x = sl.get(cursor);
            cursor += 1;
            put(&mut props, "showInChart", "", x, "\"0\"");
        }
        if !ok {
            w.ok = false;
            return;
        }
    }
    if sl.len() != cursor {
        w.ok = false;
        return;
    }
    let auto = |x: Option<&B>| js(x) == c.auto_color;
    let border = list(a.get(8)).is_some_and(|b| is(b.get(3), "0") && is(b.get(4), "1"));
    if props.is_empty() && is(a.get(1), "4") && js(a.get(4)) == c.auto_font && auto(a.get(5)) && auto(a.get(6)) && auto(a.get(9)) && border {
        return;
    }
    let emit = |w: &mut W, p: &(String, String, Option<B>)| match SCALE_ENUMS.iter().find(|e| e.0 == p.0) {
        None => w.t(&p.0, &p.1, p.2.as_ref()),
        Some((_, opts)) => match pick(opts, &st(p.2.as_ref())) {
            Some(n) => w.leaf(&p.0, n),
            None => w.ok = false,
        },
    };
    let tg = w.tag(k);
    w.open(&tg, "");
    for p in &props[..title_props] {
        emit(w, p);
    }
    label_area(w, a, "titleArea");
    for p in &props[title_props..] {
        emit(w, p);
    }
    w.close(&tg);
}

fn optional_mode(w: &mut W, v: &V, name: &str, modes: &[&str]) {
    let Some(value) = v.get(name) else { return };
    if is(Some(value), "0") {
        return;
    }
    match pick(modes, &st(Some(value))) {
        Some(m) => w.leaf(name, m),
        None => w.ok = false,
    }
}

fn chart_value(w: &mut W, k: &str, value: Option<&B>) {
    let kind = is_str(at(value, 0)).unwrap_or("").to_string();
    let tg = w.tag(k);
    let v1 = at(value, 1);
    match kind.as_str() {
        "U" => w.empty(&tg, " xsi:nil=\"true\""),
        "N" => {
            let s = st(v1);
            let Some(m) = crate::re!(r"(?i)^(-?)(\d+)(?:\.(\d+))?(?:e([+-]?\d+))?$").captures(&s) else {
                w.ok = false;
                return;
            };
            let shift: i64 = m.get(4).map_or(0, |x| x.as_str().parse().unwrap_or(0));
            if shift.abs() > 1000 {
                w.ok = false;
                return;
            }
            let integer = &m[2];
            let fraction = m.get(3).map_or("", |x| x.as_str());
            let digits = format!("{integer}{fraction}");
            let point = integer.len() as i64 + shift;
            let text = if point <= 0 {
                format!("0.{}{digits}", "0".repeat((-point) as usize))
            } else if point >= digits.len() as i64 {
                format!("{digits}{}", "0".repeat((point - digits.len() as i64) as usize))
            } else {
                format!("{}.{}", &digits[..point as usize], &digits[point as usize..])
            };
            w.wleaf(&tg, &format!("{}{text}", &m[1]), " xsi:type=\"xs:decimal\"");
        }
        "S" if is_str(v1).is_some() => w.wleaf(&tg, is_str(v1).unwrap(), " xsi:type=\"xs:string\""),
        "B" if is(v1, "0") || is(v1, "1") => w.wleaf(&tg, if is(v1, "1") { "true" } else { "false" }, " xsi:type=\"xs:boolean\""),
        "D" if crate::re!(r"^\d{14}$").is_match(&st(v1)) => {
            let d = st(v1);
            let t = format!("{}-{}-{}T{}:{}:{}", &d[0..4], &d[4..6], &d[6..8], &d[8..10], &d[10..12], &d[12..14]);
            w.wleaf(&tg, &t, " xsi:type=\"xs:dateTime\"");
        }
        _ => w.ok = false,
    }
}

fn chart_item(w: &mut W, c: &Cx, k: &str, item: &Item, trend: Option<&Vec<B>>) {
    let undef = |x: Option<&B>| list(x).is_some_and(|l| l.len() == 1 && is_str(l.first()) == Some("U"));
    if !undef(item.get("valInfo")) || !undef(item.get("key")) {
        w.ok = false;
        return;
    }
    let language = if c.early_drawing && k == "realExSeriesData" { w.o.default_language.clone() } else { String::new() };
    let tg = w.tag(k);
    w.open(&tg, "");
    for (name, field, ty) in [
        ("id", "id", "ELong"),
        ("color", "color", "Color"),
        ("line", "line", "ChartLine"),
        ("marker", "marker", "MarkerType"),
        ("text", "text", "LocalStringMapEntry"),
        ("strIsChanged", "strIsChanged", "EBoolean"),
        ("isExpand", "expand", "EBoolean"),
        ("isIndicator", "indicator", "EBoolean"),
        ("colorPriority", "colorPriority", "EBoolean"),
    ] {
        let mut value = item.get(field).cloned();
        if k == "realPointData" && name == "marker" && crate::re!(r"^[4-7]$").is_match(&st(value.as_ref())) {
            value = Some(B::T("1".into()));
        }
        w.typed(name, ty, value.as_ref(), &language, c.keep_source_range && k == "realSeriesData");
    }
    for r in trend.map(|t| t.as_slice()).unwrap_or(&[]) {
        trendline(w, r);
    }
    w.close(&tg);
}

fn trendline(w: &mut W, record: &B) {
    let Some(rec) = list(Some(record)).filter(|r| r.len() == 14 && is(r.first(), "0")) else {
        w.ok = false;
        return;
    };
    let line = list(rec.get(3));
    let area = list(rec.get(13));
    let (Some(line), Some(area)) = (line.filter(|l| l.len() == 8), area.filter(|a| a.len() == 13 && is(a.first(), "1"))) else {
        w.ok = false;
        return;
    };
    let option = |w: &mut W, name: &str, value: Option<&B>, names: &[&str], def: &str| {
        let v = st(value);
        match pick(names, &v) {
            None => w.ok = false,
            Some(n) if v != def => w.leaf(name, n),
            _ => {}
        }
    };
    let enum_names = |ty: &str| -> Vec<(String, String)> { SCHEMA["enums"][ty].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string())).collect() };
    let option_enum = |w: &mut W, name: &str, value: Option<&B>, ty: &str, def: &str| {
        let v = st(value);
        match enum_names(ty).into_iter().find(|(k, _)| *k == v) {
            None => w.ok = false,
            Some((_, n)) if v != def => w.leaf(name, &n),
            _ => {}
        }
    };
    let tg = w.tag("trendline");
    w.open(&tg, "");
    option(w, "approximationType", rec.get(1), &["Linear", "Exponential", "Logarithmic", "Power", "Polynomial"], "0");
    if !is(rec.get(2), "3") {
        w.t("approximationDegree", "EInt", rec.get(2));
    }
    if !is(line.get(3), "1") || !is(line.get(4), "1") || !is(line.get(7), "0") {
        w.t("line", "ChartLine", rec.get(3));
    }
    option(w, "factor", rec.get(4), &["PointNumber", "PointValue", "Auto"], "2");
    if w.color_text(rec.get(5)).as_deref() != Some("auto") {
        w.t("color", "Color", rec.get(5));
    }
    if !is(at(rec.get(6), 1), "0") {
        w.t("text", "LocalStringMapEntry", rec.get(6));
    }
    for (i, name) in ["showInLegend", "showEquation", "showDeterminationFactor"].iter().enumerate() {
        if !is(rec.get(7 + i), "0") {
            w.t(name, "EBoolean", rec.get(7 + i));
        }
    }
    option_enum(w, "marker", rec.get(10), "MarkerType", "4");
    option(w, "stockChartUsedPointValue", rec.get(12), &["Open", "High", "Low", "Close", "OpenCloseAverage"], "4");
    let ea = w.tag("equationArea");
    w.open(&ea, "");
    if !is(area.get(1), "4") {
        w.t("location", "ChartLabelLocation", area.get(1));
    }
    if num_of(area.get(2)) != 0.5 {
        w.t("left", "EBigDecimal", area.get(2));
    }
    if num_of(area.get(3)) != 0.5 {
        w.t("top", "EBigDecimal", area.get(3));
    }
    w.t("font", "Font", area.get(4));
    w.t("textColor", "Color", area.get(5));
    w.t("backColor", "Color", area.get(6));
    if !is(area.get(7), "1") {
        w.t("transparent", "EBoolean", area.get(7));
    }
    w.t("border", "Border", area.get(8));
    w.t("borderColor", "Color", area.get(9));
    option_enum(w, "marker", area.get(10), "MarkerType", "4");
    option_enum(w, "orientation", area.get(11), "LabelsOrientation", "2");
    if num_of(area.get(12)) != 0.0 {
        w.t("angle", "EBigDecimal", area.get(12));
    }
    w.close(&ea);
    chart_value(w, "details", rec.get(11));
    w.close(&tg);
}

fn axis(w: &mut W, k: &str, a: Option<&B>) {
    let tg = w.tag(k);
    let Some(al) = list(a) else { return w.empty(&tg, "") };
    let range = list(al.get(2));
    let methods = ["AutoDetect", "UseValue", "UseValueWithLimitations"];
    let m = |x: Option<&B>| pick(&methods, &st(x));
    let r01 = |x: Option<&B>| is(x, "0") || is(x, "1");
    let Some(range) = range.filter(|r| is(al.first(), "0") && is(r.first(), "0") && r01(r.get(1)) && r01(r.get(3)) && m(al.get(3)).is_some() && m(al.get(4)).is_some()) else {
        w.ok = false;
        return;
    };
    let min = is(range.get(1), "0") || num_of(range.get(2)) != 0.0;
    let max = is(range.get(3), "0") || num_of(range.get(4)) != 0.0;
    if !min && !max && [al.get(1), al.get(3), al.get(4)].iter().all(|n| num_of(*n) == 0.0) {
        return w.empty(&tg, "");
    }
    w.open(&tg, "");
    if num_of(al.get(1)) != 0.0 && !num_of(al.get(1)).is_nan() {
        let t = num(al.get(1));
        w.leaf("baseValue", &t);
    }
    if min {
        let v = B::L(vec![B::S(if is(range.get(1), "1") { "N" } else { "D" }.into()), range.get(2).cloned().unwrap_or(B::T(String::new()))]);
        chart_value(w, "minValue", Some(&v));
    }
    if max {
        let v = B::L(vec![B::S(if is(range.get(3), "1") { "N" } else { "D" }.into()), range.get(4).cloned().unwrap_or(B::T(String::new()))]);
        chart_value(w, "maxValue", Some(&v));
    }
    if !is(al.get(4), "0") {
        w.leaf("minValueDetectionMethod", m(al.get(4)).unwrap());
    }
    if !is(al.get(3), "0") {
        w.leaf("maxValueDetectionMethod", m(al.get(3)).unwrap());
    }
    w.close(&tg);
}

fn references(w: &mut W, c: &Cx, name: &str) {
    let Some(lv) = c.v.get(name) else { return };
    let band = name.ends_with("Bands");
    let Some(l) = list(Some(lv)).filter(|l| is(l.first(), "0") && st(l.get(1)) == (l.len() as i64 - 2).to_string()) else {
        w.ok = false;
        return;
    };
    if l.len() == 2 {
        return;
    }
    let row_tag = if band { "referenceBand" } else { "referenceLine" };
    let tg = w.tag(name);
    w.open(&tg, "");
    for rr in &l[2..] {
        let Some(r) = list(Some(rr)).filter(|r| is(r.first(), "0")) else {
            w.ok = false;
            continue;
        };
        let mut at_ = if band { 5 } else { 3 };
        let mut nx = || {
            let v = r.get(at_);
            at_ += 1;
            v
        };
        let label = nx();
        let tooltip = nx();
        let area = nx();
        let color = nx();
        let alpha = if is(nx(), "1") { nx() } else { None };
        let line = nx();
        let border_color = if band { nx() } else { None };
        let border_alpha = if band && is(nx(), "1") { nx() } else { None };
        let details = nx();
        let position = nx();
        let (begin, end) = if band { (nx(), nx()) } else { (None, None) };
        let _ = &mut nx;
        if list(label).is_none() || list(tooltip).is_none() || list(area).is_none() || list(line).is_none() || list(details).is_none() || at_ != r.len() {
            w.ok = false;
            continue;
        }
        let rt = w.tag(row_tag);
        w.open(&rt, "");
        chart_value(w, if band { "begin" } else { "value" }, r.get(1));
        if is(r.get(2), "1") {
            w.t(if band { "beginIsPointNumber" } else { "valueIsPointNumber" }, "EBoolean", r.get(2));
        }
        if band {
            chart_value(w, "end", r.get(3));
            if is(r.get(4), "1") {
                w.t("endIsPointNumber", "EBoolean", r.get(4));
            }
        }
        if num_of(at(label, 1)) != 0.0 && !num_of(at(label, 1)).is_nan() {
            w.t("labelText", "LocalStringMapEntry", label);
        }
        if num_of(at(tooltip, 1)) != 0.0 && !num_of(at(tooltip, 1)).is_nan() {
            w.t("toolTip", "LocalStringMapEntry", tooltip);
        }
        label_area(w, list(area).unwrap(), "labelArea");
        let ln = list(line).unwrap();
        if !band && (!is(ln.get(3), "1") || !is(ln.get(4), "2") || !is(ln.get(7), "0")) {
            w.typed("line", "ChartLine", line, "", true);
        }
        if w.color_text(color).as_deref() != Some("auto") {
            w.t("color", "Color", color);
        }
        if alpha.is_some() {
            w.t("semitransparencyPercent", "EDouble", alpha);
        }
        if band {
            if !is(ln.get(3), "0") || !is(ln.get(4), "1") || !is(ln.get(7), "0") {
                w.typed("border", "ChartLine", line, "", true);
            }
            if w.color_text(border_color).as_deref() != Some("auto") {
                w.t("borderColor", "Color", border_color);
            }
            if border_alpha.is_some() {
                w.t("borderSemitransparencyPercent", "EDouble", border_alpha);
            }
        }
        if is_str(at(details, 0)) != Some("U") {
            chart_value(w, "details", details);
        }
        if is(position, "1") || is(position, "2") {
            let pt = w.tag("position");
            let attrs = if band { String::new() } else { format!(" xsi:type=\"{}\"", w.tag("ChartReferenceBandBorderPosition")) };
            w.wleaf(&pt, if is(position, "1") { "OnValue" } else { "BetweenValues" }, &attrs);
        } else if !is(position, "0") {
            w.ok = false;
        }
        if band {
            if !is(begin, "0") {
                w.t("displayAreaBegin", "EDouble", begin);
            }
            if !is(end, "1") {
                w.t("displayAreaEnd", "EDouble", end);
            }
        }
        w.close(&rt);
    }
    w.close(&tg);
}

fn palettes(w: &mut W, c: &Cx) {
    let v = c.v;
    let plain = |w: &W, b: Option<&B>| list(b).is_some_and(|b| w.color_text(b.get(2)).as_deref() == Some("auto") && w.color_text(b.get(3)).as_deref() == Some("auto") && is(b.get(4), "0") && is(b.get(5), "0"));
    let compatibility = if w.o.spreadsheet_compatibility > 0 { w.o.spreadsheet_compatibility } else { w.o.compatibility };
    let legacy = compatibility > 0 && compatibility < 80300;
    let pal = v.get("palette");
    let bands_pal = v.get("bandsPalette");
    if compatibility > 0 && compatibility <= 80308 && is(v.get("paletteKind"), "1") && plain(w, pal) && plain(w, bands_pal) && is(at(pal, 1), "1") && is(at(bands_pal, 1), "1") {
        return;
    }
    let mut main_written = false;
    for (name, b) in [("colorPaletteDescription", pal), ("referenceBandsColorPaletteDescription", bands_pal)] {
        let bands = name == "referenceBandsColorPaletteDescription";
        let Some(bl) = list(b) else { continue };
        let pl = plain(w, b);
        if is(bl.get(1), "14") && pl {
            if legacy && bands && main_written {
                let tg = w.tag(name);
                w.empty(&tg, "");
            }
            continue;
        }
        if pl && ((legacy && bands && is(bl.get(1), "1")) || (w.stream0 == "71" && st(bl.get(1)) == v.s("paletteKind"))) {
            continue;
        }
        let n5 = st(bl.get(5));
        if !crate::re!(r"^\d+$").is_match(&n5) || bl.len() != 6 + n5.parse::<usize>().unwrap_or(usize::MAX - 6) {
            w.ok = false;
            continue;
        }
        let tg = w.tag(name);
        w.open(&tg, "");
        if !is(bl.get(1), "14") {
            w.t("colorPalette", "PaletteKind", bl.get(1));
        }
        if w.color_text(bl.get(2)).as_deref() != Some("auto") {
            w.t("gradientPaletteStartColor", "Color", bl.get(2));
        }
        if w.color_text(bl.get(3)).as_deref() != Some("auto") {
            w.t("gradientPaletteEndColor", "Color", bl.get(3));
        }
        if bl.len() > 6 {
            let cp = w.tag("customPalette");
            w.open(&cp, "");
            for color in &bl[6..] {
                let ct = w.color_text(Some(color));
                if ct.is_none() {
                    w.ok = false;
                }
                match ct {
                    Some(c) if w.local_windows_colors && c.starts_with("win:") => {
                        w.wleaf("v8:Value", &format!("d5p1:{}", &c[4..]), " xsi:type=\"v8ui:Color\" xmlns:d5p1=\"http://v8.1c.ru/8.1/data/ui/colors/windows\"")
                    }
                    c => w.wleaf("v8:Value", &c.unwrap_or_default(), " xsi:type=\"v8ui:Color\""),
                }
            }
            w.close(&cp);
        }
        if !is(bl.get(4), "0") {
            w.t("gradientPaletteMaxColors", "EInt", bl.get(4));
        }
        w.close(&tg);
        if !bands {
            main_written = true;
        }
    }
}

fn special(w: &mut W, c: &Cx, k: &str) -> bool {
    let v = c.v;
    match k {
        "realExSeriesData" => {
            for (i, s) in v.series.iter().enumerate() {
                chart_item(w, c, "realSeriesData", s, v.trend.get(&i));
            }
            if let Some(e) = &v.ex {
                chart_item(w, c, "realExSeriesData", e, v.trend.get(&v.series.len()));
            }
        }
        "realPointCount" => {
            w.t("realPointCount", "EInt", v.get("realPointCount"));
            for p in &v.points {
                chart_item(w, c, "realPointData", p, None);
            }
        }
        "gaugeQualityBands" => {
            let b = v.get("gaugeQualityBands");
            let bl = list(b);
            let n = bl.map(|l| num_of(l.get(1))).unwrap_or(-1.0);
            let Some(bl) = bl.filter(|bl| n.fract() == 0.0 && n >= 0.0 && bl.len() == n as usize + 4) else {
                w.ok = false;
                return true;
            };
            let n = n as usize;
            let attr = format!(" useTextStr=\"{}\" useTooltipStr=\"{}\"", is(bl.get(n + 2), "1"), is(bl.get(n + 3), "1"));
            let tg = w.tag("gaugeQualityBands");
            if n == 0 {
                w.empty(&tg, &attr);
                return true;
            }
            w.open(&tg, &attr);
            for j in 0..n {
                let item = list(bl.get(j + 2));
                let modern = item.is_some_and(|i| is(i.first(), "3"));
                let Some(item) = item.filter(|i| (is(i.first(), "2") && i.len() == 10 || modern && i.len() == 12) && is(i.get(7), "0") && is(i.get(9), "0")) else {
                    w.ok = false;
                    break;
                };
                w.open("v8ui:item", "");
                let (bg, en) = (num(item.get(if modern { 10 } else { 1 })), num(item.get(if modern { 11 } else { 2 })));
                w.leaf("v8ui:begin", &bg);
                w.leaf("v8ui:end", &en);
                w.t("v8ui:backColor", "Color", item.get(3));
                w.t("v8ui:text", "LocalStringMapEntry", item.get(4));
                w.t("v8ui:tooltip", "LocalStringMapEntry", item.get(5));
                w.close("v8ui:item");
            }
            w.close(&tg);
        }
        "elementsChart" | "elementsLegend" | "elementsTitle" => {
            let from = match k {
                "elementsChart" => 0,
                "elementsLegend" => 4,
                _ => 8,
            };
            let r: Vec<B> = v.rects.iter().skip(from).take(4).cloned().collect();
            w.rect(k, &r);
        }
        "titleIsInit" | "legendIsInit" | "chartIsInit" => w.t(k, "EBoolean", v.get(k)),
        "translucencePercent" => {
            let o = num_of(v.get("opacity"));
            let t = if o > 100.0 { js_num(((255.0 - o) * 100.0 / 255.0).round()) } else { js_num(o) };
            w.leaf("translucencePercent", &t);
        }
        "funnelNeckHeightPercent" | "funnelNeckWidthPercent" | "funnelGapSumPercent" => {
            // a fraction as percents, without the float's tail (0.07 → 7, not 7.000000000000001)
            let t = js_num((num_of(v.get(k)) * 100.0 * 1e10).round() / 1e10);
            w.leaf(k, &t);
        }
        "valuesAxis" | "pointsAxis" => {
            axis(w, k, v.get(k));
            if k == "pointsAxis" {
                if v.get("minBubbleSize").is_some() && !is(v.get("minBubbleSize"), "1") {
                    w.t("minBubbleSize", "EInt", v.get("minBubbleSize"));
                }
                if v.get("maxBubbleSize").is_some() && !is(v.get("maxBubbleSize"), "20") {
                    w.t("maxBubbleSize", "EInt", v.get("maxBubbleSize"));
                }
            }
        }
        "pointsConnection" => match st(v.get("pointsConnection")).as_str() {
            "1" => w.leaf("pointsConnection", "Connect"),
            "2" => w.leaf("pointsConnection", "DontConnect"),
            _ => {}
        },
        "pointsScale" | "valuesScale" | "seriesScale" => scale(w, c, k),
        "isRandomizedNewValues" => {
            if v.get("isRandomizedNewValues").is_some() {
                w.t("isRandomizedNewValues", "EBoolean", v.get("isRandomizedNewValues"));
            }
            if v.data.is_empty() {
                return true;
            }
            let tg = w.tag("realDataItems");
            w.open(&tg, "");
            for d in &v.data {
                let it = w.tag("item");
                w.open(&it, "");
                chart_value(w, "valData", d.get("value"));
                chart_value(w, "valInfo", d.get("info"));
                w.t("toolTip", "EString", d.get("tooltip"));
                w.close(&it);
            }
            w.close(&tg);
        }
        "legendPlacement" | "plotAreaPlacement" | "titleAreaPlacement" => {
            if !is(v.get(k), "0") {
                let ty = SCHEMA["types"][k].as_str().unwrap_or("");
                w.t(k, ty, v.get(k));
            }
        }
        "splineMode" => optional_mode(w, v, k, &["None", "SmoothCurve"]),
        "valuesToolTipShowMode" => optional_mode(w, v, k, &["Auto", "ShowForNearestValue", "ShowOnHover", "DontShow"]),
        "pointsDropLinesShowMode" | "valuesDropLinesShowMode" => optional_mode(w, v, k, &["Auto", "Show", "DontShow"]),
        "colorPaletteDescription" => palettes(w, c),
        _ => return false,
    }
    true
}

/// chartSettingsXml: the settings' lines at `depth` tabs; Ok(None) where the export writes none,
/// Err where this port does not translate the chart yet.
pub fn chart_settings_xml(stream: &B, depth: usize, gantt: Option<&B>, dendrogram: Option<&B>, opts: &ChartOpts) -> Result<Option<Vec<String>>, String> {
    let Some(sl) = list(Some(stream)) else { return Ok(None) };
    let s0 = st(sl.first());
    if !VERSIONS.contains(&s0.as_str()) {
        return Ok(None);
    }
    if dendrogram.is_some() {
        return Err("дендрограмма пока не переводится".into());
    }
    let legacy_spreadsheet = opts.spreadsheet_compatibility > 0 && opts.spreadsheet_compatibility <= 80308;
    let Some(mut v) = read_chart_stream(sl, opts.compatibility, legacy_spreadsheet) else { return Ok(None) };
    let keep_source_range = is(v.get("isDataSourceMode"), "1") && (legacy_spreadsheet || opts.linked_spreadsheet_source || opts.native_spreadsheet_chart);
    if !keep_source_range && is(v.get("isDataSourceMode"), "1") && !v.series.is_empty() && !v.points.is_empty() {
        return Err("значения диаграммы из ячеек табличного документа пока не переводятся".into());
    }
    if opts.native_spreadsheet_chart && opts.linked_spreadsheet_source {
        return Err("связанная диаграмма табличного документа 8.5.4 пока не переводится".into());
    }
    let _ = advance_chart_ids;
    let p = opts.prefix.clone();
    let early_drawing = p == "d3p1" && (s0 == "22" || s0 == "24");
    let local_windows_colors = early_drawing || ((opts.format == "83" || opts.format == "85") && s0 == "40" && opts.compatibility > 0 && opts.compatibility < 80300);
    let mut w = W { lines: Vec::new(), d: depth, ok: true, p: p.clone(), o: opts, local_windows_colors, stream0: s0.clone() };
    let c = Cx {
        v: &v,
        auto_font: if s0 == "75" { r#"["8","3","0","1","100"]"# } else { r#"["7","3","0","1","100"]"# }.into(),
        auto_color: if s0 == "75" { r#"["4","4",["0"],"4"]"# } else { r#"["3","4",["0"]]"# }.into(),
        keep_source_range,
        early_drawing,
    };
    let ty = if gantt.is_some() { "GanttChart" } else { "Chart" };
    w.open(&opts.tag, &format!(" xmlns:{p}=\"http://v8.1c.ru/8.2/data/chart\" xsi:type=\"{p}:{ty}\""));
    let ct = w.tag("chart");
    if gantt.is_some() {
        w.open(&ct, "");
    }
    for k in CHART_ORDER.split(' ') {
        if k == "colorPaletteDescription" {
            for r in ["valuesReferenceLines", "pointsReferenceLines", "valuesReferenceBands", "pointsReferenceBands"] {
                references(&mut w, &c, r);
            }
        }
        if special(&mut w, &c, k) {
            continue;
        }
        match SCHEMA["types"].get(k).and_then(Value::as_str) {
            Some(t) => {
                let x = c.v.get(k).cloned();
                w.t(k, t, x.as_ref());
            }
            None => w.ok = false,
        }
    }
    optional_mode(&mut w, c.v, "selectionMode", &["Auto", "ValuesSelection", "PointsSelection", "None"]);
    if let Some(r) = c.v.get("innerRadiusDonutChart") {
        if !is(Some(r), "60") {
            let r = r.clone();
            w.t("innerRadiusDonutChart", "EInt", Some(&r));
        }
    }
    if let Some(g) = gantt {
        w.close(&ct);
        if w.ok {
            let wrote = gantt_xml(g, &mut w, opts.version == "2.22");
            w.ok = wrote && w.ok;
        }
    }
    w.close(&opts.tag);
    v.f.clear();
    Ok(w.ok.then_some(w.lines))
}

// ------------------------------------------------------------------ Gantt chart

fn gantt_unit(x: &str) -> Option<&'static str> {
    Some(match x {
        "10" => "Minute",
        "20" => "Hour",
        "30" => "Day",
        "40" => "Week",
        "50" => "Month",
        "70" => "Year",
        _ => return None,
    })
}
fn gantt_enum(name: &str, x: &str) -> Option<&'static str> {
    Some(match (name, x) {
        ("placement", "0") => "Top",
        ("dayFormatRule", "1") => "MonthDay",
        ("dayFormatRule", "2") => "WeekDay",
        ("dayFormatRule", "3") => "MonthDayWeekDay",
        ("keepScaleVariant", "1") => "Period",
        ("keepScaleVariant", "2") => "AllData",
        ("keepScaleVariant", "3") => "Auto",
        ("intervalDrawType", "0") => "Flat",
        ("intervalDrawType", "3") => "Gradient",
        ("verticalStretch", "0") => "None",
        ("verticalStretch", "2") => "StretchRowsAndData",
        ("showValueText", "0") => "None",
        ("showValueText", "1") => "Right",
        ("showPointsText", "0") => "Auto",
        ("showPointsText", "1") => "Show",
        ("showData", "0") => "Auto",
        ("textPlacement", "0") => "Auto",
        ("textPlacement", "1") => "Cut",
        ("intervalTextRepresentation", "0") => "Auto",
        _ => return None,
    })
}

fn gantt_xml(g: &B, w: &mut W, show_default_edit_step: bool) -> bool {
    let mut g: Vec<B> = list(Some(g)).cloned().unwrap_or_default();
    let mut ok = true;
    let mut edit_begin = None;
    let mut edit_end = None;
    let mut edit_step = String::new();
    let g0 = st(g.first());
    if g0 == "17" && g.len() == 27 {
        g.extend([lit(r#"["0","0","0"]"#), B::T("0".into()), B::T("0".into()), B::T("1".into())]);
    } else if g0 == "20" {
        let mut i = 33;
        let has_begin = st(g.get(i));
        i += 1;
        if has_begin == "1" {
            edit_begin = Some(st(g.get(i)));
            i += 1;
        } else if has_begin != "0" {
            return false;
        }
        let has_end = st(g.get(i));
        i += 1;
        if has_end == "1" {
            edit_end = Some(st(g.get(i)));
            i += 1;
        } else if has_end != "0" {
            return false;
        }
        edit_step = st(g.get(i));
        i += 1;
        let d14 = |x: &Option<String>| x.as_ref().is_none_or(|d| crate::re!(r"^\d{14}$").is_match(d));
        if i != g.len() || !d14(&edit_begin) || !d14(&edit_end) || !crate::re!(r"^[0-8]$").is_match(&edit_step) {
            return false;
        }
    } else if (g0 != "19" || g.len() != 33) && (g0 != "18" || g.len() != 31) {
        return false;
    }
    let gg = |i: usize| g.get(i).cloned();
    fn en(w: &mut W, ok: &mut bool, k: &str, n: Option<&str>) {
        if n.is_none() {
            *ok = false;
        }
        w.leaf(k, n.unwrap_or(""));
    }
    fn bool_(w: &mut W, ok: &mut bool, k: &str, x: Option<&B>) {
        if !is(x, "0") && !is(x, "1") {
            *ok = false;
        }
        w.t(k, "EBoolean", x);
    }
    fn date(w: &mut W, ok: &mut bool, k: &str, x: &str) {
        match crate::re!(r"^(\d{4})(\d\d)(\d\d)(\d\d)(\d\d)(\d\d)$").captures(x) {
            Some(m) => w.leaf(k, &format!("{}-{}-{}T{}:{}:{}", &m[1], &m[2], &m[3], &m[4], &m[5], &m[6])),
            None => *ok = false,
        }
    }
    let undef = |x: Option<&B>| list(x).is_some_and(|l| l.len() == 1 && is_str(l.first()) == Some("U"));
    let item = |w: &mut W, ok: &mut bool, name: &str, b: Option<&B>, points: bool| {
        let x = list(b).filter(|b| is(b.first(), if points { "1" } else { "0" })).and_then(|b| list(b.get(1)));
        let Some(x) = x.filter(|x| is(x.first(), "3") && is(x.get(1), "0") && is(x.get(2), "1") && is(x.get(3), "0")) else {
            *ok = false;
            return;
        };
        let val = x.get(4);
        let rec = list(val).filter(|v| is(v.first(), if points { "2" } else { "3" })).and_then(|v| list(v.get(1)));
        let Some(rec) = rec.filter(|r| is(r.first(), "8") && undef(r.get(6)) && undef(r.get(8))) else {
            *ok = false;
            return;
        };
        let tg = w.tag(name);
        w.open(&tg, "");
        w.t("testMode", "EBoolean", Some(&B::T("0".into())));
        let vt = w.tag("value");
        w.open(&vt, "");
        for (j, k) in ["itemKey", "key", "parentKey", "leftKey", "rightKey"].iter().enumerate() {
            let t = num(rec.get(1 + j));
            w.leaf(k, &t);
        }
        w.leaf("extKey", "0");
        w.t("title", "LocalStringMapEntry", rec.get(7));
        let (ck, bd) = (num(rec.get(9)), num(rec.get(10)));
        w.leaf("cacheKey", &ck);
        w.leaf("baseData", &bd);
        if points {
            w.t("font", "Font", at(val, 3));
            let picture = at(val, 2);
            let old_empty = g0 == "17" && js(picture) == r#"["3","0",["0"],{"s":""},"-1","-1","1","0"]"#;
            if !old_empty && !list(picture).is_some_and(|p| is(p.first(), "4") && is(p.get(1), "0")) {
                *ok = false;
            }
            let pt = w.tag("picture");
            w.empty(&pt, "");
        }
        w.close(&vt);
        let cc = list(x.get(5));
        let c = cc.filter(|cc| is(cc.first(), "0") && is(cc.get(1), "1")).and_then(|cc| list(cc.get(2)));
        let mc = c.filter(|c| is(c.first(), "0")).and_then(|c| list(c.get(1)));
        let Some(mc) = mc.filter(|mc| is(mc.first(), "0")) else {
            *ok = false;
            w.close(&tg);
            return;
        };
        let c = c.unwrap();
        let ci = w.tag("contentCacheItem");
        w.open(&ci, "");
        w.t("mainColor", "Color", mc.get(1));
        w.t("secondColor", "Color", mc.get(2));
        if points {
            w.t("backColor", "Color", c.get(2));
            w.t("textColor", "Color", c.get(3));
        } else {
            w.t("hatchBetweenIntervalsColor", "Color", c.get(2));
        }
        w.close(&ci);
        bool_(w, ok, "autoText", x.get(6));
        bool_(w, ok, "useValuesReverseBehavior", x.get(7));
        w.close(&tg);
    };
    let ticks = |w: &mut W, name: &str| {
        let tg = w.tag(name);
        w.open(&tg, "");
        w.leaf("ticks", "0");
        w.close(&tg);
    };
    item(w, &mut ok, "points", g.get(2), true);
    item(w, &mut ok, "series", g.get(3), false);
    if !is(g.get(4), "0") || !is(g.get(5), "0") {
        ok = false;
    }
    bool_(w, &mut ok, "drawEmpty", g.get(6));
    let ts = gg(7);
    let tsl = list(ts.as_ref()).cloned().unwrap_or_default();
    let n = if is(tsl.first(), "3") { num_of(tsl.get(2)) } else { f64::NAN };
    if !(n >= 0.0) || tsl.len() as f64 != 7.0 + n {
        return false;
    }
    let n = n as usize;
    let tt = w.tag("timeScale");
    w.open(&tt, "");
    en(w, &mut ok, "placement", gantt_enum("placement", &st(tsl.get(1))));
    for j in 0..n {
        let l = list(tsl.get(3 + j));
        let Some(l) = l.filter(|l| is(l.first(), "8") && l.len() == 12 && js(l.get(8)) == r#"["0",["1","0","0"]]"#) else {
            ok = false;
            continue;
        };
        let lt = w.tag("level");
        w.open(&lt, "");
        en(w, &mut ok, "measure", gantt_unit(&st(l.get(1))));
        let iv = num(l.get(2));
        w.leaf("interval", &iv);
        bool_(w, &mut ok, "show", l.get(3));
        w.t("line", "ChartLine", l.get(4));
        w.t("scaleColor", "Color", l.get(5));
        en(w, &mut ok, "dayFormatRule", gantt_enum("dayFormatRule", &st(l.get(6))));
        w.t("format", "LocalStringMapEntry", l.get(7));
        ticks(w, "labels");
        w.t("backColor", "Color", l.get(9));
        w.t("textColor", "Color", l.get(10));
        bool_(w, &mut ok, "showPereodicalLabels", l.get(11));
        w.close(&lt);
    }
    bool_(w, &mut ok, "transparent", tsl.get(3 + n));
    w.t("backColor", "Color", tsl.get(4 + n));
    w.t("textColor", "Color", tsl.get(5 + n));
    let cl = num(tsl.get(6 + n));
    w.leaf("currentLevel", &cl);
    w.close(&tt);
    en(w, &mut ok, "keepScaleVariant", gantt_enum("keepScaleVariant", &st(g.get(8))));
    en(w, &mut ok, "fixedVariantMeasure", gantt_unit(&st(g.get(9))));
    let fi = num(g.get(10));
    w.leaf("fixedVariantInterval", &fi);
    bool_(w, &mut ok, "autoFullInterval", g.get(11));
    date(w, &mut ok, "fullIntervalBegin", &st(g.get(12)));
    date(w, &mut ok, "fullIntervalEnd", &st(g.get(13)));
    date(w, &mut ok, "visualBegin", &st(g.get(14)));
    en(w, &mut ok, "intervalDrawType", gantt_enum("intervalDrawType", &st(g.get(15))));
    let nc = num(g.get(16));
    w.leaf("noneVariantChars", &nc);
    en(w, &mut ok, "noneVariantMeasure", gantt_unit(&st(g.get(17))));
    en(w, &mut ok, "verticalStretch", gantt_enum("verticalStretch", &st(g.get(18))));
    bool_(w, &mut ok, "verticalScrollEnable", g.get(19));
    en(w, &mut ok, "showValueText", gantt_enum("showValueText", &st(g.get(20))));
    w.t("extTitle", "LocalStringMapEntry", g.get(21));
    w.t("outboundColor", "Color", g.get(22));
    let background = g.get(23);
    let bticks = st(at(at(background, 1), 2));
    let bl = list(background);
    let good = bl.is_some_and(|b| {
        b.len() == 3
            && is(b.first(), "3")
            && list(b.get(1)).is_some_and(|x| x.len() == 3 && is(x.first(), "0") && js(x.get(1)) == r#"["1","0","0"]"#)
            && crate::re!(r"^\d+$").is_match(&bticks)
            && js(b.get(2)) == r#"["0","0"]"#
    }) && is(g.get(24), "0")
        && js(g.get(27)) == r#"["0","0","0"]"#
        && (is(g.get(30), "1") || g0 == "18" && is(g.get(30), "0"));
    if !good {
        ok = false;
    }
    let bt = w.tag("backIntervals");
    w.open(&bt, "");
    ticks(w, "collection");
    w.leaf("ticks", if bticks.is_empty() { "0" } else { &bticks });
    w.close(&bt);
    w.t("linksColor", "Color", g.get(25));
    w.t("linksLine", "ChartLine", g.get(26));
    en(w, &mut ok, "showPointsText", gantt_enum("showPointsText", &st(g.get(28))));
    en(w, &mut ok, "showData", gantt_enum("showData", &st(g.get(29))));
    let tp = g.get(31).map(|x| st(Some(x))).unwrap_or_else(|| "0".into());
    en(w, &mut ok, "textPlacement", gantt_enum("textPlacement", &tp));
    let itr = g.get(32).map(|x| st(Some(x))).unwrap_or_else(|| "0".into());
    en(w, &mut ok, "intervalTextRepresentation", gantt_enum("intervalTextRepresentation", &itr));
    if g0 == "20" {
        if let Some(b) = &edit_begin {
            date(w, &mut ok, "intervalEditBeginBorder", b);
        }
        if let Some(e) = &edit_end {
            date(w, &mut ok, "intervalEditEndBorder", e);
        }
        en(w, &mut ok, "intervalEditStep", pick(&["Auto", "Second", "Minute", "Hour", "Day", "Week", "Month", "Quarter", "Year"], &edit_step));
    } else if show_default_edit_step {
        w.leaf("intervalEditStep", "Auto");
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::js_num;
    #[test]
    fn numbers_as_js() {
        assert_eq!(js_num(0.1675), "0.1675");
        assert_eq!(js_num(1e21), "1e+21");
        assert_eq!(js_num(1e-7), "1e-7");
        assert_eq!(js_num(0.000001), "0.000001");
        assert_eq!(js_num(-25.0), "-25");
        assert_eq!(js_num(123456789012.5), "123456789012.5");
    }
}
