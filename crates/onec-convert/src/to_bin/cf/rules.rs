//! The rules of records (where each property of a kind lives) and the record skeletons to start from.
use super::data::{r, R, SK};
use crate::to_bin::brace::{self, B};
use serde_json::Value;

/// The final rules of a record (v8conv kindRules + the per-kind adjustments of writeProps), precomputed.
/// `variant`: "cfe"/"cf" for the configuration, the profile for a report.
pub fn kind_rules(fmt: &str, kind: &str, sig: &str, variant: &str) -> Option<Value> {
    let fin = r(&["final"]);
    let key = format!("{fmt}|{kind}|{sig}");
    let with = format!("{key}|{variant}");
    if let Some(v) = fin.get(&with).or_else(|| fin.get(&key)) {
        return Some(v.clone());
    }
    if kind == "Configuration" || kind == "Report" {
        // any variant: the rules of the record itself
        let pre = format!("{key}|");
        if let Some((_, v)) = fin.as_object()?.iter().find(|(k, _)| k.starts_with(&pre)) {
            return Some(v.clone());
        }
    }
    if !kind.ends_with("/TabularSection") || r(&["kinds", fmt, kind]).is_object() {
        return None;
    }
    // a tabular section of an owner the corpus lacks takes a catalog's, its generated types renamed
    let mut base = fin.get(&format!("{fmt}|Catalog/TabularSection|{sig}"))?.clone();
    let owner = kind.split('/').next().unwrap_or("");
    let re = crate::re!(r"\bCatalog(TabularSection(?:Row)?)\b");
    for f in ["internal", "internalGen"] {
        if let Some(Value::String(t)) = base.get(f) {
            let t = re.replace_all(t, format!("{owner}$1").as_str()).into_owned();
            base[f] = Value::String(t);
        }
    }
    Some(base)
}

pub fn props(rk: &Value) -> &serde_json::Map<String, Value> {
    static EMPTY: std::sync::LazyLock<serde_json::Map<String, Value>> = std::sync::LazyLock::new(Default::default);
    rk.get("props").and_then(Value::as_object).unwrap_or(&EMPTY)
}
pub fn order(rk: &Value) -> Vec<String> {
    rk.get("order")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}
