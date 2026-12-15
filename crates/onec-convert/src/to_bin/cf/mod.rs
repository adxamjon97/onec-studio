//! Configurations (.cf) and extensions (.cfe) from the Designer's XML export: a port of v8conv
//! web/v8-cf-build.js. A record starts from a learned skeleton of its kind, belonging and shape, every
//! property the XML holds is written at its cell by the learned rule.
pub mod build;
pub mod ci;
pub mod ctx;
pub mod data;
pub mod flowchart;
pub mod predef;
pub mod props;
pub mod record;
pub mod rights;
pub mod root_ext;
pub mod rules;
pub mod tree;
