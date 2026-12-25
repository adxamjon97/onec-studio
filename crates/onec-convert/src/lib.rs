//! 1C_Converter (former edtconv): 1C cf/cfe/epf ↔ XML ↔ EDT and BSL checks, without the 1C platform.
//! The library holds the whole command line: `main()` is what `edtconv` runs, `main_from()` what
//! `1studio-cli convert` and `1studio-cli check` run.
/// A regex compiled once per process (a literal pattern): `re!(r"^\d+$").is_match(s)`.
#[macro_export]
macro_rules! re {
    ($p:expr) => {{
        static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new($p).unwrap());
        &*RE
    }};
}

mod check;
mod common;
mod container;
mod convert;
mod create;

thread_local! {
    /// Above 0 while a conversion runs inside another command (edtconv object, the window): its
    /// progress and summary lines stay off stderr.
    #[doc(hidden)]
    pub static QUIET: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// eprintln! unless [`QUIET`].
#[doc(hidden)]
#[macro_export]
macro_rules! say {
    ($($t:tt)*) => {
        if $crate::QUIET.with(|q| q.get()) == 0 {
            eprintln!($($t)*)
        }
    };
}

/// Runs `f` with the conversion messages off (nested calls allowed).
pub(crate) fn quietly<T>(f: impl FnOnce() -> T) -> T {
    QUIET.with(|q| q.set(q.get() + 1));
    struct Back;
    impl Drop for Back {
        fn drop(&mut self) {
            QUIET.with(|q| q.set(q.get().saturating_sub(1)));
        }
    }
    let _back = Back;
    f()
}
mod estimate;
mod from_bin;
mod from_edt;
mod profile;
mod to_bin;
mod to_edt;
mod tree;
pub mod sheet;

/// musl's own malloc makes the static Linux build ~10x slower (check: 38 s against 3.7 s).
#[cfg(target_env = "musl")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use anyhow::Result;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use container::dir as unpacked;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(
    name = "1C_Converter_cli",
    version,
    about = "Конвертер 1С cf/cfe/epf ↔ XML ↔ EDT и проверка BSL (без платформы 1С и EDT)"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Служебная: собрать текст управляемой формы из Form.xml (для сверки)
    #[command(hide = true)]
    FormBuild {
        input: PathBuf,
        #[arg(long, default_value = "83")]
        format: String,
        /// разрешать любые ссылки на объекты конфигурации детерминированными id
        #[arg(long)]
        fake_refs: bool,
    },
    /// Объекты конфигурации/расширения (XML или EDT): list, new <Вид> <Имя>, adopt <Вид> <Имя> --base <конфигурация>
    #[command(display_order = 200)]
    Object {
        /// list | new | adopt
        #[arg(value_name = "ДЕЙСТВИЕ")]
        action: String,
        /// Проект: выгрузка XML или проект EDT
        #[arg(value_name = "ПРОЕКТ")]
        project: PathBuf,
        /// Вид: CommonModule, Constant, Catalog, Document, Enum, Report, DataProcessor, InformationRegister, AccumulationRegister
        #[arg(value_name = "ВИД")]
        class: Option<String>,
        #[arg(value_name = "ИМЯ")]
        name: Option<String>,
        /// Синоним нового объекта (по умолчанию — из имени)
        #[arg(long)]
        synonym: Option<String>,
        /// Конфигурация, из которой заимствовать (adopt)
        #[arg(long)]
        base: Option<PathBuf>,
    },
    /// Распаковать контейнер cf/cfe/epf/erf в каталог
    #[command(display_order = 201)]
    Unpack {
        /// Файл cf/cfe/epf/erf
        #[arg(value_name = "ФАЙЛ")]
        input: PathBuf,
        /// Каталог для распаковки
        #[arg(value_name = "КАТАЛОГ")]
        out: PathBuf,
    },
    /// Собрать каталог обратно в контейнер
    #[command(display_order = 202)]
    Pack {
        /// Распакованный каталог
        #[arg(value_name = "КАТАЛОГ")]
        dir: PathBuf,
        /// Файл результата
        #[arg(value_name = "ФАЙЛ")]
        out: PathBuf,
    },
    /// Оценить время проверки или конвертации: размер источника и скорость на этом компьютере
    #[command(display_order = 204)]
    Estimate {
        /// check, check-bslls или направление (xml2edt, edt2epf…)
        #[arg(value_name = "КОМАНДА")]
        op: String,
        /// Источник
        #[arg(value_name = "ПУТЬ")]
        input: PathBuf,
        /// Вывести JSON
        #[arg(long)]
        json: bool,
    },
    /// Определить версию платформы файла, XML-выгрузки или проекта EDT
    #[command(display_order = 203)]
    Detect {
        /// Файл, XML-выгрузка или проект EDT
        #[arg(value_name = "ПУТЬ")]
        input: PathBuf,
    },
    /// Проверка BSL (правила BSL Language Server) и структуры: модуль, каталог, XML-выгрузка или проект EDT
    #[command(display_order = 100)]
    Check {
        /// Файл .bsl/.os, каталог, XML-выгрузка или проект EDT
        #[arg(value_name = "ПУТЬ")]
        input: PathBuf,
        /// Отчёт json BSL LS в файл (SonarQube: sonar.bsl.languageserver.reportPaths)
        #[arg(long, value_name = "ФАЙЛ")]
        json: Option<PathBuf>,
        /// Отчёт edtconv (json) в файл: правило, уровень error/warning, место, сообщение - для 1C_mod и скриптов
        #[arg(long, value_name = "ФАЙЛ")]
        report: Option<PathBuf>,
        /// Только эти правила через запятую (LineLength,ParseError,...)
        #[arg(long, value_delimiter = ',', value_name = "КЛЮЧИ")]
        rules: Vec<String>,
        /// Сколько замечаний вывести (итоги по правилам выводятся всегда)
        #[arg(long, default_value_t = 50, value_name = "ЧИСЛО")]
        limit: usize,
        /// Запустить ещё и BSL Language Server (все его правила) и объединить отчёты
        #[arg(long)]
        bsl_ls: bool,
        /// perf: только правила о скорости (сложность, запрос в цикле) и методы по риску
        #[arg(long, value_name = "ПРОФИЛЬ")]
        profile: Option<String>,
        /// Программа BSL LS (по умолчанию: $BSL_LS, bsl-language-server в PATH, копия расширения VS Code)
        #[arg(long, value_name = "ПУТЬ")]
        bsl_ls_path: Option<PathBuf>,
        /// Ещё папка правил JSON (кроме .edtconv/rules над ПУТЁМ)
        #[arg(long, value_name = "ПАПКА")]
        plugin_rules: Vec<PathBuf>,
        /// Настройки правил, как у BSL LS (diagnostics.mode, правило false/true/параметры); по умолчанию
        /// .bsl-language-server.json в ПУТИ или выше
        #[arg(long, value_name = "ФАЙЛ")]
        config: Option<PathBuf>,
    },
    /// Правила проверки: список, описание, свои правила JSON (тест, шаблон, схема)
    #[command(display_order = 101)]
    Rules {
        #[command(subcommand)]
        cmd: RulesCmd,
        /// Ещё папка правил JSON (по умолчанию .edtconv/rules над текущей папкой)
        #[arg(long, value_name = "ПАПКА", global = true)]
        plugin_rules: Vec<PathBuf>,
    },
}

