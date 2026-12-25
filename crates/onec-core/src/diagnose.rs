//! Why a base does not start: checks of the base and the platform before a start ([`check_base`]), and
//! the reading of what a failed start left ([`read_start`]: its exit code and the output 1C printed).
//! Each finding says what is wrong in plain words and, where the launcher can do it, how to fix it ([`Fix`]).
//! Nothing here starts 1C or changes files: the window applies a fix when the user presses its button.

use crate::{Infobase, Platform};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Fix {
    /// Start with this platform (the newest one with a client): the base's mask matches none.
    UsePlatform(String),
    /// Remove the base's platform mask (`Version=`), so any installed platform fits.
    ClearVersionMask,
    /// Open the base's properties (a wrong folder, server or address).
    EditBase,
    /// Start 1C without the dark look (libv8dark), as it is.
    LookOriginal,
    /// Download and install the platform for this mask (`8.3.25`, empty: the newest) in «Загрузка».
    InstallPlatform(String),
    /// Install these Debian/Ubuntu packages: the system asks the user's password in its own window (pkexec);
    /// the launcher never sees it.
    InstallPackages(Vec<String>),
    /// Give 1C the libraries built into the window (libwoff2dec.so.1.0.2 …): the setting back on.
    UseBundledLibs,
    /// A command for the user to run themselves.
    CopyCommand(String),
    /// Show the folder in the file manager.
    OpenFolder(PathBuf),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// 1C will not start like this.
    Error,
    /// It may start, but something is off.
    Warning,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub severity: Severity,
    /// A short stable code (tests, logs): `no-platform`, `no-folder`, `missing-lib` …
    pub code: &'static str,
    pub title: String,
    pub detail: String,
    /// What the launcher can do about it, the main one first.
    pub fixes: Vec<Fix>,
}

fn f(severity: Severity, code: &'static str, title: &str, detail: String, fix: Option<Fix>) -> Finding {
    Finding { severity, code, title: title.into(), detail, fixes: fix.into_iter().collect() }
}

/// The checks that need no start: the platform for the base's mask, the folder of a file base and its
/// `1Cv8.1CD`, a thin client in the platform when the base asks for one. `chosen` is the platform the base
/// starts with (None: no platform fits).
pub fn check_base(ib: &Infobase, platforms: &[Platform], chosen: Option<&Platform>) -> Vec<Finding> {
    use Severity::*;
    let mut out = vec![];
    match chosen {
        None if platforms.is_empty() => out.push(f(
            Error,
            "no-platforms",
            "Платформа 1С не найдена",
            "Ни одной установленной платформы 1С: установите её (раздел «Загрузка») или укажите папку платформ в «Настройках».".into(),
            Some(Fix::InstallPlatform(ib.version.clone())),
        )),
        None => {
            let best = platforms.iter().filter(|p| p.has_client()).max_by(|a, b| a.version.cmp(&b.version)).or_else(|| platforms.iter().max_by(|a, b| a.version.cmp(&b.version)));
            let have: Vec<String> = platforms.iter().map(|p| p.version_text()).collect();
            let mut x = f(
                Error,
                "no-platform",
                "Нет платформы для этой базы",
                format!("База просит версию «{}», установлены: {}.", ib.version, have.join(", ")),
                Some(Fix::InstallPlatform(ib.version.clone())),
            );
            x.fixes.extend(best.map(|p| Fix::UsePlatform(p.version_text())));
            out.push(x);
            if !ib.version.is_empty() {
                out.push(f(Warning, "version-mask", "Маска версии в списке баз", format!("Убрать маску «{}» — подойдёт любая установленная платформа.", ib.version), Some(Fix::ClearVersionMask)));
            }
        }
        Some(p) => {
            if !p.has_client() {
                out.push(f(Error, "no-client", "В платформе нет клиента", format!("{}: установлен только сервер или ibcmd, клиента 1cv8 нет.", p.version_text()), None));
            } else if ib.app.eq_ignore_ascii_case("ThinClient") && p.program("1cv8c").is_none() {
                out.push(f(Warning, "no-thin", "Нет тонкого клиента", format!("База открывается тонким клиентом, а в {} нет 1cv8c.", p.version_text()), None));
            }
        }
    }
    if ib.kind() == "file" {
        let dir = PathBuf::from(&ib.connect["File"]);
        if !dir.is_dir() {
            out.push(f(Error, "no-folder", "Нет каталога базы", format!("{} не найден: база перенесена, диск не подключён или путь с ошибкой.", dir.display()), Some(Fix::EditBase)));
        } else if !dir.join("1Cv8.1CD").is_file() {
            out.push(f(Warning, "no-1cd", "В каталоге нет файла базы", format!("В {} нет 1Cv8.1CD: 1С предложит создать новую пустую базу.", dir.display()), Some(Fix::OpenFolder(dir))));
        } else if std::fs::OpenOptions::new().append(true).open(dir.join("1Cv8.1CD")).is_err() {
            out.push(f(Warning, "read-only", "Файл базы только для чтения", format!("{}: нет прав на запись — 1С откроет базу с ошибкой.", dir.join("1Cv8.1CD").display()), Some(Fix::OpenFolder(dir))));
        }
    }
    if ib.kind() == "other" {
        out.push(f(Error, "no-connect", "Непонятно, где база", "В строке Connect нет ни File, ни Srvr+Ref, ни ws.".into(), Some(Fix::EditBase)));
    }
    out
}

