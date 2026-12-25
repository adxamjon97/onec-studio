//! The files beside a descriptor: a job's schedule, additional indexes, a common picture, templates,
//! command interfaces (v8-cf-export.js scheduleXml, additionalIndexes, pictureContent, ciXml).
use super::ctx::Ctx;
use super::rec::{is_digits, js_str, list, st, tok};
use super::unpack::{document_of, ext_version};
use crate::from_bin::{utf8, Val};
use crate::to_bin::brace::{parse, B};
use crate::to_bin::cf::data::r;
use anyhow::{anyhow, Result};

struct Sched {
    dates: [String; 5],
    nums: [i64; 7],
    week_days: Vec<i64>,
    months: Vec<i64>,
    detailed: Vec<Sched>,
}
fn decode_schedule(v: &B, depth: usize) -> Option<Sched> {
    let l = v.list()?;
    if l.len() < 15 || depth >= 32 {
        return None;
    }
    let mut dates: [String; 5] = Default::default();
    for (k, d) in dates.iter_mut().enumerate() {
        let s = tok(l.get(k))?;
        if s.len() != 14 || !is_digits(s) {
            return None;
        }
        *d = s.into();
    }
    let int = |x: Option<&B>| -> Option<i64> { tok(x).filter(|s| crate::re!(r"^-?\d+$").is_match(s))?.parse().ok() };
    let mut i = 8;
    let take_list = |i: &mut usize| -> Option<Vec<B>> {
        let count = int(l.get(*i))?;
        *i += 1;
        if count < 0 || count as usize > l.len() - *i {
            return None;
        }
        let items = l[*i..*i + count as usize].to_vec();
        *i += count as usize;
        Some(items)
    };
    let week_days = take_list(&mut i)?;
    let wdm = int(l.get(i))?;
    let dim = int(l.get(i + 1))?;
    i += 2;
    let months = take_list(&mut i)?;
    let wp = int(l.get(i))?;
    let drp = int(l.get(i + 1))?;
    i += 2;
    let children = take_list(&mut i)?;
    if i != l.len() {
        return None;
    }
    let nums = [int(l.get(5))?, int(l.get(6))?, int(l.get(7))?, wdm, dim, wp, drp];
    let detailed: Option<Vec<Sched>> = children.iter().map(|c| decode_schedule(c, depth + 1)).collect();
    let week_days: Option<Vec<i64>> = week_days.iter().map(|x| int(Some(x))).collect();
    let months: Option<Vec<i64>> = months.iter().map(|x| int(Some(x))).collect();
    Some(Sched { dates, nums, week_days: week_days?, months: months?, detailed: detailed? })
}
fn schedule_lines(v: &Sched, tag: &str, tabs: &str) -> Vec<String> {
    let d = |s: &str| format!("{}-{}-{}", &s[0..4], &s[4..6], &s[6..8]);
    let t = |s: &str| format!("{}:{}:{}", &s[8..10], &s[10..12], &s[12..14]);
    let attrs = format!(
        "BeginDate=\"{}\" EndDate=\"{}\" BeginTime=\"{}\" EndTime=\"{}\" CompletionTime=\"{}\" CompletionInterval=\"{}\" RepeatPeriodInDay=\"{}\" RepeatPause=\"{}\" WeekDayInMonth=\"{}\" DayInMonth=\"{}\" WeeksPeriod=\"{}\" DaysRepeatPeriod=\"{}\"",
        d(&v.dates[0]), d(&v.dates[1]), t(&v.dates[2]), t(&v.dates[3]), t(&v.dates[4]), v.nums[0], v.nums[1], v.nums[2], v.nums[3], v.nums[4], v.nums[5], v.nums[6]
    );
    let join = |x: &[i64]| x.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" ");
    let mut out = vec![
        format!("{tabs}<{tag} {attrs}>"),
        format!("{tabs}\t{}", if v.week_days.is_empty() { "<ent:WeekDays/>".into() } else { format!("<ent:WeekDays>{}</ent:WeekDays>", join(&v.week_days)) }),
        format!("{tabs}\t{}", if v.months.is_empty() { "<ent:Months/>".into() } else { format!("<ent:Months>{}</ent:Months>", join(&v.months)) }),
    ];
    for c in &v.detailed {
        out.extend(schedule_lines(c, "ent:DetailedDailySchedules", &format!("{tabs}\t")));
    }
    out.push(format!("{tabs}</{tag}>"));
    out
}
pub fn schedule_xml(ctx: &Ctx, t: &B, notes: &mut Vec<String>, where_: &str) -> Option<String> {
    let Some(s) = decode_schedule(t, 0) else {
        notes.push(format!("{where_}: расписание не распознано"));
        return None;
    };
    let mut lines = vec![format!("<JobSchedule xmlns=\"http://v8.1c.ru/8.3/xcf/extrnprops\" xmlns:ent=\"http://v8.1c.ru/8.1/data/enterprise\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"{}\">", ext_version(ctx))];
    lines.extend(schedule_lines(&s, "Schedule", "\t"));
    lines.push("</JobSchedule>".into());
    Some(document_of(&lines))
}

