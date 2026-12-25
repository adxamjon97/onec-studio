//! «Редактор»: the workspace, as in 1C:EDT — a folder whose projects are edited as sources and built into
//! .cf/.cfe/.epf/.erf by our converter (no 1C, no Java). Logic only, without the window (tested).
//!
//! A project is a folder of the workspace (or a source set of its `v8project.yaml`):
//! - an XML dump of the Configurator: `Configuration.xml` (configuration or extension) or `<Name>.xml` with
//!   `<ExternalDataProcessor>` / `<ExternalReport>` (external processor or report);
//! - a 1C:EDT project: `DT-INF/PROJECT.PMF` with `src/Configuration` or `src/ExternalDataProcessors|ExternalReports`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Configuration,
    Extension,
    Processor,
    Report,
}

impl Kind {
    /// The extension of the built file.
    pub fn ext(self) -> &'static str {
        match self {
            Kind::Configuration => "cf",
            Kind::Extension => "cfe",
            Kind::Processor => "epf",
            Kind::Report => "erf",
        }
    }

    /// The kind of a binary file by its extension.
    pub fn of_ext(ext: &str) -> Option<Kind> {
        match ext.to_lowercase().as_str() {
            "cf" => Some(Kind::Configuration),
            "cfe" => Some(Kind::Extension),
            "epf" => Some(Kind::Processor),
            "erf" => Some(Kind::Report),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// An XML dump of the Configurator.
    Xml,
    /// A 1C:EDT project.
    Edt,
}

impl Format {
    pub fn word(self) -> &'static str {
        match self {
            Format::Xml => "xml",
            Format::Edt => "edt",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub name: String,
    pub root: PathBuf,
    pub kind: Kind,
    pub format: Format,
    /// The configuration an extension is for (EDT: `Base-Project` of PROJECT.PMF), when known.
    pub base: Option<String>,
    /// The platform of the sources (8.3.25…), when known.
    pub platform: Option<String>,
}

impl Project {
    /// The direction of the converter that builds the project (`xml2epf`, `edt2cfe`…).
    pub fn conversion(&self) -> String {
        format!("{}2{}", self.format.word(), self.kind.ext())
    }

    /// Where a build goes: `<workspace>/build/<project folder>/<name>.<ext>` (two projects may share a name).
    pub fn output(&self, workspace: &Path) -> PathBuf {
        let folder = self.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| self.name.clone());
        workspace.join("build").join(folder).join(format!("{}.{}", self.name, self.kind.ext()))
    }

    /// The arguments of `1C_Studio convert` for the build (the platform of the sources is kept).
    pub fn build_args(&self, workspace: &Path) -> Vec<String> {
        let mut a = vec![
            "convert".to_string(),
            self.conversion(),
            self.root.display().to_string(),
            self.output(workspace).display().to_string(),
        ];
        if let (Format::Edt, Some(b)) = (self.format, &self.base) {
            a.extend(["--base-project".to_string(), b.clone()]);
        }
        a
    }

    /// The modules of the project (.bsl), in the order of the tree.
    pub fn modules(&self) -> Vec<Module> {
        let mut files = Vec::new();
        walk(&self.root, &mut files);
        let mut out: Vec<Module> = files.into_iter().filter_map(|p| Module::of(self, p)).collect();
        out.sort_by(|a, b| (class_rank(&a.class), &a.class, &a.object, a.rank, &a.part).cmp(&(class_rank(&b.class), &b.class, &b.object, b.rank, &b.part)));
        out
    }
}

/// The .bsl files under `dir` (hidden folders and `build` left out).
fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.starts_with('.') {
            continue;
        }
        if p.is_dir() {
            walk(&p, out);
        } else if name.to_lowercase().ends_with(".bsl") {
            out.push(p);
        }
    }
}

/// Configuration first, then common modules, then the rest by name.
fn class_rank(class: &str) -> u8 {
    match class {
        "Configuration" => 0,
        "CommonModules" => 1,
        _ => 2,
    }
}

/// One module of a project: where it is in the tree (class › object › part) and its file.
#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    pub path: PathBuf,
    /// The folder of the class: `Catalogs`, `CommonModules`, `Configuration`, `ExternalDataProcessors`…
    pub class: String,
    /// The object (empty for the modules of the configuration itself).
    pub object: String,
    /// The module inside the object: `ObjectModule`, `Form:Форма`, `Command:Печать`…
    pub part: String,
    rank: u8,
}

