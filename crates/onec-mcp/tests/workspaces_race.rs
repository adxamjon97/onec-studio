//! Several MCP server processes can run at once (one per AI client) and share `$ONEC_WORK/workspaces.json`.
//! Each one attaches its own workspaces; none may be lost and no attach may fail because another
//! process is saving the registry at the same moment.

use onec_mcp::workspace::Registry;
use std::path::Path;
use std::process::{Command, Stdio};

const CHILD: &str = "WORKSPACES_RACE_CHILD";
const ROOT: &str = "WORKSPACES_RACE_ROOT";
const TEST: &str = "processes_do_not_lose_each_others_workspaces";
const ROUNDS: usize = 100;
const PROCESSES: usize = 3;

fn worker(root: &Path, who: &str) -> Vec<String> {
    let reg = Registry::new(&root.join("work"));
    let src = root.join("dump");
    let mut failed = vec![];
    for i in 0..ROUNDS {
        let name = format!("{who}-{i}");
        if let Err(e) = reg.attach(&name, &src) {
            failed.push(format!("{name}: {e:#}"));
        }
    }
    failed
}

#[test]
fn processes_do_not_lose_each_others_workspaces() {
    if let (Ok(who), Ok(root)) = (std::env::var(CHILD), std::env::var(ROOT)) {
        let failed = worker(Path::new(&root), &who);
        assert!(failed.is_empty(), "{who}: {} attaches failed, first: {}", failed.len(), failed[0]);
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(tmp.path().join("dump")).unwrap();
    std::fs::write(tmp.path().join("dump/Configuration.xml"), "<MetaDataObject/>").unwrap();
    let exe = std::env::current_exe().unwrap();
    let running: Vec<_> = (0..PROCESSES)
        .map(|n| {
            Command::new(&exe)
                .args(["--exact", TEST, "--nocapture", "--test-threads=1"])
                .env(CHILD, format!("w{n}"))
                .env(ROOT, tmp.path())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let mut errors = vec![];
    for c in running {
        let out = c.wait_with_output().unwrap();
        if !out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
            errors.push(text.lines().filter(|l| l.contains("attaches failed")).collect::<Vec<_>>().join("\n"));
        }
    }
    let saved = Registry::new(&tmp.path().join("work")).all().unwrap();
    let lost: Vec<String> = (0..PROCESSES)
        .flat_map(|n| (0..ROUNDS).map(move |i| format!("w{n}-{i}")))
        .filter(|k| !saved.contains_key(k))
        .collect();
    assert!(
        errors.is_empty() && lost.is_empty(),
        "attaches failed:\n{}\n{} of {} workspaces lost, e.g. {:?}",
        errors.join("\n"),
        lost.len(),
        PROCESSES * ROUNDS,
        &lost[..lost.len().min(5)]
    );
}
