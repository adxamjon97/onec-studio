//! Runs the strict typing over the modules listed in a file (one path a line) and prints every finding
//! and a count per check: to measure false positives on real `//@strict-types` modules.
//! `cargo run --release --example strict_scan -- list.txt` (`STRICT_ALL=1` — every module as if marked)
use bsl_check::types::infer::analyze;
use bsl_check::Module;
use std::collections::BTreeMap;

fn main() {
    let list = std::env::args().nth(1).expect("list file");
    let t = std::time::Instant::now();
    let mut per: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut files, mut lines) = (0, 0);
    for p in std::fs::read_to_string(&list).unwrap().lines().filter(|l| !l.is_empty()) {
        let Ok(mut text) = std::fs::read_to_string(p) else { continue };
        // STRICT_ALL=1: every module as if marked (a stress test of the inference on any code)
        if std::env::var_os("STRICT_ALL").is_some() {
            text = format!("//@strict-types\n{}", text.trim_start_matches('\u{feff}'));
        }
        files += 1;
        lines += text.lines().count();
        let m = Module::parse(p, &text);
        for f in analyze(&m).iter() {
            *per.entry(f.rule).or_default() += 1;
            let (row, _) = m.pos_of_byte(f.at.0);
            let src = m.text[f.at.0..f.at.1].lines().next().unwrap_or("");
            println!("{p}:{}: [{}] {} ⟵ {}", row + 1, f.rule, f.msg, src.chars().take(60).collect::<String>());
        }
    }
    eprintln!("files {files}, lines {lines}, {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    for (k, v) in per {
        eprintln!("{v:5} {k}");
    }
}
