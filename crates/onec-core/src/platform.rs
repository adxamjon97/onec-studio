//! Installed 1C platforms: one folder per version under a root, the programs inside
//! (Windows: `<ver>\bin\1cv8.exe`, Linux: `<ver>/1cv8`).
//!
//! One module for 1C_Launcher (which platform opens a base) and 1C_Loader (what is installed):
//! a folder counts when it holds any 1C program (the client, the thin client, ibcmd, the server),
//! so a server-only or ibcmd-only install is listed too; launching prefers folders with `1cv8`.

use std::path::{Path, PathBuf};

/// A full platform version such as 8.3.25.1394.
pub type Version = Vec<u32>;

/// Programs that mark a platform folder; the training platform («учебная», /opt/1cv8t) names them with `t`.
const PROGRAMS: [&str; 6] = ["1cv8", "1cv8c", "ibcmd", "1cv8s", "1cv8t", "1cv8ct"];

#[derive(Clone, Debug, PartialEq)]
pub struct Platform {
    pub version: Version,
    /// The `1cv8` program (may be absent in a server-only install: see [`Platform::has_client`]).
    pub exe: PathBuf,
}

impl Platform {
    /// `ibcmd` ships with 8.3.14 and later.
    // shortcut: threshold from public docs, verify on real installs.
    pub fn has_ibcmd(&self) -> bool {
        self.version >= vec![8, 3, 14]
    }

    pub fn version_text(&self) -> String {
        self.version
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(".")
    }

    /// `1cv8` is there.
    pub fn has_client(&self) -> bool {
        self.exe.is_file()
    }

    /// The version folder (`…/8.3.25.1394`), above `bin` on Windows.
    pub fn dir(&self) -> PathBuf {
        let parent = self.exe.parent().unwrap_or(Path::new(""));
        if parent.file_name().is_some_and(|n| n == "bin") {
            parent.parent().unwrap_or(parent).to_path_buf()
        } else {
            parent.to_path_buf()
        }
    }

    /// A program beside `1cv8` (`ibcmd`, `1cv8c`, `rac`…), if installed; in the training platform
    /// its `t` name (`1cv8ct`).
    pub fn program(&self, name: &str) -> Option<PathBuf> {
        let p = self.exe.with_file_name(exe_name(name));
        if p.is_file() {
            return Some(p);
        }
        let t = self.exe.with_file_name(exe_name(&format!("{name}t")));
        (self.is_training() && t.is_file()).then_some(t)
    }

    /// The training platform (`1cv8t`: no license needed, limits on data).
    pub fn is_training(&self) -> bool {
        self.exe.file_stem().is_some_and(|n| n == "1cv8t")
    }
}

/// `name` or `name.exe` on Windows.
pub fn exe_name(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// Folders that hold one sub-folder per installed version.
pub fn default_roots() -> Vec<PathBuf> {
    if cfg!(windows) {
        vec![
            PathBuf::from(r"C:\Program Files\1cv8"),
            PathBuf::from(r"C:\Program Files (x86)\1cv8"),
            PathBuf::from(r"C:\Program Files\1cv8t"),
            PathBuf::from(r"C:\Program Files (x86)\1cv8t"),
        ]
    } else {
        vec![
            PathBuf::from("/opt/1cv8/x86_64"),
            PathBuf::from("/opt/1cv8/i386"),
            PathBuf::from("/opt/1cv8/aarch64"),
            PathBuf::from("/opt/1C/v8.3/x86_64"),
            PathBuf::from("/opt/1cv8t/x86_64"),
        ]
    }
}

fn parse_version(name: &str) -> Option<Version> {
    let parts: Vec<u32> = name
        .split('.')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    (parts.len() == 4).then_some(parts)
}

/// Where the programs of a version folder are: `bin\` (Windows layout) or the folder itself.
fn programs_dir(dir: &Path) -> Option<PathBuf> {
    let has = |d: &Path| {
        PROGRAMS
            .iter()
            .any(|p| d.join(p).is_file() || d.join(format!("{p}.exe")).is_file())
    };
    [dir.join("bin"), dir.to_path_buf()]
        .into_iter()
        .find(|d| has(d))
}

/// `1cv8` in the programs folder, with `.exe` when the folder uses it.
fn client_path(bin: &Path) -> PathBuf {
    let windows_layout = PROGRAMS.iter().any(|p| bin.join(format!("{p}.exe")).is_file());
    let ext = if windows_layout { ".exe" } else { "" };
    let training = bin.join(format!("1cv8t{ext}"));
    if training.is_file() && !bin.join(format!("1cv8{ext}")).is_file() { training } else { bin.join(format!("1cv8{ext}")) }
}

/// Every platform under `roots`, oldest first. Missing roots are skipped.
pub fn find_platforms(roots: &[PathBuf]) -> Vec<Platform> {
    let mut found: Vec<Platform> = roots
        .iter()
        .filter_map(|root| std::fs::read_dir(root).ok())
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|entry| {
            let version = parse_version(entry.file_name().to_str()?)?;
            let bin = programs_dir(&entry.path())?;
            Some(Platform {
                version,
                exe: client_path(&bin),
            })
        })
        .collect();
    found.sort_by(|a, b| a.version.cmp(&b.version));
    found
}

