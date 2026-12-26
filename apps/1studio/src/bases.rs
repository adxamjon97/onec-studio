//! The section «Bazalar» without the window: the list grouped by folders and filtered, the platform each base
//! opens with, the command that starts 1C, and the form of a new base. Everything here is tested.

use onec_reader_ui::i18n::{tr, trf};
use crate::config::Launch;
use onec_core::{Infobase, Mode, Platform, build_command, connect_string, pick_platform, taxi_kiosk};

/// A folder of the list and the bases in it (indexes into the list), in the order of the file.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// As in the file: `/`, `/Бухгалтерия`, `/Склад/Тест`.
    pub folder: String,
    pub bases: Vec<usize>,
}

impl Group {
    /// The name to show: the folder without the leading `/`; the root has none.
    pub fn title(&self) -> &str {
        self.folder.trim_matches('/')
    }
}

/// Every word of `query` is found in the name, the folder or the location (case does not matter).
pub fn matches(ib: &Infobase, query: &str) -> bool {
    let hay = format!("{}\n{}\n{}", ib.name, ib.folder, ib.location()).to_lowercase();
    query.to_lowercase().split_whitespace().all(|w| hay.contains(w))
}

/// The bases that match, by folder: the root first, then the folders in the order they first appear.
pub fn groups(bases: &[Infobase], query: &str) -> Vec<Group> {
    let mut out: Vec<Group> = vec![];
    for (i, b) in bases.iter().enumerate().filter(|(_, b)| matches(b, query)) {
        let folder = if b.folder.trim_matches('/').is_empty() { "/".to_string() } else { b.folder.clone() };
        match out.iter_mut().find(|g| g.folder == folder) {
            Some(g) => g.bases.push(i),
            None => out.push(Group { folder, bases: vec![i] }),
        }
    }
    out.sort_by_key(|g| g.folder != "/"); // stable: the root first, the rest as they came
    out
}

/// The text next to a base: the platform it opens with, or why it does not open.
pub fn platform_label(platforms: &[Platform], mask: &str) -> String {
    match pick_platform(platforms, mask) {
        Some(p) => p.version_text(),
        None if mask.is_empty() => tr("платформа не найдена").into(),
        None => trf("нет платформы {}", &[&mask]),
    }
}

/// The platform `ib` starts with: the one chosen for it in the window (`chosen`: base name → version), else by
/// its mask.
pub fn platform_for<'a>(platforms: &'a [Platform], chosen: &std::collections::BTreeMap<String, String>, ib: &Infobase) -> Option<&'a Platform> {
    if let Some(v) = chosen.get(&ib.name)
        && let Some(p) = platforms.iter().find(|p| &p.version_text() == v) {
            return Some(p);
        }
    pick_platform(platforms, &ib.version)
}

/// What a row of the list shows besides the name: the platform (or why there is none), whether it is found,
/// whether the folder of a file base is there.
#[derive(Clone, Debug, PartialEq)]
pub struct RowFacts {
    pub platform: String,
    pub ok: bool,
    pub exists: bool,
}

/// The facts of every row of the list, in its order. They look at the disk (the client of each platform, the
/// folder of each file base: on a network share a look can take long), so the window works them out once per
/// reading of the list, not in every frame.
pub fn row_facts(list: &[Infobase], platforms: &[Platform], chosen: &std::collections::BTreeMap<String, String>) -> Vec<RowFacts> {
    list.iter()
        .map(|b| {
            let p = platform_for(platforms, chosen, b);
            RowFacts {
                platform: p.map_or_else(|| platform_label(platforms, &b.version), Platform::version_text),
                ok: p.is_some(),
                exists: b.exists(),
            }
        })
        .collect()
}

/// The command that starts `ib`: the launcher's defaults (Taxi in kiosk mode for 1C:Enterprise when `kiosk`).
pub fn command(platform: &Platform, ib: &Infobase, mode: Mode, launch: &Launch) -> Result<Vec<String>, String> {
    let mut ib = ib.clone();
    if mode == Mode::Enterprise && launch.kiosk {
        ib.params = taxi_kiosk(&ib.params);
    }
    build_command(platform, &ib, mode, launch.user.trim())
}

/// studio: how a base is started from its card, as the buttons of the 1C launcher: 1C:Enterprise (the client
/// of the base), the thin client, the Designer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    Enterprise,
    Thin,
    Designer,
}

