//! `1C_Studio_cli base …`: the launcher's terminal commands `list`, `run`, `convert`, `mcp`.
//! Ported from 1C_Launcher apps/onec-launcher-cli/src/lib.rs.

use onec_core::{
    Look, Mode, build_command, default_roots, find_platforms, look_env, parse_ibases,
    pick_platform, spawn, taxi_kiosk,
};
use std::path::PathBuf;

pub const USAGE: &str = "[--ibases FILE] [list | run NAME [--designer] [--user U] | convert SRC [DST] | mcp]\n`list` shows infobases and the platform each opens with; `mcp` serves MCP over stdio;\n`convert` turns a cf/cfe/epf/erf file into a 1C:EDT project folder or back.";

/// What the command line asks for, after `--ibases FILE` has been taken out.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// No command: the window binary opens its window, the CLI prints usage.
    None,
    List,
    Run {
        name: String,
        designer: bool,
        user: String,
    },
    Convert {
        src: PathBuf,
        dst: Option<PathBuf>,
    },
    Mcp,
    Help,
}

/// Parses arguments (without the program name). Returns the `--ibases` file separately so
/// the caller decides how to apply it.
pub fn parse(args: &[String]) -> Result<(Command, Option<PathBuf>), String> {
    let mut args = args.to_vec();
    let mut ibases = None;
    if let Some(i) = args.iter().position(|a| a == "--ibases") {
        let file = args.get(i + 1).ok_or("--ibases needs a file")?;
        ibases = Some(PathBuf::from(file));
        args.drain(i..=i + 1);
    }
    let cmd = match args.first().map(String::as_str) {
        None => Command::None,
        Some("-h" | "--help" | "help") => Command::Help,
        Some("list") => Command::List,
        Some("mcp") => Command::Mcp,
        Some("run") => {
            let rest = &args[1..];
            let name = rest.first().ok_or("run needs an infobase name")?.clone();
            let user = rest
                .iter()
                .position(|a| a == "--user")
                .map(|i| rest.get(i + 1).cloned().ok_or("--user needs a name"))
                .transpose()?
                .unwrap_or_default();
            Command::Run {
                name,
                designer: rest.iter().any(|a| a == "--designer"),
                user,
            }
        }
        Some("convert") => {
            let src = args.get(1).ok_or("convert needs a source")?;
            Command::Convert {
                src: PathBuf::from(src),
                dst: args.get(2).map(PathBuf::from),
            }
        }
        Some(other) => return Err(format!("unknown command: {other}")),
    };
    Ok((cmd, ibases))
}

/// Runs a terminal command. `Command::None` and `Command::Help` are the caller's business.
pub fn execute(cmd: Command, ibases: Option<PathBuf>) -> Result<(), String> {
    let ibases = ibases
        .or_else(|| std::env::var_os("ONEC_IBASES").map(PathBuf::from))
        .unwrap_or_else(onec_core::default_ibases);
    match cmd {
        Command::List => list(&ibases),
        Command::Run {
            name,
            designer,
            user,
        } => run(&ibases, &name, designer, &user),
        Command::Convert { src, dst } => convert(&src, dst.as_deref()),
        Command::Mcp => mcp(),
        Command::None | Command::Help => Ok(()),
    }
}

fn list(ibases: &std::path::Path) -> Result<(), String> {
    let platforms = find_platforms(&default_roots());
    for b in parse_ibases(ibases)? {
        let ver = pick_platform(&platforms, &b.version)
            .map_or("платформа не найдена".into(), |p| {
                p.version_text()
            });
        println!("{:<24} {:<30} {ver}", b.folder, b.name);
    }
    Ok(())
}

#[allow(clippy::zombie_processes)] // 1C outlives us by design; this process exits right after
fn run(ibases: &std::path::Path, name: &str, designer: bool, user: &str) -> Result<(), String> {
    let bases = parse_ibases(ibases)?;
    let ib = bases
        .iter()
        .find(|b| b.name == name)
        .ok_or_else(|| format!("База не найдена: {name}"))?;
    let platforms = find_platforms(&default_roots());
    let p = pick_platform(&platforms, &ib.version).ok_or_else(|| {
        format!(
            "Платформа {} не установлена",
            if ib.version.is_empty() {
                "любой версии"
            } else {
                &ib.version
            }
        )
    })?;
    let mode = if designer {
        Mode::Designer
    } else {
        Mode::Enterprise
    };
    // the launcher's defaults: Taxi in kiosk mode, dark rounded look
    let mut ib = ib.clone();
    if mode == Mode::Enterprise {
        ib.params = taxi_kiosk(&ib.params);
    }
    let cmd = build_command(p, &ib, mode, user)?;
    let env = look_env(Look::Dark, true, 100, false, None);
    spawn(&cmd, &env)?;
    Ok(())
}

/// `convert x.epf [dir]` -> EDT project, `convert dir [x.epf]` -> binary; steps go to stderr.
/// ST-4: a direction the converter has ready (`epf2edt`, `edt2cfe`…) runs in onec-convert, without the platform
/// and EDT (ST-25: all of them, `edt2cf` too); a direction not ready would still go through ibcmd + 1cedtcli (onec-runner).
fn convert(src: &std::path::Path, dst: Option<&std::path::Path>) -> Result<(), String> {
    let job = onec_runner::Job::from_paths(src, dst)?;
    let name = direction(&job)?;
    if onec_convert::api::is_ready(&name) {
        let (from, to) = match &job {
            onec_runner::Job::ToEdt { file, project } => (file, project),
            onec_runner::Job::FromEdt { project, file } => (project, file),
        };
        eprintln!("> {name} (onec-convert, без платформы): {} → {}", from.display(), to.display());
        onec_convert::api::convert(&name, from, to).map_err(|e| format!("{e:#}"))?;
        println!("{}", job.output().display());
        return Ok(());
    }
    let out = onec_runner::convert(&job, |step| eprintln!("> {step}"))?;
    println!("{}", out.display());
    Ok(())
}

/// The converter's name of the job's direction: `epf2edt`, `edt2cf`…
pub fn direction(job: &onec_runner::Job) -> Result<String, String> {
    Ok(match job {
        onec_runner::Job::ToEdt { file, .. } => format!("{}2edt", onec_runner::Kind::of_file(file)?.ext()),
        onec_runner::Job::FromEdt { project, .. } => format!("edt2{}", onec_runner::Kind::of_project(project)?.ext()),
    })
}

/// MCP over stdio for AI agents (tools live in onec-mcp). stdout belongs to the protocol.
fn mcp() -> Result<(), String> {
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    runtime
        .block_on(onec_mcp::serve_stdio())
        .map_err(|e| e.to_string())
}
