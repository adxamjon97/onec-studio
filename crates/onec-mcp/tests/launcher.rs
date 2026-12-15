//! Same cases as the former Python tests/test_mcp.py.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use onec_mcp::launcher::Launcher;
use onec_mcp::server::*;
use rmcp::handler::server::wrapper::Parameters;
use serde_json::Value;

type Calls = Arc<Mutex<Vec<Vec<String>>>>;

fn env(t: &Path) -> (OnecMcp, Calls) {
    let ib = t.join("ibases.v8i");
    fs::write(
        &ib,
        "[Папка]\nFolder=/\n[Бухгалтерия]\nConnect=File=\"/b/buh\";\nFolder=/Рабочие\nVersion=8.5\n\
         [Старая]\nConnect=File=\"/b/old\";\nFolder=/Архив\nVersion=8.3\n",
    )
    .unwrap();
    let roots = t.join("1cv8");
    let ver = roots.join("8.5.4.2072");
    fs::create_dir_all(ver.join("bin")).unwrap();
    // both layouts, so the test passes on Linux and Windows
    fs::write(ver.join("1cv8"), "").unwrap();
    fs::write(ver.join("bin").join("1cv8.exe"), "").unwrap();
    let calls: Calls = Arc::default();
    let c = calls.clone();
    let launcher = Launcher {
        ibases: Some(ib),
        roots: vec![roots],
        spawn: Arc::new(move |cmd| {
            c.lock().unwrap().push(cmd.to_vec());
            Ok(42)
        }),
    };
    (OnecMcp::with_launcher(t.join("work"), launcher), calls)
}

fn j(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

async fn bases(s: &OnecMcp, q: &str) -> Vec<Value> {
    let r = s
        .list_infobases(Parameters(InfobasesArgs { query: q.into() }))
        .await
        .unwrap();
    j(r).as_array().unwrap().clone()
}

#[tokio::test]
async fn lists_infobases_and_platforms() {
    let t = tempfile::tempdir().unwrap();
    let (s, _) = env(t.path());
    let rows = bases(&s, "").await;
    let got: Vec<(&str, &Value)> = rows
        .iter()
        .map(|r| (r["name"].as_str().unwrap(), &r["platform"]))
        .collect();
    assert_eq!(
        got,
        vec![
            ("Бухгалтерия", &Value::from("8.5.4.2072")),
            ("Старая", &Value::Null)
        ]
    );
    assert_eq!(rows[0]["connect"]["File"], "/b/buh");
    assert_eq!(rows[0]["wanted_version"], "8.5");
    let archived = bases(&s, "архив").await;
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0]["name"], "Старая");
    let p = j(s.list_platforms().await.unwrap());
    assert_eq!(p[0]["version"], "8.5.4.2072");
    assert_eq!(p[0]["has_ibcmd"], true);
}

#[tokio::test]
async fn launches_designer() {
    let t = tempfile::tempdir().unwrap();
    let (s, calls) = env(t.path());
    let r = s
        .launch_infobase(Parameters(LaunchArgs {
            name: "Бухгалтерия".into(),
            mode: "designer".into(),
            user: "Admin".into(),
        }))
        .await
        .unwrap();
    assert_eq!(
        j(r),
        serde_json::json!({"started": true, "pid": 42, "platform": "8.5.4.2072", "mode": "designer"})
    );
    let calls = calls.lock().unwrap();
    assert_eq!(calls[0][1..], ["DESIGNER", "/F\"/b/buh\"", "/N\"Admin\""]);
}

#[tokio::test]
async fn enterprise_starts_in_taxi_kiosk() {
    let t = tempfile::tempdir().unwrap();
    let (s, calls) = env(t.path());
    s.launch_infobase(Parameters(LaunchArgs {
        name: "Бухгалтерия".into(),
        mode: "".into(),
        user: "".into(),
    }))
    .await
    .unwrap();
    let calls = calls.lock().unwrap();
    assert_eq!(
        calls[0][1..],
        [
            "ENTERPRISE",
            "/F\"/b/buh\"",
            "/iTaxi",
            "/MainWindowMode",
            "Kiosk"
        ]
    );
}

#[tokio::test]
async fn launch_errors_start_nothing() {
    let t = tempfile::tempdir().unwrap();
    let (s, calls) = env(t.path());
    let launch = |name: &str, mode: &str, user: &str| {
        s.launch_infobase(Parameters(LaunchArgs {
            name: name.into(),
            mode: mode.into(),
            user: user.into(),
        }))
    };
    assert!(
        launch("Нет такой", "", "")
            .await
            .unwrap_err()
            .contains("not found")
    );
    assert!(
        launch("Старая", "", "")
            .await
            .unwrap_err()
            .contains("no installed platform")
    );
    assert!(
        launch("Бухгалтерия", "", "x\" /Execute \"evil.epf")
            .await
            .unwrap_err()
            .contains("кавычка") // onec-core speaks Russian since the merge (was "quote")
    );
    assert!(
        launch("Бухгалтерия", "debug", "")
            .await
            .unwrap_err()
            .contains("mode")
    );
    assert!(calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn adds_base_and_changes_settings() {
    let t = tempfile::tempdir().unwrap();
    let (s, _) = env(t.path());
    let add = |name: &str, folder: &str, server: &str, base: &str, group: &str| {
        s.add_infobase(Parameters(AddArgs {
            name: name.into(),
            folder_path: folder.into(),
            server: server.into(),
            server_base: base.into(),
            group: group.into(),
        }))
    };
    let r = j(add("Сервер", "", "srv01:1541", "db", "Прод").await.unwrap());
    assert_eq!(r["connect"], "Srvr=\"srv01:1541\";Ref=\"db\";");
    assert!(
        add("Сервер", "/x", "", "", "")
            .await
            .unwrap_err()
            .contains("уже есть") // onec-core speaks Russian since the merge (was "exists")
    );
    assert!(t.path().join("ibases.v8i.bak").exists());

    let set = |name: &str, v: &str, c: &str| {
        s.set_launch_settings(Parameters(SettingsArgs {
            name: name.into(),
            platform_version: v.into(),
            client: c.into(),
        }))
    };
    set("Старая", "8.5", "ThinClient").await.unwrap();
    let row = bases(&s, "")
        .await
        .into_iter()
        .find(|b| b["name"] == "Старая")
        .unwrap();
    assert_eq!(
        (&row["platform"], &row["client"]),
        (&Value::from("8.5.4.2072"), &Value::from("ThinClient"))
    );
    assert!(set("Старая", "8.5; rm", "Auto").await.is_err());
    assert!(set("Старая", "8.5", "Web").await.is_err());
    let prod = bases(&s, "прод").await;
    assert_eq!(prod[0]["name"], "Сервер");
}
