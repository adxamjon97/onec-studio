//! One click between binary 1C files (cf, cfe, epf, erf) and 1C:EDT projects, without a
//! 1C license: `ibcmd` turns the file into platform XML and back, `1cedtcli` turns XML into
//! an EDT project and back (ADR 0005).

use crate::{Executable, Result, RunSpec, Tool, Version, beside, resolve, run_with};
use onec_core::{Platform, cache_dir, default_roots, find_platforms};
use std::path::{Path, PathBuf};
use std::time::Duration;

const IBCMD_TIMEOUT: Duration = Duration::from_secs(300);
const EDT_TIMEOUT: u64 = 900; // seconds; EDT gets a minute less so it stops itself first

macro_rules! kinds {
    ($($kind:ident => $ext:literal, $folder:expr;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Kind { $($kind),* }

        impl Kind {
            pub fn ext(self) -> &'static str {
                match self { $(Kind::$kind => $ext),* }
            }

            /// Where EDT and platform XML keep an external object's descriptor.
            fn external_folder(self) -> Option<&'static str> {
                match self { $(Kind::$kind => $folder),* }
            }

            fn by_ext(ext: &str) -> Option<Kind> {
                match ext { $($ext => Some(Kind::$kind),)* _ => None }
            }
        }
    };
}

kinds! {
    Cf  => "cf",  None;
    Cfe => "cfe", None;
    Epf => "epf", Some("ExternalDataProcessors");
    Erf => "erf", Some("ExternalReports");
}

impl Kind {
    pub fn of_file(file: &Path) -> Result<Kind> {
        let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("");
        Kind::by_ext(&ext.to_lowercase())
            .ok_or_else(|| format!("не cf/cfe/epf/erf: {}", file.display()))
    }

    /// From the project's `.project` natures; external objects by their `src` folder.
    pub fn of_project(dir: &Path) -> Result<Kind> {
        let natures = std::fs::read_to_string(dir.join(".project"))
            .map_err(|_| format!("не проект 1C:EDT (нет .project): {}", dir.display()))?;
        let has = |n: &str| natures.contains(&format!("com._1c.g5.v8.dt.core.{n}"));
        if has("V8ExtensionNature") {
            Ok(Kind::Cfe)
        } else if has("V8ExternalObjectsNature") {
            Ok(if dir.join("src/ExternalReports").is_dir() {
                Kind::Erf
            } else {
                Kind::Epf
            })
        } else if has("V8ConfigurationNature") {
            Ok(Kind::Cf)
        } else {
            Err(format!("неизвестный тип проекта 1C:EDT: {}", dir.display()))
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    ToEdt { file: PathBuf, project: PathBuf },
    FromEdt { project: PathBuf, file: PathBuf },
}

impl Job {
    /// The direction from `src`: a folder is an EDT project, a file is a binary.
    /// Without `dst` the result goes next to `src`: `x.epf` <-> folder `x`.
    pub fn from_paths(src: &Path, dst: Option<&Path>) -> Result<Job> {
        if src.is_dir() {
            let kind = Kind::of_project(src)?;
            let file = dst.map_or_else(|| src.with_extension(kind.ext()), Path::to_path_buf);
            Ok(Job::FromEdt {
                project: src.into(),
                file,
            })
        } else {
            Kind::of_file(src)?;
            let project = dst.map_or_else(|| src.with_extension(""), Path::to_path_buf);
            Ok(Job::ToEdt {
                file: src.into(),
                project,
            })
        }
    }

    /// What we write: the project folder or the binary file.
    pub fn output(&self) -> &Path {
        match self {
            Job::ToEdt { project, .. } => project,
            Job::FromEdt { file, .. } => file,
        }
    }
}

fn arg(flag: &str, path: &Path) -> String {
    format!("{flag}={}", path.display())
}

fn ibcmd(version: &str, args: Vec<String>) -> RunSpec {
    RunSpec::new(Tool::Ibcmd, version, args)
}

fn edtcli(tmp: &Path, command: &[&str], paths: [(&str, &Path); 2]) -> RunSpec {
    let mut args: Vec<String> = ["-data", &tmp.join("ws").display().to_string()]
        .map(String::from)
        .into();
    args.extend([
        "-timeout".into(),
        (EDT_TIMEOUT - 60).to_string(),
        "-command".into(),
    ]);
    args.extend(command.iter().map(|s| s.to_string()));
    for (flag, path) in paths {
        args.extend([flag.to_string(), path.display().to_string()]);
    }
    RunSpec::new(Tool::EdtCli, "", args)
}

/// The steps of `job`: `ibcmd` of platform `version` with a scratch infobase in `tmp`,
/// and the newest EDT with a workspace in `tmp`.
pub fn plan(job: &Job, version: &str, tmp: &Path) -> Result<Vec<RunSpec>> {
    // a scratch base keeps ibcmd away from ~/.1cv82 and lets 8.5.1 work with --file too
    let db = || {
        vec![
            arg("--data", &tmp.join("data")),
            arg("--db-path", &tmp.join("ib")),
        ]
    };
    let create = ibcmd(
        version,
        [vec!["infobase".into(), "create".into()], db()].concat(),
    );
    let xml = tmp.join("xml");
    Ok(match job {
        Job::ToEdt { file, project } => {
            let kind = Kind::of_file(file)?;
            // external objects come out as <dir>.xml + <dir>/, so give them a folder of their own
            let out = match kind.external_folder() {
                Some(_) => xml.join(file.file_stem().unwrap_or_default()),
                None => xml.clone(),
            };
            let export = [
                vec!["config".into(), "export".into()],
                db(),
                vec![arg("--file", file), out.display().to_string()],
            ];
            vec![
                create,
                ibcmd(version, export.concat()),
                edtcli(
                    tmp,
                    &["import"],
                    [("--configuration-files", &xml), ("--project", project)],
                ),
            ]
        }
        Job::FromEdt { project, file } => {
            let source = match Kind::of_project(project)?.external_folder() {
                Some(folder) => xml
                    .join(folder)
                    .join(format!("{}.xml", external_name(project, folder)?)),
                None => xml.clone(),
            };
            let import = [
                vec!["config".into(), "import".into()],
                db(),
                vec![arg("--out", file), source.display().to_string()],
            ];
            vec![
                edtcli(
                    tmp,
                    &["export"],
                    [("--project", project), ("--configuration-files", &xml)],
                ),
                create,
                ibcmd(version, import.concat()),
            ]
        }
    })
}

/// The one object under `src/<folder>` of an external objects project.
fn external_name(project: &Path, folder: &str) -> Result<String> {
    let dir = project.join("src").join(folder);
    std::fs::read_dir(&dir)
        .map_err(|_| format!("нет папки {}", dir.display()))?
        .flatten()
        .find(|e| e.path().is_dir())
        .and_then(|e| e.file_name().into_string().ok())
        .ok_or_else(|| format!("пустая папка {}", dir.display()))
}

/// The newest installed platform with `ibcmd` whose XML this EDT reads (EDT lists 8.5.1,
/// the platform is 8.5.1.1150; a newer platform writes XML that EDT rejects).
pub fn pick_ibcmd<'a>(platforms: &'a [Platform], supported: &[Version]) -> Option<&'a Platform> {
    platforms
        .iter()
        .filter(|p| supported.iter().any(|s| p.version.starts_with(s)))
        .filter(|p| beside(p, Tool::Ibcmd).is_ok())
        .max_by(|a, b| a.version.cmp(&b.version))
}