#[derive(Subcommand)]
enum RulesCmd {
    /// Все правила: ключ, уровень, включено ли, источник, название
    List {
        /// Вывести JSON
        #[arg(long)]
        json: bool,
    },
    /// Описание правила с примерами "плохо/хорошо" (plugins: как писать свои правила)
    Show {
        #[arg(value_name = "КЛЮЧ")]
        key: String,
    },
    /// Проверить правило JSON: его примеры examples.bad/good и, если дан, файл .bsl
    Test {
        #[arg(value_name = "ПРАВИЛО.json")]
        rule: PathBuf,
        #[arg(value_name = "ПРИМЕР.bsl")]
        sample: Option<PathBuf>,
    },
    /// Шаблон нового правила JSON
    New {
        #[arg(value_name = "КЛЮЧ")]
        key: String,
    },
    /// JSON Schema файла правила
    Schema,
    /// Имена узлов грамматики BSL для query
    NodeKinds,
    /// Дерево разбора файла .bsl (S-выражение): из него пишут query
    Tree {
        #[arg(value_name = "ФАЙЛ.bsl")]
        file: PathBuf,
    },
}

fn rules_cmd(cmd: RulesCmd, dirs: &[PathBuf]) -> Result<()> {
    use bsl_check::plugin::PluginRule;
    let level = |kind: &str, sev: &str| match bsl_check::Level::of(kind, sev) {
        bsl_check::Level::Error => "error",
        _ => "warning",
    };
    match cmd {
        RulesCmd::List { json } => {
            check::set_plugins(check::load_plugins(Path::new("."), dirs));
            let all = check::all_rules();
            if json {
                let v: Vec<serde_json::Value> = all
                    .iter()
                    .map(|r| {
                        serde_json::json!({"key": r.key, "level": level(r.kind, r.severity), "type": r.kind,
                            "severity": r.severity, "enabled": r.default_on, "source": r.source, "name": r.name})
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&v)?);
            } else {
                for r in &all {
                    let on = if r.default_on { "+" } else { "-" };
                    println!("{on} {:<45} {:<7} {:<7} {}", r.key, level(r.kind, r.severity), r.source, r.name);
                }
                let errors = all.iter().filter(|r| level(r.kind, r.severity) == "error").count();
                println!("\nвсего {}: error {errors}, warning {}; + включено по умолчанию", all.len(), all.len() - errors);
            }
            Ok(())
        }
        RulesCmd::Show { key } => {
            if let Some(d) = check::rule_docs::doc(&key) {
                print!("{d}");
                return Ok(());
            }
            check::set_plugins(check::load_plugins(Path::new("."), dirs));
            let p = check::plugins().iter().find(|p| p.key == key).ok_or_else(|| anyhow::anyhow!("нет правила {key}: edtconv rules list"))?;
            println!("# {} ({})\n\nУровень: {}, файл {}\n\n{}", p.name, p.key, level(p.kind, p.severity), p.file.display(), p.description);
            for b in &p.bad {
                println!("\n```bsl\n// Плохо\n{b}\n```");
            }
            for g in &p.good {
                println!("\n```bsl\n// Хорошо\n{g}\n```");
            }
            Ok(())
        }
        RulesCmd::Test { rule, sample } => {
            let r = PluginRule::parse(&std::fs::read_to_string(&rule)?, &rule).map_err(|e| anyhow::anyhow!("{}: {e}", rule.display()))?;
            let errs = r.self_test();
            println!("{}: примеров плохо {}, хорошо {}", r.key, r.bad.len(), r.good.len());
            for e in &errs {
                println!("  ОШИБКА {e}");
            }
            if let Some(s) = sample {
                let text = std::fs::read_to_string(&s)?;
                let m = bsl_check::Module::parse(s.to_string_lossy().to_string(), &text);
                let found = r.check(&m);
                for d in &found {
                    println!("{}:{}:{}: {}", s.display(), d.range.0 .0 + 1, d.range.0 .1 + 1, d.message);
                }
                println!("найдено {}", found.len());
            }
            if !errs.is_empty() {
                std::process::exit(1);
            }
            if r.bad.is_empty() {
                println!("  совет: добавьте examples.bad и examples.good, чтобы правило проверяло себя");
            }
            println!("ок");
            Ok(())
        }
        RulesCmd::New { key } => {
            let v = serde_json::json!({
                "$schema": "https://edtconv.local/plugin-schema.json",
                "key": key,
                "name": "Короткое название правила",
                "description": "Почему так писать плохо и как надо.",
                "level": "warning",
                "message": "Замечание: {text}",
                "modules": [],
                "query": "(method_call name: (identifier) @name (#match? @name \"^(?i)(сообщить|message)$\")) @hit",
                "examples": {
                    "bad": ["Сообщить(\"Готово\");"],
                    "good": ["ОбщегоНазначения.СообщитьПользователю(\"Готово\");"]
                }
            });
            println!("{}", serde_json::to_string_pretty(&v)?);
            Ok(())
        }
        RulesCmd::Schema => {
            print!("{}", check::rule_docs::PLUGIN_SCHEMA);
            Ok(())
        }
        RulesCmd::NodeKinds => {
            for k in bsl_check::plugin::node_kinds() {
                println!("{k}");
            }
            Ok(())
        }
        RulesCmd::Tree { file } => {
            let text = std::fs::read_to_string(&file)?;
            let m = bsl_check::Module::parse(file.to_string_lossy().to_string(), &text);
            println!("{}", pretty_sexp(&m.tree.root_node(), &text));
            Ok(())
        }
    }
}

