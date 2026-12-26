//! `edtconv check <file|dir>`: BSL modules by level 1 rules (keys of BSL Language Server) and the structure of
//! an XML dump or an EDT project. Report - console and json of BSL LS (SonarQube imports it as is:
//! `sonar.bsl.languageserver.reportPaths`).
pub mod bslls;
pub mod lexer;
pub mod methods;
pub mod rule_docs;
pub mod rules;
pub mod structure;
pub mod handlers;
pub mod subsystems;

use anyhow::Result;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One finding; lines and columns from 0, end exclusive (as in LSP).
#[derive(Debug, Clone)]
pub struct Issue {
    pub key: &'static str,
    pub line: usize,
    pub col: usize,
    pub end_line: usize,
    pub end_col: usize,
    pub message: String,
    /// A finding of BSL LS (`--bsl-ls`): its severity.
    pub bsl_ls: Option<&'static str>,
    /// Other places that make the finding: (line, col, end_line, end_col), as the finding's own.
    pub related: Vec<(usize, usize, usize, usize)>,
}

impl Issue {
    pub fn severity(&self) -> &'static str {
        self.bsl_ls.unwrap_or_else(|| severity(self.key))
    }

    /// error - must be fixed, warning - a suggestion (see [`level`]).
    pub fn level(&self) -> bsl_check::Level {
        level(self.key)
    }
}

pub struct FileReport {
    pub path: PathBuf,
    pub issues: Vec<Issue>,
    /// Methods of a module (empty for other files).
    pub methods: Vec<MethodStat>,
}

/// A method and its numbers: for the json metrics and `--profile perf`.
#[derive(Debug, Clone)]
pub struct MethodStat {
    pub name: String,
    pub line: usize,
    pub cognitive: u32,
    pub cyclomatic: u32,
    pub queries_in_loop: usize,
}

pub fn method_stats(text: &str) -> Vec<MethodStat> {
    let toks = lexer::lex(text);
    let code = methods::code(&toks);
    methods::methods(&code)
        .iter()
        .map(|m| MethodStat {
            name: code[m.name].text.clone(),
            line: code[m.name].line,
            cognitive: methods::cognitive(&code, m),
            cyclomatic: methods::cyclomatic(&code, m),
            queries_in_loop: methods::query_in_loop(&code, m).len(),
        })
        .collect()
}

#[derive(Default)]
pub struct Options {
    /// Only these rule keys (empty - all).
    pub rules: Vec<String>,
}

/// SonarQube type and severity of a rule: ours, bsl-check's, or the BSL LS catalog (data/bsl-rules.json)
/// for rules only BSL LS has (`--bsl-ls`).
pub fn sonar(key: &str) -> (&'static str, &'static str) {
    if let Some(p) = plugins().iter().find(|p| p.key == key) {
        return (p.kind, p.severity);
    }
    rules::RULES
        .iter()
        .find(|r| r.key == key)
        .map(|r| (r.kind, r.severity))
        .or_else(|| bsl_check::rules::find(key).map(|r| (r.kind, r.severity)))
        .or_else(|| structure::RULES.iter().chain(handlers::RULES).find(|r| r.0 == key).map(|r| (r.1, r.2)))
        .or_else(|| catalog().get(key).copied())
        .unwrap_or(("CODE_SMELL", "MAJOR"))
}

fn catalog() -> &'static std::collections::HashMap<String, (&'static str, &'static str)> {
    static C: std::sync::OnceLock<std::collections::HashMap<String, (&'static str, &'static str)>> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        let v: Value = serde_json::from_str(include_str!("../../data/bsl-rules.json")).unwrap_or(Value::Null);
        let leak = |s: &str| -> &'static str { Box::leak(s.to_string().into_boxed_str()) };
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| Some((r["key"].as_str()?.to_string(), (leak(r["type"].as_str()?), leak(r["severity"].as_str()?)))))
            .collect()
    })
}

/// What a finding asks: `Error` - must be fixed (Sonar type ERROR or VULNERABILITY, or BLOCKER), `Warning` -
/// a suggestion (CODE_SMELL, SECURITY_HOTSPOT to review).
pub fn level(key: &str) -> bsl_check::Level {
    let (kind, sev) = sonar(key);
    bsl_check::Level::of(kind, sev)
}