impl Module {
    pub fn of(p: &Project, path: PathBuf) -> Option<Module> {
        let rel = path.strip_prefix(&p.root).ok()?;
        let mut c: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        if p.format == Format::Edt {
            if c.first().map(String::as_str) != Some("src") {
                return None;
            }
            c.remove(0);
        }
        // the folders the Configurator adds around a module
        c.retain(|x| x != "Ext" && x != "Form");
        let file = c.pop()?;
        let stem = file.strip_suffix(".bsl").or_else(|| file.strip_suffix(".BSL"))?.to_string();
        // the modules of the configuration itself: Ext/SessionModule.bsl (XML), src/Configuration/SessionModule.bsl (EDT)
        if c.is_empty() || (c.len() == 1 && c[0] == "Configuration") {
            if !matches!(p.kind, Kind::Configuration | Kind::Extension) {
                return None;
            }
            return Some(Module { path, class: "Configuration".into(), object: String::new(), part: stem, rank: 0 });
        }
        // an external processor dumped by the Configurator: <Name>/Ext/ObjectModule.bsl
        if p.format == Format::Xml && matches!(p.kind, Kind::Processor | Kind::Report) {
            let class = if p.kind == Kind::Processor { "ExternalDataProcessors" } else { "ExternalReports" };
            c.insert(0, class.into());
        }
        if c.len() < 2 {
            return None;
        }
        let class = c[0].clone();
        let object = c[1].clone();
        let (part, rank) = match &c[2..] {
            [] => (stem.clone(), if stem == "ObjectModule" || stem == "Module" { 0 } else { 1 }),
            [f, name] if f == "Forms" => (format!("Form:{name}"), 3),
            [f, name] if f == "Commands" => (format!("Command:{name}"), 4),
            rest => (format!("{}/{stem}", rest.join("/")), 5),
        };
        Some(Module { path, class, object, part, rank })
    }

    /// The form or command name of `Form:Имя` / `Command:Имя`.
    pub fn part_name(&self) -> Option<(&str, &str)> {
        self.part.split_once(':')
    }
}

/// The modules grouped as the tree shows them: class → object → indexes into `mods`.
pub fn tree(mods: &[Module]) -> Vec<(String, Vec<(String, Vec<usize>)>)> {
    let mut out: Vec<(String, Vec<(String, Vec<usize>)>)> = Vec::new();
    for (i, m) in mods.iter().enumerate() {
        if out.last().is_none_or(|(c, _)| *c != m.class) {
            out.push((m.class.clone(), Vec::new()));
        }
        let objs = &mut out.last_mut().unwrap().1;
        if objs.last().is_none_or(|(o, _)| *o != m.object) {
            objs.push((m.object.clone(), Vec::new()));
        }
        objs.last_mut().unwrap().1.push(i);
    }
    out
}

fn head(path: &Path, n: usize) -> String {
    std::fs::read(path).map(|b| String::from_utf8_lossy(&b[..b.len().min(n)]).into_owned()).unwrap_or_default()
}

fn xml_platform(text: &str) -> Option<String> {
    let v = text.split("<MetaDataObject").nth(1)?.split('>').next()?;
    let ver = v.split("version=\"").nth(1)?.split('"').next()?;
    Some(
        match ver {
            "2.18" => "8.3.25",
            "2.20" => "8.3.27",
            "2.21" => "8.5.1",
            "2.22" => "8.5.4",
            other => return Some(format!("XML {other}")),
        }
        .to_string(),
    )
}

/// The value of `<Tag>…</Tag>` in `text`, first one.
fn tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let rest = text.split(&open).nth(1)?;
    rest.split(&format!("</{name}>")).next().map(str::trim)
}

/// The project in `dir`, if it is one.
pub fn detect(dir: &Path) -> Option<Project> {
    let folder_name = dir.file_name()?.to_string_lossy().into_owned();
    // a 1C:EDT project
    let pmf = dir.join("DT-INF/PROJECT.PMF");
    if pmf.is_file() {
        let t = std::fs::read_to_string(&pmf).unwrap_or_default();
        let field = |k: &str| t.lines().find_map(|l| l.strip_prefix(k).map(|v| v.trim().to_string())).filter(|v| !v.is_empty());
        let platform = field("Runtime-Version:");
        let base = field("Base-Project:");
        let src = dir.join("src");
        let (kind, name) = if src.join("Configuration").is_dir() {
            let mdo = head(&src.join("Configuration/Configuration.mdo"), 64 * 1024);
            let ext = base.is_some() || mdo.contains("<configurationExtensionPurpose>") || mdo.contains("<objectBelonging>");
            (if ext { Kind::Extension } else { Kind::Configuration }, folder_name.clone())
        } else if let Some(n) = first_dir(&src.join("ExternalDataProcessors")) {
            (Kind::Processor, n)
        } else if let Some(n) = first_dir(&src.join("ExternalReports")) {
            (Kind::Report, n)
        } else {
            return None;
        };
        let name = if matches!(kind, Kind::Processor | Kind::Report) { name } else { folder_name };
        return Some(Project { name, root: dir.to_path_buf(), kind, format: Format::Edt, base, platform });
    }
    // an XML dump of a configuration or an extension
    let cfg = dir.join("Configuration.xml");
    if cfg.is_file() {
        let t = head(&cfg, 256 * 1024);
        let kind = if t.contains("<ConfigurationExtensionPurpose>") || t.contains("<ObjectBelonging>Adopted") {
            Kind::Extension
        } else {
            Kind::Configuration
        };
        let name = tag(t.split("<Properties>").nth(1).unwrap_or(""), "Name").map(str::to_string).unwrap_or(folder_name);
        return Some(Project { name, root: dir.to_path_buf(), kind, format: Format::Xml, base: None, platform: xml_platform(&t) });
    }
    // an XML dump of an external processor or report: <Name>.xml next to the folder <Name>
    let mut xmls: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "xml")).collect();
    xmls.sort();
    for p in xmls {
        let t = head(&p, 16 * 1024);
        let kind = if t.contains("<ExternalDataProcessor") {
            Kind::Processor
        } else if t.contains("<ExternalReport") {
            Kind::Report
        } else {
            continue;
        };
        let name = p.file_stem()?.to_string_lossy().into_owned();
        return Some(Project { name, root: dir.to_path_buf(), kind, format: Format::Xml, base: None, platform: xml_platform(&t) });
    }
    None
}

