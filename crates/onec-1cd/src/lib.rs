//! Read-only reader of 1C:Enterprise 8 file databases (.1CD).
//!
//! Supported container formats: 8.2.14.0 (pages of 4 KiB) and 8.3.8.0 (pages of 4..64 KiB).
//! The file is opened read-only and never written. The format is described in `docs/FORMAT.md`;
//! it was learned from the open Tool_1CD project (LGPL-3.0) and checked on real bases. No code was copied.
//!
//! Layers: [`db::Db`] (pages and objects) → [`schema`] (table descriptions) → [`table::Table`]
//! (records, values, blobs) → [`config`] (stored configuration, .cf), [`names`] (1C names of tables
//! and fields), [`modules`] (code of the configuration; [`modcache`] keeps its list and methods), [`refs`] (references between records), [`check`] (integrity), [`export`] (CSV, Excel).

pub mod brace;
pub mod bsl;
pub mod format;
pub mod check;
pub mod config;
pub mod db;
pub mod dt;
pub mod eventlog;
pub mod export;
pub mod forms;
pub mod modcache;
pub mod modules;
pub mod names;
pub mod objects;
pub mod refs;
pub mod schema;
pub mod sources;
pub mod table;
pub mod value;

pub use db::{Db, Object, Version};
pub use names::NameMap;
pub use schema::{FieldDesc, FieldType, TableDesc};
pub use table::Table;
pub use value::Value;

use std::sync::atomic::{AtomicBool, Ordering};

/// Progress and cancellation for long jobs (shared between a worker thread and the window).
pub trait Progress: Sync {
    /// `done` of `total` units; the returned `false` cancels the job.
    fn step(&self, done: u64, total: u64) -> bool;
}

/// No progress, never cancels.
pub struct NoProgress;
impl Progress for NoProgress {
    fn step(&self, _: u64, _: u64) -> bool {
        true
    }
}

/// Progress kept in atomics: the window reads it every frame and sets `cancel`.
#[derive(Default)]
pub struct AtomicProgress {
    pub done: std::sync::atomic::AtomicU64,
    pub total: std::sync::atomic::AtomicU64,
    pub cancel: AtomicBool,
}
impl Progress for AtomicProgress {
    fn step(&self, done: u64, total: u64) -> bool {
        self.done.store(done, Ordering::Relaxed);
        self.total.store(total, Ordering::Relaxed);
        !self.cancel.load(Ordering::Relaxed)
    }
}
impl AtomicProgress {
    pub fn fraction(&self) -> f32 {
        let t = self.total.load(Ordering::Relaxed);
        if t == 0 {
            0.0
        } else {
            (self.done.load(Ordering::Relaxed) as f64 / t as f64) as f32
        }
    }
}

/// Error returned when a job was cancelled through [`Progress`].
#[derive(Debug)]
pub struct Cancelled;
impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("отменено")
    }
}
impl std::error::Error for Cancelled {}
