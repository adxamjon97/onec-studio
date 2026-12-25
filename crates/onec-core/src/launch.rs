//! Starting 1C: the command line for an infobase, the window mode switch, and the
//! environment that gives 1C the launcher's look (libv8dark).

use crate::Result;
use crate::ibases::{Infobase, no_quote};
use crate::platform::Platform;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Enterprise,
    Designer,
}

impl Mode {
    fn word(self) -> &'static str {
        match self {
            Mode::Enterprise => "ENTERPRISE",
            Mode::Designer => "DESIGNER",
        }
    }
}

fn quoted(flag: &str, value: &str) -> Result<String> {
    no_quote(flag, value)?; // a quote would let a value inject extra switches
    Ok(format!(r#"{flag}"{value}""#))
}

static TOKENS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?:[^\s"]+|"[^"]*")+"#).unwrap());

/// `[exe, mode, target, /N"user"?, extra switches…]`. The thin client is used for
/// 1C:Enterprise when the base asks for it and it is installed.
pub fn build_command(
    platform: &Platform,
    ib: &Infobase,
    mode: Mode,
    user: &str,
) -> Result<Vec<String>> {
    let c = &ib.connect;
    let target = if let Some(file) = c.get("File") {
        quoted("/F", file)?
    } else if let Some(server) = c.get("Srvr") {
        quoted(
            "/S",
            &format!("{server}\\{}", c.get("Ref").map_or("", String::as_str)),
        )?
    } else if let Some(ws) = c.get("ws") {
        quoted("/WS", ws)?
    } else {
        return Err(format!("unknown Connect for {:?}: {c:?}", ib.name));
    };
    let mut exe = platform.exe.clone();
    if mode == Mode::Enterprise && ib.app == "ThinClient" {
        let name = exe
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("1cv8")
            .replace("1cv8", "1cv8c");
        let thin = exe.with_file_name(name);
        if thin.is_file() {
            exe = thin;
        }
    }
    let mut cmd = vec![exe.display().to_string(), mode.word().into(), target];
    if !user.is_empty() {
        cmd.push(quoted("/N", user)?);
    }
    // split on spaces outside quotes, keeping 1C-style /C"a b" as one token with its quotes
    cmd.extend(TOKENS.find_iter(&ib.params).map(|m| m.as_str().to_string()));
    Ok(cmd)
}

pub const WINDOW_MODES: [&str; 4] = ["Normal", "Workplace", "FullscreenWorkplace", "Kiosk"];

static MODE_SWITCH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s*/MainWindowMode\s+(\w+)").unwrap());

/// The client's main window mode set by `/MainWindowMode` in `params` ("Normal" if none).
pub fn window_mode(params: &str) -> &'static str {
    let set = MODE_SWITCH.captures(params).map(|c| c[1].to_lowercase());
    WINDOW_MODES
        .iter()
        .find(|m| set.as_deref() == Some(&m.to_lowercase()))
        .copied()
        .unwrap_or("Normal")
}

/// `params` with its `/MainWindowMode` switch replaced by `mode` ("Normal" = no switch).
pub fn with_window_mode(params: &str, mode: &str) -> Result<String> {
    if !WINDOW_MODES.contains(&mode) {
        return Err(format!("unknown window mode: {mode:?}"));
    }
    let rest = MODE_SWITCH.replace_all(params, "").trim().to_string();
    Ok(if mode == "Normal" {
        rest
    } else {
        format!("{rest} /MainWindowMode {mode}").trim().to_string()
    })
}

/// `params` for Taxi in kiosk mode: `/iTaxi` (not the 8.5 interface) and `/MainWindowMode Kiosk`.
pub fn taxi_kiosk(params: &str) -> String {
    let kiosk = with_window_mode(params, "Kiosk").unwrap_or_default();
    if kiosk
        .split_whitespace()
        .any(|t| t.eq_ignore_ascii_case("/iTaxi"))
    {
        kiosk
    } else {
        format!("/iTaxi {kiosk}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Dark,
    Light,
    Original,
}

pub const LOOKS: [&str; 3] = ["dark", "light", "original"];

impl std::str::FromStr for Look {
    type Err = String;
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "dark" => Ok(Look::Dark),
            "light" => Ok(Look::Light),
            "original" => Ok(Look::Original),
            _ => Err(format!("unknown look: {s:?}")),
        }
    }
}

/// libv8dark built into the executable by the release (empty in a developer build).
const EMBEDDED_V8DARK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/libv8dark.so"));

/// libv8dark: `ONEC_V8DARK`, else next to our executable, else the one built into it (written
/// once to the cache folder), else the one cargo built here.
pub fn v8dark() -> Option<PathBuf> {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|e| Some(e.parent()?.join(if cfg!(windows) { "v8dark.dll" } else { "libv8dark.so" })));
    let built = Path::new(env!("CARGO_MANIFEST_DIR")).join(if cfg!(windows) { "../../target/release/v8dark.dll" } else { "../../target/release/libv8dark.so" });
    std::env::var_os("ONEC_V8DARK")
        .map(PathBuf::from)
        .into_iter()
        .chain(beside)
        .find(|p| p.is_file())
        .or_else(|| extract_v8dark(EMBEDDED_V8DARK, &crate::cache_dir()))
        .or_else(|| Some(built).filter(|p| p.is_file()))
}

/// Writes the built-in library to `cache/libv8dark-<hash>.so` (once per content); None if empty
/// or not on Linux.
fn extract_v8dark(data: &[u8], cache: &Path) -> Option<PathBuf> {
    if data.is_empty() || !(cfg!(target_os = "linux") || cfg!(windows)) {
        return None;
    }
    // FNV-1a: a new build gets a new file, a running 1C keeps the old one
    let hash = data.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3));
    let path = cache.join(if cfg!(windows) { format!("v8dark-{hash:016x}.dll") } else { format!("libv8dark-{hash:016x}.so") });
    if std::fs::metadata(&path).is_ok_and(|m| m.len() == data.len() as u64) {
        return Some(path);
    }
    std::fs::create_dir_all(cache).ok()?;
    let tmp = cache.join(format!(".libv8dark-{}.tmp", std::process::id()));
    std::fs::write(&tmp, data).ok()?;
    std::fs::rename(&tmp, &path).ok()?;
    Some(path)
}