/// A standard field of an additional index by its code (Code, Date, Period…), as the stream writes it.
pub fn index_standard(kind: &str, code: &str) -> Option<&'static str> {
    Some(match (kind, code) {
        ("Catalog", "-2") => "Code",
        ("Catalog", "-3") => "Description",
        ("Catalog" | "Document", "-5") => "Ref",
        ("Document", "-2") => "Number",
        ("Document", "-3") => "Date",
        ("DocumentJournal", "-2") => "Number",
        ("DocumentJournal", "-100") => "Date",
        ("DocumentJournal", "-101") => "Ref",
        ("AccumulationRegister" | "InformationRegister", "-2") => "Period",
        ("AccumulationRegister" | "InformationRegister", "-3") => "Recorder",
        ("AccumulationRegister" | "InformationRegister", "-4") => "LineNumber",
        _ => return None,
    })
}

/// AdditionalIndexes.xml and the number of fields it could not name.
pub fn additional_indexes(ctx: &Ctx, kind: &str, text: &str, _base: &str) -> Result<(String, usize)> {
    let t = parse(text)?;
    let lst = t.items().get(1).ok_or_else(|| anyhow!("нет списка"))?.items();
    let n: usize = lst.first().map(js_str).unwrap_or_default().parse().unwrap_or(0);
    let mut bad = 0;
    let mut out = vec![format!("<AdditionalIndexes xmlns=\"http://v8.1c.ru/8.3/xcf/extrnprops\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"{}\">", ext_version(ctx))];
    let standard = |code: &str| index_standard(kind, code);
    let field = |f: &B, bad: &mut usize| -> String {
        let rr = super::rec::at_path(f, ".2.1").map(|x| x.items()).unwrap_or(&[]);
        let r0 = rr.first().map(js_str).unwrap_or_default();
        let name: Option<String> = if rr.len() > 1 {
            ctx.names.get(&js_str(&rr[1])).cloned()
        } else {
            standard(&r0)
                .map(str::to_string)
                .or_else(|| if kind.ends_with("Register") { super::conv::bag_code(kind, &format!("{{{r0}}}")) } else { None })
                .or_else(|| (r0 == "-5").then(|| "Ref".to_string()))
        };
        match name {
            Some(n) => super::conv::esc(n.rsplit('.').next().unwrap_or("")),
            None => {
                *bad += 1;
                format!("?{}", rr.iter().map(js_str).collect::<Vec<_>>().join(":"))
            }
        }
    };
    #[allow(clippy::needless_range_loop)] // `n` comes from the file: an empty list with n = 0 must not panic
    for i in 1..=n {
        let r = super::rec::at_path(&lst[i], ".2").map(|x| x.items()).unwrap_or(&[]);
        let tid = super::rec::at_path(&lst[i], ".2.5.1").map(js_str).unwrap_or_default();
        let table = ctx.names.get(&tid).cloned().unwrap_or_else(|| format!("?{tid}")).replacen(".TabularSection.", ".", 1);
        out.push(format!("\t<AdditionalIndex id=\"{}\">", r.get(1).map(js_str).unwrap_or_default()));
        out.push(format!("\t\t<Name>{}</Name>", super::conv::esc(st(r.get(4)).unwrap_or(""))));
        out.push(format!("\t\t<Table>{}</Table>", super::conv::esc(&table)));
        for (tag, l) in [("IndexedFields", r.get(2)), ("AdditionalFields", r.get(3))] {
            let l = l.map(|x| x.items()).unwrap_or(&[]);
            let k: usize = l.first().map(js_str).unwrap_or_default().parse().unwrap_or(0);
            if k == 0 {
                out.push(format!("\t\t<{tag}/>"));
                continue;
            }
            out.push(format!("\t\t<{tag}>"));
            for x in &l[1..=k] {
                let f = field(x, &mut bad);
                out.push(format!("\t\t\t<Field>{f}</Field>"));
            }
            out.push(format!("\t\t</{tag}>"));
        }
        out.push("\t</AdditionalIndex>".into());
    }
    out.push("</AdditionalIndexes>".into());
    Ok((document_of(&out), bad))
}

