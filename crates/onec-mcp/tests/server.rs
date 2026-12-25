use std::path::Path;

use onec_mcp::server::*;
use rmcp::handler::server::wrapper::Parameters;

fn cfg83() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/cfg83")
        .to_string_lossy()
        .into()
}

#[tokio::test]
async fn attach_then_query_through_tools() {
    let work = tempfile::tempdir().unwrap();
    let s = OnecMcp::new(work.path().to_path_buf());
    assert_eq!(s.workspace_list().await.unwrap(), "{}");

    let bad = s
        .workspace_attach(Parameters(AttachArgs {
            name: "x".into(),
            dir: work.path().to_string_lossy().into(),
        }))
        .await;
    assert!(bad.unwrap_err().contains("Configuration.xml"));
    assert!(
        s.workspace_attach(Parameters(AttachArgs {
            name: "../x".into(),
            dir: cfg83()
        }))
        .await
        .is_err()
    );

    s.workspace_attach(Parameters(AttachArgs {
        name: "demo".into(),
        dir: cfg83(),
    }))
    .await
    .unwrap();
    assert!(s.workspace_list().await.unwrap().contains("\"demo\""));

    let docs = s
        .list_metadata(Parameters(ListArgs {
            workspace: "demo".into(),
            kind: "Документ".into(),
            query: String::new(),
        }))
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_str(&docs).unwrap();
    let docs = v.as_array().unwrap();
    assert!(
        docs.iter()
            .all(|d| d["full_name"].as_str().unwrap().starts_with("Document."))
    );
    assert!(
        docs.iter()
            .any(|d| d["full_name"] == "Document.ЗаказКлиента")
    );

    let missing = s
        .get_object(Parameters(ObjectArgs {
            workspace: "nope".into(),
            full_name: "Catalog.Кассы".into(),
        }))
        .await
        .unwrap_err();
    assert!(missing.contains("workspace_list"));

    // a second server instance sees the stored registry
    let s2 = OnecMcp::new(work.path().to_path_buf());
    let o = s2
        .get_object(Parameters(ObjectArgs {
            workspace: "demo".into(),
            full_name: "Catalog.Кассы".into(),
        }))
        .await
        .unwrap();
    assert!(o.contains("Catalogs/Кассы/Ext/ObjectModule.bsl"));
}

#[tokio::test]
async fn check_tools_validate_arguments() {
    let work = tempfile::tempdir().unwrap();
    let s = OnecMcp::new(work.path().to_path_buf());
    s.workspace_attach(Parameters(AttachArgs {
        name: "demo".into(),
        dir: cfg83(),
    }))
    .await
    .unwrap();
    let args = |path: &str, min: &str| {
        Parameters(CheckArgs {
            workspace: "demo".into(),
            path: path.into(),
            min_severity: min.into(),
            limit: 0,
            bsl_ls: false,
        })
    };
    assert!(
        s.check_code(args("", "worst"))
            .await
            .unwrap_err()
            .contains("min_severity")
    );
    assert!(
        s.check_code(args("../..", ""))
            .await
            .unwrap_err()
            .contains("inside the dump")
    );
    assert!(
        s.get_complexity(args("Nope", ""))
            .await
            .unwrap_err()
            .contains("not in the dump")
    );
}