/// BSL LS severity of a rule: by its Sonar type and severity.
pub fn severity(key: &str) -> &'static str {
    let (kind, sev) = sonar(key);
    match (kind, sev) {
        ("ERROR" | "VULNERABILITY", _) => "Error",
        (_, "BLOCKER" | "CRITICAL" | "MAJOR") => "Warning",
        (_, "MINOR") => "Information",
        _ => "Hint",
    }
}

fn bsl_files(root: &Path) -> Vec<PathBuf> {
    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        let mut es: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        es.sort();
        for p in es {
            if p.is_dir() {
                walk(&p, out);
            } else if matches!(p.extension().and_then(|e| e.to_str()), Some("bsl" | "os")) {
                out.push(p);
            }
        }
    }
    let mut v = Vec::new();
    if root.is_file() {
        v.push(root.to_path_buf());
    } else {
        walk(root, &mut v);
    }
    v
}

/// Rules switched off by comments: `// BSLLS-off` / `// BSLLS-on`, `// BSLLS:<Key>-off` / `-on`;
/// at the end of a line with code - only for that line.
fn suppressed(toks: &[lexer::Tok]) -> Vec<(Option<String>, usize, usize)> {
    let re = crate::re!(r"(?i)^//\s*BSLLS(?::(\w+))?-(off|on)\b");
    let mut out = Vec::new();
    let mut open: BTreeMap<Option<String>, usize> = BTreeMap::new();
    for (i, t) in toks.iter().enumerate() {
        if t.kind != lexer::Kind::Comment {
            continue;
        }
        let Some(c) = re.captures(&t.text) else { continue };
        let key = c.get(1).map(|m| m.as_str().to_string());
        let alone = i == 0 || toks[i - 1].end_line < t.line;
        if !alone {
            out.push((key, t.line, t.line));
        } else if c[2].eq_ignore_ascii_case("off") {
            open.entry(key).or_insert(t.line);
        } else if let Some(from) = open.remove(&key) {
            out.push((key, from, t.line));
        }
    }
    out.extend(open.into_iter().map(|(k, from)| (k, from, usize::MAX)));
    out
}

static PLUGINS: std::sync::OnceLock<Vec<bsl_check::plugin::PluginRule>> = std::sync::OnceLock::new();

/// Rules from JSON files (`.edtconv/rules`, `--plugin-rules`): set once, before checking.
pub fn set_plugins(rules: Vec<bsl_check::plugin::PluginRule>) {
    let _ = PLUGINS.set(rules);
}

pub fn plugins() -> &'static [bsl_check::plugin::PluginRule] {
    PLUGINS.get().map(|v| v.as_slice()).unwrap_or(&[])
}

/// Loads the JSON rules of these folders and of `.edtconv/rules` above `input`; prints the broken ones.
pub fn load_plugins(input: &Path, dirs: &[PathBuf]) -> Vec<bsl_check::plugin::PluginRule> {
    let mut all: Vec<PathBuf> = dirs.to_vec();
    if let Some(d) = bsl_check::plugin::find_dir(input) {
        if !all.contains(&d) {
            all.push(d);
        }
    }
    let mut out: Vec<bsl_check::plugin::PluginRule> = Vec::new();
    for d in all {
        let (ok, bad) = bsl_check::plugin::load_dir(&d);
        for (f, e) in bad {
            eprintln!("правило {} пропущено: {e}", f.display());
        }
        for r in ok {
            if out.iter().any(|x| x.key == r.key) || rules::RULES.iter().any(|x| x.key == r.key) {
                eprintln!("правило {} пропущено: ключ {} уже есть", r.file.display(), r.key);
            } else {
                out.push(r);
            }
        }
    }
    out
}

/// Every rule edtconv knows: built in (ours and BSL LS's) and from JSON files.
pub struct RuleInfo {
    pub key: &'static str,
    pub kind: &'static str,
    pub severity: &'static str,
    pub default_on: bool,
    /// bsl-ls (ported from BSL Language Server), edtconv (our own), plugin (a JSON file).
    pub source: &'static str,
    pub name: String,
}