/// The tree as indented S-expression with field names and the text of leaves.
fn pretty_sexp(root: &bsl_check::tree_sitter::Node, text: &str) -> String {
    fn walk(n: bsl_check::tree_sitter::Node, field: Option<&str>, depth: usize, text: &str, out: &mut String) {
        if !n.is_named() {
            return;
        }
        out.push_str(&"  ".repeat(depth));
        if let Some(f) = field {
            out.push_str(f);
            out.push_str(": ");
        }
        out.push('(');
        out.push_str(n.kind());
        let mut c = n.walk();
        let kids: Vec<_> = n.children(&mut c).collect();
        if kids.iter().all(|k| !k.is_named()) {
            let t = &text[n.byte_range()];
            if t.chars().count() <= 80 && !t.contains('\n') {
                out.push_str(&format!(" {t:?}"));
            }
            out.push_str(")\n");
            return;
        }
        out.push('\n');
        for (i, k) in kids.iter().enumerate() {
            walk(*k, n.field_name_for_child(i as u32), depth + 1, text, out);
        }
        out.pop();
        out.push_str(")\n");
    }
    let mut s = String::new();
    walk(*root, None, 0, text, &mut s);
    s
}

/// clap's own words (Usage, Commands, Options, Print help) in Russian.
const HELP: &str = "{about-with-newline}\nИспользование: {usage}\n\n{all-args}{after-help}";