/// The package manager of this system, by its program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pm {
    Apt,
    Pacman,
    Dnf,
}

impl Pm {
    pub fn detect() -> Option<Pm> {
        let has = |p: &str| ["/usr/bin", "/bin", "/usr/sbin"].iter().any(|d| std::path::Path::new(d).join(p).is_file());
        if has("apt-get") {
            Some(Pm::Apt)
        } else if has("pacman") {
            Some(Pm::Pacman)
        } else if has("dnf") {
            Some(Pm::Dnf)
        } else {
            None
        }
    }

    /// The install command a user types (`sudo …`).
    pub fn command_line(self, pkgs: &[&str]) -> String {
        let p = pkgs.join(" ");
        match self {
            Pm::Apt => format!("sudo apt install {p}"),
            Pm::Pacman => format!("sudo pacman -S {p}"),
            Pm::Dnf => format!("sudo dnf install {p}"),
        }
    }

    fn argv(self) -> [&'static str; 3] {
        match self {
            Pm::Apt => ["apt-get", "install", "-y"],
            Pm::Pacman => ["pacman", "-S", "--noconfirm"],
            Pm::Dnf => ["dnf", "install", "-y"],
        }
    }
}

/// The package of a library 1C asks for: Debian/Ubuntu, Arch, Fedora names (None: not known there).
fn package_of(lib: &str, pm: Pm) -> Option<&'static str> {
    type Row = (&'static str, &'static str, &'static str, &'static str);
    const P: &[Row] = &[
        ("libwoff2", "libwoff1", "woff2", "woff2"),
        ("libbrotli", "libbrotli1", "brotli", "brotli"),
        ("libwebkit2gtk-4.0", "libwebkit2gtk-4.0-37", "webkit2gtk", "webkit2gtk4.0"),
        ("libwebkit2gtk-4.1", "libwebkit2gtk-4.1-0", "webkit2gtk-4.1", "webkit2gtk4.1"),
        ("libwebkitgtk-3.0", "libwebkitgtk-3.0-0", "", ""),
        ("libjavascriptcoregtk", "libjavascriptcoregtk-4.0-18", "webkit2gtk", "webkit2gtk4.0"),
        ("libgtk-3", "libgtk-3-0", "gtk3", "gtk3"),
        ("libGLU", "libglu1-mesa", "glu", "mesa-libGLU"),
        ("libgsf-1", "libgsf-1-114", "libgsf", "libgsf"),
        ("libMagickWand", "libmagickwand-6.q16-6", "imagemagick", "ImageMagick-libs"),
        ("libfreetype", "libfreetype6", "freetype2", "freetype"),
        ("libfontconfig", "libfontconfig1", "fontconfig", "fontconfig"),
        ("libSM", "libsm6", "libsm", "libSM"),
        ("libICE", "libice6", "libice", "libICE"),
        ("libXt", "libxt6", "libxt", "libXt"),
        ("libgl", "libgl1", "libglvnd", "libglvnd-glx"),
        ("libEGL", "libegl1", "libglvnd", "libglvnd-egl"),
        ("libsecret-1", "libsecret-1-0", "libsecret", "libsecret"),
        ("libenchant", "libenchant-2-2", "enchant", "enchant2"),
    ];
    let r = P.iter().find(|r| lib.starts_with(r.0))?;
    let name = match pm {
        Pm::Apt => r.1,
        Pm::Pacman => r.2,
        Pm::Dnf => r.3,
    };
    (!name.is_empty()).then_some(name)
}

/// `…: error while loading shared libraries: libX.so.1: cannot open …` → the libraries.
fn missing_libs(output: &str) -> Vec<String> {
    let re = regex::Regex::new(r"error while loading shared libraries: ([^:\s]+)").unwrap();
    let mut v: Vec<String> = re.captures_iter(output).map(|c| c[1].to_string()).collect();
    v.dedup();
    v
}