fn first_dir(dir: &Path) -> Option<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).ok()?.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v.into_iter().next()
}

/// The source sets of a `v8project.yaml` (v8-runner): their folders, relative to the file.
pub fn source_sets(yaml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_sets = false;
    for line in yaml.lines() {
        let code = line.split('#').next().unwrap_or("");
        if code.trim().is_empty() {
            continue;
        }
        if !code.starts_with(' ') && !code.starts_with('-') {
            in_sets = code.trim_end().trim_end_matches(':') == "source-set";
            continue;
        }
        if in_sets {
            let t = code.trim().trim_start_matches("- ").trim();
            if let Some(v) = t.strip_prefix("path:") {
                out.push(v.trim().trim_matches(['"', '\'']).to_string());
            }
        }
    }
    out
}

/// The projects of a workspace: its folders (and the source sets of `v8project.yaml` files), by name.
pub fn scan(workspace: &Path) -> Vec<Project> {
    let mut out: Vec<Project> = Vec::new();
    let add = |p: Project, out: &mut Vec<Project>| {
        if !out.iter().any(|x| x.root == p.root) {
            out.push(p);
        }
    };
    if let Some(p) = detect(workspace) {
        add(p, &mut out);
    }
    let Ok(rd) = std::fs::read_dir(workspace) else { return out };
    let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    for d in dirs {
        let name = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.starts_with('.') || name == "build" {
            continue;
        }
        if let Ok(y) = std::fs::read_to_string(d.join("v8project.yaml")) {
            for s in source_sets(&y) {
                if let Some(p) = detect(&d.join(&s).components().collect::<PathBuf>()) {
                    add(p, &mut out);
                }
            }
        }
        if let Some(p) = detect(&d) {
            add(p, &mut out);
        }
    }
    out.sort_by(|a, b| (a.kind, a.name.to_lowercase()).cmp(&(b.kind, b.name.to_lowercase())));
    out
}

/// A free folder for a new project `name` in the workspace: `name`, `name-2`, `name-3`…
pub fn free_dir(workspace: &Path, name: &str) -> PathBuf {
    let base = workspace.join(name);
    if !base.exists() {
        return base;
    }
    (2..).map(|n| workspace.join(format!("{name}-{n}"))).find(|p| !p.exists()).unwrap()
}

/// «Создать проект из файла»: the direction of the converter and the folder for a .cf/.cfe/.epf/.erf.
pub fn import_plan(file: &Path, workspace: &Path) -> Option<(String, PathBuf)> {
    let ext = file.extension()?.to_string_lossy().to_lowercase();
    Kind::of_ext(&ext)?;
    let stem = file.file_stem()?.to_string_lossy().into_owned();
    Some((format!("{ext}2xml"), free_dir(workspace, &stem)))
}

/// The text of a module as it is in the file: the BOM and the line ends are kept for saving.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Text {
    /// With `\n` line ends, no BOM.
    pub text: String,
    pub bom: bool,
    pub crlf: bool,
}

impl Text {
    pub fn parse(bytes: &[u8]) -> Text {
        let s = String::from_utf8_lossy(bytes);
        let bom = s.starts_with('\u{feff}');
        let s = s.trim_start_matches('\u{feff}');
        let crlf = s.contains("\r\n");
        Text { text: s.replace("\r\n", "\n"), bom, crlf }
    }

    pub fn read(path: &Path) -> std::io::Result<Text> {
        Ok(Text::parse(&std::fs::read(path)?))
    }

