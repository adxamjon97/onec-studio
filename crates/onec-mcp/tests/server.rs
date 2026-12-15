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
