//! Starts any 1C tool: which executable, where (host or a distrobox container), with what
//! arguments and environment, and what it printed. See ADR 0003 (API) and 0005 (convert).

mod convert;

pub use convert::{Job, Kind, convert, pick_ibcmd, plan};
pub use onec_core::Result;

use onec_core::{Platform, Version, default_roots, find_platforms, pick_platform};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Where a tool lives: next to the platform's `1cv8`, or in a 1C:EDT installation.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Home {
    Platform,
    Edt,
}

macro_rules! tools {
    ($($tool:ident => $exe:literal $(, $lead:literal)? in $home:ident;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Tool { $($tool),* }

        impl Tool {
            pub const ALL: &[Tool] = &[$(Tool::$tool),*];

            /// The executable's file name without `.exe`.
            pub fn exe(self) -> &'static str {
                match self { $(Tool::$tool => $exe),* }
            }

            /// The argument that always comes first (`DESIGNER` for the configurator).
            fn lead(self) -> &'static [&'static str] {
                match self { $(Tool::$tool => &[$($lead)?]),* }
            }

            fn home(self) -> Home {
                match self { $(Tool::$tool => Home::$home),* }
            }
        }
    };
}

tools! {
    Designer => "1cv8", "DESIGNER"   in Platform;
    Thick    => "1cv8", "ENTERPRISE" in Platform;
    Thin     => "1cv8c"              in Platform;
    Ibcmd    => "ibcmd"              in Platform;
    Ibsrv    => "ibsrv"              in Platform;
    Rac      => "rac"                in Platform;
    Ras      => "ras"                in Platform;
    Ragent   => "ragent"             in Platform;
    Rphost   => "rphost"             in Platform;
    EdtCli   => "1cedtcli"           in Edt;
    Edt      => "1cedt"              in Edt;
}

impl Tool {
    pub fn by_name(name: &str) -> Option<Tool> {
        Tool::ALL.iter().copied().find(|t| t.name() == name)
    }

    /// The name on the command line: the executable, `1cv8-designer` style for the two 1cv8 modes.
    pub fn name(self) -> &'static str {
        match self {
            Tool::Designer => "designer",
            Tool::Thick => "1cv8",
            other => other.exe(),
        }
    }
}

/// "8.3", "8.3.25", "8.5.4.2072"; "" means the newest installed.
pub type VersionMask = String;

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Host,
    Distrobox(String),
}

#[derive(Clone, Debug)]
pub struct RunSpec {
    pub tool: Tool,
    pub platform: VersionMask,
    pub target: Target,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    /// Wrap in `$ONEC_SANDBOX` (tools/ui-sandbox/run.sh): own display, D-Bus and XDG folders.
    pub sandbox: bool,
    /// Ask the configurator for `/Out <file>` and return that file's text.
    pub out_log: bool,
    /// Replaced by `***` in everything we return.
    pub secrets: Vec<String>,
}

