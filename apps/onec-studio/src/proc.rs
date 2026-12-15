//! Long work that runs a command of the Studio itself (`1C_Studio convert …`, `1C_Studio check …`) in a child
//! process, as the Qt window of 1C_Converter did: its lines come in as they are printed, the window never waits,
//! and «Остановить» kills the process. Also the percent of the progress lines the converter prints.

use onec_reader_ui::i18n::trf;
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// One line of the output; `err`: it came from stderr.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub err: bool,
}

#[derive(Default)]
struct Shared {
    lines: Vec<Line>,
    /// Exit code once the process ended (-1: killed or did not start).
    code: Option<i32>,
    child: Option<Child>,
    error: Option<String>,
}

/// A running (or finished) child process. Cheap to poll every frame.
pub struct ChildJob {
    pub title: String,
    pub args: Vec<String>,
    pub started: Instant,
    shared: Arc<Mutex<Shared>>,
    /// The end time, once seen.
    pub ended: Option<Duration>,
    /// The end was handled (toast, report). Not `ended`: `running()` sets that in passing, and a job that
    /// ended between two looks of the section was never handled (a fast check showed nothing).
    pub handled: bool,
}

impl ChildJob {
    /// Runs `exe` (`None`: this program) with `args`; `repaint` is called when something new arrives.
    pub fn spawn(title: &str, exe: Option<PathBuf>, args: Vec<String>, repaint: impl Fn() + Send + Sync + 'static) -> ChildJob {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let repaint = Arc::new(repaint);
        let exe = exe.map(Ok).unwrap_or_else(std::env::current_exe);
        let spawned = exe.map_err(|e| e.to_string()).and_then(|exe| {
            Command::new(&exe)
                .args(&args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                // the converter prints a progress line every 5 s when not in a terminal
                .env("TERM", "dumb")
                .spawn()
                .map_err(|e| format!("{}: {e}", exe.display()))
        });
        match spawned {
            Err(e) => {
                let mut s = shared.lock().unwrap();
                s.error = Some(e);
                s.code = Some(-1);
            }
            Ok(mut child) => {
                let mut readers = vec![];
                let streams: [(Option<Box<dyn Read + Send>>, bool); 2] = [
                    (child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>), false),
                    (child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>), true),
                ];
                for (stream, err) in streams {
                    let Some(stream) = stream else { continue };
                    let (sh, rp) = (shared.clone(), repaint.clone());
                    readers.push(std::thread::spawn(move || {
                        for text in BufReader::new(stream).lines().map_while(Result::ok) {
                            sh.lock().unwrap().lines.push(Line { text, err });
                            rp();
                        }
                    }));
                }
                shared.lock().unwrap().child = Some(child);
                let (sh, rp) = (shared.clone(), repaint.clone());
                std::thread::spawn(move || {
                    let code = loop {
                        let status = {
                            let mut s = sh.lock().unwrap();
                            match s.child.as_mut().map(Child::try_wait) {
                                Some(Ok(Some(st))) => Some(st.code().unwrap_or(-1)),
                                Some(Ok(None)) => None,
                                _ => Some(-1),
                            }
                        };
                        if let Some(c) = status {
                            break c;
                        }
                        std::thread::sleep(Duration::from_millis(80));
                    };
                    for r in readers {
                        let _ = r.join();
                    }
                    let mut s = sh.lock().unwrap();
                    s.child = None;
                    s.code = Some(code);
                    drop(s);
                    rp();
                });
            }
        }
        ChildJob { title: title.into(), args, started: Instant::now(), shared, ended: None, handled: false }
    }

    /// The exit code once the process ended.
    pub fn code(&mut self) -> Option<i32> {
        let code = self.shared.lock().unwrap().code;
        if code.is_some() && self.ended.is_none() {
            self.ended = Some(self.started.elapsed());
        }
        code
    }

    /// The exit code the first time it is asked once the process ended; then `None`.
    pub fn end_once(&mut self) -> Option<i32> {
        if self.handled {
            return None;
        }
        let c = self.code()?;
        self.handled = true;
        Some(c)
    }

    pub fn running(&mut self) -> bool {
        self.code().is_none()
    }

    /// Lines from `from` on (the window keeps how many it has shown).
    pub fn lines_from(&self, from: usize) -> Vec<Line> {
        let s = self.shared.lock().unwrap();
        s.lines.get(from..).map(<[Line]>::to_vec).unwrap_or_default()
    }

    pub fn line_count(&self) -> usize {
        self.shared.lock().unwrap().lines.len()
    }

    /// Why it did not start.
    pub fn error(&self) -> Option<String> {
        self.shared.lock().unwrap().error.clone()
    }

    /// The last percent a progress line gave (0..1).
    pub fn fraction(&self) -> Option<f32> {
        let s = self.shared.lock().unwrap();
        s.lines.iter().rev().take(40).find_map(|l| percent(&l.text))
    }

    pub fn cancel(&self) {
        if let Some(c) = self.shared.lock().unwrap().child.as_mut() {
            let _ = c.kill();
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.ended.unwrap_or_else(|| self.started.elapsed())
    }
}

/// A dropped job stops its process.
impl Drop for ChildJob {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// The percent of a progress line of the converter (`xml2edt 52% 18340/35625 ~9 с`), as 0..1.
pub fn percent(line: &str) -> Option<f32> {
    line.split_whitespace().find_map(|w| {
        let n = w.strip_suffix('%')?;
        let v: f32 = n.parse().ok()?;
        (0.0..=100.0).contains(&v).then_some(v / 100.0)
    })
}

/// `12.3 с` / `2 мин 05 с`.
pub fn duration_text(d: Duration) -> String {
    let s = d.as_secs_f64();
    if s < 60.0 { trf("{} с", &[&format!("{s:.1}")]) } else { trf("{} мин {} с", &[&((s / 60.0) as u64), &format!("{:02}", (s as u64) % 60)]) }
}