    /// The bytes to write: the text with the BOM and line ends it was read with.
    pub fn bytes(&self, text: &str) -> Vec<u8> {
        let body = if self.crlf { text.replace("\r\n", "\n").replace('\n', "\r\n") } else { text.to_string() };
        let mut out = Vec::with_capacity(body.len() + 3);
        if self.bom {
            out.extend_from_slice("\u{feff}".as_bytes());
        }
        out.extend_from_slice(body.as_bytes());
        out
    }

    /// Writes `text` through a temporary file next to `path`, so a crash never leaves half a module.
    pub fn write(&self, path: &Path, text: &str) -> std::io::Result<()> {
        let tmp = path.with_extension("bsl.tmp");
        std::fs::write(&tmp, self.bytes(text))?;
        std::fs::rename(tmp, path)
    }
}

/// The places of `needle` in `text` (byte ranges); `case`: match the case. 1C code is mostly Cyrillic, so
/// the case is folded per character (the same length in bytes is not assumed).
pub fn find_all(text: &str, needle: &str, case: bool) -> Vec<std::ops::Range<usize>> {
    if needle.is_empty() {
        return vec![];
    }
    let mut out = Vec::new();
    if case {
        let mut from = 0;
        while let Some(i) = text[from..].find(needle) {
            out.push(from + i..from + i + needle.len());
            from += i + needle.len();
        }
        return out;
    }
    let fold = |c: char| c.to_lowercase().next().unwrap_or(c);
    let n: Vec<char> = needle.chars().map(fold).collect();
    let idx: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i + n.len() <= idx.len() {
        if (0..n.len()).all(|k| fold(idx[i + k].1) == n[k]) {
            let end = idx.get(i + n.len()).map(|x| x.0).unwrap_or(text.len());
            out.push(idx[i].0..end);
            i += n.len();
        } else {
            i += 1;
        }
    }
    out
}

/// Replaces every `needle` in `text`; returns the new text and how many were replaced.
pub fn replace_all(text: &str, needle: &str, with: &str, case: bool) -> (String, usize) {
    let hits = find_all(text, needle, case);
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for r in &hits {
        out.push_str(&text[at..r.start]);
        out.push_str(with);
        at = r.end;
    }
    out.push_str(&text[at..]);
    (out, hits.len())
}

/// The line (from 1) and column (from 1, in characters) of a byte offset.
pub fn line_col(text: &str, at: usize) -> (usize, usize) {
    let at = at.min(text.len());
    let before = &text[..at];
    let line = before.matches('\n').count() + 1;
    let col = before.rsplit('\n').next().map(|l| l.chars().count()).unwrap_or(0) + 1;
    (line, col)
}

/// The byte offset of the start of `line` (from 1).
pub fn line_start(text: &str, line: usize) -> usize {
    if line <= 1 {
        return 0;
    }
    text.match_indices('\n').nth(line - 2).map(|(i, _)| i + 1).unwrap_or(text.len())
}

/// The procedures and functions of a module: (line from 1, name, export).
pub fn outline(text: &str) -> Vec<(usize, String, bool)> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let t = line.trim_start();
        let low = t.to_lowercase();
        let rest = ["процедура ", "функция ", "procedure ", "function "].iter().find_map(|k| low.starts_with(k).then(|| &t[k.len()..]));
        if let Some(rest) = rest {
            let name = rest.split('(').next().unwrap_or("").trim().to_string();
            if !name.is_empty() {
                let after = rest.split(')').nth(1).unwrap_or("").to_lowercase();
                out.push((n + 1, name, after.contains("экспорт") || after.contains("export")));
            }
        }
    }
    out
}

/// Blocks that can fold: first line → last line (from 0), procedures, functions, regions, ifs, loops, tries.
pub fn foldable(text: &str) -> std::collections::HashMap<usize, usize> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut m = std::collections::HashMap::new();
    for b in onec_1cd::bsl::blocks(&lines) {
        if b.end > b.start {
            let e = m.entry(b.start).or_insert(b.end);
            *e = (*e).max(b.end);
        }
    }
    m
}

/// The procedures and functions (their first lines), to fold them all.
pub fn methods(text: &str) -> std::collections::BTreeSet<usize> {
    let lines: Vec<&str> = text.split('\n').collect();
    onec_1cd::bsl::blocks(&lines)
        .into_iter()
        .filter(|b| matches!(b.kind, onec_1cd::bsl::BlockKind::Procedure | onec_1cd::bsl::BlockKind::Function) && b.end > b.start)
        .map(|b| b.start)
        .collect()
}

/// The text with folded blocks left out (a folded block keeps its first line), as the editor shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub text: String,
    /// The line of the whole text (from 0) of each line shown.
    pub lines: Vec<usize>,
    /// Byte offsets where each shown line starts: in the view and in the whole text.
    starts: Vec<(usize, usize)>,
    /// The shown lines that hide a block after them.
    pub folded: std::collections::BTreeSet<usize>,
}

