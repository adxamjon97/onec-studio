//! `1C_Studio_cli read …` (1C_Reader_cli before): the same reader as the window, for scripts and
//! tests. Never writes to the .1CD. Ported from 1C_Reader apps/onec-reader-cli/src/main.rs.
use anyhow::{anyhow, Result};
use clap::{Parser, Subcommand};
use onec_1cd::{check, config, export, modules, refs, Db, NameMap, NoProgress, Table};
use std::path::PathBuf;
use std::time::Instant;

#[derive(Parser)]
#[command(
    name = "1C_Studio_cli read",
    version,
    about = "Чтение файловых баз 1С (.1CD) без 1С. Только чтение."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Формат, размер страницы, число таблиц
    Info { file: PathBuf },
    /// Список таблиц с числом записей
    Tables {
        file: PathBuf,
        /// Имена 1С (Справочник.Номенклатура)
        #[arg(long)]
        names: bool,
        /// Только таблицы, в имени которых есть эта строка
        #[arg(long)]
        filter: Option<String>,
    },
    /// Описание таблицы (поля, индексы)
    Schema { file: PathBuf, table: String },
    /// Записи таблицы в терминал
    Dump {
        file: PathBuf,
        table: String,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// Только записи, где есть эта строка
        #[arg(long)]
        find: Option<String>,
    },
    /// Выгрузка таблицы в CSV или Excel (по расширению файла: .csv / .xlsx)
    Export {
        file: PathBuf,
        table: String,
        out: PathBuf,
        #[arg(long)]
        names: bool,
    },
    /// Сохранить конфигурацию базы в .cf (CONFIG; --save — CONFIGSAVE, конфигурация Конфигуратора)
    Cf {
        file: PathBuf,
        out: PathBuf,
        #[arg(long)]
        save: bool,
    },
    /// Проверка целостности (--deep — читать все записи и тексты)
    Check {
        file: PathBuf,
        #[arg(long)]
        deep: bool,
    },
    /// Где используется запись: все записи базы, которые ссылаются на неё (УИД или 32 hex как в базе)
    Used {
        file: PathBuf,
        id: String,
        #[arg(long, default_value_t = 200)]
        limit: usize,
        #[arg(long)]
        names: bool,
    },
    /// Связи между таблицами (по первым записям каждой таблицы)
    Links {
        file: PathBuf,
        #[arg(long, default_value_t = 200)]
        sample: usize,
        #[arg(long)]
        names: bool,
    },
    /// Модули конфигурации: список, текст одного (--show «Справочники.Номенклатура.Модуль объекта»)
    /// или выгрузка всех в папку .bsl (--out)
    Modules {
        file: PathBuf,
        #[arg(long)]
        show: Option<String>,
        #[arg(long)]
        out: Option<PathBuf>,
        /// Конфигурация Конфигуратора (CONFIGSAVE) вместо конфигурации базы
        #[arg(long)]
        save: bool,
    },
    /// Спасение данных: все таблицы в CSV, нечитаемое пропускается
    Salvage {
        file: PathBuf,
        dir: PathBuf,
        #[arg(long)]
        names: bool,
    },
}

fn names_for(db: &Db, on: bool) -> Option<NameMap> {
    if !on {
        return None;
    }
    match NameMap::build(db, &NoProgress) {
        Ok(m) => Some(m),
        Err(e) => {
            eprintln!("имена 1С недоступны: {e:#}");
            None
        }
    }
}

/// 1C name of a table, else its name in the file.
fn title(db: &Db, nm: &Option<NameMap>, i: usize) -> String {
    let n = &db.tables[i].name;
    nm.as_ref()
        .and_then(|m| m.table_title(n))
        .unwrap_or_else(|| n.clone())
}

fn field(nm: &Option<NameMap>, raw: &str) -> String {
    nm.as_ref()
        .and_then(|m| m.field_title(raw))
        .unwrap_or_else(|| raw.to_string())
}

fn open_table(db: &Db, name: &str) -> Result<Table> {
    let i = db
        .table_index(name)
        .ok_or_else(|| anyhow!("нет таблицы {name}"))?;
    let t = Table::open(db, i);
    for e in &t.errors {
        eprintln!("{name}: {e}");
    }
    Ok(t)
}