/// The command for a button: the thin client is `1cv8c` of the platform (an error when it is not installed).
pub fn start_command(platform: &Platform, ib: &Infobase, start: Start, launch: &Launch) -> Result<Vec<String>, String> {
    match start {
        Start::Enterprise => command(platform, ib, Mode::Enterprise, launch),
        Start::Designer => command(platform, ib, Mode::Designer, launch),
        Start::Thin => {
            let thin = platform.program("1cv8c").ok_or_else(|| trf("в платформе {} нет тонкого клиента (1cv8c)", &[&platform.version_text()]))?;
            let mut ib = ib.clone();
            ib.app = "ThinClient".into();
            let mut cmd = command(platform, &ib, Mode::Enterprise, launch)?;
            cmd[0] = thin.display().to_string();
            Ok(cmd)
        }
    }
}

/// studio: 1C:EDT with the workspace of a base: `1cedt -data <folder>`.
pub fn edt_command(edt: &std::path::Path, workspace: &str) -> Result<Vec<String>, String> {
    let ws = workspace.trim();
    if ws.is_empty() {
        return Err(tr("не выбрана рабочая область EDT").into());
    }
    Ok(vec![edt.display().to_string(), "-data".into(), onec_core::norm_path(ws)])
}

/// The environment for the look of 1C (libv8dark on Linux; nothing elsewhere or for `original`).
pub fn look_env(launch: &Launch) -> Vec<(String, String)> {
    let look = launch.look.parse().unwrap_or(onec_core::Look::Dark);
    let mut env = onec_core::look_env(look, look != onec_core::Look::Original, 100, false, None);
    if !launch.bundled_libs {
        env.push((onec_core::NO_RUNTIME_LIBS.to_string(), "1".into()));
    }
    env
}

/// What kind of base the form adds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    File,
    Server,
    Web,
}

/// The form «Новая база»: an existing base added to the list, or a new empty file base created first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewBase {
    pub name: String,
    pub folder: String,
    pub kind: Kind,
    /// Folder of a file base.
    pub path: String,
    pub server: String,
    pub reference: String,
    pub url: String,
    /// Platform mask, e.g. `8.3`; empty: any.
    pub version: String,
    /// Create an empty file base in `path` (`1cv8 CREATEINFOBASE`) before adding it.
    pub create: bool,
}

impl NewBase {
    /// The `Connect=` value, or what is wrong with the form. `names`: the bases already in the list.
    pub fn connect(&self, names: &[&str]) -> Result<String, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(tr("укажите имя базы").into());
        }
        if names.iter().any(|n| n.to_lowercase() == name.to_lowercase()) {
            return Err(trf("база «{}» уже есть в списке", &[&name]));
        }
        match self.kind {
            Kind::File => {
                if self.path.trim().is_empty() {
                    return Err(tr("укажите каталог базы").into());
                }
                let dir = std::path::Path::new(self.path.trim());
                if self.create {
                    if dir.join("1Cv8.1CD").exists() {
                        return Err(tr("в каталоге уже есть база (1Cv8.1CD): снимите «создать пустую»").into());
                    }
                } else if !dir.join("1Cv8.1CD").is_file() {
                    return Err(tr("в каталоге нет базы (1Cv8.1CD): выберите другой или отметьте «создать пустую»").into());
                }
                connect_string(&self.path, "", "")
            }
            Kind::Server => {
                if self.server.trim().is_empty() || self.reference.trim().is_empty() {
                    return Err(tr("укажите сервер и имя базы на сервере").into());
                }
                connect_string("", &self.server, &self.reference)
            }
            Kind::Web => {
                let url = self.url.trim();
                if !(url.starts_with("http://") || url.starts_with("https://")) {
                    return Err(tr("адрес веб-базы начинается с http:// или https://").into());
                }
                if url.contains('"') {
                    return Err(tr("кавычка в адресе недопустима").into());
                }
                Ok(format!(r#"ws="{url}";"#))
            }
        }
    }

    /// The folder as the list writes it: `/Склад` (empty: the root).
    pub fn folder_value(&self) -> String {
        let f = self.folder.trim().trim_matches('/');
        if f.is_empty() { "/".into() } else { format!("/{f}") }
    }
}