/// The highest platform matching a mask like "8.3" or "8.3.24"; "" matches any.
/// One with the `1cv8` client wins over a newer one without it.
pub fn pick_platform<'a>(platforms: &'a [Platform], mask: &str) -> Option<&'a Platform> {
    let want: Vec<u32> = mask
        .split('.')
        .filter(|x| !x.is_empty())
        .filter_map(|x| x.parse().ok())
        .collect();
    platforms
        .iter()
        .filter(|p| p.version.starts_with(&want))
        .max_by(|a, b| {
            (a.has_client(), &a.version).cmp(&(b.has_client(), &b.version))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(root: &Path, ver: &str, linux: bool) {
        let exe = if linux {
            root.join(ver).join("1cv8")
        } else {
            root.join(ver).join("bin").join("1cv8.exe")
        };
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(exe, "").unwrap();
    }

    // from 1C_Launcher
    #[test]
    fn finds_and_picks_platforms() {
        let tmp = tempfile::tempdir().unwrap();
        let (win, lin) = (tmp.path().join("win"), tmp.path().join("lin"));
        make(&win, "8.3.24.1342", false);
        make(&win, "8.3.9.2170", false);
        make(&lin, "8.5.1.1150", true);
        make(&lin, "8.5.4.2072", true);
        std::fs::create_dir_all(lin.join("common")).unwrap();
        std::fs::create_dir_all(lin.join("8.5.9.1")).unwrap(); // no executable
        let found = find_platforms(&[win.clone(), lin.clone(), tmp.path().join("missing")]);
        let versions: Vec<String> = found.iter().map(Platform::version_text).collect();
        assert_eq!(
            versions,
            ["8.3.9.2170", "8.3.24.1342", "8.5.1.1150", "8.5.4.2072"]
        );
        assert_eq!(found[3].exe, lin.join("8.5.4.2072").join("1cv8"));
        assert_eq!(found[1].exe, win.join("8.3.24.1342").join("bin").join("1cv8.exe"));
        assert_eq!(found[1].dir(), win.join("8.3.24.1342"));
        let pick = |m| pick_platform(&found, m).map(Platform::version_text);
        assert_eq!(pick("8.3").as_deref(), Some("8.3.24.1342"));
        assert_eq!(pick("8.3.9").as_deref(), Some("8.3.9.2170"));
        assert_eq!(pick("8.5.1.1150").as_deref(), Some("8.5.1.1150"));
        assert_eq!(pick("8.2"), None);
        assert_eq!(pick("").as_deref(), Some("8.5.4.2072"));
    }

    // from 1C_Launcher
    #[test]
    fn ibcmd_from_8_3_14() {
        let p = |v: &[u32]| Platform {
            version: v.to_vec(),
            exe: PathBuf::new(),
        };
        assert!(!p(&[8, 3, 13, 1]).has_ibcmd());
        assert!(p(&[8, 3, 14, 1]).has_ibcmd());
        assert!(p(&[8, 5, 1, 1150]).has_ibcmd());
    }

    // from 1C_Loader (local.rs): any 1C program marks a platform folder
    // Unix file names (no .exe) and Linux libraries: Windows has its own code path
    #[cfg(unix)]
    #[test]
    fn server_only_installs_count_but_launch_prefers_a_client() {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path();
        make(r, "8.3.25.1394", true);
        std::fs::create_dir_all(r.join("8.5.1.1150")).unwrap();
        std::fs::write(r.join("8.5.1.1150/ibcmd"), "").unwrap();
        std::fs::create_dir_all(r.join("8.3.9.1/empty")).unwrap();
        let found = find_platforms(&[r.to_path_buf()]);
        assert_eq!(found.iter().map(Platform::version_text).collect::<Vec<_>>(), ["8.3.25.1394", "8.5.1.1150"]);
        assert!(!found[1].has_client());
        assert!(found[1].program("ibcmd").is_some());
        assert_eq!(pick_platform(&found, "").map(Platform::version_text).as_deref(), Some("8.3.25.1394"));
        assert_eq!(pick_platform(&found, "8.5").map(Platform::version_text).as_deref(), Some("8.5.1.1150"));
    }

    /// The training platform (/opt/1cv8t): `1cv8t`, the thin client `1cv8ct`.
    // Unix file names (no .exe) and Linux libraries: Windows has its own code path
    #[cfg(unix)]
    #[test]
    fn training_platform() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("8.5.4.2072");
        std::fs::create_dir_all(&d).unwrap();
        for f in ["1cv8t", "1cv8ct", "1cv8st"] {
            std::fs::write(d.join(f), "").unwrap();
        }
        let found = find_platforms(&[tmp.path().to_path_buf()]);
        assert_eq!(found.len(), 1);
        assert!(found[0].has_client() && found[0].is_training());
        assert_eq!(found[0].program("1cv8c").unwrap(), d.join("1cv8ct"));
        assert!(found[0].program("ibcmd").is_none());
        assert!(default_roots().iter().any(|r| r.to_string_lossy().contains("1cv8t")));
    }
}
