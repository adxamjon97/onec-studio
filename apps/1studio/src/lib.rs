//! 1studio: one window for 1C — bases (former 1C_Launcher), releases (1C_Loader), conversion
//! (1C_Converter), reading .1CD (1C_Reader) and code checks — on egui with the UI catalog's styles.
//!
//! Logic without the window (tested): [`config`], [`bases`], [`proc`], [`report`], [`task`], [`cli`].
//! The window: [`app`] and one `sec_*` module per section.

pub mod app;
pub mod bases;
pub mod workspace;
pub mod formedit;
pub mod formxml;
pub mod git;
pub mod querybuild;
pub mod synhelp;
pub mod complete;
pub mod typing;
pub mod config;
pub mod proc;
pub mod report;
pub mod task;
pub mod sec_bases;
pub mod sec_check;
pub mod sec_convert;
pub mod sec_editor;
pub mod sec_guide;
pub mod sec_load;
pub mod sec_objects;
pub mod sec_releases;
pub mod sec_settings;
mod widgets;

/// The words that make `1studio` behave as `1studio-cli` (no window).
pub const CLI_WORDS: [&str; 11] = ["base", "release", "convert", "check", "read", "mcp", "help", "-h", "--help", "-V", "--version"];

/// `1studio <command> …` runs the command line instead of the window.
pub fn is_cli(first: Option<&str>) -> bool {
    first.is_some_and(|w| CLI_WORDS.contains(&w))
}
