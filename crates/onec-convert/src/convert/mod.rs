//! Conversion commands named `<source>2<target>`: edt2cfe, cf2edt, xml2epf, ...
//!
//! One table lists every pair; a pair not written yet is still listed (marked
//! «в разработке») so the command set does not change as the work goes on.
use crate::common::warn;
use crate::{to_bin, to_edt};
use anyhow::Result;
use clap::{Arg, ArgMatches, Command};
use std::path::PathBuf;

/// `(name, what it does, ready)`.
pub const CONVERSIONS: &[(&str, &str, bool)] = &[
    ("edt2cf", "Проект EDT → конфигурация .cf", true),
    ("edt2cfe", "Проект EDT → расширение .cfe", true),
    ("edt2epf", "Проект EDT → внешняя обработка .epf", true),
    ("edt2erf", "Проект EDT → внешний отчёт .erf", true),
    ("edt2xml", "Проект EDT → XML-выгрузка", true),
    ("cf2edt", "Конфигурация .cf → проект EDT", true),
    ("cfe2edt", "Расширение .cfe → проект EDT", true),
    ("epf2edt", "Внешняя обработка .epf → проект EDT", true),
    ("erf2edt", "Внешний отчёт .erf → проект EDT", true),
    ("cf2xml", "Конфигурация .cf → XML-выгрузка", true),
    ("cfe2xml", "Расширение .cfe → XML-выгрузка", true),
    ("epf2xml", "Внешняя обработка .epf → XML-выгрузка", true),
    ("erf2xml", "Внешний отчёт .erf → XML-выгрузка", true),
    ("xml2edt", "XML-выгрузка → проект EDT", true),
    ("xml2cf", "XML-выгрузка → конфигурация .cf", true),
    ("xml2cfe", "XML-выгрузка → расширение .cfe", true),
    ("xml2epf", "XML-выгрузка → внешняя обработка .epf", true),
    ("xml2erf", "XML-выгрузка → внешний отчёт .erf", true),
];

/// The clap commands of the table.
pub fn commands() -> Vec<Command> {
    CONVERSIONS
        .iter()
        .enumerate()
        .map(|(i, (name, about, ready))| {
            let about = if *ready {
                about.to_string()
            } else {
                format!("{about} (в разработке)")
            };
            Command::new(*name)
                .about(about)
                .display_order(i)
                .arg(
                    Arg::new("src")
                        .value_name("ИСТОЧНИК")
                        .required(true)
                        .help("Файл, каталог выгрузки или проект EDT"),
                )
                .arg(
                    Arg::new("dst")
                        .value_name("РЕЗУЛЬТАТ")
                        .required(true)
                        .help("Файл или каталог результата"),
                )
                .arg(
                    Arg::new("base-project")
                        .long("base-project")
                        .value_name("ИМЯ")
                        .help("Имя основного проекта (для расширения)"),
                )
                .arg(
                    Arg::new("mode")
                        .long("mode")
                        .value_name("РЕЖИМ")
                        .help("Для *2edt: версия формата и режим совместимости форм, например 2.20/8.3.16 или 8.3.16 (по умолчанию из выгрузки)"),
                )
                .arg(
                    Arg::new("require-complete")
                        .long("require-complete")
                        .action(clap::ArgAction::SetTrue)
                        .help("Ошибка (код 1) вместо результата с потерями (код 3); edt2cf/cfe/epf/erf тогда не собирают файл"),
                )
                .arg(
                    Arg::new("warnings")
                        .long("warnings")
                        .value_name("JSON")
                        .help("Записать примечания и предупреждения (и код выхода) в файл JSON"),
                )
                .arg(
                    Arg::new("no-keep")
                        .long("no-keep")
                        .action(clap::ArgAction::SetTrue)
                        .help("Для *2edt: не сохранять в .xml-keep то, чего EDT не хранит"),
                )
                .arg(
                    Arg::new("format")
                        .long("format")
                        .value_name("ФОРМАТ")
                        .help("Формат контейнера: 83, 85 или 854 (по умолчанию из источника)"),
                )
        })
        .collect()
}

pub fn is_conversion(name: &str) -> bool {
    CONVERSIONS.iter().any(|(n, ..)| *n == name)
}

