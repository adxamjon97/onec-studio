//! Git for «Редактор» (ED-3): what changed in a project since the last commit, the difference of a file,
//! the last commits, and a commit of the chosen files. Runs the `git` the computer has (no library of its own):
//! a project without git, or a computer without it, simply shows no panel.

use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut c = Command::new("git");
    c.arg("-C").arg(dir).args(args).env("GIT_OPTIONAL_LOCKS", "0").env("LC_ALL", "C");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let out = c.output().map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// The root of the repository the folder is in; None: no git there (or no git at all).
pub fn repo_root(dir: &Path) -> Option<PathBuf> {
    git(dir, &["rev-parse", "--show-toplevel"]).ok().map(|s| PathBuf::from(s.trim()))
}

/// The branch checked out (or a short commit when detached).
pub fn branch(root: &Path) -> String {
    git(root, &["rev-parse", "--abbrev-ref", "HEAD"]).map(|s| s.trim().to_string()).unwrap_or_default()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Modified,
    Added,
    Deleted,
    Renamed,
    /// Not in git yet.
    New,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// The path from the root of the repository, with `/`.
    pub path: String,
    pub kind: ChangeKind,
    /// In the index already (`git add` was done).
    pub staged: bool,
}

/// What changed under `scope` (a folder in the repository; the whole repository when it is the root).
pub fn status(root: &Path, scope: &Path) -> Result<Vec<Change>, String> {
    let rel = scope.strip_prefix(root).unwrap_or(Path::new("")).to_string_lossy().replace('\\', "/");
    let mut args = vec!["status", "--porcelain=v1", "-z", "--untracked-files=all"];
    if !rel.is_empty() {
        args.extend(["--", rel.as_str()]);
    }
    let out = git(root, &args)?;
    let mut items = out.split('\0').filter(|s| !s.is_empty());
    let mut v = Vec::new();
    while let Some(e) = items.next() {
        if e.len() < 4 {
            continue;
        }
        let (x, y) = (e.as_bytes()[0], e.as_bytes()[1]);
        let path = e[3..].to_string();
        let kind = match (x, y) {
            (b'?', b'?') => ChangeKind::New,
            (b'R', _) | (_, b'R') => {
                items.next(); // the old name
                ChangeKind::Renamed
            }
            (b'A', _) => ChangeKind::Added,
            (b'D', _) | (_, b'D') => ChangeKind::Deleted,
            _ => ChangeKind::Modified,
        };
        v.push(Change { path, kind, staged: x != b' ' && x != b'?' });
    }
    v.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(v)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Same,
    Added,
    Removed,
    /// `@@ … @@`: where the next piece starts.
    Hunk,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiffLine {
    pub kind: LineKind,
    /// Line numbers in the old and the new file (from 1).
    pub old: Option<usize>,
    pub new: Option<usize>,
    pub text: String,
}

/// The difference of a file against the last commit (a new file: all of it added).
pub fn diff(root: &Path, path: &str) -> Result<Vec<DiffLine>, String> {
    let tracked = git(root, &["ls-files", "--error-unmatch", "--", path]).is_ok();
    if !tracked {
        let text = std::fs::read(root.join(path)).map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&text);
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        return Ok(text.lines().enumerate().map(|(i, l)| DiffLine { kind: LineKind::Added, old: None, new: Some(i + 1), text: l.trim_end_matches('\r').to_string() }).collect());
    }
    Ok(parse_diff(&git(root, &["diff", "--no-color", "--no-ext-diff", "-U3", "HEAD", "--", path])?))
}

/// The lines of a unified diff (one file).
pub fn parse_diff(text: &str) -> Vec<DiffLine> {
    let mut out = Vec::new();
    let (mut o, mut n) = (0usize, 0usize);
    let mut body = false;
    for raw in text.split('\n') {
        let l = raw.trim_end_matches('\r');
        if let Some(h) = l.strip_prefix("@@ ") {
            // @@ -a,b +c,d @@
            let mut it = h.split_whitespace();
            let num = |s: Option<&str>, p: char| s.and_then(|x| x.strip_prefix(p)).and_then(|x| x.split(',').next()).and_then(|x| x.parse::<usize>().ok()).unwrap_or(1);
            o = num(it.next(), '-');
            n = num(it.next(), '+');
            body = true;
            out.push(DiffLine { kind: LineKind::Hunk, old: None, new: None, text: l.to_string() });
            continue;
        }
        if !body || l.starts_with('\\') {
            continue;
        }
        let (kind, rest) = match l.chars().next() {
            Some('+') => (LineKind::Added, &l[1..]),
            Some('-') => (LineKind::Removed, &l[1..]),
            Some(' ') => (LineKind::Same, &l[1..]),
            _ => continue,
        };
        let rest = rest.strip_prefix('\u{feff}').unwrap_or(rest);
        let (old, new) = match kind {
            LineKind::Added => {
                n += 1;
                (None, Some(n - 1))
            }
            LineKind::Removed => {
                o += 1;
                (Some(o - 1), None)
            }
            _ => {
                o += 1;
                n += 1;
                (Some(o - 1), Some(n - 1))
            }
        };
        out.push(DiffLine { kind, old, new, text: rest.to_string() });
    }
    out
}

