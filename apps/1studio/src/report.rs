//! The report of a BSL check (`check --report <file>`, edtconv's JSON) as the section «Kod tekshiruv» shows it.
//! Three groups (errors, warnings, style and hints) with counts that filter; three views of one filter: by rule,
//! by module and the findings themselves, grouped by module, in pages. The filter runs once per change
//! ([`Report::view`]) and off the window's thread for large reports: the check of a large configuration gives
//! 300 000+ findings.

use serde::Deserialize;
use std::collections::HashMap;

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
    /// The subsystems holding the file's object (indexes into `Raw::subsystems`); none in old reports.
    #[serde(default)]
    subsystems: Vec<u32>,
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
    /// Full names, `Продажи.Розница`; none in old reports and for a module or a plain folder.
    #[serde(default)]
    subsystems: Vec<String>,
}

/// How bad a finding is, from the worst (SonarQube's severity).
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

/// The three counters of the window: what must be fixed, what should be looked at, and style.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    /// `level: error`: errors, vulnerabilities and blockers (bsl-check's `Level::Error`).
    Error,
    /// Other critical and major findings.
    Warning,
    /// Minor and info: style, spelling, hints.
    Style,
}

impl Group {
    pub const ALL: [Group; 3] = [Group::Error, Group::Warning, Group::Style];

    pub fn of(level: &str, severity: Severity) -> Group {
        if level == "error" {
            Group::Error
        } else if severity <= Severity::Major {
            Group::Warning
        } else {
            Group::Style
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Group::Error => "error",
            Group::Warning => "warning",
            Group::Style => "style",
        }
    }
}

/// One finding; its file is `Report::files[file]`, its rule `Report::rules[rule]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub file: u32,
    pub rule: u32,
    pub severity: Severity,
    pub group: Group,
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
    /// The rule keys, in the order they were met; `rule_group[i]` is the group of rule `i` (of its first finding).
    pub rules: Vec<String>,
    pub rule_group: Vec<Group>,
    /// By file, then by line.
    pub findings: Vec<Finding>,
    /// The configuration's subsystems, full names (`Продажи`, `Продажи.Розница`); empty when the report has none.
    pub subsystems: Vec<String>,
    /// By file: the subsystems that hold its object directly.
    file_subs: Vec<Vec<u32>>,
    /// Lower-case `rule\nmessage` of each finding and the lower-case path of each file: what the search looks in.
    hay: Vec<String>,
    file_hay: Vec<String>,
}

/// Which findings to show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    /// By `Group as usize`; none on means all.
    pub groups: [bool; 3],
    /// One rule (`Report::rules` index).
    pub rule: Option<u32>,
    /// One module (`Report::files` index).
    pub module: Option<u32>,
    /// One subsystem (`Report::subsystems` index) with the subsystems under it.
    pub subsystem: Option<u32>,
    /// Words, all of which are in the rule, the module path or the message (any case).
    pub text: String,
}

impl Filter {
    pub fn on(&self, g: Group) -> bool {
        self.groups[g as usize]
    }

    /// Whether findings of the group pass: it is on, or none is.
    pub fn lets(&self, g: Group) -> bool {
        self.groups[g as usize] || self.groups == [false; 3]
    }

    pub fn toggle(&mut self, g: Group) {
        self.groups[g as usize] = !self.groups[g as usize];
    }

    /// The words of the search, lower-case.
    pub fn words(&self) -> Vec<String> {
        self.text.to_lowercase().split_whitespace().map(str::to_string).collect()
    }

    /// Anything narrowing the findings («Сбросить все» clears it).
    pub fn is_set(&self) -> bool {
        *self != Filter::default()
    }
}

/// A rule in the «by rule» table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RuleRow {
    pub rule: u32,
    pub findings: usize,
    pub modules: usize,
}

/// A module in the «by module» table: findings by group.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModuleRow {
    pub file: u32,
    pub by_group: [usize; 3],
}

impl ModuleRow {
    pub fn total(&self) -> usize {
        self.by_group.iter().sum()
    }
}

/// What one filter gives, in one pass over the findings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// The findings shown (indexes into `Report::findings`, ascending: by module, then line).
    pub rows: Vec<u32>,
    /// By `Group as usize`: the findings the other parts of the filter let through (what each counter adds).
    pub counts: [usize; 3],
    /// How many of `rows` each file has (by `Report::files` index).
    pub per_file: Vec<u32>,
    /// The modules among `rows`.
    pub modules: usize,
    /// Rules, most findings first (the rule part of the filter left out, so the table shows the others).
    pub by_rule: Vec<RuleRow>,
    /// Modules, most findings first (the module part of the filter left out).
    pub by_module: Vec<ModuleRow>,
}

