//! The example JSON rules of tests/plugin-rules pass their own examples and find what they should.
use bsl_check::plugin::{load_dir, PluginRule};
use bsl_check::Module;
use std::path::Path;

fn dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../onec-convert/tests/plugin-rules")
}

#[test]
fn examples_pass() {
    let (ok, bad) = load_dir(&dir());
    assert!(bad.is_empty(), "{bad:?}");
    assert_eq!(ok.len(), 3);
    for r in &ok {
        assert_eq!(r.self_test(), Vec::<String>::new(), "{}", r.key);
    }
}

#[test]
fn sample_findings() {
    let (rules, _) = load_dir(&dir());
    let text = std::fs::read_to_string(dir().join("sample.bsl")).unwrap();
    let m = Module::parse("sample.bsl", &text);
    let mut got: Vec<(&str, usize)> = rules.iter().flat_map(|r| r.check(&m).into_iter().map(|d| (r.key, d.range.0 .0 + 1))).collect();
    got.sort();
    assert_eq!(got, vec![("NoComObject", 2), ("PrivilegedModeOn", 3), ("TodoComment", 4)]);
    // Only in the module kinds named: a common module is left alone.
    let common = Module::parse("CommonModules/Общий/Ext/Module.bsl", &text);
    let p = rules.iter().find(|r| r.key == "PrivilegedModeOn").unwrap();
    assert!(p.check(&common).is_empty());
}

#[test]
fn bad_rules_are_refused() {
    let f = Path::new("x.json");
    for (json, want) in [
        (r#"{"key":"A","message":"m"}"#, "query"),
        (r#"{"key":"A","message":"m","query":"(nonexistent_node) @hit"}"#, "query"),
        (r#"{"key":"EmptyCodeBlock","message":"m","regex":"x"}"#, "встроенное"),
        (r#"{"key":"A","message":"m","regex":"x","level":"fatal"}"#, "level"),
        (r#"{"key":"A","message":"m","regex":"x","modules":["Nope"]}"#, "modules"),
    ] {
        let e = PluginRule::parse(json, f).err().unwrap_or_default();
        assert!(e.contains(want), "{json}: {e}");
    }
}
