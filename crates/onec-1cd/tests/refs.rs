//! References between records: index of own references, «where used», links between tables.
mod common;
use common::*;
use onec_1cd::refs::{self, RefIndex, Usage};
use onec_1cd::{value, Db, NoProgress, Table};

/// The reference of goods record `n` (as `goods_record` writes it).
fn id(n: u32) -> [u8; 16] {
    let mut id = [0u8; 16];
    id[12..16].copy_from_slice(&n.to_be_bytes());
    id
}

/// `_InfoRg20`: a reference (not null) and a nullable reference to goods.
fn links_table() -> TableSpec {
    let desc = "{\"_InfoRg20\",0,\n{\"Fields\",\n{\"_FLD21RREF\",\"B\",0,16,0,\"CS\"},\n{\"_FLD22RREF\",\"B\",1,16,0,\"CS\"}\n},\n\
{\"Indexes\"},\n{\"Recordlock\",\"0\"},\n@FILES@\n}";
    let rec = |deleted: bool, a: [u8; 16], b: Option<[u8; 16]>| {
        let mut r = vec![deleted as u8];
        r.extend_from_slice(&a);
        match b {
            Some(b) => {
                r.push(1);
                r.extend_from_slice(&b);
            }
            None => r.extend([0u8; 17]),
        }
        r
    };
    let records = vec![
        rec(false, id(1), Some(id(2))),
        rec(false, id(1), None),
        rec(false, [0; 16], Some(id(5))),
        rec(true, id(1), None),
    ];
    TableSpec {
        desc: desc.into(),
        records,
        record_len: 34,
        blob: Vec::new(),
    }
}

fn base(file: &str) -> Db {
    let path = tmp(file);
    Builder::new(true, 4096).finish(vec![goods_table(6), links_table()], &path);
    Db::open(&path).unwrap()
}

#[test]
fn where_used_finds_every_live_reference() {
    let db = base("refs-used.1CD");
    let rg = db.table_index("_InfoRg20").unwrap();
    let (u, more) = refs::where_used(&db, &id(1), 100, &NoProgress).unwrap();
    // the deleted record 4 and the goods record's own reference are not uses
    assert_eq!(
        u,
        vec![
            Usage {
                table: rg,
                field: 0,
                slot: 1
            },
            Usage {
                table: rg,
                field: 0,
                slot: 2
            }
        ]
    );
    assert!(!more);
    let (u, _) = refs::where_used(&db, &id(2), 100, &NoProgress).unwrap();
    assert_eq!(
        u,
        vec![Usage {
            table: rg,
            field: 1,
            slot: 1
        }]
    );
    let (u, more) = refs::where_used(&db, &id(1), 1, &NoProgress).unwrap();
    assert_eq!((u.len(), more), (1, true));
    assert!(refs::where_used(&db, &id(99), 100, &NoProgress)
        .unwrap()
        .0
        .is_empty());
}

#[test]
fn index_and_links() {
    let db = base("refs-links.1CD");
    let goods = db.table_index("_Reference7").unwrap();
    let rg = db.table_index("_InfoRg20").unwrap();
    let ix = RefIndex::build(&db, &NoProgress).unwrap();
    // goods 1..6, record 4 is deleted
    assert_eq!(ix.len(), 5);
    assert_eq!(ix.find(&id(2)), Some((goods, 2)));
    assert_eq!(ix.find(&id(4)), None);
    let l = refs::links(&db, &ix, 100, &NoProgress).unwrap();
    let got: Vec<_> = l.iter().map(|l| (l.from, l.field, l.to, l.hits)).collect();
    assert_eq!(got, vec![(rg, 0, goods, 2), (rg, 1, goods, 2)]);
    let t = Table::open(&db, goods);
    assert_eq!(refs::presentation(&db, &t, 1), "Кольцо золотое");
}

#[test]
fn parse_ref_reverses_uuid() {
    let b: [u8; 16] = core::array::from_fn(|i| i as u8 * 17);
    let u = value::ref_uuid(&b).unwrap();
    assert_eq!(value::parse_ref(&u), Some(b));
    assert_eq!(value::parse_ref(&value::hex(&b)), Some(b));
    assert_eq!(value::parse_ref("xyz"), None);
}

#[test]
fn change_registration_tables_are_not_owners() {
    assert!(refs::is_change_table("_ReferenceChngR1234"));
    assert!(refs::is_change_table("_DOCUMENTCHNGR55"));
    assert!(!refs::is_change_table("_Reference212"));
}
