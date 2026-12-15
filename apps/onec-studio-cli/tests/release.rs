//! The real binary (`1C_Studio_cli release …`, 1C_Loader_cli before) against the mock site,
//! with its own data folder. Ported from 1C_Loader apps/onec-loader-cli/tests/cli.rs.

use onec_releases_mock::{PASSWORD, Server, USER};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn cli(home: &Path, srv: &Server, args: &[&str], stdin: &str) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_1C_Studio_cli"))
        .arg("release")
        .args(args)
        .env("ONEC_LOADER_HOME", home)
        .env("ONEC_LOADER_SITE", &srv.base)
        .env("ONEC_LOADER_PASSWORD", PASSWORD)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    c.wait_with_output().unwrap()
}

fn text(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

#[test]
fn full_flow() {
    let srv = Server::start();
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let dl = tmp.path().join("dl");

    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("settings.json"), r#"{"standard_roots": false}"#).unwrap();
    let o = cli(&home, &srv, &["config", "interval_ms=0", &format!("download_dir={}", dl.display())], "");
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("\"interval_ms\": 500"), "polite floor: {}", text(&o));

    let o = cli(&home, &srv, &["login", "-u", USER, "--password-stdin", "--no-remember"], "bad\n");
    assert!(!o.status.success());
    assert!(text(&o).contains("Неверный логин"), "{}", text(&o));

    let o = cli(&home, &srv, &["login", "-u", USER, "--password-stdin", "--no-remember"], &format!("{PASSWORD}\n"));
    assert!(o.status.success(), "{}", text(&o));

    let o = cli(&home, &srv, &["products", "--kind", "platform"], "");
    assert!(text(&o).contains("Platform83") && !text(&o).contains("Trade"), "{}", text(&o));

    let o = cli(&home, &srv, &["--json", "releases", "Trade"], "");
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["releases"][0]["version"], "11.5.20.84");

    let o = cli(&home, &srv, &["download", "DevelopmentTools10", "2024.2.6"], "");
    assert!(!o.status.success() && text(&o).contains("linux_x86_64.tar.gz"), "{}", text(&o));

    let o = cli(&home, &srv, &["download", "DevelopmentTools10", "2024.2.6", "-f", "*linux*"], "");
    assert!(o.status.success(), "{}", text(&o));
    let file = dl.join("DevelopmentTools10/2024.2.6/1c_edt_distr_offline_2024.2.6_7_linux_x86_64.tar.gz");
    assert!(file.is_file());

    let o = cli(&home, &srv, &["releases", "DevelopmentTools10"], "");
    assert!(text(&o).lines().any(|l| l.starts_with("2024.2.6") && l.contains("скачана")), "{}", text(&o));

    let o = cli(&home, &srv, &["--json", "local"], "");
    assert!(text(&o).contains("\"downloaded\""), "{}", text(&o));
    let settings = std::fs::read_to_string(home.join("settings.json")).unwrap();
    assert!(!settings.contains(PASSWORD));
}

