//! Rules from JSON files (`.edtconv/rules/*.json`): added without rebuilding edtconv.
//!
//! A rule finds code by a tree-sitter query (the BSL grammar's node names, see `edtconv rules node-kinds`)
//! or by a regular expression over the module's text. Format: `docs/rules/plugin-schema.json`; a guide
//! for writing them (also by an AI assistant): `docs/rules/plugins.md`.
use crate::rules::{module_type, ModuleType};
use crate::{Diagnostic, Level, Module, Severity};
use serde_json::Value;
use std::path::{Path, PathBuf};
use tree_sitter::{Query, QueryCursor, StreamingIterator};

pub enum Matcher {
    /// A tree-sitter query; the finding is the node of capture `capture`.
    Query { query: Query, capture: u32 },
    /// A regular expression over the text (comments and strings included).
    Regex(fancy_regex::Regex),
}

pub struct PluginRule {
    pub key: &'static str,
    pub name: String,
    pub description: String,
    /// SonarQube type and severity (from `level`, or given).
    pub kind: &'static str,
    pub severity: &'static str,
    /// The message; `{text}` - the found text, `{имя}` - the text of capture `@имя`.
    pub message: String,
    /// Only for these kinds of modules (empty: all).
    pub modules: Vec<ModuleType>,
    pub default_on: bool,
    pub matcher: Matcher,
    /// Examples: code it must find something in, and code it must leave alone.
    pub bad: Vec<String>,
    pub good: Vec<String>,
    pub file: PathBuf,
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

fn strings(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        _ => vec![],
    }
}

/// Module kinds by the names used in rules (and in BSL LS).
pub fn module_kind(name: &str) -> Option<ModuleType> {
    use ModuleType::*;
    Some(match name.trim_end_matches("Module") {
        "Form" => Form,
        "Object" => Object,
        "Manager" => Manager,
        "RecordSet" => RecordSet,
        "Command" => Command,
        "Common" => Common,
        "ManagedApplication" => ManagedApplication,
        "OrdinaryApplication" | "Application" => OrdinaryApplication,
        "Session" => Session,
        "ExternalConnection" => ExternalConnection,
        "ValueManager" => ValueManager,
        "HttpService" | "HTTPService" => HttpService,
        "WebService" => WebService,
        _ => return None,
    })
}

