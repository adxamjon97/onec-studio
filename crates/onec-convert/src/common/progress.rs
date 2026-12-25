//! Progress with time left, on stderr. In a terminal - a bar; otherwise (scripts, ext.os) - a line every 5 s.
use indicatif::{ProgressBar, ProgressDrawTarget, ProgressStyle};
use std::io::IsTerminal;
use std::time::{Duration, Instant};

pub struct Progress {
    bar: Option<ProgressBar>,
    what: String,
    total: u64,
    done: u64,
    start: Instant,
    last_line: Instant,
}

impl Progress {
    /// `what` - the command (`xml2edt`), `total` - how many items will be processed.
    pub fn new(what: &str, total: usize) -> Self {
        // indicatif draws nothing on TERM=dumb: there the lines for scripts are printed instead.
        let fancy = std::io::stderr().is_terminal()
            && std::env::var("TERM").map_or(true, |t| t != "dumb");
        let bar = fancy.then(|| {
            let b = ProgressBar::with_draw_target(Some(total as u64), ProgressDrawTarget::stderr());
            b.set_style(
                ProgressStyle::with_template(
                    "{prefix} [{bar:30}] {pos}/{len} {percent:>3}%  ~{eta} осталось  {wide_msg}",
                )
                .unwrap()
                .progress_chars("█▌░"),
            );
            b.set_prefix(what.to_string());
            b
        });
        let now = Instant::now();
        Progress {
            bar,
            what: what.into(),
            total: total as u64,
            done: 0,
            start: now,
            last_line: now,
        }
    }

    /// One item done; `item` - what it was (shown in the bar).
    pub fn step(&mut self, item: &str) {
        self.done += 1;
        if let Some(b) = &self.bar {
            b.set_message(item.to_string());
            b.inc(1);
        } else if self.last_line.elapsed() >= Duration::from_secs(5) {
            self.last_line = Instant::now();
            crate::say!("{}", self.line());
        }
    }

    /// Text for scripts: `xml2edt 52% 18340/35625 ~9 с`.
    pub fn line(&self) -> String {
        let pct = if self.total == 0 {
            100
        } else {
            self.done * 100 / self.total
        };
        let left = if self.done == 0 {
            String::from("?")
        } else {
            let per = self.start.elapsed().as_secs_f64() / self.done as f64;
            format!("{:.0}", per * (self.total.saturating_sub(self.done)) as f64)
        };
        format!(
            "{} {pct}% {}/{} ~{left} с",
            self.what, self.done, self.total
        )
    }

    pub fn finish(&self) {
        if let Some(b) = &self.bar {
            b.finish_and_clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Progress;

    #[test]
    fn line_counts() {
        let mut p = Progress::new("t", 4);
        assert!(p.line().starts_with("t 0% 0/4 ~? с"));
        p.step("a");
        p.step("b");
        assert!(p.line().starts_with("t 50% 2/4 ~"), "{}", p.line());
    }
}
