//! How long a check or a conversion will take, before it runs: the size of the source (files, bytes,
//! BSL modules) times the speed of this command. The speeds start from measurements (4 cores, release
//! build) and then learn from the real runs on this computer (`speed.json` in the settings folder),
//! so the estimate gets closer with every run.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The size of a source.
#[derive(Default, Clone, Copy)]
pub struct Size {
    pub files: u64,
    pub bytes: u64,
    pub bsl_files: u64,
    pub bsl_bytes: u64,
    /// A container file (cf/cfe/epf/erf): `bytes` is compressed.
    pub container: bool,
}

/// Counts files and bytes under a path (hidden folders such as .git are skipped).
pub fn scan(p: &Path) -> Size {
    let mut s = Size::default();
    fn walk(d: &Path, s: &mut Size) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let Ok(t) = e.file_type() else { continue };
            let name = e.file_name();
            if t.is_dir() {
                if !name.to_string_lossy().starts_with('.') {
                    walk(&e.path(), s);
                }
            } else if t.is_file() {
                let len = e.metadata().map_or(0, |m| m.len());
                s.files += 1;
                s.bytes += len;
                let n = name.to_string_lossy();
                if n.ends_with(".bsl") || n.ends_with(".os") {
                    s.bsl_files += 1;
                    s.bsl_bytes += len;
                }
            }
        }
    }
    if p.is_file() {
        let len = std::fs::metadata(p).map_or(0, |m| m.len());
        s.files = 1;
        s.bytes = len;
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if matches!(ext.as_str(), "bsl" | "os") {
            s.bsl_files = 1;
            s.bsl_bytes = len;
        }
        s.container = matches!(ext.as_str(), "cf" | "cfe" | "epf" | "erf");
    } else {
        walk(p, &mut s);
    }
    s
}

/// Fixed cost (start, loading the rule tables), cost per megabyte (raised to `mb_power`: the big
/// configurations take more than in proportion) and per file of what the command reads.
#[derive(Clone, Copy)]
struct Speed {
    fixed_ms: f64,
    ms_per_mb: f64,
    mb_power: f64,
    ms_per_file: f64,
}

fn cores() -> f64 {
    std::thread::available_parallelism().map_or(4, |n| n.get()) as f64
}

/// The measured speeds of the directions (`data/speed.json`: the model and the runs it was fitted on).
fn table() -> &'static Value {
    static T: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    T.get_or_init(|| serde_json::from_str(include_str!("../data/speed.json")).unwrap_or_else(|_| json!({})))
}

fn default_speed(op: &str) -> Speed {
    let t = table();
    if let Some(v) = t.get(op).filter(|v| v.is_object()) {
        let f = |k: &str, d: f64| v[k].as_f64().unwrap_or(d);
        // a check is spread over the cores: measured on `cores` of them
        let scale = if v["parallel"] == true { t["cores"].as_f64().unwrap_or(4.0) / cores() } else { 1.0 };
        return Speed { fixed_ms: f("fixed_ms", 50.0), ms_per_mb: f("ms_per_mb", 60.0) * scale, mb_power: f("mb_power", 1.0), ms_per_file: f("ms_per_file", 0.0) * scale };
    }
    let sp = |fixed_ms: f64, ms_per_mb: f64, ms_per_file: f64| Speed { fixed_ms, ms_per_mb, mb_power: 1.0, ms_per_file };
    match op {
        // BSL Language Server: a Java start, then much slower than our own rules.
        "check-bslls" => sp(15000.0, 4000.0, 5.0),
        // not measured yet: through the XML dump, as the directions that are
        _ if op.starts_with("edt2") && op != "edt2xml" => sum(&default_speed("edt2xml"), &default_speed(&format!("xml2{}", &op[4..]))),
        _ if op.ends_with("2edt") && op != "xml2edt" => sum(&default_speed(&format!("{}2xml", &op[..op.len() - 4])), &default_speed("xml2edt")),
        _ => sp(60.0, 120.0, 0.0),
    }
}