/// How a run went: what the exit code and `--warnings` are made of.
#[derive(Default)]
pub struct Report {
    /// Notes of the binary readers and builders: data not read or not written by known rules.
    pub notes: Vec<String>,
    /// Warnings of the EDT directions (loss / guess / drop).
    pub warnings: Vec<warn::Warning>,
    /// Objects not converted (waiting for their rules, or of unknown kind).
    pub objects: Vec<String>,
    /// xml2edt kept what EDT does not hold in `.xml-keep`; edt2xml put all of it back.
    pub kept: bool,
    /// edt2xml: every file of `.xml-keep` came back byte for byte (the project was not edited since).
    pub exact: bool,
}

impl Report {
    fn take_warnings(&mut self) -> Vec<warn::Warning> {
        let ws = warn::take();
        self.warnings.extend(ws.iter().cloned());
        ws
    }
    /// Why the result is not complete (empty: it is): exit code 3, or 1 with `--require-complete`.
    pub fn gaps(&self, name: &str) -> Vec<String> {
        let mut out = Vec::new();
        if !self.notes.is_empty() {
            out.push(format!("примечаний {}", self.notes.len()));
        }
        if !self.objects.is_empty() {
            out.push(format!("не переведено объектов {}", self.objects.len()));
        }
        let count = |f: &dyn Fn(&warn::Warning) -> bool| self.warnings.iter().filter(|w| f(w)).count();
        let stale = count(&|w| w.code == "xml-keep-stale");
        if stale > 0 {
            out.push(format!("не поставлено сохранённого из .xml-keep {stale}"));
        }
        // to EDT without .xml-keep: what EDT does not hold is gone; with it, it waits there for edt2xml
        let to_edt = name.ends_with("2edt");
        let drop = count(&|w| w.kind == "drop" || (to_edt && !self.kept && w.kind == "loss"));
        if drop > 0 && !(to_edt && self.kept) && !self.exact {
            out.push(format!("отброшено данных {drop}"));
        }
        out
    }
    fn json(&self, name: &str, code: i32) -> serde_json::Value {
        serde_json::json!({
            "command": name,
            "exitCode": code,
            "gaps": self.gaps(name),
            "notes": self.notes,
            "objects": self.objects,
            "kept": self.kept,
            "warnings": self.warnings.iter().map(|w| serde_json::json!({
                "file": w.file, "kind": w.kind, "code": w.code, "detail": w.detail
            })).collect::<Vec<_>>(),
        })
    }
}

/// Runs a conversion; the exit code: 0 — all converted, 3 — written, but something is not converted (listed
/// in the output and in `--warnings`), 1 — that with `--require-complete` (for edt2cf/cfe/epf/erf the file is
/// then not built at all).
pub fn run(name: &str, m: &ArgMatches) -> Result<i32> {
    let src = PathBuf::from(m.get_one::<String>("src").unwrap());
    if !src.exists() {
        anyhow::bail!("нет такого файла или папки: {}", src.display());
    }
    // the estimate first (the window shows the same), then the run teaches it this computer's speed
    let e = crate::estimate::estimate(name, &src);
    let range = e["range"].as_str().filter(|r| !r.is_empty()).map(|r| format!(" ({r})")).unwrap_or_default();
    crate::say!("оценка времени: {}{range}", e["text"].as_str().unwrap_or("?"));
    let t = std::time::Instant::now();
    let mut rep = Report::default();
    let opts = RunOpts {
        require_complete: m.get_flag("require-complete"),
        keep: !m.get_flag("no-keep"),
    };
    warn::take();
    let r = run_inner(name, m, &src, &opts, &mut rep);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    let code = match &r {
        Ok(()) => {
            crate::estimate::record(name, e["workMb"].as_f64().unwrap_or(0.0), e["workFiles"].as_f64().unwrap_or(0.0), ms);
            crate::say!("заняло: {} (оценка была {})", crate::estimate::human(ms).trim_start_matches("≈ "), e["text"].as_str().unwrap_or("?"));
            let gaps = rep.gaps(name);
            if gaps.is_empty() {
                0
            } else {
                crate::say!("переведено не всё: {}", gaps.join(", "));
                if opts.require_complete {
                    crate::say!("--require-complete: это ошибка");
                    1
                } else {
                    3
                }
            }
        }
        Err(_) => 1,
    };
    if let Some(path) = m.get_one::<String>("warnings") {
        std::fs::write(path, serde_json::to_string_pretty(&rep.json(name, code))? + "\n")?;
    }
    r.map(|_| code)
}