/// `LD_PRELOAD` with `lib` added after the libraries already preloaded (`existing`).
pub fn preload_with(lib: &str, existing: Option<&str>) -> String {
    match existing.map(str::trim).filter(|e| !e.is_empty()) {
        Some(e) if e.split([' ', ':']).any(|x| x == lib) => e.to_string(),
        Some(e) => format!("{e}:{lib}"),
        None => lib.to_string(),
    }
}

/// glvnd's EGL vendor files on Linux.
pub const EGL_VENDORS: &str = "/usr/share/glvnd/egl_vendor.d";

/// 1C's webview (HTML fields, the 8.5 form editor) starts EGL; Mesa's driver then loads
/// LLVM, whose start-up aborts inside 1C with bad_alloc (Mesa with LLVM 23). When NVIDIA's
/// EGL vendor is installed, 1C is pointed at it. Empty if not installed or already chosen.
pub fn gl_env(vendors: &Path) -> Vec<(String, String)> {
    const KEY: &str = "__EGL_VENDOR_LIBRARY_FILENAMES";
    let nvidia = vendors.join("10_nvidia.json");
    if !cfg!(unix) || std::env::var_os(KEY).is_some() || !nvidia.is_file() {
        return Vec::new();
    }
    vec![(KEY.to_string(), nvidia.display().to_string())]
}

/// The environment that gives 1C the launcher's look on Linux: libv8dark preloaded, dark or
/// 1C's own light colours, corners rounded (`radius` percent of the default) or square,
/// frames of big fields shown or hidden. Empty = 1C as installed.
pub fn look_env(
    look: Look,
    rounded: bool,
    radius: u32,
    frames: bool,
    lib: Option<&Path>,
) -> Vec<(String, String)> {
    let lib = lib
        .map(Path::to_path_buf)
        .or_else(v8dark)
        .filter(|p| p.is_file());
    let Some(lib) = lib.filter(|_| (cfg!(unix) || cfg!(windows)) && !(look == Look::Original && !rounded)) else {
        return Vec::new();
    };
    // Linux: preloaded by ld.so; Windows: loaded into the started 1C by spawn() (V8DARK_DLL, see inject.rs)
    let load = if cfg!(windows) {
        (V8DARK_DLL.to_string(), lib.display().to_string())
    } else {
        let lib = preloadable(lib, &crate::cache_dir());
        ("LD_PRELOAD".to_string(), preload_with(&lib.display().to_string(), std::env::var("LD_PRELOAD").ok().as_deref()))
    };
    let mut env = vec![load, ("V8DARK_RADIUS".to_string(), radius.min(300).to_string())];
    let flag = |k: &str| (k.to_string(), "1".to_string());
    if look != Look::Dark {
        env.push(flag("V8DARK_LIGHT"));
    }
    if !rounded {
        env.push(flag("V8DARK_NO_ROUND"));
    }
    if frames {
        env.push(flag("V8DARK_FRAMES"));
    }
    env
}

