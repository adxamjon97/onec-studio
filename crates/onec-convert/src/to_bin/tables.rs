//! Learned tables of the platform (extracted from v8conv into data/v8-build-tables.json.gz).
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::LazyLock;

pub static TABLES: LazyLock<Map<String, Value>> = LazyLock::new(|| {
    let gz: &[u8] = include_bytes!("../../data/v8-build-tables.json.gz");
    let mut s = String::new();
    flate2::read::GzDecoder::new(gz)
        .read_to_string(&mut s)
        .expect("v8-build tables");
    serde_json::from_str::<Value>(&s)
        .expect("v8-build tables json")
        .as_object()
        .cloned()
        .unwrap_or_default()
});

pub fn table(name: &str) -> &'static Value {
    TABLES.get(name).unwrap_or(&Value::Null)
}

/// Namespaces whose prefix a type name may be rewritten to.
pub const TYPE_NAMESPACES: [(&str, &str); 7] = [
    ("http://www.w3.org/2001/XMLSchema", "xs"),
    ("http://v8.1c.ru/8.1/data/core", "v8"),
    ("http://v8.1c.ru/8.1/data/enterprise/current-config", "cfg"),
    ("http://v8.1c.ru/8.1/data/enterprise", "ent"),
    ("http://v8.1c.ru/8.1/data/ui", "v8ui"),
    ("http://v8.1c.ru/8.1/data-composition-system/core", "dcscor"),
    (
        "http://v8.1c.ru/8.1/data-composition-system/settings",
        "dcsset",
    ),
];
pub fn canonical_prefix(ns: &str) -> Option<&'static str> {
    TYPE_NAMESPACES
        .iter()
        .find(|(n, _)| *n == ns)
        .map(|(_, p)| *p)
}

/// The platform's types by their XML names (and by "namespace local" for scoped ones).
pub struct PlatformTypes {
    pub by_name: HashMap<String, String>,
    pub namespaces: HashSet<String>,
    pub scoped: HashSet<String>,
}

pub static PLATFORM: LazyLock<PlatformTypes> = LazyLock::new(|| {
    let tt = table("typeTables");
    let mut by_name = HashMap::new();
    let mut namespaces = HashSet::new();
    let mut scoped = HashSet::new();
    let ns_re = crate::re!(r#"^ xmlns:[^=]+="([^"]+)"$"#);
    for part in ["platform", "sets"] {
        let Some(types) = tt.get(part).and_then(|v| v.as_object()) else {
            continue;
        };
        for (id, name) in types {
            let Some(name) = name.as_str() else { continue };
            by_name
                .entry(name.to_string())
                .or_insert_with(|| id.clone());
            let decl = tt
                .get("namespaces")
                .and_then(|n| n.get(name))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if let Some(c) = ns_re.captures(decl) {
                let local = &name[name.find(':').map(|i| i + 1).unwrap_or(0)..];
                by_name.insert(format!("{} {}", &c[1], local), id.clone());
                namespaces.insert(c[1].to_string());
                scoped.insert(name.to_string());
            }
        }
    }
    if let Some(id) = by_name.get("cfg:AnyIBRef").cloned() {
        by_name.insert("cfg:AnyRef".into(), id);
    }
    PlatformTypes {
        by_name,
        namespaces,
        scoped,
    }
});
