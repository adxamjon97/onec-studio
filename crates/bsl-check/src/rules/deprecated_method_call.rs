//! DeprecatedMethodCall: a call of a method marked «Устарела.» in its description (of this module, a common
//! module or a manager module), of a platform method / property / type not recommended since the version the
//! code is written for (data/platform/deprecated.tsv, from the platform's help), and of a configuration
//! property named `Удалить...` (the 1C convention for what is to be removed).
use super::Rule;
use crate::module::is_name;
use crate::types::infer::member_uses;
use crate::types::meta::{deprecation, for_path, KINDS};
use crate::{Diagnostic, Module};
use std::collections::HashMap;
use std::sync::OnceLock;

pub static RULE: Rule = Rule { key: "DeprecatedMethodCall", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };

type V = (u32, u32, u32);

/// lower owner ("" = global context) → lower member ("" = the type itself) → (shown name, version, replacements)
type Table = HashMap<String, HashMap<String, (String, V, String)>>;

fn version(v: &str) -> Option<V> {
    let mut p = v.split('.').map(|x| x.trim().parse::<u32>());
    Some((p.next()?.ok()?, p.next()?.ok()?, p.next().and_then(|x| x.ok()).unwrap_or(0)))
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = Table::new();
        let text = [include_str!("../../data/platform/deprecated.tsv"), include_str!("../../data/platform/deprecated-bslls.tsv")];
        for line in text.iter().flat_map(|t| t.lines()) {
            let c: Vec<&str> = line.split('\t').collect();
            let (Some(&o_ru), Some(&o_en), Some(&m_ru), Some(&m_en), Some(v)) = (c.first(), c.get(1), c.get(2), c.get(3), c.get(4).and_then(|v| version(v))) else { continue };
            let repl = c.get(5).copied().unwrap_or("").to_string();
            let shown = if m_ru.is_empty() { o_ru } else { m_ru };
            for o in [o_ru, o_en] {
                let e = t.entry(o.to_lowercase()).or_default();
                for mm in [m_ru, m_en] {
                    if !mm.is_empty() || m_ru.is_empty() {
                        e.insert(mm.to_lowercase(), (shown.to_string(), v, repl.clone()));
                    }
                }
            }
        }
        t
    })
}

/// The version the code is written for: the setting `targetVersion`, else the compatibility mode of the
/// configuration (or extension); None — not known (a loose module, an external data processor), as BSL LS.
fn target(m: &Module, r: &Rule) -> Option<V> {
    if let Some(serde_json::Value::String(v)) = crate::settings::current().param(r.key, "targetVersion") {
        return version(v);
    }
    crate::config::root_file(&m.path)?;
    crate::config::compatibility(&m.path).or_else(|| crate::config::extension_compatibility(&m.path))
}

fn message(name: &str, hint: &str) -> String {
    format!("Удалите обращение к устаревшему \"{name}\".{hint}")
}

fn info_hint(info: &str) -> String {
    if info.is_empty() { String::new() } else { format!(" {info}") }
}

fn deleted_prefix(name: &str) -> bool {
    let low = name.to_lowercase();
    ["удалить", "delete"].iter().any(|p| low.starts_with(p) && low.chars().count() > p.chars().count())
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let meta = for_path(&m.path);
    // methods of this module marked «Устарела.»
    let own: HashMap<String, String> = m
        .methods()
        .into_iter()
        .filter_map(|f| {
            let d = f.description(m);
            let info = deprecation(m.src(*d.first()?))?;
            Some((m.src(f.name()).to_lowercase(), info))
        })
        .collect();
    for c in m.of_kind(&["method_call"]) {
        let Some(name) = c.child_by_field_name("name") else { continue };
        let lname = m.src(name).to_lowercase();
        // a call from a deprecated method is not reported
        if m.method_of(c).is_some_and(|f| own.contains_key(&m.src(f.name()).to_lowercase())) {
            continue;
        }
        let info = if !c.prev_sibling().is_some_and(|p| p.kind() == ".") {
            own.get(&lname).cloned()
        } else {
            let Some(chain) = c.parent() else { continue };
            let head: String = m.text[chain.start_byte()..c.start_byte()].chars().filter(|ch| !ch.is_whitespace()).collect();
            let parts: Vec<&str> = head.trim_end_matches('.').split('.').collect();
            let Some(meta) = &meta else { continue };
            match parts[..] {
                [module] => meta.common(module).and_then(|cm| cm.deprecated.iter().find(|d| d.0 == lname).map(|d| d.1.clone())),
                [collection, object] => KINDS
                    .iter()
                    .find(|k| is_name(collection, &[k.collection.0, k.collection.1]))
                    .and_then(|k| meta.object(k, object))
                    .and_then(|o| o.manager_deprecated.iter().find(|d| d.0 == lname).map(|d| d.1.clone())),
                _ => None,
            }
        };
        if let Some(info) = info {
            out.push(r.node(m, name, &message(m.src(name), &info_hint(&info))));
        }
    }
    // the platform
    let target = target(m, r);
    let t = table();
    let mut seen = std::collections::HashSet::new();
    for (a, z, owners, name) in member_uses(m) {
        let lname = name.to_lowercase();
        let range = (m.pos_of_byte(a), m.pos_of_byte(z));
        let hit = if owners.first().is_some_and(|o| o == "Новый") {
            t.get(&lname).and_then(|e| e.get(""))
        } else if owners.is_empty() {
            t.get("").and_then(|g| g.get(&lname))
        } else {
            let hits: Vec<_> = owners.iter().map(|o| t.get(&o.to_lowercase()).and_then(|e| e.get(&lname))).collect();
            hits.iter().all(|h| h.is_some()).then(|| hits[0]).flatten()
        };
        if let Some((shown, v, repl)) = hit {
            if target.is_some_and(|t| *v <= t) && seen.insert(a) {
                let hint = if repl.is_empty() { String::new() } else { format!(" Следует использовать: {repl}") };
                out.push(r.at(m, range, message(shown, &hint)));
            }
            continue;
        }
        // `Объект.УдалитьРеквизит`: a property of a configuration object
        let property = !m.text[z..].trim_start().starts_with('(');
        if property && deleted_prefix(&name) && !owners.is_empty() && owners.iter().all(|o| o.contains('.')) && seen.insert(a) {
            out.push(r.at(m, range, message(&name, " Помечено префиксом «Удалить» — стандартная конвенция устаревания в 1С.")));
        }
    }
    out
}
