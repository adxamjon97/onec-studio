//! 1C:EDT workspaces: EDT's own recent list (`RECENT_WORKSPACES` in
//! `~/.eclipse/org.eclipse.platform_*/configuration/.settings/org.eclipse.ui.ide.prefs`), plus folders
//! the user added, minus hidden ones. Only lists are read here; no folder is created or removed.
//! (From 1C_Loader's workspace.rs; the added/hidden lists live in the caller's settings.)

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct EdtWorkspace {
    pub path: String,
    pub exists: bool,
    /// Has `.metadata`: EDT has opened it at least once.
    pub metadata: bool,
    /// Project folders inside (`.project` present).
    pub projects: Vec<String>,
    /// recent (EDT's own list) | added (by hand)
    pub source: String,
}

/// `~/.eclipse`, where EDT (an Eclipse product) keeps its launcher settings.
pub fn eclipse_home() -> PathBuf {
    dirs::home_dir().unwrap_or_default().join(".eclipse")
}

/// Java properties value: `\n`, `\:`, `\=`, `\\`, `\t` unescaped.
pub(crate) fn unescape(v: &str) -> String {
    let mut out = String::new();
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => {}
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// A folder path without trailing slashes ("/" stays "/").
pub fn norm(p: &str) -> String {
    let t = p.trim();
    let s = t.trim_end_matches(['/', '\\']);
    if s.is_empty() { t.to_string() } else { s.to_string() }
}

/// The recent workspaces of every EDT installation, oldest installation first, no repeats.
pub fn recent_workspaces(eclipse: &Path) -> Vec<String> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(eclipse)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("org.eclipse.platform_"))
        .map(|e| e.path())
        .collect();
    dirs.sort();
    let mut out: Vec<String> = vec![];
    for d in dirs {
        let Ok(text) = fs::read_to_string(d.join("configuration/.settings/org.eclipse.ui.ide.prefs")) else { continue };
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("RECENT_WORKSPACES=") {
                for p in unescape(v).split('\n').map(norm).filter(|p| !p.is_empty()) {
                    if !out.contains(&p) {
                        out.push(p);
                    }
                }
            }
        }
    }
    out
}

pub fn describe(path: &str, source: &str) -> EdtWorkspace {
    let p = Path::new(path);
    let mut projects: Vec<String> = fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join(".project").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    projects.sort();
    EdtWorkspace { path: path.into(), exists: p.is_dir(), metadata: p.join(".metadata").is_dir(), projects, source: source.into() }
}

/// EDT's recent workspaces (when `recent`), then `added`, minus `hidden`, no repeats.
pub fn edt_workspaces(recent: bool, added: &[String], hidden: &[String], eclipse: &Path) -> Vec<EdtWorkspace> {
    let recent = if recent { recent_workspaces(eclipse) } else { vec![] };
    let hidden: Vec<String> = hidden.iter().map(|p| norm(p)).collect();
    let mut seen: Vec<String> = vec![];
    let mut out = vec![];
    for (p, src) in recent.iter().map(|p| (p.clone(), "recent")).chain(added.iter().map(|p| (norm(p), "added"))) {
        if p.is_empty() || hidden.contains(&p) || seen.contains(&p) {
            continue;
        }
        seen.push(p.clone());
        out.push(describe(&p, src));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // from 1C_Loader (workspace.rs; the settings part stays in onec-releases)
    #[test]
    fn recent_list_of_every_edt() {
        let tmp = tempfile::tempdir().unwrap();
        let ws1 = tmp.path().join("ws one");
        let ws2 = tmp.path().join("ws2");
        let ws3 = tmp.path().join("ws3");
        for w in [&ws1, &ws2, &ws3] {
            fs::create_dir_all(w.join(".metadata")).unwrap();
        }
        fs::create_dir_all(ws1.join("Конфигурация")).unwrap();
        fs::write(ws1.join("Конфигурация/.project"), "<projectDescription/>").unwrap();
        let ecl = tmp.path().join(".eclipse");
        // as Eclipse writes the prefs file: `\` and `:` escaped (Windows paths have both)
        let esc = |p: &Path| p.display().to_string().replace('\\', "\\\\").replace(':', "\\:");
        for (d, v) in [("org.eclipse.platform_4.30.0_1", format!("{}/\\n{}", esc(&ws1), esc(&ws2))), ("org.eclipse.platform_4.38.0_2", esc(&ws1)), ("org.jkiss.dbeaver.product_1", esc(&ws3))] {
            let p = ecl.join(d).join("configuration/.settings");
            fs::create_dir_all(&p).unwrap();
            fs::write(p.join("org.eclipse.ui.ide.prefs"), format!("MAX_RECENT_WORKSPACES=10\nRECENT_WORKSPACES={}\nRECENT_WORKSPACES_PROTOCOL=3\n", v)).unwrap();
        }
        assert_eq!(recent_workspaces(&ecl), vec![ws1.display().to_string(), ws2.display().to_string()]);
        assert_eq!(unescape(r"C\:\\Users\\a\\ws\nD\:\\x"), "C:\\Users\\a\\ws\nD:\\x");
        let v = edt_workspaces(true, &[ws3.display().to_string()], &[format!("{}/", ws2.display())], &ecl);
        assert_eq!(v.iter().map(|w| (w.path.clone(), w.source.as_str())).collect::<Vec<_>>(), vec![(ws1.display().to_string(), "recent"), (ws3.display().to_string(), "added")]);
        assert_eq!((v[0].projects.clone(), v[0].metadata), (vec!["Конфигурация".to_string()], true));
        assert!(edt_workspaces(false, &[], &[], &ecl).is_empty());
    }
}
