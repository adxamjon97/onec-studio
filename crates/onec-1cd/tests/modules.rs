//! Modules of the stored configuration: object modules in containers, managed form modules in the form
//! description, export to folders.
mod common;
use common::*;
use onec_1cd::config::{write_container, StoredFile};
use onec_1cd::{modules, Db, NameMap, NoProgress};

const CONF: &str = "cccccccc-0000-0000-0000-000000000001";
const CAT: &str = "cccccccc-0000-0000-0000-000000000002";
const FORM: &str = "cccccccc-0000-0000-0000-000000000003";
const COMMON: &str = "cccccccc-0000-0000-0000-000000000004";
const CATALOGS: &str = "cf4abea6-37b2-11d4-940f-008048da11f9";
const COMMONS: &str = "0fe48980-252d-11d6-a3c7-0050bae0a776";
const FORMS: &str = "fdf816d2-1ead-11d5-b975-0050bae0a95d";

/// A module file: a container with `info` and `text`.
fn module_file(text: &str) -> Vec<u8> {
    let e = |name: &str, data: &[u8]| StoredFile {
        name: name.into(),
        created: [2026, 12, 10, 0, 0, 0],
        modified: [2026, 12, 10, 0, 0, 0],
        data: data.to_vec(),
    };
    let mut out = Vec::new();
    let text = [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat();
    write_container(&mut out, &[e("info", b"{3,1,0,\"\",0}"), e("text", &text)]).unwrap();
    out
}

fn base(file: &str) -> Db {
    let conf = format!("\u{feff}{{3,{{{CATALOGS},1,{CAT}}},{{{COMMONS},1,{COMMON}}}}}");
    let cat = format!("\u{feff}{{1,{{0,0,{CAT}}},\"Товары\",{{{FORMS},1,{FORM}}}}}");
    let form_names =
        format!("\u{feff}{{1,{{0,0,{FORM}}},\"ФормаЭлемента\",{{0,0,{COMMON}}},\"Общий\"}}");
    let form = "\u{feff}{4,{1,2},\"&НаКлиенте\r\nПроцедура Тест()\r\nКонецПроцедуры\",{0}}";
    let big = "// большой модуль\r\n".repeat(400);
    let config = files_table(
        "CONFIG",
        &[
            (
                "root",
                deflate(format!("\u{feff}{{2,{CONF},}}").as_bytes()),
                0,
            ),
            (CONF, deflate(conf.as_bytes()), 0),
            (CAT, deflate(cat.as_bytes()), 0),
            ("names", deflate(form_names.as_bytes()), 0),
            (
                &format!("{CAT}.0"),
                deflate(&module_file(
                    "Процедура ПередЗаписью(Отказ)\r\nКонецПроцедуры",
                )),
                0,
            ),
            (&format!("{CAT}.3"), deflate(&module_file(&big)), 0),
            (&format!("{CAT}.1"), deflate(b"\xEF\xBB\xBF{5,1,\"ru\"}"), 0),
            (&format!("{FORM}.0"), deflate(form.as_bytes()), 0),
            (
                &format!("{COMMON}.0"),
                deflate(&module_file("Функция Версия() Экспорт\r\nКонецФункции")),
                0,
            ),
        ],
    );
    let path = tmp(file);
    Builder::new(true, 4096).finish(vec![config, goods_table(1)], &path);
    Db::open(&path).unwrap()
}

#[test]
fn lists_reads_and_exports_modules() {
    let db = base("modules.1CD");
    let mut nm = NameMap::default();
    nm.names.insert(CAT.into(), "Товары".into());
    nm.names.insert(FORM.into(), "ФормаЭлемента".into());
    nm.names.insert(COMMON.into(), "Общий".into());
    let m = modules::list(&db, "CONFIG", &nm, &NoProgress).unwrap();
    let titles: Vec<String> = m.iter().map(|m| m.title()).collect();
    assert_eq!(
        titles,
        vec![
            "ОбщиеМодули.Общий.Модуль",
            "Справочники.Товары.Модуль менеджера",
            "Справочники.Товары.Модуль объекта",
            "Справочники.Товары.Форма ФормаЭлемента",
        ]
    );
    let text =
        |t: &str| modules::text(&db, "CONFIG", m.iter().find(|m| m.title() == t).unwrap()).unwrap();
    assert_eq!(
        text("Справочники.Товары.Модуль объекта"),
        "Процедура ПередЗаписью(Отказ)\r\nКонецПроцедуры"
    );
    assert!(text("Справочники.Товары.Форма ФормаЭлемента").contains("Процедура Тест()"));
    // a long module is read whole
    assert_eq!(
        text("Справочники.Товары.Модуль менеджера").len(),
        "// большой модуль\r\n".repeat(400).len()
    );

    let dir = tmp("modules-out");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        modules::export_all(&db, "CONFIG", &m, &dir, &NoProgress).unwrap(),
        4
    );
    let f = std::fs::read(dir.join("Справочники/Товары/Формы/ФормаЭлемента.bsl")).unwrap();
    assert!(f.starts_with(&[0xEF, 0xBB, 0xBF]));
    assert!(dir.join("Справочники/Товары/МодульОбъекта.bsl").exists());
    assert!(dir.join("ОбщиеМодули/Общий.bsl").exists());
}

