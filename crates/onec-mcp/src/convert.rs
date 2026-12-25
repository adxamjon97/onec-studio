//! The converter (onec-convert, public `api` only): cf/cfe/epf/erf ↔ XML dump ↔ 1C:EDT project without 1C,
//! and the rules of the built-in BSL checker. A conversion writes only into the new path the caller gives.

use std::path::Path;

use anyhow::{Result, bail};
use onec_convert::api;
use serde_json::{Value, json};

use crate::output;

/// Directions: name, what it does, ready or not, source and result kind.
pub fn list() -> Result<Value> {
    Ok(serde_json::from_str(&api::conversions_json())?)
}

/// Results that are folders: XML dumps and EDT projects; the rest are files (.cf, .cfe, .epf, .erf).
fn writes_folder(direction: &str) -> bool {
    direction.ends_with("2xml") || direction.ends_with("2edt")
}

/// Runs `direction` (`cf2xml`, `xml2epf`, `epf2edt`…) from `src` into the new file or empty folder `dst`.
pub fn run(direction: &str, src: &str, dst: &str) -> Result<Value> {
    if !api::is_ready(direction) {
        bail!("unknown or unfinished direction {direction:?} (see list_conversions)");
    }
    let src = output::existing(src)?;
    let dst = if writes_folder(direction) {
        output::new_dir(dst)?
    } else {
        output::new_file(dst)?
    };
    let code = api::convert_code(direction, &src, &dst, &[])?;
    Ok(json!({
        "direction": direction,
        "out": dst,
        // 3: written, but not everything could be converted (the converter's notes went to stderr)
        "complete": code == 0,
        "files": count_files(&dst),
    }))
}

fn count_files(p: &Path) -> usize {
    if p.is_file() {
        return 1;
    }
    std::fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| count_files(&e.path()))
        .sum()
}

/// Rules of the built-in checker; with `dir`, also the JSON rules of `.edtconv/rules` above it.
pub fn rules(dir: &str, query: &str) -> Result<Value> {
    let dir = if dir.is_empty() {
        String::new()
    } else {
        output::existing(dir)?.to_string_lossy().into_owned()
    };
    let all: Vec<Value> = serde_json::from_str(&api::rules_json(&dir))?;
    let q = query.to_lowercase();
    Ok(Value::Array(
        all.into_iter()
            .filter(|r| {
                q.is_empty()
                    || ["key", "name"].iter().any(|k| {
                        r[*k]
                            .as_str()
                            .is_some_and(|s| s.to_lowercase().contains(&q))
                    })
            })
            .collect(),
    ))
}

/// The description of a built-in rule (markdown).
pub fn rule_doc(key: &str) -> Result<Value> {
    let doc = api::rule_doc(key);
    if doc.is_empty() {
        bail!("no description for rule {key:?} (see list_check_rules)");
    }
    Ok(json!({"key": key, "doc": doc}))
}
