//! End-to-end tests on synthetic bases (both formats): records, blobs, search, export,
//! names, .cf, integrity check and salvage of a damaged file.
mod common;
use onec_1cd::{check, config, export, Db, NameMap, NoProgress, Table, Value, Version};

fn open_goods(db: &Db) -> Table {
    Table::open(db, db.table_index("_Reference7").unwrap())
}

fn check_base(v838: bool, ps: usize, file: &str) {
    let path = common::tmp(file);
    common::sample(&path, v838, ps, 50);
    let db = Db::open(&path).unwrap();
    assert_eq!(db.version, if v838 { Version::V8_3_8 } else { Version::V8_2_14 });
    assert_eq!(db.page_size as usize, if v838 { ps } else { 4096 });
    assert_eq!(db.lang, "ru_RU");
    assert_eq!(db.tables.len(), 3);
    assert!(db.warnings.is_empty());

    let t = open_goods(&db);
    assert!(t.errors.is_empty());
    assert_eq!(t.record_slots(), 50);
    let (live, bad) = t.live_slots(&db, &NoProgress).unwrap();
    assert_eq!((live.len(), bad), (49, 0)); // record 4 is deleted
    assert!(!live.contains(&4));

    let mut buf = Vec::new();
    t.read_slot(&db, 1, &mut buf).unwrap();
    let v = t.decode(&buf);
    let f = |n: &str| t.desc.field_index(n).unwrap();
    assert_eq!(v[f("_DESCRIPTION")], Value::Str("Кольцо золотое".into()));
    assert_eq!(v[f("_FLD8")], Value::Num("12.5".into()));
    assert_eq!(v[f("_VERSION")], Value::Version(vec![1, 1, 0, 0]));
    assert_eq!(v[f("_FLD9")].display(), "2026-12-10 08:30:00");
    assert_eq!(v[f("_MARKED")], Value::Bool(false));
    assert_eq!(v[f("_IDRREF")].display(), "00000000000000000000000000000001");
    let note = t.full_text(&db, &v[f("_FLD10")]);
    assert_eq!(note, "Длинное примечание. ".repeat(40)); // spans several blob blocks
    assert!(t.cell_text(&db, &v[f("_FLD10")], 30).ends_with('…'));

    t.read_slot(&db, 2, &mut buf).unwrap();
    let v = t.decode(&buf);
    assert_eq!(v[f("_FLD8")], Value::Num("-3.05".into()));
    assert_eq!(v[f("_MARKED")], Value::Bool(true));
    t.read_slot(&db, 3, &mut buf).unwrap();
    assert_eq!(t.decode(&buf)[f("_FLD8")], Value::Null);
    t.read_slot(&db, 6, &mut buf).unwrap();
    assert_eq!(t.decode(&buf)[f("_DESCRIPTION")], Value::Str("₽ → 戒指 oʻzbek ўқғҳ".into()));

    // search: case-insensitive, in texts only when asked
    assert_eq!(t.search(&db, &live, "весна", false, &NoProgress).unwrap(), vec![2]);
    assert!(t.search(&db, &live, "примечание", false, &NoProgress).unwrap().is_empty());
    assert_eq!(t.search(&db, &live, "примечание", true, &NoProgress).unwrap(), vec![1]);
    assert_eq!(t.search(&db, &live, "товар 5", false, &NoProgress).unwrap(), vec![5, 50]);
    assert_eq!(t.search(&db, &live, "OʻZBEK ЎҚ", false, &NoProgress).unwrap(), vec![6]);

    // names from DBNames + CONFIG
    let names = NameMap::build(&db, &NoProgress).unwrap();
    assert_eq!(names.table_title("_Reference7").unwrap(), "Справочник.Товары");
    assert_eq!(names.field_title("_FLD8").unwrap(), "Количество");

    // CSV: BOM, «;», quotes doubled, 1C names in the header
    let csv = common::tmp(&format!("{file}.csv"));
    let st = export::to_csv(&db, &t, None, Some(&names), &csv, &NoProgress).unwrap();
    assert_eq!((st.rows, st.unreadable), (49, 0));
    let text = std::fs::read_to_string(&csv).unwrap();
    assert!(text.starts_with("\u{feff}Ссылка (_IDRREF);ВерсияДанных (_VERSION);Наименование (_DESCRIPTION);Количество (_FLD8)"));
    assert!(text.contains(";\"Серьги \"\"Весна\"\"\";-3.05;"));
    assert_eq!(text.lines().count(), 50);
    // only the found rows
    let st = export::to_csv(&db, &t, Some(&[2, 5]), None, &csv, &NoProgress).unwrap();
    assert_eq!(st.rows, 2);

    // Excel: a real zip with a sheet
    let xlsx = common::tmp(&format!("{file}.xlsx"));
    let st = export::to_xlsx(&db, &t, None, Some(&names), &xlsx, &NoProgress).unwrap();
    assert_eq!(st.rows, 49);
    let x = std::fs::read(&xlsx).unwrap();
    assert_eq!(&x[..2], b"PK");
    assert!(x.len() > 2000);

    // .cf: a v8 container with the stored bytes, parts joined by PARTNO
    let cf = common::tmp(&format!("{file}.cf"));
    assert_eq!(config::save_cf(&db, "CONFIG", &cf, &NoProgress).unwrap(), 4);
    let c = std::fs::read(&cf).unwrap();
    assert_eq!(&c[..4], &0x7fff_ffffu32.to_le_bytes());
    let big = config::read_file(&db, "CONFIG", "big.0").unwrap().unwrap();
    assert_eq!(big.inflated(), vec![b'x'; 3000]);
    let root = config::read_file(&db, "CONFIG", "root").unwrap().unwrap();
    let pos = c.windows(root.data.len()).position(|w| w == &root.data[..]);
    assert!(pos.is_some(), "stored bytes of «root» are in the container as-is");

    // integrity: clean
    let r = check::check(&db, true, &NoProgress).unwrap();
    assert_eq!(r.errors(), 0, "{}", r.to_text());
    assert_eq!(r.tables_damaged, 0);
    assert!(r.records_checked >= 49);
}

