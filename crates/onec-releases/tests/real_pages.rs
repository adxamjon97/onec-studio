//! The parser on pages saved from the live releases.1c.ru (08.12.2026), cut down and with
//! the account name replaced — see `fixtures/real/README.md`.

use onec_releases::model::Kind;
use onec_releases::parse;

fn page(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/fixtures/real/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn products_overview() {
    let p = parse::products(&page("total.html"));
    assert!(p.len() >= 25, "{}", p.len());
    let get = |n: &str| p.iter().find(|x| x.nick == n).unwrap_or_else(|| panic!("{n}"));
    let plat = get("Platform83");
    assert_eq!((plat.name.as_str(), plat.latest.as_str(), plat.date.as_str(), plat.kind), ("Технологическая платформа 8.3", "8.3.27.2490", "24.11.26", Kind::Platform));
    assert_eq!(get("DevelopmentTools10").kind, Kind::Edt);
    let trade = get("Trade110");
    assert_eq!((trade.name.as_str(), trade.latest.as_str(), trade.kind), ("Управление торговлей, редакция 11", "11.6.3.45", Kind::Config));
    assert_eq!(get("AIL").latest, "1.0.4.5");
    assert!(p.iter().all(|x| !x.nick.is_empty() && !x.name.is_empty()));
}

#[test]
fn project_page_shows_ten_and_all_updates_shows_the_rest() {
    let short = parse::releases(&page("project_Platform83.html"), "Platform83");
    assert_eq!(short.len(), 10, "the site's default view");
    assert_eq!((short[0].version.as_str(), short[0].date.as_str()), ("8.3.27.2490", "24.11.26"));
    assert!(page("project_Platform83.html").contains("allUpdates=true"));

    let all = parse::releases(&page("project_Platform83_all.html"), "Platform83");
    assert!(all.len() > 12, "{}", all.len());
    assert!(all.iter().any(|r| r.version == "8.3.25.1394"));
    assert!(all.iter().all(|r| r.version.starts_with("8.3.") && r.date.len() == 8), "{all:?}");
}

#[test]
fn configuration_versions_carry_update_from_and_platform() {
    let r = parse::releases(&page("project_Trade110_all.html"), "Trade110");
    assert_eq!(r[0].version, "11.6.3.45");
    assert_eq!(r[0].date, "08.12.26");
    assert!(r[0].note.contains("8.3.27.1859"), "{}", r[0].note);
    assert!(r.iter().any(|x| x.version == "11.4.13.71"));
}

#[test]
fn version_files() {
    let f = parse::files(&page("version_files_Trade110_11.6.3.45.html"));
    let names: Vec<&str> = f.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(names, ["news.htm", "1cv8upd.htm", "Trade_11_6_3_45_updsetup.zip", "Trade_11_6_3_45_updstpb.zip", "Trade_11_6_3_45_setup1c.zip", "ReadMe.txt", "LibraryVersions.txt"]);
    let full = f.iter().find(|x| x.name.ends_with("setup1c.zip")).unwrap();
    assert_eq!((full.title.as_str(), full.path.as_str()), ("Полный дистрибутив", "Trade\\11_6_3_45\\Trade_11_6_3_45_setup1c.zip"));

    let ail = parse::files(&page("version_files_AIL_1.0.4.5.html"));
    assert_eq!(ail.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["UpdateAIL.htm", "AIL_1_0_4_5_setup1c.zip", "ReadMe.txt"]);
}

#[test]
fn signed_in_pages_are_not_the_login_form() {
    let base = url::Url::parse("https://releases.1c.ru/total").unwrap();
    for name in ["total.html", "project_Platform83.html", "version_files_AIL_1.0.4.5.html"] {
        assert!(parse::login_form(&page(name), &base).is_none(), "{name}");
    }
}
