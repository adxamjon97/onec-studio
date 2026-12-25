//! What the window remembers: theme («Mavzu»), the open section, the base list file, how 1C is started.
//! One JSON file (`settings.json`) in 1Studio's folder, [`onec_core::paths`]: `STUDIO_CONFIG`, portable mode
//! (`<program>/data/1studio`), else `~/.config/1studio`, `%APPDATA%\1studio`, `~/Library/Application Support/1studio`.
//! The other parts keep their files in the same folder: `reader/`, `data/releases/`, `data/convert/`, `cache/`.

use onec_reader_ui::i18n::tr;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE: &str = "settings.json";
pub use onec_core::paths::{DIR_NAME, OLD_DIR_NAME, PORTABLE_MARKER};
/// The marker before 0.17.0 (1C Studio), still turns portable mode on.
pub const OLD_PORTABLE_MARKER: &str = onec_core::paths::OLD_PORTABLE_MARKERS[0];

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
    onec_core::paths::exe_dir()
}

/// Portable mode: a marker or a `data` folder next to the program.
pub fn portable_in(exe_dir: &Path) -> bool {
    onec_core::paths::portable_in(exe_dir)
}

pub fn portable() -> bool {
    onec_core::paths::portable()
}

/// The folder of 1Studio's own files (see the module); the first call carries the old apps' files over.
pub fn dir() -> PathBuf {
    onec_core::paths::root()
}

/// Copies the folder `old` to `new` when only the old one exists (once, through `<new>.part`); the old folder
/// stays as it was, as a backup. True when copied. See [`onec_core::paths::carry_over`].
pub fn carry_over(old: &Path, new: &Path) -> std::io::Result<bool> {
    onec_core::paths::carry_over(old, new, None)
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
    let dir = onec_core::paths::portable_root(exe_dir);
    std::fs::write(exe_dir.join(PORTABLE_MARKER), "1studio: настройки — в папке data рядом с программой\n")?;
    cfg.save_to(&dir)?;
    Ok(dir)
}

/// Turns portable mode off: removes the marker (the `data` folder stays; while it exists the mode stays on).
pub fn leave_portable(exe_dir: &Path) -> std::io::Result<()> {
    let old = onec_core::paths::OLD_PORTABLE_MARKERS.map(|m| exe_dir.join(m));
    for m in std::iter::once(exe_dir.join(PORTABLE_MARKER)).chain(old) {
        if m.is_file() {
            std::fs::remove_file(m)?;
        }
    }
    Ok(())
}

pub fn exe_folder() -> Option<PathBuf> {
    exe_dir()
}
