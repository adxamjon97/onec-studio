//! Regressions of the data the converter lost (comparison with v8conv, 20.12.2026): each case once lost
//! something silently. The samples are synthetic or our own (no client configuration in the repository):
//! `ext854-min` — an 8.5.4 (2.22) extension of four objects, `tool-xml` / `tool-edt` — the Tool processor.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("edtconv-losses-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn edtconv(args: &[&dyn AsRef<std::ffi::OsStr>]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_edtconv")).args(args.iter().map(|a| a.as_ref())).output().expect("run edtconv")
}

fn code(o: &Output) -> i32 {
    o.status.code().unwrap_or(-1)
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out.sort();
    out
}

/// The files of `a` that `b` does not have byte for byte (and the ones only `b` has).
fn differ(a: &Path, b: &Path, skip: &[&str]) -> Vec<String> {
    let (fa, fb) = (files(a), files(b));
    let mut out: Vec<String> = fa
        .iter()
        .filter(|f| !skip.contains(&f.as_str()))
        .filter(|f| std::fs::read(a.join(f)).ok() != std::fs::read(b.join(f)).ok())
        .cloned()
        .collect();
    out.extend(fb.iter().filter(|f| !fa.contains(f)).map(|f| format!("+{f}")));
    out
}

fn read(p: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(p).unwrap()).into_owned()
}