pub struct RunOpts {
    pub require_complete: bool,
    pub keep: bool,
}

fn run_inner(name: &str, m: &ArgMatches, src: &std::path::Path, o: &RunOpts, rep: &mut Report) -> Result<()> {
    let src = src.to_path_buf();
    let dst = PathBuf::from(m.get_one::<String>("dst").unwrap());
    let base = m.get_one::<String>("base-project").map(String::as_str);
    let format = m.get_one::<String>("format").map(String::as_str);
    if let Some(v) = m.get_one::<String>("mode") {
        crate::to_edt::form::set_mode_override(v).map_err(|e| anyhow::anyhow!("--mode: {e}"))?;
    }
    let tmp = || {
        let t = std::env::temp_dir().join(format!("1c-converter-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        t
    };
    match name {
        "xml2edt" => xml_to_edt(&src, &dst, base, o, rep),
        "edt2xml" => edt_to_xml(&src, &dst, rep),
        "xml2epf" | "xml2erf" => xml_to_external(&src, &dst, format, rep),
        "epf2xml" | "erf2xml" => external_to_xml(&src, &dst, format, rep),
        "cf2xml" | "cfe2xml" => configuration_to_xml(&src, &dst, format, rep),
        "xml2cfe" => xml_to_configuration(&src, &dst, format, true, false, rep),
        "cf2edt" | "cfe2edt" | "epf2edt" | "erf2edt" => {
            // the file → XML dump in a temporary folder → EDT project.
            let tmp = tmp();
            let r = match name {
                "epf2edt" | "erf2edt" => external_to_xml(&src, &tmp, format, rep),
                _ => configuration_to_xml(&src, &tmp, format, rep),
            }
            .and_then(|_| xml_to_edt(&tmp, &dst, base, o, rep));
            let _ = std::fs::remove_dir_all(&tmp);
            r
        }
        "xml2cf" => xml_to_configuration(&src, &dst, format, false, false, rep),
        "edt2cf" | "edt2cfe" | "edt2epf" | "edt2erf" => {
            // EDT → XML dump in a temporary folder → the file: the two directions that already work.
            let tmp = tmp();
            let r = edt_to_xml(&src, &tmp, rep).and_then(|_| {
                let gaps = rep.gaps("edt2xml");
                if o.require_complete && !gaps.is_empty() {
                    anyhow::bail!("--require-complete: проект EDT переведён не весь ({}), файл не собран", gaps.join(", "));
                }
                match name {
                    "edt2epf" | "edt2erf" => xml_to_external(&tmp, &dst, format, rep),
                    "edt2cfe" => xml_to_configuration(&tmp, &dst, format.or(project_format(&src)), true, true, rep),
                    _ => xml_to_configuration(&tmp, &dst, format.or(project_format(&src)), false, true, rep),
                }
            });
            let _ = std::fs::remove_dir_all(&tmp);
            r
        }
        other => anyhow::bail!("команда {other} пока в разработке"),
    }
}

/// The container format of an EDT project's platform (DT-INF/PROJECT.PMF) when the dump's version does not
/// say it: EDT writes 8.5.4 projects as 2.21.
fn project_format(src: &std::path::Path) -> Option<&'static str> {
    let pmf = std::fs::read_to_string(src.join("DT-INF").join("PROJECT.PMF")).unwrap_or_default();
    let runtime = crate::re!(r"(?m)^Runtime-Version:\s*(\d+\.\d+\.\d+)").captures(&pmf).map(|c| c[1].to_string());
    match runtime.as_deref() {
        Some(r) if r >= "8.5.4" && r.starts_with("8.5.") => Some("854"),
        _ => None,
    }
}

/// The files written on several threads (a big dump is tens of thousands of files): the folders first, then
/// the files in any order; the first error is the answer.
fn write_files<'a>(dst: &std::path::Path, files: impl IntoIterator<Item = (&'a String, &'a Vec<u8>)>) -> Result<()> {
    let files: Vec<(std::path::PathBuf, &Vec<u8>)> = files.into_iter().map(|(f, d)| (dst.join(f), d)).collect();
    let dirs: std::collections::BTreeSet<&std::path::Path> = files.iter().filter_map(|(p, _)| p.parent()).collect();
    for d in dirs {
        std::fs::create_dir_all(d)?;
    }
    let threads = crate::common::threads(8);
    if files.len() < 256 || threads < 2 {
        for (p, d) in &files {
            std::fs::write(p, d)?;
        }
        return Ok(());
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let fail: std::sync::Mutex<Option<std::io::Error>> = std::sync::Mutex::new(None);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((p, d)) = files.get(i) else { break };
                if let Err(e) = std::fs::write(p, d) {
                    fail.lock().unwrap().get_or_insert(e);
                    break;
                }
            });
        }
    });
    match fail.into_inner().unwrap() {
        Some(e) => Err(e.into()),
        None => Ok(()),
    }
}

