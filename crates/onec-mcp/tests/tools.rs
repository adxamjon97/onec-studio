//! ST-6, one MCP server: the converter, .1CD and releases tools. `tools/list` over the real protocol, then each
//! new tool on a small fixture.

#[path = "../../onec-1cd/tests/common/mod.rs"]
mod common;

use std::fs;
use std::path::{Path, PathBuf};

use onec_mcp::server::*;
use rmcp::ServiceExt;
use rmcp::handler::server::wrapper::Parameters;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const NEW_TOOLS: &[&str] = &[
    "list_check_rules",
    "get_rule_doc",
    "list_conversions",
    "convert",
    "onecd_info",
    "onecd_tables",
    "onecd_schema",
    "onecd_rows",
    "onecd_modules",
    "onecd_check",
    "onecd_save_cf",
    "onecd_export_table",
    "releases_products",
    "releases_versions",
    "releases_files",
    "releases_local",
    "releases_libraries",
];

const OLD_TOOLS: &[&str] = &[
    "list_infobases",
    "list_platforms",
    "launch_infobase",
    "add_infobase",
    "set_launch_settings",
    "workspace_list",
    "workspace_attach",
    "list_metadata",
    "get_object",
    "read_module",
    "search_code",
    "find_method",
    "read_form",
    "check_code",
    "get_complexity",
];

fn j(s: Result<String, String>) -> Value {
    serde_json::from_str(&s.unwrap()).unwrap()
}

fn server(t: &Path) -> OnecMcp {
    OnecMcp::new(t.join("work")).with_releases_home(t.join("releases"))
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// One JSON-RPC exchange over the stdio protocol, as a client sees it.
#[tokio::test]
async fn tools_list_over_the_protocol_has_every_tool() {
    let t = tempfile::tempdir().unwrap();
    let (client, srv) = tokio::io::duplex(1 << 20);
    let mcp = server(t.path());
    tokio::spawn(async move {
        if let Ok(running) = mcp.serve(srv).await {
            let _ = running.waiting().await;
        }
    });
    let (r, mut w) = tokio::io::split(client);
    let mut lines = BufReader::new(r).lines();
    let send = |v: Value| format!("{v}\n");
    w.write_all(
        send(
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "test", "version": "0"}}}),
        )
        .as_bytes(),
    )
    .await
    .unwrap();
    let init: Value = serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
    assert_eq!(init["id"], 1);
    for v in [
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
               "params": {"name": "list_conversions", "arguments": {}}}),
    ] {
        w.write_all(send(v).as_bytes()).await.unwrap();
    }
    let (mut list, mut call) = (Value::Null, Value::Null);
    while list.is_null() || call.is_null() {
        let v: Value = serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
        match v["id"].as_i64() {
            Some(2) => list = v,
            Some(3) => call = v,
            _ => {}
        }
    }
    let names: Vec<&str> = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    for n in NEW_TOOLS.iter().chain(OLD_TOOLS) {
        assert!(names.contains(n), "tools/list has no {n}: {names:?}");
    }
    assert_eq!(names.len(), NEW_TOOLS.len() + OLD_TOOLS.len());
    let text = call["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("\"cf2xml\""), "{text}");
    // the same list the server keeps
    let mut all: Vec<String> = names.iter().map(|s| s.to_string()).collect();
    all.sort();
    assert_eq!(server(t.path()).tool_names(), all);
}

// --- converter ---

fn tool_xml() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../onec-convert/tests/fixtures/tool-xml")
}

#[tokio::test]
async fn converts_into_new_paths_only() {
    let t = tempfile::tempdir().unwrap();
    let m = server(t.path());
    let dirs = j(m.list_conversions().await);
    assert!(
        dirs.as_array()
            .unwrap()
            .iter()
            .any(|d| d["name"] == "xml2epf" && d["ready"] == true)
    );

    let epf = t.path().join("tool.epf");
    let conv = |direction: &str, src: &Path, dst: &Path| {
        m.convert(Parameters(ConvertArgs {
            direction: direction.into(),
            src: s(src),
            dst: s(dst),
        }))
    };
    let r = j(conv("xml2epf", &tool_xml(), &epf).await);
    assert_eq!(r["files"], 1);
    assert!(fs::metadata(&epf).unwrap().len() > 1000);

    // never over an existing file or into a full folder; relative paths and unknown directions refused
    let again = conv("xml2epf", &tool_xml(), &epf).await.unwrap_err();
    assert!(again.contains("already exists"), "{again}");
    assert!(
        conv("epf2xml", &epf, &tool_xml())
            .await
            .unwrap_err()
            .contains("not empty")
    );
    assert!(
        conv("xml2epf", &tool_xml(), Path::new("rel.epf"))
            .await
            .unwrap_err()
            .contains("absolute")
    );
    assert!(
        conv("xml2zip", &tool_xml(), &t.path().join("x"))
            .await
            .unwrap_err()
            .contains("xml2zip")
    );

    // and back into a new folder
    let back = t.path().join("back");
    let r = j(conv("epf2xml", &epf, &back).await);
    assert!(r["files"].as_u64().unwrap() > 3, "{r}");
    assert!(back.read_dir().unwrap().next().is_some());
}

