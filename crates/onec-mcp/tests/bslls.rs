use onec_mcp::check::{Kind, Severity, bslls};

fn report() -> onec_mcp::check::Report {
    let d = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/");
    let read = |f: &str| std::fs::read_to_string(format!("{d}{f}")).unwrap();
    bslls::parse(
        &read("bsl-generic-json.json"),
        &read("bsl-json.json"),
        "/w/src",
    )
    .unwrap()
}

#[test]
fn parses_issues_with_sonar_categories_and_mdo_ref() {
    let r = report();
    assert_eq!(r.issues.len(), 3);
    let cc = &r.issues[0];
    assert_eq!(cc.code, "CognitiveComplexity");
    assert_eq!(
        (cc.kind, cc.severity),
        (Kind::CodeSmell, Severity::Critical)
    );
    assert_eq!(cc.mdo_ref, "Document.Заказ"); // matched through the percent-encoded file:// uri
    assert_eq!((cc.line, cc.column, cc.effort_min), (3, 10, 15));
    assert_eq!(r.issues[1].kind, Kind::Bug);
    assert_eq!(r.summary()["code_smell"], 2);
}

#[test]
fn select_filters_by_path_and_severity_worst_first() {
    let r = report();
    let all: Vec<_> = r
        .select("", Severity::Info)
        .iter()
        .map(|i| i.code.as_str())
        .collect();
    assert_eq!(
        all,
        ["ParseError", "CognitiveComplexity", "UsingServiceTag"]
    );
    let docs = r.select("Documents/", Severity::Major);
    assert_eq!(docs.len(), 1);
    assert!(r.select("Documents/Зак", Severity::Info).is_empty()); // prefix is a path, not a substring
}

#[test]
fn most_complex_files_first() {
    let r = report();
    let top = r.most_complex("", 1);
    assert_eq!(
        (top[0].mdo_ref.as_str(), top[0].cognitive),
        ("Document.Заказ", 40)
    );
    assert_eq!(top[0].file, "Documents/Заказ/Ext/ObjectModule.bsl");
}

/// Real BSL LS run; skipped unless the jar is installed (see bslls::jar).
#[test]
fn real_bsl_ls_on_testdata() {
    if bslls::jar().is_err() {
        eprintln!("skip: no BSL LS jar");
        return;
    }
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/cfg83");
    let r = bslls::analyze(std::path::Path::new(root), "").unwrap();
    assert!(!r.files.is_empty());
    assert!(
        r.files.iter().all(|f| !f.file.starts_with('/')),
        "{:?}",
        r.files
    );
}
