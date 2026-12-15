//! The learned data of managed forms: skeletons, rules, names and the export's tables
//! (extracted from v8conv into data/*.json.gz).
use crate::to_bin::brace::B;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::io::Read;
use std::sync::LazyLock;

fn load(gz: &[u8]) -> Value {
    let mut s = String::new();
    flate2::read::GzDecoder::new(gz)
        .read_to_string(&mut s)
        .expect("form data");
    serde_json::from_str(&s).expect("form data json")
}

/// The bare records learned from binaries: "83 Button 31" -> {c, flags, items, events...}.
pub static SK: LazyLock<Map<String, Value>> = LazyLock::new(|| {
    load(include_bytes!("../../../data/v8-form-skeletons.json.gz"))
        .as_object()
        .cloned()
        .unwrap_or_default()
});
/// The rules the export reads properties with: kind -> property -> rule.
pub static RULES: LazyLock<Map<String, Value>> = LazyLock::new(|| {
    load(include_bytes!("../../../data/v8-form-rules.json.gz"))
        .get("rules")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default()
});
static ALL: LazyLock<Value> =
    LazyLock::new(|| load(include_bytes!("../../../data/form-tables.json.gz")));

/// The export's own tables (web/v8-form-export.js api._.tables).
pub fn t(name: &str) -> &'static Value {
    ALL.get("tables")
        .and_then(|t| t.get(name))
        .unwrap_or(&Value::Null)
}
/// Colour and font tables of the template module.
pub fn tx(name: &str) -> &'static Value {
    ALL.get("TX")
        .and_then(|t| t.get(name))
        .unwrap_or(&Value::Null)
}
pub fn names(part: &str) -> &'static Value {
    ALL.get("NAMES")
        .and_then(|t| t.get(part))
        .unwrap_or(&Value::Null)
}
pub fn item_uuid() -> &'static str {
    ALL.get("ITEM").and_then(|v| v.as_str()).unwrap_or("")
}

/// The kind of an element by its tag: class uuid and kind cell.
pub struct Kind {
    pub cls: String,
    pub kind: Option<String>,
}
pub static KIND: LazyLock<HashMap<String, Kind>> = LazyLock::new(|| {
    let mut out = HashMap::new();
    if let Some(classes) = ALL.get("CLASSES").and_then(|v| v.as_object()) {
        for (cls, k) in classes {
            match k {
                Value::String(tag) => {
                    out.insert(
                        tag.clone(),
                        Kind {
                            cls: cls.clone(),
                            kind: None,
                        },
                    );
                }
                Value::Object(m) => {
                    for (code, tag) in m {
                        if let Some(tag) = tag.as_str() {
                            out.insert(
                                tag.into(),
                                Kind {
                                    cls: cls.clone(),
                                    kind: Some(code.clone()),
                                },
                            );
                        }
                    }
                }
                _ => {}
            }
        }
    }
    out
});

/// A learned JSON cell -> brace value (`{s}` a string, `{b64}` binary, a string a token).
pub fn cell(v: &Value) -> B {
    match v {
        Value::Array(a) => B::L(a.iter().map(cell).collect()),
        Value::String(s) => B::T(s.clone()),
        Value::Object(o) => {
            if let Some(s) = o.get("s").and_then(|x| x.as_str()) {
                B::S(s.into())
            } else if let Some(b) = o.get("b64").and_then(|x| x.as_str()) {
                B::B64(b.into())
            } else {
                B::T("[object Object]".into())
            }
        }
        Value::Number(n) => B::T(n.to_string()),
        Value::Bool(b) => B::T(b.to_string()),
        Value::Null => B::T("null".into()),
    }
}

pub fn str_of(v: &Value) -> Option<&str> {
    v.as_str()
}
pub fn obj(v: &Value) -> Option<&Map<String, Value>> {
    v.as_object()
}
