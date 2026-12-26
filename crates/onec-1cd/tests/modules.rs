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

#[test]
fn list_without_names_named_later_is_the_named_list() {
    let db = base("modules-unnamed.1CD");
    let named = modules::list(&db, "CONFIG", &names(), &NoProgress).unwrap();
    let mut m = modules::list_unnamed(&db, "CONFIG", &NoProgress).unwrap();
    assert_eq!(m.len(), named.len());
    // objects and forms are shown by their uuid until the names come
    assert!(m.iter().any(|x| x.object == CAT));
    assert!(m.iter().any(|x| x.kind == format!("Форма {FORM}")));
    let before = m.clone();
    let moved = modules::apply_names(&mut m, &names());
    assert_eq!(m, named);
    // every module is found where it went
    for (old, &new) in moved.iter().enumerate() {
        assert_eq!(m[new].file, before[old].file);
        assert_eq!(m[new].entry, before[old].entry);
    }
    // a uuid without a name stays as it is
    let mut m = before.clone();
    modules::apply_names(&mut m, &NameMap::default());
    assert_eq!(m, before);
}

#[test]
fn cache_sweep_removes_gone_old_and_extra_files() {
    use onec_1cd::modcache;
    use std::time::{Duration, SystemTime};
    let cache = tmp("modules-sweep");
    let _ = std::fs::remove_dir_all(&cache);
    let age = |p: &std::path::Path, days: u64| {
        let f = std::fs::OpenOptions::new().append(true).open(p).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_secs(days * 24 * 3600)).unwrap();
    };
    let files = || -> Vec<std::path::PathBuf> {
        let mut v: Vec<_> = std::fs::read_dir(&cache).unwrap().map(|e| e.unwrap().path()).collect();
        v.sort();
        v
    };
    // a base that goes away: its files go at the next write
    let gone = base("modules-sweep-gone.1CD");
    let m = modules::list(&gone, "CONFIG", &names(), &NoProgress).unwrap();
    modcache::save_list(&gone, "CONFIG", &cache, &m).unwrap();
    let v = modules::method_index(&gone, "CONFIG", &m, &NoProgress).unwrap();
    modcache::save_methods(&gone, "CONFIG", &cache, &m, &v).unwrap();
    assert_eq!(files().len(), 2);
    std::fs::remove_file(&gone.path).unwrap();
    // a file not ours stays; an old half-written file goes, a fresh one stays
    std::fs::write(cache.join("readme.txt"), "x").unwrap();
    std::fs::write(cache.join("a.tmp1"), "x").unwrap();
    std::fs::write(cache.join("b.tmp2"), "x").unwrap();
    age(&cache.join("a.tmp1"), 1);

    let db = base("modules-sweep.1CD");
    let m = modules::list(&db, "CONFIG", &names(), &NoProgress).unwrap();
    modcache::save_list(&db, "CONFIG", &cache, &m).unwrap();
    // the files of the gone base are removed: the new list, the fresh tmp file and the foreign file stay
    assert_eq!(files().len(), 3);
    assert!(cache.join("readme.txt").exists() && cache.join("b.tmp2").exists() && !cache.join("a.tmp1").exists());
    let list = files().into_iter().find(|p| p.extension().unwrap() == "modules").unwrap();

    // not used for longer than MAX_AGE: removed by the next write of another entry
    let v = modules::method_index(&db, "CONFIG", &m, &NoProgress).unwrap();
    age(&list, 31);
    modcache::save_methods(&db, "CONFIG", &cache, &m, &v).unwrap();
    assert!(!list.exists());
    assert!(modcache::load_methods(&db, "CONFIG", &cache, &m).is_some());

    // a file read from the cache counts as used
    modcache::save_list(&db, "CONFIG", &cache, &m).unwrap();
    age(&list, 31);
    assert!(modcache::load_list(&db, "CONFIG", &cache).is_some());
    let meth = files().into_iter().find(|p| p.extension().unwrap() == "methods").unwrap();
    modcache::sweep(&cache, &meth, SystemTime::now(), modcache::MAX_AGE, modcache::MAX_BYTES);
    assert!(list.exists());

    // over the size: the least recently used goes first, the file just written stays
    age(&list, 2);
    let size = std::fs::metadata(&meth).unwrap().len();
    modcache::sweep(&cache, &meth, SystemTime::now(), modcache::MAX_AGE, size + 4);
    assert!(!list.exists() && meth.exists());
    assert!(cache.join("readme.txt").exists());
}

/// Timing on a real base, by hand: `MODULES_BASE=<file .1CD> cargo test --release -p onec-1cd --test modules
/// -- --ignored --nocapture`. The window showed the list after the name map and the list one after the other;
/// now it shows the list without names, and names it when the map comes.
#[test]
#[ignore]
fn measure_list_before_names() {
    let Some(path) = std::env::var_os("MODULES_BASE") else { return };
    let db = Db::open(&path).unwrap();
    let t = onec_1cd::config::main_table(&db).unwrap();
    let now = std::time::Instant::now;
    let a = now();
    let nm = NameMap::build(&db, &NoProgress).unwrap();
    let names_s = a.elapsed().as_secs_f64();
    let a = now();
    let named = modules::list(&db, t, &nm, &NoProgress).unwrap();
    let list_s = a.elapsed().as_secs_f64();
    let a = now();
    let mut m = modules::list_unnamed(&db, t, &NoProgress).unwrap();
    let unnamed_s = a.elapsed().as_secs_f64();
    let a = now();
    modules::apply_names(&mut m, &nm);
    let apply_s = a.elapsed().as_secs_f64();
    assert_eq!(m, named);
    let cache = tmp("modules-measure");
    onec_1cd::modcache::save_list(&db, t, &cache, &m).unwrap();
    let a = now();
    let cached = onec_1cd::modcache::load_list(&db, t, &cache).unwrap();
    let cache_s = a.elapsed().as_secs_f64();
    assert_eq!(cached, m);
    println!(
        "modules {}: names {names_s:.2} s, list {list_s:.2} s, unnamed list {unnamed_s:.2} s, naming {apply_s:.3} s, cache {cache_s:.3} s",
        m.len()
    );
    println!(
        "list on screen, cache miss: before {:.2} s (names + list), after {unnamed_s:.2} s; cache hit: before {:.2} s, after {cache_s:.3} s",
        names_s + list_s,
        names_s + cache_s
    );
}
