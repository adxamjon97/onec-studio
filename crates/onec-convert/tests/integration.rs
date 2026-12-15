//! End-to-end checks of the edtconv binary: the output must match the reference
//! byte for byte, and each command must stay within its time budget.
//!
//! The small Tool processor lives in tests/fixtures. A larger project (ExtApi) is
//! checked too when EDTCONV_GOLDEN points to a directory with extapi-xml and
//! extapi-edt in it.
use regex::Regex;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("edtconv-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Runs edtconv and returns how long it took.
fn edtconv(args: &[&dyn AsRef<std::ffi::OsStr>]) -> Duration {
    run(args, &[0])
}

/// `edtconv check`: exit code 1 only says that an error was found.
fn check(args: &[&dyn AsRef<std::ffi::OsStr>]) -> Duration {
    run(args, &[0, 1])
}

fn run(args: &[&dyn AsRef<std::ffi::OsStr>], ok: &[i32]) -> Duration {
    let t = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_edtconv"))
        .args(args.iter().map(|a| a.as_ref()))
        .output()
        .expect("run edtconv");
    let took = t.elapsed();
    assert!(
        out.status.code().is_some_and(|c| ok.contains(&c)),
        "edtconv failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    took
}

fn files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p.strip_prefix(root).unwrap().to_path_buf());
            }
        }
    }
    out.sort();
    out
}

/// Every reference file is produced with the same bytes (keep comments aside).
fn same_tree(reference: &Path, produced: &Path, skip: &[&str]) {
    let keep = Regex::new(r"(?s)<!--xml-keep:.*?-->\r?\n?").unwrap();
    let strip = |b: Vec<u8>| {
        keep.replace_all(&String::from_utf8_lossy(&b), "")
            .into_owned()
    };
    let mut differ = Vec::new();
    for f in files(reference) {
        let name = f.to_string_lossy();
        if skip.iter().any(|s| name.starts_with(s) || name.ends_with(s)) {
            continue;
        }
        match std::fs::read(produced.join(&f)) {
            Ok(b) if strip(b.clone()) == strip(std::fs::read(reference.join(&f)).unwrap()) => {}
            Ok(_) => differ.push(format!("DIFF    {name}")),
            Err(_) => differ.push(format!("MISSING {name}")),
        }
    }
    assert!(
        differ.is_empty(),
        "{} files differ:\n{}",
        differ.len(),
        differ.join("\n")
    );
}

fn budget(what: &str, took: Duration, max: Duration) {
    eprintln!("{what}: {took:.2?} (budget {max:.2?})");
    assert!(
        took <= max,
        "{what} took {took:.2?}, over its budget of {max:.2?}"
    );
}

#[test]
fn tool_xml_to_edt() {
    let out = tmp("tool-edt");
    let took = edtconv(&[&"xml2edt", &fixtures().join("tool-xml"), &out]);
    same_tree(&fixtures().join("tool-edt"), &out, &[".xml-keep"]);
    budget("xml2edt Tool", took, Duration::from_secs(2));
}

#[test]
fn tool_xml_to_epf() {
    let dir = tmp("tool-epf");
    let epf = dir.join("tool.epf");
    let took = edtconv(&[&"xml2epf", &fixtures().join("tool-xml"), &epf]);
    let unpacked = dir.join("unpacked");
    edtconv(&[&"unpack", &epf, &unpacked]);
    // versions and timestamps change on every build; a module's info keeps its BOM, as 8.3.25, 8.5.1 and 8.5.4 write it
    same_tree(&fixtures().join("tool-epf"), &unpacked, &[]);
    budget("build Tool.epf", took, Duration::from_secs(2));
}

/// .epf → XML without the platform: the dump the reference exporter writes, forms and help included.
#[test]
#[ignore = "tests/fixtures/tool1c is not in git: fails the same way in 1C_Converter 874d3d2 (see docs/ORIGINS.md)"]
fn tool1c_epf_to_xml() {
    let out = tmp("tool1c-xml");
    let took = edtconv(&[&"epf2xml", &fixtures().join("tool1c/Tool1C.epf"), &out]);
    same_tree(&fixtures().join("tool1c/xml"), &out, &[]);
    budget("epf2xml Tool1C", took, Duration::from_secs(2));
}

#[test]
fn epf_pack_roundtrip() {
    let dir = tmp("roundtrip");
    let epf = dir.join("a.epf");
    edtconv(&[&"xml2epf", &fixtures().join("tool-xml"), &epf]);
    edtconv(&[&"unpack", &epf, &dir.join("u")]);
    edtconv(&[&"pack", &dir.join("u"), &dir.join("b.epf")]);
    edtconv(&[&"unpack", &dir.join("b.epf"), &dir.join("v")]);
    same_tree(&dir.join("u"), &dir.join("v"), &[]);
}

