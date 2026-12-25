//! ED-8b: the files beside an object that live in streams of their own (Ext/Aggregates.xml of an accumulation
//! register, Ext/AdditionalIndexes.xml of a catalog, a document, a register) survive XML → cf → XML.
//! Before 0.8.2 cf2xml did not write Aggregates.xml and xml2cf built neither: they were lost.
//! The stream bytes themselves are checked against ibcmd 8.5.4 saves in the unit tests of to_bin::cf::build.
use std::path::{Path, PathBuf};
use std::process::Command;

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        let q = to.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &q);
        } else {
            std::fs::copy(&p, &q).unwrap();
        }
    }
}

fn edtconv(args: &[&Path]) {
    let out = Command::new(env!("CARGO_BIN_EXE_edtconv")).args(args).output().expect("run edtconv");
    assert!(out.status.success(), "edtconv failed: {}", String::from_utf8_lossy(&out.stderr));
}

const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>"#;
const NS: &str = r#"xmlns="http://v8.1c.ru/8.3/xcf/extrnprops" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.18""#;

fn aggregates() -> String {
    let mut x = format!("{HEAD}\n<AccumulationRegisterAggregates {NS}>\n");
    for (i, (use_, per, a, b)) in [("Auto", "Auto", true, false), ("Always", "Nonperiodical", false, true), ("Auto", "Month", true, true), ("Always", "Year", true, false)].iter().enumerate() {
        x += &format!(
            "\t<Aggregate id=\"3a3a0000-0000-0000-0000-00000000000{i}\">\n\t\t<Use>{use_}</Use>\n\t\t<Periodicity>{per}</Periodicity>\n\t\t<Dimensions>\n\t\t\t<Dimension ref=\"AccumulationRegister.Продажи.Dimension.Номенклатура\">{a}</Dimension>\n\t\t\t<Dimension ref=\"AccumulationRegister.Продажи.Dimension.Контрагент\">{b}</Dimension>\n\t\t</Dimensions>\n\t</Aggregate>\n"
        );
    }
    x + "</AccumulationRegisterAggregates>"
}

fn indexes(id: &str, name: &str, table: &str, indexed: &[&str], more: &[&str]) -> String {
    let fields = |tag: &str, f: &[&str]| {
        if f.is_empty() {
            format!("\t\t<{tag}/>\n")
        } else {
            format!("\t\t<{tag}>\n{}\t\t</{tag}>\n", f.iter().map(|x| format!("\t\t\t<Field>{x}</Field>\n")).collect::<String>())
        }
    };
    format!(
        "{HEAD}\n<AdditionalIndexes {NS}>\n\t<AdditionalIndex id=\"{id}\">\n\t\t<Name>{name}</Name>\n\t\t<Table>{table}</Table>\n{}{}\t</AdditionalIndex>\n</AdditionalIndexes>",
        fields("IndexedFields", indexed),
        fields("AdditionalFields", more)
    )
}

fn body(p: &Path) -> String {
    let s = std::fs::read_to_string(p).unwrap_or_else(|_| panic!("нет файла {}", p.display()));
    // the format version follows the build the cf is read as, not the source: it is not compared
    let s = s.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    regex::Regex::new(r#" version="2\.\d+">"#).unwrap().replace(s.trim_end(), " version=\"X\">").into_owned()
}

#[test]
fn aggregates_and_additional_indexes_survive_xml_cf_xml() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/cfg83");
    let w: PathBuf = std::env::temp_dir().join(format!("edtconv-ext-rt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&w);
    let a = w.join("a");
    copy_dir(&src, &a);
    let files = [
        ("AccumulationRegisters/Продажи/Ext/Aggregates.xml", aggregates()),
        ("AccumulationRegisters/Продажи/Ext/AdditionalIndexes.xml", indexes("3b3b0000-0000-0000-0000-000000000001", "ПоКонтрагенту", "AccumulationRegister.Продажи", &["Контрагент", "Period"], &["Номенклатура"])),
        ("Catalogs/Номенклатура/Ext/AdditionalIndexes.xml", indexes("3b3b0000-0000-0000-0000-000000000002", "ПоЦене", "Catalog.Номенклатура", &["Цена", "Code"], &["Description"])),
        ("Documents/ЗаказКлиента/Ext/AdditionalIndexes.xml", indexes("3b3b0000-0000-0000-0000-000000000003", "ПоКонтрагенту", "Document.ЗаказКлиента", &["Контрагент", "Date"], &[])),
    ];
    for (f, x) in &files {
        let p = a.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, x).unwrap();
    }
    let cf = w.join("b.cf");
    let b = w.join("b");
    edtconv(&[Path::new("xml2cf"), &a, &cf]);
    edtconv(&[Path::new("cf2xml"), &cf, &b]);
    let version = regex::Regex::new(r#" version="2\.\d+">"#).unwrap();
    for (f, x) in &files {
        assert_eq!(body(&b.join(f)), version.replace(x.trim_end(), " version=\"X\">"), "{f}");
    }
    let _ = std::fs::remove_dir_all(&w);
}
