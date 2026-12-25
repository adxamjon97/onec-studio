//! PrivilegedModuleMethodCall inside the privileged module itself (BSL LS test getNestedCalls) and with
//! validateNestedCalls = false (own process: the settings are global).
use bsl_check::settings::{set, Settings};
use bsl_check::Module;

#[test]
fn nested_calls() {
    let path = format!("{}/tests/bslls-meta/privilegedModules/CommonModules/ПривилегированныйМодуль1/Ext/Module.bsl", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap();
    let m = Module::parse(path.clone(), &text);
    let got = |m: &Module| -> Vec<_> {
        bsl_check::check(m, &["PrivilegedModuleMethodCall".to_string()]).into_iter().filter(|d| d.code == "PrivilegedModuleMethodCall").map(|d| d.range).collect()
    };
    assert_eq!(got(&m), vec![((15, 15), (15, 31)), ((19, 4), (19, 22))]);
    set(Settings::from_json(r#"{"diagnostics":{"parameters":{"PrivilegedModuleMethodCall":{"validateNestedCalls":false}}}}"#).unwrap());
    assert!(got(&Module::parse(path, &text)).is_empty());
}