/// Size in megabytes or gigabytes, for the facts of a file base.
pub fn size_text(bytes: u64) -> String {
    let mb = bytes as f64 / 1024.0 / 1024.0;
    if mb >= 1024.0 {
        trf("{} ГБ", &[&format!("{:.1}", mb / 1024.0)])
    } else if mb >= 1.0 || bytes == 0 {
        trf("{} МБ", &[&format!("{mb:.0}")])
    } else {
        trf("{} КБ", &[&format!("{}", bytes.div_ceil(1024))])
    }
}

/// `seconds since 1970` as `ДД.ММ.ГГГГ ЧЧ:ММ` (UTC).
pub fn date_text(secs: u64) -> String {
    if secs == 0 {
        return String::new();
    }
    let days = (secs / 86_400) as i64;
    let (h, m) = ((secs % 86_400) / 3600, (secs % 3600) / 60);
    // days to a civil date (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(mo <= 2);
    format!("{d:02}.{mo:02}.{y} {h:02}:{m:02}")
}

/// The form «Изменить»: the properties of a base in the list (the password of `Connect` is not shown or changed).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditBase {
    /// The name the base has in the list now.
    pub original: String,
    pub name: String,
    pub folder: String,
    pub kind: Kind,
    pub path: String,
    pub server: String,
    pub reference: String,
    pub url: String,
    pub version: String,
    /// Auto, ThinClient, ThickClient, WebClient.
    pub app: String,
    pub params: String,
    /// The location as it was: an unchanged one leaves `Connect=` byte for byte.
    was: (Kind, String, String, String, String),
}

/// The clients of `App=` in the list, with what the form shows.
pub const APPS: [(&str, &str); 4] = [("Auto", "Авто"), ("ThinClient", "Тонкий клиент"), ("ThickClient", "Толстый клиент"), ("WebClient", "Веб-клиент")];

impl EditBase {
    pub fn of(ib: &onec_core::Infobase) -> EditBase {
        let c = |k: &str| ib.connect.get(k).cloned().unwrap_or_default();
        let kind = match ib.kind() {
            "server" => Kind::Server,
            "web" => Kind::Web,
            _ => Kind::File,
        };
        let (path, server, reference, url) = (c("File"), c("Srvr"), c("Ref"), c("ws"));
        EditBase {
            original: ib.name.clone(),
            name: ib.name.clone(),
            folder: ib.folder.trim_matches('/').to_string(),
            kind,
            was: (kind, path.clone(), server.clone(), reference.clone(), url.clone()),
            path,
            server,
            reference,
            url,
            version: ib.version.clone(),
            app: if ib.app.is_empty() { "Auto".into() } else { ib.app.clone() },
            params: ib.params.clone(),
        }
    }

    /// What to write, or what is wrong. `names`: the bases in the list.
    pub fn edit(&self, names: &[&str]) -> Result<onec_core::BaseEdit, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(tr("укажите имя базы").into());
        }
        if name != self.original && names.iter().any(|n| *n != self.original && n.to_lowercase() == name.to_lowercase()) {
            return Err(trf("база «{}» уже есть в списке", &[&name]));
        }
        let now = (self.kind, self.path.trim().to_string(), self.server.trim().to_string(), self.reference.trim().to_string(), self.url.trim().to_string());
        let was = (self.was.0, self.was.1.trim().to_string(), self.was.2.trim().to_string(), self.was.3.trim().to_string(), self.was.4.trim().to_string());
        let location = if now == was {
            None
        } else {
            Some(match self.kind {
                Kind::File => {
                    if self.path.trim().is_empty() {
                        return Err(tr("укажите каталог базы").into());
                    }
                    onec_core::Location::File(self.path.trim().into())
                }
                Kind::Server => {
                    if self.server.trim().is_empty() || self.reference.trim().is_empty() {
                        return Err(tr("укажите сервер и имя базы на сервере").into());
                    }
                    onec_core::Location::Server(self.server.trim().into(), self.reference.trim().into())
                }
                Kind::Web => {
                    let url = self.url.trim();
                    if !(url.starts_with("http://") || url.starts_with("https://")) {
                        return Err(tr("адрес веб-базы начинается с http:// или https://").into());
                    }
                    onec_core::Location::Web(url.into())
                }
            })
        };
        let f = self.folder.trim().trim_matches('/');
        Ok(onec_core::BaseEdit {
            name: name.into(),
            folder: if f.is_empty() { "/".into() } else { format!("/{f}") },
            location,
            version: self.version.trim().into(),
            app: self.app.clone(),
            params: self.params.trim().into(),
        })
    }
}