impl View {
    /// The position in `rows` of a finding, if it is shown.
    pub fn position(&self, finding: usize) -> Option<usize> {
        self.rows.binary_search(&(finding as u32)).ok()
    }

    /// F8 / Shift+F8: the finding after (before) `current`, or the first (last) when nothing is chosen or the
    /// chosen one is not shown; at the end it stays.
    pub fn step(&self, current: Option<usize>, back: bool) -> Option<usize> {
        if self.rows.is_empty() {
            return None;
        }
        let pos = match current {
            None => {
                if back {
                    self.rows.len() - 1
                } else {
                    0
                }
            }
            Some(f) => match self.rows.binary_search(&(f as u32)) {
                Ok(p) if back => p.saturating_sub(1),
                Ok(p) => (p + 1).min(self.rows.len() - 1),
                // not shown: the next (previous) one that is
                Err(p) if back => p.saturating_sub(1),
                Err(p) => p.min(self.rows.len() - 1),
            },
        };
        Some(self.rows[pos] as usize)
    }
}

/// Rows on a page by default, and the choices.
pub const PAGE: usize = 200;
pub const PAGE_SIZES: [usize; 3] = [100, 200, 500];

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

    /// The page buttons: the first, the last, the current one with a neighbour on each side; `None` is «…».
    /// Pages from 0. `1 2 [3] 4 … 63`.
    pub fn buttons(self) -> Vec<Option<usize>> {
        let (n, c) = (self.number, self.count);
        if c <= 7 {
            return (0..c).map(Some).collect();
        }
        let (mut lo, mut hi) = (n.saturating_sub(1), (n + 1).min(c - 1));
        // near an end: five in a row, so the bar keeps its width
        if n < 4 {
            lo = 0;
            hi = 4;
        } else if n + 4 >= c {
            lo = c - 5;
            hi = c - 1;
        }
        let mut out = Vec::new();
        if lo > 0 {
            out.push(Some(0));
            if lo > 1 {
                out.push(None);
            }
        }
        out.extend((lo..=hi).map(Some));
        if hi < c - 1 {
            if hi < c - 2 {
                out.push(None);
            }
            out.push(Some(c - 1));
        }
        out
    }
}

impl Report {
    pub fn parse(json: &str) -> Result<Report, String> {
        let raw: Raw = serde_json::from_str(json).map_err(|e| format!("отчёт проверки не читается: {e}"))?;
        let mut files = Vec::with_capacity(raw.files.len());
        let mut findings = Vec::new();
        let mut hay = Vec::new();
        let mut rules: Vec<String> = Vec::new();
        let mut rule_group = Vec::new();
        let mut rule_ids: HashMap<String, u32> = HashMap::new();
        let mut file_subs = Vec::with_capacity(raw.files.len());
        for mut f in raw.files {
            let file = files.len() as u32;
            files.push(f.path);
            f.subsystems.retain(|&s| (s as usize) < raw.subsystems.len());
            file_subs.push(f.subsystems);
            f.issues.sort_by_key(|i| (i.line, i.column));
            for issue in f.issues {
                let severity = Severity::of(&issue.severity, &issue.level);
                let group = Group::of(&issue.level, severity);
                let rule = match rule_ids.get(&issue.rule) {
                    Some(&r) => r,
                    None => {
                        let r = rules.len() as u32;
                        rule_ids.insert(issue.rule.clone(), r);
                        rules.push(issue.rule.clone());
                        rule_group.push(group);
                        r
                    }
                };
                hay.push(format!("{}\n{}", issue.rule, issue.message).to_lowercase());
                findings.push(Finding { file, rule, severity, group, issue });
            }
        }
        let file_hay = files.iter().map(|p| p.to_lowercase()).collect();
        Ok(Report {
            input: raw.input,
            checked_files: raw.checked_files,
            errors: raw.totals.error,
            warnings: raw.totals.warning,
            files,
            rules,
            rule_group,
            findings,
            subsystems: raw.subsystems,
            file_subs,
            hay,
            file_hay,
        })
    }

