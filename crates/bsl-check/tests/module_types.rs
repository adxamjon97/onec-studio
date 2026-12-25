//! Rules that depend on the kind of module, known from the file's place in a configuration dump.
use bsl_check::{check, Module};

fn keys(path: &str, text: &str, rule: &str) -> Vec<(usize, usize)> {
    check(&Module::parse(path, text), &[rule.to_string()]).into_iter().map(|d| d.range.0).collect()
}

const REGIONS: &str = "#Область ПрограммныйИнтерфейс\n#КонецОбласти\n#Область Прочее\n#КонецОбласти\n#Область СлужебныеПроцедурыИФункции\n#КонецОбласти\n";

#[test]
fn non_standard_region_by_module_kind() {
    // A common module: only Прочее is not standard.
    assert_eq!(keys("src/CommonModules/Общий/Module.bsl", REGIONS, "NonStandardRegion"), vec![(2, 1)]);
    // A form module has no ПрограммныйИнтерфейс.
    assert_eq!(keys("src/Catalogs/Т/Forms/ФормаЭлемента/Module.bsl", REGIONS, "NonStandardRegion"), vec![(0, 1), (2, 1)]);
    // A loose file: unknown kind, nothing to say.
    assert!(keys("Модуль.bsl", REGIONS, "NonStandardRegion").is_empty());
}

#[test]
fn directives_need_less_outside_forms() {
    let text = "&НаСервере\nПроцедура А()\nКонецПроцедуры\n";
    assert_eq!(keys("src/CommonModules/Общий/Module.bsl", text, "CompilationDirectiveNeedLess").len(), 1);
    assert!(keys("src/Catalogs/Т/Forms/Ф/Module.bsl", text, "CompilationDirectiveNeedLess").is_empty());
}

