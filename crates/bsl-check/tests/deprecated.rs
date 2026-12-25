//! DeprecatedMethodCall on the platform's methods (by the target version) and on `Удалить...` properties
//! (BSL LS tests DeprecatedMethodCallDiagnosticTest; own process: the settings are global).
use bsl_check::settings::{set, Settings};
use bsl_check::Module;

fn count(path: &str, fixture: &str) -> Vec<String> {
    let dir = env!("CARGO_MANIFEST_DIR");
    let text = std::fs::read_to_string(format!("{dir}/tests/bslls/{fixture}.bsl")).unwrap();
    let m = Module::parse(format!("{dir}/{path}"), &text);
    bsl_check::check(&m, &["DeprecatedMethodCall".to_string()])
        .into_iter()
        .filter(|d| d.code == "DeprecatedMethodCall")
        .map(|d| d.message.to_string())
        .collect()
}

#[test]
fn platform_and_deleted_prefix() {
    set(Settings::from_json(r#"{"diagnostics":{"parameters":{"DeprecatedMethodCall":{"targetVersion":"8.3.24"}}}}"#).unwrap());
    let d = count("m.bsl", "DeprecatedMethodCallPlatform");
    assert_eq!(d.len(), 9, "{d:?}");
    assert!(d.iter().any(|m| m.contains("КраткоеПредставлениеОшибки") && m.contains("Следует использовать")), "{d:?}");
    set(Settings::from_json(r#"{"diagnostics":{"parameters":{"DeprecatedMethodCall":{"targetVersion":"8.3.10"}}}}"#).unwrap());
    assert_eq!(count("m.bsl", "DeprecatedMethodCallPlatform").len(), 6);
    set(Settings::from_json("{}").unwrap());
    let d = count("tests/bslls-meta/designer/CommonModules/X/Ext/Module.bsl", "DeprecatedMethodCallDeletedPrefix");
    assert_eq!(d.len(), 2, "{d:?}");
}