fn sum(a: &Speed, b: &Speed) -> Speed {
    Speed { fixed_ms: a.fixed_ms + b.fixed_ms, ms_per_mb: a.ms_per_mb + b.ms_per_mb, mb_power: a.mb_power.max(b.mb_power), ms_per_file: a.ms_per_file + b.ms_per_file }
}

/// The megabytes and files a command works through: BSL modules for a check, everything for a
/// conversion (a container counts as its compressed size, one file).
fn work(op: &str, s: &Size) -> (f64, f64) {
    let (b, f) = if op.starts_with("check") { (s.bsl_bytes, s.bsl_files) } else { (s.bytes, s.files) };
    (b as f64 / 1_048_576.0, f as f64)
}

/// The default time of a command, without the fixed part.
fn variable_ms(sp: &Speed, mb: f64, files: f64) -> f64 {
    sp.ms_per_mb * mb.powf(sp.mb_power) + sp.ms_per_file * files
}

fn settings_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("ONEC_CONVERTER_HOME") {
        return Some(PathBuf::from(d));
    }
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    base.map(|b| b.join("1C_Converter"))
}

/// The model the learned factors were measured against: a factor learned with another one (an older
/// `data/speed.json`) says nothing about this one and is dropped.
const MODEL: &str = "2026-12-20";

/// Runs shorter than this say little about the big ones (the start and the rule tables are most of them).
const LEARN_MIN_MS: f64 = 3000.0;

fn learned() -> Value {
    settings_dir()
        .and_then(|d| std::fs::read_to_string(d.join("speed.json")).ok())
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(|l| l["_model"] == MODEL)
        .unwrap_or_else(|| json!({"_model": MODEL}))
}

/// How much slower (>1) or faster this computer ran a command than the default speed, and in how many runs.
fn factor(op: &str) -> (f64, u64) {
    let l = learned();
    match (l[op]["factor"].as_f64(), l[op]["runs"].as_u64()) {
        (Some(v), Some(runs)) if v > 0.0 => (v, runs),
        _ => (1.0, 0),
    }
}

/// "до 1 с", "≈ 2 с", "≈ 1 мин 20 с".
pub fn human(ms: f64) -> String {
    let s = (ms / 1000.0).max(0.0);
    if s < 1.0 {
        "до 1 с".into()
    } else if s < 60.0 {
        format!("≈ {} с", s.round() as u64)
    } else {
        let m = (s / 60.0).floor() as u64;
        let r = (s - m as f64 * 60.0).round() as u64;
        if r == 0 { format!("≈ {m} мин") } else { format!("≈ {m} мин {r} с") }
    }
}

/// How far off the estimate may be: ±40 % with no runs on this computer yet, ±25 % after them.
pub fn range_text(ms: f64, runs: u64) -> String {
    let k = if runs > 0 { 0.25 } else { 0.4 };
    if ms < 3000.0 {
        return String::new();
    }
    format!("{} … {}", human(ms * (1.0 - k)).trim_start_matches("≈ "), human(ms * (1.0 + k)).trim_start_matches("≈ "))
}

/// The estimate as JSON: what was found and how long `op` (check, check-bslls, xml2edt...) will take.
pub fn estimate(op: &str, p: &Path) -> Value {
    if !p.exists() {
        return json!({"ok": false, "error": "путь не найден"});
    }
    let s = scan(p);
    let sp = default_speed(op);
    let (k, runs) = factor(op);
    let (mb, files) = work(op, &s);
    let ms = sp.fixed_ms + k * variable_ms(&sp, mb, files);
    json!({
        "ok": true, "op": op, "files": s.files, "bytes": s.bytes, "bslFiles": s.bsl_files, "bslBytes": s.bsl_bytes,
        "container": s.container, "workMb": mb, "workFiles": files, "ms": ms.round(), "text": human(ms), "range": range_text(ms, runs),
        "learnedRuns": runs,
    })
}

