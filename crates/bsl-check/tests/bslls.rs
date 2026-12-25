//! Rules against BSL LS's own tests: its test modules (tests/bslls/*.bsl) and the ranges its tests expect
//! with the default settings (tests/bslls-expected.json, made by tools/bslls-oracle.py).
//! `cargo test -p bsl-check --test bslls -- --nocapture` prints the table.
use bsl_check::{rules, Module};
use serde_json::Value;
use std::collections::BTreeSet;

type R = (usize, usize, usize, usize);

fn expected() -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/bslls-expected.json"
        ))
        .unwrap(),
    )
    .unwrap()
}

/// (expected count, expected ranges, found ranges, found related ranges).
pub type Compared = (Option<usize>, BTreeSet<R>, Vec<R>, Vec<R>);

/// (expected count, expected ranges, found ranges) for a rule, if BSL LS has a test for it.
pub fn compare(key: &str) -> Option<Compared> {
    let e = expected();
    let e = e.get(key)?;
    let path = format!(
        "{}/tests/bslls/{key}Diagnostic.bsl",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).ok()?;
    // Tests that set the module type: the module is read as if it were in a configuration.
    let path = match key {
        "CodeOutOfRegion" | "DataExchangeLoading" => format!("{}/tests/bslls/Catalogs/X/Ext/ObjectModule.bsl", env!("CARGO_MANIFEST_DIR")),
        "ServerSideExportFormMethod" => format!("{}/tests/bslls/Catalogs/X/Forms/Ф/Ext/Form/Module.bsl", env!("CARGO_MANIFEST_DIR")),
        "UnusedLocalMethod" | "CommonModuleVariables" => format!("{}/tests/bslls/CommonModules/X/Ext/Module.bsl", env!("CARGO_MANIFEST_DIR")),
        "UnsafeFindByCode" => format!("{}/tests/bslls-meta/UnsafeFindByCode/CommonModules/X/Ext/Module.bsl", env!("CARGO_MANIFEST_DIR")),
        "DeprecatedMethodCall" | "MissingCommonModuleMethod" | "QueryToMissingMetadata" => format!("{}/tests/bslls-meta/designer/CommonModules/X/Ext/Module.bsl", env!("CARGO_MANIFEST_DIR")),
        "PrivilegedModuleMethodCall" => format!("{}/tests/bslls-meta/privilegedModules/CommonModules/X/Ext/Module.bsl", env!("CARGO_MANIFEST_DIR")),
        _ => path,
    };
    let m = Module::parse(path, &text);
    let r = rules::find(key)?;
    let diags = (r.check)(&m, r);
    let got: Vec<R> = diags
        .iter()
        .map(|d| (d.range.0 .0, d.range.0 .1, d.range.1 .0, d.range.1 .1))
        .collect();
    // BSL LS tests list the related places together with the findings; the count is of the findings
    let related: Vec<R> = diags.iter().flat_map(|d| d.related.iter().map(|r| (r.0 .0, r.0 .1, r.1 .0, r.1 .1))).collect();
    // Where the test names the message, it must be the same.
    if let Some(msgs) = e.get("messages").and_then(|v| v.as_object()) {
        for d in &diags {
            let k = format!("[{}, {}, {}, {}]", d.range.0 .0, d.range.0 .1, d.range.1 .0, d.range.1 .1);
            if let Some(w) = msgs.get(&k).and_then(|v| v.as_str()) {
                if w != d.message {
                    println!("{key}: {k} сообщение {:?}, ожидается {w:?}", d.message);
                    return Some((Some(usize::MAX), BTreeSet::new(), got, Vec::new()));
                }
            }
        }
    }
    let want: BTreeSet<R> = e["ranges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            let v: Vec<usize> = a
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_u64().unwrap() as usize)
                .collect();
            (v[0], v[1], v[2], v[3])
        })
        .collect();
    Some((e["size"].as_u64().map(|x| x as usize), want, got, related))
}

#[test]
fn rules_match_bsl_ls_tests() {
    let mut bad = Vec::new();
    let (mut exact, mut tested) = (0, 0);
    // Parser-specific: where an error is reported depends on the parser (ANTLR vs tree-sitter).
    const SKIP: &[&str] = &["ParseError"];
    for r in rules::ALL {
        if SKIP.contains(&r.key) {
            continue;
        }
        let Some((size, want, got, related)) = compare(r.key) else {
            println!("{:<45} нет теста BSL LS", r.key);
            continue;
        };
        tested += 1;
        // Where we knowingly differ from BSL LS: findings it misses (the fixture itself says so).
        const BETTER: &[(&str, R)] = &[
            // "тут _должна быть_ ошибка": an expression split by #Область; BSL LS does not see it.
            ("IdenticalExpressions", (57, 12, 61, 40)),
            // "ВЫБРАТЬ" without fields: the query is broken, BSL LS's parser recovers silently.
            ("QueryParseError", (5, 1, 6, 30)),
        ];
        let got: Vec<R> = got.into_iter().filter(|g| !BETTER.contains(&(r.key, *g))).collect();
        let got_set: BTreeSet<R> = got.iter().chain(related.iter()).copied().collect();
        let missing: Vec<_> = want.difference(&got_set).collect();
        // with related places the test lists only some of them: the count of findings is checked
        let complete = size == Some(want.len()) && related.is_empty();
        let extra: Vec<_> = if complete {
            got_set.difference(&want).collect()
        } else {
            vec![]
        };
        let count_ok = size.is_none_or(|s| s == got.len());
        let ok = missing.is_empty() && extra.is_empty() && count_ok;
        if ok {
            exact += 1;
        }
        println!(
            "{:<45} {} ожидается {:?}, найдено {}{}{}",
            r.key,
            if ok { "OK " } else { "ОТЛ" },
            size,
            got.len(),
            if missing.is_empty() {
                String::new()
            } else {
                format!(", нет {missing:?}")
            },
            if extra.is_empty() {
                String::new()
            } else {
                format!(", лишние {extra:?}")
            },
        );
        if !ok {
            bad.push(r.key);
        }
    }
    println!(
        "совпало {exact} из {tested} правил с тестами BSL LS (всего правил {})",
        rules::ALL.len()
    );
    assert!(bad.is_empty(), "не совпадают с BSL LS: {bad:?}");
}
