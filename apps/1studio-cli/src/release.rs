//! `1studio-cli release …`: the terminal side of 1C_Loader (releases.1c.ru, templates, libraries,
//! the base list and EDT workspaces). Ported from 1C_Loader apps/onec-loader-cli/src/lib.rs.

use clap::{Parser, Subcommand};
use onec_releases::app::select;
use onec_releases::model::{FileEntry, Kind, LocalItem};
use onec_releases::{App, SiteError};
use serde_json::json;
use std::ffi::OsString;
use std::io::{IsTerminal, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

#[derive(Parser, Debug)]
#[command(name = "1studio-cli release", version, about = "Релизы 1С с releases.1c.ru: список, выборочная загрузка, что уже установлено", long_about = None)]
pub struct Cli {
    /// Вывод в JSON (для скриптов)
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub cmd: Option<Cmd>,
}

#[derive(Subcommand, Debug)]
pub enum Cmd {
    /// Войти своей учётной записью 1С: `login`, `login ЛОГИН`, `login ЛОГИН ПАРОЛЬ`, `login -N ЛОГИН -P ПАРОЛЬ`.
    /// Пароль запоминается (хранилище паролей ОС, иначе зашифрованный auth.json) и больше не спрашивается.
    Login {
        /// Логин портала 1С
        #[arg(value_name = "ЛОГИН")]
        user_arg: Option<String>,
        /// Пароль (лучше не указывать: останется в истории терминала — программа спросит скрыто)
        #[arg(value_name = "ПАРОЛЬ")]
        password_arg: Option<String>,
        /// Логин портала 1С
        #[arg(short = 'N', long, visible_short_alias = 'u', conflicts_with = "user_arg")]
        user: Option<String>,
        /// Пароль; `-P -` — прочитать из stdin
        #[arg(short = 'P', long, conflicts_with = "password_arg", allow_hyphen_values = true)]
        password: Option<String>,
        /// Читать пароль из stdin (для скриптов)
        #[arg(long)]
        password_stdin: bool,
        /// Не сохранять пароль
        #[arg(long)]
        no_remember: bool,
    },
    /// Выйти и удалить сохранённый пароль
    Logout,
    /// Продукты (платформа, EDT, конфигурации)
    Products {
        /// Обновить с сайта
        #[arg(short, long)]
        refresh: bool,
        /// Фильтр по имени или коду
        #[arg(short, long)]
        filter: Option<String>,
        /// platform | edt | config | other
        #[arg(short, long)]
        kind: Option<String>,
    },
    /// Версии продукта с отметками: установлено, скачано, новее
    Releases {
        nick: String,
        #[arg(short, long)]
        refresh: bool,
        /// Сколько последних версий показать
        #[arg(short = 'n', long, default_value_t = 20)]
        limit: usize,
    },
    /// Файлы версии
    Files {
        nick: String,
        version: String,
        #[arg(short, long)]
        refresh: bool,
    },
    /// Скачать файлы версии: выбранные по маске (-f) или все (--all)
    Download {
        nick: String,
        version: String,
        /// Маска имени или описания файла, например deb64* (можно несколько)
        #[arg(short, long = "file")]
        files: Vec<String>,
        #[arg(long)]
        all: bool,
        /// Папка (по умолчанию из настроек)
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Что есть на этом компьютере: платформы, EDT, шаблоны конфигураций, загрузки
    Local {
        #[arg(short, long)]
        kind: Option<String>,
    },
    /// Библиотеки — папки для релизов (как в Steam): list | add ИМЯ ПАПКА | remove ИМЯ | default ИМЯ
    Library {
        #[command(subcommand)]
        cmd: Option<LibCmd>,
    },
    /// Перенести релиз в другую библиотеку (копирование с проверкой, источник удаляется в конце)
    Move {
        nick: String,
        version: String,
        /// Куда: имя библиотеки
        #[arg(long)]
        to: String,
        /// Откуда (по умолчанию — где релиз найден)
        #[arg(long)]
        from: Option<String>,
    },
    /// Установить скачанную конфигурацию в каталог шаблонов 1С (tmplts); для платформы и EDT — подсказка
    Install {
        nick: String,
        version: String,
        /// Каталог шаблонов (по умолчанию — как в 1С / настройках)
        #[arg(long)]
        templates: Option<PathBuf>,
    },
    /// Список баз 1С (ibases.v8i): list | add | remove | open. Меняется только список, данные баз не трогаются
    Bases {
        #[command(subcommand)]
        cmd: Option<BaseCmd>,
    },
    /// Рабочие области 1C:EDT: list | add ПАПКА | remove ПАПКА | open ПАПКА
    Workspaces {
        #[command(subcommand)]
        cmd: Option<WsCmd>,
    },
    /// Папки 1С и Конфигуратора: шаблоны, список баз, настройки и кэш, программы
    Folders,
    /// Настройки: показать или изменить (key=value)
    Config {
        /// download_dir=… | templates_dir=… | ibases_path=… | interval_ms=… | site=… | platform_root=… | edt_root=… | template_root=… | standard_roots=false | portable=on | alias=NICK:Папка
        set: Vec<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum BaseCmd {
    /// Базы из списка: группа, вид, расположение (без логинов и паролей)
    List,
    /// Добавить в список существующую базу: --file КАТАЛОГ или --server СЕРВЕР --base ИМЯ
    Add {
        name: String,
        #[arg(long, conflicts_with_all = ["server", "base"])]
        file: Option<String>,
        #[arg(long, requires = "base")]
        server: Option<String>,
        #[arg(long, requires = "server")]
        base: Option<String>,
        /// Группа в списке, например /Работа
        #[arg(long, default_value = "/")]
        folder: String,
    },
    /// Убрать базу из списка (файлы базы остаются; нужен --yes)
    Remove {
        name: String,
        #[arg(long)]
        yes: bool,
    },
    /// Открыть базу: в режиме 1С:Предприятие или Конфигуратора (--designer)
    Open {
        name: String,
        #[arg(long)]
        designer: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum WsCmd {
    /// Рабочие области: из списка EDT и добавленные вручную
    List,
    /// Добавить папку в список
    Add { path: String },
    /// Убрать из списка (папка остаётся на диске)
    Remove { path: String },
    /// Открыть в 1C:EDT
    Open { path: String },
}

#[derive(Subcommand, Debug)]
pub enum LibCmd {
    /// Список библиотек: место на диске и релизы
    List,
    /// Добавить библиотеку
    Add { name: String, path: String },
    /// Убрать из списка (файлы остаются на диске)
    Remove { name: String },
    /// Сделать библиотекой по умолчанию (туда идут новые загрузки)
    Default { name: String },
}

pub fn run<I: IntoIterator<Item = T>, T: Into<OsString> + Clone>(args: I) -> i32 {
    let cli = match Cli::try_parse_from(args) {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() { 2 } else { 0 };
        }
    };
    let Some(cmd) = cli.cmd else {
        let _ = <Cli as clap::CommandFactory>::command().print_help();
        return 0;
    };
    let mut app = match App::open_default() {
        Ok(a) => a,
        Err(e) => return fail(&format!("Папка данных: {e}")),
    };
    match execute(&mut app, cmd, cli.json, &mut std::io::stdout()) {
        Ok(()) => 0,
        Err(e) => fail(&e),
    }
}

fn fail(msg: &str) -> i32 {
    eprintln!("Ошибка: {msg}");
    1
}

fn kind_of(s: &str) -> Result<Kind, String> {
    Ok(match s.to_lowercase().as_str() {
        "platform" | "платформа" => Kind::Platform,
        "edt" => Kind::Edt,
        "config" | "конфигурация" => Kind::Config,
        "other" => Kind::Other,
        x => return Err(format!("неизвестный вид: {x} (platform, edt, config, other)")),
    })
}

fn e(err: SiteError) -> String {
    err.to_string()
}

fn mark(b: bool, s: &str) -> &str {
    if b { s } else { "" }
}

pub fn execute(app: &mut App, cmd: Cmd, as_json: bool, out: &mut dyn Write) -> Result<(), String> {
    let w = |out: &mut dyn Write, s: String| writeln!(out, "{s}").map_err(|e| e.to_string());
    let j = |out: &mut dyn Write, v: serde_json::Value| writeln!(out, "{}", serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string());
    match cmd {
        Cmd::Login { user_arg, password_arg, user, password, password_stdin, no_remember } => {
            let user = match user.or(user_arg).or_else(|| Some(app.settings.login.clone()).filter(|l| !l.is_empty())) {
                Some(u) => u,
                None => prompt("Логин: ")?,
            };
            let password = password.or(password_arg);
            let from_stdin = password.as_deref() == Some("-") || (password.is_none() && (password_stdin || !std::io::stdin().is_terminal()));
            let pw = if from_stdin {
                let mut s = String::new();
                std::io::stdin().read_to_string(&mut s).map_err(|e| e.to_string())?;
                s.trim_end_matches(['\r', '\n']).to_string()
            } else if let Some(p) = password {
                eprintln!("Внимание: пароль из командной строки остаётся в истории терминала; лучше `1studio-cli release login {user}` — пароль спросят скрыто.");
                p
            } else {
                rpassword::prompt_password("Пароль: ").map_err(|e| e.to_string())?
            };
            let saved = app.login(&user, &pw, !no_remember).map_err(e)?;
            match &saved {
                onec_releases::secret::Saved::Failed(_) => eprintln!(
                    "Внимание: {}. При следующем запуске войдите снова или задайте ONEC_LOADER_PASSWORD.",
                    saved.warning().unwrap_or_default()
                ),
                _ => {
                    if let Some(warn) = saved.warning() {
                        eprintln!("Внимание: {warn}.");
                    }
                }
            }
            let where_ = match &saved {
                onec_releases::secret::Saved::Keyring => "keyring",
                onec_releases::secret::Saved::File(_) => "file",
                _ => "",
            };
            if as_json {
                j(out, json!({"ok": true, "user": user, "remembered": saved.remembered(), "stored": where_}))
            } else {
                w(out, format!("Вход выполнен: {user}"))
            }
        }
        Cmd::Logout => {
            app.logout()?;
            w(out, "Сохранённый пароль удалён (хранилище ОС и auth.json).".into())
        }
        Cmd::Products { refresh, filter, kind } => {
            let kind = kind.as_deref().map(kind_of).transpose()?;
            let f = filter.unwrap_or_default().to_lowercase();
            let list: Vec<_> = app
                .products(refresh)
                .map_err(e)?
                .into_iter()
                .filter(|p| kind.is_none_or(|k| p.kind == k))
                .filter(|p| f.is_empty() || p.nick.to_lowercase().contains(&f) || p.name.to_lowercase().contains(&f))
                .collect();
            if as_json {
                return j(out, json!(list));
            }
            for p in &list {
                w(out, format!("{:<28} {:<16} {:<9} {}", p.nick, p.latest, p.date, p.name))?;
            }
            w(out, format!("Всего: {}", list.len()))
        }
        Cmd::Releases { nick, refresh, limit } => {
            let (p, st) = app.status(&nick, refresh).map_err(e)?;
            if as_json {
                return j(out, json!({"product": p, "releases": st}));
            }
            if !p.name.is_empty() {
                w(out, p.name.clone())?;
            }
            for s in st.iter().take(limit) {
                let marks = [mark(s.installed, "установлена"), mark(s.downloaded, "скачана"), mark(s.newer, "новее")].into_iter().filter(|m| !m.is_empty()).collect::<Vec<_>>().join(", ");
                w(out, format!("{:<16} {:<9} {:<24} {}", s.release.version, s.release.date, marks, s.release.note))?;
            }
            Ok(())
        }
        Cmd::Files { nick, version, refresh } => {
            let files = app.files(&nick, &version, refresh).map_err(e)?;
            if as_json {
                return j(out, json!(files));
            }
            for f in &files {
                let have = app.target(None, &nick, &version, f).is_file();
                w(out, format!("{} {:<48} {}", if have { "✓" } else { " " }, f.name, f.title))?;
            }
            Ok(())
        }
        Cmd::Download { nick, version, files: patterns, all, out: dir } => {
            let files = app.files(&nick, &version, false).map_err(e)?;
            let chosen: Vec<FileEntry> = if all { files.clone() } else { select(&files, &patterns).into_iter().cloned().collect() };
            if chosen.is_empty() {
                let names = files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join("\n  ");
                return Err(if patterns.is_empty() && !all {
                    format!("укажите -f МАСКА или --all. Файлы версии:\n  {names}")
                } else {
                    format!("по маске ничего не найдено. Файлы версии:\n  {names}")
                });
            }
            let cancel = AtomicBool::new(false);
            let quiet = as_json || !std::io::stderr().is_terminal();
            let paths = app
                .download(&nick, &version, &chosen, dir.as_deref(), &mut |i, n, name, d, t| {
                    if !quiet {
                        let pct = t.filter(|t| *t > 0).map(|t| format!("{:>3}%", d * 100 / t)).unwrap_or_default();
                        eprint!("\r[{}/{}] {name} {} МБ {pct}   ", i + 1, n, d / 1_048_576);
                    }
                }, &cancel)
                .map_err(e)?;
            if !quiet {
                eprintln!();
            }
            if as_json {
                return j(out, json!(paths));
            }
            for p in &paths {
                w(out, p.display().to_string())?;
            }
            Ok(())
        }
        Cmd::Local { kind } => {
            let kind = kind.as_deref().map(kind_of).transpose()?;
            let items: Vec<LocalItem> = app.local().into_iter().filter(|i| kind.is_none_or(|k| i.kind == k)).collect();
            if as_json {
                return j(out, json!(items));
            }
            for i in &items {
                w(out, format!("{:<10} {:<20} {:<16} {:<10} {}", format!("{:?}", i.kind).to_lowercase(), i.name, i.version, i.source, i.location))?;
            }
            w(out, format!("Найдено: {}", items.len()))
        }
        Cmd::Library { cmd } => {
            use onec_releases::library;
            match cmd.unwrap_or(LibCmd::List) {
                LibCmd::List => {
                    let all = library::info(&app.settings);
                    if as_json {
                        return j(out, json!(all));
                    }
                    for l in &all {
                        let gb = |b: u64| format!("{:.1} ГБ", b as f64 / 1073741824.0);
                        w(out, format!("{}{}  {}  занято {}, свободно {} из {}", l.name, if l.default { " (по умолчанию)" } else { "" }, l.path, gb(l.used), gb(l.free), gb(l.total)))?;
                        for r in &l.releases {
                            w(out, format!("    {:<24} {:<16} {:>10.1} МБ  файлов: {}", r.nick, r.version, r.size as f64 / 1048576.0, r.files))?;
                        }
                    }
                    Ok(())
                }
                LibCmd::Add { name, path } => {
                    app.edit_settings(|s| library::add(s, &name, &path))?;
                    w(out, format!("Добавлена библиотека «{name}»: {path}"))
                }
                LibCmd::Remove { name } => {
                    app.edit_settings(|s| library::remove(s, &name))?;
                    w(out, format!("Библиотека «{name}» убрана из списка; файлы остались на диске"))
                }
                LibCmd::Default { name } => {
                    app.edit_settings(|s| library::set_default(s, &name))?;
                    w(out, format!("Новые загрузки — в «{name}»"))
                }
            }
        }
        Cmd::Bases { cmd } => {
            use onec_releases::workspace as ws;
            let list = ws::ibases_path(&app.settings).ok_or("список баз не задан: config ibases_path=…")?;
            match cmd.unwrap_or(BaseCmd::List) {
                BaseCmd::List => {
                    let all = ws::infobases(&list);
                    if as_json {
                        return j(out, json!({ "list": list.display().to_string(), "bases": all }));
                    }
                    w(out, format!("Список: {}", list.display()))?;
                    for b in &all {
                        w(out, format!("  {:<32} {:<7} {:<20} {}{}", b.name, b.kind, b.folder, b.location, if b.exists { "" } else { "  (нет каталога)" }))?;
                    }
                    Ok(())
                }
                BaseCmd::Add { name, file, server, base, folder } => {
                    let c = ws::connect_string(file.as_deref().unwrap_or(""), server.as_deref().unwrap_or(""), base.as_deref().unwrap_or(""))?;
                    ws::add_infobase(&list, &name, &c, &folder)?;
                    w(out, format!("База «{name}» добавлена в список {}", list.display()))
                }
                BaseCmd::Remove { name, yes } => {
                    if !ws::infobases(&list).iter().any(|b| b.name == name) {
                        return Err(format!("базы «{name}» нет в списке"));
                    }
                    if !yes {
                        return Err(format!("уберёт «{name}» из списка {} (файлы базы останутся). Повторите с --yes", list.display()));
                    }
                    ws::remove_infobase(&list, &name)?;
                    w(out, format!("База «{name}» убрана из списка; данные базы не тронуты, прежний список — {}.bak", list.display()))
                }
                BaseCmd::Open { name, designer } => {
                    let (bin, args) = ws::open_infobase(&app.settings, &name, if designer { "designer" } else { "enterprise" })?;
                    std::process::Command::new(&bin).args(&args).spawn().map_err(|e| format!("{}: {e}", bin.display()))?;
                    w(out, format!("Запущено: {} {}", bin.display(), args[0]))
                }
            }
        }
        Cmd::Workspaces { cmd } => {
            use onec_releases::workspace as ws;
            match cmd.unwrap_or(WsCmd::List) {
                WsCmd::List => {
                    let all = ws::edt_workspaces(&app.settings);
                    if as_json {
                        return j(out, json!(all));
                    }
                    for x in &all {
                        let state = if !x.exists { "нет папки".to_string() } else { format!("проектов: {}", x.projects.len()) };
                        w(out, format!("  {:<60} {:<8} {}", x.path, if x.source == "recent" { "EDT" } else { "вручную" }, state))?;
                    }
                    Ok(())
                }
                WsCmd::Add { path } => {
                    app.edit_settings(|s| ws::add_workspace(s, &path))?;
                    w(out, format!("Добавлено: {path}"))
                }
                WsCmd::Remove { path } => {
                    app.edit_settings(|s| {
                        ws::remove_workspace(s, &path);
                        Ok(())
                    })?;
                    w(out, format!("Убрано из списка (папка осталась): {path}"))
                }
                WsCmd::Open { path } => {
                    let (bin, args) = ws::open_workspace(&app.settings, &path)?;
                    std::process::Command::new(&bin).args(&args).spawn().map_err(|e| format!("{}: {e}", bin.display()))?;
                    w(out, format!("Запущена 1C:EDT: {path}"))
                }
            }
        }
        Cmd::Folders => {
            let all = onec_releases::workspace::folders(&app.settings);
            if as_json {
                return j(out, json!(all));
            }
            for f in &all {
                w(out, format!("  {:<44} {}{}", f.title, f.path, if f.exists { "" } else { "  (нет)" }))?;
            }
            Ok(())
        }
        Cmd::Move { nick, version, to, from } => {
            use onec_releases::library;
            let from = match from {
                Some(f) => f,
                None => library::info(&app.settings)
                    .into_iter()
                    .find(|l| l.releases.iter().any(|r| r.nick == nick && r.version == version))
                    .map(|l| l.name)
                    .ok_or_else(|| format!("релиз {nick} {version} не найден ни в одной библиотеке"))?,
            };
            let mut last = std::time::Instant::now();
            let dst = library::move_release(&app.store, &app.settings, &nick, &version, &from, &to, &mut |d, t, name| {
                if !as_json && (last.elapsed().as_millis() > 500 || d == t) {
                    last = std::time::Instant::now();
                    eprint!("\r{:>5.1}%  {name:<40}", if t > 0 { d as f64 * 100.0 / t as f64 } else { 100.0 });
                }
            }, &AtomicBool::new(false))?;
            if !as_json {
                eprintln!();
            }
            if as_json { j(out, json!({"ok": true, "path": dst})) } else { w(out, format!("Перенесено: {}", dst.display())) }
        }
        Cmd::Install { nick, version, templates } => {
            let kind = app.product(&nick).kind;
            let mut last = std::time::Instant::now();
            let r = onec_releases::install::install(&app.store, &app.settings, kind, &nick, &version, templates.as_deref(), &mut |d, t, name| {
                if !as_json && (last.elapsed().as_millis() > 500 || d == t) {
                    last = std::time::Instant::now();
                    eprint!("\r{:>5.1}%  {name:<50}", if t > 0 { d as f64 * 100.0 / t as f64 } else { 100.0 });
                }
            }, &AtomicBool::new(false))?;
            if as_json {
                return j(out, json!(r));
            }
            eprintln!();
            w(out, format!("Установлено в шаблоны: {} {} — файлов {}", r.name, r.vendor, r.files))?;
            for f in &r.folders {
                w(out, format!("  {f}"))?;
            }
            Ok(())
        }
        Cmd::Config { set } => {
            let pairs = set.iter().map(|kv| kv.split_once('=').ok_or_else(|| format!("нужно key=value: {kv}"))).collect::<Result<Vec<_>, _>>()?;
            // Portable mode first: the other changes then go to the new data folder.
            for &(_, v) in pairs.iter().filter(|(k, _)| *k == "portable") {
                if v != "on" && v != "true" && v != "1" {
                    return Err("portable=on (выключить: удалите 1studio.portable и папку data рядом с программой)".into());
                }
                let dir = app.store.make_portable().map_err(|e| e.to_string())?;
                if onec_releases::env("HOME").is_none() {
                    app.store = onec_releases::store::Store::open(&dir).map_err(|e| e.to_string())?;
                }
                eprintln!("Переносной режим включён: данные — {} (если ONEC_LOADER_HOME не задан).", dir.display());
            }
            if !pairs.is_empty() {
                // Changes the settings as saved now (under a file lock): the window's changes stay.
                app.edit_settings(|s| {
                    for &(k, v) in &pairs {
                        match k {
                            "download_dir" => onec_releases::library::set_default_path(s, v),
                            "site" => s.site = v.into(),
                            "interval_ms" => {
                                let ms: u64 = v.parse().map_err(|_| format!("число: {v}"))?;
                                // Polite floor: never faster than two requests a second.
                                s.interval_ms = ms.max(500);
                            }
                            "platform_root" => s.platform_roots.push(v.into()),
                            "edt_root" => s.edt_roots.push(v.into()),
                            "template_root" => s.template_roots.push(v.into()),
                            "standard_roots" => s.standard_roots = v != "false" && v != "0",
                            "templates_dir" => s.templates_dir = v.into(),
                            "ibases_path" => s.ibases_path = v.into(),
                            "portable" => {}
                            "alias" => {
                                let (n, f) = v.split_once(':').ok_or("alias=NICK:Папка")?;
                                s.aliases.insert(n.into(), f.into());
                            }
                            _ => return Err(format!("неизвестный ключ: {k}")),
                        }
                    }
                    Ok(())
                })?;
            }
            let mut v = serde_json::to_value(&app.settings).unwrap();
            v["data_dir"] = json!(app.store.dir().display().to_string());
            j(out, v)
        }
    }
}

fn prompt(q: &str) -> Result<String, String> {
    eprint!("{q}");
    let mut s = String::new();
    std::io::stdin().read_line(&mut s).map_err(|e| e.to_string())?;
    Ok(s.trim().to_string())
}