/// The aggregates of an accumulation register: `<id>.3`, a value table. Its columns: the aggregate's id, use, periodicity,
/// then one boolean column per dimension (the column's key names the dimension); a row per aggregate.
/// Aggregates.xml and the number of dimensions it could not name.
pub fn aggregates(ctx: &Ctx, text: &str) -> Result<(String, usize)> {
    let t = parse(text)?;
    let table = super::rec::at_path(&t, ".1").ok_or_else(|| anyhow!("нет таблицы"))?;
    let cols = super::rec::at_path(table, ".1").map(|c| c.items()).unwrap_or(&[]);
    let mut bad = 0;
    // column index → the dimension's name, for the boolean columns
    let mut dims: Vec<(String, String)> = Vec::new();
    for c in cols.iter().skip(1) {
        let c = c.items();
        let ix = c.first().map(js_str).unwrap_or_default();
        let key = st(c.get(1)).unwrap_or("");
        if key.is_empty() {
            continue;
        }
        let id = parse(key).ok().and_then(|k| super::rec::at_path(&k, ".2.1").map(js_str)).unwrap_or_default();
        match ctx.names.get(&id) {
            Some(n) => dims.push((ix, n.clone())),
            None => {
                bad += 1;
                dims.push((ix, format!("?{id}")));
            }
        }
    }
    let rows = super::rec::at_path(table, ".2").map(|r| r.items()).unwrap_or(&[]);
    // the rows: {1, n, row…}; a row {2, its number, 5, {"#", type, {1, id}}, {"N", use}, {"N", periodicity}, {"B", 0|1}…, 0}
    let rows = rows.iter().filter_map(|x| x.list()).find(|l| l.first().map(js_str).as_deref() == Some("1")).map(|l| &l[2..]).unwrap_or(&[]);
    let mut out = vec![format!("<AccumulationRegisterAggregates xmlns=\"http://v8.1c.ru/8.3/xcf/extrnprops\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"{}\">", ext_version(ctx))];
    for row in rows {
        let r = row.items();
        let cell = |k: usize| r.get(3 + k).and_then(|c| c.list()).and_then(|c| c.get(1)).map(js_str).unwrap_or_default();
        let id = r.get(3).and_then(|c| super::rec::at_path(c, ".2.1")).map(js_str).unwrap_or_default();
        out.push(format!("\t<Aggregate id=\"{id}\">"));
        out.push(format!("\t\t<Use>{}</Use>", aggregate_use(&cell(1)).unwrap_or("Auto")));
        out.push(format!("\t\t<Periodicity>{}</Periodicity>", aggregate_periodicity(&cell(2)).unwrap_or("Auto")));
        if dims.is_empty() {
            out.push("\t\t<Dimensions/>".into());
        } else {
            out.push("\t\t<Dimensions>".into());
            for (ix, name) in &dims {
                let k: usize = ix.parse().unwrap_or(0);
                let on = cell(k) == "1";
                out.push(format!("\t\t\t<Dimension ref=\"{}\">{on}</Dimension>", super::conv::esc(name)));
            }
            out.push("\t\t</Dimensions>".into());
        }
        out.push("\t</Aggregate>".into());
    }
    out.push("</AccumulationRegisterAggregates>".into());
    Ok((document_of(&out), bad))
}

/// The use of an aggregate by its number in the stream (learned from ibcmd 8.5.4 saves).
pub fn aggregate_use(n: &str) -> Option<&'static str> {
    Some(match n {
        "0" => "Auto",
        "1" => "Always",
        _ => return None,
    })
}

/// The periodicity of an aggregate by its number in the stream (learned from ibcmd 8.5.4 saves).
pub fn aggregate_periodicity(n: &str) -> Option<&'static str> {
    Some(match n {
        "0" => "Nonperiodical",
        "1" => "Auto",
        "2" => "Day",
        "3" => "Month",
        "4" => "Quarter",
        "5" => "HalfYear",
        "6" => "Year",
        _ => return None,
    })
}

/// A common picture as written: the lines of its XML and the picture file (name, bytes), if any.
pub type Picture = (Vec<String>, Option<(String, Vec<u8>)>);

