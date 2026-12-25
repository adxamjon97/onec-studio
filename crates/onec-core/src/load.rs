//! ED-7: a built `.cf` or `.cfe` into a file infobase with the platform's `ibcmd`:
//! a copy of `1Cv8.1CD` first (when asked), then `config load` and `config apply`.
//! `config load --extension` adds the extension when the base has none of that name.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Infobase, Platform, ibcmd};

type Result<T> = std::result::Result<T, String>;

/// What the file becomes in the base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// The main configuration (a `.cf`): it replaces the base's configuration.
    Config,
    /// An extension (a `.cfe`) of this name: it replaces the extension, or is added.
    Extension(String),
}

impl Target {
    fn args(&self) -> Vec<String> {
        match self {
            Target::Config => Vec::new(),
            Target::Extension(name) => vec![format!("--extension={name}")],
        }
    }
}

/// The steps for `ibcmd`: (what it does, its arguments). `db` is the folder of the base,
/// `data` a scratch folder of ibcmd's own.
pub fn load_steps(db: &Path, data: &Path, file: &Path, target: &Target) -> Vec<(&'static str, Vec<String>)> {
    let base = || vec![format!("--db-path={}", db.display()), format!("--data={}", data.display())];
    let load = [vec!["config".into(), "load".into()], base(), target.args(), vec![file.display().to_string()]].concat();
    let apply = [vec!["config".into(), "apply".into()], base(), target.args(), vec!["--force".into()]].concat();
    vec![("загрузка", load), ("обновление базы данных", apply)]
}

/// The folder of a file base, or why the base cannot take a file here.
pub fn file_base_dir(ib: &Infobase) -> Result<PathBuf> {
    let dir = ib
        .connect
        .get("File")
        .ok_or("загрузка из «Редактора» — только в файловую базу; серверную обновляйте в Конфигураторе")?;
    let dir = PathBuf::from(dir);
    dir.join("1Cv8.1CD")
        .is_file()
        .then_some(dir.clone())
        .ok_or_else(|| format!("нет файла базы: {}", dir.join("1Cv8.1CD").display()))
}

/// Where the copy of the base goes: `1Cv8.1CD.<stamp>.bak` beside it.
pub fn backup_path(db: &Path, stamp: &str) -> PathBuf {
    db.join(format!("1Cv8.1CD.{stamp}.bak"))
}

/// What a load did.
#[derive(Clone, Debug, Default)]
pub struct LoadReport {
    /// The copy of the base made before, if any.
    pub backup: Option<PathBuf>,
    /// ibcmd's output, all steps.
    pub log: String,
}

/// Loads `file` into the file base `ib` with `platform`'s ibcmd. `stamp` names the copy
/// (`None`: no copy); `step` hears the step being done.
pub fn load_into_file_base(
    platform: &Platform,
    ib: &Infobase,
    file: &Path,
    target: &Target,
    stamp: Option<&str>,
    data: &Path,
    step: &dyn Fn(&str),
) -> Result<LoadReport> {
    let db = file_base_dir(ib)?;
    if !file.is_file() {
        return Err(format!("нет файла {}", file.display()));
    }
    let exe = ibcmd(platform)?;
    let mut report = LoadReport::default();
    if let Some(stamp) = stamp {
        step("копия базы");
        let to = backup_path(&db, stamp);
        std::fs::copy(db.join("1Cv8.1CD"), &to).map_err(|e| format!("копия базы не сделана ({e}): загрузка отменена"))?;
        report.backup = Some(to);
    }
    let _ = std::fs::remove_dir_all(data);
    std::fs::create_dir_all(data).map_err(|e| e.to_string())?;
    for (what, args) in load_steps(&db, data, file, target) {
        step(what);
        let mut cmd = Command::new(&exe);
        cmd.args(&args);
        // without a UTF-8 locale ibcmd reads a Cyrillic name of the extension wrong («extension is not found»)
        if cfg!(unix) && std::env::var_os("LANG").is_none() && std::env::var_os("LC_ALL").is_none() {
            cmd.env("LANG", "C.UTF-8");
        }
        let out = cmd.output().map_err(|e| format!("{what}: {e}"))?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
        report.log.push_str(&text);
        if !out.status.success() {
            let why = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("ibcmd завершился с ошибкой").trim();
            return Err(match &report.backup {
                Some(b) => format!("{what}: {why}. Копия базы до загрузки: {}", b.display()),
                None => format!("{what}: {why}"),
            });
        }
    }
    Ok(report)
}