/// Runs `read` with `args` (the first one is the program name shown in help).
pub fn run(args: Vec<std::ffi::OsString>) -> Result<()> {
    let cli = Cli::parse_from(args);
    let t0 = Instant::now();
    match cli.cmd {
        Cmd::Info { file } => {
            let db = Db::open(&file)?;
            println!("файл:      {}", file.display());
            println!("формат:    {}", db.version.as_str());
            println!("страница:  {} байт", db.page_size);
            println!(
                "страниц:   {} (в файле {})",
                db.page_count,
                db.pages_in_file()
            );
            println!("язык:      {}", db.lang);
            println!("таблиц:    {}", db.tables.len());
            for w in &db.warnings {
                println!("внимание:  {w}");
            }
        }
        Cmd::Tables {
            file,
            names,
            filter,
        } => {
            let db = Db::open(&file)?;
            let nm = names_for(&db, names);
            for i in 0..db.tables.len() {
                let t = Table::open(&db, i);
                let title = nm.as_ref().and_then(|m| m.table_title(t.name()));
                let line = format!(
                    "{}\t{}\t{}",
                    t.name(),
                    t.record_slots(),
                    title.unwrap_or_default()
                );
                if filter
                    .as_ref()
                    .is_none_or(|f| line.to_lowercase().contains(&f.to_lowercase()))
                {
                    println!("{line}");
                }
            }
        }
        Cmd::Schema { file, table } => {
            let db = Db::open(&file)?;
            let t = open_table(&db, &table)?;
            println!("{}", t.desc.text);
            println!("длина записи: {}, слотов: {}", t.desc.record_len, t.slots());
        }
        Cmd::Dump {
            file,
            table,
            limit,
            find,
        } => {
            let db = Db::open(&file)?;
            let t = open_table(&db, &table)?;
            let (live, bad) = t.live_slots(&db, &NoProgress)?;
            let rows = match &find {
                Some(f) => t.search(&db, &live, f, true, &NoProgress)?,
                None => live,
            };
            println!("записей: {} (нечитаемых: {bad})", rows.len());
            let mut buf = Vec::new();
            for &s in rows.iter().take(limit) {
                t.read_slot(&db, s, &mut buf)?;
                let vals = t.decode(&buf);
                let cells: Vec<String> = t
                    .desc
                    .fields
                    .iter()
                    .zip(&vals)
                    .map(|(f, v)| format!("{}={}", f.name, t.cell_text(&db, v, 60)))
                    .collect();
                println!("#{s} {}", cells.join(" | "));
            }
        }
        Cmd::Export {
            file,
            table,
            out,
            names,
        } => {
            let db = Db::open(&file)?;
            let nm = names_for(&db, names);
            let t = open_table(&db, &table)?;
            let xlsx = out
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("xlsx"));
            let st = if xlsx {
                export::to_xlsx(&db, &t, None, nm.as_ref(), &out, &NoProgress)?
            } else {
                export::to_csv(&db, &t, None, nm.as_ref(), &out, &NoProgress)?
            };
            println!(
                "записей: {}, нечитаемых: {} → {}",
                st.rows,
                st.unreadable,
                out.display()
            );
        }
        Cmd::Cf { file, out, save } => {
            let db = Db::open(&file)?;
            let n = config::save_cf(
                &db,
                if save {
                    "CONFIGSAVE"
                } else {
                    config::main_table(&db).unwrap_or("CONFIG")
                },
                &out,
                &NoProgress,
            )?;
            println!("файлов конфигурации: {n} → {}", out.display());
        }
        Cmd::Check { file, deep } => {
            let db = Db::open(&file)?;
            let r = check::check(&db, deep, &NoProgress)?;
            print!("{}", r.to_text());
            if r.errors() > 0 {
                eprintln!("время: {:.1} с", t0.elapsed().as_secs_f64());
                std::process::exit(1);
            }
        }
        Cmd::Used {
            file,
            id,
            limit,
            names,
        } => {
            let db = Db::open(&file)?;
            let nm = names_for(&db, names);
            let id = onec_1cd::value::parse_ref(&id).ok_or_else(|| anyhow!("не ссылка: {id}"))?;
            let ix = refs::RefIndex::build(&db, &NoProgress)?;
            match ix.find(&id) {
                Some((t, s)) => {
                    let tab = Table::open(&db, t);
                    println!(
                        "запись: {} / {} ({s})",
                        title(&db, &nm, t),
                        refs::presentation(&db, &tab, s)
                    );
                }
                None => println!("запись с такой ссылкой не найдена"),
            }
            let (used, more) = refs::where_used(&db, &id, limit, &NoProgress)?;
            println!(
                "используется: {}{}",
                used.len(),
                if more { " и ещё" } else { "" }
            );
            for u in used {
                let f = &db.tables[u.table].fields[u.field].name;
                println!(
                    "{}\t{}\t{}",
                    title(&db, &nm, u.table),
                    field(&nm, f),
                    u.slot
                );
            }
        }
        Cmd::Links {
            file,
            sample,
            names,
        } => {
            let db = Db::open(&file)?;
            let nm = names_for(&db, names);
            let ix = refs::RefIndex::build(&db, &NoProgress)?;
            eprintln!("записей со ссылкой: {}", ix.len());
            for l in refs::links(&db, &ix, sample, &NoProgress)? {
                let f = &db.tables[l.from].fields[l.field].name;
                println!(
                    "{}\t{}\t{}\t{}",
                    title(&db, &nm, l.from),
                    field(&nm, f),
                    title(&db, &nm, l.to),
                    l.hits
                );
            }
        }
        Cmd::Modules {
            file,
            show,
            out,
            save,
        } => {
            let db = Db::open(&file)?;
            let table = if save {
                "CONFIGSAVE"
            } else {
                config::main_table(&db).unwrap_or("CONFIG")
            };
            if table != "CONFIG" {
                eprintln!("CONFIG пустая, показана конфигурация из {table}");
            }
            let nm = NameMap::build(&db, &NoProgress).unwrap_or_default();
            let mods = modules::list(&db, table, &nm, &NoProgress)?;
            if let Some(s) = show {
                let m = mods
                    .iter()
                    .find(|m| m.title() == s)
                    .ok_or_else(|| anyhow!("нет модуля {s}"))?;
                print!("{}", modules::text(&db, table, m)?);
            } else if let Some(dir) = out {
                let n = modules::export_all(&db, table, &mods, &dir, &NoProgress)?;
                println!("выгружено модулей: {n} в {}", dir.display());
            } else {
                for m in &mods {
                    println!("{}\t{}", m.title(), m.file);
                }
                eprintln!("модулей: {}", mods.len());
            }
        }
        Cmd::Salvage { file, dir, names } => {
            let db = Db::open(&file)?;
            let nm = names_for(&db, names);
            print!("{}", export::salvage(&db, &dir, nm.as_ref(), &NoProgress)?);
        }
    }
    eprintln!("время: {:.1} с", t0.elapsed().as_secs_f64());
    Ok(())
}
