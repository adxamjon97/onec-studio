//! `edtconv check --bsl-ls`: BSL Language Server as an external program (all its rules). Its json report is
//! merged into ours; for rules both have, BSL LS findings win (edtconv's are calibrated copies of them).
use super::{FileReport, Issue};
use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The program: `--bsl-ls-path`, `$BSL_LS`, `bsl-language-server` in PATH, the copy of the VS Code extension
/// (language-1c-bsl, newest version).
pub fn find(given: Option<&Path>) -> Result<PathBuf> {
    if let Some(p) = given {
        return Ok(p.into());
    }
    if let Some(p) = std::env::var_os("BSL_LS").map(PathBuf::from).filter(|p| p.is_file()) {
        return Ok(p);
    }
    for dir in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        let p = dir.join("bsl-language-server");
        if p.is_file() {
            return Ok(p);
        }
    }
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    for editor in ["Code - OSS", "Code", "VSCodium"] {
        let root = home.join(".config").join(editor).join("User/globalStorage/1c-syntax.language-1c-bsl/bsl-language-server");
        let mut versions: Vec<PathBuf> = std::fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path()).collect();
        versions.sort();
        if let Some(p) = versions.iter().rev().map(|v| v.join("bsl-language-server/bin/bsl-language-server")).find(|p| p.is_file()) {
            return Ok(p);
        }
    }
    bail!("BSL Language Server не найден: укажите --bsl-ls-path или BSL_LS")
}

/// Runs `--analyze --reporter json` on the folder (on the file's folder for one file) and returns its json.
pub fn run(bin: &Path, input: &Path) -> Result<Value> {
    let src = if input.is_file() { input.parent().unwrap_or(Path::new(".")) } else { input };
    let src = std::fs::canonicalize(src)?;
    let out = std::env::temp_dir().join(format!("edtconv-bslls-{}", std::process::id()));
    std::fs::create_dir_all(&out)?;
    let mut cmd = Command::new(bin);
    cmd.args(["--analyze", "--reporter", "json", "-q", "--srcDir"]).arg(&src).arg("--outputDir").arg(&out);
    let cfg = src.join(".bsl-language-server.json");
    if cfg.is_file() {
        cmd.arg("--configuration").arg(&cfg);
    }
    eprintln!("bsl-ls: {}", bin.display());
    let st = cmd.current_dir(&out).output().with_context(|| format!("запуск {}", bin.display()))?;
    let report = out.join("bsl-json.json");
    let res = std::fs::read(&report)
        .with_context(|| format!("BSL LS (код {:?}) не записал отчёт: {}", st.status.code(), String::from_utf8_lossy(&st.stderr).lines().last().unwrap_or("")))
        .and_then(|b| Ok(serde_json::from_slice(&b)?));
    let _ = std::fs::remove_dir_all(&out);
    res
}

fn intern(s: &str) -> &'static str {
    static POOL: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut pool = POOL.lock().unwrap();
    if let Some(k) = pool.iter().find(|k| **k == s) {
        return k;
    }
    let k: &'static str = Box::leak(s.to_string().into_boxed_str());
    pool.push(k);
    k
}

/// `file:///a/%D0%B1` -> `/a/б` (`..` resolved).
pub fn uri_path(uri: &str) -> PathBuf {
    let raw = uri.strip_prefix("file://").unwrap_or(uri).as_bytes();
    let mut bytes = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%' && i + 2 < raw.len() {
            if let Ok(b) = u8::from_str_radix(std::str::from_utf8(&raw[i + 1..i + 3]).unwrap_or("x"), 16) {
                bytes.push(b);
                i += 3;
                continue;
            }
        }
        bytes.push(raw[i]);
        i += 1;
    }
    let mut p = PathBuf::new();
    for c in Path::new(&*String::from_utf8_lossy(&bytes)).components() {
        match c {
            std::path::Component::ParentDir => {
                p.pop();
            }
            c => p.push(c),
        }
    }
    p
}

/// Adds BSL LS findings (only `rules` if given) to the reports; edtconv findings of the same rule are dropped.
pub fn merge(reports: &mut Vec<FileReport>, bsl: Value, rules: &[String]) {
    let wanted = |k: &str| rules.is_empty() || rules.iter().any(|r| r == k);
    let mut found: HashMap<PathBuf, Vec<Issue>> = HashMap::new();
    let mut keys: std::collections::HashSet<&'static str> = Default::default();
    for f in bsl["fileinfos"].as_array().into_iter().flatten() {
        let path = uri_path(f["path"].as_str().unwrap_or(""));
        for d in f["diagnostics"].as_array().into_iter().flatten() {
            let key = d["code"].as_str().unwrap_or("");
            if !wanted(key) {
                continue;
            }
            let pos = |w: &str, k: &str| d["range"][w][k].as_u64().unwrap_or(0) as usize;
            let key = intern(key);
            keys.insert(key);
            found.entry(path.clone()).or_default().push(Issue {
                key,
                line: pos("start", "line"),
                col: pos("start", "character"),
                end_line: pos("end", "line"),
                end_col: pos("end", "character"),
                message: d["message"].as_str().unwrap_or("").to_string(),
                bsl_ls: Some(match d["severity"].as_str() {
                    Some("Error") => "Error",
                    Some("Warning") => "Warning",
                    Some("Information") => "Information",
                    _ => "Hint",
                }),
                related: vec![],
            });
        }
    }
    // Every rule BSL LS ran is its; ours of the same keys go (BSL LS runs all of them, found or not).
    // Rules on the syntax tree (bsl-check) are BSL LS's too, not only the token rules.
    let ours_dup = |i: &Issue| {
        i.bsl_ls.is_none() && (super::rules::RULES.iter().any(|r| r.key == i.key) || bsl_check::rules::find(i.key).is_some())
    };
    for r in reports.iter_mut() {
        r.issues.retain(|i| !ours_dup(i));
        let canon = std::fs::canonicalize(&r.path).unwrap_or_else(|_| r.path.clone());
        if let Some(mut add) = found.remove(&canon) {
            r.issues.append(&mut add);
            r.issues.sort_by_key(|i| (i.line, i.col));
        }
    }
    // Files only BSL LS reported (e.g. a module edtconv did not read).
    for (path, issues) in found {
        reports.push(FileReport { path, issues, methods: vec![] });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uri() {
        assert_eq!(uri_path("file:///a/b/../%D0%B1%20c.bsl"), PathBuf::from("/a/б c.bsl"));
    }

    #[test]
    fn merge_replaces_own_rules() {
        let mut reports = vec![FileReport {
            methods: vec![],
            path: "/нет/m.bsl".into(),
            issues: vec![Issue { key: "LineLength", line: 1, col: 0, end_line: 1, end_col: 130, message: "x".into(), bsl_ls: None, related: vec![] }],
        }];
        let bsl = serde_json::json!({"fileinfos": [{"path": "file:///%D0%BD%D0%B5%D1%82/m.bsl", "diagnostics": [
            {"code": "MagicNumber", "message": "m", "severity": "Information",
             "range": {"start": {"line": 2, "character": 3}, "end": {"line": 2, "character": 5}}}]}]});
        merge(&mut reports, bsl, &[]);
        let keys: Vec<_> = reports[0].issues.iter().map(|i| (i.key, i.severity())).collect();
        assert_eq!(keys, vec![("MagicNumber", "Information")]);
    }
}