/// `platform-versions` of this EDT, cached per EDT version (the JVM takes ~10 s to start).
fn supported_platforms(edt: &Executable, tmp: &Path) -> Result<Vec<Version>> {
    let ver = edt
        .version
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(".");
    let cache = cache_dir().join(format!("edt-{ver}-platforms.txt"));
    let text = match std::fs::read_to_string(&cache) {
        Ok(t) => t,
        Err(_) => {
            let ws = tmp.join("ws-versions").display().to_string();
            let spec = RunSpec::new(
                Tool::EdtCli,
                "",
                ["-data", &ws, "-command", "platform-versions"]
                    .map(String::from)
                    .into(),
            );
            let r = run_with(&spec, edt, Duration::from_secs(EDT_TIMEOUT))?;
            if r.code != 0 {
                return Err(edt_error(r.code, &r.output, tmp));
            }
            let _ = std::fs::create_dir_all(cache_dir());
            let _ = std::fs::write(&cache, &r.output);
            r.output
        }
    };
    Ok(text
        .lines()
        .filter_map(|l| {
            l.trim()
                .split('.')
                .map(|p| p.parse().ok())
                .collect::<Option<Version>>()
        })
        .filter(|v| v.len() == 3)
        .collect())
}

macro_rules! edt_codes {
    ($($code:literal => $text:literal;)*) => {
        fn edt_code(code: i32) -> &'static str {
            match code { $($code => $text,)* _ => "ошибка 1C:EDT" }
        }
    };
}

edt_codes! {
    1   => "1C:EDT не запустилась (1cedt.ini, права на временные файлы)";
    200 => "общая ошибка 1C:EDT";
    202 => "рабочая область занята другим процессом";
    203 => "команда прервана по таймауту";
    204 => "команда завершилась исключением";
    205 => "таймаут, процесс 1C:EDT убит";
}

