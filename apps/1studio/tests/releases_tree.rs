//! «Загрузка»: the tree of the catalog drawn by rows — the flat list of rows, their tops and the rows seen.

use onec_releases::model::{Kind, Product};
use onestudio::sec_releases::{TreeKey, TreeLayout, TreeRow, row_tops, tree_path, tree_rows, visible_rows};
use std::collections::HashSet;

fn product(nick: &str, name: &str, kind: Kind) -> Product {
    Product { nick: nick.into(), name: name.into(), kind, ..Default::default() }
}

fn list() -> Vec<Product> {
    vec![
        product("Platform83", "Технологическая платформа 8.3", Kind::Platform),
        product("Accounting30", "1С:Бухгалтерия предприятия, редакция 3.0", Kind::Config),
        product("AccountingKorp", "Бухгалтерия предприятия КОРП", Kind::Config),
        product("Retail", "Розница", Kind::Config),
    ]
}

fn shown(products: &[Product], rows: &[TreeRow]) -> Vec<String> {
    rows.iter()
        .map(|r| match r {
            TreeRow::Group { title, depth, .. } => format!("{depth}:{title}"),
            TreeRow::Product { at, depth } => format!("{depth}:{}", products[*at].nick),
            TreeRow::Loading { depth } => format!("{depth}:…"),
            TreeRow::Version { at, depth } => format!("{depth}:v{at}"),
            TreeRow::Refresh { depth } => format!("{depth}:refresh"),
        })
        .collect()
}

#[test]
fn rows_of_the_open_tree() {
    let p = list();
    let none = HashSet::new();
    // folded: only the kinds
    assert_eq!(shown(&p, &tree_rows(&p, "", &none, None, 0, false)), ["0:Платформа и EDT", "0:Конфигурации"]);
    // the path to a product unfolded, its versions under it and the button last
    let open: HashSet<String> = tree_path(&p, "AccountingKorp").into_iter().collect();
    let rows = tree_rows(&p, "", &open, Some("AccountingKorp"), 2, false);
    assert_eq!(
        shown(&p, &rows),
        ["0:Платформа и EDT", "0:Конфигурации", "1:Бухгалтерия предприятия", "2:Accounting30", "2:AccountingKorp", "3:v0", "3:v1", "3:refresh", "1:Retail"]
    );
    // while the versions are read: «Версии…» first, no button
    let rows = tree_rows(&p, "", &open, Some("AccountingKorp"), 1, true);
    assert_eq!(shown(&p, &rows)[5..8], ["3:…", "3:v0", "1:Retail"]);
    // an unfolded product that is not in the tree (folded family) gets no versions
    let kinds: HashSet<String> = ["config".to_string()].into();
    let rows = tree_rows(&p, "", &kinds, Some("AccountingKorp"), 5, false);
    assert!(!rows.iter().any(|r| matches!(r, TreeRow::Version { .. })), "{rows:?}");
    // searching unfolds everything that is found; the index points into the whole list
    let rows = tree_rows(&p, "корп", &none, None, 0, false);
    assert_eq!(shown(&p, &rows), ["0:Конфигурации", "1:AccountingKorp"]);
    assert!(matches!(rows[1], TreeRow::Product { at: 2, .. }));
}

#[test]
fn tops_and_heights() {
    let rows = vec![
        TreeRow::Group { key: "k".into(), title: "t".into(), count: 1, open: true, depth: 0 },
        TreeRow::Product { at: 0, depth: 1 },
        TreeRow::Version { at: 0, depth: 2 },
        TreeRow::Loading { depth: 2 },
        TreeRow::Refresh { depth: 2 },
    ];
    let gap = 8.0;
    assert_eq!(row_tops(&rows, gap), [0.0, 36.0, 88.0, 128.0, 156.0, 192.0]);
    let t = TreeLayout::new(rows, gap);
    assert_eq!(t.height(gap), 184.0);
    assert_eq!(t.product_row(0), Some(1));
    assert_eq!(t.product_row(1), None);
    assert_eq!(TreeLayout::default().height(gap), 0.0);
}