fn russian(c: clap::Command) -> clap::Command {
    c.help_template(HELP)
        .mut_args(|a| {
            let heading = if a.is_positional() {
                "Аргументы"
            } else {
                "Параметры"
            };
            a.help_heading(heading)
        })
        .subcommand_help_heading("Команды")
        .subcommand_value_name("КОМАНДА")
        .next_help_heading("Параметры")
        .disable_help_subcommand(true)
        .disable_help_flag(true)
        .disable_version_flag(true)
        .arg(
            clap::Arg::new("help")
                .short('h')
                .long("help")
                .action(clap::ArgAction::Help)
                .help("Показать справку"),
        )
        .mut_subcommands(russian)
}

/// The top command alone answers -V/--version: `edtconv 0.4.1`.
fn with_version(c: clap::Command) -> clap::Command {
    c.arg(
        clap::Arg::new("version")
            .short('V')
            .long("version")
            .action(clap::ArgAction::Version)
            .help("Показать версию"),
    )
}

/// Parses the command line; help and version are printed as clap renders them, with
/// `[OPTIONS]` in Russian, errors in Russian. Exit codes stay clap's (0 or 2).
fn parse(args: Vec<std::ffi::OsString>) -> clap::ArgMatches {
    // The name the program was started by: edtconv, or `1studio-cli convert` (given by the caller).
    let name = args
        .first()
        .and_then(|a| Some(Path::new(a).file_stem()?.to_string_lossy().to_string()))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "1C_Converter_cli".into());
    // the name also in «Usage:» lines: without it clap shows the file name as started (`edtconv.exe` on Windows)
    let name: &'static str = Box::leak(name.into_boxed_str());
    let cmd = with_version(russian(Cli::command().name(name).bin_name(name).subcommands(convert::commands())));
    match cmd.clone().try_get_matches_from(&args) {
        Ok(m) => m,
        Err(e) => {
            use clap::error::ErrorKind::*;
            match e.kind() {
                DisplayHelp | DisplayVersion | DisplayHelpOnMissingArgumentOrSubcommand => {
                    let text = e.render().to_string().replace("[OPTIONS]", "[ПАРАМЕТРЫ]");
                    if e.use_stderr() {
                        eprint!("{text}");
                    } else {
                        print!("{text}");
                    }
                }
                _ => eprintln!("{}", russian_error(&e, &command_path(&cmd, &args))),
            }
            std::process::exit(e.exit_code());
        }
    }
}

fn context(e: &clap::Error, kind: clap::error::ContextKind) -> Option<String> {
    use clap::error::ContextValue::*;
    match e.get(kind)? {
        String(s) => Some(s.clone()),
        Strings(v) => Some(v.join(", ")),
        StyledStr(s) => Some(s.to_string()),
        StyledStrs(v) => Some(
            v.iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
                .join(", "),
        ),
        Number(n) => Some(n.to_string()),
        Bool(b) => Some(b.to_string()),
        _ => Option::None,
    }
}

/// Command the error is about, for the help hint: `edtconv check` when the first word
/// of the command line is a command, else `edtconv`.
fn command_path(cmd: &clap::Command, args: &[std::ffi::OsString]) -> String {
    let first = args.iter().skip(1).map(|a| a.to_string_lossy().to_string()).find(|a| !a.starts_with('-'));
    let name = cmd.get_name();
    match first {
        Some(c) if cmd.find_subcommand(&c).is_some() => format!("{name} {c}"),
        _ => name.to_string(),
    }
}