fn last_line(output: &str) -> &str {
    output
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("Warning: NLS"))
        .unwrap_or("")
}

fn edt_error(code: i32, output: &str, tmp: &Path) -> String {
    let log = tmp.join("ws/.metadata/.log");
    format!(
        "{} (код {code}): {}\nжурнал: {}",
        edt_code(code),
        last_line(output),
        log.display()
    )
}

fn check_output(job: &Job) -> Result<()> {
    match job {
        Job::ToEdt { project, .. } => {
            let busy = std::fs::read_dir(project)
                .map(|mut d| d.next().is_some())
                .unwrap_or(false);
            if busy {
                return Err(format!("папка проекта не пуста: {}", project.display()));
            }
        }
        Job::FromEdt { file, .. } if file.exists() => {
            let bak = PathBuf::from(format!("{}.bak", file.display()));
            std::fs::rename(file, &bak).map_err(|e| format!("{}: {e}", bak.display()))?;
        }
        Job::FromEdt { .. } => {}
    }
    Ok(())
}

fn step_title(spec: &RunSpec) -> String {
    let word = |w: &str| spec.args.iter().any(|a| a == w);
    match spec.tool {
        Tool::EdtCli if word("import") => "1C:EDT: импорт XML в проект".into(),
        Tool::EdtCli => "1C:EDT: выгрузка проекта в XML".into(),
        _ if word("create") => format!("ibcmd {}: временная база", spec.platform),
        _ if word("export") => format!("ibcmd {}: файл → XML", spec.platform),
        _ => format!("ibcmd {}: XML → файл", spec.platform),
    }
}