impl View {
    pub fn new(text: &str, folds: &std::collections::BTreeSet<usize>, foldable: &std::collections::HashMap<usize, usize>) -> View {
        let mut v = View::default();
        let mut full = 0;
        let mut k = 0;
        let all: Vec<&str> = text.split('\n').collect();
        let mut offs = Vec::with_capacity(all.len());
        for l in &all {
            offs.push(full);
            full += l.len() + 1;
        }
        while k < all.len() {
            if !v.lines.is_empty() {
                v.text.push('\n');
            }
            v.starts.push((v.text.len(), offs[k]));
            v.lines.push(k);
            v.text.push_str(all[k]);
            match foldable.get(&k) {
                Some(&e) if folds.contains(&k) => {
                    v.folded.insert(v.lines.len() - 1);
                    k = e + 1;
                }
                _ => k += 1,
            }
        }
        v
    }

    /// A byte offset in the view → in the whole text. The end of a folded line stays before what it hides.
    pub fn to_full(&self, at: usize) -> usize {
        let k = self.starts.partition_point(|s| s.0 <= at).saturating_sub(1);
        let (v, f) = self.starts[k];
        f + (at - v)
    }

    /// A byte offset in the whole text → in the view; None when it is hidden in a folded block.
    pub fn to_view(&self, full: &str, at: usize) -> Option<usize> {
        let k = self.starts.partition_point(|s| s.1 <= at).saturating_sub(1);
        let (v, f) = self.starts[k];
        let line_end = full[f..].find('\n').map_or(full.len(), |e| f + e);
        (at <= line_end).then_some(v + (at - f))
    }
}

/// What an edit of the view does to the whole text.
#[derive(Debug, PartialEq)]
pub enum ViewEdit {
    /// The new whole text; the line (from 0) the edit starts on and how many lines it added (or removed).
    Text(String, usize, isize),
    /// Joining a line with a folded block: the block is to unfold (its first line, from 0), the text stays.
    Unfold(usize),
}

/// Carries an edit of the shown text `new` (it was `v.text`) over to the whole text `full`.
pub fn apply_view(full: &str, v: &View, new: &str) -> ViewEdit {
    let old = v.text.as_str();
    let mut p = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
    while !old.is_char_boundary(p) || !new.is_char_boundary(p) {
        p -= 1;
    }
    let max_s = old.len().min(new.len()) - p;
    let mut s = old.bytes().rev().zip(new.bytes().rev()).take(max_s).take_while(|(a, b)| a == b).count();
    while !old.is_char_boundary(old.len() - s) || !new.is_char_boundary(new.len() - s) {
        s -= 1;
    }
    let (a, b) = (v.to_full(p), v.to_full(old.len() - s));
    let removed = &full[a..b];
    let inserted = &new[p..new.len() - s];
    let shown_removed = &old[p..old.len() - s];
    let line = full[..a].matches('\n').count();
    // only a line break removed, and with it a hidden block: unfold instead of losing what is hidden
    if removed.len() > shown_removed.len() && shown_removed.trim_matches(|c| c == '\r' || c == '\n').is_empty() && inserted.is_empty() {
        let k = v.lines.iter().rposition(|&l| l <= line).unwrap_or(0);
        return ViewEdit::Unfold(v.lines[k]);
    }
    let delta = inserted.matches('\n').count() as isize - removed.matches('\n').count() as isize;
    let mut t = String::with_capacity(full.len() + inserted.len());
    t.push_str(&full[..a]);
    t.push_str(inserted);
    t.push_str(&full[b..]);
    ViewEdit::Text(t, line, delta)
}

/// The folds after an edit on `line` that added `delta` lines: later ones move, ones in removed lines go.
pub fn shift_folds(folds: &std::collections::BTreeSet<usize>, line: usize, delta: isize) -> std::collections::BTreeSet<usize> {
    folds
        .iter()
        .filter_map(|&f| {
            if f <= line {
                Some(f)
            } else if delta < 0 && f <= line + (-delta) as usize {
                None
            } else {
                Some((f as isize + delta) as usize)
            }
        })
        .collect()
}

/// Several modules open at once: their order of tabs.
pub struct Tabs<T> {
    pub items: Vec<T>,
    pub active: usize,
}

impl<T> Default for Tabs<T> {
    fn default() -> Self {
        Tabs { items: Vec::new(), active: 0 }
    }
}

impl<T> Tabs<T> {
    pub fn get(&self) -> Option<&T> {
        self.items.get(self.active)
    }

    pub fn get_mut(&mut self) -> Option<&mut T> {
        self.items.get_mut(self.active)
    }

    /// Opens `item` (or shows it if `same` finds it open).
    pub fn open(&mut self, item: T, same: impl Fn(&T) -> bool) {
        if let Some(i) = self.items.iter().position(same) {
            self.active = i;
        } else {
            self.items.push(item);
            self.active = self.items.len() - 1;
        }
    }