/// clap's error in Russian, with the argument or value it is about and where to look.
fn russian_error(e: &clap::Error, path: &str) -> String {
    use clap::error::{ContextKind as C, ErrorKind::*};
    let arg = context(e, C::InvalidArg).unwrap_or_default();
    let value = context(e, C::InvalidValue).unwrap_or_default();
    let mut text = match e.kind() {
        UnknownArgument if arg.starts_with('-') => format!("неизвестный параметр «{arg}»"),
        UnknownArgument => format!("лишний аргумент «{arg}»"),
        InvalidSubcommand => format!(
            "неизвестная команда «{}»",
            context(e, C::InvalidSubcommand).unwrap_or_default()
        ),
        MissingSubcommand => "не указана команда".to_string(),
        MissingRequiredArgument if arg.contains(", ") => {
            format!("не указаны обязательные аргументы: {arg}")
        }
        MissingRequiredArgument => format!("не указан обязательный аргумент: {arg}"),
        InvalidValue => {
            let mut t = if value.is_empty() {
                format!("у параметра {arg} нет значения")
            } else {
                format!("недопустимое значение «{value}» для {arg}")
            };
            if let Some(valid) = context(e, C::ValidValue).filter(|v| !v.is_empty()) {
                t.push_str(&format!(" (допустимо: {valid})"));
            }
            t
        }
        ValueValidation => format!("недопустимое значение «{value}» для {arg}"),
        TooManyValues => format!("лишнее значение «{value}» для {arg}"),
        TooFewValues | WrongNumberOfValues => format!(
            "неверное число значений для {arg}: нужно {}, указано {}",
            context(e, C::ExpectedNumValues)
                .or(context(e, C::MinValues))
                .unwrap_or_default(),
            context(e, C::ActualNumValues).unwrap_or_default()
        ),
        NoEquals => format!("значение для {arg} нужно указать через «=»"),
        ArgumentConflict => format!(
            "параметр {arg} нельзя указывать вместе с {}",
            context(e, C::PriorArg).unwrap_or_default()
        ),
        Io | Format => format!("ошибка вывода: {}", e.render().to_string().trim()),
        _ => format!(
            "неверная командная строка: {}",
            e.render().to_string().trim()
        ),
    };
    if let Some(s) = context(e, C::SuggestedArg)
        .or(context(e, C::SuggestedSubcommand))
        .or(context(e, C::SuggestedValue))
    {
        text.push_str(&format!("\n  может быть, имелось в виду «{s}»"));
    }
    if let Some(s) = context(e, C::TrailingArg) {
        if s == "true" {
            text.push_str(&format!(
                "\n  чтобы передать «{arg}» как значение, поставьте перед ним «-- »"
            ));
        }
    }
    format!("ошибка: {text}\n\nСправка: {path} --help")
}

/// Runs the command line of this process (`std::env::args`) and exits on errors.
pub fn main() {
    main_from(std::env::args_os().collect())
}

/// The whole command line from `args` (the first one is the program name shown in help):
/// `1studio-cli convert …` passes `["1studio-cli convert", …]`.
pub fn main_from(args: Vec<std::ffi::OsString>) {
    match run(args) {
        Ok(0) => {}
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("ошибка: {e:#}");
            std::process::exit(1);
        }
    }
}

/// The exit code of a command line: 0, or 3 — a conversion wrote its result but not all of it is converted
/// (1 for that with `--require-complete`).
fn run(args: Vec<std::ffi::OsString>) -> Result<i32> {
    let matches = parse(args);
    if let Some((name, m)) = matches.subcommand() {
        if convert::is_conversion(name) {
            return convert::run(name, m);
        }
    }
    run_tool(matches).map(|_| 0)
}

