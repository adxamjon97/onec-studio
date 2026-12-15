//! `1C_Studio_cli`: one command line for the four former apps. The first word picks the part:
//!
//! | command   | was                | does |
//! |-----------|--------------------|------|
//! | `base`    | `1C_Launcher_cli`  | infobase list, start 1C, cf/epf ↔ EDT via ibcmd + 1cedtcli |
//! | `release` | `1C_Loader_cli`    | releases.1c.ru, templates, libraries, base list, EDT workspaces |
//! | `convert` | `1C_Converter_cli` / `edtconv` | cf/cfe/epf ↔ XML ↔ EDT without 1C (same arguments) |
//! | `check`   | `edtconv check`    | BSL check without Java |
//! | `read`    | `1C_Reader_cli`    | .1CD file bases without 1C, read only |
//! | `mcp`     | `1C_Launcher_cli mcp` | MCP server over stdio for AI agents |
//!
//! Each part keeps its own argument parsing (the code is the old CLI's), so old scripts only
//! put the part's word after `1C_Studio_cli`.

pub mod base;
pub mod read;
pub mod release;

use std::ffi::OsString;

pub const NAME: &str = "1C_Studio_cli";

pub fn help() -> String {
    format!(
        "1C_Studio {} — базы, релизы, конвертер, чтение .1CD и проверка кода 1С в одной программе

Использование: {NAME} <КОМАНДА> [АРГУМЕНТЫ]

Команды:
  base     Базы 1С: список, запуск, конвертация через ibcmd/1cedtcli (бывший 1C_Launcher_cli)
  release  Релизы 1С с releases.1c.ru, шаблоны, библиотеки, рабочие области (бывший 1C_Loader_cli)
  convert  cf/cfe/epf ↔ XML ↔ EDT без 1С (бывший 1C_Converter_cli / edtconv, те же аргументы)
  check    Проверка кода BSL без Java (= convert check)
  read     Файловые базы .1CD без 1С, только чтение (бывший 1C_Reader_cli)
  mcp      MCP-сервер для ИИ-агентов (stdio)
  help     Эта справка; справка команды — {NAME} <КОМАНДА> --help

Параметры:
  -h, --help     Показать справку
  -V, --version  Показать версию",
        env!("CARGO_PKG_VERSION")
    )
}

/// `"1C_Studio_cli <part>"` followed by the rest: the parts show it as their program name.
fn part_args(part: &str, rest: &[OsString]) -> Vec<OsString> {
    std::iter::once(OsString::from(format!("{NAME} {part}")))
        .chain(rest.iter().cloned())
        .collect()
}

/// Runs the whole command line (`args[0]` is the program) and gives the exit code.
pub fn run(args: Vec<OsString>) -> i32 {
    let first = args.get(1).map(|a| a.to_string_lossy().to_string());
    let rest = if args.len() > 2 { &args[2..] } else { &[] };
    match first.as_deref() {
        None | Some("help" | "-h" | "--help") => {
            println!("{}", help());
            0
        }
        Some("-V" | "--version") => {
            println!("{NAME} {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Some("base") => base_main(rest),
        Some("mcp") => base_main(&[OsString::from("mcp")]),
        Some("release") => release::run(part_args("release", rest)),
        Some("convert") => {
            onec_convert::main_from(part_args("convert", rest));
            0
        }
        Some("check") => {
            let mut a = vec![OsString::from(NAME), OsString::from("check")];
            a.extend(rest.iter().cloned());
            onec_convert::main_from(a);
            0
        }
        Some("read") => match read::run(part_args("read", rest)) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("ошибка: {e:#}");
                1
            }
        },
        Some(other) => {
            eprintln!("неизвестная команда «{other}»\n\n{}", help());
            2
        }
    }
}

/// The launcher's commands: its own parser, its exit codes (2 on errors).
fn base_main(rest: &[OsString]) -> i32 {
    let args: Vec<String> = rest.iter().map(|a| a.to_string_lossy().to_string()).collect();
    let usage = format!("{NAME} base {}", base::USAGE);
    match base::parse(&args) {
        Err(e) => {
            eprintln!("{e}\n{usage}");
            2
        }
        Ok((base::Command::None | base::Command::Help, _)) => {
            println!("{usage}");
            0
        }
        Ok((cmd, ibases)) => match base::execute(cmd, ibases) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                2
            }
        },
    }
}
