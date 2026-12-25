//! UnavailableMemberCall: a platform method, property or type that appeared in a newer platform than the
//! configuration's compatibility mode (versions from the platform's help: data/platform/since.tsv).
use super::Rule;
use crate::types::infer::member_uses;
use crate::{Diagnostic, Module};
use std::collections::HashMap;
use std::sync::OnceLock;

pub static RULE: Rule = Rule { key: "UnavailableMemberCall", kind: "ERROR", severity: "MAJOR", default_on: true, check };

type V = (u32, u32, u32);

struct Since {
    /// lower owner (ru or en; "" = global context) → lower member (ru or en) → (shown name, version)
    members: HashMap<String, HashMap<String, (String, String, V)>>,
    /// lower type name (ru or en) → (shown name, version)
    types: HashMap<String, (String, String, V)>,
}

fn version(v: &str) -> Option<V> {
    let mut p = v.split('.').map(|x| x.trim().parse::<u32>());
    Some((p.next()?.ok()?, p.next()?.ok()?, p.next().and_then(|x| x.ok()).unwrap_or(0)))
}

fn since() -> &'static Since {
    static S: OnceLock<Since> = OnceLock::new();
    S.get_or_init(|| {
        let mut s = Since { members: HashMap::new(), types: HashMap::new() };
        for line in include_str!("../../data/platform/since.tsv").lines() {
            let c: Vec<&str> = line.split('\t').collect();
            let (Some(&o_ru), Some(&o_en), Some(&m_ru), Some(&m_en), Some(v)) = (c.first(), c.get(1), c.get(2), c.get(3), c.get(4).and_then(|v| Some((*v, version(v)?)))) else { continue };
            if m_ru.is_empty() {
                for t in [o_ru, o_en] {
                    s.types.insert(t.to_lowercase(), (o_ru.to_string(), v.0.to_string(), v.1));
                }
                continue;
            }
            for o in [o_ru, o_en] {
                let e = s.members.entry(o.to_lowercase()).or_default();
                for (mm, shown) in [(m_ru, m_ru), (m_en, m_en)] {
                    e.insert(mm.to_lowercase(), (shown.to_string(), v.0.to_string(), v.1));
                }
            }
        }
        s
    })
}

/// The version the code is written for: the setting `targetVersion`, else the configuration's compatibility
/// mode; None when the configuration takes the platform's own (nothing is too new then).
fn target(m: &Module, r: &Rule) -> Option<V> {
    if let Some(serde_json::Value::String(v)) = crate::settings::current().param(r.key, "targetVersion") {
        return version(v);
    }
    if crate::config::root_file(&m.path).is_some() {
        // an extension has no mode of its own: the one it is written for
        return crate::config::compatibility(&m.path).or_else(|| crate::config::extension_compatibility(&m.path));
    }
    // a module outside a configuration: the oldest 8.3 in common use
    Some((8, 3, 10))
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let Some(target) = target(m, r) else { return Vec::new() };
    let s = since();
    let mut out = Vec::new();
    for (a, z, owners, name) in member_uses(m) {
        let range = (m.pos_of_byte(a), m.pos_of_byte(z));
        let lname = name.to_lowercase();
        if owners.first().is_some_and(|o| o == "Новый") {
            if let Some((shown, v, ver)) = s.types.get(&lname).filter(|x| x.2 > target) {
                let _ = ver;
                out.push(r.at(m, range, format!("Тип \"{shown}\" доступен только начиная с версии платформы {v}")));
            }
            continue;
        }
        // a member of every type the value may have; for a global method - of the global context
        let found = if owners.is_empty() {
            s.members.get("").and_then(|g| g.get(&lname)).cloned()
        } else {
            let hits: Vec<_> = owners.iter().map(|o| s.members.get(&o.to_lowercase()).and_then(|t| t.get(&lname)).cloned()).collect();
            hits.iter().all(|h| h.is_some()).then(|| hits.into_iter().flatten().min_by_key(|h| h.2)).flatten()
        };
        if let Some((shown, v, ver)) = found {
            if ver > target {
                out.push(r.at(m, range, format!("Метод/Свойство \"{shown}\" доступен только начиная с версии платформы {v}")));
            }
        }
    }
    out
}
