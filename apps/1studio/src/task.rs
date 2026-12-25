//! Work in a background thread (the site, downloads, installing, reading a base): progress, a line about what is
//! being done now, and cancel. The window polls it every frame and never waits for it.

use onec_reader_ui::i18n::tr;
use onec_1cd::AtomicProgress;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// What the work can tell the window while it runs.
#[derive(Clone, Default)]
pub struct Report {
    pub progress: Arc<AtomicProgress>,
    note: Arc<Mutex<String>>,
}

impl Report {
    pub fn note(&self, text: impl Into<String>) {
        *self.note.lock().unwrap() = text.into();
    }

    pub fn step(&self, done: u64, total: u64) {
        self.progress.done.store(done, Ordering::Relaxed);
        self.progress.total.store(total, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.progress.cancel.load(Ordering::Relaxed)
    }

    pub fn cancel_flag(&self) -> &std::sync::atomic::AtomicBool {
        &self.progress.cancel
    }
}

pub struct Task<T> {
    pub title: String,
    pub report: Report,
    rx: mpsc::Receiver<Result<T, String>>,
    repaint: Box<dyn Fn() + Send>,
}

impl<T: Send + 'static> Task<T> {
    pub fn spawn(
        title: &str,
        repaint: impl Fn() + Send + Sync + Clone + 'static,
        f: impl FnOnce(&Report) -> Result<T, String> + Send + 'static,
    ) -> Task<T> {
        let report = Report::default();
        let (tx, rx) = mpsc::channel();
        let (r, rp) = (report.clone(), repaint.clone());
        std::thread::spawn(move || {
            let out = f(&r);
            let _ = tx.send(out);
            rp();
        });
        Task { title: title.into(), report, rx, repaint: Box::new(repaint) }
    }

    /// The result, once; while the work runs the window is repainted a few times a second (for the progress).
    pub fn poll(&mut self) -> Option<Result<T, String>> {
        match self.rx.try_recv() {
            Ok(r) => Some(r),
            Err(mpsc::TryRecvError::Empty) => {
                (self.repaint)();
                None
            }
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(tr("работа прервана").into())),
        }
    }
}

impl<T> Task<T> {
    pub fn cancel(&self) {
        self.report.progress.cancel.store(true, Ordering::Relaxed);
    }

    pub fn fraction(&self) -> f32 {
        self.report.progress.fraction()
    }

    pub fn note(&self) -> String {
        self.report.note.lock().unwrap().clone()
    }
}

/// A dropped task is asked to stop.
impl<T> Drop for Task<T> {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// A repaint a little later (for a progress bar that moves on its own).
pub fn repainter(ctx: &eframe::egui::Context) -> impl Fn() + Send + Sync + Clone + 'static {
    let ctx = ctx.clone();
    move || ctx.request_repaint_after(Duration::from_millis(120))
}
