//! Settings from .bsl-language-server.json change the rules (own process: the settings are global).
use bsl_check::settings::{set, Settings};
use bsl_check::Module;

#[test]
fn parameters_and_switches_apply() {
    let text = "Процедура А(П1, П2, П3)\n\tX = 1;\n\tX = 2;\n\tX = 3;\n\tX = 4;\nКонецПроцедуры\n";
    let keys = |only: &[&str]| -> Vec<String> {
        let only: Vec<String> = only.iter().map(|s| s.to_string()).collect();
        bsl_check::check(&Module::parse("m.bsl", text), &only).into_iter().map(|d| d.code.to_string()).collect()
    };
    assert!(!keys(&["MethodSize", "NumberOfParams"]).iter().any(|k| k == "MethodSize" || k == "NumberOfParams"));
    set(Settings::from_json(r#"{"diagnostics":{"parameters":{"MethodSize":{"maxMethodSize":2},"NumberOfParams":{"maxParamsCount":"2"}}}}"#).unwrap());
    let k = keys(&["MethodSize", "NumberOfParams"]);
    assert!(k.iter().any(|k| k == "MethodSize") && k.iter().any(|k| k == "NumberOfParams"), "{k:?}");
    // off by the settings: not in the default run
    set(Settings::from_json(r#"{"diagnostics":{"parameters":{"MethodSize":false,"NumberOfParams":{"maxParamsCount":2}}}}"#).unwrap());
    let k = keys(&[]);
    assert!(!k.iter().any(|k| k == "MethodSize") && k.iter().any(|k| k == "NumberOfParams"), "{k:?}");
}