#[test]
fn damaged_container_does_not_loop_or_grow() {
    // a block that names itself as the next one, with a huge length in its header
    let mut d = Vec::new();
    d.extend_from_slice(&0x7fff_ffffu32.to_le_bytes());
    d.extend_from_slice(&512u32.to_le_bytes());
    d.extend_from_slice(&[0u8; 8]);
    d.extend_from_slice(
        format!("\r\n{:08x} {:08x} {:08x} \r\n", 0xffff_ffffu32, 512, 16).as_bytes(),
    );
    d.extend_from_slice(&[1u8; 512]);
    assert!(modules::container_entries(&d).is_err());
}

fn names() -> NameMap {
    let mut nm = NameMap::default();
    nm.names.insert(CAT.into(), "Товары".into());
    nm.names.insert(FORM.into(), "ФормаЭлемента".into());
    nm.names.insert(COMMON.into(), "Общий".into());
    nm
}

#[test]
fn methods_and_uses_on_threads_equal_one_by_one() {
    let db = base("modules-par.1CD");
    let m = modules::list(&db, "CONFIG", &names(), &NoProgress).unwrap();
    // one module after another, as before
    let mut methods = Vec::new();
    let mut texts = Vec::new();
    modules::each_text(&db, "CONFIG", &m, &NoProgress, |i, t| {
        let lines: Vec<&str> = t.lines().collect();
        for (name, line, export) in onec_1cd::bsl::methods(&lines) {
            methods.push(modules::Method { module: i, name, line, export });
        }
        texts.push((i, t.to_string()));
    })
    .unwrap();
    assert!(!methods.is_empty());
    assert_eq!(modules::method_index(&db, "CONFIG", &m, &NoProgress).unwrap(), methods);
    // every text is there and equals the one read alone
    assert_eq!(texts.len(), m.len());
    for (i, t) in &texts {
        assert_eq!(&modules::text(&db, "CONFIG", &m[*i]).unwrap(), t);
    }
    // uses keep the order of modules and stop at the limit
    let (all, more) = modules::find_uses(&db, "CONFIG", &m, "КонецПроцедуры", 100, &NoProgress).unwrap();
    assert!(!more);
    assert_eq!(all.len(), 2);
    assert!(all[0].module < all[1].module);
    let (one, more) = modules::find_uses(&db, "CONFIG", &m, "КонецПроцедуры", 1, &NoProgress).unwrap();
    assert!(more);
    assert_eq!(one, all[..1]);
}

#[test]
fn cache_keeps_list_and_methods_until_the_base_changes() {
    use onec_1cd::modcache;
    let db = base("modules-cache.1CD");
    let cache = tmp("modules-cache");
    let _ = std::fs::remove_dir_all(&cache);
    assert!(modcache::load_list(&db, "CONFIG", &cache).is_none());
    let m = modules::list(&db, "CONFIG", &names(), &NoProgress).unwrap();
    modcache::save_list(&db, "CONFIG", &cache, &m).unwrap();
    assert_eq!(modcache::load_list(&db, "CONFIG", &cache).unwrap(), m);
    // another table of the same base has its own place
    assert!(modcache::load_list(&db, "CONFIGSAVE", &cache).is_none());

    let v = modules::method_index(&db, "CONFIG", &m, &NoProgress).unwrap();
    modcache::save_methods(&db, "CONFIG", &cache, &m, &v).unwrap();
    assert_eq!(modcache::load_methods(&db, "CONFIG", &cache, &m).unwrap(), v);
    // the methods belong to that very list
    assert!(modcache::load_methods(&db, "CONFIG", &cache, &m[1..]).is_none());

    // the base file changes (size and time): nothing is taken from the cache
    std::thread::sleep(std::time::Duration::from_millis(20));
    let mut f = std::fs::OpenOptions::new().append(true).open(&db.path).unwrap();
    std::io::Write::write_all(&mut f, &[0u8; 4096]).unwrap();
    drop(f);
    assert!(modcache::load_list(&db, "CONFIG", &cache).is_none());
    assert!(modcache::load_methods(&db, "CONFIG", &cache, &m).is_none());
    // the same size, a new time: also read again
    modcache::save_list(&db, "CONFIG", &cache, &m).unwrap();
    assert!(modcache::load_list(&db, "CONFIG", &cache).is_some());
    let f = std::fs::OpenOptions::new().write(true).open(&db.path).unwrap();
    f.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5)).unwrap();
    drop(f);
    assert!(modcache::load_list(&db, "CONFIG", &cache).is_none());
}
