//! The report of a BSL check (`check --report <file>`, edtconv's JSON) as the section «Kod tekshiruv» shows it:
//! one finding per row, filtered by severity and a search (rule, module, text), counted by severity, in pages
//! of [`PAGE`] rows. The filter runs once per change ([`Report::view`]), never per frame: the check of a large
//! configuration gives 300 000+ findings.

use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub rule: String,
    /// `error` or `warning`.
    pub level: String,
    /// `BLOCKER`, `CRITICAL`, `MAJOR`, `MINOR` or `INFO` (SonarQube's); empty in old reports.
    #[serde(default)]
    pub severity: String,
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

/// How bad a finding is, from the worst; the order of the filter buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Blocker,
    Critical,
    Major,
    Minor,
    Info,
}

impl Severity {
    pub const ALL: [Severity; 5] = [Severity::Blocker, Severity::Critical, Severity::Major, Severity::Minor, Severity::Info];

    /// By the report's `severity`; a report without it (an older version): errors are blockers, the rest major.
    pub fn of(severity: &str, level: &str) -> Severity {
        match severity {
            "BLOCKER" => Severity::Blocker,
            "CRITICAL" => Severity::Critical,
            "MAJOR" => Severity::Major,
            "MINOR" => Severity::Minor,
            "INFO" => Severity::Info,
            _ if level == "error" => Severity::Blocker,
            _ => Severity::Major,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Severity::Blocker => "BLOCKER",
            Severity::Critical => "CRITICAL",
            Severity::Major => "MAJOR",
            Severity::Minor => "MINOR",
            Severity::Info => "INFO",
        }
    }
}

/// One finding; its file is `Report::files[file]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub file: u32,
    pub severity: Severity,
    pub issue: Issue,
}

impl Finding {
    pub fn is_error(&self) -> bool {
        self.issue.level == "error"
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub input: String,
    pub checked_files: usize,
    pub errors: usize,
    pub warnings: usize,
    /// The files with findings, full paths, in the order of the report.
    pub files: Vec<String>,
    pub findings: Vec<Finding>,
    /// Lower-case `rule\nmessage` of each finding and the lower-case path of each file: what the search looks in.
    hay: Vec<String>,
    file_hay: Vec<String>,
}

/// Which findings to show: the severities that are on and the words of the search.
#[derive(Clone, Debug, PartialEq)]
pub struct Filter {
    /// By `Severity as usize`.
    pub show: [bool; 5],
    /// Words, all of which are in the rule, the module path or the message (any case).
    pub text: String,
}

impl Default for Filter {
    /// Blockers and critical findings only: what must be fixed first.
    fn default() -> Filter {
        Filter { show: [true, true, false, false, false], text: String::new() }
    }
}

impl Filter {
    pub fn on(&self, s: Severity) -> bool {
        self.show[s as usize]
    }

    pub fn set(&mut self, s: Severity, on: bool) {
        self.show[s as usize] = on;
    }

    /// The words of the search, lower-case.
    pub fn words(&self) -> Vec<String> {
        self.text.to_lowercase().split_whitespace().map(str::to_string).collect()
    }
}

/// The findings the filter lets through, and how many of each severity match the search (what each
/// severity button would add).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// Indexes into `Report::findings`, in the order of the report.
    pub rows: Vec<u32>,
    /// By `Severity as usize`.
    pub counts: [usize; 5],
}

/// Rows on a page.
pub const PAGE: usize = 200;

/// The page `number` (from 0) of `total` rows, `size` a page; the number is clamped to the pages there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    pub number: usize,
    pub count: usize,
    /// The rows of the page: `from..to`.
    pub from: usize,
    pub to: usize,
}

impl Page {
    pub fn of(total: usize, number: usize, size: usize) -> Page {
        let size = size.max(1);
        let count = total.div_ceil(size).max(1);
        let number = number.min(count - 1);
        let from = (number * size).min(total);
        Page { number, count, from, to: (from + size).min(total) }
    }

    pub fn prev(self) -> usize {
        self.number.saturating_sub(1)
    }

    pub fn next(self) -> usize {
        (self.number + 1).min(self.count - 1)
    }

    pub fn last(self) -> usize {
        self.count - 1
    }

    /// «Shown 1–200 of 2 570»: the numbers for the user (from 1); `(0, 0)` when there are no rows.
    pub fn shown(self) -> (usize, usize) {
        if self.from == self.to { (0, 0) } else { (self.from + 1, self.to) }
    }
}

impl Report {
    pub fn parse(json: &str) -> Result<Report, String> {
        let raw: Raw = serde_json::from_str(json).map_err(|e| format!("отчёт проверки не читается: {e}"))?;
        let mut files = Vec::with_capacity(raw.files.len());
        let mut findings = Vec::new();
        let mut hay = Vec::new();
        for f in raw.files {
            let file = files.len() as u32;
            files.push(f.path);
            for issue in f.issues {
                hay.push(format!("{}\n{}", issue.rule, issue.message).to_lowercase());
                findings.push(Finding { file, severity: Severity::of(&issue.severity, &issue.level), issue });
            }
        }
        let file_hay = files.iter().map(|p| p.to_lowercase()).collect();
        Ok(Report {
            input: raw.input,
            checked_files: raw.checked_files,
            errors: raw.totals.error,
            warnings: raw.totals.warning,
            files,
            findings,
            hay,
            file_hay,
        })
    }

    /// The full path of a finding's module.
    pub fn path(&self, f: &Finding) -> &str {
        &self.files[f.file as usize]
    }

    /// The path under the checked folder (`CommonModules/X/Ext/Module.bsl`).
    pub fn short_path(&self, f: &Finding) -> &str {
        let p = self.path(f);
        p.strip_prefix(self.input.as_str()).unwrap_or(p).trim_start_matches(['/', '\\'])
    }

    /// One pass over the findings: the search narrows, the severity buttons pick. Call when the filter changes,
    /// not every frame.
    pub fn view(&self, f: &Filter) -> View {
        let words = f.words();
        let mut v = View::default();
        for (i, x) in self.findings.iter().enumerate() {
            if !words.is_empty() {
                let (h, fh) = (&self.hay[i], &self.file_hay[x.file as usize]);
                if !words.iter().all(|w| h.contains(w.as_str()) || fh.contains(w.as_str())) {
                    continue;
                }
            }
            v.counts[x.severity as usize] += 1;
            if f.on(x.severity) {
                v.rows.push(i as u32);
            }
        }
        v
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