/// A common picture: <id>.0 {1, {load transparent, 0, x, y}, picture}.
pub fn picture_content(t: &B) -> Option<Picture> {
    let f = list(t.items().get(1).filter(|x| x.list().is_some()));
    let lt = f.and_then(|f| tok(f.first())) == Some("1");
    let num = |i: usize| f.and_then(|f| tok(f.get(i))).and_then(|x| x.parse::<f64>().ok()).unwrap_or(f64::NAN);
    let (x, y) = (num(2), num(3));
    let pixel = (x >= 0.0 && y >= 0.0).then(|| (f.unwrap()[2].t().to_string(), f.unwrap()[3].t().to_string()));
    fn find<'a>(x: &'a B, rec: &mut Option<&'a B>, blob: &mut Option<&'a str>) {
        if rec.is_some() || blob.is_some() {
            return;
        }
        let Some(l) = x.list() else { return };
        if crate::from_bin::form::element::is_picture(x) {
            *rec = Some(x);
            return;
        }
        for y in l {
            if blob.is_some() {
                break;
            }
            if let B::B64(b) = y {
                *blob = Some(b);
            } else {
                find(y, rec, blob);
            }
        }
    }
    let (mut rec, mut blob) = (None, None);
    find(t, &mut rec, &mut blob);
    let pv = if let Some(rec) = rec {
        crate::from_bin::form::element::picture_value(Some(rec), "Picture", false)?
    } else {
        let data = crate::from_bin::b64(blob?);
        let name = format!("Picture.{}", crate::from_bin::form::element::picture_ext_pub(&data));
        crate::from_bin::form::element::Pic { r#ref: None, file: Some((name, data)), transparent: false, pixel: None }
    };
    let mut xml = vec![match (&pv.r#ref, &pv.file) {
        (Some(r), _) => format!("<xr:Ref>{}</xr:Ref>", super::conv::esc(r)),
        (None, Some((n, _))) => format!("<xr:Abs>{}</xr:Abs>", super::conv::esc(n)),
        _ => String::new(),
    }];
    xml.push(format!("<xr:LoadTransparent>{}</xr:LoadTransparent>", if lt { "true" } else { "false" }));
    if let Some((x, y)) = pixel {
        xml.push(format!("<xr:TransparentPixel x=\"{x}\" y=\"{y}\"/>"));
    }
    Some((xml, pv.file))
}

/// A template's content, as files under its Ext/ (v8-export.js templateContent).
pub fn template_content(ctx: &Ctx, name: &str, tt: &str, bytes: &[u8], notes: &mut Vec<String>) -> Vec<(String, super::unpack::File)> {
    use super::unpack::File;
    match tt {
        "TextDocument" => vec![("Template.txt".into(), File::Bin(bytes.to_vec()))],
        "ActiveDocument" => vec![("Template.bin".into(), File::Bin(bytes.to_vec()))],
        "BinaryData" | "AddIn" | "AnalyticsSystemSchema" => {
            fn find(b: &B) -> Option<&str> {
                match b {
                    B::B64(s) => Some(s),
                    B::L(l) => l.iter().find_map(find),
                    _ => None,
                }
            }
            let data = crate::from_bin::first_base64(bytes).or_else(|| parse(&utf8(bytes)).ok().as_ref().and_then(|v| find(v).map(crate::from_bin::b64)));
            match data {
                Some(d) => vec![("Template.bin".into(), File::Bin(d))],
                None => {
                    notes.push(format!("Макет {name}: нет данных"));
                    Vec::new()
                }
            }
        }
        "DataCompositionSchema" | "DataCompositionAppearanceTemplate" => {
            // the types of the extension's own (an extension beside its parent: the parent's by uuid)
            let own_types: Option<std::collections::HashMap<String, String>> = match (&ctx.parent_types, ctx.ext) {
                (Some(pt), true) => Some(ctx.types.iter().filter(|(k, _)| !pt.contains_key(*k)).map(|(k, v)| (k.clone(), v.clone())).collect()),
                _ => None,
            };
            let tops = ctx.tops.get_or_init(|| if ctx.ext {
                Default::default()
            } else {
                ctx.names.values().filter(|n| crate::re!(r"^\w+\.[^.]+$").is_match(n)).map(|n| n.to_lowercase()).collect()
            });
            let exists = |k: &str, n: &str| tops.contains(&format!("{k}.{n}").to_lowercase());
            let opts = crate::from_bin::dcs::DcsOpts {
                v85: ctx.fmt == "85",
                // "854" apart from "85": 8.5.4 writes some values in its own way (pictures)
                format: if ctx.profile == "854" { "854".into() } else { ctx.fmt.clone() },
                names: Some(&ctx.names),
                types: Some(own_types.as_ref().unwrap_or(&ctx.types)),
                ref_exists: if ctx.ext { None } else { Some(&exists) },
                any_ib: Some(ctx.any_ib),
                html82: ctx.html82,
                script_variant: ctx.script_variant.clone(),
                compatibility: if ctx.ext { ctx.parent_compatibility_mode } else { ctx.compat },
                designer: false,
            };
            if tt == "DataCompositionSchema" {
                return crate::from_bin::dcs::schema_files(name, bytes, &opts, notes).into_iter().map(|(f, d)| (f, File::Bin(d))).collect();
            }
            let s = utf8(bytes);
            let Some(at) = s.find("<?xml") else {
                notes.push(format!("Макет {name}: нет XML"));
                return Vec::new();
            };
            let xml = crate::from_bin::dcs::normalize_appearance_template(&s[at..], opts.v85, &opts.format);
            let xml = crate::from_bin::dcs::localize_appearance_template(&xml, ctx.script_variant.as_deref());
            vec![("Template.xml".into(), File::Bin(format!("{}{xml}", crate::from_bin::BOM).into_bytes()))]
        }
        "SpreadsheetDocument" => {
            let own;
            let types = match (&ctx.parent_types, ctx.ext) {
                (Some(pt), true) => {
                    own = ctx.types.iter().filter(|(k, _)| !pt.contains_key(*k)).map(|(k, v)| (k.clone(), v.clone())).collect::<std::collections::HashMap<_, _>>();
                    &own
                }
                _ => &ctx.types,
            };
            let opts = crate::from_bin::mxl::MxlOpts {
                format: if ctx.fmt == "85" || ctx.fmt == "854" { "85".into() } else { "83".into() },
                names: Some(&ctx.names),
                parent_names: if ctx.ext { ctx.parent_names.as_ref() } else { None },
                types: Some(types),
                compatibility: (if ctx.ext { ctx.parent_compatibility_mode } else { ctx.compat }).unwrap_or(0),
                pivot_appearance: false,
                version: super::unpack::ext_version(ctx).to_string(),
            };
            match crate::from_bin::mxl::spreadsheet_xml(bytes, &opts) {
                Ok((text, ns)) => {
                    notes.extend(ns.into_iter().map(|n| format!("Макет {name}: {n}")));
                    vec![("Template.xml".into(), File::Bin(text.into_bytes()))]
                }
                Err(e) => {
                    notes.push(format!("Макет {name}: {e}"));
                    Vec::new()
                }
            }
        }
        "HTMLDocument" => crate::from_bin::external::html_pages(name, bytes, super::unpack::ext_version(ctx), notes)
            .into_iter()
            .map(|(f, d)| (f, File::Bin(d)))
            .collect(),
        k => {
            notes.push(format!("Макет {name} ({k}) пока не переводится"));
            Vec::new()
        }
    }
}

