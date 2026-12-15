//! 1C_Loader core: everything except the window and the command line.
//!
//! * [`site`]   — HTTP session with releases.1c.ru: login, catalog pages, downloads, throttling.
//! * [`parse`]  — HTML of the catalog pages into [`model`] values (by link patterns, not layout).
//! * [`store`]  — JSON files: settings, catalog cache, download registry.
//! * [`secret`] — the password: OS keyring, else an encrypted auth.json (never in settings).
//! * [`local`]  — what is already on this computer: platforms, EDT, configuration templates, downloads.
//! * [`efd`]    — 1C template packages (`1cv8.efd`), read without setup.exe.
//! * [`install`] — «Установить»: a configuration release into the templates folder (tmplts).
//! * [`library`] — storage folders for releases (like Steam libraries), moving releases between them.
//! * [`workspace`] — Рабочие области: the 1C base list (ibases.v8i), EDT workspaces, 1C folders.

/// `ONEC_LOADER_<name>`, else the old `ONEC_GET_<name>` (from before the rename to 1C_Loader).
pub fn env(name: &str) -> Option<String> {
    [format!("ONEC_LOADER_{name}"), format!("ONEC_GET_{name}")].iter().find_map(|k| std::env::var(k).ok())
}

pub mod app;
pub mod efd;
pub mod install;
pub mod library;
pub mod local;
pub mod model;
pub mod parse;
pub mod secret;
pub mod site;
pub mod store;
pub mod version;
pub mod workspace;

pub use model::*;
pub use site::{Progress, Site, SiteError};
pub use app::App;
pub use store::Store;
