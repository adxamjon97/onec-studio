//! The window, the CLI and the MCP server are separate processes that change the same `ibases.v8i`.
//! Each one adds its own bases one by one; no base added by one process may be lost because another
//! process rewrote the list in between, and no change may fail because the other one is writing.
//! Only a temporary list is used, never the real one.

use std::path::Path;
use std::process::{Command, Stdio};

const CHILD: &str = "IBASES_RACE_CHILD";
const FILE: &str = "IBASES_RACE_FILE";
const TEST: &str = "processes_do_not_lose_each_others_bases";
const ROUNDS: usize = 60;
const PROCESSES: usize = 3;

fn worker(list: &Path, who: &str) -> Vec<String> {
    let mut failed = vec![];
    for i in 0..ROUNDS {
        let name = format!("{who}-{i}");
        let connect = format!(r#"File="/bases/{name}";"#);
        if let Err(e) = onec_core::add_infobase(list, &name, &connect, "/race") {
            failed.push(format!("{name}: {e}"));
        }
    }
    failed
}

#[test]
fn processes_do_not_lose_each_others_bases() {
    if let (Ok(who), Ok(file)) = (std::env::var(CHILD), std::env::var(FILE)) {
        let failed = worker(Path::new(&file), &who);
        assert!(failed.is_empty(), "{who}: {} changes failed, first: {}", failed.len(), failed[0]);
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let list = tmp.path().join("1cestart").join("ibases.v8i");
    // A base that is there before the race and must survive it unchanged.
    onec_core::add_infobase(&list, "Старая", r#"File="/bases/old";"#, "/").unwrap();
    let exe = std::env::current_exe().unwrap();
    let running: Vec<_> = (0..PROCESSES)
        .map(|n| {
            Command::new(&exe)
                .args(["--exact", TEST, "--nocapture", "--test-threads=1"])
                .env(CHILD, format!("p{n}"))
                .env(FILE, &list)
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
            errors.push(text.lines().filter(|l| l.contains("changes failed")).collect::<Vec<_>>().join("\n"));
        }
    }
    let names: Vec<String> = onec_core::parse_ibases(&list).unwrap().into_iter().map(|b| b.name).collect();
    let lost: Vec<String> = std::iter::once("Старая".to_string())
        .chain((0..PROCESSES).flat_map(|n| (0..ROUNDS).map(move |i| format!("p{n}-{i}"))))
        .filter(|k| !names.contains(k))
        .collect();
    assert!(
        errors.is_empty() && lost.is_empty(),
        "changes failed:\n{}\n{} of {} bases lost, e.g. {:?}",
        errors.join("\n"),
        lost.len(),
        PROCESSES * ROUNDS + 1,
        &lost[..lost.len().min(5)]
    );
    // Still UTF-8 with a BOM and CRLF, as 1C writes it.
    let bytes = std::fs::read(&list).unwrap();
    assert!(bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
    assert!(bytes.ends_with(b"\r\n"));
    let left: Vec<_> = std::fs::read_dir(list.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert!(left.iter().all(|n| !n.to_string_lossy().ends_with(".tmp")), "no temporary files left: {left:?}");
}