/// A command interface (Subsystem .1, the configuration's .9 / .a).
struct Ci {
    visibility: Vec<Vec<B>>,
    placement: Vec<Vec<B>>,
    order: Vec<Vec<B>>,
    subsystems: Vec<Vec<B>>,
    groups: Vec<Vec<B>>,
    subsystem_visibility: Vec<Vec<B>>,
}
fn ci_section(t: &[B], i: &mut usize, size: usize) -> Option<Vec<Vec<B>>> {
    let f = tok(t.get(*i));
    *i += 1;
    if f == Some("0") {
        return Some(Vec::new());
    }
    if f != Some("1") {
        return None;
    }
    let count = tok(t.get(*i)).filter(|c| is_digits(c))?;
    *i += 1;
    let n: usize = count.parse().ok()?;
    if n > t.len().saturating_sub(*i) / size {
        return None;
    }
    let out = (0..n).map(|k| t[*i + k * size..*i + (k + 1) * size].to_vec()).collect();
    *i += n * size;
    Some(out)
}
fn ci_parse(t: &B) -> Option<Ci> {
    let t = t.list()?;
    if !matches!(tok(t.first()), Some("5" | "7")) {
        return None;
    }
    let mut i = 1;
    let visibility = ci_section(t, &mut i, 2)?;
    let placement = ci_section(t, &mut i, 3)?;
    let order = ci_section(t, &mut i, 2)?;
    let subsystems = ci_section(t, &mut i, 1)?;
    let groups = ci_section(t, &mut i, 1)?;
    let subsystem_visibility = if i < t.len() { ci_section(t, &mut i, 2)? } else { Vec::new() };
    Some(Ci { visibility, placement, order, subsystems, groups, subsystem_visibility })
}
fn kind_of_name(full: &str) -> String {
    full.split('.').enumerate().filter(|(i, _)| i % 2 == 0).map(|x| x.1).collect::<Vec<_>>().join(".")
}
fn ci_ref(ctx: &Ctx, r0: &str, id: &str) -> Option<String> {
    if !is_uuid(id) {
        return None;
    }
    let full = ctx.names.get(id)?;
    if crate::re!(r"\.(Command)\.[^.]+$").is_match(full) || full.starts_with("CommonCommand.") {
        return (r0 == "0").then(|| full.clone());
    }
    let s = r(&["ci", "std", &format!("{} {r0}", kind_of_name(full))]).as_str()?;
    let cells = || Some(format!("{r0}:{id}"));
    if ctx.no_std_commands.contains(id) {
        return cells();
    }
    if s == "CreateFolder" && ctx.table_lacks.get(full).is_some_and(|l| l.contains("IsFolder")) {
        return cells();
    }
    if s == "Open" && ctx.no_processor_open_command.contains(id) {
        return cells();
    }
    if s == "Create" && ctx.recorder_only.contains(id) {
        return cells();
    }
    Some(format!("{full}.StandardCommand.{s}"))
}
fn is_uuid(s: &str) -> bool {
    super::rec::is_uuid(s)
}