/// ld.so splits `LD_PRELOAD` on spaces and colons, so a library under such a path is
/// reached through a symlink in `cache` (falls back to `lib` if that is not possible).
fn preloadable(lib: PathBuf, cache: &Path) -> PathBuf {
    #[cfg(not(unix))]
    let _ = cache;
    let bad = |p: &Path| {
        p.to_string_lossy()
            .contains(|c: char| c.is_whitespace() || c == ':')
    };
    if !bad(&lib) {
        return lib;
    }
    #[cfg(unix)]
    let link = cache.join("libv8dark.so");
    #[cfg(unix)]
    if !bad(&link) && link != lib {
        let _ = std::fs::create_dir_all(cache);
        let _ = std::fs::remove_file(&link);
        if std::os::unix::fs::symlink(&lib, &link).is_ok() {
            return link;
        }
    }
    lib
}

pub fn command(cmd: &[String]) -> Result<Command> {
    let (exe, args) = cmd.split_first().ok_or("empty command")?;
    let mut c = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        for a in args {
            c.raw_arg(a); // 1C reads /F"x" itself; normal quoting would turn it into /F\"x\"
        }
    }
    #[cfg(not(windows))]
    c.args(args);
    Ok(c)
}

/// Starts 1C detached from us: it outlives the launcher and gets its own process group.
/// Every start gets [`gl_env`], so HTML fields and the form editor do not crash 1C.
/// In the environment given to [`spawn`]: do not add the bundled libraries ([`crate::runtime`]).
pub const NO_RUNTIME_LIBS: &str = "ONEC_NO_RUNTIME_LIBS";

/// Windows: the v8dark.dll that [`spawn`] loads into the started 1C (set by [`look_env`]).
pub const V8DARK_DLL: &str = "V8DARK_DLL";

pub fn spawn(cmd: &[String], env: &[(String, String)]) -> Result<Child> {
    let mut c = command(cmd)?;
    c.envs(gl_env(Path::new(EGL_VENDORS)));
    if !env.iter().any(|(k, _)| k == "LD_LIBRARY_PATH" || k == NO_RUNTIME_LIBS) {
        c.envs(crate::runtime::runtime_env());
    }
    c.envs(env.iter().map(|(k, v)| (k, v)));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    start(c, cmd, env)
}

/// Starts the command; on Windows with [`V8DARK_DLL`] suspended, with the DLL loaded before 1C runs.
fn start(mut c: Command, cmd: &[String], env: &[(String, String)]) -> Result<Child> {
    #[cfg(windows)]
    if let Some((_, dll)) = env.iter().find(|(k, _)| k == V8DARK_DLL) {
        use std::os::windows::process::CommandExt;
        c.creation_flags(crate::inject::CREATE_SUSPENDED);
        let child = c.spawn().map_err(|e| format!("{}: {e}", cmd[0]))?;
        let loaded = crate::inject::load_into(&child, Path::new(dll));
        crate::inject::resume(&child);
        if let Err(e) = loaded {
            eprintln!("v8dark: {e}");
        }
        return Ok(child);
    }
    let _ = env;
    c.spawn().map_err(|e| format!("{}: {e}", cmd[0]))
}

