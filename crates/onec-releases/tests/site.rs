//! End to end against the local mock site: login, catalog, download with resume, store, status.

use onec_releases::store::Store;
use onec_releases::{App, Site, SiteError};
use onec_releases_mock::{PASSWORD, Server, USER, file_bytes};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

fn site(s: &Server) -> Site {
    Site::new(&s.base, Duration::from_millis(0)).unwrap()
}

#[test]
fn login_and_catalog() {
    let srv = Server::start();
    let site = site(&srv);
    assert_eq!(site.products().unwrap_err(), SiteError::NotLoggedIn);
    match site.login(USER, "wrong") {
        Err(SiteError::BadCredentials(msg)) => assert!(msg.contains("Неверный"), "{msg}"),
        other => panic!("{other:?}"),
    }
    site.login(USER, PASSWORD).unwrap();
    let p = site.products().unwrap();
    assert_eq!(p.iter().map(|p| p.nick.as_str()).collect::<Vec<_>>(), ["Platform83", "DevelopmentTools10", "Trade"]);
    assert_eq!(p[0].latest, "8.3.25.1394");
    let r = site.releases("Platform83").unwrap();
    assert_eq!(r.len(), 3);
    assert_eq!(r[0].date, "18.11.24");
    let f = site.files("Platform83", "8.3.25.1394").unwrap();
    assert_eq!(f.len(), 3);
    assert_eq!(f[0].name, "deb64_8_3_25_1394.zip");
    assert!(matches!(site.releases("Nope"), Err(SiteError::NotFound(_))));
}

#[test]
fn download_resumes_part_file() {
    let srv = Server::start();
    let site = site(&srv);
    site.login(USER, PASSWORD).unwrap();
    let f = &site.files("Trade", "11.4.13.71").unwrap()[0];
    let tmp = tempfile::tempdir().unwrap();
    let dest = tmp.path().join("x/1cv8.cfu");
    let want = file_bytes(&f.path);
    std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
    std::fs::write(onec_releases::site::part_path(&dest), &want[..1000]).unwrap();
    let mut first = None;
    let n = site
        .download("Trade", "11.4.13.71", &f.path, &dest, &mut |d, t| { first.get_or_insert((d, t)); }, &AtomicBool::new(false))
        .unwrap();
    assert_eq!(first, Some((1000, Some(want.len() as u64))));
    assert_eq!(n, want.len() as u64);
    assert_eq!(std::fs::read(&dest).unwrap(), want);
    assert!(!onec_releases::site::part_path(&dest).exists());
}

#[test]
fn requests_are_spaced() {
    let srv = Server::start();
    let site = Site::new(&srv.base, Duration::from_millis(150)).unwrap();
    let t = Instant::now();
    site.login(USER, PASSWORD).unwrap(); // 2 throttled requests
    site.products().unwrap(); // 1 more
    assert!(t.elapsed() >= Duration::from_millis(300), "{:?}", t.elapsed());
}

#[test]
fn app_flow_with_store() {
    let srv = Server::start();
    let tmp = tempfile::tempdir().unwrap();
    let store = Store::open(&tmp.path().join("home")).unwrap();
    let mut s = store.settings();
    s.site = srv.base.clone();
    s.interval_ms = 0;
    s.download_dir = tmp.path().join("dl").display().to_string();
    s.standard_roots = false; // independent of what this machine has installed
    store.save_settings(&s).unwrap();
    let mut app = App::open(store);
    assert!(matches!(app.products(false), Err(SiteError::NotLoggedIn)));
    app.login(USER, PASSWORD, false).unwrap();
    assert_eq!(app.products(false).unwrap().len(), 3);
    let files = app.files("Platform83", "8.3.25.1394", false).unwrap();
    let chosen: Vec<_> = onec_releases::app::select(&files, &["deb64*".into()]).into_iter().cloned().collect();
    assert_eq!(chosen.len(), 1);
    let mut calls = 0;
    let paths = app.download("Platform83", "8.3.25.1394", &chosen, None, &mut |_, _, _, _, _| calls += 1, &AtomicBool::new(false)).unwrap();
    assert!(paths[0].ends_with("Platform83/8.3.25.1394/deb64_8_3_25_1394.zip"));
    assert!(calls >= 2);
    let hits = srv.hits();
    // Second time: already complete, no request.
    app.download("Platform83", "8.3.25.1394", &chosen, None, &mut |_, _, _, _, _| {}, &AtomicBool::new(false)).unwrap();
    assert_eq!(srv.hits(), hits);
    let (_, st) = app.status("Platform83", false).unwrap();
    assert!(st[0].downloaded && !st[0].installed);
    let cat = std::fs::read_to_string(tmp.path().join("home/catalog.json")).unwrap();
    assert!(cat.contains("8.3.24.1342") && !cat.contains(PASSWORD));
    let settings = std::fs::read_to_string(tmp.path().join("home/settings.json")).unwrap();
    assert!(settings.contains(USER) && !settings.contains(PASSWORD));
}

#[test]
fn text_files_are_pages_under_content() {
    // On the real site news.htm / 1cv8upd.htm redirect to /content/… and are the file themselves.
    let srv = Server::start();
    let site = site(&srv);
    site.login(USER, PASSWORD).unwrap();
    let f = site.files("Trade", "11.4.13.71").unwrap().into_iter().find(|f| f.name == "news.htm").unwrap();
    let url = site.download_url("Trade", "11.4.13.71", &f.path).unwrap();
    assert!(url.path().starts_with("/content/"), "{url}");
    let tmp = tempfile::tempdir().unwrap();
    let dest = tmp.path().join("news.htm");
    site.download("Trade", "11.4.13.71", &f.path, &dest, &mut |_, _| {}, &AtomicBool::new(false)).unwrap();
    assert!(std::fs::read_to_string(&dest).unwrap().contains("Новое в версии"));
}
