//! The logic of the window without the window: settings, the base list, the command line, child processes,
//! the check report, the conversions, the product filter.

use onec_core::{Infobase, Mode, Platform};
use onestudio::app::Args;
use onestudio::bases::{self, Kind, NewBase};
use onestudio::config::{Config, Launch, Section};
use onestudio::proc::{self, ChildJob};
use onestudio::report::{Filter, Group, PAGE, Page, Report, Severity, excerpt, module_title};
use onestudio::sec_convert::{args as conv_args, conversions, suggest_dst};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn ib(name: &str, folder: &str, file: &str) -> Infobase {
    let mut b = Infobase::new(name, &[("File", file)]);
    b.folder = folder.into();
    b
}

#[test]
fn sections_in_menu_order_with_ids() {
    let labels: Vec<_> = Section::ALL.iter().map(|s| s.label()).collect();
    assert_eq!(labels, ["Базы", "Загрузка", "Конвертация", "Чтение базы", "Редактор", "Проверка кода", "Руководство", "Настройки"]);
    for s in Section::ALL {
        assert_eq!(Section::by_id(s.id()), Some(s));
    }
    assert_eq!(Section::by_id("nope"), None);
}

#[test]
fn config_round_trip_and_defaults() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(Config::load_from(d.path()), Config::default());
    let mut c = Config {
        theme: "neon_cyber:light".into(),
        section: Section::Check,
        launch: Launch { look: "light".into(), kiosk: false, user: "Админ".into(), bundled_libs: false },
        ..Config::default()
    };
    c.base_platform.insert("demo".into(), "8.3.25.1394".into());
    c.save_to(d.path()).unwrap();
    assert_eq!(Config::load_from(d.path()), c);
    // a broken file gives the defaults, not a crash
    std::fs::write(d.path().join("settings.json"), "{oops").unwrap();
    assert_eq!(Config::load_from(d.path()), Config::default());
    // an old file without new keys still reads
    std::fs::write(d.path().join("settings.json"), r#"{"section":"releases"}"#).unwrap();
    assert_eq!(Config::load_from(d.path()).section, Section::Releases);
}

#[test]
fn ibases_path_setting_wins() {
    let c = Config { ibases: "/x/ibases.v8i".into(), ..Config::default() };
    assert_eq!(c.ibases_path(), PathBuf::from("/x/ibases.v8i"));
}

#[test]
fn portable_marker_or_data_folder() {
    let d = tempfile::tempdir().unwrap();
    assert!(!onestudio::config::portable_in(d.path()));
    let dir = onestudio::config::make_portable(d.path(), &Config::default()).unwrap();
    assert!(onestudio::config::portable_in(d.path()));
    assert!(dir.join("settings.json").is_file());
    onestudio::config::leave_portable(d.path()).unwrap();
    // the data folder stays, so the mode stays on until it is removed
    assert!(onestudio::config::portable_in(d.path()));
}

