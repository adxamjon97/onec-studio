//! Shared helpers: file IO, warnings, feature shapes, dump layout.
pub mod fs;
pub mod keep;
pub mod layout;
pub mod progress;
pub mod shape;
pub mod template;
pub mod warn;

/// From how many objects a configuration is converted on all cores (64; `EDTCONV_PARALLEL_MIN` for the tests,
/// which compare it with one thread, `EDTCONV_SERIAL`, on small samples).
/// Threads for a parallel step: the cores, at most `cap`; `EDTCONV_THREADS=n` sets n for every step (1 — one thread,
/// for a fair comparison with one-threaded tools and on small machines).
pub fn threads(cap: usize) -> usize {
    match std::env::var("EDTCONV_THREADS").ok().and_then(|v| v.parse::<usize>().ok()).filter(|n| *n > 0) {
        Some(n) => n,
        None => std::thread::available_parallelism().map_or(4, |n| n.get()).min(cap),
    }
}

pub fn parallel_min() -> usize {
    std::env::var("EDTCONV_PARALLEL_MIN").ok().and_then(|v| v.parse().ok()).unwrap_or(64)
}

/// How much stored data (MB of the streams of the objects) a parallel step may work on at once: `EDTCONV_HEAVY_MB`,
/// 128 by default. A large configuration keeps binary templates of 50–80 MB (drivers, add-ins) one after another:
/// on all cores at once they took 3.5 GB (ST-38). 0 — no limit.
pub fn heavy_budget_bytes() -> usize {
    std::env::var("EDTCONV_HEAVY_MB").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(128) * 1024 * 1024
}

/// The memory of this process for a trace line: now and the peak so far (Linux; elsewhere empty).
pub fn rss_trace() -> String {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kb = |k: &str| s.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    format!("RSS {} MB, пик {} MB", kb("VmRSS:") / 1024, kb("VmHWM:") / 1024)
}
