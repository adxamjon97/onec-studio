//! `STUDIO_CONFIG` puts every file of 1Studio in one folder, and nothing is carried over into it.
//! One test in its own process: it sets the variable.

use onec_core::paths;

#[test]
fn every_kind_of_file_goes_under_studio_config() {
    let d = tempfile::tempdir().unwrap();
    // SAFETY: the only test of this binary, set before anything reads the environment
    unsafe { std::env::set_var(paths::ENV, d.path()) };
    assert_eq!(paths::root(), d.path());
    assert_eq!(paths::data_dir("releases"), d.path().join("data").join("releases"));
    assert_eq!(paths::data_dir("convert"), d.path().join("data").join("convert"));
    assert_eq!(paths::cache_dir(), d.path().join("cache"));
    assert_eq!(onec_core::cache_dir(), d.path().join("cache"));
    assert!(!d.path().join(paths::CARRIED).exists(), "no carry-over with STUDIO_CONFIG");
}
