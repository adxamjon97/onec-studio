//! The window and the CLI are separate processes that change the same `settings.json`. Each one keeps an
//! [`App`] open and changes one setting at a time; no change of one process may wipe out a change of the
//! other, and no save may fail because the other one is saving at the same moment.

use onec_releases::app::App;
use onec_releases::store::Store;
use std::path::Path;
use std::process::Command;

const CHILD: &str = "SETTINGS_RACE_CHILD";
const DIR: &str = "SETTINGS_RACE_DIR";
const ROUNDS: usize = 150;
const PROCESSES: usize = 3;

/// One "process": a long-lived App that adds its own aliases one by one.
fn worker(dir: &Path, who: &str) -> Vec<String> {
    let mut app = App::open(Store::open(dir).unwrap());
    let mut failed = vec![];
    for i in 0..ROUNDS {
        let key = format!("{who}-{i}");
        if let Err(e) = app.edit_settings(|s| {
            s.aliases.insert(key.clone(), "x".into());
            Ok(())
        }) {
            failed.push(format!("{key}: {e}"));
        }
    }
    failed
}

#[test]
fn processes_do_not_lose_each_others_settings() {
    // In a child: do the work, report failed saves on stderr.
    if let (Ok(who), Ok(dir)) = (std::env::var(CHILD), std::env::var(DIR)) {
        let failed = worker(Path::new(&dir), &who);
        assert!(failed.is_empty(), "{who}: {} saves failed, first: {}", failed.len(), failed[0]);
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let exe = std::env::current_exe().unwrap();
    // All children run at once.
    let running: Vec<_> = (0..PROCESSES)
        .map(|n| {
            Command::new(&exe)
                .args(["--exact", "processes_do_not_lose_each_others_settings", "--nocapture", "--test-threads=1"])
                .env(CHILD, format!("q{n}"))
                .env(DIR, tmp.path())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let mut errors = vec![];
    for c in running {
        let out = c.wait_with_output().unwrap();
        if !out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
            errors.push(text.lines().filter(|l| l.contains("saves failed")).collect::<Vec<_>>().join("\n"));
        }
    }
    let saved = Store::open(tmp.path()).unwrap().settings().aliases;
    let lost: Vec<String> = (0..PROCESSES)
        .flat_map(|n| (0..ROUNDS).map(move |i| format!("q{n}-{i}")))
        .filter(|k| !saved.contains_key(k))
        .collect();
    assert!(
        errors.is_empty() && lost.is_empty(),
        "saves failed:\n{}\n{} of {} changes lost, e.g. {:?}",
        errors.join("\n"),
        lost.len(),
        PROCESSES * ROUNDS,
        &lost[..lost.len().min(5)]
    );
}
