//! What the window remembers: theme («Mavzu»), the open section, the base list file, how 1C is started.
//! One JSON file in the Studio's folder:
//!
//! * `STUDIO_CONFIG` (a folder) — tests and screenshots, so the real settings stay as they are;
//! * portable mode — `1studio.portable` or a `data` folder next to the program: `<program>/data/1studio`;
//! * otherwise the system's config folder: `~/.config/1studio`, `%APPDATA%\1studio`.
//!
//! Releases keep the data folder of 1C_Loader (`onec_releases::store`), the Reader its own `settings.txt`
//! (in `<folder>/reader`): one folder for everything is phase 3 (ST-8).

use onec_reader_ui::i18n::tr;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE: &str = "settings.json";
pub const PORTABLE_MARKER: &str = "1studio.portable";
/// The names before 0.17.0 (1C Studio): the marker and the folder, still found and carried over.
pub const OLD_PORTABLE_MARKER: &str = "1C_Studio.portable";
pub const OLD_DIR_NAME: &str = "1C_Studio";
pub const DIR_NAME: &str = "1studio";

/// The sections of the window, in the order of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    #[default]
    Bases,
    Releases,
    Convert,
    Reader,
    Editor,
    Check,
    Guide,
    Settings,
}

impl Section {
    /// In the order of the menu; Settings is the last one, at the bottom of the menu.
    pub const ALL: [Section; 8] = [
        Section::Bases,
        Section::Releases,
        Section::Convert,
        Section::Reader,
        Section::Editor,
        Section::Check,
        Section::Guide,
        Section::Settings,
    ];

    /// The label of the menu, in the language of the window.
    pub fn label(self) -> &'static str {
        match self {
            Section::Bases => tr("Базы"),
            Section::Releases => tr("Загрузка"),
            Section::Convert => tr("Конвертация"),
            Section::Reader => tr("Чтение базы"),
            Section::Editor => tr("Редактор"),
            Section::Check => tr("Проверка кода"),
            Section::Guide => tr("Руководство"),
            Section::Settings => tr("Настройки"),
        }
    }

    /// What the section does, for the hint of the menu and the title of the page.
    pub fn about(self) -> &'static str {
        match self {
            Section::Bases => tr("Список баз 1С, запуск 1С:Предприятия, Конфигуратора и EDT, новая база"),
            Section::Releases => tr("Релизы 1С с releases.1c.ru: версии, файлы, загрузка, установка шаблонов"),
            Section::Convert => tr("cf/cfe/epf ↔ XML ↔ проект EDT без платформы 1С"),
            Section::Reader => tr("Файловая база .1CD, cf, cfe, epf или проект EDT без 1С — только чтение"),
            Section::Editor => tr("Рабочая область как в EDT: проекты, правка модулей, сборка .cf/.cfe/.epf/.erf без 1С"),
            Section::Check => tr("Проверка кода BSL без Java: замечания по правилам BSL LS"),
            Section::Guide => tr("Как пользоваться каждой частью программы"),
            Section::Settings => tr("Все настройки: язык, оформление, пути, запуск 1С, редактор кода, вход"),
        }
    }

    /// The word of the command line (`--section bases`).
    pub fn id(self) -> &'static str {
        match self {
            Section::Bases => "bases",
            Section::Releases => "releases",
            Section::Convert => "convert",
            Section::Reader => "reader",
            Section::Editor => "editor",
            Section::Check => "check",
            Section::Guide => "guide",
            Section::Settings => "settings",
        }
    }

    pub fn by_id(id: &str) -> Option<Section> {
        Section::ALL.into_iter().find(|s| s.id() == id)
    }
}

/// How the window starts 1C:Enterprise (the launcher's defaults: Taxi in kiosk mode, dark look).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Launch {
    /// `dark`, `light` or `original` (libv8dark; `original`: 1C as it is).
    pub look: String,
    /// `/iTaxi /MainWindowMode Kiosk` for 1C:Enterprise.
    pub kiosk: bool,
    /// User name for `/N` (empty: 1C asks or uses OS authentication). Passwords are never kept.
    pub user: String,
    /// Linux: give 1C the libraries built into the window that the system lacks (libwoff2dec.so.1.0.2 …).
    #[serde(default = "yes")]
    pub bundled_libs: bool,
}

fn yes() -> bool {
    true
}