/// A subsystem's or the configuration's command interface (v8-cf-export.js ciXml).
pub fn ci_xml(ctx: &Ctx, t: &B, notes: &mut Vec<String>, where_: &str) -> Option<String> {
    let Some(c) = ci_parse(t) else {
        notes.push(format!("{where_}: командный интерфейс не распознан"));
        return None;
    };
    let esc = super::conv::esc;
    let mut bad = 0;
    let mut out = vec![format!(
        "<CommandInterface xmlns=\"http://v8.1c.ru/8.3/xcf/extrnprops\" xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"{}\">",
        ext_version(ctx)
    )];
    let name = |rf: &B, bad: &mut i32| -> String {
        let l = rf.list();
        if let Some(l) = l {
            if l.len() == 1 && tok(l.first()).is_some_and(|x| crate::re!(r"^-?\d+$").is_match(x)) {
                return js_str(&l[0]);
            }
            if l.len() == 2 && tok(l.first()).is_some_and(|x| crate::re!(r"^-?\d+$").is_match(x)) && tok(l.get(1)).is_some_and(is_uuid) {
                let (a, b) = (js_str(&l[0]), js_str(&l[1]));
                return ci_ref(ctx, &a, &b).unwrap_or(format!("{a}:{b}"));
            }
        }
        *bad += 1;
        match l {
            Some(l) if l.len() > 1 => format!("{}:{}", js_str(&l[0]), js_str(&l[1])),
            Some(l) if !l.is_empty() => js_str(&l[0]),
            _ => "?".into(),
        }
    };
    let group = |g: &B, bad: &mut i32| -> String {
        let g = js_str(g);
        if let Some(n) = ctx.names.get(&g) {
            return n.clone();
        }
        if let Some(n) = r(&["ci", "groups", &g]).as_str() {
            return n.to_string();
        }
        if is_uuid(&g) {
            return g;
        }
        *bad += 1;
        format!("?{g}")
    };
    let bool_of = |b: Option<&B>| if b.and_then(|b| b.list()).is_some_and(|l| tok(l.get(1)) == Some("1")) { "true" } else { "false" };
    let visibility = |out: &mut Vec<String>, notes: &mut Vec<String>, section: &str, row: &str, entries: &[Vec<B>], resolve: &mut dyn FnMut(&B) -> String| {
        if entries.is_empty() {
            return;
        }
        out.push(format!("\t<{section}>"));
        for x in entries {
            let v = x.get(1).and_then(|b| b.list()).and_then(|l| l.get(1));
            let vl = v.and_then(|v| v.list());
            let k: usize = vl.and_then(|l| tok(l.get(2))).and_then(|k| k.parse().ok()).unwrap_or(0);
            if v.is_some() && (vl.is_none() || !tok(vl.and_then(|l| l.get(2))).is_some_and(is_digits) || k > (vl.map_or(0, |l| l.len()).saturating_sub(3)) / 2) {
                notes.push(format!("{where_}: не распознана видимость командного интерфейса"));
                continue;
            }
            let common = vl.and_then(|l| l.get(1));
            out.push(format!("\t\t<{row} name=\"{}\">", esc(&resolve(&x[0]))));
            out.push("\t\t\t<Visibility>".into());
            out.push(format!("\t\t\t\t<xr:Common>{}</xr:Common>", bool_of(common)));
            for q in 0..k {
                let l = vl.unwrap();
                let id = js_str(&l[3 + 2 * q]);
                out.push(format!("\t\t\t\t<xr:Value name=\"{}\">{}</xr:Value>", esc(ctx.names.get(&id).unwrap_or(&id)), bool_of(l.get(4 + 2 * q))));
            }
            out.push("\t\t\t</Visibility>".into());
            out.push(format!("\t\t</{row}>"));
        }
        out.push(format!("\t</{section}>"));
    };
    {
        let mut res = |b: &B| name(b, &mut bad);
        visibility(&mut out, notes, "CommandsVisibility", "Command", &c.visibility, &mut res);
    }
    if !c.placement.is_empty() {
        out.push("\t<CommandsPlacement>".into());
        for x in &c.placement {
            let n = name(&x[0], &mut bad);
            let g = group(&x[1], &mut bad);
            let p = js_str(&x[2]);
            out.push(format!("\t\t<Command name=\"{}\">", esc(&n)));
            out.push(format!("\t\t\t<CommandGroup>{}</CommandGroup>", esc(&g)));
            out.push(format!("\t\t\t<Placement>{}</Placement>", r(&["ci", "place", &p]).as_str().map(String::from).unwrap_or(format!("?{p}"))));
            out.push("\t\t</Command>".into());
        }
        out.push("\t</CommandsPlacement>".into());
    }
    if !c.order.is_empty() {
        out.push("\t<CommandsOrder>".into());
        for x in &c.order {
            let n = name(&x[1], &mut bad);
            let g = group(&x[0], &mut bad);
            out.push(format!("\t\t<Command name=\"{}\">", esc(&n)));
            out.push(format!("\t\t\t<CommandGroup>{}</CommandGroup>", esc(&g)));
            out.push("\t\t</Command>".into());
        }
        out.push("\t</CommandsOrder>".into());
    }
    {
        let mut res = |b: &B| {
            let id = js_str(b);
            ctx.names.get(&id).cloned().unwrap_or(id)
        };
        visibility(&mut out, notes, "SubsystemsVisibility", "Subsystem", &c.subsystem_visibility, &mut res);
    }
    if !c.subsystems.is_empty() {
        out.push("\t<SubsystemsOrder>".into());
        for x in &c.subsystems {
            let id = js_str(&x[0]);
            out.push(if id == super::rec::NIL { "\t\t<Subsystem/>".into() } else { format!("\t\t<Subsystem>{}</Subsystem>", esc(ctx.names.get(&id).unwrap_or(&id))) });
        }
        out.push("\t</SubsystemsOrder>".into());
    }
    if !c.groups.is_empty() {
        out.push("\t<GroupsOrder>".into());
        for x in &c.groups {
            let g = group(&x[0], &mut bad);
            out.push(format!("\t\t<Group>{}</Group>", esc(&g)));
        }
        out.push("\t</GroupsOrder>".into());
    }
    if out.len() == 1 {
        return None;
    }
    out.push("</CommandInterface>".into());
    if bad > 0 {
        notes.push(format!("{where_}: в командном интерфейсе не опознано ссылок: {bad}"));
    }
    Some(document_of(&out))
}

