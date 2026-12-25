//! ST-7: the window and the command line are one program — one version (the release checks it with `--version`).

#[test]
fn the_same_version_as_the_window() {
    let gui = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../onec-studio/Cargo.toml")).unwrap();
    let v = gui.lines().find_map(|l| l.strip_prefix("version = \"")).and_then(|r| r.strip_suffix('"')).unwrap();
    assert_eq!(v, env!("CARGO_PKG_VERSION"), "apps/onec-studio и apps/onec-studio-cli: разные версии");
}