/// CodeOutOfRegion's other BSL LS tests (an object module).
#[test]
fn code_out_of_region_cases() {
    let run = |file: &str| -> Vec<((usize, usize), (usize, usize))> {
        let text = std::fs::read_to_string(format!("{}/tests/bslls/{file}.bsl", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let m = bsl_check::Module::parse("cf/Catalogs/X/Ext/ObjectModule.bsl", &text);
        let r = bsl_check::rules::find("CodeOutOfRegion").unwrap();
        (r.check)(&m, r).into_iter().map(|d| d.range).collect()
    };
    assert!(run("CodeOutOfRegionDiagnosticEmpty").is_empty());
    assert!(run("CodeOutOfRegionDiagnosticEmptyFile").is_empty());
    assert!(run("CodeOutOfRegionDiagnosticStandartPreproc").is_empty());
    assert_eq!(run("CodeOutOfRegionDiagnosticNoRegions"), vec![((4, 0), (5, 8))]);
    assert_eq!(run("CodeOutOfRegionDiagnosticCodeBlock"), vec![((0, 0), (0, 23))]);
    assert_eq!(run("CodeOutOfRegionDiagnosticExecute"), vec![((1, 10), (1, 19))]);
    // A loose file is not checked.
    let m = bsl_check::Module::parse("x.bsl", "А = 1;");
    let r = bsl_check::rules::find("CodeOutOfRegion").unwrap();
    assert!((r.check)(&m, r).is_empty());
}

/// RedundantAccessToObject on BSL LS's test configuration (its metadata decides what is checked).
#[test]
fn redundant_access_to_object_in_configuration() {
    let base = "/root/ext/bsl-language-server/src/test/resources/metadata/designer";
    if !std::path::Path::new(base).exists() {
        return;
    }
    let run = |rel: &str| -> Vec<(usize, usize)> {
        let path = format!("{base}/{rel}");
        let text = std::fs::read_to_string(&path).unwrap();
        check(&Module::parse(path, &text), &["RedundantAccessToObject".to_string()]).into_iter().map(|d| d.range.0).collect()
    };
    assert_eq!(run("CommonModules/ПервыйОбщийМодуль/Ext/Module.bsl"), vec![(78, 4)]);
    assert_eq!(run("Catalogs/Справочник1/Ext/ManagerModule.bsl"), vec![(19, 4)]);
    assert_eq!(run("Catalogs/Справочник1/Ext/ObjectModule.bsl"), vec![(56, 0)]);
    assert_eq!(run("Catalogs/Справочник1/Forms/ФормаЭлемента/Ext/Form/Module.bsl"), vec![(64, 0)]);
}

/// UsingModalWindows / UsingSynchronousCalls: BSL LS's fixtures read as modules of its test configuration,
/// whose Configuration.xml says DontUse for both.
#[test]
fn modal_and_synchronous_calls_in_configuration() {
    let base = "/root/ext/bsl-language-server/src/test/resources";
    if !std::path::Path::new(base).exists() {
        return;
    }
    let run = |fixture: &str, module: &str, rule: &str| -> Vec<(usize, usize, usize, usize)> {
        let text = std::fs::read_to_string(format!("{base}/diagnostics/{fixture}")).unwrap();
        let path = format!("{base}/metadata/designer/{module}");
        let mut v: Vec<_> = check(&Module::parse(path, &text), &[rule.to_string()])
            .into_iter()
            .map(|d| (d.range.0 .0, d.range.0 .1, d.range.1 .0, d.range.1 .1))
            .collect();
        v.sort();
        v
    };
    let modal = run("UsingModalWindowsDiagnostic.bsl", "CommonModules/ПервыйОбщийМодуль/Ext/Module.bsl", "UsingModalWindows");
    assert_eq!(modal.len(), 12);
    assert!(modal.contains(&(2, 12, 3, 57)) && modal.contains(&(186, 4, 186, 88)));
    let want = "2, 12, 3, 57;21, 4, 21, 84;29, 4, 29, 26;43, 9, 43, 58;72, 9, 72, 67;103, 9, 103, 50;122, 9, 122, 61;138, 4, 138, 50;148, 4, 148, 33;159, 20, 159, 56;172, 20, 172, 62;184, 12, 184, 54;185, 8, 185, 129;198, 12, 198, 48;199, 8, 199, 109;214, 4, 214, 88;225, 4, 225, 68;236, 4, 236, 69;247, 21, 247, 51;260, 8, 260, 37;274, 4, 274, 29;285, 16, 285, 40;296, 16, 296, 35;307, 16, 307, 50;318, 16, 318, 89;344, 16, 344, 64;368, 12, 368, 59;391, 4, 391, 38";
    let mut want: Vec<(usize, usize, usize, usize)> = want
        .split(';')
        .map(|r| {
            let v: Vec<usize> = r.split(',').map(|x| x.trim().parse().unwrap()).collect();
            (v[0], v[1], v[2], v[3])
        })
        .collect();
    want.sort();
    let sync = |module: &str| run("UsingSynchronousCallsDiagnostic.bsl", module, "UsingSynchronousCalls");
    assert_eq!(sync("CommonModules/КлиентскийОбщийМодуль/Ext/Module.bsl"), want);
    for server in [
        "CommonModules/ПервыйОбщийМодуль/Ext/Module.bsl",
        "Catalogs/СправочникСМенеджером/Ext/ObjectModule.bsl",
        "Catalogs/СправочникСМенеджером/Ext/ManagerModule.bsl",
    ] {
        assert!(sync(server).is_empty(), "{server}");
    }
}

/// CommonModuleName*: the module's flags from its XML (dump) or .mdo (EDT) decide which postfix it needs.
#[test]
fn common_module_names() {
    let dir = std::env::temp_dir().join(format!("bslcheck-cm-{}", std::process::id()));
    let run = |name: &str, flags: &[(&str, &str)], edt: bool| -> Vec<String> {
        let (meta, module) = if edt {
            let d = dir.join("edt/src/CommonModules").join(name);
            (d.join(format!("{name}.mdo")), d.join("Module.bsl"))
        } else {
            let d = dir.join("xml/CommonModules");
            (d.join(format!("{name}.xml")), d.join(name).join("Ext/Module.bsl"))
        };
        std::fs::create_dir_all(module.parent().unwrap()).unwrap();
        let props: String = flags.iter().map(|(k, v)| format!("<{k}>{v}</{k}>")).collect();
        std::fs::write(&meta, format!("<MetaDataObject><CommonModule><Properties>{props}</Properties></CommonModule></MetaDataObject>")).unwrap();
        let text = "// Модуль\nПроцедура А() Экспорт\nКонецПроцедуры\n";
        let mut keys: Vec<String> = check(&Module::parse(module.to_str().unwrap(), text), &[])
            .into_iter()
            .filter(|d| d.code.starts_with("CommonModuleName"))
            .map(|d| format!("{}@{}:{}", d.code, d.range.0 .0, d.range.0 .1))
            .collect();
        keys.sort();
        keys
    };
    let client = [("ClientManagedApplication", "true"), ("ClientOrdinaryApplication", "true"), ("Server", "false"), ("ExternalConnection", "false"), ("ServerCall", "false")];
    assert_eq!(run("ЧтоТо", &client, false), vec!["CommonModuleNameClient@0:0"]);
    assert!(run("ЧтоТоКлиент", &client, false).is_empty());
    let server_call = [("Server", "true"), ("ServerCall", "true"), ("ExternalConnection", "false")];
    assert_eq!(run("Общий", &server_call, false), vec!["CommonModuleNameServerCall@0:0"]);
    // EDT: camelCase tags, absent flags are false.
    let edt_flags = [("server", "true"), ("serverCall", "true")];
    assert_eq!(run("Общий2", &edt_flags, true), vec!["CommonModuleNameServerCall@0:0"]);
    assert!(run("Общий2ВызовСервера", &edt_flags, true).is_empty());
    let cached = [("Server", "true"), ("ReturnValuesReuse", "DuringRequest")];
    assert_eq!(run("Кэш", &cached, false), vec!["CommonModuleNameCached@0:0"]);
    let global_client = [("Global", "true"), ("ClientManagedApplication", "true"), ("ClientOrdinaryApplication", "true")];
    assert_eq!(run("ГлобальныйКлиент", &global_client, false), vec!["CommonModuleNameGlobalClient@0:0"]);
    assert_eq!(run("ОбщиеПроцедуры", &server_call, false), vec!["CommonModuleNameServerCall@0:0", "CommonModuleNameWords@0:0"]);
    assert!(run("ОбщегоНазначения", &[("Server", "true")], false).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Runs one rule on `text` as the module of a common module with these XML flags (in a temporary dump).
fn in_common_module(tag: &str, flags: &[(&str, &str)], text: &str, rule: &str) -> Vec<(usize, usize, usize, usize)> {
    let dir = std::env::temp_dir().join(format!("bslcheck-{tag}-{}", std::process::id()));
    let meta = dir.join("CommonModules/Модуль.xml");
    let module = dir.join("CommonModules/Модуль/Ext/Module.bsl");
    std::fs::create_dir_all(module.parent().unwrap()).unwrap();
    let props: String = flags.iter().map(|(k, v)| format!("<{k}>{v}</{k}>")).collect();
    std::fs::write(&meta, format!("<MetaDataObject><CommonModule><Properties>{props}</Properties></CommonModule></MetaDataObject>")).unwrap();
    let mut v: Vec<_> = check(&Module::parse(module.to_str().unwrap(), text), &[rule.to_string()])
        .into_iter()
        .map(|d| (d.range.0 .0, d.range.0 .1, d.range.1 .0, d.range.1 .1))
        .collect();
    v.sort();
    let _ = std::fs::remove_dir_all(&dir);
    v
}

fn bslls_fixture(name: &str) -> Option<String> {
    std::fs::read_to_string(format!("/root/ext/bsl-language-server/src/test/resources/diagnostics/{name}.bsl")).ok()
}

/// CommonModuleMissingAPI, CachedPublic, ExecuteExternalCodeInCommonModule, CommonModuleInvalidType: BSL LS's cases.
#[test]
fn common_module_rules() {
    let Some(_) = bslls_fixture("CommonModuleMissingAPIDiagnostic") else { return };
    let api = |f: &str| in_common_module("api", &[("Server", "true")], &bslls_fixture(f).unwrap(), "CommonModuleMissingAPI");
    assert!(api("CommonModuleMissingAPIDiagnostic").is_empty());
    assert!(api("CommonModuleMissingAPIDiagnosticEmptyFile").is_empty());
    assert_eq!(api("CommonModuleMissingAPIDiagnosticNoExportSubs"), vec![(0, 0, 0, 66)]);
    assert_eq!(api("CommonModuleMissingAPIDiagnosticNoRegionsAPI"), vec![(0, 0, 0, 111)]);
    assert!(api("CommonModuleMissingAPIDiagnosticNoSubs").is_empty());

    let cached = |reuse: &str, f: &str| in_common_module("cp", &[("ReturnValuesReuse", reuse)], &bslls_fixture(f).unwrap(), "CachedPublic");
    assert_eq!(cached("DuringRequest", "CachedPublicDiagnostic"), vec![(0, 9, 0, 29), (16, 9, 16, 15)]);
    assert_eq!(cached("DuringSession", "CachedPublicDiagnostic"), vec![(0, 9, 0, 29), (16, 9, 16, 15)]);
    assert!(cached("DontUse", "CachedPublicDiagnostic").is_empty());
    assert!(cached("DuringRequest", "CachedPublicDiagnosticEmpty").is_empty());

    let exec = |flags: &[(&str, &str)]| {
        in_common_module("ex", flags, &bslls_fixture("ExecuteExternalCodeInCommonModuleDiagnostic").unwrap(), "ExecuteExternalCodeInCommonModule")
    };
    assert_eq!(exec(&[("Server", "true")]), vec![(2, 4, 2, 21), (6, 12, 6, 29)]);
    assert_eq!(exec(&[("ExternalConnection", "true")]), vec![(2, 4, 2, 21), (6, 12, 6, 29)]);
    assert!(exec(&[("ClientManagedApplication", "true")]).is_empty());

    let text = "\n/////Описание\nПроцедура А() Экспорт\nКонецПроцедуры\n";
    let invalid = |flags: &[(&str, &str)]| in_common_module("it", flags, text, "CommonModuleInvalidType");
    let bad = [("Server", "true"), ("ServerCall", "true"), ("ExternalConnection", "false"), ("ClientOrdinaryApplication", "false"), ("ClientManagedApplication", "true")];
    assert_eq!(invalid(&bad), vec![(1, 0, 1, 13)]);
    let client_server = [("Server", "true"), ("ServerCall", "false"), ("ExternalConnection", "true"), ("ClientOrdinaryApplication", "true"), ("ClientManagedApplication", "true")];
    assert!(invalid(&client_server).is_empty());
}

/// CommonModuleAssign, OrdinaryAppSupport: they need the configuration (BSL LS's test one).
#[test]
fn configuration_rules() {
    let base = "/root/ext/bsl-language-server/src/test/resources";
    if !std::path::Path::new(base).exists() {
        return;
    }
    let run = |fixture: &str, module: &str, rule: &str| -> Vec<(usize, usize, usize, usize, String)> {
        let text = std::fs::read_to_string(format!("{}/tests/bslls/{fixture}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let path = format!("{base}/metadata/designer/{module}");
        check(&Module::parse(path, &text), &[rule.to_string()])
            .into_iter()
            .map(|d| (d.range.0 .0, d.range.0 .1, d.range.1 .0, d.range.1 .1, d.message))
            .collect()
    };
    let cm = run("CommonModuleAssignDiagnostic.bsl", "Catalogs/Справочник1/Ext/ObjectModule.bsl", "CommonModuleAssign");
    assert_eq!(cm.iter().map(|d| (d.0, d.1, d.2, d.3)).collect::<Vec<_>>(), vec![(3, 0, 3, 17)]);
    // No configuration: nothing to compare with.
    let text = std::fs::read_to_string(format!("{}/tests/bslls/CommonModuleAssignDiagnostic.bsl", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(check(&Module::parse("Модуль.bsl", &text), &["CommonModuleAssign".to_string()]).is_empty());

    let oa = run("OrdinaryAppSupportDiagnostic.bsl", "Ext/SessionModule.bsl", "OrdinaryAppSupport");
    assert_eq!(oa.len(), 2);
    assert!(oa.iter().all(|d| (d.0, d.1, d.2, d.3) == (1, 0, 1, 9)));
    // Only the session module.
    assert!(run("OrdinaryAppSupportDiagnostic.bsl", "Catalogs/Справочник1/Ext/ObjectModule.bsl", "OrdinaryAppSupport").is_empty());
}