/// 0.17.0 (1C Studio -> 1Studio): the old settings folder is copied to the new one once; the old one stays.
#[test]
fn settings_of_1c_studio_carried_over() {
    use onestudio::config::carry_over;
    let d = tempfile::tempdir().unwrap();
    let (old, new) = (d.path().join("1C_Studio"), d.path().join("1studio"));
    std::fs::create_dir_all(old.join("reader")).unwrap();
    std::fs::write(old.join("settings.json"), r#"{"lang":"uz"}"#).unwrap();
    std::fs::write(old.join("reader/settings.txt"), "x").unwrap();
    assert!(carry_over(&old, &new).unwrap());
    assert_eq!(std::fs::read_to_string(new.join("settings.json")).unwrap(), r#"{"lang":"uz"}"#);
    assert!(new.join("reader/settings.txt").is_file());
    assert!(old.join("settings.json").is_file(), "the old folder stays as a backup");
    assert!(!d.path().join("1studio.part").exists());
    assert_eq!(Config::load_from(&new).lang, "uz");
    // done once: a second start, or new settings already there, copy nothing
    std::fs::write(old.join("settings.json"), r#"{"lang":"en"}"#).unwrap();
    assert!(!carry_over(&old, &new).unwrap());
    assert_eq!(Config::load_from(&new).lang, "uz");
    // nothing old: nothing to do
    assert!(!carry_over(&d.path().join("none"), &d.path().join("other")).unwrap());
}

#[test]
fn window_args() {
    let a = Args::parse(&["--section".into(), "check".into(), "--theme".into(), "bento_minimal:light".into()]).unwrap();
    assert_eq!(a.section, Some(Section::Check));
    assert_eq!(a.theme.as_deref(), Some("bento_minimal:light"));
    let a = Args::parse(&["/b/1Cv8.1CD".into(), "--table".into(), "CONFIG".into(), "--record".into(), "3".into()]).unwrap();
    assert_eq!(a.section, Some(Section::Reader));
    assert_eq!(a.record, Some(3));
    assert_eq!(Args::parse(&["--size".into(), "800x600".into()]).unwrap().size, Some((800.0, 600.0)));
    assert!(Args::parse(&["--section".into(), "x".into()]).is_err());
    assert!(Args::parse(&["--what".into()]).is_err());
    assert!(Args::parse(&["--record".into(), "a".into()]).is_err());
    // a module to open: the editor is shown unless another section is asked for
    let a = Args::parse(&["--open".into(), "/p/Module.bsl".into()]).unwrap();
    assert_eq!((a.section, a.open.as_deref()), (Some(Section::Editor), Some(std::path::Path::new("/p/Module.bsl"))));
    assert_eq!(Args::parse(&["--open".into(), "m.bsl".into(), "--section".into(), "check".into()]).unwrap().section, Some(Section::Check));
    assert!(Args::parse(&["--open".into()]).is_err());
}

#[test]
fn cli_words_switch_off_the_window() {
    for w in ["base", "release", "convert", "check", "read", "mcp", "help", "--version"] {
        assert!(onestudio::is_cli(Some(w)), "{w}");
    }
    assert!(!onestudio::is_cli(None));
    assert!(!onestudio::is_cli(Some("--section")));
    assert!(!onestudio::is_cli(Some("/b/1Cv8.1CD")));
}

#[test]
fn bases_by_folder_root_first_and_search() {
    let list = vec![
        ib("Склад", "/Работа", "/b/sklad"),
        ib("demo", "/", "/b/demo"),
        ib("Бух", "/Работа", "/b/buh"),
        ib("Тест", "/Тесты", "/home/u/test"),
        ib("Ещё", "", "/b/e"),
    ];
    let g = bases::groups(&list, "");
    let folders: Vec<_> = g.iter().map(|g| g.folder.as_str()).collect();
    assert_eq!(folders, ["/", "/Работа", "/Тесты"]);
    assert_eq!(g[0].bases, [1, 4]);
    assert_eq!(g[1].bases, [0, 2]);
    assert_eq!(g[1].title(), "Работа");
    assert_eq!(g[0].title(), "");
    // words in any field, any case
    let g = bases::groups(&list, "работа БУХ");
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].bases, [2]);
    assert_eq!(bases::groups(&list, "home/u")[0].bases, [3]);
    assert!(bases::groups(&list, "нет-такой").is_empty());
}

fn platform(v: &[u32]) -> Platform {
    let dir = v.iter().map(u32::to_string).collect::<Vec<_>>().join(".");
    Platform { version: v.to_vec(), exe: PathBuf::from(format!("/opt/onec/{dir}/client")) }
}

#[test]
fn platform_labels_and_launch_command() {
    let ps = vec![platform(&[8, 3, 25, 1394]), platform(&[8, 5, 4, 2072])];
    assert_eq!(bases::platform_label(&ps, "8.3"), "8.3.25.1394");
    assert_eq!(bases::platform_label(&ps, "8.2"), "нет платформы 8.2");
    assert_eq!(bases::platform_label(&[], ""), "платформа не найдена");
    let b = ib("demo", "/", "/b/demo");
    let kiosk = bases::command(&ps[0], &b, Mode::Enterprise, &Launch::default()).unwrap();
    assert_eq!(kiosk[..3], ["/opt/onec/8.3.25.1394/client", "ENTERPRISE", r#"/F"/b/demo""#]);
    assert!(kiosk.contains(&"/iTaxi".to_string()) && kiosk.contains(&"Kiosk".to_string()));
    let plain = Launch { kiosk: false, user: "Админ".into(), ..Launch::default() };
    let d = bases::command(&ps[0], &b, Mode::Designer, &plain).unwrap();
    assert_eq!(d, ["/opt/onec/8.3.25.1394/client", "DESIGNER", r#"/F"/b/demo""#, r#"/N"Админ""#]);
    // the designer never gets the kiosk switches
    assert!(!bases::command(&ps[0], &b, Mode::Designer, &Launch::default()).unwrap().contains(&"/iTaxi".to_string()));
}

#[test]
fn row_facts_of_the_base_list() {
    let d = tempfile::tempdir().unwrap();
    let here = d.path().join("here");
    std::fs::create_dir_all(&here).unwrap();
    let mut a = ib("Есть", "/", &here.display().to_string());
    a.version = "8.3".into();
    let mut b = ib("Нет папки", "/", &d.path().join("gone").display().to_string());
    b.version = "8.2".into();
    let c = Infobase::new("Сервер", &[("Srvr", "srv"), ("Ref", "base")]);
    let ps = vec![platform(&[8, 3, 25, 1394]), platform(&[8, 5, 4, 2072])];
    let mut chosen = std::collections::BTreeMap::new();
    chosen.insert("Сервер".to_string(), "8.5.4.2072".to_string());
    let f = bases::row_facts(&[a.clone(), b, c], &ps, &chosen);
    let want = [("8.3.25.1394", true, true), ("нет платформы 8.2", false, false), ("8.5.4.2072", true, true)];
    let got: Vec<(&str, bool, bool)> = f.iter().map(|r| (r.platform.as_str(), r.ok, r.exists)).collect();
    assert_eq!(got, want);
    // the platform chosen in the window wins over the mask
    chosen.insert("Есть".to_string(), "8.5.4.2072".to_string());
    assert_eq!(bases::platform_for(&ps, &chosen, &a).map(Platform::version_text).as_deref(), Some("8.5.4.2072"));
}

#[test]
fn new_base_form() {
    let d = tempfile::tempdir().unwrap();
    let existing = d.path().join("old");
    std::fs::create_dir_all(&existing).unwrap();
    std::fs::write(existing.join("1Cv8.1CD"), b"x").unwrap();
    let empty = d.path().join("new");
    let mut f = NewBase { name: "Новая".into(), path: existing.display().to_string(), ..Default::default() };
    assert_eq!(f.connect(&["demo"]).unwrap(), format!(r#"File="{}";"#, existing.display()));
    assert!(f.connect(&["НОВАЯ"]).unwrap_err().contains("уже есть"));
    f.create = true;
    assert!(f.connect(&[]).unwrap_err().contains("уже есть база"));
    f.path = empty.display().to_string();
    assert!(f.connect(&[]).is_ok());
    f.create = false;
    assert!(f.connect(&[]).unwrap_err().contains("нет базы"));
    f.name = " ".into();
    assert!(f.connect(&[]).unwrap_err().contains("имя"));
    let s = NewBase { name: "S".into(), kind: Kind::Server, server: "srv:1541".into(), reference: "sales".into(), ..Default::default() };
    assert_eq!(s.connect(&[]).unwrap(), r#"Srvr="srv:1541";Ref="sales";"#);
    let w = NewBase { name: "W".into(), kind: Kind::Web, url: "ftp://x".into(), ..Default::default() };
    assert!(w.connect(&[]).is_err());
    let w = NewBase { url: "https://h/b".into(), ..w };
    assert_eq!(w.connect(&[]).unwrap(), r#"ws="https://h/b";"#);
    assert_eq!(NewBase { folder: " /Склад/ ".into(), ..Default::default() }.folder_value(), "/Склад");
    assert_eq!(NewBase::default().folder_value(), "/");
}

#[test]
fn texts_of_facts() {
    assert_eq!(bases::size_text(284_270_592), "271 МБ");
    assert_eq!(bases::size_text(3 * 1024 * 1024 * 1024), "3.0 ГБ");
    assert_eq!(bases::date_text(0), "");
    assert_eq!(bases::date_text(1_764_580_320), "01.12.2025 09:12");
    assert_eq!(proc::duration_text(Duration::from_millis(1500)), "1.5 с");
    assert_eq!(proc::duration_text(Duration::from_secs(125)), "2 мин 05 с");
}

#[test]
fn percent_of_progress_lines() {
    assert_eq!(proc::percent("xml2edt 52% 18340/35625 ~9 с"), Some(0.52));
    assert_eq!(proc::percent("check 100% 10/10"), Some(1.0));
    assert_eq!(proc::percent("no percent here"), None);
    assert_eq!(proc::percent("bad 150%"), None);
}

#[cfg(unix)]
#[test]
fn child_job_lines_code_and_cancel() {
    let sh = |script: &str| vec!["-c".to_string(), script.to_string()];
    let mut j = ChildJob::spawn("t", Some("/bin/sh".into()), sh("echo one; echo 40% >&2; echo two; exit 3"), || {});
    let t = Instant::now();
    while j.running() {
        assert!(t.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(j.code(), Some(3));
    let lines = j.lines_from(0);
    assert_eq!(lines.len(), 3);
    assert!(lines.iter().any(|l| l.err && l.text == "40%"));
    assert_eq!(j.fraction(), Some(0.4));
    assert_eq!(j.lines_from(2).len(), 1);

    let mut long = ChildJob::spawn("t", Some("/bin/sh".into()), sh("sleep 30"), || {});
    assert!(long.running());
    long.cancel();
    let t = Instant::now();
    while long.running() {
        assert!(t.elapsed() < Duration::from_secs(5), "cancel must kill the process");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(long.code(), Some(-1));

    let mut bad = ChildJob::spawn("t", Some("/no/such/program".into()), vec![], || {});
    assert_eq!(bad.code(), Some(-1));
    assert!(bad.error().is_some());
}

const REPORT: &str = r#"{"tool":"edtconv","version":"0.5.0","input":"/x/dump","checkedFiles":3,
 "totals":{"error":1,"warning":2},
 "files":[{"path":"/x/dump/CommonModules/A/Ext/Module.bsl","issues":[
   {"rule":"ParseError","level":"error","type":"ERROR","severity":"BLOCKER","line":5,"column":1,"endLine":5,"endColumn":9,"message":"Ошибка разбора","source":"edtconv"},
   {"rule":"LineLength","level":"warning","type":"CODE_SMELL","severity":"MINOR","line":9,"column":1,"endLine":9,"endColumn":2,"message":"Длинная строка","source":"edtconv"}]},
  {"path":"/x/dump/Forms/B/Module.bsl","issues":[
   {"rule":"LineLength","level":"warning","type":"CODE_SMELL","severity":"MINOR","line":2,"column":1,"endLine":2,"endColumn":2,"message":"Длинная строка","source":"edtconv"}]}]}"#;

#[test]
fn check_report_list_and_filters() {
    let r = Report::parse(REPORT).unwrap();
    assert_eq!((r.checked_files, r.errors, r.warnings, r.findings.len()), (3, 1, 2, 3));
    assert_eq!(r.files.len(), 2);
    assert_eq!(r.short_path(&r.findings[0]), "CommonModules/A/Ext/Module.bsl");
    assert_eq!(r.path(&r.findings[2]), "/x/dump/Forms/B/Module.bsl");
    assert_eq!(r.findings.iter().map(|f| f.severity).collect::<Vec<_>>(), [Severity::Blocker, Severity::Minor, Severity::Minor]);
    assert_eq!(r.findings.iter().map(|f| f.group).collect::<Vec<_>>(), [Group::Error, Group::Style, Group::Style]);
    assert_eq!(r.totals(), [1, 0, 2]);
    assert_eq!(r.rules, ["ParseError", "LineLength"]);
    // nothing on: everything; the counters count what each group has
    let v = r.view(&Filter::default());
    assert_eq!((v.rows.clone(), v.counts, v.modules), (vec![0, 1, 2], [1, 0, 2], 2));
    assert_eq!(v.per_file, [2, 1]);
    // a counter on: only its group, the counters still say what the others would add
    let mut style = Filter::default();
    style.toggle(Group::Style);
    assert!(style.on(Group::Style) && style.lets(Group::Style) && !style.lets(Group::Error));
    let v = r.view(&style);
    assert_eq!((v.rows.clone(), v.counts), (vec![1, 2], [1, 0, 2]));
    // the search looks in the rule, the module path and the message, any case, all words
    assert_eq!(r.view(&Filter { text: "forms длинная".into(), ..Filter::default() }).rows, [2]);
    assert_eq!(r.view(&Filter { text: "LINELENGTH".into(), ..Filter::default() }).rows, [1, 2]);
    assert!(r.view(&Filter { text: "forms parseerror".into(), ..Filter::default() }).rows.is_empty());
    // a rule and a module
    let v = r.view(&Filter { rule: Some(1), ..Filter::default() });
    assert_eq!((v.rows.clone(), v.counts, v.modules), (vec![1, 2], [0, 0, 2], 2));
    // the rule table leaves the rule part out (so the other rules stay in it), the module table the module part
    assert_eq!(v.by_rule.iter().map(|x| (x.rule, x.findings, x.modules)).collect::<Vec<_>>(), [(1, 2, 2), (0, 1, 1)]);
    let v = r.view(&Filter { module: Some(1), ..Filter::default() });
    assert_eq!(v.rows, [2]);
    assert_eq!(v.by_rule.iter().map(|x| (x.rule, x.findings)).collect::<Vec<_>>(), [(1, 1)]);
    assert_eq!(v.by_module.iter().map(|m| (m.file, m.by_group, m.total())).collect::<Vec<_>>(), [(0, [1, 0, 1], 2), (1, [0, 0, 1], 1)]);
    assert!(!Filter::default().is_set() && Filter { module: Some(0), ..Filter::default() }.is_set());
    assert_eq!(r.by_rule(), [("LineLength".to_string(), 2), ("ParseError".to_string(), 1)]);
    // «Выгрузить в JSON»
    let names = std::collections::HashMap::from([("LineLength".to_string(), "Длина строки".to_string())]);
    let j: serde_json::Value = serde_json::from_str(&r.rules_json(&r.view(&Filter::default()), &names)).unwrap();
    assert_eq!(j["rules"][0]["rule"], "LineLength");
    assert_eq!(j["rules"][0]["name"], "Длина строки");
    assert_eq!(j["rules"][0]["group"], "style");
    assert_eq!(j["rules"][0]["share"], 66.7);
    assert_eq!(j["rules"][1]["modules"], 1);
    assert!(Report::parse("not json").is_err());
    // an old report: no subsystems, nothing breaks
    assert!(r.subsystems.is_empty() && r.file_subsystems(0).is_empty());
}

/// The subsystem filter (ST-21): a subsystem takes the modules of the subsystems under it too.
#[test]
fn check_report_subsystem_filter() {
    let json = r#"{"input":"/d","checkedFiles":4,"subsystems":["Продажи","Продажи.Розница","Склад","Продажник"],
     "files":[
      {"path":"/d/Catalogs/A/Ext/ObjectModule.bsl","subsystems":[0],"issues":[{"rule":"R1","level":"warning","severity":"MAJOR","line":1,"column":1}]},
      {"path":"/d/Documents/B/Ext/ObjectModule.bsl","subsystems":[1,2],"issues":[{"rule":"R2","level":"error","severity":"BLOCKER","line":1,"column":1}]},
      {"path":"/d/CommonModules/C/Ext/Module.bsl","issues":[{"rule":"R1","level":"warning","severity":"MINOR","line":2,"column":1}]},
      {"path":"/d/Reports/D/Ext/ObjectModule.bsl","subsystems":[3,99],"issues":[{"rule":"R1","level":"warning","severity":"MINOR","line":3,"column":1}]}]}"#;
    let r = Report::parse(json).unwrap();
    assert_eq!(r.subsystems.len(), 4);
    assert_eq!(r.file_subsystems(1), [1, 2]);
    assert_eq!(r.file_subsystems(3), [3], "an index out of the list is dropped");
    assert_eq!(r.subsystem_name(1), ("Розница", 1));
    assert_eq!(r.subsystem_name(0), ("Продажи", 0));
    let rows = |s: u32| r.view(&Filter { subsystem: Some(s), ..Filter::default() }).rows;
    assert_eq!(rows(0), [0, 1], "Продажи holds Продажи.Розница, not Продажник");
    assert_eq!(rows(1), [1]);
    assert_eq!(rows(2), [1]);
    assert_eq!(rows(3), [3]);
    assert_eq!(r.files_in_subsystem(0), [true, true, false, false]);
    // with the other parts of the filter; the counters and tables count within the subsystem
    let f = Filter { subsystem: Some(0), rule: Some(0), ..Filter::default() };
    let v = r.view(&f);
    assert_eq!(v.rows, [0]);
    assert_eq!(v.counts, [0, 1, 0]);
    assert_eq!(v.by_rule.iter().map(|x| (x.rule, x.findings)).collect::<Vec<_>>(), [(0, 1), (1, 1)]);
    assert_eq!(v.by_module.iter().map(|m| m.file).collect::<Vec<_>>(), [0]);
    assert!(f.is_set() && Filter { subsystem: Some(2), ..Filter::default() }.is_set());
}

/// Findings of a module are by line, whatever order the report has; F8 / Shift+F8 walk the shown ones.
#[test]
fn findings_by_line_and_f8() {
    let json = r#"{"input":"/d","files":[{"path":"/d/A.bsl","issues":[
      {"rule":"B","level":"warning","severity":"MAJOR","line":9,"column":1},
      {"rule":"A","level":"error","severity":"CRITICAL","line":3,"column":1},
      {"rule":"C","level":"warning","severity":"INFO","line":5,"column":1}]},
     {"path":"/d/B.bsl","issues":[{"rule":"A","level":"error","line":1,"column":1}]}]}"#;
    let r = Report::parse(json).unwrap();
    assert_eq!(r.findings.iter().map(|f| f.issue.line).collect::<Vec<_>>(), [3, 5, 9, 1]);
    assert_eq!(r.findings.iter().map(|f| f.group).collect::<Vec<_>>(), [Group::Error, Group::Style, Group::Warning, Group::Error]);
    let v = r.view(&Filter::default());
    assert_eq!(v.step(None, false), Some(0));
    assert_eq!(v.step(None, true), Some(3));
    assert_eq!(v.step(Some(0), false), Some(1));
    assert_eq!(v.step(Some(3), false), Some(3), "at the end it stays");
    assert_eq!(v.step(Some(0), true), Some(0));
    // errors only: from a finding that is not shown, to the next one that is
    let mut e = Filter::default();
    e.toggle(Group::Error);
    let v = r.view(&e);
    assert_eq!(v.rows, [0, 3]);
    assert_eq!(v.step(Some(1), false), Some(3));
    assert_eq!(v.step(Some(1), true), Some(0));
    assert_eq!((v.position(3), v.position(1)), (Some(1), None));
    assert_eq!(r.view(&Filter { text: "nothing".into(), ..Filter::default() }).step(None, false), None);
}

#[test]
fn module_titles_for_people() {
    assert_eq!(module_title("Documents/Заказ/Forms/ФормаДокумента/Ext/Form/Module.bsl"), "Документ.Заказ · Форма ФормаДокумента");
    assert_eq!(module_title("Documents/Заказ/Ext/ObjectModule.bsl"), "Документ.Заказ · МодульОбъекта");
    assert_eq!(module_title("Catalogs/Товары/Ext/ManagerModule.bsl"), "Справочник.Товары · МодульМенеджера");
    assert_eq!(module_title("CommonModules/ОбщегоНазначения/Ext/Module.bsl"), "ОбщийМодуль.ОбщегоНазначения");
    assert_eq!(module_title("CommonForms/Вопрос/Ext/Form/Module.bsl"), "ОбщаяФорма.Вопрос · МодульФормы");
    assert_eq!(module_title("InformationRegisters/Цены/Ext/RecordSetModule.bsl"), "РегистрСведений.Цены · МодульНабораЗаписей");
    assert_eq!(module_title("Catalogs/Товары/Commands/Печать/Ext/CommandModule.bsl"), "Справочник.Товары · Команда Печать");
    // EDT: src/<Kind>/<Object>/…
    assert_eq!(module_title("src/Documents/Заказ/Forms/Форма/Module.bsl"), "Документ.Заказ · Форма Форма");
    assert_eq!(module_title("src/CommonModules/Сервер/Module.bsl"), "ОбщийМодуль.Сервер");
    // anything else stays
    assert_eq!(module_title("Module.bsl"), "Module.bsl");
    assert_eq!(module_title("scripts/run.os"), "scripts/run.os");
}

#[test]
fn severity_of_the_report_or_of_the_level() {
    assert_eq!(Severity::of("BLOCKER", "error"), Severity::Blocker);
    assert_eq!(Severity::of("CRITICAL", "warning"), Severity::Critical);
    assert_eq!(Severity::of("MAJOR", "warning"), Severity::Major);
    assert_eq!(Severity::of("MINOR", "warning"), Severity::Minor);
    assert_eq!(Severity::of("INFO", "warning"), Severity::Info);
    // an old report without `severity`
    assert_eq!(Severity::of("", "error"), Severity::Blocker);
    assert_eq!(Severity::of("", "warning"), Severity::Major);
    assert_eq!(Severity::ALL.map(Severity::key), ["BLOCKER", "CRITICAL", "MAJOR", "MINOR", "INFO"]);
    let old = r#"{"files":[{"path":"/a.bsl","issues":[{"rule":"X","level":"error","line":1,"column":1}]}]}"#;
    assert_eq!(Report::parse(old).unwrap().findings[0].severity, Severity::Blocker);
}

#[test]
fn pages_of_200_rows() {
    assert_eq!(PAGE, 200);
    let p = Page::of(2570, 0, PAGE);
    assert_eq!((p.number, p.count, p.from, p.to, p.shown()), (0, 13, 0, 200, (1, 200)));
    assert_eq!((p.prev(), p.next(), p.last()), (0, 1, 12));
    let p = Page::of(2570, 12, PAGE);
    assert_eq!((p.from, p.to, p.shown(), p.next()), (2400, 2570, (2401, 2570), 12));
    // past the last page (the filter narrowed the rows): the last page
    assert_eq!(Page::of(2570, 99, PAGE).number, 12);
    // nothing: one empty page, nothing shown
    let p = Page::of(0, 3, PAGE);
    assert_eq!((p.number, p.count, p.from, p.to, p.shown()), (0, 1, 0, 0, (0, 0)));
    // exactly full pages
    assert_eq!(Page::of(400, 1, PAGE).count, 2);
    assert_eq!(Page::of(401, 1, PAGE).count, 3);
    assert_eq!(Page::of(5, 0, 0).to, 1, "a page has at least one row");
}

/// The page bar of the mockup: `‹ 1 2 [3] 4 … 63 ›`; pages from 0, `None` is «…».
#[test]
fn page_buttons() {
    let b = |n, c| Page::of(c * 200, n, 200).buttons();
    assert_eq!(b(2, 63), [Some(0), Some(1), Some(2), Some(3), Some(4), None, Some(62)]);
    assert_eq!(b(0, 63), [Some(0), Some(1), Some(2), Some(3), Some(4), None, Some(62)]);
    assert_eq!(b(30, 63), [Some(0), None, Some(29), Some(30), Some(31), None, Some(62)]);
    assert_eq!(b(62, 63), [Some(0), None, Some(58), Some(59), Some(60), Some(61), Some(62)]);
    assert_eq!(b(4, 63), [Some(0), None, Some(3), Some(4), Some(5), None, Some(62)]);
    assert_eq!(b(1, 5), [Some(0), Some(1), Some(2), Some(3), Some(4)]);
    assert_eq!(Page::of(0, 0, 200).buttons(), [Some(0)]);
    // never more than 7 buttons
    for c in 1..80 {
        for n in 0..c {
            let v = b(n, c);
            assert!(v.len() <= 7 && v.contains(&Some(n)) && v[0] == Some(0) && *v.last().unwrap() == Some(c - 1), "{n}/{c}: {v:?}");
        }
    }
}

/// A big configuration gives 300 000+ findings: the filter and the pages are made once per change, not per frame,
/// and quickly. A real report when `target/check-report.json` is there (`1studio-cli check … --report` of a large
/// configuration), a made-up one of the same size otherwise.
#[test]
fn check_view_of_a_large_report_is_quick() {
    let real = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/check-report.json");
    let json = match std::fs::read_to_string(real) {
        Ok(t) => {
            eprintln!("the real report {real}");
            t
        }
        Err(_) => {
            // 8 500 modules, 329 000 findings, as wb_test
            let sev = ["BLOCKER", "CRITICAL", "MAJOR", "MINOR", "INFO"];
            let rules = ["LineLength", "CreateQueryInCycle", "UnusedLocalVariable", "MagicNumber", "MissingSpace"];
            let mut files = Vec::new();
            for f in 0..8_500 {
                let issues: Vec<String> = (0..39)
                    .map(|i| {
                        let k = (f * 7 + i) % 5;
                        format!(
                            r#"{{"rule":"{}","level":"{}","severity":"{}","line":{},"column":1,"message":"Замечание {} в модуле {}"}}"#,
                            rules[k],
                            if k == 0 { "error" } else { "warning" },
                            sev[k],
                            i + 1,
                            rules[k],
                            f
                        )
                    })
                    .collect();
                // 40 subsystems with 10 nested in each: most modules in one or two of them
                let subs = if f % 10 == 0 { String::new() } else { format!(r#","subsystems":[{},{}]"#, f % 440, (f * 7) % 440) };
                files.push(format!(r#"{{"path":"/x/dump/CommonModules/Module{f}/Ext/Module.bsl","issues":[{}]{subs}}}"#, issues.join(",")));
            }
            let names: Vec<String> =
                (0..40).flat_map(|t| std::iter::once(format!(r#""Раздел{t}""#)).chain((0..10).map(move |c| format!(r#""Раздел{t}.Часть{c}""#)))).collect();
            format!(r#"{{"input":"/x/dump","checkedFiles":8500,"subsystems":[{}],"files":[{}]}}"#, names.join(","), files.join(","))
        }
    };
    let t = Instant::now();
    let r = Report::parse(&json).unwrap();
    let parse = t.elapsed();
    let t = Instant::now();
    let v = r.view(&Filter::default());
    let view = t.elapsed();
    let t = Instant::now();
    let s = r.view(&Filter { text: "cycle module1".into(), ..Filter::default() });
    let search = t.elapsed();
    // the subsystem with the most modules (with the ones under it)
    let top = (0..r.subsystems.len() as u32).max_by_key(|&i| r.files_in_subsystem(i).iter().filter(|&&b| b).count());
    let t = Instant::now();
    let sub = top.map(|i| r.view(&Filter { subsystem: Some(i), ..Filter::default() }));
    let by_sub = t.elapsed();
    let with_subs = (0..r.files.len() as u32).filter(|&f| !r.file_subsystems(f).is_empty()).count();
    let p = Page::of(v.rows.len(), 3, PAGE);
    eprintln!(
        "findings {}: parse {parse:?}, filter {view:?} → {} rows ({:?}), search {search:?} → {} rows, subsystem {by_sub:?} → {} rows \
         ({} subsystems, {with_subs} of {} modules in one), page {}/{} rows {}..{}",
        r.findings.len(),
        v.rows.len(),
        v.counts,
        s.rows.len(),
        sub.as_ref().map_or(0, |v| v.rows.len()),
        r.subsystems.len(),
        r.files.len(),
        p.number + 1,
        p.count,
        p.from,
        p.to
    );
    assert!(r.findings.len() >= 300_000);
    assert_eq!(v.counts.iter().sum::<usize>(), r.findings.len());
    assert!(view < Duration::from_millis(500), "filter {view:?}");
    assert!(search < Duration::from_millis(1500), "search {search:?}");
    assert!(by_sub < Duration::from_millis(500), "subsystem {by_sub:?}");
    if let Some(v) = &sub {
        assert!(!v.rows.is_empty() && v.rows.len() < r.findings.len());
    }
    assert!(p.to - p.from <= PAGE);
}

#[test]
fn excerpt_around_a_line() {
    let t = "a\nb\n\tc\nd\ne";
    assert_eq!(excerpt(t, 3, 1, 1), [(2, "b".to_string()), (3, "    c".to_string()), (4, "d".to_string())]);
    assert_eq!(excerpt(t, 1, 5, 0), [(1, "a".to_string())]);
}

#[test]
fn conversions_and_their_arguments() {
    let list = conversions();
    let names: Vec<_> = list.iter().map(|c| c.name.as_str()).collect();
    for n in ["epf2edt", "edt2epf", "xml2edt", "unpack", "pack"] {
        assert!(names.contains(&n), "{n}");
    }
    assert!(list.iter().all(|c| c.ready), "ST-25: every direction is ready");
    let epf = list.iter().find(|c| c.name == "epf2edt").unwrap();
    assert_eq!((epf.from.as_str(), epf.to.as_str()), ("epf", "edt"));
    assert_eq!(conv_args(epf, " /a/x.epf ", "/a/x_edt", "", "Base"), ["convert", "epf2edt", "/a/x.epf", "/a/x_edt", "--base-project", "Base"]);
    let to_epf = list.iter().find(|c| c.name == "xml2epf").unwrap();
    assert_eq!(conv_args(to_epf, "/d", "/d.epf", "85", "Base"), ["convert", "xml2epf", "/d", "/d.epf", "--format", "85"]);
    assert_eq!(suggest_dst("/a/x.epf", "edt"), "/a/x_edt");
    assert_eq!(suggest_dst("/a/dump/", "epf"), "/a/dump.epf");
    assert_eq!(suggest_dst("/a/x.cf", "dir"), "/a/x_unpacked");
    assert_eq!(suggest_dst("", "edt"), "");
}

#[test]
fn product_filter() {
    use onec_releases::model::Product;
    let p = |nick: &str, name: &str| Product { nick: nick.into(), name: name.into(), ..Default::default() };
    let list = vec![p("Platform83", "Технологическая платформа 8.3"), p("Buh30", "Бухгалтерия предприятия"), p("DevelopmentTools10", "1C:EDT")];
    let nicks = |q: &str| onestudio::sec_releases::filter_products(&list, q).iter().map(|p| p.nick.clone()).collect::<Vec<_>>();
    assert_eq!(nicks(""), ["Platform83", "Buh30", "DevelopmentTools10"]);
    assert_eq!(nicks("бухгалт"), ["Buh30"]);
    assert_eq!(nicks("PLATFORM 8.3"), ["Platform83"]);
}

/// `1studio <command>` is the command line: no window, the same output as 1studio-cli.
#[test]
fn binary_runs_cli_commands() {
    let bin = env!("CARGO_BIN_EXE_1studio");
    let out = std::process::Command::new(bin).arg("--version").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("1studio-cli"));
    let out = std::process::Command::new(bin).args(["convert", "--help"]).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("epf2edt"));
    // a wrong window argument is an error before any window is opened
    let out = std::process::Command::new(bin).args(["--section", "nope"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

/// The visual picker of the converter: the source cards, then the targets of the chosen one.
#[test]
fn converter_picker_sources_and_targets() {
    use onestudio::sec_convert::{FORMATS, format_tag, sources, targets};
    let list = conversions();
    let from = sources(&list);
    assert_eq!(from[..6], ["cf", "cfe", "epf", "erf", "xml", "edt"]);
    assert!(from.iter().all(|f| FORMATS.contains(f)));
    let t: Vec<(&str, bool)> = targets(&list, "epf").into_iter().map(|(_, f, r)| (f, r)).collect();
    assert_eq!(t, [("xml", true), ("edt", true)]);
    // ST-25: EDT → cf is ready (no «скоро» any more)
    let edt = targets(&list, "edt");
    assert!(edt.iter().any(|(i, f, r)| *f == "cf" && *r && list[*i].name == "edt2cf"));
    assert!(edt.iter().any(|(i, f, r)| *f == "epf" && *r && list[*i].name == "edt2epf"));
    assert_eq!(targets(&list, "bin").into_iter().map(|x| x.1).collect::<Vec<_>>(), ["dir"]);
    assert_eq!(format_tag("cfe"), "CFE");
}

/// Every language has its menu labels; Uzbek in the new alphabet.
#[test]
fn menu_in_three_languages() {
    use onec_reader_ui::i18n::{Lang, tr_in};
    assert_eq!(tr_in(Lang::Ru, "Чтение базы"), "Чтение базы");
    assert_eq!(tr_in(Lang::En, "Настройки"), "Settings");
    assert_eq!(tr_in(Lang::Uz, "Настройки"), "Sozlamalar");
    for s in Section::ALL {
        let ru = s.label();
        assert_ne!(tr_in(Lang::En, ru), ru, "{ru}");
        assert_ne!(tr_in(Lang::Uz, ru), ru, "{ru}");
    }
}

#[test]
fn guide_has_a_topic_for_every_section() {
    use onec_reader_ui::i18n::Lang;
    use onestudio::sec_guide::{Block, parse, text};
    for l in Lang::ALL {
        let topics = parse(text(l));
        for s in Section::ALL.into_iter().filter(|s| *s != Section::Guide) {
            let t = topics.iter().find(|t| t.id == s.id()).unwrap_or_else(|| panic!("{l:?}: no topic {}", s.id()));
            assert!(t.blocks.len() >= 3, "{l:?} {}: too short", s.id());
        }
    }
    let t = parse("# bases | Базы\nСтрока\nещё\n\n- пункт\n## Заголовок\n");
    assert_eq!(t[0].blocks, [Block::Para("Строка ещё".into()), Block::Point("пункт".into()), Block::Heading("Заголовок".into())]);
}

/// «Загрузка»: the catalog as a tree — kind, family (two products or more), product.
#[test]
fn catalog_tree_by_kind_and_family() {
    use onec_releases::model::{Kind, Product};
    use onestudio::sec_releases::{CatalogRow, catalog_tree, family, tree_path};
    assert_eq!(family("1С:Бухгалтерия предприятия, редакция 3.0"), "Бухгалтерия предприятия");
    assert_eq!(family("Бухгалтерия предприятия КОРП"), "Бухгалтерия предприятия");
    assert_eq!(family("1C:EDT"), "EDT");
    let p = |nick: &str, name: &str, kind| Product { nick: nick.into(), name: name.into(), kind, ..Default::default() };
    let list = vec![
        p("Platform83", "Технологическая платформа 8.3", Kind::Platform),
        p("Accounting30", "1С:Бухгалтерия предприятия, редакция 3.0", Kind::Config),
        p("AccountingKorp", "Бухгалтерия предприятия КОРП", Kind::Config),
        p("Retail", "Розница", Kind::Config),
    ];
    let refs: Vec<&Product> = list.iter().collect();
    let none = Default::default();
    let folded = catalog_tree(&refs, &none, false);
    assert_eq!(folded.len(), 2, "{folded:#?}");
    assert!(matches!(&folded[1], CatalogRow::Group { key, count: 3, open: false, .. } if key == "config"));
    let open: std::collections::HashSet<String> = tree_path(&list, "AccountingKorp").into_iter().collect();
    let t = catalog_tree(&refs, &open, false);
    let shown: Vec<String> = t
        .iter()
        .map(|r| match r {
            CatalogRow::Group { title, depth, .. } => format!("{depth}:{title}"),
            CatalogRow::Product { nick, depth } => format!("{depth}:{nick}"),
        })
        .collect();
    assert_eq!(shown, ["0:Платформа и EDT", "0:Конфигурации", "1:Бухгалтерия предприятия", "2:Accounting30", "2:AccountingKorp", "1:Retail"]);
    // searching unfolds everything
    assert_eq!(catalog_tree(&refs, &none, true).len(), 7);
}

/// «Базы»: the buttons of the 1C launcher — 1C:Enterprise, thin client, Designer — and 1C:EDT.
#[test]
fn thin_client_and_edt_commands() {
    use onestudio::bases::{Start, edt_command, start_command};
    let d = tempfile::tempdir().unwrap();
    let bin = d.path().join("8.3.25.1394");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join(onec_core::exe_name("1cv8")), b"").unwrap();
    let p = Platform { version: vec![8, 3, 25, 1394], exe: bin.join(onec_core::exe_name("1cv8")) };
    let b = ib("demo", "/", "/b/demo");
    let plain = Launch { kiosk: false, ..Launch::default() };
    // no 1cv8c: the thin client is an error, not a silent thick client
    assert!(start_command(&p, &b, Start::Thin, &plain).unwrap_err().contains("1cv8c"));
    std::fs::write(bin.join(onec_core::exe_name("1cv8c")), b"").unwrap();
    let thin = start_command(&p, &b, Start::Thin, &plain).unwrap();
    assert!(thin[0].ends_with(&onec_core::exe_name("1cv8c")), "{thin:?}");
    assert_eq!(thin[1], "ENTERPRISE");
    let des = start_command(&p, &b, Start::Designer, &plain).unwrap();
    assert!(des[0].ends_with(&onec_core::exe_name("1cv8")) && des[1] == "DESIGNER");
    let edt = edt_command(std::path::Path::new("/opt/edt/1cedt"), " /w/sales ").unwrap();
    assert_eq!(edt, ["/opt/edt/1cedt", "-data", "/w/sales"]);
    assert!(edt_command(std::path::Path::new("/opt/edt/1cedt"), " ").is_err());
}

/// The Uzbek guide is in the new alphabet: ö ğ ş ç, no ó ǵ, no oʻ gʻ, no sh/ch.
#[test]
fn uzbek_guide_in_the_new_alphabet() {
    let text = onestudio::sec_guide::text(onec_reader_ui::i18n::Lang::Uz);
    // `--section …` and file names are commands, not Uzbek words
    let words: String = text.lines().filter(|l| !l.contains('`')).collect::<Vec<_>>().join("\n");
    let left = onec_reader_ui::i18n::uz_leftovers(&words);
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn keyring_answer_is_cached_only_while_fresh() {
    use onestudio::sec_releases::{PW_TTL, fresh};
    let t = std::time::Instant::now();
    assert_eq!(fresh(None, t), None);
    assert_eq!(fresh(Some((t, true)), t + std::time::Duration::from_millis(500)), Some(true));
    assert_eq!(fresh(Some((t, false)), t + PW_TTL), None);
}

#[test]
fn cli_says_when_the_source_is_missing() {
    let bin = env!("CARGO_BIN_EXE_1studio");
    for args in [&["check", "/nonexistent-1studio"][..], &["convert", "cf2xml", "/nonexistent-1studio.cf", "/tmp/never"][..]] {
        let o = std::process::Command::new(bin).args(args).output().unwrap();
        assert!(!o.status.success(), "{args:?} must fail");
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains("/nonexistent-1studio"), "{args:?}: {err}");
    }
}

#[test]
fn conversion_time_estimate_and_time_left() {
    use onestudio::sec_convert::{Estimate, human, range, time_left};
    assert_eq!(human(400.0), "до 1 с");
    assert_eq!(human(80_000.0), "≈ 1 мин 20 с");
    let e = Estimate { ok: true, ms: 100_000.0, ..Default::default() };
    assert_eq!(range(&e), "1 мин … 2 мин 20 с");
    assert!(time_left(40_000.0, Some(&e)).contains("≈ 1 мин"), "{}", time_left(40_000.0, Some(&e)));
    assert!(time_left(120_000.0, Some(&e)).contains("дольше оценки"));
    // an estimate of a real folder: the files are counted, the time is positive
    let dir = std::env::temp_dir().join(format!("studio-est-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("CommonModules/М/Ext")).unwrap();
    std::fs::write(dir.join("Configuration.xml"), "<x/>").unwrap();
    std::fs::write(dir.join("CommonModules/М/Ext/Module.bsl"), "Процедура А()\nКонецПроцедуры\n").unwrap();
    let e = Estimate::of("xml2edt", dir.to_str().unwrap());
    assert!(e.ok && e.files == 2 && e.ms > 0.0, "{e:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// ST-17: the strict typing reaches the editor of the Reader (the same check as «Kod tekshiruv» and the CLI).
#[test]
fn the_editor_shows_strict_typing_findings() {
    let text = "//@strict-types\n\n// П.\n//\nПроцедура П()\n\tМ = Новый Массив;\n\tМ.Добавит(1);\n\tС = Новый Структура(\"А\", 1);\n\tХ = С.Б;\nКонецПроцедуры\n";
    let d = onec_reader_ui::editor::analyze("Модуль.bsl", text, 120);
    let codes: Vec<&str> = d.iter().map(|x| x.code.as_str()).filter(|c| c.starts_with("Strict")).collect();
    assert_eq!(codes, ["StrictDynamicAccessMethodNotFound", "StrictPropertyNotFound"], "{:#?}", d.iter().map(|x| &x.message).collect::<Vec<_>>());
    // not marked: nothing of it
    let plain = onec_reader_ui::editor::analyze("Модуль.bsl", &text.replace("//@strict-types", "// обычный"), 120);
    assert!(!plain.iter().any(|x| x.code.starts_with("Strict")));
}

/// The end of a job is handled once, even when `running()` saw it first (a fast check in «Kod tekshiruv»
/// ended between two frames and its result was never shown).
#[test]
fn a_job_end_is_handled_once_after_running_saw_it() {
    let mut j = ChildJob::spawn("t", Some(PathBuf::from("true")), vec![], || {});
    let t = Instant::now();
    while j.running() && t.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(j.ended.is_some());
    assert_eq!(j.end_once(), Some(0));
    assert_eq!(j.end_once(), None);
}

/// Starting a base from «Базы» preloads libv8dark (dark by default).
#[test]
fn base_start_preloads_v8dark() {
    if !cfg!(target_os = "linux") {
        assert!(bases::look_env(&Launch::default()).is_empty());
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let lib = tmp.path().join("libv8dark.so");
    std::fs::write(&lib, b"so").unwrap();
    // SAFETY: no other test of this binary reads ONEC_V8DARK (LD_PRELOAD is left alone: child processes of
    // other tests would read it; adding to it is tested in onec-core)
    unsafe {
        std::env::set_var("ONEC_V8DARK", &lib);
    }
    let env = bases::look_env(&Launch::default());
    let get = |k: &str| env.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone());
    assert!(get("LD_PRELOAD").is_some_and(|p| p.ends_with(&lib.display().to_string())));
    assert_eq!(get("V8DARK_LIGHT"), None);
    let light = bases::look_env(&Launch { look: "light".into(), ..Launch::default() });
    assert!(light.iter().any(|(k, _)| k == "V8DARK_LIGHT"));
    // «Как есть»: rounded corners stay off, nothing preloaded
    assert!(bases::look_env(&Launch { look: "original".into(), ..Launch::default() }).is_empty());
    unsafe {
        std::env::remove_var("ONEC_V8DARK");
    }
}

/// Our own window frame by default; a settings file from before the switch keeps it.
#[test]
fn own_window_frame_by_default() {
    assert!(!Config::default().system_frame);
    let old: Config = serde_json::from_str(r#"{"lang":"uz"}"#).unwrap();
    assert!(!old.system_frame);
    let on: Config = serde_json::from_str(r#"{"system_frame":true}"#).unwrap();
    assert!(on.system_frame);
    assert_eq!(onec_reader_ui::i18n::tr_in(onec_reader_ui::i18n::Lang::Uz, "Системная рамка окна"), "Tizim oyna ramkasi");
}

/// «Изменить»: an unchanged location leaves `Connect=` alone, a rename checks the list, the folder gets its slash.
#[test]
fn edit_base_form() {
    use onestudio::bases::EditBase;
    let mut ib = Infobase::new("Склад", &[("File", "/b/sklad")]);
    ib.folder = "/Учёт".into();
    ib.version = "8.3".into();
    let mut f = EditBase::of(&ib);
    assert_eq!((f.folder.as_str(), f.kind, f.app.as_str()), ("Учёт", Kind::File, "Auto"));
    let e = f.edit(&["Склад", "Касса"]).unwrap();
    assert_eq!((e.location.clone(), e.folder.as_str(), e.version.as_str()), (None, "/Учёт", "8.3"));
    f.name = "касса".into();
    assert!(f.edit(&["Склад", "Касса"]).is_err());
    f.name = "Склад 2".into();
    f.kind = Kind::Server;
    assert!(f.edit(&["Склад"]).is_err(), "server without a name");
    f.server = "srv".into();
    f.reference = "sklad".into();
    let e = f.edit(&["Склад"]).unwrap();
    assert_eq!(e.location, Some(onec_core::Location::Server("srv".into(), "sklad".into())));
    assert_eq!(e.name, "Склад 2");
    // the list itself: renamed, the old file kept
    let tmp = tempfile::tempdir().unwrap();
    let list = tmp.path().join("ibases.v8i");
    onec_core::add_infobase(&list, "Склад", r#"File="/b/sklad";"#, "/Учёт").unwrap();
    onec_core::edit_infobase(&list, "Склад", &e).unwrap();
    let b = onec_core::parse_ibases(&list).unwrap();
    assert_eq!((b[0].name.as_str(), b[0].kind(), b[0].folder.as_str()), ("Склад 2", "server", "/Учёт"));
}

/// The bundled 1C libraries can be turned off: then the start tells spawn not to add them.
#[test]
fn bundled_libs_setting() {
    let off = bases::look_env(&Launch { bundled_libs: false, look: "original".into(), ..Launch::default() });
    assert_eq!(off, [(onec_core::NO_RUNTIME_LIBS.to_string(), "1".to_string())]);
    assert!(Launch::default().bundled_libs);
    let old: Launch = serde_json::from_str(r#"{"look":"dark","kiosk":true,"user":""}"#).unwrap();
    assert!(old.bundled_libs, "settings saved before the option keep it on");
}

/// The window falls back to wgpu when OpenGL 2 is missing (a Windows VM): the error is recognized.
#[test]
fn no_opengl_is_recognized() {
    assert!(onestudio::app::no_opengl("egui_glow: OpenGL: egui_glow requires opengl 2.0+. "));
    assert!(!onestudio::app::no_opengl("Не удалось прочитать настройки"));
}