#[test]
fn check_reports_bsl_ls_json() {
    let dir = tmp("check");
    let report = dir.join("report.json");
    let took = check(&[&"check", &fixtures().join("tool-xml"), &"--json", &report]);
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&report).unwrap()).unwrap();
    assert!(v["fileinfos"].as_array().is_some_and(|f| !f.is_empty()));
    budget("check Tool", took, Duration::from_secs(2));
}

/// EDT -> XML: Tool. Формы ещё не переносятся (Form.xml пропускается).
#[test]
fn tool_edt_to_xml() {
    let dir = tmp("tool-back");
    let took = run(&[&"edt2xml", &fixtures().join("tool-edt"), &dir], &[0, 3]);
    same_tree(&fixtures().join("tool-back"), &dir, &[]);
    budget("edt2xml Tool", took, Duration::from_secs(2));
}

/// ExtApi from EDTCONV_GOLDEN, when present.
#[test]
fn extapi_golden() {
    let Ok(root) = std::env::var("EDTCONV_GOLDEN") else {
        eprintln!("EDTCONV_GOLDEN not set: ExtApi skipped");
        return;
    };
    let root = PathBuf::from(root);
    let out = tmp("extapi-edt");
    let took = edtconv(&[&"xml2edt", &root.join("extapi-xml"), &out]);
    same_tree(&root.join("extapi-edt"), &out, &[".xml-keep"]);
    budget("xml2edt ExtApi", took, Duration::from_secs(3));
    let back = tmp("extapi-back");
    let took = run(&[&"edt2xml", &root.join("extapi-edt-nokeep"), &back], &[0, 3]);
    same_tree(&root.join("extapi-back-nokeep"), &back, &[]);
    budget("edt2xml ExtApi", took, Duration::from_secs(3));
    let took = check(&[&"check", &root.join("extapi-xml")]);
    budget("check ExtApi", took, Duration::from_secs(3));
}

/// cfe2xml of the ExtApi extension: every file as the reference export writes it
/// (`$EDTCONV_GOLDEN/extapi.cfe` → `$EDTCONV_GOLDEN/extapi-cfe-xml`).
#[test]
fn extapi_cfe_golden() {
    let Ok(root) = std::env::var("EDTCONV_GOLDEN") else {
        eprintln!("EDTCONV_GOLDEN not set: ExtApi cfe skipped");
        return;
    };
    let root = PathBuf::from(root);
    if !root.join("extapi.cfe").exists() {
        eprintln!("extapi.cfe not in EDTCONV_GOLDEN: skipped");
        return;
    }
    let out = tmp("extapi-cfe-xml");
    let took = edtconv(&[&"cfe2xml", &root.join("extapi.cfe"), &out]);
    same_tree(&root.join("extapi-cfe-xml"), &out, &[]);
    budget("cfe2xml ExtApi", took, Duration::from_secs(3));
}

fn output(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_edtconv"))
        .args(args)
        .output()
        .expect("run edtconv")
}

/// `--version` and `-V` print the version from Cargo.toml.
#[test]
fn version() {
    for flag in ["--version", "-V"] {
        let out = output(&[flag]);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            format!("edtconv {}", env!("CARGO_PKG_VERSION"))
        );
    }
}

/// Command line errors are in Russian, name the culprit, point to the help, exit with 2.
#[test]
fn russian_cli_errors() {
    let cases: [(&[&str], &[&str]); 4] = [
        (
            &["check", "--limt", "5", "x"],
            &[
                "неизвестный параметр «--limt»",
                "«--limit»",
                "edtconv check --help",
            ],
        ),
        (
            &["chek"],
            &["неизвестная команда «chek»", "«check»", "edtconv --help"],
        ),
        (
            &["xml2epf"],
            &[
                "не указаны обязательные аргументы",
                "<ИСТОЧНИК>",
                "edtconv xml2epf --help",
            ],
        ),
        (
            &["check", "--limit", "abc", "x"],
            &["недопустимое значение «abc»", "--limit"],
        ),
    ];
    for (args, expected) in cases {
        let out = output(args);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {err}");
        assert!(err.starts_with("ошибка: "), "{args:?}: {err}");
        for e in expected {
            assert!(err.contains(e), "{args:?}: no «{e}» in {err}");
        }
        for english in ["error:", "Usage", "tip:", "For more information"] {
            assert!(
                !err.contains(english),
                "{args:?}: English «{english}» in {err}"
            );
        }
    }
    let help = String::from_utf8_lossy(&output(&["check", "--help"]).stdout).to_string();
    assert!(help.contains("edtconv check [ПАРАМЕТРЫ] <ПУТЬ>"), "{help}");
    assert!(!help.contains("[OPTIONS]"), "{help}");
}
