//! The subsystems in the check report (`check --report`): the names of the configuration's subsystems and,
//! per file, the subsystems that hold its object (ST-21).
use serde_json::Value;
use std::path::{Path, PathBuf};

fn cfg83() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/cfg83")
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("edtconv-subsys-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// `edtconv check INPUT --report FILE` and the report read back.
fn report(input: &Path) -> Value {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!("edtconv-subsys-{}-{n}.json", std::process::id()));
    let st = std::process::Command::new(env!("CARGO_BIN_EXE_edtconv"))
        .arg("check")
        .arg(input)
        .arg("--report")
        .arg(&out)
        .output()
        .expect("run edtconv");
    assert!(matches!(st.status.code(), Some(0 | 1)), "{}", String::from_utf8_lossy(&st.stderr));
    let v = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    let _ = std::fs::remove_file(&out);
    v
}

fn subsystem_xml(name: &str, items: &[&str]) -> String {
    let items: String = items.iter().map(|i| format!("<xr:Item xsi:type=\"xr:MDObjectRef\">{i}</xr:Item>")).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<MetaDataObject xmlns:xr=\"x\" xmlns:xsi=\"y\"><Subsystem uuid=\"00000000-0000-0000-0000-000000000001\"><Properties><Name>{name}</Name><Content>{items}</Content></Properties></Subsystem></MetaDataObject>"
    )
}

/// A module with a finding (a space missing after `//`).
const MODULE: &str = "//комментарий\nПроцедура А()\nКонецПроцедуры\n";

#[test]
fn report_of_cfg83_names_its_subsystems() {
    let v = report(&cfg83());
    let names: Vec<&str> = v["subsystems"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
    assert_eq!(names, ["Закупки", "НСИ", "Продажи", "Склад", "Финансы"]);
    let sales = names.iter().position(|n| *n == "Продажи").unwrap() as u64;
    let files = v["files"].as_array().unwrap();
    assert!(!files.is_empty());
    let of = |part: &str| -> Option<Vec<u64>> {
        files.iter().find(|f| f["path"].as_str().unwrap().replace('\\', "/").contains(part)).map(|f| {
            f["subsystems"].as_array().map(|a| a.iter().map(|x| x.as_u64().unwrap()).collect()).unwrap_or_default()
        })
    };
    // every file with subsystems names valid indexes
    for f in files {
        for i in f["subsystems"].as_array().into_iter().flatten() {
            assert!((i.as_u64().unwrap() as usize) < names.len());
        }
    }
    let with: Vec<_> = files.iter().filter(|f| f["subsystems"].is_array()).collect();
    assert!(!with.is_empty(), "no file of cfg83 got a subsystem");
    let stock = names.iter().position(|n| *n == "Склад").unwrap() as u64;
    // (only files with findings are listed: the rules may change)
    if let Some(s) = of("Documents/РеализацияТоваров/") {
        assert_eq!(s, [sales, stock], "in two subsystems");
    }
    if let Some(s) = of("CommonModules/ДемоДанные/") {
        assert!(s.is_empty(), "in none");
    }
}

#[test]
fn nested_subsystems_and_uuid_items() {
    let d = tmp("xml");
    write(&d.join("Configuration.xml"), "<MetaDataObject/>");
    write(&d.join("Catalogs/Товары.xml"), "<MetaDataObject><Catalog uuid=\"11111111-2222-3333-4444-555555555555\"><Properties/></Catalog></MetaDataObject>");
    write(&d.join("Catalogs/Товары/Ext/ObjectModule.bsl"), MODULE);
    write(&d.join("Documents/Чек/Forms/Форма/Ext/Form/Module.bsl"), MODULE);
    write(&d.join("CommonModules/Общий/Ext/Module.bsl"), MODULE);
    write(&d.join("Ext/SessionModule.bsl"), MODULE);
    write(&d.join("Subsystems/Продажи.xml"), &subsystem_xml("Продажи", &["CommonModule.Общий"]));
    write(
        &d.join("Subsystems/Продажи/Subsystems/Розница.xml"),
        &subsystem_xml("Розница", &["Document.Чек", "11111111-2222-3333-4444-555555555555", "99999999-2222-3333-4444-555555555555"]),
    );
    write(&d.join("Subsystems/НСИ.xml"), &subsystem_xml("НСИ", &["Catalog.Товары"]));

    let v = report(&d);
    assert_eq!(v["subsystems"], serde_json::json!(["НСИ", "Продажи", "Продажи.Розница"]));
    let subs_of = |part: &str| {
        let f = v["files"].as_array().unwrap().iter().find(|f| f["path"].as_str().unwrap().replace('\\', "/").contains(part)).unwrap();
        f["subsystems"].clone()
    };
    assert_eq!(subs_of("Товары/Ext"), serde_json::json!([0, 2]), "by name and by UUID; the UUID of no object stays out");
    assert_eq!(subs_of("Чек/Forms"), serde_json::json!([2]));
    assert_eq!(subs_of("CommonModules"), serde_json::json!([1]));
    assert_eq!(subs_of("Ext/SessionModule"), Value::Null, "the configuration's own module is in no subsystem");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn edt_project_subsystems() {
    let d = tmp("edt");
    write(&d.join("DT-INF/PROJECT.PMF"), "");
    write(&d.join("src/Configuration/Configuration.mdo"), "<mdclass:Configuration/>");
    write(&d.join("src/Catalogs/Товары/ObjectModule.bsl"), MODULE);
    write(&d.join("src/Subsystems/Склад/Склад.mdo"), "<mdclass:Subsystem><name>Склад</name></mdclass:Subsystem>");
    write(
        &d.join("src/Subsystems/Склад/Subsystems/Остатки/Остатки.mdo"),
        "<mdclass:Subsystem><name>Остатки</name><content>Catalog.Товары</content></mdclass:Subsystem>",
    );
    let v = report(&d);
    assert_eq!(v["subsystems"], serde_json::json!(["Склад", "Склад.Остатки"]));
    let f = &v["files"].as_array().unwrap().iter().find(|f| f["path"].as_str().unwrap().contains("Товары")).unwrap();
    assert_eq!(f["subsystems"], serde_json::json!([1]));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn single_module_or_plain_folder_has_no_subsystems() {
    let d = tmp("plain");
    write(&d.join("a/Module.bsl"), MODULE);
    let v = report(&d);
    assert!(v.get("subsystems").is_none());
    assert!(v["files"].as_array().unwrap().iter().all(|f| f.get("subsystems").is_none()));
    let v = report(&d.join("a/Module.bsl"));
    assert!(v.get("subsystems").is_none());
    let _ = std::fs::remove_dir_all(&d);
}