/// 8.5.4: the project remembers the platform, edt2xml writes 2.22 with its properties where the dump had them
/// (it wrote 2.21, dropped ActionOnConfigurationObjectMissing and put the extension's properties into
/// ChildObjects).
#[test]
fn ext854_keeps_its_format_and_properties() {
    let src = fixtures().join("ext854-min");
    let d = tmp("854");
    let o = edtconv(&[&"xml2edt", &src, &d.join("edt"), &"--no-keep"]);
    assert!(matches!(code(&o), 0 | 3), "{}", err(&o));
    assert!(read(&d.join("edt/DT-INF/PROJECT.PMF")).contains("Runtime-Version: 8.5.4"));
    let o = edtconv(&[&"edt2xml", &d.join("edt"), &d.join("xml")]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    // only the command interface states (EDT does not hold them) differ without .xml-keep
    assert_eq!(differ(&src, &d.join("xml"), &[]), vec!["Configuration.xml".to_string()]);
    let cfg = read(&d.join("xml/Configuration.xml"));
    assert!(cfg.contains(r#"version="2.22""#) && cfg.contains("xmlns:pal="));
    assert!(cfg.contains("<ActionOnConfigurationObjectMissing>Auto</ActionOnConfigurationObjectMissing>\r\n\t\t\t<KeepMapping"));
    assert!(cfg.contains("<xr:AdoptedObject>Error</xr:AdoptedObject>"));
    let tail = &cfg[cfg.find("<ChildObjects>").unwrap()..];
    assert!(!tail.contains("ActionOn"), "extension properties went into ChildObjects");
    // a borrowed register keeps its empty ChildObjects, a report its analytics schema
    assert!(read(&d.join("xml/AccumulationRegisters/СвободныеОстатки.xml")).contains("<ChildObjects/>"));
    assert!(read(&d.join("xml/Reports/П_Отчёт.xml")).contains("<MainAnalyticsSystemSchema/>"));
}

/// .xml-keep: what EDT does not hold comes back byte for byte; after an edit in EDT the kept changes go in by
/// their context and the edit stays.
#[test]
fn xml_keep_gives_the_dump_back() {
    for name in ["ext854-min", "tool-xml"] {
        let src = fixtures().join(name);
        let d = tmp(&format!("keep-{name}"));
        let o = edtconv(&[&"xml2edt", &src, &d.join("edt")]);
        assert!(matches!(code(&o), 0 | 3), "{}", err(&o));
        let o = edtconv(&[&"edt2xml", &d.join("edt"), &d.join("xml")]);
        assert_eq!(code(&o), 0, "{name}: {}", err(&o));
        assert_eq!(differ(&src, &d.join("xml"), &["ConfigDumpInfo.xml"]), Vec::<String>::new(), "{name}");
    }
    let src = fixtures().join("ext854-min");
    let d = tmp("keep-edit");
    edtconv(&[&"xml2edt", &src, &d.join("edt")]);
    assert!(read(&d.join("edt/.xml-keep")).contains("Configuration.xml"));
    let mdo = d.join("edt/src/Configuration/Configuration.mdo");
    std::fs::write(&mdo, read(&mdo).replace("Пример расширения 8.5.4", "Изменено в EDT")).unwrap();
    let o = edtconv(&[&"edt2xml", &d.join("edt"), &d.join("xml")]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let cfg = read(&d.join("xml/Configuration.xml"));
    assert!(cfg.contains("Изменено в EDT"));
    assert_eq!(cfg, read(&src.join("Configuration.xml")).replace("Пример расширения 8.5.4", "Изменено в EDT"));
}

/// ST-32: the 8.5.4 extension builds whole — the root record 79 (check of the extended properties, actions when
/// extended objects are missing, type reduction), the action of every adopted object — and reads back the same.
#[test]
fn ext854_cfe_builds_its_properties() {
    let src = fixtures().join("ext854-min");
    let d = tmp("854cfe");
    let o = edtconv(&[&"xml2cfe", &src, &d.join("a.cfe"), &"--require-complete"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let o = edtconv(&[&"cf2xml", &d.join("a.cfe"), &d.join("xml")]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let cfg = read(&d.join("xml/Configuration.xml"));
    assert!(cfg.contains(r#"version="2.22""#));
    for p in [
        "<DefaultExtensionPropertyCheckAction>Error</DefaultExtensionPropertyCheckAction>",
        "<TypeReductionByConfigurationExtensionMode>TransformValues</TypeReductionByConfigurationExtensionMode>",
        "<xr:AdoptedObject>Error</xr:AdoptedObject>",
        "<ActionOnConfigurationObjectMissing>Auto</ActionOnConfigurationObjectMissing>",
    ] {
        assert!(cfg.contains(p), "{p}");
    }
    assert!(read(&d.join("xml/Catalogs/ВидыЦен.xml")).contains("<ActionOnConfigurationObjectMissing>Auto</ActionOnConfigurationObjectMissing>"));
    // other values come back as written
    let s2 = d.join("src2");
    std::fs::create_dir_all(&s2).unwrap();
    for e in walk(&src) {
        let rel = e.strip_prefix(&src).unwrap();
        std::fs::create_dir_all(s2.join(rel).parent().unwrap()).unwrap();
        std::fs::copy(&e, s2.join(rel)).unwrap();
    }
    let c = s2.join("Configuration.xml");
    let text = read(&c)
        .replace("<DefaultExtensionPropertyCheckAction>Error<", "<DefaultExtensionPropertyCheckAction>Ignore<")
        .replace("<TypeReductionByConfigurationExtensionMode>TransformValues<", "<TypeReductionByConfigurationExtensionMode>Deny<")
        .replace("<xr:CheckedObject>Error<", "<xr:CheckedObject>Warning<");
    std::fs::write(&c, &text).unwrap();
    let k = s2.join("Catalogs/ВидыЦен.xml");
    std::fs::write(&k, read(&k).replace("<ActionOnConfigurationObjectMissing>Auto<", "<ActionOnConfigurationObjectMissing>Ignore<")).unwrap();
    let o = edtconv(&[&"xml2cfe", &s2, &d.join("b.cfe"), &"--require-complete"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    edtconv(&[&"cf2xml", &d.join("b.cfe"), &d.join("xml2")]);
    let cfg = read(&d.join("xml2/Configuration.xml"));
    assert!(cfg.contains("<DefaultExtensionPropertyCheckAction>Ignore<") && cfg.contains("<TypeReductionByConfigurationExtensionMode>Deny<") && cfg.contains("<xr:CheckedObject>Warning<"), "{cfg}");
    assert!(read(&d.join("xml2/Catalogs/ВидыЦен.xml")).contains("<ActionOnConfigurationObjectMissing>Ignore<"));
}

fn walk(d: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(d).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() { out.extend(walk(&p)) } else { out.push(p) }
    }
    out
}

/// Exit codes: 3 — written, but not all converted (it was 0); `--require-complete` makes it 1; `--warnings`
/// lists why (here: a property the builder has no rule for).
#[test]
fn exit_code_says_what_is_not_converted() {
    let d = tmp("codes");
    let src = d.join("src");
    let orig = fixtures().join("ext854-min");
    for e in walk(&orig) {
        let rel = e.strip_prefix(&orig).unwrap();
        std::fs::create_dir_all(src.join(rel).parent().unwrap()).unwrap();
        std::fs::copy(&e, src.join(rel)).unwrap();
    }
    let c = src.join("Configuration.xml");
    std::fs::write(&c, read(&c).replacen("<NamePrefix>", "<UnknownProperty>1</UnknownProperty>\r\n\t\t\t<NamePrefix>", 1)).unwrap();
    let o = edtconv(&[&"xml2cfe", &src, &d.join("a.cfe"), &"--warnings", &d.join("w.json")]);
    assert_eq!(code(&o), 3, "{}", err(&o));
    assert!(d.join("a.cfe").exists());
    let w: serde_json::Value = serde_json::from_str(&read(&d.join("w.json"))).unwrap();
    assert_eq!(w["exitCode"], 3);
    assert!(w["notes"].as_array().is_some_and(|n| n.iter().any(|x| x.as_str().unwrap_or("").contains("UnknownProperty"))));
    let o = edtconv(&[&"xml2cfe", &src, &d.join("b.cfe"), &"--require-complete"]);
    assert_eq!(code(&o), 1, "{}", err(&o));
    // a complete conversion stays 0
    let o = edtconv(&[&"xml2edt", &fixtures().join("tool-xml"), &d.join("tool-edt")]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    // a project edited so that the kept changes have no place: 3, and edt2cfe with --require-complete builds nothing
    let e = d.join("edt");
    edtconv(&[&"xml2edt", &src, &e]);
    // the project edited where the kept change was (here: its .xml-keep says the place had other lines)
    let keep = e.join(".xml-keep");
    let mut k: serde_json::Value = serde_json::from_str(&read(&keep)).unwrap();
    let f = &mut k["files"]["Configuration.xml"];
    f["gen"] = "edited".into();
    f["hunks"][0]["before"] = serde_json::json!(["\t\t<Gone/>\r\n"]);
    std::fs::write(&keep, serde_json::to_string(&k).unwrap()).unwrap();
    let o = edtconv(&[&"edt2xml", &e, &d.join("x")]);
    assert_eq!(code(&o), 3, "{}", err(&o));
    assert!(err(&o).contains("xml-keep-stale"));
    let o = edtconv(&[&"edt2cfe", &e, &d.join("c.cfe"), &"--require-complete"]);
    assert_eq!(code(&o), 1, "{}", err(&o));
    assert!(!d.join("c.cfe").exists());
}

/// EDT → XML of an external processor: the form's main attribute is `ExternalDataProcessorObject.X` (was
/// `ExternalDataProcessor.X`: the form lost its object), the 8.5 form keeps ShowCommandBar and its
/// UseInInterfaceCompatibilityMode.
#[test]
fn external_form_object_and_85_properties() {
    let d = tmp("ext-form");
    let o = edtconv(&[&"edt2xml", &fixtures().join("tool-edt"), &d]);
    assert!(matches!(code(&o), 0 | 3), "{}", err(&o));
    let f = read(&d.join("Tool1C/Forms/Форма/Ext/Form.xml"));
    assert!(f.contains("cfg:ExternalDataProcessorObject.Tool1C") && !f.contains("cfg:ExternalDataProcessor.Tool1C<"));
    // the same project as an 8.5 one
    let p = tmp("ext-form-85");
    for f in files(&fixtures().join("tool-edt")) {
        let to = p.join(&f);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(fixtures().join("tool-edt").join(&f), &to).unwrap();
    }
    let pmf = p.join("DT-INF/PROJECT.PMF");
    let t = read(&pmf);
    let t = regex::Regex::new(r"Runtime-Version: \S+").unwrap().replace(&t, "Runtime-Version: 8.5.1").into_owned();
    std::fs::write(&pmf, t).unwrap();
    let o = edtconv(&[&"edt2xml", &p, &d.join("85")]);
    assert!(matches!(code(&o), 0 | 3), "{}", err(&o));
    let f = read(&d.join("85/Tool1C/Forms/Форма/Ext/Form.xml"));
    assert!(f.contains(r#"version="2.21""#));
    assert!(f.contains("<CommandBarLocation>None</CommandBarLocation>\r\n\t<ShowCommandBar>false</ShowCommandBar>"));
    assert!(read(&d.join("85/Tool1C/Forms/Форма.xml")).contains("<UseInInterfaceCompatibilityMode>Any</UseInInterfaceCompatibilityMode>"));
}

/// ST-31: a form an extension borrows keeps its base form (BaseForm), which cf2xml did not write and xml2cfe
/// did not build; the call types of its events and the 8.5.4 policy on a change of the parent come back too.
/// The sample is the demo's common form borrowed in 8.5.4 with two events and an own label.
#[test]
fn borrowed_form_keeps_its_base_form() {
    let src = fixtures().join("ext854-borrowed");
    let d = tmp("borrowed");
    let o = edtconv(&[&"xml2cfe", &src, &d.join("a.cfe"), &"--require-complete"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let o = edtconv(&[&"cf2xml", &d.join("a.cfe"), &d.join("xml")]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(differ(&src, &d.join("xml"), &[]), vec!["+ConfigDumpInfo.xml".to_string()]);
    let form = read(&d.join("xml/CommonForms/Звонок/Ext/Form.xml"));
    assert!(form.contains("<BaseForm version=") && form.contains(r#"callType="After""#), "{form}");
    // another policy is built, not dropped
    let s2 = d.join("src2");
    for e in walk(&src) {
        let rel = e.strip_prefix(&src).unwrap();
        std::fs::create_dir_all(s2.join(rel).parent().unwrap()).unwrap();
        std::fs::copy(&e, s2.join(rel)).unwrap();
    }
    let k = s2.join("CommonForms/Звонок.xml");
    std::fs::write(&k, read(&k).replace("<ActionOnConfigurationExtensionChangeError>Warning<", "<ActionOnConfigurationExtensionChangeError>Ignore<")).unwrap();
    let o = edtconv(&[&"xml2cfe", &s2, &d.join("b.cfe"), &"--require-complete"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    edtconv(&[&"cf2xml", &d.join("b.cfe"), &d.join("xml2")]);
    assert!(read(&d.join("xml2/CommonForms/Звонок.xml")).contains("<ActionOnConfigurationExtensionChangeError>Ignore<"));
}

fn edtconv_env(env: &[(&str, &str)], args: &[&dyn AsRef<std::ffi::OsStr>]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_edtconv"));
    c.args(args.iter().map(|a| a.as_ref()));
    for (k, v) in env {
        c.env(k, v);
    }
    c.output().expect("run edtconv")
}

/// ST-26: a configuration's objects are converted on all cores; the result is the one of one thread, stream for
/// stream and file for file (the sample: a new configuration with objects of several kinds, made by `object new`).
#[test]
fn all_cores_give_what_one_thread_gives() {
    let d = tmp("cores");
    let src = d.join("cfg");
    for e in walk(&fixtures().join("new-cfg")) {
        let rel = e.strip_prefix(fixtures().join("new-cfg")).unwrap();
        std::fs::create_dir_all(src.join(rel).parent().unwrap()).unwrap();
        std::fs::copy(&e, src.join(rel)).unwrap();
    }
    for (kind, name) in [("Catalog", "Товары"), ("Document", "Заказ"), ("Enum", "Виды"), ("CommonModule", "Общий"), ("InformationRegister", "Цены"), ("Report", "Продажи"), ("DataProcessor", "Загрузка"), ("Constant", "Валюта")] {
        let o = edtconv(&[&"object", &"new", &src, &kind, &name]);
        assert_eq!(code(&o), 0, "{kind} {name}: {}", err(&o));
    }
    let par = [("EDTCONV_PARALLEL_MIN", "1")];
    let one = [("EDTCONV_SERIAL", "1")];
    let o = edtconv_env(&par, &[&"xml2cf", &src, &d.join("p.cf")]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let o = edtconv_env(&one, &[&"xml2cf", &src, &d.join("s.cf")]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    edtconv(&[&"unpack", &d.join("p.cf"), &d.join("pu")]);
    edtconv(&[&"unpack", &d.join("s.cf"), &d.join("su")]);
    assert!(files(&d.join("pu")).len() > 10);
    assert_eq!(differ(&d.join("su"), &d.join("pu"), &["versions"]), Vec::<String>::new());
    let a = edtconv_env(&par, &[&"cf2xml", &d.join("s.cf"), &d.join("px")]);
    let b = edtconv_env(&one, &[&"cf2xml", &d.join("s.cf"), &d.join("sx")]);
    assert_eq!((code(&a), code(&b)), (0, 0), "{}", err(&a));
    assert_eq!(differ(&d.join("sx"), &d.join("px"), &[]), Vec::<String>::new());
    assert_eq!(String::from_utf8_lossy(&a.stdout).lines().filter(|l| l.starts_with("примечание")).collect::<Vec<_>>(), String::from_utf8_lossy(&b.stdout).lines().filter(|l| l.starts_with("примечание")).collect::<Vec<_>>());
}

/// An extension's form with what EDT keeps as written and the platform resolves (the ExtApi build of 20.12.2026,
/// synthesized): a standard attribute named in Russian in a data path (`Запись.Период`) and a style item of the
/// base configuration (`style:ПоясняющийТекст`, not adopted) are built into the .cfe, not dropped.
#[test]
fn extension_form_keeps_base_style_and_russian_standard_attribute() {
    let d = tmp("ext-base-style");
    let src = d.join("ext");
    for e in walk(&fixtures().join("new-ext")) {
        let rel = e.strip_prefix(fixtures().join("new-ext")).unwrap();
        std::fs::create_dir_all(src.join(rel).parent().unwrap()).unwrap();
        std::fs::copy(&e, src.join(rel)).unwrap();
    }
    let o = edtconv(&[&"object", &"new", &src, &"InformationRegister", &"Журнал"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let reg = src.join("InformationRegisters/Журнал.xml");
    let t = read(&reg)
        .replace("<InformationRegisterPeriodicity>Nonperiodical<", "<InformationRegisterPeriodicity>Second<")
        .replacen("</ChildObjects>", "\t<Form>ФормаЗаписи</Form>\r\n\t\t</ChildObjects>", 1);
    std::fs::write(&reg, t).unwrap();
    let fdir = src.join("InformationRegisters/Журнал/Forms");
    std::fs::create_dir_all(fdir.join("ФормаЗаписи/Ext")).unwrap();
    let head = r#"<?xml version="1.0" encoding="UTF-8"?>"#;
    std::fs::write(
        fdir.join("ФормаЗаписи.xml"),
        format!(
            r#"{head}
<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:app="http://v8.1c.ru/8.2/managed-application/core" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.20">
	<Form uuid="5b0b6a52-6f7e-4c43-9c1e-2f4f6a1d0a11">
		<Properties>
			<Name>ФормаЗаписи</Name>
			<Synonym/>
			<Comment/>
			<FormType>Managed</FormType>
			<IncludeHelpInContents>false</IncludeHelpInContents>
			<UsePurposes>
				<v8:Value xsi:type="app:ApplicationUsePurpose">PlatformApplication</v8:Value>
			</UsePurposes>
		</Properties>
	</Form>
</MetaDataObject>"#
        ),
    )
    .unwrap();
    std::fs::write(
        fdir.join("ФормаЗаписи/Ext/Form.xml"),
        format!(
            r#"{head}
<Form xmlns="http://v8.1c.ru/8.3/xcf/logform" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.20">
	<AutoCommandBar name="ФормаКоманднаяПанель" id="-1"/>
	<ChildItems>
		<LabelDecoration name="Подсказка" id="1">
			<TextColor>style:ПоясняющийТекст</TextColor>
			<ContextMenu name="ПодсказкаКонтекстноеМеню" id="2"/>
			<ExtendedTooltip name="ПодсказкаРасширеннаяПодсказка" id="3"/>
		</LabelDecoration>
		<InputField name="Период" id="4">
			<DataPath>Запись.Период</DataPath>
			<ContextMenu name="ПериодКонтекстноеМеню" id="5"/>
			<ExtendedTooltip name="ПериодРасширеннаяПодсказка" id="6"/>
		</InputField>
	</ChildItems>
	<Attributes>
		<Attribute name="Запись" id="1">
			<Type>
				<v8:Type>cfg:InformationRegisterRecordManager.Журнал</v8:Type>
			</Type>
			<MainAttribute>true</MainAttribute>
			<SavedData>true</SavedData>
		</Attribute>
	</Attributes>
</Form>"#
        ),
    )
    .unwrap();
    let o = edtconv(&[&"xml2cfe", &src, &d.join("e.cfe")]);
    let out = String::from_utf8_lossy(&o.stdout).into_owned() + &err(&o);
    assert!(!out.contains("ПоясняющийТекст\n") && !out.contains("путь Запись.Период"), "{out}");
    let o = edtconv(&[&"cfe2xml", &d.join("e.cfe"), &d.join("back")]);
    assert!(matches!(code(&o), 0 | 3), "{}", err(&o));
    let f = read(&d.join("back/InformationRegisters/Журнал/Forms/ФормаЗаписи/Ext/Form.xml"));
    assert!(f.contains("<DataPath>Запись.Period</DataPath>"), "{f}");
    assert!(f.contains("ad87bd29-0ad1-4da4-ac62-38e714e0cb9f"), "{f}");
}

/// ED-8d: form properties of 8.5 that cf2xml lost — the form's ChildItemsTitleLocation, a collapsible group's
/// ControlRepresentation=ButtonInParentElement, the title of the Create buttons group — build into an 8.5.4 .cfe
/// and read back.
#[test]
fn form85_properties_come_back() {
    let d = tmp("form85");
    let src = d.join("ext");
    let orig = fixtures().join("ext854-min");
    for e in walk(&orig) {
        let rel = e.strip_prefix(&orig).unwrap();
        std::fs::create_dir_all(src.join(rel).parent().unwrap()).unwrap();
        std::fs::copy(&e, src.join(rel)).unwrap();
    }
    let o = edtconv(&[&"object", &"new", &src, &"DataProcessor", &"П_Панель"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let dp = src.join("DataProcessors/П_Панель.xml");
    let t = read(&dp);
    let t = if t.contains("<ChildObjects/>") {
        t.replace("<ChildObjects/>", "<ChildObjects>\r\n\t\t\t<Form>Форма</Form>\r\n\t\t</ChildObjects>")
    } else {
        t.replacen("</ChildObjects>", "\t<Form>Форма</Form>\r\n\t\t</ChildObjects>", 1)
    };
    std::fs::write(&dp, t).unwrap();
    let fdir = src.join("DataProcessors/П_Панель/Forms");
    std::fs::create_dir_all(fdir.join("Форма/Ext")).unwrap();
    let head = r#"<?xml version="1.0" encoding="UTF-8"?>"#;
    std::fs::write(
        fdir.join("Форма.xml"),
        format!(
            r#"{head}
<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:app="http://v8.1c.ru/8.2/managed-application/core" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.22">
	<Form uuid="7c1e3a52-0d1f-4b8e-9a77-3f2b6c4d5e61">
		<Properties>
			<Name>Форма</Name>
			<Synonym/>
			<Comment/>
			<FormType>Managed</FormType>
			<IncludeHelpInContents>false</IncludeHelpInContents>
			<UsePurposes>
				<v8:Value xsi:type="app:ApplicationUsePurpose">PlatformApplication</v8:Value>
			</UsePurposes>
		</Properties>
	</Form>
</MetaDataObject>"#
        ),
    )
    .unwrap();
    std::fs::write(
        fdir.join("Форма/Ext/Form.xml"),
        format!(
            r#"{head}
<Form xmlns="http://v8.1c.ru/8.3/xcf/logform" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.22">
	<ChildItemsTitleLocation>LeftIfPossible</ChildItemsTitleLocation>
	<CreateButtonsGroupTitle>
		<v8:item>
			<v8:lang>ru</v8:lang>
			<v8:content>Написать</v8:content>
		</v8:item>
	</CreateButtonsGroupTitle>
	<AutoCommandBar name="ФормаКоманднаяПанель" id="-1"/>
	<ChildItems>
		<UsualGroup name="Итоги" id="1">
			<Behavior>Collapsible</Behavior>
			<Collapsed>true</Collapsed>
			<ControlRepresentation>ButtonInParentElement</ControlRepresentation>
			<ExtendedTooltip name="ИтогиРасширеннаяПодсказка" id="2"/>
		</UsualGroup>
	</ChildItems>
	<Attributes>
		<Attribute name="Объект" id="1">
			<Type>
				<v8:Type>cfg:DataProcessorObject.П_Панель</v8:Type>
			</Type>
			<MainAttribute>true</MainAttribute>
		</Attribute>
	</Attributes>
</Form>"#
        ),
    )
    .unwrap();
    let o = edtconv(&[&"xml2cfe", &src, &d.join("e.cfe")]);
    assert!(matches!(code(&o), 0 | 3), "{}", err(&o));
    let o = edtconv(&[&"cf2xml", &d.join("e.cfe"), &d.join("back")]);
    assert!(matches!(code(&o), 0 | 3), "{}", err(&o));
    let f = read(&d.join("back/DataProcessors/П_Панель/Forms/Форма/Ext/Form.xml"));
    for p in [
        "<ChildItemsTitleLocation>LeftIfPossible</ChildItemsTitleLocation>",
        "<v8:content>Написать</v8:content>",
        "<ControlRepresentation>ButtonInParentElement</ControlRepresentation>",
    ] {
        assert!(f.contains(p), "{p}\n{f}");
    }
}

/// ST-34: a dynamic list with its own query over a register: a dimension of the main table that the query names
/// only in ГДЕ is no field of the list — cf2xml writes it with «~», as the platform does (ibcmd 8.5.4 refused our
/// dump of a large configuration: «Неверный путь к данным»).
fn list_form_back(tag: &str, query: &str, main: &str, always: &str) -> String {
    let d = tmp(tag);
    let src = d.join("cfg");
    let orig = fixtures().join("new-cfg");
    for e in walk(&orig) {
        let rel = e.strip_prefix(&orig).unwrap();
        std::fs::create_dir_all(src.join(rel).parent().unwrap()).unwrap();
        std::fs::copy(&e, src.join(rel)).unwrap();
    }
    for (kind, name) in [("InformationRegister", "Статусы"), ("Catalog", "Товары"), ("DataProcessor", "Панель")] {
        let o = edtconv(&[&"object", &"new", &src, &kind, &name]);
        assert_eq!(code(&o), 0, "{}", err(&o));
    }
    // a dimension «Документ» (string), made of the resource the template has
    let reg = src.join("InformationRegisters/Статусы.xml");
    let t = read(&reg);
    let (a, b) = (t.find("<Resource uuid=").unwrap(), t.find("</Resource>").unwrap() + "</Resource>".len());
    let dim = t[a..b]
        .replace("<Resource uuid=\"", "<Dimension uuid=\"1")
        .replace("</Resource>", "</Dimension>")
        .replace("<Name>Значение</Name>", "<Name>Документ</Name>")
        .replace("<v8:content>Значение</v8:content>", "<v8:content>Документ</v8:content>")
        .replace("<FillFromFillingValue>false</FillFromFillingValue>", "<FillFromFillingValue>false</FillFromFillingValue>\r\n\t\t\t\t\t<FillValue xsi:nil=\"true\"/>")
        .replace("<ChoiceHistoryOnInput>Auto</ChoiceHistoryOnInput>", "<ChoiceHistoryOnInput>Auto</ChoiceHistoryOnInput>\r\n\t\t\t\t\t<Master>false</Master>\r\n\t\t\t\t\t<MainFilter>true</MainFilter>\r\n\t\t\t\t\t<DenyIncompleteValues>false</DenyIncompleteValues>");
    let dim = {
        // a uuid of its own: the resource's with its first digit changed
        let i = dim.find("uuid=\"1").unwrap() + 6;
        let mut s = dim.clone();
        s.replace_range(i..i + 2, "1");
        s
    };
    std::fs::write(&reg, t.replacen("<Resource uuid=", &format!("{dim}\r\n\t\t\t<Resource uuid="), 1)).unwrap();
    let dp = src.join("DataProcessors/Панель.xml");
    let t = read(&dp);
    let t = if t.contains("<ChildObjects/>") {
        t.replace("<ChildObjects/>", "<ChildObjects>\r\n\t\t\t<Form>Форма</Form>\r\n\t\t</ChildObjects>")
    } else {
        t.replacen("</ChildObjects>", "\t<Form>Форма</Form>\r\n\t\t</ChildObjects>", 1)
    };
    std::fs::write(&dp, t).unwrap();
    let fdir = src.join("DataProcessors/Панель/Forms");
    std::fs::create_dir_all(fdir.join("Форма/Ext")).unwrap();
    let head = r#"<?xml version="1.0" encoding="UTF-8"?>"#;
    std::fs::write(
        fdir.join("Форма.xml"),
        format!(
            r#"{head}
<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:app="http://v8.1c.ru/8.2/managed-application/core" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.18">
	<Form uuid="3d5f0c2a-8e41-4f6b-9c7d-1a2b3c4d5e6f">
		<Properties>
			<Name>Форма</Name>
			<Synonym/>
			<Comment/>
			<FormType>Managed</FormType>
			<IncludeHelpInContents>false</IncludeHelpInContents>
			<UsePurposes>
				<v8:Value xsi:type="app:ApplicationUsePurpose">PlatformApplication</v8:Value>
			</UsePurposes>
		</Properties>
	</Form>
</MetaDataObject>"#
        ),
    )
    .unwrap();
    std::fs::write(
        fdir.join("Форма/Ext/Form.xml"),
        format!(
            r#"{head}
<Form xmlns="http://v8.1c.ru/8.3/xcf/logform" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:dcsset="http://v8.1c.ru/8.1/data-composition-system/settings" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.18">
	<AutoCommandBar name="ФормаКоманднаяПанель" id="-1"/>
	<Attributes>
		<Attribute name="Объект" id="1">
			<Type>
				<v8:Type>cfg:DataProcessorObject.Панель</v8:Type>
			</Type>
			<MainAttribute>true</MainAttribute>
		</Attribute>
		<Attribute name="Список" id="2">
			<Type>
				<v8:Type>cfg:DynamicList</v8:Type>
			</Type>
			<UseAlways>
{always}
			</UseAlways>
			<Settings xsi:type="DynamicList">
				<ManualQuery>true</ManualQuery>
				<DynamicDataRead>true</DynamicDataRead>
				<QueryText>{query}</QueryText>
				<MainTable>{main}</MainTable>
				<ListSettings>
					<dcsset:filter>
						<dcsset:viewMode>Normal</dcsset:viewMode>
						<dcsset:userSettingID>dfcece9d-5077-440b-b6b3-45a5cb4538eb</dcsset:userSettingID>
					</dcsset:filter>
					<dcsset:order>
						<dcsset:viewMode>Normal</dcsset:viewMode>
						<dcsset:userSettingID>88619765-ccb3-46c6-ac52-38e9c992ebd4</dcsset:userSettingID>
					</dcsset:order>
					<dcsset:conditionalAppearance>
						<dcsset:viewMode>Normal</dcsset:viewMode>
						<dcsset:userSettingID>b75fecce-942b-4aed-abc9-e6a02e460fb3</dcsset:userSettingID>
					</dcsset:conditionalAppearance>
					<dcsset:itemsViewMode>Normal</dcsset:itemsViewMode>
					<dcsset:itemsUserSettingID>911b6018-f537-43e8-a417-da56b22f9aec</dcsset:itemsUserSettingID>
				</ListSettings>
			</Settings>
		</Attribute>
	</Attributes>
</Form>"#
        ),
    )
    .unwrap();
    let o = edtconv(&[&"xml2cf", &src, &d.join("c.cf")]);
    assert!(matches!(code(&o), 0 | 3), "{}", err(&o));
    let o = edtconv(&[&"cf2xml", &d.join("c.cf"), &d.join("back")]);
    assert!(matches!(code(&o), 0 | 3), "{}", err(&o));
    read(&d.join("back/DataProcessors/Панель/Forms/Форма/Ext/Form.xml"))
}

#[test]
fn unselected_main_table_field_keeps_tilde() {
    let f = list_form_back(
        "st34",
        "ВЫБРАТЬ\n\tТаблица.Значение КАК Значение\nИЗ\n\tРегистрСведений.Статусы КАК Таблица\nГДЕ\n\tТаблица.Документ = \"\"",
        "InformationRegister.Статусы",
        "\t\t\t\t<Field>~Список.Документ</Field>\n\t\t\t\t<Field>Список.Значение</Field>",
    );
    assert!(f.contains("<Field>~Список.Документ</Field>"), "{f}");
    assert!(f.contains("<Field>Список.Значение</Field>"), "{f}");
}

/// ST-35: a query that only fills a temporary table gives the list none of the catalog's standard fields.
#[test]
fn temp_table_only_query_leaves_standard_fields_unavailable() {
    let f = list_form_back(
        "st35",
        "ВЫБРАТЬ\n\tТ.Ссылка КАК Товар\nПОМЕСТИТЬ ВТ\nИЗ\n\tСправочник.Товары КАК Т",
        "Catalog.Товары",
        "\t\t\t\t<Field>~Список.Description</Field>",
    );
    assert!(f.contains("<Field>~Список.Description"), "{f}");
}

/// ED-8e: the settings of a planner (`pl:Planner`) and of a chart (`d4p1:Chart`) attribute: cf2xml wrote none of
/// them (a note), xml2cf built none. Both sides now, in a configuration of 8.3 and an extension of 8.5.4; the
/// settings are the platform's own dump of a demo form (the last 2 of 918 files that differed from it).
fn chart_planner_back(tag: &str, fixture: &str, version: &str, build: &str, back: &str) {
    let d = tmp(tag);
    let src = d.join("src");
    let orig = fixtures().join(fixture);
    for e in walk(&orig) {
        let rel = e.strip_prefix(&orig).unwrap();
        std::fs::create_dir_all(src.join(rel).parent().unwrap()).unwrap();
        std::fs::copy(&e, src.join(rel)).unwrap();
    }
    let o = edtconv(&[&"object", &"new", &src, &"DataProcessor", &"Графики"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let dp = src.join("DataProcessors/Графики.xml");
    let t = read(&dp);
    let t = if t.contains("<ChildObjects/>") {
        t.replace("<ChildObjects/>", "<ChildObjects>\r\n\t\t\t<Form>Форма</Form>\r\n\t\t</ChildObjects>")
    } else {
        t.replacen("</ChildObjects>", "\t<Form>Форма</Form>\r\n\t\t</ChildObjects>", 1)
    };
    std::fs::write(&dp, t).unwrap();
    let fdir = src.join("DataProcessors/Графики/Forms");
    std::fs::create_dir_all(fdir.join("Форма/Ext")).unwrap();
    let head = r#"<?xml version="1.0" encoding="UTF-8"?>"#;
    std::fs::write(
        fdir.join("Форма.xml"),
        format!(
            r#"{head}
<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:app="http://v8.1c.ru/8.2/managed-application/core" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="{version}">
	<Form uuid="5b7d2e14-6a3c-4f90-8e21-c4d3b2a1f0e9">
		<Properties>
			<Name>Форма</Name>
			<Synonym/>
			<Comment/>
			<FormType>Managed</FormType>
			<IncludeHelpInContents>false</IncludeHelpInContents>
			<UsePurposes>
				<v8:Value xsi:type="app:ApplicationUsePurpose">PlatformApplication</v8:Value>
			</UsePurposes>
		</Properties>
	</Form>
</MetaDataObject>"#
        ),
    )
    .unwrap();
    let planner = read(&fixtures().join("form-settings/planner.xml"));
    let chart = read(&fixtures().join("form-settings/chart.xml"));
    std::fs::write(
        fdir.join("Форма/Ext/Form.xml"),
        format!(
            "{head}\r\n<Form xmlns=\"http://v8.1c.ru/8.3/xcf/logform\" xmlns:cfg=\"http://v8.1c.ru/8.1/data/enterprise/current-config\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:v8ui=\"http://v8.1c.ru/8.1/data/ui\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"{version}\">\r\n\
\t<AutoCommandBar name=\"ФормаКоманднаяПанель\" id=\"-1\"/>\r\n\
\t<Attributes>\r\n\
\t\t<Attribute name=\"Объект\" id=\"1\">\r\n\t\t\t<Type>\r\n\t\t\t\t<v8:Type>cfg:DataProcessorObject.Графики</v8:Type>\r\n\t\t\t</Type>\r\n\t\t\t<MainAttribute>true</MainAttribute>\r\n\t\t</Attribute>\r\n\
\t\t<Attribute name=\"Планировщик\" id=\"2\">\r\n\t\t\t<Type>\r\n\t\t\t\t<v8:Type xmlns:pl=\"http://v8.1c.ru/8.3/data/planner\">pl:Planner</v8:Type>\r\n\t\t\t</Type>\r\n{planner}\t\t</Attribute>\r\n\
\t\t<Attribute name=\"Диаграмма\" id=\"3\">\r\n\t\t\t<Type>\r\n\t\t\t\t<v8:Type xmlns:d5p1=\"http://v8.1c.ru/8.2/data/chart\">d5p1:Chart</v8:Type>\r\n\t\t\t</Type>\r\n{chart}\t\t</Attribute>\r\n\
\t</Attributes>\r\n</Form>"
        ),
    )
    .unwrap();
    let packed = d.join(format!("c.{}", &build[4..]));
    let o = edtconv(&[&build, &src, &packed]);
    let out = String::from_utf8_lossy(&o.stdout).into_owned() + &err(&o);
    assert!(matches!(code(&o), 0 | 3), "{out}");
    assert!(!out.contains("Settings"), "{out}");
    // the chart record: 8.3 writes record 73; 8.5 the platform's record 75 of this very chart (its 8.5 colours and
    // fonts, 14 more cells), byte for byte up to line breaks
    let o = edtconv(&[&"unpack", &packed, &d.join("un")]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let chart_at = "3543ef08-3316-4f7e-9447-0cd0a1cbf1d5,{11},";
    let rec = walk(&d.join("un"))
        .iter()
        .filter_map(|f| std::fs::read(f).ok())
        .map(|b| String::from_utf8_lossy(&b).replace(['\r', '\n'], ""))
        .find_map(|t| t.find(chart_at).map(|i| t[i + chart_at.len()..].to_string()))
        .expect("chart record");
    if version == "2.22" {
        let line = read(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/mxl-chart-default.txt"));
        let platform = line.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).nth(2).unwrap();
        let platform = &platform["{{11},".len()..platform.len() - 1];
        assert!(rec.starts_with(platform), "{}", &rec[..200.min(rec.len())]);
    } else {
        assert!(rec.starts_with("{73,"), "{}", &rec[..40]);
    }
    let o = edtconv(&[&back, &packed, &d.join("back")]);
    let out = String::from_utf8_lossy(&o.stdout).into_owned() + &err(&o);
    assert!(matches!(code(&o), 0 | 3), "{out}");
    assert!(!out.contains("Settings"), "{out}");
    let f = read(&d.join("back/DataProcessors/Графики/Forms/Форма/Ext/Form.xml")).replace('\r', "");
    for (name, want) in [("planner", planner), ("chart", chart)] {
        let want = want.replace('\r', "");
        assert!(f.contains(&want), "{name}: {f}");
    }
}

#[test]
fn chart_and_planner_settings_come_back_83() {
    chart_planner_back("ed8e-83", "new-cfg", "2.18", "xml2cf", "cf2xml");
}

#[test]
fn chart_and_planner_settings_come_back_854() {
    chart_planner_back("ed8e-854", "ext854-min", "2.22", "xml2cfe", "cfe2xml");
}

/// ST-33: an extension built from its EDT project against the one ibcmd builds from EDT's own export of it
/// (extension compatibility 8.3.16): a form's events go by their ids (EDT exports them so), a table keeps no
/// AllowGettingCurrentRowURL that EDT does not hold (the extension's mode, not 8.3.27), a chart field whose width
/// EDT does not hold is `Width 0`, and an own picture of a subsystem keeps LoadTransparent=false. The XML build
/// keeps the dump's order of events.
#[test]
fn extension_from_edt_is_built_as_edt_exports_it() {
    let d = tmp("st33-edt");
    let src = d.join("ext");
    for e in walk(&fixtures().join("new-ext")) {
        let rel = e.strip_prefix(fixtures().join("new-ext")).unwrap();
        std::fs::create_dir_all(src.join(rel).parent().unwrap()).unwrap();
        std::fs::copy(&e, src.join(rel)).unwrap();
    }
    let o = edtconv(&[&"object", &"new", &src, &"DataProcessor", &"Панель"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let cfg = src.join("Configuration.xml");
    let t = read(&cfg)
        .replace("Version8_3_24", "Version8_3_16")
        .replacen("<Language>Русский</Language>", "<Language>Русский</Language>\r\n\t\t\t<Subsystem>Раздел</Subsystem>\r\n\t\t\t<CommonPicture>Знак</CommonPicture>", 1);
    std::fs::write(&cfg, t).unwrap();
    let dp = src.join("DataProcessors/Панель.xml");
    let t = read(&dp);
    let t = if t.contains("<ChildObjects/>") {
        t.replace("<ChildObjects/>", "<ChildObjects>\r\n\t\t\t<Form>Форма</Form>\r\n\t\t</ChildObjects>")
    } else {
        t.replacen("</ChildObjects>", "\t<Form>Форма</Form>\r\n\t\t</ChildObjects>", 1)
    };
    std::fs::write(&dp, t).unwrap();
    let head = r#"<?xml version="1.0" encoding="UTF-8"?>"#;
    let ns = r#"xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:app="http://v8.1c.ru/8.2/managed-application/core" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.18""#;
    let write = |rel: &str, text: String| {
        let p = src.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    write(
        "CommonPictures/Знак.xml",
        format!("{head}\r\n<MetaDataObject {ns}>\r\n\t<CommonPicture uuid=\"6c1e2f3a-4b5d-4e6f-8a9b-0c1d2e3f4a5b\">\r\n\t\t<Properties>\r\n\t\t\t<Name>Знак</Name>\r\n\t\t\t<Synonym/>\r\n\t\t\t<Comment/>\r\n\t\t\t<AvailabilityForChoice>false</AvailabilityForChoice>\r\n\t\t\t<AvailabilityForAppearance>false</AvailabilityForAppearance>\r\n\t\t</Properties>\r\n\t</CommonPicture>\r\n</MetaDataObject>"),
    );
    write(
        "CommonPictures/Знак/Ext/Picture.xml",
        format!("{head}\r\n<ExtPicture xmlns=\"http://v8.1c.ru/8.3/xcf/extrnprops\" xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\" version=\"2.18\">\r\n\t<Picture>\r\n\t\t<xr:Abs>Picture.png</xr:Abs>\r\n\t\t<xr:LoadTransparent>false</xr:LoadTransparent>\r\n\t</Picture>\r\n</ExtPicture>"),
    );
    let png: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 11, 73, 68, 65, 84, 120,
        156, 99, 96, 0, 2, 0, 0, 5, 0, 1, 122, 94, 171, 63, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    std::fs::create_dir_all(src.join("CommonPictures/Знак/Ext/Picture")).unwrap();
    std::fs::write(src.join("CommonPictures/Знак/Ext/Picture/Picture.png"), png).unwrap();
    write(
        "Subsystems/Раздел.xml",
        format!("{head}\r\n<MetaDataObject {ns}>\r\n\t<Subsystem uuid=\"7d2f3a4b-5c6e-4f70-9b8c-1d2e3f4a5b6c\">\r\n\t\t<Properties>\r\n\t\t\t<Name>Раздел</Name>\r\n\t\t\t<Synonym/>\r\n\t\t\t<Comment/>\r\n\t\t\t<IncludeHelpInContents>true</IncludeHelpInContents>\r\n\t\t\t<IncludeInCommandInterface>true</IncludeInCommandInterface>\r\n\t\t\t<UseOneCommand>false</UseOneCommand>\r\n\t\t\t<Explanation/>\r\n\t\t\t<Picture>\r\n\t\t\t\t<xr:Ref>CommonPicture.Знак</xr:Ref>\r\n\t\t\t\t<xr:LoadTransparent>false</xr:LoadTransparent>\r\n\t\t\t</Picture>\r\n\t\t\t<Content>\r\n\t\t\t\t<xr:Item xsi:type=\"xr:MDObjectRef\">DataProcessor.Панель</xr:Item>\r\n\t\t\t</Content>\r\n\t\t</Properties>\r\n\t\t<ChildObjects/>\r\n\t</Subsystem>\r\n</MetaDataObject>"),
    );
    write(
        "DataProcessors/Панель/Forms/Форма.xml",
        format!("{head}\r\n<MetaDataObject {ns}>\r\n\t<Form uuid=\"8e3a4b5c-6d7f-4081-a2b3-c4d5e6f7a8b9\">\r\n\t\t<Properties>\r\n\t\t\t<Name>Форма</Name>\r\n\t\t\t<Synonym/>\r\n\t\t\t<Comment/>\r\n\t\t\t<FormType>Managed</FormType>\r\n\t\t\t<IncludeHelpInContents>false</IncludeHelpInContents>\r\n\t\t\t<UsePurposes>\r\n\t\t\t\t<v8:Value xsi:type=\"app:ApplicationUsePurpose\">PlatformApplication</v8:Value>\r\n\t\t\t</UsePurposes>\r\n\t\t</Properties>\r\n\t</Form>\r\n</MetaDataObject>"),
    );
    write(
        "DataProcessors/Панель/Forms/Форма/Ext/Form.xml",
        format!(
            "{head}\r\n<Form xmlns=\"http://v8.1c.ru/8.3/xcf/logform\" xmlns:cfg=\"http://v8.1c.ru/8.1/data/enterprise/current-config\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"2.18\">\r\n\
\t<AutoCommandBar name=\"ФормаКоманднаяПанель\" id=\"-1\"/>\r\n\
\t<Events>\r\n\
\t\t<Event name=\"NotificationProcessing\">ОбработкаОповещения</Event>\r\n\
\t\t<Event name=\"OnCreateAtServer\">ПриСозданииНаСервере</Event>\r\n\
\t\t<Event name=\"OnOpen\">ПриОткрытии</Event>\r\n\
\t</Events>\r\n\
\t<ChildItems>\r\n\
\t\t<Table name=\"Строки\" id=\"1\">\r\n\t\t\t<DataPath>Строки</DataPath>\r\n\
\t\t\t<ContextMenu name=\"СтрокиКонтекстноеМеню\" id=\"2\"/>\r\n\t\t\t<AutoCommandBar name=\"СтрокиКоманднаяПанель\" id=\"3\"/>\r\n\
\t\t\t<ExtendedTooltip name=\"СтрокиРасширеннаяПодсказка\" id=\"4\"/>\r\n\
\t\t\t<SearchStringAddition name=\"СтрокиСтрокаПоиска\" id=\"5\">\r\n\t\t\t\t<AdditionSource>\r\n\t\t\t\t\t<Item>Строки</Item>\r\n\t\t\t\t\t<Type>SearchStringRepresentation</Type>\r\n\t\t\t\t</AdditionSource>\r\n\t\t\t\t<ContextMenu name=\"СтрокиСтрокаПоискаКонтекстноеМеню\" id=\"6\"/>\r\n\t\t\t\t<ExtendedTooltip name=\"СтрокиСтрокаПоискаРасширеннаяПодсказка\" id=\"7\"/>\r\n\t\t\t</SearchStringAddition>\r\n\
\t\t\t<ViewStatusAddition name=\"СтрокиСостояниеПросмотра\" id=\"8\">\r\n\t\t\t\t<AdditionSource>\r\n\t\t\t\t\t<Item>Строки</Item>\r\n\t\t\t\t\t<Type>ViewStatusRepresentation</Type>\r\n\t\t\t\t</AdditionSource>\r\n\t\t\t\t<ContextMenu name=\"СтрокиСостояниеПросмотраКонтекстноеМеню\" id=\"9\"/>\r\n\t\t\t\t<ExtendedTooltip name=\"СтрокиСостояниеПросмотраРасширеннаяПодсказка\" id=\"10\"/>\r\n\t\t\t</ViewStatusAddition>\r\n\
\t\t\t<SearchControlAddition name=\"СтрокиУправлениеПоиском\" id=\"11\">\r\n\t\t\t\t<AdditionSource>\r\n\t\t\t\t\t<Item>Строки</Item>\r\n\t\t\t\t\t<Type>SearchControl</Type>\r\n\t\t\t\t</AdditionSource>\r\n\t\t\t\t<ContextMenu name=\"СтрокиУправлениеПоискомКонтекстноеМеню\" id=\"12\"/>\r\n\t\t\t\t<ExtendedTooltip name=\"СтрокиУправлениеПоискомРасширеннаяПодсказка\" id=\"13\"/>\r\n\t\t\t</SearchControlAddition>\r\n\
\t\t</Table>\r\n\
\t\t<ChartField name=\"График\" id=\"20\">\r\n\t\t\t<DataPath>График</DataPath>\r\n\t\t\t<Width>0</Width>\r\n\
\t\t\t<ContextMenu name=\"ГрафикКонтекстноеМеню\" id=\"21\"/>\r\n\t\t\t<ExtendedTooltip name=\"ГрафикРасширеннаяПодсказка\" id=\"22\"/>\r\n\t\t</ChartField>\r\n\
\t</ChildItems>\r\n\
\t<Attributes>\r\n\
\t\t<Attribute name=\"Объект\" id=\"1\">\r\n\t\t\t<Type>\r\n\t\t\t\t<v8:Type>cfg:DataProcessorObject.Панель</v8:Type>\r\n\t\t\t</Type>\r\n\t\t\t<MainAttribute>true</MainAttribute>\r\n\t\t</Attribute>\r\n\
\t\t<Attribute name=\"Строки\" id=\"2\">\r\n\t\t\t<Type>\r\n\t\t\t\t<v8:Type>v8:ValueTable</v8:Type>\r\n\t\t\t</Type>\r\n\t\t</Attribute>\r\n\
\t\t<Attribute name=\"График\" id=\"3\">\r\n\t\t\t<Type>\r\n\t\t\t\t<v8:Type xmlns:d5p1=\"http://v8.1c.ru/8.2/data/chart\">d5p1:Chart</v8:Type>\r\n\t\t\t</Type>\r\n\t\t</Attribute>\r\n\
\t</Attributes>\r\n</Form>"
        ),
    );
    // the event ids by name: NotificationProcessing, OnOpen, OnCreateAtServer
    let ids = ["3699f6a3-9a2a-4c82-a775-6ff4824a08ca", "3ccc650e-f631-4cae-8e33-3eaac610b5f9", "9f2e5ddb-3492-4f5d-8f0d-416b8d1d5c5b"];
    let order = |cfe: &Path, tag: &str| -> Vec<usize> {
        let un = d.join(format!("un-{tag}"));
        let o = edtconv(&[&"unpack", &cfe, &un]);
        assert_eq!(code(&o), 0, "{}", err(&o));
        let form = walk(&un)
            .iter()
            .filter_map(|f| std::fs::read(f).ok())
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .find(|t| t.contains("\"ПриСозданииНаСервере\""))
            .expect("form");
        ids.iter().map(|u| form.find(u).expect(u)).collect()
    };
    // XML → .cfe: the dump's order
    let o = edtconv(&[&"xml2cfe", &src, &d.join("x.cfe")]);
    assert!(matches!(code(&o), 0 | 3), "{}", err(&o));
    let x = order(&d.join("x.cfe"), "x");
    assert!(x[0] < x[2] && x[2] < x[1], "{x:?}");
    // XML → EDT (nothing kept aside) → XML and .cfe
    let edt = d.join("edt");
    let o = edtconv(&[&"xml2edt", &"--no-keep", &src, &edt]);
    assert!(matches!(code(&o), 0 | 3), "{}", err(&o));
    // EDT holds no width 0 of a chart field (EMF's default), and xml2edt writes none; nor the 50 of a missing width
    let form = edt.join("src/DataProcessors/Панель/Forms/Форма/Form.form");
    let t = read(&form);
    let field = &t[t.find("<type>ChartField</type>").expect("chart field")..];
    let field = &field[..field.find("</items>").unwrap()];
    assert!(!field.contains("<width>"), "{field}");
    assert!(field.contains("<height>"), "{field}");
    let o = edtconv(&[&"edt2cfe", &edt, &d.join("e.cfe")]);
    assert!(matches!(code(&o), 0 | 3), "{}", err(&o));
    let e = order(&d.join("e.cfe"), "e");
    assert!(e[0] < e[1] && e[1] < e[2], "{e:?}");
    let o = edtconv(&[&"edt2xml", &edt, &d.join("back")]);
    assert!(matches!(code(&o), 0 | 3), "{}", err(&o));
    let f = read(&d.join("back/DataProcessors/Панель/Forms/Форма/Ext/Form.xml"));
    assert!(!f.contains("AllowGettingCurrentRowURL"), "{f}");
    assert!(f.contains("<DataPath>График</DataPath>\r\n\t\t\t<Width>0</Width>"), "{f}");
    let s = read(&d.join("back/Subsystems/Раздел.xml"));
    assert!(s.contains("<xr:Ref>CommonPicture.Знак</xr:Ref>\r\n\t\t\t\t<xr:LoadTransparent>false</xr:LoadTransparent>"), "{s}");
}