/// `login -N … -P …` once, then no password is needed: it comes from the encrypted auth.json
/// (the keyring is switched off so the test never touches the real one).
#[test]
fn login_remembers_in_auth_file() {
    let srv = Server::start();
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("settings.json"), r#"{"standard_roots": false, "interval_ms": 0}"#).unwrap();
    let run = |args: &[&str], stdin: &str| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_1C_Studio_cli"))
        .arg("release")
            .args(args)
            .env("ONEC_LOADER_HOME", &home)
            .env("ONEC_LOADER_SITE", &srv.base)
            .env_remove("ONEC_LOADER_PASSWORD")
            .env("ONEC_LOADER_NO_KEYRING", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
        c.wait_with_output().unwrap()
    };

    let o = run(&["products"], "");
    assert!(!o.status.success() && text(&o).contains("Нужен вход"), "{}", text(&o));

    let o = run(&["--json", "login", "-N", USER, "-P", PASSWORD], "");
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("истории терминала"), "warns about shell history: {}", text(&o));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!((v["remembered"].as_bool(), v["stored"].as_str()), (Some(true), Some("file")));
    let raw = std::fs::read_to_string(home.join("auth.json")).unwrap();
    assert!(!raw.contains(PASSWORD));
    for f in ["settings.json", "catalog.json"] {
        assert!(!std::fs::read_to_string(home.join(f)).unwrap_or_default().contains(PASSWORD));
    }

    // Next run: no password asked, the saved one signs in.
    let o = run(&["products", "--refresh"], "");
    assert!(o.status.success() && text(&o).contains("Platform83"), "{}", text(&o));

    // Positional form and `-P -` (stdin) work too.
    let o = run(&["login", USER, PASSWORD], "");
    assert!(o.status.success(), "{}", text(&o));
    let o = run(&["login", "-N", USER, "-P", "-"], &format!("{PASSWORD}\n"));
    assert!(o.status.success() && !text(&o).contains("истории терминала"), "{}", text(&o));

    // A file from another machine does not open: asked to sign in again.
    std::fs::write(
        home.join("auth.json"),
        serde_json::to_vec(&onec_releases::secret::encrypt(USER, PASSWORD, "other-machine", "someone")).unwrap(),
    )
    .unwrap();
    let o = run(&["products", "--refresh"], "");
    assert!(!o.status.success() && text(&o).contains("войдите снова"), "{}", text(&o));

    let o = run(&["logout"], "");
    assert!(o.status.success() && !home.join("auth.json").exists(), "{}", text(&o));
}

