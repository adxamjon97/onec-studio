//! Where each property of a record lives, for the dump (v8conv rulesOf). The rules of the build
//! (data/cf-rules.json.gz) serve as they are; the dump's own adjustments of them are precomputed by
//! tools/harness/extract-cf-export-rules.cjs into data/cf-export-rules.json.gz: only the rules that differ.
use crate::to_bin::cf::data::r;
use serde_json::Value;
use std::io::Read;
use std::sync::LazyLock;

static X: LazyLock<Value> = LazyLock::new(|| {
    let mut s = String::new();
    flate2::read::GzDecoder::new(&include_bytes!("../../../data/cf-export-rules.json.gz")[..])
        .read_to_string(&mut s)
        .expect("cf export rules");
    serde_json::from_str(&s).expect("cf export rules json")
});

/// rulesOf(fmt, kind, sig, own, profile): `profile` is "83", "85" or "854" (the format follows from it).
pub fn rules_of(profile: &str, kind: &str, sig: &str, own: bool) -> Option<&'static Value> {
    let key = format!("{profile}|{kind}|{sig}|{}", own as u8);
    if let Some(i) = X["table"].get(&key).and_then(Value::as_u64) {
        let v = &X["vals"][i as usize];
        return (!v.is_null()).then_some(v);
    }
    let fmt = if profile == "854" { "85" } else { profile };
    let k = r(&["kinds", fmt, kind]).as_object()?;
    if let Some(v) = k.get(sig) {
        return Some(v);
    }
    // the nearest shape: as many steps of the same length as possible
    let b: Vec<&str> = sig.split('>').collect();
    let mut best: Option<&Value> = None;
    let mut best_score = -1i32;
    for (s, v) in k {
        let a: Vec<&str> = s.split('>').collect();
        if a.len() != b.len() {
            continue;
        }
        let score = a.iter().zip(&b).filter(|(x, y)| x.split('/').nth(1) == y.split('/').nth(1)).count() as i32;
        if score > best_score {
            best_score = score;
            best = Some(v);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    #[test]
    fn known_and_adjusted() {
        assert!(super::rules_of("83", "Catalog", "57/61>0/2", true).is_some());
        assert!(super::rules_of("85", "NoSuchKind", "1/2", true).is_none());
    }
}