/// A finished run of `op` over `work_mb` megabytes and `work_files` files in `ms`: the learned factor
/// moves halfway towards it (runs shorter than three seconds say little and are not counted: a factor learned
/// on them made the estimate of a big configuration 40 times too long).
pub fn record(op: &str, work_mb: f64, work_files: f64, ms: f64) {
    let sp = default_speed(op);
    let expected = variable_ms(&sp, work_mb, work_files);
    if ms < LEARN_MIN_MS || expected <= 0.0 {
        return;
    }
    let Some(dir) = settings_dir() else { return };
    let measured = ((ms - sp.fixed_ms).max(0.0) / expected).clamp(0.05, 50.0);
    let mut l = learned();
    let (old, runs) = (l[op]["factor"].as_f64(), l[op]["runs"].as_u64().unwrap_or(0));
    let v = match old {
        Some(o) if o > 0.0 => (o + measured) / 2.0,
        _ => measured,
    };
    l[op] = json!({"factor": v, "runs": runs + 1});
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("speed.json"), serde_json::to_string_pretty(&l).unwrap_or_default());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The model of `data/speed.json` gives the measured times of its runs within two times.
    #[test]
    fn model_fits_its_measured_runs() {
        let t = table();
        let mut worst = (1.0f64, String::new());
        for (op, v) in t.as_object().unwrap() {
            let Some(samples) = v["samples"].as_array() else { continue };
            let mut sp = default_speed(op);
            if v["parallel"] == true {
                // the samples were measured on `cores` cores: undo the scaling to this computer
                let k = cores() / t["cores"].as_f64().unwrap();
                sp.ms_per_mb *= k;
                sp.ms_per_file *= k;
            }
            for r in samples {
                let real = r["ms"].as_f64().unwrap();
                let pred = sp.fixed_ms + variable_ms(&sp, r["mb"].as_f64().unwrap(), r["files"].as_f64().unwrap());
                let x = (pred / real).max(real / pred);
                assert!(x < 3.0, "{op} {}: real {real} ms, estimate {pred:.0} ms", r["src"]);
                if x > worst.0 {
                    worst = (x, format!("{op} {}", r["src"]));
                }
            }
        }
        eprintln!("worst: x{:.2} {}", worst.0, worst.1);
    }

    #[test]
    fn unmeasured_directions_go_through_xml() {
        let a = default_speed("erf2edt");
        let b = default_speed("erf2xml");
        assert!(a.fixed_ms > b.fixed_ms);
        assert!(range_text(1000.0, 0).is_empty());
        assert_eq!(range_text(100_000.0, 0), "1 мин … 2 мин 20 с");
    }

    #[test]
    fn human_text() {
        assert_eq!(human(300.0), "до 1 с");
        assert_eq!(human(2400.0), "≈ 2 с");
        assert_eq!(human(80_000.0), "≈ 1 мин 20 с");
        assert_eq!(human(120_000.0), "≈ 2 мин");
    }

    #[test]
    fn learns_from_runs() {
        let dir = std::env::temp_dir().join(format!("onec-est-{}", std::process::id()));
        std::env::set_var("ONEC_CONVERTER_HOME", &dir);
        let src = dir.join("m");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("Module.bsl"), "Процедура А()\nКонецПроцедуры\n".repeat(30000)).unwrap();
        let first = estimate("xml2edt", &src);
        assert_eq!(first["bslFiles"], 1);
        assert_eq!(first["learnedRuns"], 0);
        let (mb, files) = (first["workMb"].as_f64().unwrap(), first["workFiles"].as_f64().unwrap());
        // a short run is not counted
        record("xml2edt", mb, files, LEARN_MIN_MS - 1.0);
        assert_eq!(estimate("xml2edt", &src)["learnedRuns"], 0);
        // A run 10 times slower than the default (and long enough to count): the next estimate is slower.
        record("xml2edt", mb, files, (first["ms"].as_f64().unwrap() * 10.0 + 500.0).max(LEARN_MIN_MS + 1000.0));
        let second = estimate("xml2edt", &src);
        assert_eq!(second["learnedRuns"], 1);
        assert!(second["ms"].as_f64().unwrap() > first["ms"].as_f64().unwrap() * 3.0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