/// What an exchange plan carries: {2, n, (id, auto record)×n, m, (id, state)×m} (v8-cf-export.js exchangeContent).
pub fn exchange_content(ctx: &Ctx, t: &B, notes: &mut Vec<String>, base: &str) -> String {
    let head = format!("<ExchangePlanContent xmlns=\"http://v8.1c.ru/8.3/xcf/extrnprops\" xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"{}\"", ext_version(ctx));
    let l = list(Some(t)).map(|l| l.as_slice()).unwrap_or(&[]);
    let num = |v: Option<&B>| tok(v).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
    let n = num(l.get(1));
    let m = num(l.get(2 + 2 * n));
    if n == 0 && m == 0 {
        return document_of(&[format!("{head}/>")]);
    }
    let mut items: Vec<(String, String)> = (0..n).map(|i| (l.get(2 + 2 * i).map(js_str).unwrap_or_default(), l.get(3 + 2 * i).map(js_str).unwrap_or_default())).collect();
    items.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    let mut out = vec![format!("{head}>")];
    for (id, auto) in &items {
        let Some(name) = ctx.names.get(id) else {
            notes.push(format!("{base}: состав плана обмена, неизвестный объект {id}"));
            continue;
        };
        out.push("\t<Item>".into());
        out.push(format!("\t\t<Metadata>{name}</Metadata>"));
        out.push(format!("\t\t<AutoRecord>{}</AutoRecord>", if auto == "1" { "Allow" } else { "Deny" }));
        out.push("\t</Item>".into());
    }
    if m > 0 {
        let mut lines = Vec::new();
        for j in 0..m {
            let pid = l.get(3 + 2 * n + 2 * j).map(js_str).unwrap_or_default();
            let state = l.get(4 + 2 * n + 2 * j).map(js_str).unwrap_or_default();
            match (ctx.names.get(&pid), state.as_str()) {
                (Some(name), "2") => {
                    lines.push("\t\t<Item>".to_string());
                    lines.push(format!("\t\t\t<Metadata>{name}</Metadata>"));
                    lines.push("\t\t\t<State>Modify</State>".into());
                    lines.push("\t\t</Item>".into());
                }
                _ => notes.push(format!("{base}: состав плана обмена, изменение {pid} {state}")),
            }
        }
        if !lines.is_empty() {
            out.push("\t<ExtensionProperty>".into());
            out.extend(lines);
            out.push("\t</ExtensionProperty>".into());
        }
    }
    out.push("</ExchangePlanContent>".into());
    document_of(&out)
}

/// The platform's pictures of help pages by their codes.
fn help_std_picture(code: &str) -> Option<&'static str> {
    Some(match code {
        "-1" => "InputFieldSelect",
        "-2" => "InputFieldClear",
        "-3" => "MoveUp",
        "-4" => "MoveDown",
        "-5" => "InputFieldCalendar",
        "-6" => "InputFieldCalculator",
        "-7" => "InputFieldOpen",
        "-8" => "MoveLeft",
        "-9" => "MoveRight",
        "-10" => "CheckAll",
        "-11" => "UncheckAll",
        "-13" => "Print",
        _ => return None,
    })
}

