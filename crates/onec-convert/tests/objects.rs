//! New objects and borrowing (ED-6): every kind in an XML dump and an EDT project, borrowing from an XML or
//! EDT configuration; the result converts both ways without gaps and builds. `new-cfg` / `new-ext` are an empty
//! configuration and its extension (made by cc-1c-skills cf-init / cfe-init, MIT, docs/ORIGINS.md).
use onec_convert::api::objects::{self, KINDS};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("edtconv-objects-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn copy(from: &Path, to: &Path) {
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        let t = to.join(e.file_name());
        if p.is_dir() {
            std::fs::create_dir_all(&t).unwrap();
            copy(&p, &t);
        } else {
            std::fs::copy(&p, &t).unwrap();
        }
    }
}

fn edtconv(args: &[&dyn AsRef<std::ffi::OsStr>]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_edtconv")).args(args.iter().map(|a| a.as_ref())).output().expect("run edtconv")
}

fn ok(o: &Output, what: &str) {
    assert_eq!(o.status.code(), Some(0), "{what}: {}\n{}", String::from_utf8_lossy(&o.stderr), String::from_utf8_lossy(&o.stdout));
}

fn read(p: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(p).unwrap()).trim_start_matches('\u{feff}').to_string()
}

/// Uuids out, so two creations compare.
fn shape(s: &str) -> String {
    regex::Regex::new(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}").unwrap().replace_all(s, "U").into_owned()
}

fn name_of(class: &str) -> String {
    format!("Новый{class}")
}