    /// The subsystems a file's object is in directly (`Report::subsystems` indexes).
    pub fn file_subsystems(&self, file: u32) -> &[u32] {
        self.file_subs.get(file as usize).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The short name of a subsystem (`Розница`) and how deep it is (0 for a top one).
    pub fn subsystem_name(&self, s: u32) -> (&str, usize) {
        let full = self.subsystems.get(s as usize).map(String::as_str).unwrap_or("");
        (full.rsplit('.').next().unwrap_or(full), full.matches('.').count())
    }

    /// By file: whether its object is in subsystem `s` or one under it. Once per filter change, so the
    /// filter asks O(1) per finding.
    pub fn files_in_subsystem(&self, s: u32) -> Vec<bool> {
        let Some(name) = self.subsystems.get(s as usize) else { return vec![false; self.files.len()] };
        let prefix = format!("{name}.");
        let under: Vec<bool> = self.subsystems.iter().map(|n| n == name || n.starts_with(&prefix)).collect();
        self.file_subs.iter().map(|l| l.iter().any(|&t| under[t as usize])).collect()
    }

    /// The full path of a finding's module.
    pub fn path(&self, f: &Finding) -> &str {
        &self.files[f.file as usize]
    }

    /// The path of a file under the checked folder (`CommonModules/X/Ext/Module.bsl`).
    pub fn short(&self, file: u32) -> &str {
        let p = self.files[file as usize].as_str();
        p.strip_prefix(self.input.as_str()).unwrap_or(p).trim_start_matches(['/', '\\'])
    }

    pub fn short_path(&self, f: &Finding) -> &str {
        self.short(f.file)
    }

    pub fn rule(&self, f: &Finding) -> &str {
        &self.rules[f.rule as usize]
    }

    /// Findings by group in the whole report.
    pub fn totals(&self) -> [usize; 3] {
        let mut t = [0; 3];
        for f in &self.findings {
            t[f.group as usize] += 1;
        }
        t
    }

    /// One pass over the findings. Call when the filter changes, not every frame (12–60 ms on 300 000+
    /// findings, so the window runs it on another thread).
    pub fn view(&self, f: &Filter) -> View {
        let words = f.words();
        let mut v = View { per_file: vec![0; self.files.len()], ..View::default() };
        let mut rule_n = vec![0usize; self.rules.len()];
        let mut rule_m = vec![0usize; self.rules.len()];
        let mut rule_last = vec![u32::MAX; self.rules.len()];
        let mut mods = vec![[0usize; 3]; self.files.len()];
        let in_sub = f.subsystem.map(|s| self.files_in_subsystem(s));
        for (i, x) in self.findings.iter().enumerate() {
            if let Some(ok) = &in_sub
                && !ok[x.file as usize]
            {
                continue;
            }
            if !words.is_empty() {
                let (h, fh) = (&self.hay[i], &self.file_hay[x.file as usize]);
                if !words.iter().all(|w| h.contains(w.as_str()) || fh.contains(w.as_str())) {
                    continue;
                }
            }
            let (rule_ok, mod_ok, group_ok) =
                (f.rule.is_none_or(|r| r == x.rule), f.module.is_none_or(|m| m == x.file), f.lets(x.group));
            if rule_ok && mod_ok {
                v.counts[x.group as usize] += 1;
            }
            if !group_ok {
                continue;
            }
            if mod_ok {
                let r = x.rule as usize;
                rule_n[r] += 1;
                if rule_last[r] != x.file {
                    rule_last[r] = x.file;
                    rule_m[r] += 1;
                }
            }
            if rule_ok {
                mods[x.file as usize][x.group as usize] += 1;
            }
            if rule_ok && mod_ok {
                v.rows.push(i as u32);
                v.per_file[x.file as usize] += 1;
            }
        }
        v.modules = v.per_file.iter().filter(|&&n| n > 0).count();
        v.by_rule = (0..self.rules.len())
            .filter(|&r| rule_n[r] > 0)
            .map(|r| RuleRow { rule: r as u32, findings: rule_n[r], modules: rule_m[r] })
            .collect();
        v.by_rule.sort_by(|a, b| b.findings.cmp(&a.findings).then_with(|| self.rules[a.rule as usize].cmp(&self.rules[b.rule as usize])));
        v.by_module = mods
            .into_iter()
            .enumerate()
            .filter(|(_, g)| g.iter().any(|&n| n > 0))
            .map(|(file, by_group)| ModuleRow { file: file as u32, by_group })
            .collect();
        v.by_module.sort_by(|a, b| b.total().cmp(&a.total()).then(a.file.cmp(&b.file)));
        v
    }

    /// Rules by how many findings they gave, most first (ties by name).
    pub fn by_rule(&self) -> Vec<(String, usize)> {
        let v = self.view(&Filter::default());
        v.by_rule.iter().map(|r| (self.rules[r.rule as usize].clone(), r.findings)).collect()
    }

    /// The «by rule» table as JSON («Выгрузить в JSON»): key, name, group, findings, share, modules.
    pub fn rules_json(&self, v: &View, names: &HashMap<String, String>) -> String {
        let total = v.by_rule.iter().map(|r| r.findings).sum::<usize>().max(1);
        let rows: Vec<serde_json::Value> = v
            .by_rule
            .iter()
            .map(|r| {
                let key = &self.rules[r.rule as usize];
                serde_json::json!({
                    "rule": key,
                    "name": names.get(key).cloned().unwrap_or_default(),
                    "group": self.rule_group[r.rule as usize].key(),
                    "findings": r.findings,
                    "share": (r.findings as f64 * 1000.0 / total as f64).round() / 10.0,
                    "modules": r.modules,
                })
            })
            .collect();
        serde_json::to_string_pretty(&serde_json::json!({ "input": self.input, "rules": rows })).unwrap_or_default()
    }
}

/// The name of a module for people, from its path in an XML dump or an EDT project:
/// `Documents/Заказ/Forms/ФормаДокумента/Ext/Form/Module.bsl` → `Документ.Заказ · Форма ФормаДокумента`.
/// Anything else stays the path.
pub fn module_title(short: &str) -> String {
    const KINDS: &[(&str, &str)] = &[
        ("Catalogs", "Справочник"),
        ("Documents", "Документ"),
        ("CommonModules", "ОбщийМодуль"),
        ("CommonForms", "ОбщаяФорма"),
        ("CommonCommands", "ОбщаяКоманда"),
        ("DataProcessors", "Обработка"),
        ("Reports", "Отчет"),
        ("Enums", "Перечисление"),
        ("InformationRegisters", "РегистрСведений"),
        ("AccumulationRegisters", "РегистрНакопления"),
        ("AccountingRegisters", "РегистрБухгалтерии"),
        ("CalculationRegisters", "РегистрРасчета"),
        ("ChartsOfCharacteristicTypes", "ПланВидовХарактеристик"),
        ("ChartsOfAccounts", "ПланСчетов"),
        ("ChartsOfCalculationTypes", "ПланВидовРасчета"),
        ("ExchangePlans", "ПланОбмена"),
        ("BusinessProcesses", "БизнесПроцесс"),
        ("Tasks", "Задача"),
        ("DocumentJournals", "ЖурналДокументов"),
        ("Constants", "Константа"),
        ("SettingsStorages", "ХранилищеНастроек"),
        ("FilterCriteria", "КритерийОтбора"),
        ("WebServices", "WebСервис"),
        ("HTTPServices", "HTTPСервис"),
        ("CommandGroups", "ГруппаКоманд"),
    ];
    const MODULES: &[(&str, &str)] = &[
        ("ObjectModule.bsl", "МодульОбъекта"),
        ("ManagerModule.bsl", "МодульМенеджера"),
        ("RecordSetModule.bsl", "МодульНабораЗаписей"),
        ("ValueManagerModule.bsl", "МодульМенеджераЗначения"),
        ("CommandModule.bsl", "МодульКоманды"),
    ];
    let parts: Vec<&str> = short.split(['/', '\\']).filter(|s| !s.is_empty()).collect();
    let Some(start) = parts.iter().position(|p| KINDS.iter().any(|(k, _)| k == p)) else {
        return short.to_string();
    };
    let rest = &parts[start..];
    if rest.len() < 3 {
        return short.to_string();
    }
    let kind = KINDS.iter().find(|(k, _)| *k == rest[0]).map(|(_, r)| *r).unwrap_or(rest[0]);
    let object = format!("{kind}.{}", rest[1]);
    let file = *rest.last().unwrap_or(&"");
    if rest[0] == "CommonModules" {
        return object;
    }
    // a form: Forms/<name>/…/Module.bsl; a command: Commands/<name>/…
    let part = match rest.get(2).copied() {
        _ if rest[0] == "CommonForms" => "МодульФормы".to_string(),
        Some("Forms") if rest.len() > 4 => format!("Форма {}", rest[3]),
        Some("Commands") if rest.len() > 4 => format!("Команда {}", rest[3]),
        _ => MODULES.iter().find(|(m, _)| *m == file).map(|(_, r)| r.to_string()).unwrap_or_else(|| file.to_string()),
    };
    format!("{object} · {part}")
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