/// What a failed start left: `code` — its exit code (None: killed by a signal), `output` — what 1C printed.
/// `dark` — the start had the dark look on.
pub fn read_start(code: Option<i32>, output: &str, dark: bool) -> Vec<Finding> {
    read_start_on(code, output, dark, Pm::detect(), &crate::runtime::bundled())
}

/// [`read_start`] for a package manager `pm` and the libraries built into the window (`bundled`).
pub fn read_start_on(code: Option<i32>, output: &str, dark: bool, pm: Option<Pm>, bundled: &[String]) -> Vec<Finding> {
    use Severity::*;
    let mut out = vec![];
    let low = output.to_lowercase();
    let libs = missing_libs(output);
    if !libs.is_empty() {
        let mut x = f(Error, "missing-lib", "Не хватает библиотеки", format!("1С не нашла: {}. Установите её пакетом своей системы.", libs.join(", ")), None);
        if libs.iter().any(|l| bundled.contains(l)) {
            x.fixes.push(Fix::UseBundledLibs);
        }
        if let Some(pm) = pm {
            let mut pkgs: Vec<&str> = libs.iter().filter_map(|l| package_of(l, pm)).collect();
            pkgs.dedup();
            if !pkgs.is_empty() {
                x.fixes.push(Fix::InstallPackages(pkgs.iter().map(|p| p.to_string()).collect()));
                x.fixes.push(Fix::CopyCommand(pm.command_line(&pkgs)));
            }
        }
        out.push(x);
    }
    if low.contains("cannot open display") || low.contains("can't open display") || low.contains("не удалось открыть дисплей") {
        out.push(f(Error, "no-display", "Нет графического экрана", "1С не видит экран (DISPLAY). Запускайте из рабочего стола, не из ssh без X.".into(), None));
    }
    if low.contains("лицензи") || low.contains("license") {
        out.push(f(Error, "license", "Нет лицензии 1С", "1С не нашла лицензию. Проверьте, что она активирована для этого пользователя и этого компьютера; файлы лицензий не меняйте вручную.".into(), None));
    }
    if low.contains("используется другим") || low.contains("database is locked") || low.contains("заблокирован") {
        out.push(f(Error, "locked", "База занята", "Файл базы открыт другим процессом 1С (или остался после сбоя). Закройте другие сеансы этой базы.".into(), None));
    }
    if low.contains("не поддерживается данной версией") || low.contains("версия формата") || low.contains("format version") {
        out.push(f(Error, "base-format", "База новее платформы", "Формат базы не поддерживается этой версией платформы: установите или выберите более новую платформу.".into(), Some(Fix::InstallPlatform(String::new()))));
    }
    if low.contains("permission denied") || low.contains("отказано в доступе") {
        out.push(f(Error, "permission", "Нет прав", "Системе не хватило прав на файл или каталог (см. журнал ниже).".into(), None));
    }
    let crashed = code.is_none() || low.contains("segmentation fault") || low.contains("core dumped");
    if crashed {
        out.push(f(
            Error,
            "crash",
            "1С упала",
            if dark { "Процесс завершился аварийно. Попробуйте без тёмного вида — если поможет, это ошибка libv8dark.".into() } else { "Процесс завершился аварийно (сигнал).".into() },
            dark.then_some(Fix::LookOriginal),
        ));
    }
    if out.is_empty() {
        let what = match code {
            Some(c) => format!("код {c}"),
            None => "сигнал".into(),
        };
        out.push(f(Warning, "unknown", "1С завершилась сразу", format!("Завершилась с {what}; известных причин в её выводе нет — см. журнал ниже."), None));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn platform(dir: &std::path::Path, v: &str, client: bool) -> Platform {
        let d = dir.join(v);
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join(if client { crate::exe_name("1cv8") } else { crate::exe_name("ibcmd") });
        std::fs::write(&exe, "").unwrap();
        crate::find_platforms(&[dir.to_path_buf()]).into_iter().find(|p| p.version_text() == v).unwrap_or_else(|| panic!("platform {v}"))
    }

    fn codes(v: &[Finding]) -> Vec<&str> {
        v.iter().map(|x| x.code).collect()
    }

    #[test]
    fn base_checks() {
        let tmp = tempfile::tempdir().unwrap();
        let p = platform(tmp.path(), "8.3.25.1394", true);
        let mut ib = Infobase::new("A", &[("File", tmp.path().join("нет").to_str().unwrap())]);
        ib.version = "8.5".into();
        let r = check_base(&ib, std::slice::from_ref(&p), None);
        assert_eq!(codes(&r), ["no-platform", "version-mask", "no-folder"]);
        assert_eq!(r[0].fixes, [Fix::InstallPlatform("8.5".into()), Fix::UsePlatform("8.3.25.1394".into())]);
        assert_eq!(r[1].fixes, [Fix::ClearVersionMask]);
        assert_eq!(r[2].fixes, [Fix::EditBase]);
        assert_eq!(check_base(&ib, &[], None)[0].fixes, [Fix::InstallPlatform("8.5".into())]);
        assert_eq!(codes(&check_base(&ib, &[], None)), ["no-platforms", "no-folder"]);
        let dir = tmp.path().join("base");
        std::fs::create_dir_all(&dir).unwrap();
        let ib = Infobase::new("B", &[("File", dir.to_str().unwrap())]);
        assert_eq!(codes(&check_base(&ib, std::slice::from_ref(&p), Some(&p))), ["no-1cd"]);
        std::fs::write(dir.join("1Cv8.1CD"), "x").unwrap();
        assert!(check_base(&ib, std::slice::from_ref(&p), Some(&p)).is_empty());
        let server = Infobase::new("S", &[("Srvr", "srv"), ("Ref", "b")]);
        assert!(check_base(&server, std::slice::from_ref(&p), Some(&p)).is_empty());
    }

    /// Sample outputs of failed starts (as 1C prints them on Linux).
    #[test]
    fn start_logs() {
        let libs = "/opt/1cv8/x86_64/8.3.25.1394/1cv8: error while loading shared libraries: libwebkitgtk-3.0.so.0: cannot open shared object file: No such file or directory\n";
        let r = read_start_on(Some(127), libs, false, Some(Pm::Apt), &[]);
        assert_eq!(codes(&r), ["missing-lib"]);
        assert_eq!(r[0].fixes, [Fix::InstallPackages(vec!["libwebkitgtk-3.0-0".into()]), Fix::CopyCommand("sudo apt install libwebkitgtk-3.0-0".into())]);
        // 8.5 on Arch: the bundled library first, then the system's package
        let woff = "/opt/1cv8/x86_64/8.5.4.2072/1cv8c: error while loading shared libraries: libwoff2dec.so.1.0.2: cannot open shared object file: No such file or directory";
        let bundled = vec!["libwoff2dec.so.1.0.2".to_string()];
        let r = read_start_on(Some(127), woff, false, Some(Pm::Pacman), &bundled);
        assert_eq!(r[0].fixes, [Fix::UseBundledLibs, Fix::InstallPackages(vec!["woff2".into()]), Fix::CopyCommand("sudo pacman -S woff2".into())]);
        assert_eq!(read_start_on(Some(127), woff, false, Some(Pm::Dnf), &[])[0].fixes[1], Fix::CopyCommand("sudo dnf install woff2".into()));
        assert_eq!(read_start_on(Some(127), woff, false, Some(Pm::Apt), &[])[0].fixes[1], Fix::CopyCommand("sudo apt install libwoff1".into()));
        assert_eq!(read_start_on(Some(127), woff, false, None, &[])[0].fixes, []);
        assert_eq!(codes(&read_start(Some(1), "(1cv8:4242): Gtk-WARNING **: 10:00:00.000: cannot open display: :0", false)), ["no-display"]);
        assert_eq!(codes(&read_start(Some(1), "Не найдена лицензия", false)), ["license"]);
        let crash = read_start(None, "", true);
        assert_eq!(codes(&crash), ["crash"]);
        assert_eq!(crash[0].fixes, [Fix::LookOriginal]);
        assert!(read_start(None, "", false)[0].fixes.is_empty());
        assert_eq!(codes(&read_start(Some(3), "что-то своё", false)), ["unknown"]);
        assert_eq!(codes(&read_start(Some(1), "Файл базы данных используется другим процессом", false)), ["locked"]);
    }
}

/// The installer command for packages: `pkexec apt-get install -y …` where the system has both (the password
/// is asked by the system's own window), None elsewhere (then only the command is copied).
pub fn install_command(pkgs: &[String]) -> Option<Vec<String>> {
    if cfg!(windows) || pkgs.is_empty() {
        return None;
    }
    let pm = Pm::detect()?;
    if !["/usr/bin", "/bin"].iter().any(|d| std::path::Path::new(d).join("pkexec").is_file()) {
        return None;
    }
    let mut c = vec!["pkexec".to_string()];
    c.extend(pm.argv().iter().map(|s| s.to_string()));
    c.extend(pkgs.iter().filter(|p| p.chars().all(|ch| ch.is_ascii_alphanumeric() || ".-+".contains(ch))).cloned());
    Some(c)
}

/// The releases.1c.ru product of a platform mask: `8.5…` → Platform85, else Platform83.
pub fn platform_product(mask: &str) -> &'static str {
    if mask.starts_with("8.5") { "Platform85" } else { "Platform83" }
}
