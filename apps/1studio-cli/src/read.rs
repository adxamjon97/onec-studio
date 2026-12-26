//! `1studio-cli read …` (1C_Reader_cli before): the same reader as the window, for scripts and
//! tests. Never writes to the .1CD. Ported from 1C_Reader apps/onec-reader-cli/src/main.rs.
use anyhow::{anyhow, Result};
use clap::{Parser, Subcommand};
use onec_1cd::{check, config, export, modcache, modules, refs, Db, NameMap, NoProgress, Table};
use std::path::PathBuf;
use std::time::Instant;

#[derive(Parser)]
#[command(
    name = "1studio-cli read",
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
    /// Журнал регистрации (папка 1Cv8Log, файл .lgd/.lgf или папка базы): сводка, частые ошибки, события с отбором
    Log {
        path: PathBuf,
        /// С даты: 2026-12-21, 21.12.2026 9:00
        #[arg(long)]
        from: Option<String>,
        /// По дату (без времени — до конца дня)
        #[arg(long)]
        to: Option<String>,
        /// Важность: error, warning, info, note (через запятую)
        #[arg(long)]
        level: Option<String>,
        #[arg(long)]
        user: Option<String>,
        /// Событие: часть имени (Данные.Проведение или _$Data$_.Post)
        #[arg(long)]
        event: Option<String>,
        #[arg(long)]
        metadata: Option<String>,
        /// Часть комментария или данных
        #[arg(long)]
        text: Option<String>,
        /// Сколько строк в «частых ошибках» и последних событиях
        #[arg(long, default_value_t = 10)]
        top: usize,
        /// Выгрузить отобранные события в CSV
        #[arg(long)]
        csv: Option<PathBuf>,
    },
    /// Выгрузка информационной базы .dt без 1С: состав, таблицы, строки таблицы, конфигурация в .cf
    Dt {
        file: PathBuf,
        /// Сохранить конфигурацию выгрузки в .cf
        #[arg(long)]
        cf: Option<PathBuf>,
        /// С --cf: конфигурация Конфигуратора (ConfigSave) вместо конфигурации базы
        #[arg(long)]
        save: bool,
        /// Показать строки этой таблицы (имя как в выгрузке: Reference47, Document51…)
        #[arg(long)]
        table: Option<String>,
        /// Сколько строк показать
        #[arg(long, default_value_t = 20)]
        top: usize,
        /// Все таблицы, а не только непустые
        #[arg(long)]
        all: bool,
        /// С --table: ссылки показать по имени (ещё один проход по выгрузке)
        #[arg(long)]
        refs: bool,
        /// Проверить строки всех таблиц по описанию полей (один проход): таблицы, где строки другой формы
        #[arg(long)]
        shapes: bool,
    },
    /// Табличный документ (.mxl или Template.xml) текстом: строки с ячейками, объединения, области
    Mxl { file: PathBuf },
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
            // the list of this very base file is kept in the cache: names and module files are read once
            let cache = onec_core::paths::cache_dir().join("modules");
            let mods = match modcache::load_list(&db, table, &cache) {
                Some(m) => m,
                None => {
                    let nm = NameMap::build(&db, &NoProgress).unwrap_or_default();
                    let m = modules::list(&db, table, &nm, &NoProgress)?;
                    if let Err(e) = modcache::save_list(&db, table, &cache, &m) {
                        eprintln!("кэш списка модулей не записан: {e:#}");
                    }
                    m
                }
            };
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
        Cmd::Mxl { file } => {
            let s = onec_convert::sheet::from_file(&file)?;
            for r in &s.rows {
                let cells: Vec<String> = r
                    .cells
                    .iter()
                    .map(|c| match &c.parameter {
                        Some(p) if c.text.is_empty() => format!("{}:[{p}]", c.col),
                        _ => format!("{}:{}", c.col, c.text),
                    })
                    .collect();
                println!("{:>4}  {}", r.index, cells.join("  |  "));
            }
            for a in &s.areas {
                println!("область {}: строки {}–{}", a.name, a.rows.0, a.rows.1);
            }
            eprintln!("строк {}, колонок {}, объединений {}, областей {}", s.height, s.columns(), s.merges.len(), s.areas.len());
        }
        Cmd::Dt { file, cf, save, table, top, all, refs, shapes } => {
            use onec_1cd::dt;
            if let Some(out) = cf {
                let n = dt::save_cf(&file, save, &out)?;
                println!("{}: файлов {n}", out.display());
                return Ok(());
            }
            let d = dt::open(&file)?;
            if shapes {
                let (mut rows, mut odd, mut bad) = (0, 0, 0);
                for (t, n, o) in dt::shapes(&d)? {
                    rows += n;
                    odd += o;
                    if o > 0 {
                        bad += 1;
                        println!("{}\tстрок {n}\tдругой формы {o}", d.tables[t].name);
                    }
                }
                println!("строк {rows}, другой формы {odd}, таблиц с такими строками {bad}");
                return Ok(());
            }
            if let Some(name) = table {
                let i = d.table_index(&name).ok_or_else(|| anyhow!("в выгрузке нет таблицы {name}"))?;
                let mut r = dt::rows(&d, i, 0, top)?;
                if refs {
                    let m = dt::refs(&d)?;
                    for row in &mut r.rows {
                        for (c, v) in row.iter_mut().enumerate() {
                            if r.fields.get(c).is_some_and(|f| f.kind == 'R')
                                && let Some((t, w)) = m.get(v.as_str()) {
                                    *v = format!("{}: {w}", d.tables[*t].name);
                                }
                        }
                    }
                }
                println!("{}", r.fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join("\t"));
                for row in &r.rows {
                    println!("{}", row.join("\t"));
                }
                eprintln!("строк: {} из {}{}", r.rows.len(), d.tables[i].rows, if r.odd > 0 { format!(", не по описанию полей: {}", r.odd) } else { String::new() });
                return Ok(());
            }
            println!("выгрузка .dt, версия формата {}, режим совместимости {}", d.version, d.compatibility_text().unwrap_or_else(|| "?".into()));
            for (k, v) in &d.params {
                println!("  {k}: {v}");
            }
            println!("\nпапки:");
            for f in &d.folders {
                let size: u64 = f.files.iter().map(|x| x.size).sum();
                println!("  {:<14} файлов {:>6}  {:.1} МБ", f.name, f.files.len(), size as f64 / 1048576.0);
            }
            println!("пользователей: {}", d.users);
            let shown: Vec<_> = d.tables.iter().filter(|t| all || t.rows > 0).collect();
            println!("\nтаблиц: {}, строк всего: {}{}", d.tables.len(), d.rows(), if all { "" } else { " (ниже — непустые; все — --all)" });
            for t in shown {
                let name = if t.parent.is_empty() { t.name.clone() } else { format!("{}.{}", t.parent, t.name) };
                println!("  {:<40} {:>10}  полей {}", name, t.rows, t.fields.len());
            }
        }
        Cmd::Log { path, from, to, level, user, event, metadata, text, top, csv } => {
            use onec_1cd::eventlog::{self, Level};
            let all = eventlog::read(&path)?;
            let date = |s: &Option<String>, end| s.as_deref().map(|d| eventlog::parse_date(d, end).ok_or_else(|| anyhow!("не понял дату «{d}»"))).transpose();
            let levels = level
                .unwrap_or_default()
                .split(',')
                .filter(|x| !x.trim().is_empty())
                .map(|x| match x.trim().to_lowercase().as_str() {
                    "error" | "e" | "ошибка" => Ok(Level::Error),
                    "warning" | "w" | "предупреждение" => Ok(Level::Warning),
                    "info" | "i" | "информация" => Ok(Level::Info),
                    "note" | "n" | "примечание" => Ok(Level::Note),
                    o => Err(anyhow!("важность «{o}»: error, warning, info, note")),
                })
                .collect::<Result<Vec<_>>>()?;
            let f = eventlog::Filter {
                from: date(&from, false)?,
                to: date(&to, true)?,
                levels,
                user: user.unwrap_or_default(),
                event: event.unwrap_or_default(),
                metadata: metadata.unwrap_or_default(),
                text: text.unwrap_or_default(),
            };
            let ev: Vec<_> = all.into_iter().filter(|e| f.keeps(e)).collect();
            let s = eventlog::stats(&ev);
            let when = |d: u64| eventlog::Event { date: d, ..Default::default() }.when();
            println!("событий: {}{}", s.total, if s.total > 0 { format!(", {} — {}", when(s.first), when(s.last)) } else { String::new() });
            for (l, n) in s.by_level.iter().rev() {
                println!("  {:<15} {n}", l.ru());
            }
            if !s.top_errors.is_empty() {
                println!("\nчастые ошибки и предупреждения:");
                for (n, e, c) in s.top_errors.iter().take(top) {
                    println!("  {n:>6}  {e}: {c}");
                }
            }
            println!("\nпользователи:");
            for (u, n) in s.by_user.iter().take(top) {
                println!("  {n:>6}  {u}");
            }
            println!("\nсобытия:");
            for (e, n) in s.by_event.iter().take(top) {
                println!("  {n:>6}  {e}");
            }
            println!("\nпоследние:");
            for e in ev.iter().rev().take(top) {
                println!("  {}  {:<14} {:<12} {}  {}", e.when(), e.level().ru(), e.user, e.event_ru(), e.comment.lines().next().unwrap_or(""));
            }
            if let Some(out) = csv {
                std::fs::write(&out, eventlog::to_csv(&ev))?;
                println!("\nCSV: {} ({} событий)", out.display(), ev.len());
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