pub fn all_rules() -> Vec<RuleInfo> {
    let name = |key: &str| catalog_name(key).or_else(|| bsl_check::rules::strict_name(key).map(str::to_string)).unwrap_or_default();
    let mut v: Vec<RuleInfo> = Vec::new();
    for r in rules::RULES {
        v.push(RuleInfo { key: r.key, kind: r.kind, severity: r.severity, default_on: true, source: "bsl-ls", name: name(r.key) });
    }
    for r in bsl_check::rules::ALL {
        v.push(RuleInfo { key: r.key, kind: r.kind, severity: r.severity, default_on: r.default_on, source: "bsl-ls", name: name(r.key) });
    }
    for (key, kind, sev) in handlers::RULES {
        let n = name(key);
        v.push(RuleInfo { key, kind, severity: sev, default_on: !handlers::OFF.contains(key), source: "bsl-ls", name: if n.is_empty() { handlers::name(key).to_string() } else { n } });
    }
    for (key, kind, sev) in structure::RULES {
        v.push(RuleInfo { key, kind, severity: sev, default_on: true, source: "edtconv", name: structure::name(key).to_string() });
    }
    for p in plugins() {
        v.push(RuleInfo { key: p.key, kind: p.kind, severity: p.severity, default_on: p.default_on, source: "plugin", name: p.name.clone() });
    }
    v.sort_by_key(|r| r.key);
    v
}

/// The Russian name of a BSL LS rule (data/bsl-rules.json).
pub fn catalog_name(key: &str) -> Option<String> {
    static N: std::sync::OnceLock<std::collections::HashMap<String, String>> = std::sync::OnceLock::new();
    N.get_or_init(|| {
        let v: Value = serde_json::from_str(include_str!("../../data/bsl-rules.json")).unwrap_or(Value::Null);
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| Some((r["key"].as_str()?.to_string(), r["name_ru"].as_str()?.to_string())))
            .collect()
    })
    .get(key)
    .cloned()
}

#[cfg(test)]
pub fn check_text(text: &str, opts: &Options) -> Vec<Issue> {
    check_file_text("", text, opts)
}

/// A module's text; `path` decides which rules apply (.bsl or OneScript .os).
pub fn check_file_text(path: &str, text: &str, opts: &Options) -> Vec<Issue> {
    let src = rules::Src { lines: text.trim_start_matches('\u{feff}').split('\n').collect(), toks: lexer::lex(text) };
    let mut out = Vec::new();
    for r in rules::RULES {
        if if opts.rules.is_empty() { bsl_check::settings::on(r.key, true) } else { opts.rules.iter().any(|k| k == r.key) } {
            (r.run)(&src, &mut out);
        }
    }
    let named = |k: &str| opts.rules.iter().any(|x| x == k);
    let plugins: Vec<&bsl_check::plugin::PluginRule> =
        plugins().iter().filter(|p| if opts.rules.is_empty() { bsl_check::settings::on(p.key, p.default_on) } else { named(p.key) }).collect();
    let tree = opts.rules.is_empty() || opts.rules.iter().any(|k| bsl_check::rules::find(k).is_some());
    if tree || !plugins.is_empty() {
        let m = bsl_check::Module::parse(path, text);
        if tree {
            rules::tree_rules(&m, &opts.rules, &mut out);
        }
        for p in plugins {
            for d in p.check(&m) {
                let ((line, col), (end_line, end_col)) = d.range;
                out.push(Issue { key: p.key, line, col, end_line, end_col, message: d.message, bsl_ls: None, related: vec![] });
            }
        }
    }
    let off = suppressed(&src.toks);
    out.retain(|i| {
        !off.iter().any(|(k, from, to)| {
            k.as_deref().is_none_or(|k| k == i.key) && (*from..=*to).contains(&i.line)
        })
    });
    out.sort_by_key(|i| (i.line, i.col));
    out
}

thread_local! {
    static ONLY: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Is any of these rules on (`--rules` is empty or names one of them)?
pub fn enabled_any<'a>(keys: impl IntoIterator<Item = &'a str>) -> bool {
    ONLY.with(|o| {
        let o = o.borrow();
        o.is_empty() || keys.into_iter().any(|k| o.iter().any(|x| x == k))
    })
}