/// The name of a configuration or extension from its `Configuration.xml` (Designer format)
/// or `Configuration.mdo` (EDT).
pub fn config_name(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(root.join("Configuration.xml"))
        .or_else(|_| std::fs::read_to_string(root.join("src/Configuration/Configuration.mdo")))
        .ok()?;
    let at = text.find("<Properties>").map_or(0, |i| i);
    let rest = &text[at..];
    let s = rest.find("<Name>")? + 6;
    let e = rest[s..].find("</Name>")?;
    Some(rest[s..s + e].trim().to_string()).filter(|n| !n.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_of_a_configuration_and_an_extension() {
        let (db, data, f) = (Path::new("/b"), Path::new("/d"), Path::new("/x/Учёт.cf"));
        let s = load_steps(db, data, f, &Target::Config);
        assert_eq!(s[0].1, ["config", "load", "--db-path=/b", "--data=/d", "/x/Учёт.cf"]);
        assert_eq!(s[1].1, ["config", "apply", "--db-path=/b", "--data=/d", "--force"]);
        let s = load_steps(db, data, Path::new("/x/Д.cfe"), &Target::Extension("Доработка".into()));
        assert_eq!(s[0].1, ["config", "load", "--db-path=/b", "--data=/d", "--extension=Доработка", "/x/Д.cfe"]);
        assert_eq!(s[1].1, ["config", "apply", "--db-path=/b", "--data=/d", "--extension=Доработка", "--force"]);
    }

    #[test]
    fn only_a_file_base_with_its_file() {
        let srv = Infobase::new("С", &[("Srvr", "host"), ("Ref", "b")]);
        assert!(file_base_dir(&srv).unwrap_err().contains("файловую"));
        let dir = std::env::temp_dir().join(format!("onec-load-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ib = Infobase::new("Ф", &[("File", &dir.display().to_string())]);
        assert!(file_base_dir(&ib).unwrap_err().contains("нет файла базы"));
        std::fs::write(dir.join("1Cv8.1CD"), b"x").unwrap();
        assert_eq!(file_base_dir(&ib).unwrap(), dir);
        assert_eq!(backup_path(&dir, "20261219-1500"), dir.join("1Cv8.1CD.20261219-1500.bak"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_name_of_a_configuration() {
        let dir = std::env::temp_dir().join(format!("onec-load-name-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("Configuration.xml"),
            "<MetaDataObject><Configuration><InternalInfo><x/></InternalInfo><Properties><ObjectBelonging>Adopted</ObjectBelonging><Name>Доработка</Name></Properties></Configuration></MetaDataObject>",
        )
        .unwrap();
        assert_eq!(config_name(&dir).as_deref(), Some("Доработка"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The whole load on a throwaway file base, with a real ibcmd: `ONEC_TEST_IBCMD=<ibcmd>`
    /// and `ONEC_TEST_CF=<.cf>` (skipped without them).
    #[test]
    fn loads_into_a_throwaway_base() {
        let (Some(exe), Some(cf)) = (std::env::var_os("ONEC_TEST_IBCMD"), std::env::var_os("ONEC_TEST_CF")) else {
            return;
        };
        let exe = PathBuf::from(exe);
        let tmp = std::env::temp_dir().join(format!("onec-load-ib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let (db, data) = (tmp.join("ib"), tmp.join("data"));
        let ok = Command::new(&exe)
            .args(["infobase", "create", &format!("--db-path={}", db.display()), &format!("--data={}", data.display())])
            .status()
            .unwrap();
        assert!(ok.success());
        let platform = Platform { version: vec![8, 3, 25], exe: exe.with_file_name(crate::exe_name("1cv8")) };
        let ib = Infobase::new("Проба", &[("File", &db.display().to_string())]);
        let r = load_into_file_base(&platform, &ib, Path::new(&cf), &Target::Config, Some("test"), &data, &|_| {}).unwrap();
        assert!(r.backup.unwrap().is_file());
        assert!(r.log.contains("успешно"), "{}", r.log);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
