//! `1C_Studio_cli base …` (1C_Launcher_cli before). Ported from 1C_Launcher apps/onec-launcher-cli/tests/cli.rs.
use onec_studio_cli::base::{Command, parse};
use std::path::PathBuf;
use std::process::Command as Proc;

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn no_args_is_none() {
    assert_eq!(parse(&[]).unwrap(), (Command::None, None));
}

#[test]
fn ibases_flag_is_taken_out_anywhere() {
    let (cmd, ib) = parse(&args(&["list", "--ibases", "/x/ibases.v8i"])).unwrap();
    assert_eq!(cmd, Command::List);
    assert_eq!(ib, Some(PathBuf::from("/x/ibases.v8i")));
    let (cmd, _) = parse(&args(&["--ibases", "f", "mcp"])).unwrap();
    assert_eq!(cmd, Command::Mcp);
}

#[test]
fn run_with_designer_and_user() {
    let (cmd, _) = parse(&args(&[
        "run",
        "Buxgalteriya",
        "--designer",
        "--user",
        "Admin",
    ]))
    .unwrap();
    assert_eq!(
        cmd,
        Command::Run {
            name: "Buxgalteriya".into(),
            designer: true,
            user: "Admin".into()
        }
    );
}

#[test]
fn convert_with_and_without_destination() {
    let (cmd, _) = parse(&args(&["convert", "a.epf"])).unwrap();
    assert_eq!(
        cmd,
        Command::Convert {
            src: "a.epf".into(),
            dst: None
        }
    );
    let (cmd, _) = parse(&args(&["convert", "a.epf", "out"])).unwrap();
    assert_eq!(
        cmd,
        Command::Convert {
            src: "a.epf".into(),
            dst: Some("out".into())
        }
    );
}

#[test]
fn errors() {
    assert!(parse(&args(&["bogus"])).is_err());
    assert!(parse(&args(&["run"])).is_err());
    assert!(parse(&args(&["run", "A", "--user"])).is_err());
    assert!(parse(&args(&["convert"])).is_err());
    assert!(parse(&args(&["list", "--ibases"])).is_err());
    assert_eq!(parse(&args(&["--help"])).unwrap().0, Command::Help);
}

fn cli() -> Proc {
    let mut p = Proc::new(env!("CARGO_BIN_EXE_1C_Studio_cli"));
    p.arg("base");
    p
}

#[test]
fn binary_lists_infobases_from_file() {
    let tmp = tempfile::tempdir().unwrap();
    let f = tmp.path().join("ibases.v8i");
    std::fs::write(
        &f,
        "\u{feff}[Buxgalteriya]\nConnect=File=\"/b/buh\";\nFolder=/Ish\nVersion=8.3\n",
    )
    .unwrap();
    let out = cli()
        .args(["--ibases"])
        .arg(&f)
        .arg("list")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.contains("Buxgalteriya") && text.contains("/Ish"),
        "{text}"
    );
}

#[test]
fn binary_usage_and_bad_command() {
    let out = cli().output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("1C_Studio_cli base "));
    let out = cli().arg("bogus").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

/// ST-4: `base convert` picks the converter's direction from the paths; ready ones run without the platform.
#[test]
fn convert_direction_and_readiness() {
    use onec_studio_cli::base::direction;
    let tmp = tempfile::tempdir().unwrap();
    let epf = tmp.path().join("x.epf");
    std::fs::write(&epf, b"").unwrap();
    let job = onec_runner::Job::from_paths(&epf, None).unwrap();
    assert_eq!(direction(&job).unwrap(), "epf2edt");
    let proj = tmp.path().join("cfg");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(proj.join(".project"), "<nature>com._1c.g5.v8.dt.core.V8ConfigurationNature</nature>").unwrap();
    let job = onec_runner::Job::from_paths(&proj, None).unwrap();
    assert_eq!(direction(&job).unwrap(), "edt2cf");
    assert!(onec_convert::api::is_ready("epf2edt"));
    assert!(onec_convert::api::is_ready("edt2cf")); // ST-25: own .cf build, no ibcmd
    assert!(!onec_convert::api::is_ready("nonsense"));
}