#[test]
fn format_838_page_4k() {
    check_base(true, 4096, "s838_4k.1CD");
}

#[test]
fn format_838_page_64k() {
    check_base(true, 65536, "s838_64k.1CD");
}

#[test]
fn format_8214() {
    check_base(false, 4096, "s8214.1CD");
}

/// Enough records for the two-level page table of 8.3.8 (fatlevel 1).
#[test]
fn big_table_two_level() {
    let path = common::tmp("big.1CD");
    common::sample(&path, true, 4096, 60_000); // 5.9 MB of data > 1018 direct pages
    let db = Db::open(&path).unwrap();
    let t = open_goods(&db);
    assert!(t.data.as_ref().unwrap().alloc_pages.len() >= 2);
    let (live, _) = t.live_slots(&db, &NoProgress).unwrap();
    assert_eq!(live.len(), 59_999);
    let mut buf = Vec::new();
    t.read_slot(&db, 60_000, &mut buf).unwrap();
    assert_eq!(t.decode(&buf)[t.desc.field_index("_DESCRIPTION").unwrap()], Value::Str("Товар 60000".into()));
    assert_eq!(check::check(&db, false, &NoProgress).unwrap().errors(), 0);
}

/// A damaged file: one data page of `_Reference7` points outside the file and the blob object
/// of PARAMS lost its header. The check reports both, salvage saves what is readable.
#[test]
fn damaged_file() {
    let path = common::tmp("damaged.1CD");
    common::sample(&path, true, 4096, 5000);
    let (goods_hdr, params_blob) = {
        let db = Db::open(&path).unwrap();
        (db.tables[db.table_index("_Reference7").unwrap()].files[0], db.tables[db.table_index("PARAMS").unwrap()].files[1])
    };
    let mut f = std::fs::read(&path).unwrap();
    let o = goods_hdr as usize * 4096 + 24 + 3 * 4; // 4th data page → nowhere
    f[o..o + 4].copy_from_slice(&0x00ff_ff00u32.to_le_bytes());
    let o = params_blob as usize * 4096;
    f[o..o + 2].copy_from_slice(&[0, 0]); // no object signature
    std::fs::write(&path, &f).unwrap();

    let db = Db::open(&path).unwrap();
    let r = check::check(&db, true, &NoProgress).unwrap();
    let text = r.to_text();
    assert_eq!(r.tables_damaged, 2, "{text}");
    assert!(text.contains("[ОШИБКА] _Reference7: данные: страница 16776960 за концом файла"), "{text}");
    assert!(text.contains("[ОШИБКА] _Reference7: не читается записей: 4"), "{text}"); // 4096/98 → 41..42 records touch the page
    assert!(text.contains("[ОШИБКА] PARAMS: хранилище текстов и двоичных данных"), "{text}");

    let t = open_goods(&db);
    let (live, bad) = t.live_slots(&db, &NoProgress).unwrap();
    assert!((41..=43).contains(&bad), "{bad}");
    assert_eq!(live.len() as u64 + bad, 4999);

    let dir = common::tmp("damaged_out");
    let _ = std::fs::remove_dir_all(&dir);
    let rep = export::salvage(&db, &dir, None, &NoProgress).unwrap();
    assert!(rep.contains(&format!("_Reference7: сохранено {} записей, не прочитано {bad}", live.len())), "{rep}");
    let csv = std::fs::read_to_string(dir.join("_Reference7.csv")).unwrap();
    assert_eq!(csv.lines().count(), live.len() + 1);
    assert!(dir.join("CONFIG.csv").exists());
    assert!(NameMap::build(&db, &NoProgress).is_err()); // DBNames is in the broken PARAMS storage
}

/// The tail of the file is lost together with the root object: a clear error, no panic.
#[test]
fn truncated_root() {
    let path = common::tmp("truncated.1CD");
    common::sample(&path, true, 4096, 100);
    let full = std::fs::read(&path).unwrap();
    std::fs::write(&path, &full[..full.len() - 2 * 4096]).unwrap();
    let e = format!("{:#}", Db::open(&path).err().unwrap());
    assert!(e.contains("за концом файла"), "{e}");
}

#[test]
fn not_a_database() {
    let path = common::tmp("junk.1CD");
    std::fs::write(&path, vec![0u8; 8192]).unwrap();
    let e = Db::open(&path).err().unwrap().to_string();
    assert!(e.contains("1CDBMSV8"), "{e}");
}