/// [`spawn`] with what 1C prints (its output and errors) going to `log`: the window reads it when a start
/// fails ([`crate::diagnose::read_start`]).
pub fn spawn_logged(cmd: &[String], env: &[(String, String)], log: &Path) -> Result<Child> {
    if let Some(d) = log.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let out = std::fs::File::create(log).map_err(|e| format!("{}: {e}", log.display()))?;
    let err = out.try_clone().map_err(|e| format!("{}: {e}", log.display()))?;
    let mut c = command(cmd)?;
    c.envs(gl_env(Path::new(EGL_VENDORS)));
    if !env.iter().any(|(k, _)| k == "LD_LIBRARY_PATH" || k == NO_RUNTIME_LIBS) {
        c.envs(crate::runtime::runtime_env());
    }
    c.envs(env.iter().map(|(k, v)| (k, v)));
    c.stdout(out).stderr(err).stdin(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    start(c, cmd, env)
}

/// A new empty file infobase in `folder` (`1cv8 CREATEINFOBASE`).
pub fn create_file_infobase(platform: &Platform, folder: &str) -> Result<()> {
    let connect = crate::connect_string(folder, "", "")?;
    let cmd = [
        platform.exe.display().to_string(),
        "CREATEINFOBASE".into(),
        connect,
    ];
    let status = command(&cmd)?
        .status()
        .map_err(|e| format!("{}: {e}", cmd[0]))?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| format!("CREATEINFOBASE failed with {status}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_ibases;

    fn platform(exe: &str) -> Platform {
        Platform {
            version: vec![8, 3, 24, 1342],
            exe: PathBuf::from(exe),
        }
    }

    #[test]
    fn command_lines() {
        let tmp = tempfile::tempdir().unwrap();
        let bases = parse_ibases(&crate::ibases::tests::write_ibases(tmp.path())).unwrap();
        let p = platform("/opt/1cv8/8.3.24.1342/1cv8");
        assert_eq!(
            build_command(&p, &bases[0], Mode::Enterprise, "").unwrap(),
            [
                "/opt/1cv8/8.3.24.1342/1cv8",
                "ENTERPRISE",
                r#"/F"C:\Bases\Buh""#
            ]
        );
        assert_eq!(
            build_command(&p, &bases[1], Mode::Designer, "Admin").unwrap(),
            [
                "/opt/1cv8/8.3.24.1342/1cv8",
                "DESIGNER",
                r#"/S"srv01:1541\trade""#,
                r#"/N"Admin""#
            ]
        );
        assert!(
            build_command(&p, &bases[0], Mode::Enterprise, r#"a" /Execute "x.epf"#).is_err(),
            "quote injection"
        );
    }

    #[test]
    fn thin_client_and_extra_params() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("8.5.4.2072");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("1cv8"), "").unwrap();
        std::fs::write(d.join("1cv8c"), "").unwrap();
        let p = Platform {
            version: vec![8, 5, 4, 2072],
            exe: d.join("1cv8"),
        };
        let mut ib = Infobase::new("B", &[("File", "/b")]);
        ib.app = "ThinClient".into();
        ib.params = r#"/L ru /C"a b""#.into();
        let cmd = build_command(&p, &ib, Mode::Enterprise, "").unwrap();
        assert_eq!(cmd[0], d.join("1cv8c").display().to_string());
        assert_eq!(
            &cmd[1..],
            ["ENTERPRISE", r#"/F"/b""#, "/L", "ru", r#"/C"a b""#]
        );
        assert_eq!(
            build_command(&p, &ib, Mode::Designer, "").unwrap()[0],
            d.join("1cv8").display().to_string()
        );
    }

    #[test]
    fn window_mode_round_trip() {
        assert_eq!(window_mode("/L ru"), "Normal");
        let p = with_window_mode("/L ru", "Kiosk").unwrap();
        assert_eq!(p, "/L ru /MainWindowMode Kiosk");
        assert_eq!(window_mode(&p), "Kiosk");
        assert_eq!(
            with_window_mode(&p, "Workplace").unwrap(),
            "/L ru /MainWindowMode Workplace"
        );
        assert_eq!(with_window_mode(&p, "Normal").unwrap(), "/L ru");
        assert_eq!(window_mode("/mainwindowmode kiosk"), "Kiosk");
        assert!(with_window_mode("", "Fullscreen").is_err());
    }

    #[test]
    fn taxi_in_kiosk() {
        assert_eq!(taxi_kiosk(""), "/iTaxi /MainWindowMode Kiosk");
        assert_eq!(
            taxi_kiosk("/L ru /MainWindowMode Workplace"),
            "/iTaxi /L ru /MainWindowMode Kiosk"
        );
        assert_eq!(
            taxi_kiosk("/itaxi /MainWindowMode Kiosk"),
            "/itaxi /MainWindowMode Kiosk"
        );
    }

    #[test]
    fn preload_appends_and_keeps_existing() {
        assert_eq!(preload_with("/c/libv8dark.so", None), "/c/libv8dark.so");
        assert_eq!(preload_with("/c/libv8dark.so", Some("")), "/c/libv8dark.so");
        assert_eq!(preload_with("/c/libv8dark.so", Some("/x/a.so")), "/x/a.so:/c/libv8dark.so");
        assert_eq!(preload_with("/c/libv8dark.so", Some("/x/a.so:/c/libv8dark.so")), "/x/a.so:/c/libv8dark.so");
    }

    #[test]
    fn embedded_library_is_written_once_to_the_cache() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(extract_v8dark(&[], tmp.path()), None);
        let got = extract_v8dark(b"ELF-test", tmp.path());
        // Linux: libv8dark.so, Windows: v8dark.dll; macOS has no dark look of 1C
        if cfg!(any(target_os = "linux", windows)) {
            let p = got.unwrap();
            assert_eq!(std::fs::read(&p).unwrap(), b"ELF-test");
            assert_eq!(extract_v8dark(b"ELF-test", tmp.path()), Some(p.clone()));
            assert_ne!(extract_v8dark(b"ELF-new", tmp.path()), Some(p));
        } else {
            assert_eq!(got, None);
        }
    }

    #[test]
    fn look_environment() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = tmp.path().join("libv8dark.so");
        let missing = tmp.path().join("none.so");
        assert!(
            look_env(Look::Dark, true, 100, false, Some(&missing)).is_empty(),
            "no library: 1C as installed"
        );
        std::fs::write(&lib, "").unwrap();
        let env =
            |look, rounded, radius, frames| look_env(look, rounded, radius, frames, Some(&lib));
        let lib_s = lib.display().to_string();
        assert_eq!(
            env(Look::Dark, true, 100, false),
            [
                (if cfg!(windows) { "V8DARK_DLL" } else { "LD_PRELOAD" }.to_string(), lib_s),
                ("V8DARK_RADIUS".to_string(), "100".to_string())
            ]
        );
        let keys = |e: Vec<(String, String)>| e.into_iter().map(|(k, _)| k).collect::<Vec<_>>();
        assert!(keys(env(Look::Light, false, 50, true)).ends_with(&[
            "V8DARK_LIGHT".into(),
            "V8DARK_NO_ROUND".into(),
            "V8DARK_FRAMES".into()
        ]));
        assert_eq!(env(Look::Dark, true, 999, false)[1].1, "300");
        assert!(env(Look::Original, false, 100, false).is_empty());
        assert!("neon".parse::<Look>().is_err());
    }

    // Unix file names (no .exe) and Linux libraries: Windows has its own code path
    #[cfg(unix)]
    #[test]
    fn nvidia_egl_when_installed() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(gl_env(tmp.path()).is_empty(), "no NVIDIA: leave EGL alone");
        let json = tmp.path().join("10_nvidia.json");
        std::fs::write(&json, "{}").unwrap();
        if std::env::var_os("__EGL_VENDOR_LIBRARY_FILENAMES").is_none() {
            assert_eq!(gl_env(tmp.path())[0].1, json.display().to_string());
        }
    }

    #[cfg(unix)]
    #[test]
    fn preload_path_without_spaces() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("work new");
        std::fs::create_dir_all(&dir).unwrap();
        let lib = dir.join("libv8dark.so");
        std::fs::write(&lib, "x").unwrap();
        let cache = tmp.path().join("cache");
        let got = preloadable(lib.clone(), &cache);
        assert_eq!(got, cache.join("libv8dark.so"));
        assert_eq!(std::fs::read_to_string(&got).unwrap(), "x");
        let plain = cache.join("plain.so");
        assert_eq!(preloadable(plain.clone(), &cache), plain);
        assert_eq!(
            preloadable(lib.clone(), &dir),
            lib,
            "cache with a space: unchanged"
        );
    }
}