/// Runs `job`, telling `on_step` the title of each step. The scratch folder is removed on
/// success and kept on failure, so the EDT log stays readable.
pub fn convert(job: &Job, mut on_step: impl FnMut(&str)) -> Result<PathBuf> {
    let tmp = std::env::temp_dir().join(format!(
        "onec-convert-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis())
    ));
    std::fs::create_dir_all(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    let edt = resolve(Tool::EdtCli, &String::new(), &crate::Target::Host)?;
    on_step("1C:EDT: поддерживаемые версии платформы");
    let supported = supported_platforms(&edt, &tmp)?;
    let platforms = find_platforms(&default_roots());
    let p = pick_ibcmd(&platforms, &supported).ok_or_else(|| {
        format!(
            "нет платформы с ibcmd, которую поддерживает 1C:EDT (поддерживаются {})",
            versions_text(&supported)
        )
    })?;
    let ibcmd = beside(p, Tool::Ibcmd)?;
    check_output(job)?;
    for spec in plan(job, &p.version_text(), &tmp)? {
        on_step(&step_title(&spec));
        let (exe, timeout) = match spec.tool {
            Tool::EdtCli => (&edt, Duration::from_secs(EDT_TIMEOUT)),
            _ => (&ibcmd, IBCMD_TIMEOUT),
        };
        let r = run_with(&spec, exe, timeout)?;
        if r.code != 0 {
            return Err(match spec.tool {
                Tool::EdtCli => edt_error(r.code, &r.output, &tmp),
                _ => format!("ibcmd (код {}): {}", r.code, last_line(&r.output)),
            });
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(job.output().to_path_buf())
}

fn versions_text(v: &[Version]) -> String {
    v.iter()
        .map(|v| v.iter().map(u32::to_string).collect::<Vec<_>>().join("."))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(dir: &Path, nature: &str, src: &str) {
        std::fs::create_dir_all(dir.join("src").join(src)).unwrap();
        let p = format!("<natures><nature>com._1c.g5.v8.dt.core.{nature}</nature></natures>");
        std::fs::write(dir.join(".project"), p).unwrap();
    }

    fn args(spec: &RunSpec) -> String {
        spec.args.join(" ")
    }

    #[test]
    fn kinds() {
        let tmp = tempfile::tempdir().unwrap();
        let t = tmp.path();
        assert_eq!(
            Kind::of_file(Path::new("a/КонсольЗапросов.EPF")),
            Ok(Kind::Epf)
        );
        assert!(Kind::of_file(Path::new("a.dt")).is_err());
        project(&t.join("cf"), "V8ConfigurationNature", "Configuration");
        project(&t.join("cfe"), "V8ExtensionNature", "Configuration");
        project(
            &t.join("epf"),
            "V8ExternalObjectsNature",
            "ExternalDataProcessors/Q",
        );
        project(
            &t.join("erf"),
            "V8ExternalObjectsNature",
            "ExternalReports/R",
        );
        let kinds: Vec<_> = ["cf", "cfe", "epf", "erf"]
            .map(|k| Kind::of_project(&t.join(k)).unwrap())
            .into();
        assert_eq!(kinds, [Kind::Cf, Kind::Cfe, Kind::Epf, Kind::Erf]);
        assert!(Kind::of_project(t).is_err());
    }

    #[test]
    fn default_outputs() {
        let tmp = tempfile::tempdir().unwrap();
        let epf = tmp.path().join("q.epf");
        std::fs::write(&epf, "").unwrap();
        let to = Job::from_paths(&epf, None).unwrap();
        assert_eq!(to.output(), tmp.path().join("q"));
        project(
            &tmp.path().join("q"),
            "V8ExternalObjectsNature",
            "ExternalDataProcessors/Q",
        );
        let from = Job::from_paths(&tmp.path().join("q"), None).unwrap();
        assert_eq!(from.output(), epf);
    }

    // the command lines are compared as text with `/` paths: the same on Windows, with `\\` joins
    #[cfg(unix)]
    #[test]
    fn plan_to_edt() {
        let t = Path::new("/t");
        let job = Job::ToEdt {
            file: "/in/q.epf".into(),
            project: "/out/q".into(),
        };
        let steps = plan(&job, "8.5.1.1150", t).unwrap();
        assert_eq!(
            steps.iter().map(|s| s.tool).collect::<Vec<_>>(),
            [Tool::Ibcmd, Tool::Ibcmd, Tool::EdtCli]
        );
        assert_eq!(steps[0].platform, "8.5.1.1150");
        assert_eq!(
            args(&steps[0]),
            "infobase create --data=/t/data --db-path=/t/ib"
        );
        assert_eq!(
            args(&steps[1]),
            "config export --data=/t/data --db-path=/t/ib --file=/in/q.epf /t/xml/q"
        );
        assert_eq!(
            args(&steps[2]),
            "-data /t/ws -timeout 840 -command import --configuration-files /t/xml --project /out/q"
        );
        let cf = Job::ToEdt {
            file: "/in/a.cf".into(),
            project: "/out/a".into(),
        };
        assert!(args(&plan(&cf, "8.5.1.1150", t).unwrap()[1]).ends_with("--file=/in/a.cf /t/xml"));
    }

    // the command lines are compared as text with `/` paths: the same on Windows, with `\\` joins
    #[cfg(unix)]
    #[test]
    fn plan_from_edt() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("r");
        project(&p, "V8ExternalObjectsNature", "ExternalReports/Отчет");
        let job = Job::FromEdt {
            project: p.clone(),
            file: "/out/r.erf".into(),
        };
        let steps = plan(&job, "8.5.1.1150", Path::new("/t")).unwrap();
        assert_eq!(
            steps.iter().map(|s| s.tool).collect::<Vec<_>>(),
            [Tool::EdtCli, Tool::Ibcmd, Tool::Ibcmd]
        );
        assert!(args(&steps[0]).ends_with(&format!(
            "export --project {} --configuration-files /t/xml",
            p.display()
        )));
        assert_eq!(
            args(&steps[2]),
            "config import --data=/t/data --db-path=/t/ib --out=/out/r.erf /t/xml/ExternalReports/Отчет.xml"
        );
    }

    #[test]
    fn picks_ibcmd_that_edt_reads() {
        let tmp = tempfile::tempdir().unwrap();
        let platform = |v: &str| {
            let dir = tmp.path().join(v);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join(if cfg!(windows) { "ibcmd.exe" } else { "ibcmd" }),
                "",
            )
            .unwrap();
            Platform {
                version: v.split('.').map(|p| p.parse().unwrap()).collect(),
                exe: dir.join("1cv8"),
            }
        };
        let platforms = [
            platform("8.3.25.1394"),
            platform("8.5.1.1150"),
            platform("8.5.4.2072"),
        ];
        let supported = [vec![8, 3, 25], vec![8, 5, 1]];
        assert_eq!(
            pick_ibcmd(&platforms, &supported).unwrap().version_text(),
            "8.5.1.1150"
        );
        assert!(pick_ibcmd(&platforms, &[vec![8, 3, 20]]).is_none());
    }

    // the command lines are compared as text with `/` paths: the same on Windows, with `\\` joins
    #[cfg(unix)]
    #[test]
    fn edt_errors_read_well() {
        let out = "Warning: NLS unused message: x\nedtsh: Версия платформенного XML \"2.22\" не поддерживается\nWarning: NLS unused message: y\n";
        let e = edt_error(204, out, Path::new("/t"));
        assert!(
            e.starts_with("команда завершилась исключением (код 204): edtsh: Версия"),
            "{e}"
        );
        assert!(e.ends_with("/t/ws/.metadata/.log"));
    }
}
