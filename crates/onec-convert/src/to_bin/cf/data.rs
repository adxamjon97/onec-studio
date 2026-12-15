//! The learned data of configurations and extensions (v8conv web/v8-cf-rules.js after fixFormatRules,
//! web/v8-cf-skeletons.js), extracted into data/cf-*.json.gz.
use serde_json::Value;
use std::io::Read;
use std::sync::LazyLock;

fn load(gz: &[u8]) -> Value {
    let mut s = String::new();
    flate2::read::GzDecoder::new(gz).read_to_string(&mut s).expect("cf data");
    serde_json::from_str(&s).expect("cf data json")
}

/// The rules: kinds, pstate, dirs, modules, rights, ci...
pub static R: LazyLock<Value> = LazyLock::new(|| load(include_bytes!("../../../data/cf-rules.json.gz")));
/// The skeletons: format -> kind -> "belong|shape" -> [{src, n, t}].
pub static SK: LazyLock<Value> = LazyLock::new(|| load(include_bytes!("../../../data/cf-skeletons.json.gz")));

/// R()[a][b]... by keys; Null when absent.
pub fn r(path: &[&str]) -> &'static Value {
    let mut v: &Value = &R;
    for k in path {
        v = match v.get(*k) {
            Some(x) => x,
            None => return &Value::Null,
        };
    }
    v
}