/// How many lines were added and removed.
pub fn counts(d: &[DiffLine]) -> (usize, usize) {
    (d.iter().filter(|l| l.kind == LineKind::Added).count(), d.iter().filter(|l| l.kind == LineKind::Removed).count())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Commit {
    pub hash: String,
    pub author: String,
    /// `2026-12-19 10:23`.
    pub when: String,
    pub subject: String,
}

/// The last `n` commits that touch `scope`.
pub fn log(root: &Path, scope: &Path, n: usize) -> Result<Vec<Commit>, String> {
    let rel = scope.strip_prefix(root).unwrap_or(Path::new("")).to_string_lossy().replace('\\', "/");
    let count = format!("-{n}");
    let mut args = vec!["log", count.as_str(), "--date=format:%Y-%m-%d %H:%M", "--pretty=format:%h%x1f%an%x1f%ad%x1f%s"];
    if !rel.is_empty() {
        args.extend(["--", rel.as_str()]);
    }
    let out = match git(root, &args) {
        Ok(o) => o,
        // a repository with no commit yet
        Err(e) if e.contains("does not have any commits") => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    Ok(out
        .lines()
        .filter_map(|l| {
            let mut p = l.split('\u{1f}');
            Some(Commit { hash: p.next()?.into(), author: p.next()?.into(), when: p.next()?.into(), subject: p.next().unwrap_or("").into() })
        })
        .collect())
}

/// Commits the files (paths from the root) with the message; the short hash of the new commit.
pub fn commit(root: &Path, files: &[String], message: &str) -> Result<String, String> {
    if files.is_empty() {
        return Err("нет файлов".into());
    }
    if message.trim().is_empty() {
        return Err("нужно описание".into());
    }
    let mut add = vec!["add", "-A", "--"];
    add.extend(files.iter().map(String::as_str));
    git(root, &add)?;
    let mut c = vec!["commit", "-q", "-m", message, "--"];
    c.extend(files.iter().map(String::as_str));
    git(root, &c)?;
    git(root, &["rev-parse", "--short", "HEAD"]).map(|s| s.trim().to_string())
}

/// Puts the file back as it was in the last commit (a new file: removes it).
pub fn revert(root: &Path, c: &Change) -> Result<(), String> {
    if c.kind == ChangeKind::New {
        return std::fs::remove_file(root.join(&c.path)).map_err(|e| e.to_string());
    }
    git(root, &["checkout", "HEAD", "--", &c.path]).map(|_| ())
}

/// What the panel «Изменения» of «Редактор» shows for one project.
#[derive(Default)]
pub struct View {
    /// The panel is shown in the middle instead of the module.
    pub open: bool,
    /// The project (its root) the rest belongs to.
    pub project: Option<PathBuf>,
    /// The repository root; None: the project is not in git.
    pub root: Option<PathBuf>,
    pub branch: String,
    pub changes: Vec<Change>,
    /// The files that go to the commit (paths from the root).
    pub checked: std::collections::HashSet<String>,
    pub selected: Option<String>,
    pub diff: Vec<DiffLine>,
    pub log: Vec<Commit>,
    pub message: String,
    pub error: Option<String>,
    /// «Вернуть файл» asked: waits for the answer.
    pub confirm_revert: Option<Change>,
}

impl View {
    /// Reads the state of the project again (the files checked before stay checked; new files are checked).
    pub fn load(&mut self, project: &Path) {
        let same = self.project.as_deref() == Some(project);
        self.project = Some(project.to_path_buf());
        self.root = repo_root(project);
        self.error = None;
        let Some(root) = self.root.clone() else {
            self.changes.clear();
            self.log.clear();
            self.diff.clear();
            return;
        };
        self.branch = branch(&root);
        let scope = project.canonicalize().unwrap_or_else(|_| project.to_path_buf());
        let root_c = root.canonicalize().unwrap_or_else(|_| root.clone());
        match status(&root_c, &scope) {
            Ok(c) => {
                let old: Vec<String> = self.changes.iter().map(|c| c.path.clone()).collect();
                if !same {
                    self.checked.clear();
                }
                for x in &c {
                    if !old.contains(&x.path) {
                        self.checked.insert(x.path.clone());
                    }
                }
                self.checked.retain(|p| c.iter().any(|x| &x.path == p));
                self.changes = c;
            }
            Err(e) => self.error = Some(e),
        }
        self.log = log(&root_c, &scope, 12).unwrap_or_default();
        if self.selected.as_ref().is_none_or(|s| !self.changes.iter().any(|c| &c.path == s)) {
            self.selected = self.changes.first().map(|c| c.path.clone());
        }
        self.load_diff();
    }

    pub fn load_diff(&mut self) {
        self.diff = match (&self.root, &self.selected) {
            (Some(r), Some(p)) => diff(r, p).unwrap_or_else(|e| {
                self.error = Some(e);
                vec![]
            }),
            _ => vec![],
        };
    }

    /// The changes the window shows for the project (zero when it was not read or is not in git).
    pub fn count_for(&self, project: &Path) -> usize {
        if self.project.as_deref() == Some(project) { self.changes.len() } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> Option<tempfile::TempDir> {
        let d = tempfile::tempdir().unwrap();
        let ok = |args: &[&str]| git(d.path(), args).is_ok();
        if !ok(&["init", "-q"]) {
            return None; // no git on this computer
        }
        ok(&["config", "user.email", "t@example.com"]);
        ok(&["config", "user.name", "T"]);
        ok(&["config", "commit.gpgsign", "false"]);
        Some(d)
    }

    #[test]
    fn parses_a_unified_diff() {
        let d = parse_diff("diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -2,3 +2,4 @@ Процедура\n а\n-б\n+в\n+г\n д\n\\ No newline at end of file\n");
        let k: Vec<_> = d.iter().map(|l| (l.kind, l.old, l.new, l.text.as_str())).collect();
        assert_eq!(k[0].0, LineKind::Hunk);
        assert_eq!(&k[1..], &[(LineKind::Same, Some(2), Some(2), "а"), (LineKind::Removed, Some(3), None, "б"), (LineKind::Added, None, Some(3), "в"), (LineKind::Added, None, Some(4), "г"), (LineKind::Same, Some(4), Some(5), "д")]);
        assert_eq!(counts(&d), (2, 1));
    }

    #[test]
    fn status_diff_commit_log_and_revert() {
        let Some(d) = repo() else { return };
        let root = d.path();
        std::fs::create_dir_all(root.join("Проект/Модули")).unwrap();
        std::fs::write(root.join("Проект/Модули/Модуль.bsl"), "Процедура А()\nКонецПроцедуры\n").unwrap();
        std::fs::write(root.join("вне.txt"), "x").unwrap();
        let rr = repo_root(&root.join("Проект")).unwrap();
        assert_eq!(rr.canonicalize().unwrap(), root.canonicalize().unwrap());
        let scope = rr.join("Проект");
        let s = status(&rr, &scope).unwrap();
        assert_eq!(s, [Change { path: "Проект/Модули/Модуль.bsl".into(), kind: ChangeKind::New, staged: false }]);
        assert_eq!(counts(&diff(&rr, &s[0].path).unwrap()), (2, 0));
        let h = commit(&rr, &[s[0].path.clone()], "Первый").unwrap();
        assert!(!h.is_empty());
        assert!(status(&rr, &scope).unwrap().is_empty());
        // a change: the diff, then back
        std::fs::write(root.join("Проект/Модули/Модуль.bsl"), "Процедура А()\n\tВозврат;\nКонецПроцедуры\n").unwrap();
        let s = status(&rr, &scope).unwrap();
        assert_eq!(s[0].kind, ChangeKind::Modified);
        let df = diff(&rr, &s[0].path).unwrap();
        assert_eq!(counts(&df), (1, 0));
        assert!(df.iter().any(|l| l.kind == LineKind::Added && l.text == "\tВозврат;" && l.new == Some(2)));
        let lg = log(&rr, &scope, 10).unwrap();
        assert_eq!(lg.len(), 1);
        assert_eq!((lg[0].subject.as_str(), lg[0].author.as_str()), ("Первый", "T"));
        revert(&rr, &s[0]).unwrap();
        assert!(status(&rr, &scope).unwrap().is_empty());
        assert!(!branch(&rr).is_empty());
        assert!(commit(&rr, &[], "x").is_err());
    }
}