impl PluginRule {
    /// A rule from the text of its JSON file.
    pub fn parse(text: &str, file: &Path) -> Result<PluginRule, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("не JSON: {e}"))?;
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
        let key = s("key").ok_or("нет поля key")?;
        if key.is_empty() || !key.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Err(format!("key {key:?}: только буквы, цифры и _"));
        }
        if crate::rules::find(&key).is_some() {
            return Err(format!("key {key}: так называется встроенное правило"));
        }
        let level = s("level").unwrap_or_else(|| "warning".into());
        let (dk, ds) = match level.as_str() {
            "error" => ("ERROR", "MAJOR"),
            "warning" => ("CODE_SMELL", "MAJOR"),
            l => return Err(format!("level {l:?}: error или warning")),
        };
        let kind = s("type").unwrap_or_else(|| dk.into());
        let severity = s("severity").unwrap_or_else(|| ds.into());
        if !["ERROR", "VULNERABILITY", "SECURITY_HOTSPOT", "CODE_SMELL"].contains(&kind.as_str()) {
            return Err(format!("type {kind:?}: ERROR, VULNERABILITY, SECURITY_HOTSPOT или CODE_SMELL"));
        }
        if !["BLOCKER", "CRITICAL", "MAJOR", "MINOR", "INFO"].contains(&severity.as_str()) {
            return Err(format!("severity {severity:?}: BLOCKER, CRITICAL, MAJOR, MINOR или INFO"));
        }
        let message = s("message").ok_or("нет поля message")?;
        let matcher = match (s("query"), s("regex")) {
            (Some(q), None) => {
                let lang: tree_sitter::Language = tree_sitter_bsl::LANGUAGE.into();
                let query = Query::new(&lang, &q).map_err(|e| format!("query: {e}"))?;
                let want = s("capture").unwrap_or_else(|| "hit".into());
                let names = query.capture_names();
                let capture = names.iter().position(|n| *n == want).or(if names.is_empty() { None } else { Some(0) });
                let capture = capture.ok_or("query без захвата: пометьте найденный узел @hit")? as u32;
                Matcher::Query { query, capture }
            }
            (None, Some(r)) => Matcher::Regex(fancy_regex::Regex::new(&r).map_err(|e| format!("regex: {e}"))?),
            (Some(_), Some(_)) => return Err("нужно одно из полей: query или regex".into()),
            (None, None) => return Err("нет поля query (или regex)".into()),
        };
        let mut modules = Vec::new();
        for m in strings(v.get("modules").unwrap_or(&Value::Null)) {
            modules.push(module_kind(&m).ok_or(format!("modules: неизвестный вид модуля {m:?}"))?);
        }
        let ex = v.get("examples").cloned().unwrap_or(Value::Null);
        Ok(PluginRule {
            key: leak(&key),
            name: s("name").unwrap_or_else(|| key.clone()),
            description: s("description").unwrap_or_default(),
            kind: leak(&kind),
            severity: leak(&severity),
            message,
            modules,
            default_on: v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true),
            matcher,
            bad: strings(ex.get("bad").unwrap_or(&Value::Null)),
            good: strings(ex.get("good").unwrap_or(&Value::Null)),
            file: file.to_path_buf(),
        })
    }

    pub fn level(&self) -> Level {
        Level::of(self.kind, self.severity)
    }

    fn lsp(&self) -> Severity {
        match (self.kind, self.severity) {
            ("ERROR" | "VULNERABILITY", _) => Severity::Error,
            (_, "BLOCKER" | "CRITICAL" | "MAJOR") => Severity::Warning,
            (_, "MINOR") => Severity::Information,
            _ => Severity::Hint,
        }
    }

    /// Findings in one module.
    pub fn check(&self, m: &Module) -> Vec<Diagnostic> {
        if !self.modules.is_empty() {
            let t = module_type(&m.path);
            if t != ModuleType::Unknown && !self.modules.contains(&t) {
                return vec![];
            }
        }
        let mut out = Vec::new();
        match &self.matcher {
            Matcher::Query { query, capture } => {
                let mut cur = QueryCursor::new();
                let mut it = cur.matches(query, m.tree.root_node(), m.text.as_bytes());
                while let Some(found) = it.next() {
                    let Some(hit) = found.captures().iter().find(|c| c.index == *capture) else { continue };
                    let mut msg = self.message.replace("{text}", m.src(hit.node));
                    for c in found.captures() {
                        let name = query.capture_names()[c.index as usize];
                        msg = msg.replace(&format!("{{{name}}}"), m.src(c.node));
                    }
                    out.push(m.diag(self.key, self.lsp(), m.range(hit.node), msg));
                }
            }
            Matcher::Regex(re) => {
                for found in re.find_iter(&m.text).flatten() {
                    let msg = self.message.replace("{text}", found.as_str());
                    out.push(m.diag(self.key, self.lsp(), (m.pos_of_byte(found.start()), m.pos_of_byte(found.end())), msg));
                }
            }
        }
        out.sort_by_key(|d| d.range);
        out.dedup_by_key(|d| d.range);
        out
    }

    /// The rule's own examples: problems found (empty - all fine).
    pub fn self_test(&self) -> Vec<String> {
        let mut errs = Vec::new();
        for (i, code) in self.bad.iter().enumerate() {
            if self.check(&Module::parse("example.bsl", code)).is_empty() {
                errs.push(format!("examples.bad[{i}]: ничего не найдено, а должно"));
            }
        }
        for (i, code) in self.good.iter().enumerate() {
            let found = self.check(&Module::parse("example.bsl", code));
            if let Some(d) = found.first() {
                errs.push(format!("examples.good[{i}]: найдено в строке {}: {}", d.range.0 .0 + 1, d.message));
            }
        }
        errs
    }
}

/// Rules of every `*.json` in a directory (sorted by name); unreadable ones as (file, error).
pub fn load_dir(dir: &Path) -> (Vec<PluginRule>, Vec<(PathBuf, String)>) {
    let (mut ok, mut bad) = (Vec::new(), Vec::new());
    let Ok(rd) = std::fs::read_dir(dir) else { return (ok, bad) };
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    for f in files {
        match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| PluginRule::parse(&t, &f)) {
            Ok(r) => ok.push(r),
            Err(e) => bad.push((f, e)),
        }
    }
    (ok, bad)
}

/// `.edtconv/rules` of the checked path or of a folder above it.
pub fn find_dir(start: &Path) -> Option<PathBuf> {
    let start = std::fs::canonicalize(start).unwrap_or_else(|_| start.to_path_buf());
    start.ancestors().map(|d| d.join(".edtconv").join("rules")).find(|d| d.is_dir())
}

/// Every node kind of the BSL grammar (for writing queries).
pub fn node_kinds() -> Vec<String> {
    let lang: tree_sitter::Language = tree_sitter_bsl::LANGUAGE.into();
    let mut v: Vec<String> = (0..lang.node_kind_count() as u16)
        .filter(|&i| lang.node_kind_is_named(i) && lang.node_kind_is_visible(i))
        .filter_map(|i| lang.node_kind_for_id(i).map(String::from))
        .collect();
    v.sort();
    v.dedup();
    v
}