    pub fn close(&mut self, i: usize) -> Option<T> {
        if i >= self.items.len() {
            return None;
        }
        let t = self.items.remove(i);
        if self.active > i || self.active >= self.items.len() {
            self.active = self.active.saturating_sub(1);
        }
        Some(t)
    }
}

/// The counts of a project for the tree: modules per class.
pub fn class_counts(mods: &[Module]) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    for x in mods {
        *m.entry(x.class.clone()).or_insert(0) += 1;
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn put(p: &Path, text: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    const CFG: &str = r#"<?xml version="1.0"?><MetaDataObject xmlns="x" version="2.18"><Configuration uuid="1"><Properties><Name>Учёт</Name></Properties></Configuration></MetaDataObject>"#;
    const EXT: &str = r#"<?xml version="1.0"?><MetaDataObject version="2.20"><Configuration><Properties><ObjectBelonging>Adopted</ObjectBelonging><Name>ExtA</Name><ConfigurationExtensionPurpose>Customization</ConfigurationExtensionPurpose></Properties></Configuration></MetaDataObject>"#;
    const EPF: &str = r#"<?xml version="1.0"?><MetaDataObject version="2.18"><ExternalDataProcessor uuid="2"><Properties><Name>Склад</Name></Properties></ExternalDataProcessor></MetaDataObject>"#;

    fn workspace() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        let w = t.path();
        put(&w.join("uchet/Configuration.xml"), CFG);
        put(&w.join("uchet/Ext/SessionModule.bsl"), "\u{feff}// сеанс\r\n");
        put(&w.join("uchet/CommonModules/Общий/Ext/Module.bsl"), "Процедура А() Экспорт\nКонецПроцедуры\n");
        put(&w.join("uchet/Catalogs/Товары/Ext/ObjectModule.bsl"), "");
        put(&w.join("uchet/Catalogs/Товары/Ext/ManagerModule.bsl"), "");
        put(&w.join("uchet/Catalogs/Товары/Forms/ФормаЭлемента/Ext/Form/Module.bsl"), "");
        put(&w.join("uchet/Catalogs/Товары/Commands/Печать/Ext/CommandModule.bsl"), "");
        put(&w.join("exta/Configuration.xml"), EXT);
        put(&w.join("sklad/Склад.xml"), EPF);
        put(&w.join("sklad/Склад/Ext/ObjectModule.bsl"), "");
        put(&w.join("sklad/Склад/Forms/Форма/Ext/Form/Module.bsl"), "");
        put(&w.join("tool/DT-INF/PROJECT.PMF"), "Manifest-Version: 1.0\nRuntime-Version: 8.3.27\n");
        put(&w.join("tool/src/ExternalReports/Отчёт/ObjectModule.bsl"), "");
        put(&w.join("tool/src/ExternalReports/Отчёт/Forms/Форма/Module.bsl"), "");
        put(&w.join("edtext/DT-INF/PROJECT.PMF"), "Runtime-Version: 8.3.25\nBase-Project: Учёт\n");
        put(&w.join("edtext/src/Configuration/Configuration.mdo"), "<mdclass:Configuration/>");
        put(&w.join("edtext/src/Configuration/ManagedApplicationModule.bsl"), "");
        put(&w.join("build/old.cf"), "");
        put(&w.join("notes/readme.txt"), "");
        t
    }

    #[test]
    fn finds_every_kind_of_project() {
        let t = workspace();
        let ps = scan(t.path());
        let got: Vec<(&str, Kind, Format, Option<&str>)> = ps.iter().map(|p| (p.name.as_str(), p.kind, p.format, p.platform.as_deref())).collect();
        assert_eq!(
            got,
            [
                ("Учёт", Kind::Configuration, Format::Xml, Some("8.3.25")),
                ("edtext", Kind::Extension, Format::Edt, Some("8.3.25")),
                ("ExtA", Kind::Extension, Format::Xml, Some("8.3.27")),
                ("Склад", Kind::Processor, Format::Xml, Some("8.3.25")),
                ("Отчёт", Kind::Report, Format::Edt, Some("8.3.27")),
            ]
        );
        assert_eq!(ps[1].base.as_deref(), Some("Учёт"));
    }

    #[test]
    fn builds_with_the_right_direction() {
        let t = workspace();
        let ps = scan(t.path());
        let dirs: Vec<String> = ps.iter().map(Project::conversion).collect();
        assert_eq!(dirs, ["xml2cf", "edt2cfe", "xml2cfe", "xml2epf", "edt2erf"]);
        for d in &dirs {
            assert!(onec_convert::api::is_ready(d), "{d}");
        }
        assert_eq!(ps[3].output(t.path()), t.path().join("build/sklad/Склад.epf"));
        let a = ps[1].build_args(t.path());
        assert_eq!(a[..2], ["convert".to_string(), "edt2cfe".into()]);
        assert_eq!(a[4..], ["--base-project".to_string(), "Учёт".into()]);
    }

    #[test]
    fn modules_make_a_tree() {
        let t = workspace();
        let ps = scan(t.path());
        let parts = |p: &Project| p.modules().iter().map(|m| format!("{}|{}|{}", m.class, m.object, m.part)).collect::<Vec<_>>();
        assert_eq!(
            parts(&ps[0]),
            [
                "Configuration||SessionModule",
                "CommonModules|Общий|Module",
                "Catalogs|Товары|ObjectModule",
                "Catalogs|Товары|ManagerModule",
                "Catalogs|Товары|Form:ФормаЭлемента",
                "Catalogs|Товары|Command:Печать",
            ]
        );
        assert_eq!(parts(&ps[3]), ["ExternalDataProcessors|Склад|ObjectModule", "ExternalDataProcessors|Склад|Form:Форма"]);
        assert_eq!(parts(&ps[4]), ["ExternalReports|Отчёт|ObjectModule", "ExternalReports|Отчёт|Form:Форма"]);
        assert_eq!(parts(&ps[1]), ["Configuration||ManagedApplicationModule"]);
        let mods = ps[0].modules();
        let tr = tree(&mods);
        assert_eq!(tr.iter().map(|(c, o)| (c.as_str(), o.len())).collect::<Vec<_>>(), [("Configuration", 1), ("CommonModules", 1), ("Catalogs", 1)]);
        assert_eq!(tr[2].1[0].1, [2, 3, 4, 5]);
        assert_eq!(mods[4].part_name(), Some(("Form", "ФормаЭлемента")));
    }

    #[test]
    fn v8project_yaml_source_sets() {
        let y = "workPath: build\nformat: DESIGNER\nsource-set:\n  - name: main\n    type: CONFIGURATION\n    path: .  # here\n  - name: ext\n    type: EXTENSION\n    path: \"ext/a\"\ntools:\n  platform:\n    path: /opt\n";
        assert_eq!(source_sets(y), [".", "ext/a"]);
        let t = tempfile::tempdir().unwrap();
        put(&t.path().join("repo/v8project.yaml"), y);
        put(&t.path().join("repo/Configuration.xml"), CFG);
        put(&t.path().join("repo/ext/a/Configuration.xml"), EXT);
        let ps = scan(t.path());
        assert_eq!(ps.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Учёт", "ExtA"]);
    }

    #[test]
    fn text_keeps_bom_and_line_ends() {
        let t = Text::parse("\u{feff}А\r\nБ\r\n".as_bytes());
        assert!(t.bom && t.crlf);
        assert_eq!(t.text, "А\nБ\n");
        assert_eq!(t.bytes("А\nВ\n"), "\u{feff}А\r\nВ\r\n".as_bytes());
        let plain = Text::parse(b"x\ny");
        assert_eq!(plain.bytes("x\nz"), b"x\nz");
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("Module.bsl");
        fs::write(&f, "\u{feff}a\r\n").unwrap();
        let t = Text::read(&f).unwrap();
        t.write(&f, "b\n").unwrap();
        assert_eq!(fs::read(&f).unwrap(), "\u{feff}b\r\n".as_bytes());
        assert!(!dir.path().join("Module.bsl.tmp").exists());
    }

    #[test]
    fn find_and_replace_fold_cyrillic_case() {
        let s = "Запрос = Новый ЗАПРОС; запрос.Текст";
        assert_eq!(find_all(s, "запрос", false).len(), 3);
        assert_eq!(find_all(s, "запрос", true).len(), 1);
        let (r, n) = replace_all(s, "запрос", "Q", false);
        assert_eq!((r.as_str(), n), ("Q = Новый Q; Q.Текст", 3));
        assert!(find_all(s, "", false).is_empty());
        assert_eq!(&s[find_all(s, "НОВЫЙ", false)[0].clone()], "Новый");
        assert_eq!(find_all("ёЁ", "Ё", false).len(), 2);
    }

    #[test]
    fn lines_columns_and_outline() {
        let s = "Процедура А() Экспорт\n\tб = 1;\nКонецПроцедуры\nФункция Б(x)\nКонецФункции\n";
        assert_eq!(line_col(s, line_start(s, 2) + 1), (2, 2));
        assert_eq!(line_start(s, 1), 0);
        assert_eq!(line_start(s, 99), s.len());
        assert_eq!(outline(s), [(1, "А".to_string(), true), (4, "Б".to_string(), false)]);
    }

    #[test]
    fn import_plan_picks_direction_and_a_free_folder() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("demo")).unwrap();
        assert_eq!(import_plan(Path::new("/x/demo.cf"), t.path()), Some(("cf2xml".to_string(), t.path().join("demo-2"))));
        assert_eq!(import_plan(Path::new("/x/Склад.EPF"), t.path()).unwrap().0, "epf2xml");
        assert_eq!(import_plan(Path::new("/x/base.1CD"), t.path()), None);
    }

    #[test]
    fn tabs_open_once_and_close() {
        let mut t = Tabs::default();
        t.open(1, |x| *x == 1);
        t.open(2, |x| *x == 2);
        t.open(1, |x| *x == 1);
        assert_eq!((t.items.clone(), t.active), (vec![1, 2], 0));
        t.active = 1;
        t.close(0);
        assert_eq!((t.items.clone(), t.active), (vec![2], 0));
        t.close(0);
        assert!(t.get().is_none());
    }

    /// A project built by our converter is a real .epf (the fixture of onec-convert).
    #[test]
    fn real_external_processor_builds() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/onec-convert/tests/fixtures/tool-xml");
        let p = detect(&src).expect("tool-xml is a project");
        assert_eq!((p.kind, p.format, p.name.as_str()), (Kind::Processor, Format::Xml, "Tool1C"));
        assert!(!p.modules().is_empty());
        let out = tempfile::tempdir().unwrap();
        let dst = p.output(out.path());
        fs::create_dir_all(dst.parent().unwrap()).unwrap();
        onec_convert::api::convert(&p.conversion(), &p.root, &dst).unwrap();
        assert!(fs::metadata(&dst).unwrap().len() > 1000);
    }
    #[test]
    fn folded_view_edits_the_whole_text() {
        let t = "Процедура А()\n\tЕсли Х Тогда\n\t\tБ();\n\tКонецЕсли;\nКонецПроцедуры\n\nФункция В()\n\tВозврат 1;\nКонецФункции";
        let fo = foldable(t);
        assert_eq!(fo.get(&0), Some(&4));
        assert_eq!(fo.get(&1), Some(&3));
        assert_eq!(methods(t).into_iter().collect::<Vec<_>>(), [0, 6]);
        let folds: std::collections::BTreeSet<usize> = [1, 6].into();
        let v = View::new(t, &folds, &fo);
        assert_eq!(v.text, "Процедура А()\n\tЕсли Х Тогда\nКонецПроцедуры\n\nФункция В()");
        assert_eq!(v.lines, [0, 1, 4, 5, 6]);
        assert_eq!(v.folded.iter().copied().collect::<Vec<_>>(), [1, 4]);
        // offsets both ways; hidden text has no place in the view
        let b = t.find("Б();").unwrap();
        assert_eq!(v.to_view(t, b), None);
        let k = t.find("КонецПроцедуры").unwrap();
        assert_eq!(v.to_full(v.to_view(t, k).unwrap()), k);
        // typing at the end of a folded line goes before what it hides
        let at = v.text.find("Тогда").unwrap() + "Тогда".len();
        let new = format!("{} // да{}", &v.text[..at], &v.text[at..]);
        let ViewEdit::Text(full, line, delta) = apply_view(t, &v, &new) else { panic!() };
        assert_eq!(full, t.replace("Тогда\n", "Тогда // да\n"));
        assert_eq!((line, delta), (1, 0));
        // a new line above moves the folds below
        let new = format!("// шапка\n{}", v.text);
        let ViewEdit::Text(full, line, delta) = apply_view(t, &v, &new) else { panic!() };
        assert_eq!(full, format!("// шапка\n{t}"));
        assert_eq!((line, delta), (0, 1));
        assert_eq!(shift_folds(&folds, line, delta).into_iter().collect::<Vec<_>>(), [2, 7]);
        // removing the break after a folded line would lose its block: it unfolds instead
        let at = v.text.find("\nКонецПроцедуры").unwrap();
        let new = format!("{}{}", &v.text[..at], &v.text[at + 1..]);
        assert_eq!(apply_view(t, &v, &new), ViewEdit::Unfold(1));
        // a selection over the folded line removes it with its block
        let a = v.text.find("\tЕсли").unwrap();
        let b = v.text.find("КонецПроцедуры").unwrap();
        let new = format!("{}{}", &v.text[..a], &v.text[b..]);
        let ViewEdit::Text(full, line, delta) = apply_view(t, &v, &new) else { panic!() };
        assert_eq!(full, "Процедура А()\nКонецПроцедуры\n\nФункция В()\n\tВозврат 1;\nКонецФункции");
        assert_eq!((line, delta), (1, -3));
        assert_eq!(shift_folds(&folds, line, delta).into_iter().collect::<Vec<_>>(), [1, 3]);
        // no folds: the view is the text
        let v = View::new(t, &Default::default(), &fo);
        assert_eq!(v.text, t);
        assert_eq!(apply_view(t, &v, "x"), ViewEdit::Text("x".into(), 0, -8));
    }
}
