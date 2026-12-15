//! Managed form exporter: Form.bin brace tree → Form.xml (port of v8-form-export.js, external files).
#![allow(dead_code)]
pub mod body;
pub mod commands;
pub mod core;
pub mod checkq;
pub mod ctx;
pub mod datapath;
pub mod listproj;
pub mod listset;
pub mod element;
pub mod props;
pub mod qstd;
pub mod query;
pub mod sdbl;
pub mod style;

pub use body::{form_xml, FormXml};