fn run_tool(matches: clap::ArgMatches) -> Result<()> {
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    match cli.cmd {
        Cmd::FormBuild { input, format, fake_refs } => {
            let xml = std::fs::read_to_string(&input)?;
            let mut o = to_bin::form::ctx::Opts {
                format,
                pattern: Some(Box::new(|_: &crate::tree::parse::Element, _: &mut dyn FnMut(String)| {
                    to_bin::brace::B::L(vec![to_bin::brace::B::S("Pattern".into())])
                })),
                ..Default::default()
            };
            if fake_refs {
                o.ref_id = Some(Box::new(|n: &str| {
                    let mut h: u64 = 0;
                    for c in n.chars() {
                        h = (h * 31 + c as u64) % (1u64 << 48);
                    }
                    Some(format!("00000000-0000-4000-8000-{h:012x}"))
                }));
            }
            let b = to_bin::form::build::build_form(&xml, o);
            for n in &b.notes {
                eprintln!("NOTE {n}");
            }
            if let Some(t) = b.text {
                use std::io::Write;
                std::io::stdout().write_all(t.as_bytes())?;
            }
            Ok(())
        }
        Cmd::Object { action, project, class, name, synonym, base } => {
            use create as c;
            let need = |v: Option<String>, what: &str| v.ok_or_else(|| anyhow::anyhow!("не указан {what}"));
            let made = match action.as_str() {
                "list" => {
                    for o in c::objects(&project)? {
                        println!("{}.{}{}", o.class, o.name, if o.adopted { "  (заимствован)" } else { "" });
                    }
                    return Ok(());
                }
                "new" => c::create(&project, &need(class, "вид")?, &need(name, "имя")?, synonym.as_deref().unwrap_or(""))?,
                "adopt" => {
                    let base = base.ok_or_else(|| anyhow::anyhow!("не указана конфигурация: --base"))?;
                    c::adopt(&project, &base, &need(class, "вид")?, &need(name, "имя")?)?
                }
                other => anyhow::bail!("неизвестное действие {other}: list, new, adopt"),
            };
            for f in made.files.iter().chain([&made.module]) {
                println!("{}", f.display());
            }
            Ok(())
        }
        Cmd::Unpack { input, out } => unpacked::unpack(&std::fs::read(input)?, &out, true),
        Cmd::Pack { dir, out } => Ok(std::fs::write(out, unpacked::pack(&dir)?)?),
        Cmd::Rules { cmd, plugin_rules } => rules_cmd(cmd, &plugin_rules),
        Cmd::Check { input, json, report, mut rules, limit, bsl_ls, bsl_ls_path, profile, plugin_rules, config } => {
            if !input.exists() {
                anyhow::bail!("нет такого файла или папки: {}", input.display());
            }
            if let Some(f) = config.or_else(|| bsl_check::settings::Settings::find(&input)) {
                let s = bsl_check::settings::Settings::read(&f).map_err(anyhow::Error::msg)?;
                eprintln!("настройки правил: {}", f.display());
                bsl_check::settings::set(s);
            }
            check::set_plugins(check::load_plugins(&input, &plugin_rules));
            let perf = match profile.as_deref() {
                None => false,
                Some("perf") => true,
                Some(p) => anyhow::bail!("неизвестный профиль {p}: есть perf"),
            };
            if perf && rules.is_empty() {
                rules = check::PERF_RULES.iter().map(|s| s.to_string()).collect();
            }
            let mut reports = check::check(&input, &check::Options { rules: rules.clone() })?;
            if bsl_ls || bsl_ls_path.is_some() {
                let bin = check::bslls::find(bsl_ls_path.as_deref())?;
                check::bslls::merge(&mut reports, check::bslls::run(&bin, &input)?, &rules);
            }
            for l in check::console(&reports, limit) {
                println!("{l}");
            }
            if perf {
                for l in check::perf_ranking(&reports, 25) {
                    println!("{l}");
                }
            }
            if let Some(path) = json {
                let date = chrono_like_now();
                let v = check::bsl_ls_json(&input, &reports, &date);
                std::fs::write(path, serde_json::to_string_pretty(&v)?)?;
            }
            if let Some(path) = report {
                std::fs::write(path, serde_json::to_string_pretty(&check::report_json(&input, &reports))?)?;
            }
            // Exit code 1: there are errors (must be fixed); warnings are suggestions and do not fail.
            let errors = reports.iter().flat_map(|r| &r.issues).any(|i| i.level() == bsl_check::Level::Error);
            if errors {
                std::process::exit(1);
            }
            Ok(())
        }
        Cmd::Estimate { op, input, json } => {
            let e = estimate::estimate(&op, &input);
            if json {
                println!("{e}");
            } else if e["ok"] == true {
                println!(
                    "{}: файлов {}, модулей BSL {}, {:.1} МБ → {}{}",
                    op,
                    e["files"],
                    e["bslFiles"],
                    e["bytes"].as_f64().unwrap_or(0.0) / 1_048_576.0,
                    e["text"].as_str().unwrap_or(""),
                    if e["learnedRuns"].as_u64().unwrap_or(0) > 0 { " (по прошлым запускам)" } else { "" }
                );
            } else {
                anyhow::bail!("{}", e["error"].as_str().unwrap_or("?"));
            }
            Ok(())
        }
        Cmd::Detect { input } => {
            match profile::detect(&input)? {
                Some(p) => println!(
                    "{} (xml {}, bin {})",
                    p.platform, p.xml_version, p.bin_stamp
                ),
                None => println!("не определено"),
            }
            Ok(())
        }
    }
}

/// Local time as BSL LS writes it: `2026-12-07 18:49:02` (UTC: no time zone data without a crate).
fn chrono_like_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (days, rest) = (secs / 86400, secs % 86400);
    // Civil date from days since 1970-01-01 (H. Hinnant's algorithm).
    let z = days as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// What the window (`1C_Converter`) asks of the library directly; slow work (conversions, checks) it
/// runs as `1C_Converter <command>` in a child process, so the window never waits.
pub mod api {
    use crate::check;
    use serde_json::json;
    use std::path::Path;

    /// The conversions: name, what it does, ready or still in development, source and result kind.
    pub fn conversions_json() -> String {
        let v: Vec<_> = crate::convert::CONVERSIONS
            .iter()
            .map(|(name, about, ready)| {
                let (from, to) = name.split_once('2').unwrap_or((name, ""));
                json!({"name": name, "about": about, "ready": ready, "from": from, "to": to})
            })
            .collect();
        json!(v).to_string()
    }

