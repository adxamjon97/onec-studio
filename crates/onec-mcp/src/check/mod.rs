//! check_code / get_complexity: the built-in BSL checker of `1studio-cli check` (bsl-check, no Java);
//! BSL Language Server only on request (`bsl_ls`), merged as `check --bsl-ls` does.
//! The report model ([`Report`], [`Issue`], [`FileMetrics`]) and the BSL Language Server wrapper
//! ([`bslls`]) were the separate crate `onec-check` (ADR 0004) before ST-6.

pub mod bslls;
mod model;

pub use model::*;

use std::path::Path;

use anyhow::{Context, Result, bail};
use onec_convert::api::{self, FileFindings, Finding};

/// Checks `sub` (a module file or a folder relative to the dump `root`, "" = everything).
pub fn analyze(root: &Path, sub: &str, bsl_ls: bool) -> Result<Report> {
    let root = root
        .canonicalize()
        .with_context(|| format!("no such folder: {}", root.display()))?;
    let sub = sub.trim_matches('/');
    let src = root
        .join(sub)
        .canonicalize()
        .with_context(|| format!("not in the dump: {sub}"))?;
    if !src.starts_with(&root) {
        bail!("not a file or folder inside the dump: {sub}");
    }
    let found = api::check_path(&src, bsl_ls)?;
    let mut r = report(&root, found);
    if src.is_file() {
        // BSL LS checks the module's whole folder: keep this module only
        let me = rel(&root, &src);
        r.issues.retain(|i| i.file == me);
        r.files.retain(|f| f.file == me);
    }
    Ok(r)
}

fn rel(root: &Path, p: &Path) -> String {
    let canon = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    canon
        .strip_prefix(root)
        .unwrap_or(&canon)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Findings in the provider-independent model: 1-based lines, Sonar type and severity.
pub fn report(root: &Path, found: Vec<FileFindings>) -> Report {
    let mut r = Report::default();
    for f in found {
        let file = rel(root, &f.path);
        let mdo_ref = crate::dump::mdo_ref(&file);
        let is_module = matches!(
            f.path.extension().and_then(|e| e.to_str()),
            Some("bsl" | "os")
        );
        if is_module {
            r.files.push(metrics(&f, &file, &mdo_ref));
        }
        r.issues.extend(
            f.findings
                .into_iter()
                .map(|d| issue(d, file.clone(), mdo_ref.clone())),
        );
    }
    r
}

fn issue(d: Finding, file: String, mdo_ref: String) -> Issue {
    Issue {
        file,
        mdo_ref,
        line: d.line as u32 + 1,
        column: d.col as u32,
        end_line: d.end_line as u32 + 1,
        end_column: d.end_col as u32,
        code: d.key.to_string(),
        kind: match d.sonar_type {
            "ERROR" => Kind::Bug,
            "VULNERABILITY" => Kind::Vulnerability,
            "SECURITY_HOTSPOT" => Kind::Hotspot,
            _ => Kind::CodeSmell,
        },
        severity: Severity::parse(d.sonar_severity).unwrap_or(Severity::Major),
        effort_min: 0,
        engine: if d.bsl_ls { "bsl-ls" } else { "bsl-check" }.into(),
        message: d.message,
    }
}

/// Lines, code lines, procedures and functions of a module and the sums of its methods' complexity.
fn metrics(f: &FileFindings, file: &str, mdo_ref: &str) -> FileMetrics {
    let text = std::fs::read(&f.path)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let mut m = FileMetrics {
        file: file.to_string(),
        mdo_ref: mdo_ref.to_string(),
        lines: text.lines().count() as u32,
        cognitive: f.methods.iter().map(|m| m.cognitive).sum(),
        cyclomatic: f.methods.iter().map(|m| m.cyclomatic).sum(),
        ..Default::default()
    };
    for l in text.lines() {
        let t = l.trim().trim_start_matches('\u{feff}');
        if t.is_empty() || t.starts_with("//") {
            continue;
        }
        m.ncloc += 1;
        let first = t
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .next()
            .unwrap_or("")
            .to_lowercase();
        // `Асинх Процедура` / `Async Function`
        let word = match first.as_str() {
            "асинх" | "async" => t
                .split_whitespace()
                .nth(1)
                .unwrap_or("")
                .split('(')
                .next()
                .unwrap_or("")
                .to_lowercase(),
            _ => first,
        };
        match word.as_str() {
            "процедура" | "procedure" => m.procedures += 1,
            "функция" | "function" => m.functions += 1,
            _ => {}
        }
    }
    m
}
