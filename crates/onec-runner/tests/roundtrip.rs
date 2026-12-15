//! Real conversion with the installed ibcmd and 1C:EDT:
//! `ONEC_TEST_FILE=/path/x.epf cargo test -p onec-runner -- --ignored`

use onec_runner::{Job, convert};

#[test]
#[ignore = "needs 1C platform, 1C:EDT and ONEC_TEST_FILE"]
fn file_to_edt_and_back() {
    let src = std::path::PathBuf::from(std::env::var("ONEC_TEST_FILE").expect("ONEC_TEST_FILE"));
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join(src.file_name().unwrap());
    std::fs::copy(&src, &file).unwrap();
    let log = |s: &str| eprintln!("> {s}");
    let project = convert(&Job::from_paths(&file, None).unwrap(), log).unwrap();
    assert!(project.join(".project").is_file());
    std::fs::remove_file(&file).unwrap();
    let back = convert(&Job::from_paths(&project, None).unwrap(), log).unwrap();
    assert_eq!(back, file);
    assert!(std::fs::metadata(&back).unwrap().len() > 0);
}