#[test]
fn every_kind_in_xml_and_edt() {
    let d = tmp("own");
    let xml = d.join("xml");
    std::fs::create_dir_all(&xml).unwrap();
    copy(&fixtures().join("new-cfg"), &xml);
    for k in KINDS {
        let m = objects::create(&xml, k.class, &name_of(k.class), "").unwrap();
        assert!(m.module.exists(), "{}", m.module.display());
    }
    let list = objects::objects(&xml).unwrap();
    assert_eq!(list.len(), KINDS.len());
    // the dump keeps its version, the synonym comes from the name, the order is the Configurator's
    let cat = read(&xml.join("Catalogs/НовыйCatalog.xml"));
    assert!(cat.contains(r#"version="2.18""#) && cat.contains("<v8:content>Новый catalog</v8:content>"));
    let cfg = read(&xml.join("Configuration.xml"));
    let pos = |c: &str| cfg.find(&format!("<{c}>")).unwrap();
    assert!(pos("Language") < pos("CommonModule") && pos("CommonModule") < pos("Constant") && pos("Catalog") < pos("Document"));
    assert!(pos("Report") < pos("DataProcessor") && pos("DataProcessor") < pos("InformationRegister"));
    // a name twice, or not a name: refused
    assert!(objects::create(&xml, "Catalog", "НовыйCatalog", "").is_err());
    assert!(objects::create(&xml, "Catalog", "1Каталог", "").is_err());
    // XML → EDT → XML gives the dump back, the dump builds
    ok(&edtconv(&[&"xml2edt", &xml, &d.join("edt"), &"--no-keep"]), "xml2edt");
    ok(&edtconv(&[&"edt2xml", &d.join("edt"), &d.join("back")]), "edt2xml");
    for k in KINDS {
        let f = format!("{}/{}.xml", k.folder, name_of(k.class));
        assert_eq!(read(&d.join("back").join(&f)).replace("version=\"2.20\"", "version=\"2.18\""), read(&xml.join(&f)), "{f}");
    }
    ok(&edtconv(&[&"xml2cf", &xml, &d.join("a.cf")]), "xml2cf");

    // the same in an EDT project: the same XML comes out of it
    let edt = d.join("edt2");
    ok(&edtconv(&[&"xml2edt", &fixtures().join("new-cfg"), &edt, &"--no-keep"]), "xml2edt empty");
    for k in KINDS {
        objects::create(&edt, k.class, &name_of(k.class), "").unwrap();
    }
    assert_eq!(objects::objects(&edt).unwrap().len(), KINDS.len());
    ok(&edtconv(&[&"edt2xml", &edt, &d.join("back2")]), "edt2xml of the EDT project");
    for k in KINDS {
        let f = format!("{}/{}.xml", k.folder, name_of(k.class));
        assert_eq!(shape(&read(&d.join("back2").join(&f)).replace("version=\"2.20\"", "version=\"2.18\"")), shape(&read(&xml.join(&f))), "{f}");
    }
    ok(&edtconv(&[&"edt2cf", &edt, &d.join("b.cf")]), "edt2cf");
}

#[test]
fn borrowing_from_xml_and_edt() {
    let d = tmp("adopt");
    let base = d.join("base");
    std::fs::create_dir_all(&base).unwrap();
    copy(&fixtures().join("new-cfg"), &base);
    for k in KINDS {
        objects::create(&base, k.class, &name_of(k.class), "").unwrap();
    }
    // a common module for the server and the client, a periodic register: the modes go with the borrowing
    let cm = base.join("CommonModules/НовыйCommonModule.xml");
    std::fs::write(&cm, read(&cm).replace("<ClientManagedApplication>false<", "<ClientManagedApplication>true<")).unwrap();
    let ir = base.join("InformationRegisters/НовыйInformationRegister.xml");
    let t = read(&ir);
    assert!(t.contains("<InformationRegisterPeriodicity>Nonperiodical<"));
    std::fs::write(&ir, t.replace("<InformationRegisterPeriodicity>Nonperiodical<", "<InformationRegisterPeriodicity>Day<")).unwrap();

    let ext = d.join("ext");
    std::fs::create_dir_all(&ext).unwrap();
    copy(&fixtures().join("new-ext"), &ext);
    assert!(objects::is_extension(&ext) && !objects::is_extension(&base));
    assert_eq!(objects::name_prefix(&ext).as_deref(), Some("Р_"));
    for k in KINDS {
        objects::adopt(&ext, &base, k.class, &name_of(k.class)).unwrap();
    }
    assert!(objects::adopt(&ext, &base, "Catalog", "НовыйCatalog").is_err(), "twice");
    assert!(objects::adopt(&ext, &base, "Catalog", "Нет").is_err(), "not in the configuration");
    let list = objects::objects(&ext).unwrap();
    assert!(list.len() == KINDS.len() && list.iter().all(|o| o.adopted));

    let id = |f: &str| regex::Regex::new(r#"uuid="([^"]+)""#).unwrap().captures(&read(&base.join(f))).unwrap()[1].to_string();
    let cat = read(&ext.join("Catalogs/НовыйCatalog.xml"));
    assert!(cat.contains("<ObjectBelonging>Adopted</ObjectBelonging>"));
    assert!(cat.contains(&format!("<ExtendedConfigurationObject>{}</ExtendedConfigurationObject>", id("Catalogs/НовыйCatalog.xml"))));
    assert!(cat.contains("<CodeLength>9</CodeLength>") && cat.contains("<CodeAllowedLength>Variable</CodeAllowedLength>"));
    let cm = read(&ext.join("CommonModules/НовыйCommonModule.xml"));
    assert!(cm.contains("<ClientManagedApplication>true</ClientManagedApplication>") && cm.contains("<Server>true</Server>"), "{cm}");
    assert!(read(&ext.join("InformationRegisters/НовыйInformationRegister.xml")).contains("<InformationRegisterPeriodicity>Day<"));
    assert!(read(&ext.join("Documents/НовыйDocument.xml")).contains("<RegisterRecords/>"));
    // an own object of the extension next to the borrowed ones
    objects::create(&ext, "Catalog", "Р_Свой", "").unwrap();
    ok(&edtconv(&[&"xml2cfe", &ext, &d.join("a.cfe")]), "xml2cfe");
    ok(&edtconv(&[&"xml2edt", &ext, &d.join("ext-edt"), &"--no-keep"]), "xml2edt of the extension");
    ok(&edtconv(&[&"edt2xml", &d.join("ext-edt"), &d.join("ext-back")]), "edt2xml of the extension");

    // EDT: the configuration and the extension as EDT projects, the same borrowing
    let base_edt = d.join("base-edt");
    ok(&edtconv(&[&"xml2edt", &base, &base_edt, &"--no-keep"]), "xml2edt base");
    let ext_edt = d.join("ext-edt2");
    ok(&edtconv(&[&"xml2edt", &fixtures().join("new-ext"), &ext_edt, &"--no-keep"]), "xml2edt empty extension");
    for k in KINDS {
        objects::adopt(&ext_edt, &base_edt, k.class, &name_of(k.class)).unwrap();
    }
    ok(&edtconv(&[&"edt2xml", &ext_edt, &d.join("ext-back2")]), "edt2xml of the EDT extension");
    for k in KINDS {
        let f = format!("{}/{}.xml", k.folder, name_of(k.class));
        assert_eq!(shape(&read(&d.join("ext-back2").join(&f))), shape(&read(&d.join("ext-back").join(&f))), "{f}");
    }
}