#[tokio::test]
async fn check_rules_and_their_docs() {
    let t = tempfile::tempdir().unwrap();
    let m = server(t.path());
    let rules = j(m
        .list_check_rules(Parameters(RulesArgs {
            query: "cognitive".into(),
            dir: String::new(),
        }))
        .await);
    let keys: Vec<&str> = rules
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap())
        .collect();
    assert!(keys.contains(&"CognitiveComplexity"), "{keys:?}");
    let all = j(m
        .list_check_rules(Parameters(RulesArgs {
            query: String::new(),
            dir: String::new(),
        }))
        .await);
    assert!(all.as_array().unwrap().len() > keys.len());

    let doc = j(m
        .get_rule_doc(Parameters(RuleDocArgs {
            key: "CognitiveComplexity".into(),
        }))
        .await);
    assert!(!doc["doc"].as_str().unwrap().is_empty());
    assert!(
        m.get_rule_doc(Parameters(RuleDocArgs {
            key: "NoSuchRule".into()
        }))
        .await
        .is_err()
    );
}

// --- .1CD ---

fn sample_base(t: &Path) -> String {
    let p = t.join("sample.1CD");
    common::sample(&p, true, 4096, 10);
    s(&p)
}

/// A base whose CONFIG holds a catalog with an object module (as in onec-1cd's tests/modules.rs).
fn modules_base(t: &Path) -> String {
    use common::*;
    use onec_1cd::config::{StoredFile, write_container};
    const CONF: &str = "cccccccc-0000-0000-0000-000000000001";
    const CAT: &str = "cccccccc-0000-0000-0000-000000000002";
    const CATALOGS: &str = "cf4abea6-37b2-11d4-940f-008048da11f9";
    let module = {
        let e = |name: &str, data: &[u8]| StoredFile {
            name: name.into(),
            created: [2026, 12, 10, 0, 0, 0],
            modified: [2026, 12, 10, 0, 0, 0],
            data: data.to_vec(),
        };
        let text = [
            &[0xEF, 0xBB, 0xBF][..],
            "Процедура ПередЗаписью(Отказ)\r\nКонецПроцедуры".as_bytes(),
        ]
        .concat();
        let mut out = Vec::new();
        write_container(&mut out, &[e("info", b"{3,1,0,\"\",0}"), e("text", &text)]).unwrap();
        out
    };
    let conf = format!("\u{feff}{{3,{{{CATALOGS},1,{CAT}}}}}");
    let cat = format!("\u{feff}{{1,{{0,0,{CAT}}},\"Товары\"}}");
    let config = files_table(
        "CONFIG",
        &[
            (
                "root",
                deflate(format!("\u{feff}{{2,{CONF},}}").as_bytes()),
                0,
            ),
            (CONF, deflate(conf.as_bytes()), 0),
            (CAT, deflate(cat.as_bytes()), 0),
            (&format!("{CAT}.0"), deflate(&module), 0),
        ],
    );
    let p = t.join("modules.1CD");
    Builder::new(true, 4096).finish(vec![config, goods_table(1)], &p);
    s(&p)
}