    /// Every rule: built in and the JSON rules of `.edtconv/rules` above `dir` (empty: none).
    pub fn rules_json(dir: &str) -> String {
        let level = |kind: &str, sev: &str| match bsl_check::Level::of(kind, sev) {
            bsl_check::Level::Error => "error",
            _ => "warning",
        };
        let mut v: Vec<serde_json::Value> = check::all_rules()
            .iter()
            .filter(|r| r.source != "plugin")
            .map(|r| {
                json!({"key": r.key, "level": level(r.kind, r.severity), "type": r.kind, "severity": r.severity,
                       "enabled": r.default_on, "source": r.source, "name": r.name})
            })
            .collect();
        if !dir.is_empty() {
            for p in check::load_plugins(Path::new(dir), &[]) {
                v.push(json!({"key": p.key, "level": level(p.kind, p.severity), "type": p.kind, "severity": p.severity,
                              "enabled": p.default_on, "source": "plugin", "name": p.name,
                              "file": p.file.to_string_lossy()}));
            }
        }
        v.sort_by(|a, b| a["key"].as_str().cmp(&b["key"].as_str()));
        json!(v).to_string()
    }

    /// The markdown description of a built-in rule (empty if none).
    pub fn rule_doc(key: &str) -> String {
        check::rule_docs::doc(key).unwrap_or_default().to_string()
    }

    /// How long `op` (check, check-bslls, xml2edt…) will take on `path`, as JSON: files, bytes, ms, text.
    pub fn estimate_json(op: &str, path: &str) -> String {
        crate::estimate::estimate(op, Path::new(path)).to_string()
    }

    /// A finished run: `op` worked through `work_mb` megabytes and `work_files` files in `ms` (the
    /// estimate learns from it).
    pub fn record_run(op: &str, work_mb: f64, work_files: f64, ms: f64) {
        crate::estimate::record(op, work_mb, work_files, ms)
    }