pub fn check(input: &Path, opts: &Options) -> Result<Vec<FileReport>> {
    ONLY.with(|o| *o.borrow_mut() = opts.rules.clone());
    let mut reports = structure::check(input)?;
    let files = bsl_files(input);
    // As BSL LS: with a configuration in the folder, modules outside it are of an unknown kind.
    bsl_check::rules::set_configuration(files.iter().any(|f| bsl_check::config::root_file(&f.to_string_lossy()).is_some()));
    // Modules are independent: checked on all cores, in the order of the files.
    let progress = std::sync::Mutex::new(crate::common::progress::Progress::new("check", files.len()));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = crate::common::threads(usize::MAX);
    type Found = (usize, Result<(Vec<Issue>, Vec<MethodStat>)>);
    let mut found: Vec<Found> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(f) = files.get(i) else { break };
                        let r = std::fs::read(f).map(|b| {
                            let text = String::from_utf8_lossy(&b);
                            (check_file_text(&f.to_string_lossy(), &text, opts), method_stats(&text))
                        });
                        progress.lock().unwrap().step(&f.to_string_lossy());
                        done.push((i, r.map_err(anyhow::Error::from)));
                    }
                    done
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    progress.into_inner().unwrap().finish();
    found.sort_by_key(|(i, _)| *i);
    for ((_, r), path) in found.into_iter().zip(files) {
        let (issues, methods) = r?;
        reports.push(FileReport { path, issues, methods });
    }
    Ok(reports)
}