fn notes(rep: &mut Report, ns: &[String]) {
    for n in ns {
        crate::say!("примечание: {n}");
    }
    rep.notes.extend(ns.iter().cloned());
}

/// .epf/.erf → XML dump (natively: crate::from_bin).
fn external_to_xml(src: &PathBuf, dst: &PathBuf, format: Option<&str>, rep: &mut Report) -> Result<()> {
    let bytes = std::fs::read(src)?;
    let e = crate::from_bin::external::unpack_external(&bytes, format, false)?;
    write_files(dst, &e.files)?;
    notes(rep, &e.notes);
    crate::say!("{} {}: файлов {}  примечаний {}", e.kind, e.name, e.files.len(), e.notes.len());
    Ok(())
}

/// .cf/.cfe → XML dump (natively: crate::from_bin::cf).
fn configuration_to_xml(src: &PathBuf, dst: &PathBuf, format: Option<&str>, rep: &mut Report) -> Result<()> {
    let bytes = std::fs::read(src)?;
    // the files of each object go to the disk as soon as it is written (ST-38): the dump is not kept whole
    let sink = |list: Vec<(String, Vec<u8>)>| -> std::result::Result<(), String> {
        for (f, d) in list {
            let p = dst.join(&f);
            if let Some(dir) = p.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            std::fs::write(&p, d).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        Ok(())
    };
    drop(bytes);
    let e = crate::from_bin::cf::unpack::unpack_configuration_file(src, format, Some(&sink))?;
    let t = std::time::Instant::now();
    write_files(dst, &e.files)?;
    if std::env::var_os("EDTCONV_TRACE").is_some() {
        eprintln!("trace: write {:.2} s, {}", t.elapsed().as_secs_f64(), crate::common::rss_trace());
    }
    notes(rep, &e.notes);
    crate::say!("{} {}: файлов {}  примечаний {}", e.kind, e.name, e.files.len() + e.streamed, e.notes.len());
    Ok(())
}

fn xml_to_external(src: &PathBuf, dst: &PathBuf, format: Option<&str>, rep: &mut Report) -> Result<()> {
    let files = to_bin::files::read_dir(src)?;
    let built = to_bin::external::build_external(&files, format)?;
    notes(rep, &built.notes);
    std::fs::write(dst, &built.bytes)?;
    crate::say!("байт {}  примечаний {}", built.bytes.len(), built.notes.len());
    Ok(())
}

/// `from_edt`: the dump was just made from an EDT project (edt2cf/edt2cfe): its form events go by their ids, as
/// EDT exports them.
fn xml_to_configuration(src: &PathBuf, dst: &PathBuf, format: Option<&str>, extension: bool, from_edt: bool, rep: &mut Report) -> Result<()> {
    // A configuration and an extension share the builder: the dump says which one it is.
    let root = std::fs::read_to_string(src.join("Configuration.xml")).unwrap_or_default();
    let is_ext = root.contains("<ConfigurationExtensionPurpose>") || root.contains("<ObjectBelonging>");
    if is_ext != extension {
        anyhow::bail!(
            "{} - это {}: нужна команда {}",
            src.display(),
            if is_ext { "расширение" } else { "конфигурация" },
            if is_ext { "xml2cfe (edt2cfe)" } else { "xml2cf (edt2cf)" }
        );
    }
    let t_read = std::time::Instant::now();
    let files = to_bin::files::list_dir(src)?;
    if std::env::var_os("EDTCONV_TRACE").is_some() {
        eprintln!("trace: read {:.2} s, {}", t_read.elapsed().as_secs_f64(), crate::common::rss_trace());
    }
    // no format given: the one the dump was written by (its version: 2.22 — 8.5.4, 2.21 — 8.5, older — 8.3)
    let dumped = crate::re!(r#"<MetaDataObject[^>]*\sversion="([\d.]+)""#).captures(&root).map(|c| c[1].to_string()).unwrap_or_default();
    let auto = match dumped.as_str() {
        "2.22" => "854",
        "2.21" => "85",
        _ => "83",
    };
    let (fmt, release) = match format.unwrap_or(auto) {
        f if f.starts_with("8.3.") => ("83".to_string(), f[4..].parse().unwrap_or(27)),
        "8.5.4" | "854" => ("854".to_string(), 27),
        "8.5" | "8.5.1" | "85" => ("85".to_string(), 27),
        f => (f.to_string(), 27),
    };
    let opts = to_bin::cf::ctx::Opts { format: fmt, release, events_by_id: from_edt };
    let (cf, ns) = to_bin::cf::build::build_configuration(&files, &opts)?;
    notes(rep, &ns);
    // written straight to the file, each stream freed once written (ST-38b)
    let mut w = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(dst)?);
    let size = cf.write_to(&mut w)?;
    std::io::Write::flush(&mut w)?;
    crate::say!("байт {}  примечаний {}", size, ns.len());
    Ok(())
}

fn xml_to_edt(src: &PathBuf, dst: &PathBuf, base: Option<&str>, o: &RunOpts, rep: &mut Report) -> Result<()> {
    let st = to_edt::driver::xml2edt(src, dst, base)?;
    for l in warn::format(&rep.take_warnings(), 3) {
        crate::say!("{l}");
    }
    crate::say!(
        "записано {}  объединено {}  ожидает {:?}  неизвестно {}  ошибки {:?}",
        st.written,
        st.merged,
        st.pending,
        st.unknown.len(),
        st.failed
    );
    if !st.failed.is_empty() {
        anyhow::bail!("xml2edt: не удалось: {:?}", st.failed);
    }
    rep.objects.extend(st.pending.iter().map(|(k, n)| format!("{k}: {n}")));
    rep.objects.extend(st.unknown.iter().cloned());
    if o.keep {
        // the project back to XML in a temporary folder: what does not come back is kept beside the project
        let back = std::env::temp_dir().join(format!("1c-converter-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&back);
        let st2 = crate::from_edt::driver::edt2xml(dst, &back);
        warn::take();
        let kept = st2.and_then(|_| crate::common::keep::record(src, &back, dst));
        let _ = std::fs::remove_dir_all(&back);
        match kept {
            Ok(0) => rep.kept = true,
            Ok(n) => {
                rep.kept = true;
                crate::say!("{}: файлов {n} — то, чего EDT не хранит; edt2xml вернёт их как в выгрузке", crate::common::keep::FILE);
            }
            Err(e) => crate::say!("{} не записан: {e:#}", crate::common::keep::FILE),
        }
    } else {
        let _ = std::fs::remove_file(dst.join(crate::common::keep::FILE));
    }
    Ok(())
}

fn edt_to_xml(src: &PathBuf, dst: &PathBuf, rep: &mut Report) -> Result<()> {
    let st = crate::from_edt::driver::edt2xml(src, dst)?;
    let mut ws = warn::take();
    let applied = crate::common::keep::apply(src, dst)?;
    ws.extend(warn::take());
    rep.warnings.extend(ws.iter().cloned());
    for l in warn::format(&ws, 3) {
        crate::say!("{l}");
    }
    crate::say!(
        "записано {}  сложено в формы {}  ожидает {:?}  неизвестно {}  ошибки {}",
        st.written,
        st.folded,
        st.pending,
        st.unknown.len(),
        st.failed.len()
    );
    if let Some(a) = &applied {
        crate::say!(
            "{}: как в выгрузке {}, по месту (файл изменён в EDT) {}, не поставлено {}",
            crate::common::keep::FILE,
            a.exact,
            a.merged,
            a.stale
        );
        rep.kept = a.stale == 0;
        // all of it put back as dumped: what the project lost (dropped warnings) is back too
        rep.exact = a.stale == 0 && a.merged == 0;
    }
    for f in st.failed.iter().take(10) {
        crate::say!("  {f}");
    }
    if !st.failed.is_empty() {
        anyhow::bail!("edt2xml: не удалось объектов: {}", st.failed.len());
    }
    rep.objects.extend(st.pending.iter().map(|(k, n)| format!("{k}: {n}")));
    rep.objects.extend(st.unknown.iter().cloned());
    Ok(())
}