/// v8-export.js rewriteHtmlReferences: the links (`<a href>`) and pictures (`<img src>`) of a page.
pub fn rewrite_html_references(page: &str, link: &dyn Fn(&str) -> String, picture: &dyn Fn(&str) -> String) -> String {
    let tag_re = crate::re!(r#"(?i)<!--[\s\S]*?(?:-->|$)|<(/?)([a-z][\w:-]*)(?:[^"'<>]|"[^"]*"|'[^']*')*>"#);
    let attr_re = crate::re!(r#"(\s+)([^\s=/>]+)(\s*=\s*)(?:"([^"]*)"|'([^']*)')"#);
    let mut raw_tag = String::new();
    let mut out = String::with_capacity(page.len());
    let mut last = 0;
    for c in tag_re.captures_iter(page) {
        let m = c.get(0).unwrap();
        let tag = m.as_str();
        let Some(name) = c.get(2) else { continue };
        // the lookahead of the JS: the name ends at a space, "/>" or ">"
        let after = &page[name.end()..];
        if !(after.starts_with(|ch: char| ch.is_whitespace()) || after.starts_with("/>") || after.starts_with('>')) {
            continue;
        }
        let end = c.get(1).is_some_and(|e| !e.as_str().is_empty());
        let name = name.as_str().to_lowercase();
        if !raw_tag.is_empty() {
            if end && name == raw_tag {
                raw_tag.clear();
            }
            continue;
        }
        if end {
            continue;
        }
        if matches!(name.as_str(), "script" | "style" | "textarea" | "title") {
            raw_tag = name.clone();
        }
        let attribute = match name.as_str() {
            "a" => "href",
            "img" => "src",
            _ => continue,
        };
        let new = attr_re.replace_all(tag, |a: &regex::Captures| {
            if a[2].to_lowercase() != attribute {
                return a[0].to_string();
            }
            let (q, v) = match a.get(4) {
                Some(v) => ("\"", v.as_str()),
                None => ("'", a.get(5).map_or("", |v| v.as_str())),
            };
            let nv = if attribute == "href" { link(v) } else { picture(v) };
            format!("{}{}{}{q}{nv}{q}", &a[1], &a[2], &a[3])
        });
        out.push_str(&page[last..m.start()]);
        out.push_str(&new);
        last = m.end();
    }
    out.push_str(&page[last..]);
    out
}

/// v8-export.js metadataHelpReference: `../id<owner>/<member>` → `Kind.Name[.Member]/Help`.
pub fn metadata_help_reference(value: &str, ctx: &Ctx) -> String {
    let Some(m) = crate::re!(r"^\.\./id([0-9a-f-]{36})/([0-9a-f-]{36})(#.*)?(?:&quot;)?$").captures(value) else { return value.to_string() };
    let parent = |id: &str| ctx.parent_names.as_ref().is_some_and(|p| p.contains_key(id));
    let owner = if parent(&m[1]) { None } else { ctx.names.get(&m[1]) };
    let member = if parent(&m[2]) { None } else { ctx.names.get(&m[2]) };
    let Some(owner) = owner.filter(|o| !o.is_empty()) else { return value.to_string() };
    let target = match member {
        Some(mm) if mm.starts_with(&format!("{owner}.")) => mm,
        _ => owner,
    };
    let suffix = if crate::re!(r"\.Template\.[^.]+$").is_match(target) { "/Template" } else { "/Help" };
    format!("{target}{suffix}{}", m.get(3).map_or("", |x| x.as_str()))
}

/// v8-cf-export.js htmlLinks: the help pages' links to metadata and pictures by name.
pub fn html_link_page(ctx: &Ctx, page: &str) -> String {
    rewrite_html_references(page, &|v| metadata_help_reference(v, ctx), &|v| {
        let Some(m) = crate::re!(r"^\.\./\.\./mdpicture/id(?:n(-\d+)|([0-9a-f-]{36})/0{8}-0{4}-0{4}-0{4}-0{11}(0?))$").captures(v) else { return v.to_string() };
        let code = m.get(1).map(|x| x.as_str());
        let id = m.get(2).map(|x| x.as_str());
        if let Some(id) = id.filter(|_| m.get(3).is_some_and(|z| z.as_str().is_empty())) {
            return match ctx.names.get(id) {
                Some(p) if p.starts_with("CommonPicture.") => p.clone(),
                _ => v.to_string(),
            };
        }
        let hp = |k: &str| r(&["helpPictures", k]).as_str();
        let std = match (code, id) {
            (Some(c), _) => hp(c).or_else(|| help_std_picture(c)),
            (None, Some(i)) => hp(i).or_else(|| crate::from_bin::form::element::tstr("STD_PICTURE_UUID", i)),
            _ => None,
        };
        match (std, id) {
            (Some(s), _) => format!("StdPicture.{s}"),
            (None, Some(i)) => ctx.names.get(i).cloned().unwrap_or_else(|| v.to_string()),
            _ => v.to_string(),
        }
    })
}