pub fn file_uri(p: &Path) -> String {
    let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let mut s = String::from("file://");
    for b in abs.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

/// The json report of BSL LS (`--reporter json`): `{date, sourceDir, fileinfos:[{path, mdoRef, diagnostics}]}`.
pub fn bsl_ls_json(input: &Path, reports: &[FileReport], date: &str) -> Value {
    let infos: Vec<Value> = reports
        .iter()
        .map(|r| {
            let diags: Vec<Value> = r
                .issues
                .iter()
                .map(|i| {
                    json!({
                        "code": i.key,
                        "codeDescription": {"href": format!("https://1c-syntax.github.io/bsl-language-server/diagnostics/{}", i.key)},
                        "data": null,
                        "message": i.message,
                        "range": {
                            "end": {"character": i.end_col, "line": i.end_line},
                            "start": {"character": i.col, "line": i.line}
                        },
                        "relatedInformation": if i.related.is_empty() { Value::Null } else {
                            Value::Array(i.related.iter().map(|r| json!({
                                "location": {"uri": "", "range": {"end": {"character": r.3, "line": r.2}, "start": {"character": r.1, "line": r.0}}},
                                "message": "+1"
                            })).collect())
                        },
                        "severity": i.severity(),
                        "source": if i.bsl_ls.is_some() { "bsl-language-server" } else { "edtconv" },
                        "tags": null
                    })
                })
                .collect();
            let metrics = if r.methods.is_empty() {
                Value::Null
            } else {
                json!({
                    "cognitiveComplexity": r.methods.iter().map(|m| m.cognitive).sum::<u32>(),
                    "cyclomaticComplexity": r.methods.iter().map(|m| m.cyclomatic).sum::<u32>(),
                    "procedures": null, "functions": null, "lines": null, "ncloc": null, "comments": null,
                    "statements": null, "nclocData": null, "covlocData": null
                })
            };
            json!({"path": file_uri(&r.path), "mdoRef": file_uri(&r.path), "diagnostics": diags, "metrics": metrics})
        })
        .collect();
    let src = std::fs::canonicalize(input).unwrap_or_else(|_| input.to_path_buf());
    json!({"date": date, "fileinfos": infos, "sourceDir": src.to_string_lossy()})
}

/// edtconv's own report (`--report`): what 1C_mod and other programs read. Stable fields; lines and columns
/// from 1, end exclusive. A configuration with subsystems adds `subsystems` (full names, `Продажи.Розница`) and
/// per file `subsystems` (indexes into it, the subsystems that hold the file's object directly); both are left
/// out when empty.
pub fn report_json(input: &Path, reports: &[FileReport]) -> Value {
    let subs = subsystems::Subsystems::load(input);
    let mut totals = (0usize, 0usize);
    let files: Vec<Value> = reports
        .iter()
        .filter(|r| !r.issues.is_empty())
        .map(|r| {
            let issues: Vec<Value> = r
                .issues
                .iter()
                .map(|i| {
                    let (kind, sev) = sonar(i.key);
                    let lvl = i.level();
                    if lvl == bsl_check::Level::Error { totals.0 += 1 } else { totals.1 += 1 }
                    json!({
                        "rule": i.key, "level": lvl.name(), "type": kind, "severity": sev,
                        "line": i.line + 1, "column": i.col + 1, "endLine": i.end_line + 1, "endColumn": i.end_col + 1,
                        "message": i.message,
                        "source": if i.bsl_ls.is_some() { "bsl-language-server" } else { "edtconv" },
                    })
                })
                .collect();
            let mut f = json!({"path": r.path.to_string_lossy(), "issues": issues});
            if let Some(s) = &subs {
                let of = s.of_path(r.path.strip_prefix(input).unwrap_or(&r.path));
                if !of.is_empty() {
                    f["subsystems"] = json!(of);
                }
            }
            f
        })
        .collect();
    let mut v = json!({
        "tool": "edtconv", "version": env!("CARGO_PKG_VERSION"), "input": input.to_string_lossy(),
        "files": files, "checkedFiles": reports.len(),
        "totals": {"error": totals.0, "warning": totals.1},
    });
    if let Some(s) = subs {
        v["subsystems"] = json!(s.names);
    }
    v
}

/// `--profile perf`: our rules about speed and the BSL LS rules tagged PERFORMANCE (data/bsl-rules.json).
pub const PERF_RULES: &[&str] = &[
    "CognitiveComplexity", "CyclomaticComplexity", "CreateQueryInCycle",
    // BSL LS (with --bsl-ls)
    "FullOuterJoinQuery", "JoinWithSubQuery", "JoinWithVirtualTable", "LogicalOrInJoinQuerySection",
    "LogicalOrInTheWhereSectionOfQuery", "MissingTempStorageDeletion", "QueryNestedFieldsByDot", "RefOveruse",
    "SelfInsertion", "TransferringParametersBetweenClientAndServer", "UnionAll", "UsingFindElementByString",
    "VirtualTableCallWithoutParameters", "NestedStatements",
];

/// Methods ranked by risk of being slow: a query in a loop first, then cognitive complexity.
pub fn perf_ranking(reports: &[FileReport], top: usize) -> Vec<String> {
    let mut all: Vec<(&FileReport, &MethodStat)> = reports.iter().flat_map(|r| r.methods.iter().map(move |m| (r, m))).collect();
    all.sort_by(|a, b| {
        (b.1.queries_in_loop, b.1.cognitive, b.1.cyclomatic).cmp(&(a.1.queries_in_loop, a.1.cognitive, a.1.cyclomatic))
    });
    let mut lines = vec![format!("методы по риску (из {}): запросов в цикле, когнитивная, цикломатическая сложность", all.len())];
    for (r, m) in all.into_iter().take(top) {
        lines.push(format!(
            "{:>3} {:>5} {:>5}  {}:{} {}",
            m.queries_in_loop,
            m.cognitive,
            m.cyclomatic,
            r.path.display(),
            m.line + 1,
            m.name
        ));
    }
    lines
}

/// Console lines: `path:line:col: Severity Key: message` and totals by rule.
pub fn console(reports: &[FileReport], limit: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut by_rule: BTreeMap<&str, usize> = BTreeMap::new();
    let mut shown = 0;
    for r in reports {
        for i in &r.issues {
            *by_rule.entry(i.key).or_default() += 1;
            if shown < limit {
                shown += 1;
                lines.push(format!(
                    "{}:{}:{}: {} {}: {}",
                    r.path.display(),
                    i.line + 1,
                    i.col + 1,
                    i.level().name(),
                    i.key,
                    i.message
                ));
            }
        }
    }
    let total: usize = by_rule.values().sum();
    if total > shown {
        lines.push(format!("... и ещё {} (полный список - --json)", total - shown));
    }
    let mut rows: Vec<_> = by_rule.into_iter().collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.1));
    for (k, n) in rows {
        lines.push(format!("{n:>7}  {:<7}  {k}", level(k).name()));
    }
    let errors = reports.iter().flat_map(|r| &r.issues).filter(|i| i.level() == bsl_check::Level::Error).count();
    lines.push(format!("файлов {}  замечаний {total}: ошибок {errors} (исправить обязательно), предложений {}", reports.len(), total - errors));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suppression() {
        let opts = Options { rules: vec![] };
        let t = "//a\n// BSLLS:SpaceAtStartComment-off\n//b\n// BSLLS:SpaceAtStartComment-on\n//c";
        let got: Vec<usize> = check_text(t, &opts).iter().map(|i| i.line).collect();
        assert_eq!(got, vec![0, 4]);
        let t = "А = Б +   // BSLLS:IncorrectLineBreak-off\n В;";
        assert!(check_text(t, &opts).iter().all(|i| i.key != "IncorrectLineBreak"));
    }

    #[test]
    fn uri_is_percent_encoded() {
        assert!(file_uri(Path::new("/нет/a b.bsl")).ends_with("/%D0%BD%D0%B5%D1%82/a%20b.bsl"));
    }
}
