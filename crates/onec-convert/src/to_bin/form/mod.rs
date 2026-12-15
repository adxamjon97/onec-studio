//! A managed form's content stream (port of v8conv web/v8-form-build.js), in progress.
//!
//! Ported: learned data, cells, rules (skeleton, applyRule, to85 for 8.3), events.
//! Next: items (buildItem, buildCompanion), attributes, commands, data paths, dynamic lists.
pub mod build;
pub mod cells;
pub mod ctx;
pub mod data;
pub mod datapath;
pub mod events;
pub mod items;
pub mod lists;
pub mod props;
pub mod rules;