    pub fn version() -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    /// A form of an EDT project as the text of its Form.xml (the form editor works on that text): `src` is the
    /// project's `src`, `rel` the form under it (`Catalogs/X/Forms/F/Form.form`). A borrowed form of an extension
    /// (with its base form) is refused: it would not come back whole.
    pub fn edt_form_xml(src: &Path, rel: &str) -> anyhow::Result<String> {
        let base = format!("{}BaseForm/Form.form", rel.strip_suffix("Form.form").unwrap_or(rel));
        if src.join(&base).exists() {
            anyhow::bail!("заимствованная форма расширения EDT: правка пока только в выгрузке XML");
        }
        let out = crate::from_edt::form::form_to_xml(src, rel)?;
        let (_, bytes) = out.into_iter().next().ok_or_else(|| anyhow::anyhow!("форма не прочитана"))?;
        Ok(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').to_string())
    }

    /// The Form.xml text back to the Form.form of the EDT project (see `edt_form_xml`).
    /// The note `<!--xml-keep:…-->` of the file on disk (left by an older converter) stays where it was.
    pub fn edt_form_from_xml(src: &Path, rel: &str, xml: &str) -> anyhow::Result<Vec<u8>> {
        let out = crate::to_edt::form::form_xml_to_edt_of_project(src, rel, xml)?.0;
        let old = std::fs::read(src.join(rel)).unwrap_or_default();
        let stripped = crate::common::fs::without_keep(old.clone());
        if stripped.len() == old.len() {
            return Ok(out);
        }
        // the note is the part of the old file that is not in the stripped one: put it back at the same offset
        let at = old.iter().zip(stripped.iter()).position(|(a, b)| a != b).unwrap_or(stripped.len());
        let note = &old[at..at + (old.len() - stripped.len())];
        if out.get(..at) == stripped.get(..at) {
            return Ok([&out[..at], note, &out[at..]].concat());
        }
        Ok(out)
    }

    /// New objects and objects borrowed into an extension, in an XML dump or an EDT project («Редактор», ED-6).
    pub mod objects {
        pub use crate::create::{adopt, create, is_extension, kind, name_prefix, objects, synonym_of, valid_name, Kind, Made, Obj, KINDS};
    }

    /// The direction (`epf2edt`, `edt2cfe`…) is known and ready (not «в разработке»).
    pub fn is_ready(name: &str) -> bool {
        crate::convert::CONVERSIONS.iter().any(|(n, _, ready)| *n == name && *ready)
    }

    /// Runs a direction in this process, as `convert <name> <src> <dst>` does; errors come back instead of
    /// ending the process (1studio-cli base convert uses it instead of ibcmd + 1cedtcli).
    pub fn convert(name: &str, src: &Path, dst: &Path) -> anyhow::Result<()> {
        if !is_ready(name) {
            anyhow::bail!("направление {name} не готово");
        }
        convert_code(name, src, dst, &[]).map(|_| ())
    }

    /// [`convert`] with more arguments (`--require-complete`, `--warnings f.json`, `--no-keep`): the exit code
    /// the command line would give (0, or 3 when written with gaps; 1 comes back as an error).
    pub fn convert_code(name: &str, src: &Path, dst: &Path, more: &[&str]) -> anyhow::Result<i32> {
        if !is_ready(name) {
            anyhow::bail!("направление {name} не готово");
        }
        let mut args: Vec<std::ffi::OsString> = vec!["edtconv".into(), name.into(), src.into(), dst.into()];
        args.extend(more.iter().map(|a| a.into()));
        match crate::run(args)? {
            1 => anyhow::bail!("{name}: переведено не всё (--require-complete)"),
            c => Ok(c),
        }
    }

    /// A finding of [`check_module`]: lines and columns from 0, end exclusive (as in LSP).
    #[derive(Debug, Clone, PartialEq)]
    pub struct Finding {
        pub key: &'static str,
        pub line: usize,
        pub col: usize,
        pub end_line: usize,
        pub end_col: usize,
        /// BSL LS severity: Error, Warning, Information, Hint.
        pub severity: &'static str,
        /// Must be fixed (error) or a suggestion (warning).
        pub error: bool,
        pub message: String,
        /// SonarQube type (ERROR, VULNERABILITY, SECURITY_HOTSPOT, CODE_SMELL) and severity (INFO … BLOCKER).
        pub sonar_type: &'static str,
        pub sonar_severity: &'static str,
        /// Found by BSL Language Server (`check_path` with `bsl_ls`), not by the built-in rules.
        pub bsl_ls: bool,
    }

    fn finding(i: check::Issue) -> Finding {
        let (sonar_type, sonar_severity) = check::sonar(i.key);
        Finding {
            key: i.key,
            line: i.line,
            col: i.col,
            end_line: i.end_line,
            end_col: i.end_col,
            severity: i.severity(),
            error: i.level() == bsl_check::Level::Error,
            sonar_type,
            sonar_severity,
            bsl_ls: i.bsl_ls.is_some(),
            message: i.message,
        }
    }

    /// A method of a module and its complexity (as `check --report` counts it).
    #[derive(Debug, Clone, PartialEq)]
    pub struct MethodNumbers {
        pub name: String,
        /// From 0.
        pub line: usize,
        pub cognitive: u32,
        pub cyclomatic: u32,
    }

    /// The findings of one file of [`check_path`].
    #[derive(Debug, Clone)]
    pub struct FileFindings {
        pub path: std::path::PathBuf,
        pub findings: Vec<Finding>,
        /// Methods of a module (empty for other files).
        pub methods: Vec<MethodNumbers>,
    }

    /// `edtconv check <input>` as a library call (the MCP server uses it): every module under `input` (a
    /// file or a folder) and the structure of the dump, with `.bsl-language-server.json` found above
    /// `input` (else the defaults). `bsl_ls`: also run BSL Language Server (Java) and merge its report, as
    /// `check --bsl-ls`. Plugin rules (`.edtconv/rules`) are not loaded here.
    pub fn check_path(input: &Path, bsl_ls: bool) -> anyhow::Result<Vec<FileFindings>> {
        if !input.exists() {
            anyhow::bail!("нет такого файла или папки: {}", input.display());
        }
        let settings = match bsl_check::settings::Settings::find(input) {
            Some(f) => bsl_check::settings::Settings::read(&f).map_err(anyhow::Error::msg)?,
            None => bsl_check::settings::Settings::default(),
        };
        bsl_check::settings::set(settings);
        let mut reports = check::check(input, &check::Options::default())?;
        if bsl_ls {
            let bin = check::bslls::find(None)?;
            check::bslls::merge(&mut reports, check::bslls::run(&bin, input)?, &[]);
        }
        Ok(reports
            .into_iter()
            .map(|r| FileFindings {
                path: r.path,
                findings: r.issues.into_iter().map(finding).collect(),
                methods: r
                    .methods
                    .into_iter()
                    .map(|m| MethodNumbers { name: m.name, line: m.line, cognitive: m.cognitive, cyclomatic: m.cyclomatic })
                    .collect(),
            })
            .collect())
    }

    /// Checks the text of one module with every rule of `edtconv check` (no Java, no files): the Reader's
    /// editor and 1studio use it. `path` is the module's path when known (some rules depend on the kind of
    /// module), else "".
    pub fn check_module(path: &str, text: &str) -> Vec<Finding> {
        check::check_file_text(path, text, &check::Options::default())
            .into_iter()
            .map(finding)
            .collect()
    }
}