impl Default for Launch {
    fn default() -> Self {
        Launch { look: "dark".into(), kiosk: true, user: String::new(), bundled_libs: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// `ui_kit::Theme` as text (`liquid_glass:dark:minimal`).
    pub theme: String,
    pub section: Section,
    /// The base list; empty: 1C's own `ibases.v8i` (or `ONEC_IBASES`).
    pub ibases: String,
    /// Extra folders with 1C platforms (the standard ones are always searched).
    pub platform_roots: Vec<String>,
    pub launch: Launch,
    /// The last folders of the conversion and the check.
    pub convert_src: String,
    pub convert_dst: String,
    pub check_path: String,
    /// «Редактор»: the workspace folder (empty: ~/1c-workspace).
    pub editor_workspace: String,
    /// Bases folded in the list (by folder name).
    pub folded: Vec<String>,
    /// The platform a base is started with when chosen in the window (base name → version); others: by mask.
    pub base_platform: std::collections::BTreeMap<String, String>,
    /// studio: the 1C:EDT workspace opened for a base (base name → folder).
    pub base_workspace: std::collections::BTreeMap<String, String>,
    /// The language of the window: `ru` (default), `en`, `uz`.
    pub lang: String,
    /// The menu folded to its icons.
    pub nav_folded: bool,
    /// The frame and title of the window from the system; false: our own (drag strip, buttons, edges, round corners).
    pub system_frame: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            theme: "liquid_glass:dark:minimal".into(),
            section: Section::Bases,
            ibases: String::new(),
            platform_roots: vec![],
            launch: Launch::default(),
            convert_src: String::new(),
            convert_dst: String::new(),
            check_path: String::new(),
            editor_workspace: String::new(),
            folded: vec![],
            base_platform: Default::default(),
            base_workspace: Default::default(),
            lang: "ru".into(),
            nav_folded: false,
            system_frame: false,
        }
    }
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

/// Portable mode: the marker or a `data` folder next to the program.
pub fn portable_in(exe_dir: &Path) -> bool {
    exe_dir.join(PORTABLE_MARKER).is_file() || exe_dir.join(OLD_PORTABLE_MARKER).is_file() || exe_dir.join("data").is_dir()
}

pub fn portable() -> bool {
    exe_dir().is_some_and(|d| portable_in(&d))
}

/// The folder of the Studio's own files (see the module).
pub fn dir() -> PathBuf {
    if let Some(d) = std::env::var_os("STUDIO_CONFIG").filter(|d| !d.is_empty()) {
        return PathBuf::from(d);
    }
    let base = match exe_dir().filter(|d| portable_in(d)) {
        Some(d) => d.join("data"),
        None => dirs::config_dir().unwrap_or_else(std::env::temp_dir),
    };
    let dir = base.join(DIR_NAME);
    static MOVED: std::sync::Once = std::sync::Once::new();
    MOVED.call_once(|| {
        if let Err(e) = carry_over(&base.join(OLD_DIR_NAME), &dir) {
            eprintln!("1studio: settings of 1C Studio were not carried over: {e}");
        }
    });
    dir
}

/// 0.17.0 renamed 1C Studio to 1Studio: the first start copies the old folder (`1C_Studio`) to the new one
/// (`1studio`) when only the old one exists. The old folder stays as it was, as a backup. True when copied.
pub fn carry_over(old: &Path, new: &Path) -> std::io::Result<bool> {
    if new.exists() || !old.is_dir() {
        return Ok(false);
    }
    fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            let t = to.join(e.file_name());
            if e.file_type()?.is_dir() {
                copy(&e.path(), &t)?;
            } else {
                std::fs::copy(e.path(), &t)?;
            }
        }
        Ok(())
    }
    // into a side folder first, then renamed: a stopped copy never looks like finished settings
    let part = new.with_extension("part");
    let _ = std::fs::remove_dir_all(&part);
    copy(old, &part)?;
    std::fs::rename(&part, new)?;
    Ok(true)
}

impl Config {
    pub fn load_from(dir: &Path) -> Config {
        std::fs::read_to_string(dir.join(FILE))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// Written whole through a temporary file, so a crash never leaves half a file.
    pub fn save_to(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{FILE}.tmp"));
        std::fs::write(&tmp, serde_json::to_string_pretty(self).unwrap_or_default())?;
        std::fs::rename(tmp, dir.join(FILE))
    }

    /// The base list file in use: the setting, else `ONEC_IBASES`, else 1C's own.
    pub fn ibases_path(&self) -> PathBuf {
        if !self.ibases.trim().is_empty() {
            return PathBuf::from(self.ibases.trim());
        }
        std::env::var_os("ONEC_IBASES")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(onec_core::default_ibases)
    }

    /// Where platforms are searched: the standard folders, then the added ones.
    pub fn platform_roots(&self) -> Vec<PathBuf> {
        let mut roots = onec_core::default_roots();
        roots.extend(self.platform_roots.iter().filter(|r| !r.trim().is_empty()).map(PathBuf::from));
        roots
    }
}

/// Turns portable mode on next to the program `exe_dir`: the marker and `data/1studio` with these settings.
pub fn make_portable(exe_dir: &Path, cfg: &Config) -> std::io::Result<PathBuf> {
    let dir = exe_dir.join("data").join("1studio");
    std::fs::write(exe_dir.join(PORTABLE_MARKER), "1studio: настройки — в папке data рядом с программой\n")?;
    cfg.save_to(&dir)?;
    Ok(dir)
}

/// Turns portable mode off: removes the marker (the `data` folder stays; while it exists the mode stays on).
pub fn leave_portable(exe_dir: &Path) -> std::io::Result<()> {
    for m in [exe_dir.join(PORTABLE_MARKER), exe_dir.join(OLD_PORTABLE_MARKER)] {
        if m.is_file() {
            std::fs::remove_file(m)?;
        }
    }
    Ok(())
}

pub fn exe_folder() -> Option<PathBuf> {
    exe_dir()
}