/// `library add / list / default`, `move` between libraries.
#[test]
fn libraries_and_move() {
    let srv = Server::start();
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let (a, b) = (tmp.path().join("a"), tmp.path().join("b"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("settings.json"), format!(r#"{{"standard_roots": false, "download_dir": "{}"}}"#, a.display())).unwrap();
    std::fs::create_dir_all(a.join("Trade/11.5.20.84")).unwrap();
    std::fs::write(a.join("Trade/11.5.20.84/setup.zip"), vec![1u8; 4096]).unwrap();

    let o = cli(&home, &srv, &["library", "add", "Второй", &b.display().to_string()], "");
    assert!(o.status.success(), "{}", text(&o));
    let o = cli(&home, &srv, &["library", "list"], "");
    assert!(text(&o).contains("Основная (по умолчанию)") && text(&o).contains("11.5.20.84"), "{}", text(&o));

    let o = cli(&home, &srv, &["move", "Trade", "11.5.20.84", "--to", "Второй"], "");
    assert!(o.status.success(), "{}", text(&o));
    assert!(b.join("Trade/11.5.20.84/setup.zip").is_file() && !a.join("Trade").exists());

    let o = cli(&home, &srv, &["library", "default", "Второй"], "");
    assert!(o.status.success(), "{}", text(&o));
    let o = cli(&home, &srv, &["--json", "library"], "");
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v[1]["default"], true);
    assert_eq!(v[1]["releases"][0]["nick"], "Trade");
    let o = cli(&home, &srv, &["library", "remove", "Второй"], "");
    assert!(!o.status.success(), "default cannot be removed: {}", text(&o));
}

/// Download a configuration's setup.zip from the mock and `install` it into a templates folder.
#[test]
fn install_configuration_into_templates() {
    let srv = Server::start();
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let (dl, t) = (tmp.path().join("dl"), tmp.path().join("tmplts"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("settings.json"), format!(r#"{{"standard_roots": false, "interval_ms": 0, "download_dir": "{}", "templates_dir": "{}"}}"#, dl.display(), t.display())).unwrap();
    let o = cli(&home, &srv, &["login", "-N", USER, "--password-stdin", "--no-remember"], &format!("{PASSWORD}\n"));
    assert!(o.status.success(), "{}", text(&o));

    let o = cli(&home, &srv, &["install", "Trade", "11.5.20.84"], "");
    assert!(!o.status.success() && text(&o).contains("не скачан"), "{}", text(&o));

    let o = cli(&home, &srv, &["download", "Trade", "11.5.20.84", "-f", "*setup.zip"], "");
    assert!(o.status.success(), "{}", text(&o));
    let o = cli(&home, &srv, &["install", "Trade", "11.5.20.84"], "");
    assert!(o.status.success(), "{}", text(&o));
    assert!(t.join("1c/Trade/11_5_20_84/1cv8.cf").is_file(), "{}", text(&o));

    // The release now shows as installed (found among the templates).
    let o = cli(&home, &srv, &["--json", "releases", "Trade"], "");
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let r = v["releases"].as_array().unwrap().iter().find(|r| r["version"] == "11.5.20.84").unwrap().clone();
    assert_eq!((r["installed"].as_bool(), r["downloaded"].as_bool()), (Some(true), Some(true)), "{v}");

    let o = cli(&home, &srv, &["download", "Platform83", "8.3.25.1394", "-f", "deb64*"], "");
    assert!(o.status.success(), "{}", text(&o));
    let o = cli(&home, &srv, &["install", "Platform83", "8.3.25.1394"], "");
    assert!(!o.status.success() && text(&o).contains("установщик"), "{}", text(&o));
}

#[test]
fn bases_workspaces_folders() {
    let srv = Server::start();
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let list = tmp.path().join("1cestart/ibases.v8i");
    let base = tmp.path().join("base");
    let wsp = tmp.path().join("ws");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("1Cv8.1CD"), b"data").unwrap();
    std::fs::create_dir_all(wsp.join(".metadata")).unwrap();
    std::fs::write(home.join("settings.json"), r#"{"standard_roots": false}"#).unwrap();
    let o = cli(&home, &srv, &["config", &format!("ibases_path={}", list.display()), &format!("templates_dir={}", tmp.path().join("t").display())], "");
    assert!(o.status.success(), "{}", text(&o));

    let o = cli(&home, &srv, &["bases", "add", "Тест", "--file", base.to_str().unwrap(), "--folder", "/Проба"], "");
    assert!(o.status.success(), "{}", text(&o));
    let o = cli(&home, &srv, &["bases", "add", "Сервер", "--server", "srv01", "--base", "trade"], "");
    assert!(o.status.success(), "{}", text(&o));
    let o = cli(&home, &srv, &["--json", "bases"], "");
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["bases"][0]["folder"], "/Проба");
    assert_eq!(v["bases"][1]["location"], "srv01\\trade");

    let o = cli(&home, &srv, &["bases", "remove", "Тест"], "");
    assert!(!o.status.success() && text(&o).contains("--yes"), "{}", text(&o));
    let o = cli(&home, &srv, &["bases", "remove", "Тест", "--yes"], "");
    assert!(o.status.success(), "{}", text(&o));
    assert!(base.join("1Cv8.1CD").is_file());
    assert!(!text(&cli(&home, &srv, &["bases"], "")).contains("Тест"));
    let o = cli(&home, &srv, &["bases", "open", "Сервер"], "");
    assert!(!o.status.success() && text(&o).contains("платформа 1С не найдена"), "{}", text(&o));

    let o = cli(&home, &srv, &["workspaces", "add", wsp.to_str().unwrap()], "");
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&cli(&home, &srv, &["workspaces"], "")).contains("ws"));
    let o = cli(&home, &srv, &["workspaces", "remove", wsp.to_str().unwrap()], "");
    assert!(o.status.success() && wsp.is_dir(), "{}", text(&o));
    let o = cli(&home, &srv, &["--json", "workspaces"], "");
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap(), serde_json::json!([]));

    let o = cli(&home, &srv, &["folders"], "");
    assert!(o.status.success() && text(&o).contains("tmplts"), "{}", text(&o));
}

#[test]
fn old_onec_get_variables_still_work() {
    let srv = Server::start();
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("old-home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("settings.json"), r#"{"standard_roots": false, "interval_ms": 700}"#).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_1C_Studio_cli"))
        .arg("release")
        .args(["config"])
        .env_remove("ONEC_LOADER_HOME")
        .env("ONEC_GET_HOME", &home)
        .env("ONEC_GET_SITE", &srv.base)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("\"interval_ms\": 700") && text(&o).contains("old-home"), "{}", text(&o));
}
