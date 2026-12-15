//! One module for 1C bases and platforms, shared by every part of 1C_Studio:
//!
//! * [`ibases`](parse_ibases) — the user's infobase list (`ibases.v8i`): read, create, update, add, remove;
//! * platforms — installed 1C versions and their programs; [`edt`](find_edts) — installed 1C:EDT;
//! * EDT workspaces — EDT's recent list plus added folders; 1C folders and text files;
//! * launch — the command line and environment that start 1C (window modes);
//! * info — facts about a file base and a configuration export.
//!
//! Merged from 1C_Launcher's onec-core and the duplicate parts of 1C_Loader's onec-loader-core
//! (workspace.rs, local.rs) and 1C_Launcher's onec-runner (EDT discovery): see docs/ORIGINS.md.

pub mod diagnose;
pub mod runtime;
mod edt;
mod folders;
mod ibases;
mod info;
mod launch;
mod platform;
pub mod version;
mod workspaces;

pub use edt::{Edt, default_edt_roots, edt_version, find_edts, newest_edt_program};
pub use folders::{
    Folder, cestart_cfg, default_templates, onec_folders, read_1c_text, templates_from_cfg,
};
pub use ibases::{
    BaseEdit, Infobase, ListedBase, Location, add_infobase, connect_string, default_ibases, edit_infobase,
    infobases, parse_ibases, remove_infobase, save_infobase,
};
pub use info::{
    ConfigSummary, FileFacts, cache_dir, config_summary, file_facts, ibcmd, inspect_file_base,
};
pub use launch::{
    Mode, NO_RUNTIME_LIBS, WINDOW_MODES, build_command, command, create_file_infobase, gl_env, spawn, spawn_logged,
    taxi_kiosk, window_mode, with_window_mode,
};
pub use platform::{Platform, Version, default_roots, exe_name, find_platforms, pick_platform};
pub use workspaces::{EdtWorkspace, describe as describe_workspace, eclipse_home, edt_workspaces, norm as norm_path, recent_workspaces};

/// Errors are messages for the person: what is wrong and with which value.
pub type Result<T> = std::result::Result<T, String>;
