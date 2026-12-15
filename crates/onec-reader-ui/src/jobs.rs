//! Work in a background thread with progress and cancel; the window polls the result every frame.
use eframe::egui;
use onec_1cd::AtomicProgress;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

pub struct Job<T> {
    pub title: String,
    pub progress: Arc<AtomicProgress>,
    rx: mpsc::Receiver<anyhow::Result<T>>,
    ctx: egui::Context,
}

impl<T: Send + 'static> Job<T> {
    pub fn spawn(
        ctx: &egui::Context,
        title: &str,
        f: impl FnOnce(&AtomicProgress) -> anyhow::Result<T> + Send + 'static,
    ) -> Job<T> {
        let progress = Arc::new(AtomicProgress::default());
        let (tx, rx) = mpsc::channel();
        let (p, c) = (progress.clone(), ctx.clone());
        // READER_TRACE=1: how long every job took and how many frames were painted meanwhile (stderr).
        let trace = std::env::var_os("READER_TRACE")
            .map(|_| (title.to_string(), ctx.cumulative_frame_nr()));
        std::thread::spawn(move || {
            let t = std::time::Instant::now();
            let r = f(&p);
            if let Some((name, frame)) = trace {
                eprintln!(
                    "{name}: {:.2} с, кадров: {}",
                    t.elapsed().as_secs_f64(),
                    c.cumulative_frame_nr() - frame
                );
            }
            let _ = tx.send(r);
            c.request_repaint();
        });
        Job {
            title: title.to_string(),
            progress,
            rx,
            ctx: ctx.clone(),
        }
    }

    /// The result, once; keeps the window repainting while the job runs (for the progress bar).
    pub fn poll(&mut self) -> Option<anyhow::Result<T>> {
        match self.rx.try_recv() {
            Ok(r) => Some(r),
            Err(mpsc::TryRecvError::Empty) => {
                self.ctx.request_repaint_after(Duration::from_millis(150));
                None
            }
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(anyhow::anyhow!("задача прервана"))),
        }
    }

    pub fn cancel(&self) {
        self.progress.cancel.store(true, Ordering::Relaxed);
    }
}

/// A job that is dropped (replaced by another, or its table closed) stops its work.
impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.progress.cancel.store(true, Ordering::Relaxed);
    }
}

/// The job stopped because it was asked to (`cancel`), not because something failed.
pub fn cancelled(e: &anyhow::Error) -> bool {
    e.downcast_ref::<onec_1cd::Cancelled>().is_some()
}