/// check_code on a small module: findings of the built-in checker (no Java), with rule, severity,
/// location and message; get_complexity counts its methods.
#[tokio::test]
async fn check_code_uses_builtin_checker() {
    let work = tempfile::tempdir().unwrap();
    let dump = work.path().join("dump");
    let module = dump.join("CommonModules/Проверка/Ext");
    std::fs::create_dir_all(&module).unwrap();
    std::fs::copy(
        Path::new(&cfg83()).join("Configuration.xml"),
        dump.join("Configuration.xml"),
    )
    .unwrap();
    std::fs::write(
        module.join("Module.bsl"),
        "Процедура Тест() Экспорт\n\tНеИспользуется = 1;\n\tЕсли Истина Тогда\n\tКонецЕсли;\nКонецПроцедуры\n\nФункция Два()\n\tВозврат 2;\nКонецФункции\n",
    )
    .unwrap();
    // BSL LS must not be needed: point its lookups at nothing
    // SAFETY: the variables are only read by the BSL LS path, which this test does not take.
    unsafe {
        std::env::set_var("JAVA", "/nonexistent/java");
        std::env::set_var("BSL_LS", "/nonexistent/bsl-language-server");
    }
    let s = OnecMcp::new(work.path().join("reg"));
    s.workspace_attach(Parameters(AttachArgs {
        name: "small".into(),
        dir: dump.to_string_lossy().into(),
    }))
    .await
    .unwrap();
    let args = |min: &str| {
        Parameters(CheckArgs {
            workspace: "small".into(),
            path: "CommonModules/Проверка/Ext/Module.bsl".into(),
            min_severity: min.into(),
            limit: 0,
            bsl_ls: false,
        })
    };
    let v: serde_json::Value =
        serde_json::from_str(&s.check_code(args("")).await.unwrap()).unwrap();
    assert_eq!(v["engine"], "bsl-check");
    let issues = v["issues"].as_array().unwrap();
    assert_eq!(v["total"].as_u64().unwrap() as usize, issues.len());
    let codes: Vec<&str> = issues.iter().map(|i| i["code"].as_str().unwrap()).collect();
    for want in ["UnusedLocalVariable", "EmptyCodeBlock"] {
        assert!(codes.contains(&want), "{want} not in {codes:?}");
    }
    for i in issues {
        assert_eq!(i["engine"], "bsl-check");
        assert_eq!(i["file"], "CommonModules/Проверка/Ext/Module.bsl");
        assert_eq!(i["mdo_ref"], "CommonModule.Проверка");
        assert!(i["line"].as_u64().unwrap() >= 1);
        assert!(!i["message"].as_str().unwrap().is_empty());
        assert!(i["severity"].is_string() && i["kind"].is_string());
    }
    let unused = issues
        .iter()
        .find(|i| i["code"] == "UnusedLocalVariable")
        .unwrap();
    assert_eq!(unused["line"], 2);

    // min_severity filters
    let v: serde_json::Value =
        serde_json::from_str(&s.check_code(args("blocker")).await.unwrap()).unwrap();
    assert!(
        v["issues"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["severity"] == "blocker")
    );

    let m: serde_json::Value =
        serde_json::from_str(&s.get_complexity(args("")).await.unwrap()).unwrap();
    let m = &m.as_array().unwrap()[0];
    assert_eq!(m["procedures"], 1);
    assert_eq!(m["functions"], 1);
    assert_eq!(m["lines"], 9);
    assert!(m["cognitive"].as_u64().unwrap() >= 1);
}

/// bsl_ls=true merges BSL Language Server findings (needs Java and BSL LS: `cargo test -- --ignored`).
#[tokio::test]
#[ignore]
async fn check_code_merges_bsl_ls_on_request() {
    let work = tempfile::tempdir().unwrap();
    let s = OnecMcp::new(work.path().to_path_buf());
    s.workspace_attach(Parameters(AttachArgs {
        name: "demo".into(),
        dir: cfg83(),
    }))
    .await
    .unwrap();
    let out = s
        .check_code(Parameters(CheckArgs {
            workspace: "demo".into(),
            path: "DataProcessors/РабочийСтол/Forms/Форма/Ext/Form/Module.bsl".into(),
            min_severity: String::new(),
            limit: 1000,
            bsl_ls: true,
        }))
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["engine"], "bsl-check+bsl-ls");
    let issues = v["issues"].as_array().unwrap();
    // a rule both engines have is reported once (BSL LS wins)
    let mut keys: Vec<_> = issues
        .iter()
        .map(|i| {
            (
                i["code"].to_string(),
                i["line"].to_string(),
                i["column"].to_string(),
            )
        })
        .collect();
    let n = keys.len();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), n);
    // DeprecatedMethodCall is a rule only BSL LS has
    assert!(
        issues
            .iter()
            .any(|i| i["engine"] == "bsl-ls" && i["code"] == "DeprecatedMethodCall")
    );
}