#[tokio::test]
async fn onecd_reads_a_base() {
    let t = tempfile::tempdir().unwrap();
    let m = server(t.path());
    let file = sample_base(t.path());

    let info = j(m
        .onecd_info(Parameters(OnecdArgs { file: file.clone() }))
        .await);
    assert_eq!(info["format"], "8.3.8");
    assert_eq!(info["tables"], 3);
    assert_eq!(info["page_size"], 4096);

    let tables = j(m
        .onecd_tables(Parameters(OnecdTablesArgs {
            file: file.clone(),
            query: "товары".into(),
            names: true,
        }))
        .await);
    assert_eq!(
        tables,
        json!([{"name": "_Reference7", "records": 10, "title": "Справочник.Товары"}])
    );

    // by its 1C name
    let schema = j(m
        .onecd_schema(Parameters(OnecdTableArgs {
            file: file.clone(),
            table: "Справочник.Товары".into(),
        }))
        .await);
    assert_eq!(schema["name"], "_Reference7");
    let fld8 = schema["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "_FLD8")
        .unwrap();
    assert_eq!(
        (&fld8["type"], &fld8["title"]),
        (&json!("N"), &json!("Количество"))
    );

    let rows = j(m
        .onecd_rows(Parameters(OnecdRowsArgs {
            file: file.clone(),
            table: "_Reference7".into(),
            find: "весна".into(),
            limit: 0,
        }))
        .await);
    assert_eq!(rows["total"], 1);
    assert_eq!(rows["rows"][0]["slot"], 2);
    assert_eq!(rows["rows"][0]["values"]["_FLD8"], "-3.05");
    let all = j(m
        .onecd_rows(Parameters(OnecdRowsArgs {
            file: file.clone(),
            table: "_Reference7".into(),
            find: String::new(),
            limit: 3,
        }))
        .await);
    assert_eq!(
        (all["total"].as_u64(), all["rows"].as_array().unwrap().len()),
        (Some(9), 3)
    ); // record 4 is deleted

    let check = j(m
        .onecd_check(Parameters(OnecdCheckArgs {
            file: file.clone(),
            deep: true,
        }))
        .await);
    assert_eq!(check["errors"], 0, "{check}");
    assert_eq!(check["tables_damaged"], 0);

    let missing = m
        .onecd_info(Parameters(OnecdArgs {
            file: s(&t.path().join("none.1CD")),
        }))
        .await
        .unwrap_err();
    assert!(missing.contains("no such file"), "{missing}");
    assert!(
        m.onecd_schema(Parameters(OnecdTableArgs {
            file: file.clone(),
            table: "_NoSuch".into(),
        }))
        .await
        .unwrap_err()
        .contains("no table")
    );
}

#[tokio::test]
async fn onecd_writes_only_new_files() {
    let t = tempfile::tempdir().unwrap();
    let m = server(t.path());
    let file = sample_base(t.path());
    let before = fs::read(&file).unwrap();

    let cf = t.path().join("base.cf");
    let r = j(m
        .onecd_save_cf(Parameters(OnecdCfArgs {
            file: file.clone(),
            out: s(&cf),
            save: false,
        }))
        .await);
    assert_eq!(r["files"], 4);
    assert_eq!(&fs::read(&cf).unwrap()[..4], &0x7fff_ffffu32.to_le_bytes());
    assert!(
        m.onecd_save_cf(Parameters(OnecdCfArgs {
            file: file.clone(),
            out: s(&cf),
            save: false,
        }))
        .await
        .unwrap_err()
        .contains("already exists")
    );

    let csv = t.path().join("goods.csv");
    let r = j(m
        .onecd_export_table(Parameters(OnecdExportArgs {
            file: file.clone(),
            table: "_Reference7".into(),
            out: s(&csv),
        }))
        .await);
    assert_eq!(r["rows"], 9);
    let text = fs::read_to_string(&csv).unwrap();
    assert!(text.contains("Количество (_FLD8)"), "{text}");
    for bad in [
        s(&t.path().join("goods.txt")),
        "goods.csv".into(),
        file.clone(),
    ] {
        assert!(
            m.onecd_export_table(Parameters(OnecdExportArgs {
                file: file.clone(),
                table: "_Reference7".into(),
                out: bad.clone(),
            }))
            .await
            .is_err(),
            "{bad}"
        );
    }
    assert_eq!(
        fs::read(&file).unwrap(),
        before,
        "the base is never written"
    );
}

#[tokio::test]
async fn onecd_lists_and_shows_modules() {
    let t = tempfile::tempdir().unwrap();
    let m = server(t.path());
    let file = modules_base(t.path());
    let list = j(m
        .onecd_modules(Parameters(OnecdModulesArgs {
            file: file.clone(),
            save: false,
            query: "модуль объекта".into(),
            show: String::new(),
        }))
        .await);
    assert_eq!(list["total"], 1, "{list}");
    let title = list["modules"][0].as_str().unwrap().to_string();
    assert!(title.ends_with(".Модуль объекта"), "{title}");

    let shown = j(m
        .onecd_modules(Parameters(OnecdModulesArgs {
            file: file.clone(),
            save: false,
            query: String::new(),
            show: title,
        }))
        .await);
    assert_eq!(
        shown["text"],
        "Процедура ПередЗаписью(Отказ)\r\nКонецПроцедуры"
    );
    assert!(
        m.onecd_modules(Parameters(OnecdModulesArgs {
            file,
            save: false,
            query: String::new(),
            show: "Нет.Такого".into(),
        }))
        .await
        .unwrap_err()
        .contains("no module")
    );
}

// --- releases ---

/// A loader data folder: settings (own folders only), a cached catalog, one installed platform, one download.
fn releases_home(t: &Path) {
    let home = t.join("releases");
    let (pl, dl) = (t.join("pl"), t.join("dl"));
    fs::create_dir_all(pl.join("8.3.25.1394")).unwrap();
    fs::write(pl.join("8.3.25.1394/1cv8"), "").unwrap();
    fs::create_dir_all(dl.join("Platform83/8.3.27.1606")).unwrap();
    fs::write(dl.join("Platform83/8.3.27.1606/deb64.tar.gz"), "x").unwrap();
    fs::create_dir_all(&home).unwrap();
    fs::write(
        home.join("settings.json"),
        json!({"standard_roots": false, "download_dir": s(&dl), "platform_roots": [s(&pl)],
               "templates_dir": s(&t.join("tmplts")), "site": "http://127.0.0.1:9"})
        .to_string(),
    )
    .unwrap();
    let file = |name: &str| json!({"path": format!("Platform/8_3_27_1606/{name}"), "name": name, "title": name});
    fs::write(
        home.join("catalog.json"),
        json!({
            "updated": "2026-12-25T10:00:00Z",
            "products": [
                {"nick": "Platform83", "name": "Технологическая платформа 8.3", "kind": "platform"},
                {"nick": "Trade110", "name": "Управление торговлей 11", "kind": "config"}
            ],
            "releases": {"Platform83": {"updated": "2026-12-25T10:00:00Z", "items": [
                {"version": "8.3.27.1606", "date": "01.12.26"},
                {"version": "8.3.25.1394", "date": "01.06.25"},
                {"version": "8.3.24.1000"}
            ]}},
            "files": {"Platform83@8.3.27.1606": {"updated": "2026-12-25T10:00:00Z", "items": [
                file("deb64.tar.gz"), file("windows64.zip")
            ]}}
        })
        .to_string(),
    )
    .unwrap();
}

#[tokio::test]
async fn releases_from_the_cache_and_this_computer() {
    let t = tempfile::tempdir().unwrap();
    releases_home(t.path());
    let m = server(t.path());

    let p = j(m
        .releases_products(Parameters(ProductsArgs {
            query: String::new(),
            kind: "config".into(),
        }))
        .await);
    assert_eq!(p["products"].as_array().unwrap().len(), 1);
    assert_eq!(p["products"][0]["nick"], "Trade110");
    assert!(
        m.releases_products(Parameters(ProductsArgs {
            query: String::new(),
            kind: "car".into(),
        }))
        .await
        .is_err()
    );

    let v = j(m
        .releases_versions(Parameters(VersionsArgs {
            nick: "Platform83".into(),
            limit: 2,
        }))
        .await);
    assert_eq!(v["total"], 3);
    let r = v["releases"].as_array().unwrap();
    assert_eq!(r.len(), 2);
    assert_eq!(
        (&r[0]["version"], &r[0]["downloaded"], &r[0]["installed"]),
        (&json!("8.3.27.1606"), &json!(true), &json!(false))
    );
    assert_eq!(
        (&r[1]["version"], &r[1]["installed"]),
        (&json!("8.3.25.1394"), &json!(true))
    );
    let not_cached = m
        .releases_versions(Parameters(VersionsArgs {
            nick: "Trade110".into(),
            limit: 0,
        }))
        .await
        .unwrap_err();
    assert!(
        not_cached.contains("1studio-cli release releases Trade110"),
        "{not_cached}"
    );

    let f = j(m
        .releases_files(Parameters(FilesArgs {
            nick: "Platform83".into(),
            version: "8.3.27.1606".into(),
        }))
        .await);
    let files = f["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(
        (&files[0]["name"], &files[0]["downloaded"]),
        (&json!("deb64.tar.gz"), &json!(true))
    );
    assert_eq!(files[1]["downloaded"], false);

    let local = j(m
        .releases_local(Parameters(LocalArgs {
            kind: "platform".into(),
        }))
        .await);
    let found: Vec<(&str, &str)> = local
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["version"].as_str().unwrap(),
                i["source"].as_str().unwrap(),
            )
        })
        .collect();
    assert!(found.contains(&("8.3.25.1394", "installed")), "{found:?}");
    assert!(found.contains(&("8.3.27.1606", "downloaded")), "{found:?}");

    let libs = j(m.releases_libraries().await);
    let lib = &libs[0];
    assert_eq!(lib["default"], true);
    assert_eq!(lib["releases"][0]["version"], "8.3.27.1606");
    assert_eq!(lib["releases"][0]["files"], 1);
}
