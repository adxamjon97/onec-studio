//! onec-check: BSL code checks for 1C configuration dumps (ADR 0004).
//! The engine is BSL Language Server, run as a separate process (LGPL-3.0, not linked).

pub mod bslls;
mod model;

pub use model::*;