impl RunSpec {
    pub fn new(tool: Tool, platform: &str, args: Vec<String>) -> RunSpec {
        RunSpec {
            tool,
            platform: platform.into(),
            target: Target::Host,
            args,
            env: Vec::new(),
            sandbox: false,
            out_log: false,
            secrets: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Executable {
    pub path: PathBuf,
    pub version: Version,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunResult {
    pub code: i32,
    /// stdout then stderr, secrets hidden.
    pub output: String,
    /// The `/Out` file, when asked for.
    pub out: String,
}

/// Folders holding 1C:EDT installations: onec-core's list (EDT Start installations and the
/// 1C components folder; this crate knew only the second before the merge).
pub fn edt_roots() -> Vec<PathBuf> {
    onec_core::default_edt_roots()
}

fn exe_name(tool: Tool) -> String {
    onec_core::exe_name(tool.exe())
}

/// Installed EDTs that have `tool`, oldest first (discovery is onec-core's).
pub fn find_edts(roots: &[PathBuf], tool: Tool) -> Vec<Executable> {
    let mut found: Vec<Executable> = onec_core::find_edts(roots)
        .into_iter()
        .filter_map(|e| {
            let path = e.program(tool.exe())?;
            let version = e.version_parts().into_iter().map(|p| p as u32).collect();
            Some(Executable { path, version })
        })
        .collect();
    found.sort_by(|a, b| a.version.cmp(&b.version));
    found
}

fn matches(version: &Version, mask: &str) -> bool {
    let want: Vec<u32> = mask.split('.').filter_map(|x| x.parse().ok()).collect();
    version.starts_with(&want)
}

/// The executable for `tool`, from the newest installation matching `platform`
/// (for EDT tools the mask is the EDT version).
pub fn resolve(tool: Tool, platform: &VersionMask, target: &Target) -> Result<Executable> {
    if let Target::Distrobox(name) = target {
        return resolve_in_box(tool, platform, name);
    }
    match tool.home() {
        Home::Edt => find_edts(&edt_roots(), tool)
            .into_iter()
            .rev()
            .find(|e| matches(&e.version, platform))
            .ok_or_else(|| format!("1C:EDT {platform} с {} не найдена", tool.exe())),
        Home::Platform => {
            let platforms = find_platforms(&default_roots());
            let p = pick_platform(&platforms, platform)
                .ok_or_else(|| format!("платформа 1С {platform} не установлена"))?;
            beside(p, tool)
        }
    }
}

/// `tool` in the same folder as the platform's `1cv8`.
pub fn beside(p: &Platform, tool: Tool) -> Result<Executable> {
    let path = p.exe.with_file_name(exe_name(tool));
    path.is_file()
        .then(|| Executable {
            path: path.clone(),
            version: p.version.clone(),
        })
        .ok_or_else(|| format!("{} нет у платформы {}", tool.exe(), p.version_text()))
}

/// Inside a container only the standard Linux layout is looked at.
// shortcut: EDT is not looked up in containers, add when someone runs EDT in distrobox.
fn resolve_in_box(tool: Tool, platform: &str, name: &str) -> Result<Executable> {
    if tool.home() == Home::Edt {
        return Err("1C:EDT в distrobox не поддерживается".into());
    }
    let root = "/opt/1cv8/x86_64";
    let out = Command::new("distrobox")
        .args(["enter", name, "--", "ls", root])
        .output()
        .map_err(|e| format!("distrobox: {e}"))?;
    let mut versions: Vec<Version> = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .filter_map(|v| v.split('.').map(|p| p.parse().ok()).collect())
        .filter(|v: &Version| v.len() == 4 && matches(v, platform))
        .collect();
    versions.sort();
    let version = versions
        .pop()
        .ok_or_else(|| format!("в distrobox {name} нет платформы {platform}"))?;
    let dir = version
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(".");
    Ok(Executable {
        path: Path::new(root).join(dir).join(tool.exe()),
        version,
    })
}

/// The full argv: sandbox and container prefixes, the executable, its lead argument, the rest.
fn argv(spec: &RunSpec, exe: &Executable, out_file: Option<&Path>) -> Result<Vec<String>> {
    let mut cmd = Vec::new();
    if spec.sandbox {
        let run = std::env::var("ONEC_SANDBOX")
            .map_err(|_| "ONEC_SANDBOX (путь к tools/ui-sandbox/run.sh) не задан")?;
        cmd.extend([run, "--".into()]);
    }
    if let Target::Distrobox(name) = &spec.target {
        cmd.extend([
            "distrobox".into(),
            "enter".into(),
            name.clone(),
            "--".into(),
        ]);
    }
    cmd.push(exe.path.display().to_string());
    cmd.extend(spec.tool.lead().iter().map(|s| s.to_string()));
    cmd.extend(spec.args.iter().cloned());
    if let Some(f) = out_file {
        cmd.extend(["/Out".into(), f.display().to_string()]);
    }
    Ok(cmd)
}

fn command(spec: &RunSpec, cmd: &[String]) -> Command {
    let mut c = Command::new(&cmd[0]);
    c.args(&cmd[1..]);
    c.envs(spec.env.iter().map(|(k, v)| (k, v)));
    c
}

fn hide(text: &str, secrets: &[String]) -> String {
    secrets
        .iter()
        .filter(|s| !s.is_empty())
        .fold(text.to_string(), |t, s| t.replace(s.as_str(), "***"))
}

/// Starts a GUI tool detached: it outlives us.
pub fn spawn(spec: &RunSpec) -> Result<Child> {
    let exe = resolve(spec.tool, &spec.platform, &spec.target)?;
    let cmd = argv(spec, &exe, None)?;
    onec_core::spawn(&cmd, &spec.env).map_err(|e| hide(&e, &spec.secrets))
}

/// Runs a batch tool to the end, killing it after `timeout`. A non-zero exit is not an
/// error here: the caller reads `code` and `output`.
pub fn run(spec: &RunSpec, timeout: Duration) -> Result<RunResult> {
    let exe = resolve(spec.tool, &spec.platform, &spec.target)?;
    run_with(spec, &exe, timeout)
}

/// [`run`] with the executable already resolved.
pub fn run_with(spec: &RunSpec, exe: &Executable, timeout: Duration) -> Result<RunResult> {
    let out_dir = spec.out_log.then(std::env::temp_dir);
    let out_file = out_dir.map(|d| d.join(format!("onec-out-{}.txt", std::process::id())));
    let cmd = argv(spec, exe, out_file.as_deref())?;
    let mut child = command(spec, &cmd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{}: {e}", cmd[0]))?;
    // read both pipes while waiting, or a chatty tool blocks on a full pipe
    let pipes = [
        reader(
            child
                .stdout
                .take()
                .map(|p| Box::new(p) as Box<dyn Read + Send>),
        ),
        reader(
            child
                .stderr
                .take()
                .map(|p| Box::new(p) as Box<dyn Read + Send>),
        ),
    ];
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        if start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "{} не завершился за {} с",
                spec.tool.exe(),
                timeout.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let output: String = pipes
        .into_iter()
        .map(|p| p.join().unwrap_or_default())
        .collect();
    let out = out_file
        .map(|f| {
            let text = std::fs::read_to_string(&f).unwrap_or_default();
            let _ = std::fs::remove_file(f);
            text
        })
        .unwrap_or_default();
    Ok(RunResult {
        code: status.code().unwrap_or(-1),
        output: hide(&output, &spec.secrets),
        out: hide(&out, &spec.secrets),
    })
}

fn reader(pipe: Option<Box<dyn Read + Send>>) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut p) = pipe {
            let _ = p.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_table() {
        assert_eq!(Tool::by_name("designer"), Some(Tool::Designer));
        assert_eq!(Tool::by_name("1cedtcli"), Some(Tool::EdtCli));
        assert_eq!(Tool::by_name("nope"), None);
        assert_eq!(Tool::Designer.lead(), ["DESIGNER"]);
        assert!(Tool::Ibcmd.lead().is_empty());
        assert_eq!(Tool::ALL.len(), 11);
    }

    #[test]
    fn finds_edt() {
        let tmp = tempfile::tempdir().unwrap();
        for d in [
            "1c-edt-2025.1.3+5-x86_64",
            "1c-edt-2026.2.2+21-x86_64",
            "1c-edt-start-0.10.0+448-x86_64",
        ] {
            let dir = tmp.path().join(d);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(exe_name(Tool::EdtCli)), "").unwrap();
        }
        let found = find_edts(&[tmp.path().to_path_buf()], Tool::EdtCli);
        let versions: Vec<_> = found.iter().map(|e| e.version.clone()).collect();
        // merged: the build after `+` is the fourth part now (onec-core reads EDT folder names)
        assert_eq!(versions, [vec![2025, 1, 3, 5], vec![2026, 2, 2, 21]]);
        assert!(find_edts(&[tmp.path().to_path_buf()], Tool::Edt).is_empty());
    }

    #[test]
    fn argv_prefixes_and_out() {
        let exe = Executable {
            path: "/opt/1cv8/x86_64/8.5.1.1150/1cv8".into(),
            version: vec![8, 5, 1, 1150],
        };
        let mut spec = RunSpec::new(Tool::Designer, "8.5", vec!["/F/tmp/ib".into()]);
        spec.target = Target::Distrobox("box".into());
        let cmd = argv(&spec, &exe, Some(Path::new("/tmp/o.txt"))).unwrap();
        assert_eq!(
            cmd,
            [
                "distrobox",
                "enter",
                "box",
                "--",
                "/opt/1cv8/x86_64/8.5.1.1150/1cv8",
                "DESIGNER",
                "/F/tmp/ib",
                "/Out",
                "/tmp/o.txt"
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn runs_hides_secrets_and_times_out() {
        let exe = Executable {
            path: "/bin/sh".into(),
            version: vec![],
        };
        let mut spec = RunSpec::new(
            Tool::Ibcmd,
            "",
            vec!["-c".into(), "echo pass=s3cret; echo err >&2; exit 3".into()],
        );
        spec.secrets = vec!["s3cret".into()];
        let r = run_with(&spec, &exe, Duration::from_secs(10)).unwrap();
        assert_eq!(r.code, 3);
        assert_eq!(r.output, "pass=***\nerr\n");
        spec.args = vec!["-c".into(), "sleep 5".into()];
        assert!(run_with(&spec, &exe, Duration::from_millis(300)).is_err());
    }
}
