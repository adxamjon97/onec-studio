//! BSL Language Server in batch mode: `analyze` with the `generic` (Sonar issues) and `json`
//! (mdoRef, metrics) reporters, parsed into a [`Report`].

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use crate::{FileMetrics, Issue, Kind, Report, Severity};

pub const VERSION: &str = "1.0.7";

/// Jar path: `$BSL_LS_JAR`, else `~/.cache/onec-mod/tools/bsl-ls/<VERSION>/bsl-language-server-<VERSION>-exec.jar`.
pub fn jar() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("BSL_LS_JAR") {
        return Ok(PathBuf::from(p));
    }
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    let p = cache
        .join("onec-mod/tools/bsl-ls")
        .join(VERSION)
        .join(format!("bsl-language-server-{VERSION}-exec.jar"));
    if !p.exists() {
        // shortcut: no auto-download yet (needs the owner's consent flow in the launcher, ADR 0004)
        bail!(
            "BSL Language Server not found at {}; download https://github.com/1c-syntax/bsl-language-server/releases/download/v{VERSION}/bsl-language-server-{VERSION}-exec.jar there or set BSL_LS_JAR",
            p.display()
        );
    }
    Ok(p)
}

/// Analyze `sub` (file or folder relative to the dump `root`, "" = everything). Needs Java 21+
/// (`$JAVA` or `java`). `.bsl-language-server.json` in `root` is picked up as the rule config.
pub fn analyze(root: &Path, sub: &str) -> Result<Report> {
    let root = root
        .canonicalize()
        .with_context(|| format!("no such folder: {}", root.display()))?;
    let sub = sub.trim_matches('/');
    let mut src = root
        .join(sub)
        .canonicalize()
        .with_context(|| format!("not in the dump: {sub}"))?;
    let mut prefix = sub.to_string();
    if src.is_file() {
        // BSL LS takes folders only: check the module's folder, keep only this file below
        src.pop();
        prefix = Path::new(sub).parent().map(slash).unwrap_or_default();
    }
    if !src.starts_with(&root) || !src.is_dir() {
        bail!("not a folder inside the dump: {sub}");
    }
    let out = std::env::temp_dir().join(format!("onec-check-{}", std::process::id()));
    std::fs::create_dir_all(&out)?;
    let mut cmd = Command::new(std::env::var_os("JAVA").unwrap_or("java".into()));
    cmd.arg("-jar").arg(jar()?).arg("analyze");
    cmd.arg("-w")
        .arg(&root)
        .arg("-s")
        .arg(&src)
        .arg("-o")
        .arg(&out);
    cmd.args(["-r", "generic", "-r", "json", "-q"]);
    let cfg = root.join(".bsl-language-server.json");
    if cfg.exists() {
        cmd.arg("-c").arg(cfg);
    }
    // shortcut: no timeout; a full ERP scan takes minutes. The LSP daemon (C2) replaces this for single files.
    let res = cmd
        .current_dir(&src)
        .output()
        .context("start java (set JAVA if not on PATH)")?;
    let read = |f: &str| std::fs::read_to_string(out.join(f));
    let reports = read("bsl-generic-json.json").and_then(|g| Ok((g, read("bsl-json.json")?)));
    let _ = std::fs::remove_dir_all(&out);
    let Ok((generic, json)) = reports else {
        bail!(
            "BSL LS failed ({}): {}",
            res.status,
            String::from_utf8_lossy(&res.stderr)
                .lines()
                .last()
                .unwrap_or("")
        );
    };
    let mut r = parse(&generic, &json, &slash(&src))?;
    for f in r
        .issues
        .iter_mut()
        .map(|i| &mut i.file)
        .chain(r.files.iter_mut().map(|m| &mut m.file))
    {
        if !prefix.is_empty() {
            *f = format!("{prefix}/{f}");
        }
    }
    if root.join(sub).is_file() {
        r.issues.retain(|i| i.file == sub);
        r.files.retain(|m| m.file == sub);
    }
    Ok(r)
}

fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Generic {
    issues: Vec<GIssue>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GIssue {
    rule_id: String,
    severity: String,
    #[serde(rename = "type")]
    kind: String,
    primary_location: GLoc,
    #[serde(default)]
    effort_minutes: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GLoc {
    message: String,
    file_path: String,
    text_range: GRange,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GRange {
    start_line: u32,
    end_line: u32,
    start_column: u32,
    end_column: u32,
}

#[derive(Deserialize)]
struct Json {
    fileinfos: Vec<JFile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JFile {
    path: String,
    #[serde(default)]
    mdo_ref: String,
    #[serde(default)]
    metrics: JMetrics,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct JMetrics {
    procedures: u32,
    functions: u32,
    lines: u32,
    ncloc: u32,
    cognitive_complexity: u32,
    cyclomatic_complexity: u32,
}

/// Parse the two report files. `src` is the analyzed folder: json paths may be absolute
/// `file://` URIs, generic paths are relative to it; both come out relative and `/` separated.
pub fn parse(generic: &str, json: &str, src: &str) -> Result<Report> {
    let g: Generic = serde_json::from_str(generic).context("generic report")?;
    let j: Json = serde_json::from_str(json).context("json report")?;
    let base = format!("{}/", src.trim_end_matches('/'));
    let files: Vec<FileMetrics> = j
        .fileinfos
        .into_iter()
        .map(|f| {
            let p = unuri(&f.path);
            let m = f.metrics;
            FileMetrics {
                file: p.strip_prefix(&base).unwrap_or(&p).to_string(),
                mdo_ref: f.mdo_ref,
                lines: m.lines,
                ncloc: m.ncloc,
                procedures: m.procedures,
                functions: m.functions,
                cognitive: m.cognitive_complexity,
                cyclomatic: m.cyclomatic_complexity,
            }
        })
        .collect();
    let issues = g
        .issues
        .into_iter()
        .map(|i| {
            let l = i.primary_location;
            let file = l.file_path.replace('\\', "/");
            let file = file.strip_prefix(&base).unwrap_or(&file).to_string();
            Issue {
                mdo_ref: files
                    .iter()
                    .find(|f| f.file == file)
                    .map(|f| f.mdo_ref.clone())
                    .unwrap_or_default(),
                file,
                line: l.text_range.start_line,
                column: l.text_range.start_column,
                end_line: l.text_range.end_line,
                end_column: l.text_range.end_column,
                code: i.rule_id,
                message: l.message,
                kind: Kind::parse(&i.kind).unwrap_or(Kind::CodeSmell),
                severity: Severity::parse(&i.severity).unwrap_or(Severity::Info),
                effort_min: i.effort_minutes,
                engine: "bsl-ls".into(),
            }
        })
        .collect();
    Ok(Report { issues, files })
}

/// `file:///a/%D0%9C.bsl` -> `/a/М.bsl`; plain paths pass through with `/` separators.
fn unuri(p: &str) -> String {
    let Some(rest) = p.strip_prefix("file://") else {
        return p.replace('\\', "/");
    };
    let (b, mut out, mut i) = (rest.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let hex = b
            .get(i + 1..i + 3)
            .and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        match (b[i], hex) {
            (b'%', Some(v)) => (out.push(v), i += 3),
            (c, _) => (out.push(c), i += 1),
        };
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn unuri_decodes_cyrillic() {
        assert_eq!(super::unuri("file:///d/%D0%9C%20x.bsl"), "/d/М x.bsl");
        assert_eq!(super::unuri("a\\b.bsl"), "a/b.bsl");
    }
}
