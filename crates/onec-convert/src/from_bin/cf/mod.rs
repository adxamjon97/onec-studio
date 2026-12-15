//! A configuration or an extension (.cf/.cfe) as the Designer's XML export, read from the file itself:
//! no platform. Ported from v8conv (MIT, web/v8-cf-export.js): the rules of where each property lives
//! are data (data/cf-rules.json.gz, data/cf-export-rules.json.gz), this code walks the records.
#![allow(dead_code)]
pub mod conv;
pub mod ctx;
pub mod element;
pub mod extra;
pub mod form;
pub mod flowchart;
mod predef;
pub mod prop;
pub mod rec;
pub mod rights;
pub mod root;
pub mod rules;
pub mod unpack;
pub mod wsdl;
