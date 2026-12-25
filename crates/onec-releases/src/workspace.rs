//! Рабочие области: the infobase list 1C's launcher keeps (`ibases.v8i`), 1C:EDT workspaces
//! and the folders 1C and the Configurator use — as 1C_Loader shows them, with its settings
//! (own list path, added and hidden EDT workspaces, extra platform/EDT folders).
//!
//! The work itself is onec-core's, shared with the launcher (this module was a second copy of it
//! in 1C_Loader). Only lists are edited, never what they point to: removing an infobase drops its
//! section from `ibases.v8i` (a `.bak` copy is written first) and leaves the base's files alone;
//! removing an EDT workspace hides it in 1C_Loader's own settings. Passwords are never returned.

use crate::install;
use crate::local;
use crate::store::Settings;
use onec_core::Mode;
use std::path::{Path, PathBuf};

pub use onec_core::{EdtWorkspace, Folder, ListedBase as Infobase, add_infobase, default_ibases, infobases, recent_workspaces, remove_infobase};

/// The list 1C_Loader works with: the setting, else 1C's own (unless standard places are off).
pub fn ibases_path(s: &Settings) -> Option<PathBuf> {
    let set = s.ibases_path.trim();
    if !set.is_empty() {
        Some(PathBuf::from(set))
    } else if s.standard_roots {
        Some(default_ibases())
    } else {
        None
    }
}

/// The new section's `Connect=` value; 1C_Loader adds only bases whose folder exists.
pub fn connect_string(file: &str, server: &str, base: &str) -> Result<String, String> {
    let file = file.trim();
    if !file.is_empty() && !file.contains('"') && !Path::new(file).is_dir() {
        return Err(format!("нет каталога базы {file} — 1C_Loader добавляет в список только существующие базы"));
    }
    onec_core::connect_string(file, server, base)
}

/// EDT's recent workspaces (standard places on) and those added in 1C_Loader, minus hidden ones.
pub fn edt_workspaces_in(s: &Settings, eclipse: &Path) -> Vec<EdtWorkspace> {
    onec_core::edt_workspaces(s.standard_roots, &s.edt_workspaces, &s.hidden_workspaces, eclipse)
}

pub fn edt_workspaces(s: &Settings) -> Vec<EdtWorkspace> {
    edt_workspaces_in(s, &onec_core::eclipse_home())
}

/// Adds a folder to 1C_Loader's list (and un-hides it). The folder is not created.
pub fn add_workspace(s: &mut Settings, path: &str) -> Result<(), String> {
    let p = onec_core::norm_path(path);
    if p.is_empty() {
        return Err("укажите папку рабочей области".into());
    }
    if !Path::new(&p).is_dir() {
        return Err(format!("нет папки {p}"));
    }
    s.hidden_workspaces.retain(|h| onec_core::norm_path(h) != p);
    if !s.edt_workspaces.iter().any(|w| onec_core::norm_path(w) == p) {
        s.edt_workspaces.push(p);
    }
    Ok(())
}

/// Takes a workspace off the list shown here; its folder and EDT's own list stay as they are.
pub fn remove_workspace(s: &mut Settings, path: &str) {
    let p = onec_core::norm_path(path);
    s.edt_workspaces.retain(|w| onec_core::norm_path(w) != p);
    if !s.hidden_workspaces.iter().any(|h| onec_core::norm_path(h) == p) {
        s.hidden_workspaces.push(p);
    }
}

// ---------------------------------------------------------------- programs and folders

/// The newest 1C:EDT found (its `1cedt` launcher).
pub fn edt_binary(s: &Settings) -> Option<PathBuf> {
    onec_core::newest_edt_program(&local::edt_roots(s), "1cedt")
}

/// The newest platform matching `mask` ("" = any) that has the client program.
pub fn platform_binary(s: &Settings, mask: &str) -> Option<PathBuf> {
    let all: Vec<onec_core::Platform> = onec_core::find_platforms(&local::platform_roots(s)).into_iter().filter(|p| p.has_client()).collect();
    onec_core::pick_platform(&all, mask).map(|p| p.exe.clone())
}

/// Program and arguments to open infobase `name` of the list, mode `enterprise` or `designer`:
/// the launcher's command line (onec-core), with the base's client, platform mask and parameters.
pub fn open_infobase(s: &Settings, name: &str, mode: &str) -> Result<(PathBuf, Vec<String>), String> {
    let list = ibases_path(s).ok_or("список баз не задан")?;
    let b = onec_core::parse_ibases(&list)
        .unwrap_or_default()
        .into_iter()
        .find(|b| b.name == name)
        .ok_or_else(|| format!("базы «{name}» нет в списке"))?;
    let all: Vec<onec_core::Platform> = onec_core::find_platforms(&local::platform_roots(s)).into_iter().filter(|p| p.has_client()).collect();
    let p = onec_core::pick_platform(&all, &b.version)
        .or_else(|| onec_core::pick_platform(&all, ""))
        .ok_or("платформа 1С не найдена — укажите её папку в «Настройках»")?;
    let mode = if mode == "designer" { Mode::Designer } else { Mode::Enterprise };
    let mut cmd = onec_core::build_command(p, &b, mode, "")?;
    let bin = PathBuf::from(cmd.remove(0));
    Ok((bin, cmd))
}