pub fn sget<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}
pub fn sarr(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

/// The tags of the descriptor's properties, and those left empty (propTags).
pub struct Tags {
    pub tags: Vec<String>,
    pub empty: Vec<String>,
    /// the export's order of the members Command and Template, when it has both: true = commands first
    /// (an older record of the kind keeps them so)
    pub command_first: Option<bool>,
}

/// JS same(got, want, tag): a property read back as the XML has it.
pub fn same(got: &str, want: &str, tag: &str) -> bool {
    let actual = got.replace('\u{2}', "\r\n").replace('\u{1}', "\n");
    if actual == want {
        return true;
    }
    if tag == "Value" && crate::re!(r"^<Value\s*/>$").is_match(want) && actual == "<Value xsi:type=\"xs:string\"/>" {
        return true;
    }
    false
}

/// The key of a map rule whose XML is `want` (mapKey).
pub fn map_key(rule: &Value, want: &str) -> Option<String> {
    // a list maps its index
    if let Some(list) = rule.get("map")?.as_array() {
        return list.iter().position(|v| v.as_str().is_some_and(|s| same(s, want, ""))).map(|i| i.to_string());
    }
    let map = rule.get("map")?.as_object()?;
    for (k, v) in map {
        if let Some(s) = v.as_str() {
            if same(s, want, "") {
                return Some(k.clone());
            }
        }
    }
    None
}
/// A map key as a cell: "{...}" is a brace value.
pub fn key_value(k: &str) -> B {
    if k.starts_with('{') {
        brace::parse(k).unwrap_or_else(|_| B::from(k))
    } else {
        B::from(k)
    }
}

fn configuration_shape_priority(fmt: &str, signature: &str) -> u64 {
    let rest = &signature[signature.find('>').map(|i| i + 1).unwrap_or(0)..];
    let re = crate::re!(r">(\d+)/(\d+)>");
    let Some(m) = re.captures(rest) else { return 0 };
    let want = if fmt == "85" { ">76/77>" } else { ">68/61>" };
    if &m[0] == want {
        return u64::MAX;
    }
    m[1].parse::<u64>().unwrap_or(0) * 1000 + m[2].parse::<u64>().unwrap_or(0)
}

/// Intl.Collator('en', {numeric: true}).compare for shapes like "13/5>2/3".
fn numeric_compare(a: &str, b: &str) -> std::cmp::Ordering {
    fn parts(s: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = Vec::new();
        for c in s.chars() {
            let d = c.is_ascii_digit();
            match out.last_mut() {
                Some((pd, t)) if *pd == d => t.push(c),
                _ => out.push((d, c.to_string())),
            }
        }
        out
    }
    let (pa, pb) = (parts(a), parts(b));
    for (x, y) in pa.iter().zip(pb.iter()) {
        let o = match (x.0, y.0) {
            (true, true) => x.1.parse::<u64>().unwrap_or(0).cmp(&y.1.parse::<u64>().unwrap_or(0)),
            // punctuation sorts before digits in the collator
            (true, false) => std::cmp::Ordering::Greater,
            (false, true) => std::cmp::Ordering::Less,
            _ => x.1.cmp(&y.1),
        };
        if o != std::cmp::Ordering::Equal {
            return o;
        }
    }
    pa.len().cmp(&pb.len())
}

/// The skeleton of a record: the learned shape whose rules know every property the XML has (skeleton()).
/// The newest record version 8.3.25 writes for a kind, where the learned shapes include newer ones:
/// (segment of the shape, highest version). ibcmd 8.3.25 imports the XML into these.
fn release_cap(kind: &str, release: u32) -> Option<(bool, u32)> {
    if release > 25 {
        return None;
    }
    // (last segment?, version)
    Some(match kind {
        "Catalog/TabularSection" => (false, 1),
        "Report" => (false, 19),
        "InformationRegister/Attribute" => (false, 4),
        "Form" | "CommonForm" => (true, 13),
        _ => return None,
    })
}

fn fits_release(kind: &str, shape: &str, release: u32) -> bool {
    let Some((last, cap)) = release_cap(kind, release) else { return true };
    let seg = if last { shape.rsplit('>').next() } else { shape.split('>').next() };
    seg.and_then(|s| s.split('/').next()).and_then(|v| v.parse::<u32>().ok()).map_or(true, |v| v <= cap)
}

/// `release`: the 8.3 release built for (27 for 8.5 and the default).
pub fn skeleton(fmt: &str, kind: &str, belong: Option<&str>, tags: Option<&Tags>, signature: Option<&str>, release: u32) -> Option<B> {
    let all = SK.get(fmt).and_then(|f| f.get(kind)).and_then(Value::as_object);
    let configuration = kind == "Configuration:cf" || kind == "Configuration:cfe";
    struct Cand {
        preference: u64,
        shape: String,
        t: String,
        knows: bool,
        fits: bool,
        ordered: bool,
        extra: usize,
    }
    let mut cands: Vec<Cand> = Vec::new();
    for (key, list) in all.into_iter().flatten() {
        let (kb, shape) = key.split_once('|').unwrap_or(("", key));
        if let Some(b) = belong {
            if kb != b {
                continue;
            }
        }
        if let Some(s) = signature {
            if shape != s {
                continue;
            }
        }
        let Some(first) = list.as_array().and_then(|l| l.first()) else { continue };
        let rk = if configuration {
            let variant = if kind == "Configuration:cf" { "cf" } else { "cfe" };
            kind_rules(fmt, "Configuration", shape, variant)
        } else {
            r(&["kinds", fmt, kind, shape]).as_object().map(|_| r(&["kinds", fmt, kind, shape]).clone())
        };
        let mut knows = true;
        if let Some(tags) = tags {
            knows = match &rk {
                None => false,
                Some(rk) => tags.tags.iter().all(|g| {
                    if g == "ObjectBelonging" || g == "ExtendedConfigurationObject" {
                        return true;
                    }
                    let Some(rule) = props(rk).get(g) else { return false };
                    // configuration const values are compared to the XML by the caller (values unknown here)
                    !configuration || sget(rule, "conv") != Some("const")
                }),
            };
            if knows && !tags.empty.is_empty() && belong == Some("1") {
                if let Some(rk) = &rk {
                    knows = !tags.empty.iter().any(|g| {
                        let Some(rule) = props(rk).get(g) else { return false };
                        let Some(pr) = rule.get("presence") else { return false };
                        let ppath = sget(pr, "path").unwrap_or("");
                        let rpath = sget(rule, "path");
                        (rpath.is_some() && ppath.starts_with(&format!("{}.", rpath.unwrap())))
                            || (ppath == "@belong" && !sarr(pr.get("present")).iter().any(|x| x == "1") && pr.get("adopted").is_none())
                    });
                }
            }
            if knows && belong == Some("1") {
                if let Some(rk) = &rk {
                    knows = !tags.tags.iter().any(|g| {
                        let Some(pr) = props(rk).get(g).and_then(|r| r.get("presence")) else { return false };
                        sget(pr, "path") == Some("@belong") && !sarr(pr.get("present")).iter().any(|x| x == "1") && pr.get("adopted").is_none()
                    });
                }
            }
        }
        let mut extra = 0;
        if let (Some(tags), Some(rk), false) = (tags, &rk, configuration) {
            for (g, rule) in props(rk) {
                let pr = rule.get("presence");
                if tags.tags.iter().any(|t| t == g) {
                    continue;
                }
                if let Some(pr) = pr {
                    if !(sget(pr, "path") == Some("@belong") && sarr(pr.get("present")).iter().any(|x| Some(x.as_str()) == belong)) {
                        continue;
                    }
                }
                extra += 1;
            }
        }
        let mut preference = if configuration { configuration_shape_priority(fmt, shape) } else { 0 };
        if kind == "Form" && belong == Some("1") && shape == "0/2>13/5" {
            preference = 1;
        }
        if fmt == "83" && kind == "CommonForm" && shape == "4/5>13/5" {
            preference = 1;
        }
        // the members' order of the export must be the one of the record
        let ordered = match (tags.and_then(|t| t.command_first), rk.as_ref().and_then(|rk| rk.get("children")).and_then(Value::as_array)) {
            (Some(first), Some(ch)) => {
                let at = |n: &str| ch.iter().position(|c| c.as_str() == Some(n));
                match (at("Command"), at("Template")) {
                    (Some(c), Some(t)) => (c < t) == first,
                    _ => true,
                }
            }
            _ => true,
        };
        let fits = fits_release(kind, shape, release);
        cands.push(Cand { preference, shape: shape.to_string(), t: sget(first, "t").unwrap_or("").to_string(), knows, fits, ordered, extra });
    }
    cands.sort_by(|a, b| {
        b.knows
            .cmp(&a.knows)
            .then(b.fits.cmp(&a.fits))
            .then(b.ordered.cmp(&a.ordered))
            .then(a.extra.cmp(&b.extra))
            .then(b.preference.cmp(&a.preference))
            .then(numeric_compare(&b.shape, &a.shape))
    });
    cands.first().and_then(|c| brace::parse(&c.t).ok()).or_else(|| {
        // kinds no sample had: written from the records of real configurations
        let t = match (kind, belong) {
            ("WebService/Parameter", Some("0") | None) => "{\r\n{0,\r\n{3,\r\n{1,0,f0f0f0f0-a1b2-4c3d-8e4f-000000000001},\"v0\",\r\n{0},\"\",0,0,00000000-0000-0000-0000-000000000000,0},\r\n{0,\"http://www.w3.org/2001/XMLSchema\",\"string\"},0,0},0}",
            ("Bot", Some("0") | None) => "{1,\r\n{1,\r\n{3,\r\n{1,0,f0f0f0f0-a1b2-4c3d-8e4f-000000000002},\"v0\",\r\n{0},\"\",0,0,00000000-0000-0000-0000-000000000000,0},0,\r\n{4,0,\r\n{0},\"\",-1,-1,1,0,\"\"}\r\n},0}",
            ("FunctionalOptionsParameter", Some("0") | None) => "{1,\r\n{0,\r\n{3,\r\n{1,0,f0f0f0f0-a1b2-4c3d-8e4f-000000000003},\"v0\",\r\n{0},\"\",0,0,00000000-0000-0000-0000-000000000000,0},\r\n{0,0}\r\n},0}",
            _ => return None,
        };
        brace::parse(t).ok()
    })
}

/// R().pstate.names[kind]: property state id -> property name.
pub fn pstate_names(kind: &str) -> Vec<(String, String)> {
    r(&["pstate", "names", kind])
        .as_object()
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect())
        .unwrap_or_default()
}
/// R().pstate.states: state code -> state name.
pub fn pstate_states() -> Vec<(String, String)> {
    r(&["pstate", "states"])
        .as_object()
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect())
        .unwrap_or_default()
}
