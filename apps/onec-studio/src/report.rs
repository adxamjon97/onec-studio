//! The report of a BSL check (`check --report <file>`, edtconv's JSON) as the section «Kod tekshiruv» shows it:
//! one finding per row, filtered by level, rule and text, counted by rule.

use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub rule: String,
    /// `error` or `warning`.
    pub level: String,
    /// From 1.
    pub line: u32,
    pub column: u32,
    #[serde(default)]
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct File {
    path: String,
    issues: Vec<Issue>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
struct Totals {
    #[serde(default)]
    error: usize,
    #[serde(default)]
    warning: usize,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Raw {
    #[serde(default)]
    input: String,
    #[serde(default)]
    files: Vec<File>,
    #[serde(default)]
    checked_files: usize,
    #[serde(default)]
    totals: Totals,
}

/// One finding with its file.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub path: String,
    pub issue: Issue,
}

impl Finding {
    pub fn is_error(&self) -> bool {
        self.issue.level == "error"
    }

    /// The path under the checked folder (`CommonModules/X/Ext/Module.bsl`).
    pub fn short_path<'a>(&'a self, input: &str) -> &'a str {
        let p = self.path.strip_prefix(input).unwrap_or(&self.path);
        p.trim_start_matches(['/', '\\'])
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub input: String,
    pub checked_files: usize,
    pub errors: usize,
    pub warnings: usize,
    pub findings: Vec<Finding>,
}

/// Which findings to show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    pub errors_only: bool,
    /// Only this rule (empty: all).
    pub rule: String,
    /// Words found in the file, rule or message.
    pub text: String,
}

impl Report {
    pub fn parse(json: &str) -> Result<Report, String> {
        let raw: Raw = serde_json::from_str(json).map_err(|e| format!("отчёт проверки не читается: {e}"))?;
        let findings: Vec<Finding> = raw
            .files
            .into_iter()
            .flat_map(|f| {
                let path = f.path;
                f.issues.into_iter().map(move |issue| Finding { path: path.clone(), issue })
            })
            .collect();
        Ok(Report {
            input: raw.input,
            checked_files: raw.checked_files,
            errors: raw.totals.error,
            warnings: raw.totals.warning,
            findings,
        })
    }

    /// Indexes of the findings the filter lets through.
    pub fn visible(&self, f: &Filter) -> Vec<usize> {
        let words: Vec<String> = f.text.to_lowercase().split_whitespace().map(str::to_string).collect();
        self.findings
            .iter()
            .enumerate()
            .filter(|(_, x)| !f.errors_only || x.is_error())
            .filter(|(_, x)| f.rule.is_empty() || x.issue.rule == f.rule)
            .filter(|(_, x)| {
                if words.is_empty() {
                    return true;
                }
                let hay = format!("{}\n{}\n{}", x.path, x.issue.rule, x.issue.message).to_lowercase();
                words.iter().all(|w| hay.contains(w))
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Rules by how many findings they gave, most first (ties by name).
    pub fn by_rule(&self) -> Vec<(String, usize)> {
        let mut m: BTreeMap<&str, usize> = BTreeMap::new();
        for f in &self.findings {
            *m.entry(&f.issue.rule).or_default() += 1;
        }
        let mut v: Vec<(String, usize)> = m.into_iter().map(|(k, n)| (k.to_string(), n)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v
    }
}

/// The text around `line` (from 1) of a module: `before` and `after` lines, with their numbers.
pub fn excerpt(text: &str, line: u32, before: u32, after: u32) -> Vec<(u32, String)> {
    let from = line.saturating_sub(before).max(1);
    let to = line + after;
    text.lines()
        .enumerate()
        .map(|(i, l)| (i as u32 + 1, l))
        .filter(|(n, _)| (from..=to).contains(n))
        .map(|(n, l)| (n, l.replace('\t', "    ")))
        .collect()
}
