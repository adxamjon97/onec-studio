//! Provider-independent results: issues with Sonar categories and per-file metrics.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Enum whose variants are written as the given strings (in JSON and in BSL LS reports).
macro_rules! str_enum {
    ($(#[$m:meta])* $name:ident { $($v:ident = $s:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub enum $name { $(#[serde(rename = $s)] $v),+ }

        impl $name {
            pub fn parse(s: &str) -> Option<Self> {
                match s.to_ascii_lowercase().as_str() { $($s => Some(Self::$v),)+ _ => None }
            }
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$v => $s),+ }
            }
        }
    };
}

str_enum! {
    /// Sonar rule type. BSL LS `ERROR` diagnostics are reported as `bug`.
    Kind { Bug = "bug", Vulnerability = "vulnerability", Hotspot = "security_hotspot", CodeSmell = "code_smell" }
}

str_enum! {
    /// Sonar severity, mildest first, so `>=` means "at least this bad".
    Severity { Info = "info", Minor = "minor", Major = "major", Critical = "critical", Blocker = "blocker" }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Issue {
    /// Path relative to the dump, `/` separated
    pub file: String,
    /// Metadata object, e.g. "Document.Заказ"; "" when unknown
    pub mdo_ref: String,
    /// 1-based line, 0-based column (Sonar convention)
    pub line: u32,
    pub column: u32,
    pub end_line: u32,
    pub end_column: u32,
    /// Diagnostic code, e.g. "CognitiveComplexity"
    pub code: String,
    pub message: String,
    pub kind: Kind,
    pub severity: Severity,
    /// Estimated minutes to fix (0 = unknown)
    pub effort_min: u32,
    /// Which checker found it: "bsl-check" (built in, no Java) or "bsl-ls" (BSL Language Server)
    #[serde(default)]
    pub engine: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FileMetrics {
    pub file: String,
    pub mdo_ref: String,
    pub lines: u32,
    pub ncloc: u32,
    pub procedures: u32,
    pub functions: u32,
    pub cognitive: u32,
    pub cyclomatic: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub issues: Vec<Issue>,
    pub files: Vec<FileMetrics>,
}

impl Report {
    /// Issues under `prefix` (file or folder, "" = all) at `min` severity or worse, worst first.
    pub fn select(&self, prefix: &str, min: Severity) -> Vec<&Issue> {
        let mut v: Vec<_> = self
            .issues
            .iter()
            .filter(|i| i.severity >= min && under(&i.file, prefix))
            .collect();
        v.sort_by(|a, b| (b.severity, &a.file, a.line).cmp(&(a.severity, &b.file, b.line)));
        v
    }

    /// Issue count per Sonar category.
    pub fn summary(&self) -> BTreeMap<&'static str, usize> {
        let mut m = BTreeMap::new();
        for i in &self.issues {
            *m.entry(i.kind.as_str()).or_default() += 1;
        }
        m
    }

    /// Files under `prefix` by cognitive complexity, highest first.
    pub fn most_complex(&self, prefix: &str, top: usize) -> Vec<&FileMetrics> {
        let mut v: Vec<_> = self
            .files
            .iter()
            .filter(|f| under(&f.file, prefix))
            .collect();
        v.sort_by_key(|f| std::cmp::Reverse((f.cognitive, f.cyclomatic)));
        v.truncate(top);
        v
    }
}

fn under(file: &str, prefix: &str) -> bool {
    let p = prefix.trim_matches('/');
    p.is_empty() || file == p || file.strip_prefix(p).is_some_and(|r| r.starts_with('/'))
}