#[test]
fn visible_range_by_binary_search() {
    let gap = 8.0;
    // rows of two heights: products (44) and versions (32)
    let rows: Vec<TreeRow> = (0..10).map(|i| if i % 3 == 0 { TreeRow::Product { at: i, depth: 1 } } else { TreeRow::Version { at: i, depth: 2 } }).collect();
    let tops = row_tops(&rows, gap);
    // the same answer as looking at every row
    let slow = |top: f32, bottom: f32| -> Vec<usize> {
        (0..rows.len()).filter(|&i| tops[i] < bottom && tops[i] + rows[i].height() > top).collect()
    };
    for top in (0..450).step_by(7) {
        for h in [1.0, 20.0, 50.0, 120.0, 1000.0] {
            let (a, b) = (top as f32, top as f32 + h);
            let fast: Vec<usize> = visible_rows(&tops, gap, a, b).collect();
            assert_eq!(fast, slow(a, b), "view {a}..{b}");
        }
    }
    // the gap between two rows shows no row
    assert_eq!(visible_rows(&tops, gap, 44.0, 52.0), 1..1);
    assert_eq!(visible_rows(&tops, gap, 0.0, 0.0), 0..0);
    assert_eq!(visible_rows(&[0.0], gap, 0.0, 100.0), 0..0);
    assert_eq!(visible_rows(&[], gap, 0.0, 100.0), 0..0);
    // far below the end
    assert!(visible_rows(&tops, gap, 10_000.0, 10_100.0).is_empty());
}

#[test]
fn many_rows_are_quick() {
    // 3 000 products in 60 families, all unfolded by a search, and 1 000 versions of the open one
    let p: Vec<Product> = (1..=3000)
        .map(|i| product(&format!("Product{i:04}"), &format!("Пример Учёт{}, редакция {}.{i}", i % 60, i % 4 + 1), Kind::Config))
        .collect();
    let open: HashSet<String> = HashSet::from(["p:Product0002".to_string()]);
    let t0 = std::time::Instant::now();
    let rows = tree_rows(&p, "product", &open, Some("Product0002"), 1000, false);
    let t = TreeLayout::new(rows, 8.0);
    let built = t0.elapsed();
    assert_eq!(t.rows.len(), 1 + 60 + 3000 + 1000 + 1);
    let t0 = std::time::Instant::now();
    let mut n = 0;
    for k in 0..1000 {
        n += visible_rows(&t.tops, 8.0, k as f32 * 150.0, k as f32 * 150.0 + 800.0).len();
    }
    let looked = t0.elapsed();
    assert!(n > 0);
    assert!(built.as_millis() < 500, "rows built in {built:?}");
    assert!(looked.as_millis() < 50, "1 000 lookups in {looked:?}");
}

#[test]
fn key_follows_what_the_rows_depend_on() {
    let a: HashSet<String> = ["config".into(), "config/x".into(), "p:A".into()].into();
    let mut b = HashSet::new();
    for k in ["p:A", "config/x", "config"] {
        b.insert(k.to_string());
    }
    let key = |q: &str, catalog_gen: u64, products: usize, open: &HashSet<String>, prod: Option<&str>, versions: usize, loading: bool, gap: f32| {
        TreeKey { query: q, catalog_gen, products, open, product: prod, versions, loading, gap }.hash()
    };
    let k = |q: &str, open: &HashSet<String>, prod: Option<&str>, v: usize, loading: bool| key(q, 1, 10, open, prod, v, loading, 8.0);
    let base = k("", &a, Some("A"), 3, false);
    assert_eq!(base, k("", &b, Some("A"), 3, false), "the order of the open set does not matter");
    assert_ne!(base, k("x", &a, Some("A"), 3, false));
    assert_ne!(base, k("", &HashSet::new(), Some("A"), 3, false));
    assert_ne!(base, k("", &a, Some("B"), 3, false));
    assert_ne!(base, k("", &a, Some("A"), 4, false));
    assert_ne!(base, k("", &a, Some("A"), 3, true));
    assert_ne!(base, key("", 2, 10, &a, Some("A"), 3, false, 8.0));
    assert_ne!(base, key("", 1, 11, &a, Some("A"), 3, false, 8.0));
    assert_ne!(base, key("", 1, 10, &a, Some("A"), 3, false, 6.0));
}