/// Program and arguments to open an EDT workspace.
pub fn open_workspace(s: &Settings, path: &str) -> Result<(PathBuf, Vec<String>), String> {
    let bin = edt_binary(s).ok_or("1C:EDT не найдена — укажите её папку в «Настройках»")?;
    Ok((bin, vec!["-data".into(), onec_core::norm_path(path)]))
}

/// Folders 1C and the Configurator use: templates, the base list, user settings and cache.
pub fn folders(s: &Settings) -> Vec<Folder> {
    onec_core::onec_folders(&install::templates_dir(s), ibases_path(s).as_deref(), s.standard_roots, edt_binary(s).as_deref(), platform_binary(s, "").as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn exe(name: &str) -> String {
        onec_core::exe_name(name)
    }

    fn settings(ibases: &Path) -> Settings {
        Settings { standard_roots: false, ibases_path: ibases.display().to_string(), ..Settings::default() }
    }

    // from 1C_Loader; launch lines now come from onec-core's build_command (the launcher's)
    #[test]
    fn reads_list_without_credentials() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("buh");
        fs::create_dir(&base).unwrap();
        let list = tmp.path().join("ibases.v8i");
        let text = format!(
            "\u{feff}[Группа]\r\nFolder=/\r\n[Бухгалтерия]\r\nConnect=File=\"{}\";\r\nFolder=/Работа\r\nVersion=8.3\r\n[Торговля]\r\nConnect=Srvr=\"srv01:1541\";Ref=\"trade\";Usr=\"admin\";Pwd=\"secret\";\r\n[Веб]\r\nConnect=ws=\"https://h/base\";\r\n[Пропала]\r\nConnect=File=\"{}\";\r\n",
            base.display(),
            tmp.path().join("gone").display()
        );
        fs::write(&list, text).unwrap();
        let v = infobases(&list);
        assert_eq!(v.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Бухгалтерия", "Торговля", "Веб", "Пропала"]);
        assert_eq!((v[0].kind.as_str(), v[0].folder.as_str(), v[0].version.as_str(), v[0].exists), ("file", "/Работа", "8.3", true));
        assert_eq!((v[1].kind.as_str(), v[1].location.as_str()), ("server", "srv01:1541\\trade"));
        assert!(!serde_json::to_string(&v).unwrap().contains("secret"), "passwords never leave the module");
        assert_eq!(v[2].kind, "web");
        assert!(!v[3].exists);

        let plat = tmp.path().join("plat/8.3.25.1394");
        fs::create_dir_all(&plat).unwrap();
        fs::write(plat.join(exe("1cv8")), b"").unwrap();
        let s = Settings { platform_roots: vec![tmp.path().join("plat").display().to_string()], ..settings(&list) };
        let (bin, args) = open_infobase(&s, "Бухгалтерия", "designer").unwrap();
        assert_eq!(bin, plat.join(exe("1cv8")));
        assert_eq!(args, vec!["DESIGNER".to_string(), format!("/F\"{}\"", base.display())]);
        let (_, args) = open_infobase(&s, "Торговля", "enterprise").unwrap();
        assert_eq!(args, ["ENTERPRISE".to_string(), "/S\"srv01:1541\\trade\"".into()]);
        assert!(!args.concat().contains("secret"));
    }

    // from 1C_Loader
    #[test]
    fn add_and_remove_only_edit_the_list() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("base");
        fs::create_dir(&base).unwrap();
        fs::write(base.join("1Cv8.1CD"), b"data").unwrap();
        let list = tmp.path().join("1cestart/ibases.v8i");
        assert!(connect_string(tmp.path().join("nope").to_str().unwrap(), "", "").is_err());
        assert!(connect_string("", "srv", "").is_err());
        assert!(connect_string("a\"b", "", "").is_err());
        add_infobase(&list, "Первая", &connect_string(base.to_str().unwrap(), "", "").unwrap(), "/Тест").unwrap();
        add_infobase(&list, "Вторая", &connect_string("", "srv01", "trade").unwrap(), "").unwrap();
        assert!(add_infobase(&list, "Первая", "File=\"x\";", "").unwrap_err().contains("уже есть"));
        assert!(add_infobase(&list, "a]b", "File=\"x\";", "").is_err());
        let v = infobases(&list);
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].folder.as_str(), v[1].location.as_str()), ("/Тест", "srv01\\trade"));

        remove_infobase(&list, "Первая").unwrap();
        assert_eq!(infobases(&list).iter().map(|b| b.name.clone()).collect::<Vec<_>>(), ["Вторая"]);
        assert!(base.join("1Cv8.1CD").is_file(), "the base itself stays");
        assert!(list.with_extension("v8i.bak").is_file(), "previous list is kept");
        assert!(remove_infobase(&list, "Первая").is_err());

        let s = settings(&list);
        assert_eq!(ibases_path(&s).unwrap(), list);
        assert!(ibases_path(&Settings { standard_roots: false, ..Settings::default() }).is_none());
        assert!(open_infobase(&s, "Вторая", "enterprise").unwrap_err().contains("платформа"));
    }

    // from 1C_Loader
    #[test]
    fn edt_workspaces_from_recent_list_and_settings() {
        let tmp = tempfile::tempdir().unwrap();
        let ws1 = tmp.path().join("ws one");
        let ws2 = tmp.path().join("ws2");
        let ws3 = tmp.path().join("ws3");
        for w in [&ws1, &ws2, &ws3] {
            fs::create_dir_all(w.join(".metadata")).unwrap();
        }
        fs::create_dir_all(ws1.join("Конфигурация")).unwrap();
        fs::write(ws1.join("Конфигурация/.project"), "<projectDescription/>").unwrap();
        let ecl = tmp.path().join(".eclipse");
        // as Eclipse writes the prefs file: `\` and `:` escaped (Windows paths have both)
        let esc = |p: &Path| p.display().to_string().replace('\\', "\\\\").replace(':', "\\:");
        for (d, v) in [("org.eclipse.platform_4.30.0_1", format!("{}/\\n{}", esc(&ws1), esc(&ws2))), ("org.eclipse.platform_4.38.0_2", esc(&ws1)), ("org.jkiss.dbeaver.product_1", esc(&ws3))] {
            let p = ecl.join(d).join("configuration/.settings");
            fs::create_dir_all(&p).unwrap();
            fs::write(p.join("org.eclipse.ui.ide.prefs"), format!("MAX_RECENT_WORKSPACES=10\nRECENT_WORKSPACES={}\nRECENT_WORKSPACES_PROTOCOL=3\n", v)).unwrap();
        }
        assert_eq!(recent_workspaces(&ecl), vec![ws1.display().to_string(), ws2.display().to_string()]);

        let mut s = Settings { standard_roots: true, ..Settings::default() };
        let v = edt_workspaces_in(&s, &ecl);
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].projects.clone(), v[0].metadata, v[0].source.as_str()), (vec!["Конфигурация".to_string()], true, "recent"));

        add_workspace(&mut s, ws3.to_str().unwrap()).unwrap();
        assert!(add_workspace(&mut s, tmp.path().join("none").to_str().unwrap()).is_err());
        remove_workspace(&mut s, &format!("{}/", ws2.display()));
        let v = edt_workspaces_in(&s, &ecl);
        assert_eq!(v.iter().map(|w| w.path.clone()).collect::<Vec<_>>(), vec![ws1.display().to_string(), ws3.display().to_string()]);
        assert!(ws2.is_dir(), "hiding never deletes the folder");
        add_workspace(&mut s, ws2.to_str().unwrap()).unwrap();
        assert_eq!(edt_workspaces_in(&s, &ecl).len(), 3);
        assert_eq!(open_workspace(&Settings { standard_roots: false, ..Settings::default() }, "x").unwrap_err(), "1C:EDT не найдена — укажите её папку в «Настройках»");
    }

    // from 1C_Loader
    #[test]
    fn finds_programs_in_configured_roots() {
        let tmp = tempfile::tempdir().unwrap();
        for v in ["8.3.25.1394", "8.5.1.1150"] {
            let d = tmp.path().join("plat").join(v);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join(exe("1cv8")), b"").unwrap();
        }
        let e = tmp.path().join("edt/1c-edt-2026.2.2+21-x86_64");
        fs::create_dir_all(&e).unwrap();
        fs::write(e.join(exe("1cedt")), b"").unwrap();
        let s = Settings { standard_roots: false, platform_roots: vec![tmp.path().join("plat").display().to_string()], edt_roots: vec![tmp.path().join("edt").display().to_string()], ..Settings::default() };
        assert!(platform_binary(&s, "").unwrap().ends_with(Path::new("8.5.1.1150").join(exe("1cv8"))));
        assert!(platform_binary(&s, "8.3").unwrap().ends_with(Path::new("8.3.25.1394").join(exe("1cv8"))));
        assert!(platform_binary(&s, "8.2").is_none());
        let (bin, args) = open_workspace(&s, "/w/").unwrap();
        assert_eq!((bin, args), (e.join(exe("1cedt")), vec!["-data".to_string(), "/w".into()]));
        let f = folders(&s);
        assert_eq!(f[0].title, "Шаблоны конфигураций (tmplts)");
        assert!(f.iter().any(|x| x.title.starts_with("Платформа") && x.path.ends_with("8.5.1.1150")));
    }
}
